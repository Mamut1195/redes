//! Contour lines of the terrain (F21-02): index and intermediate lines at the interval the user
//! picks, traced on the triangles of the full TIN, so they follow breaklines and stop at the
//! boundary and the holes exactly as the surface does.
//!
//! Presentation only (D21, D4): `z_at`, the profile and `validar` never read this.
//!
//! - Each leaf tile of the pyramid traces its own triangles (those are the TIN's, never a
//!   simplified mesh) and chains the segments into polylines. A parent tile takes its children's
//!   polylines simplified to its own scale (display LOD for distance), so a far view draws few
//!   points per line and the full trace stays where the camera is close.
//! - Tiles are traced on demand and kept in memory in a [`ContourSet`], one per surface and
//!   interval; the leaves under a tile are traced on every core.
//! - Lines break at tile borders; within a tile they are whole.

use std::collections::HashMap;
use std::sync::{Arc, OnceLock};

use serde::{Deserialize, Serialize};

use crate::geom::{P2, P3};
use crate::terrain::Terrain;
use crate::terrain_lod::{NodeMesh, TerrainPyramid, TileNode, par_map};
use crate::view::{Camera, Etiqueta, Prim, Proyector};
use crate::works_window::WorksMask;

/// Intervals the app offers, in metres.
pub const INTERVALS_M: [f64; 6] = [0.5, 1.0, 2.0, 5.0, 10.0, 20.0];
/// Every how many lines an index line comes, as the app offers it.
pub const INDEX_EVERY: [u32; 3] = [4, 5, 10];
/// Lowest interval accepted: below it a large survey would make a line per centimetre.
pub const MIN_INTERVAL_M: f64 = 0.1;

/// The user's contour settings, saved with the terrain's look (`vista_terreno.curvas`).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ContourSettings {
    #[serde(rename = "visibles")]
    pub shown: bool,
    #[serde(rename = "intervalo_m")]
    pub interval_m: f64,
    /// Every how many lines an index line comes.
    #[serde(rename = "maestra_cada")]
    pub index_every: u32,
    /// Elevation labels on the index lines.
    #[serde(rename = "rotulos")]
    pub labels: bool,
}

impl Default for ContourSettings {
    fn default() -> Self {
        ContourSettings {
            shown: false,
            interval_m: 1.0,
            index_every: 5,
            labels: true,
        }
    }
}

impl ContourSettings {
    pub fn is_default(&self) -> bool {
        *self == ContourSettings::default()
    }

    /// Settings with every number in range (a hand-edited `.redes` may bring anything).
    pub fn sanitised(self) -> ContourSettings {
        ContourSettings {
            interval_m: if self.interval_m.is_finite() {
                self.interval_m.max(MIN_INTERVAL_M)
            } else {
                1.0
            },
            index_every: self.index_every.clamp(1, 100),
            ..self
        }
    }

    /// Whether the line of level `k` (elevation `k × interval`) is an index line.
    pub fn is_index(&self, level: i64) -> bool {
        level.rem_euclid(i64::from(self.index_every.max(1))) == 0
    }

    /// The elevation label of level `k`: as many decimals as the index lines need.
    pub fn label(&self, level: i64) -> String {
        let z = level as f64 * self.interval_m;
        let step = self.interval_m * f64::from(self.index_every.max(1));
        let decimals = (0..3)
            .find(|d| {
                let scaled = step * 10f64.powi(*d);
                (scaled - scaled.round()).abs() < 1e-6
            })
            .unwrap_or(2) as usize;
        format!("{z:.decimals$}")
    }
}

/// A polyline of one level inside a tile: `points[start..start + len]`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LineRun {
    pub level: i64,
    pub start: u32,
    pub len: u32,
}

/// The contour lines of one tile, its points in `f32` relative to the tile's corner (absolute
/// coordinates subtracted in `f64` first, docs/15).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileContours {
    pub corner: [f64; 2],
    pub lines: Vec<LineRun>,
    pub points: Vec<[f32; 2]>,
}

impl TileContours {
    /// The points of `line`, absolute.
    pub fn line_points(&self, line: &LineRun) -> impl Iterator<Item = [f64; 2]> + '_ {
        self.points[line.start as usize..(line.start + line.len) as usize]
            .iter()
            .map(|p| {
                [
                    self.corner[0] + f64::from(p[0]),
                    self.corner[1] + f64::from(p[1]),
                ]
            })
    }

    pub fn segment_count(&self) -> usize {
        self.lines
            .iter()
            .map(|l| l.len.saturating_sub(1) as usize)
            .sum()
    }

    pub fn memory_bytes(&self) -> usize {
        self.lines.len() * std::mem::size_of::<LineRun>() + self.points.len() * 8
    }

    fn from_lines(corner: [f64; 2], lines: Vec<(i64, Vec<[f64; 2]>)>) -> TileContours {
        let mut tile = TileContours {
            corner,
            ..Default::default()
        };
        for (level, pts) in lines {
            tile.lines.push(LineRun {
                level,
                start: tile.points.len() as u32,
                len: pts.len() as u32,
            });
            tile.points.extend(
                pts.iter()
                    .map(|p| [(p[0] - corner[0]) as f32, (p[1] - corner[1]) as f32]),
            );
        }
        tile
    }
}

/// The contour lines of one surface at one interval, per tile of its pyramid, traced on demand
/// and kept. Shared between threads: two asking for the same tile trace it once.
#[derive(Debug)]
pub struct ContourSet {
    pub interval_m: f64,
    /// Identity of the pyramid it was made for.
    key: usize,
    tiles: Vec<OnceLock<Arc<TileContours>>>,
}

impl ContourSet {
    /// An empty set for `t` at `interval_m`; `None` until the terrain has its pyramid.
    pub fn new(t: &Terrain, interval_m: f64) -> Option<ContourSet> {
        let pyramid = t.pyramid()?;
        Some(ContourSet {
            interval_m: interval_m.max(MIN_INTERVAL_M),
            key: pyramid as *const TerrainPyramid as usize,
            tiles: (0..pyramid.nodes().len())
                .map(|_| OnceLock::new())
                .collect(),
        })
    }

    /// Made for this surface (its pyramid) and this interval.
    pub fn fits(&self, t: &Terrain, interval_m: f64) -> bool {
        t.pyramid()
            .is_some_and(|p| p as *const TerrainPyramid as usize == self.key)
            && (self.interval_m - interval_m.max(MIN_INTERVAL_M)).abs() < 1e-12
    }

    /// The lines of `node` if they are traced already. Never blocks.
    pub fn ready(&self, node: u32) -> Option<Arc<TileContours>> {
        self.tiles.get(node as usize)?.get().cloned()
    }

    /// The lines of `node`, traced now if they are not: the leaves under it on every core, then
    /// each parent from its children. `None` if `t` is not the surface of this set.
    pub fn tile(&self, t: &Terrain, node: u32) -> Option<Arc<TileContours>> {
        let pyramid = t.pyramid()?;
        if pyramid as *const TerrainPyramid as usize != self.key {
            return None;
        }
        if let Some(done) = self.ready(node) {
            return Some(done);
        }
        let mut order = Vec::new();
        self.untraced_below(pyramid, node, &mut order);
        let leaves: Vec<u32> = order
            .iter()
            .copied()
            .filter(|n| pyramid.nodes()[*n as usize].is_leaf())
            .collect();
        let traced = par_map(&leaves, |&leaf| {
            trace_leaf(t, pyramid, leaf, self.interval_m)
        });
        for (leaf, lines) in leaves.iter().zip(traced) {
            let _ = self.tiles[*leaf as usize].set(Arc::new(lines));
        }
        for &n in order
            .iter()
            .filter(|n| !pyramid.nodes()[**n as usize].is_leaf())
        {
            let node = &pyramid.nodes()[n as usize];
            let children: Vec<Arc<TileContours>> = node
                .children
                .iter()
                .filter_map(|c| self.ready(*c))
                .collect();
            let merged = simplified_parent(pyramid, node, &children);
            let _ = self.tiles[n as usize].set(Arc::new(merged));
        }
        self.ready(node)
    }

    /// The untraced tiles under `node` (itself included), children before parents.
    fn untraced_below(&self, pyramid: &TerrainPyramid, node: u32, out: &mut Vec<u32>) {
        if self.ready(node).is_some() {
            return;
        }
        for &c in &pyramid.nodes()[node as usize].children {
            self.untraced_below(pyramid, c, out);
        }
        out.push(node);
    }

    /// Bytes of the lines traced so far.
    pub fn memory_bytes(&self) -> usize {
        self.tiles
            .iter()
            .filter_map(|t| t.get())
            .map(|t| t.memory_bytes())
            .sum()
    }

    /// Every line of the surface at full resolution (the leaves), absolute: for export.
    pub fn full_lines(&self, t: &Terrain) -> Vec<(i64, Vec<[f64; 2]>)> {
        let Some(pyramid) = t.pyramid() else {
            return Vec::new();
        };
        let leaves: Vec<u32> = (0..pyramid.nodes().len() as u32)
            .filter(|n| pyramid.nodes()[*n as usize].is_leaf())
            .collect();
        if let Some(root) = pyramid.root() {
            self.tile(t, root);
        }
        leaves
            .iter()
            .filter_map(|n| self.ready(*n))
            .flat_map(|tile| {
                tile.lines
                    .iter()
                    .map(|l| (l.level, tile.line_points(l).collect()))
                    .collect::<Vec<_>>()
            })
            .collect()
    }
}

/// The corner (lowest east and north) of a tile in absolute coordinates.
fn tile_corner(pyramid: &TerrainPyramid, node: &TileNode) -> [f64; 2] {
    let l = &pyramid.layout;
    let scale = f64::from(1u32 << node.level);
    [
        l.origin[0] + f64::from(node.ix) * scale * l.tile_width,
        l.origin[1] + f64::from(node.iy) * scale * l.tile_height,
    ]
}

/// Where a level crosses an edge of the TIN: the edge (lower vertex first) and the level. Both
/// triangles of an edge find the same key and, computed from the ordered edge, the same point.
type Crossing = (u32, u32, i64);

/// The lines of a leaf: every triangle of the TIN in it, cut by every level between its lowest
/// and highest corner, the segments chained into polylines.
fn trace_leaf(t: &Terrain, pyramid: &TerrainPyramid, leaf: u32, interval: f64) -> TileContours {
    let node = &pyramid.nodes()[leaf as usize];
    let NodeMesh::Leaf { start, end } = node.mesh else {
        return TileContours::default();
    };
    let mut segments: Vec<[(Crossing, [f64; 2]); 2]> = Vec::new();
    for &tri in &pyramid.leaf_triangles[start as usize..end as usize] {
        let ids = t.tris[tri as usize];
        let z = ids.map(|i| t.points[i as usize].z);
        let lo = z.iter().copied().fold(f64::INFINITY, f64::min);
        let hi = z.iter().copied().fold(f64::NEG_INFINITY, f64::max);
        if !(lo.is_finite() && hi.is_finite()) {
            continue;
        }
        let first = (lo / interval).ceil() as i64;
        let last = (hi / interval).floor() as i64;
        for level in first..=last {
            if let Some(s) = cut_triangle(t, ids, level, interval) {
                segments.push(s);
            }
        }
    }
    TileContours::from_lines(tile_corner(pyramid, node), chain(segments))
}

/// The segment where the level `k × interval` crosses a triangle. A corner on the level counts as
/// above it, so a triangle touching the level at a corner or lying flat on it gives none, and
/// one with an edge on it gives that edge once (from the triangle that rises from it).
fn cut_triangle(
    t: &Terrain,
    ids: [u32; 3],
    level: i64,
    interval: f64,
) -> Option<[(Crossing, [f64; 2]); 2]> {
    let height = level as f64 * interval;
    let above = ids.map(|i| t.points[i as usize].z >= height);
    let mut found = Vec::with_capacity(2);
    for k in 0..3 {
        let (a, b) = (ids[k], ids[(k + 1) % 3]);
        if above[k] == above[(k + 1) % 3] {
            continue;
        }
        let (a, b) = (a.min(b), a.max(b));
        let (pa, pb) = (t.points[a as usize], t.points[b as usize]);
        // A crossing on a vertex is keyed by the vertex, so the line goes on through it into
        // whichever triangle continues it.
        let key = if pa.z == height {
            (a, a, level)
        } else if pb.z == height {
            (b, b, level)
        } else {
            (a, b, level)
        };
        let f = (height - pa.z) / (pb.z - pa.z);
        found.push((key, [pa.e + (pb.e - pa.e) * f, pa.n + (pb.n - pa.n) * f]));
    }
    match found[..] {
        [first, second] if first.0 != second.0 => Some([first, second]),
        _ => None,
    }
}

/// Joins segments that share a crossing into polylines (closed ones end on their first point).
fn chain(segments: Vec<[(Crossing, [f64; 2]); 2]>) -> Vec<(i64, Vec<[f64; 2]>)> {
    let mut at: HashMap<Crossing, Vec<u32>> = HashMap::with_capacity(segments.len() * 2);
    for (i, s) in segments.iter().enumerate() {
        for end in s {
            at.entry(end.0).or_default().push(i as u32);
        }
    }
    let mut used = vec![false; segments.len()];
    let mut lines = Vec::new();
    for first in 0..segments.len() {
        if used[first] {
            continue;
        }
        used[first] = true;
        let [a, b] = segments[first];
        let forward = walk(&segments, &at, &mut used, b.0);
        let backward = walk(&segments, &at, &mut used, a.0);
        let mut points: Vec<[f64; 2]> = backward.into_iter().rev().collect();
        points.push(a.1);
        points.push(b.1);
        points.extend(forward);
        lines.push((a.0.2, points));
    }
    lines
}

/// The points reached from crossing `from` along unused segments.
fn walk(
    segments: &[[(Crossing, [f64; 2]); 2]],
    at: &HashMap<Crossing, Vec<u32>>,
    used: &mut [bool],
    mut from: Crossing,
) -> Vec<[f64; 2]> {
    let mut points = Vec::new();
    while let Some(&next) = at
        .get(&from)
        .and_then(|list| list.iter().find(|s| !used[**s as usize]))
    {
        used[next as usize] = true;
        let [a, b] = segments[next as usize];
        let far = if a.0 == from { b } else { a };
        points.push(far.1);
        from = far.0;
    }
    points
}

/// A parent's lines: its children's, simplified to the parent's scale. Lines smaller than that
/// scale (a closed ring around a bump) are left out.
fn simplified_parent(
    pyramid: &TerrainPyramid,
    node: &TileNode,
    children: &[Arc<TileContours>],
) -> TileContours {
    let tolerance = 0.5 * pyramid.layout.spacing * f64::from(1u32 << node.level);
    let mut lines = Vec::new();
    for child in children {
        for run in &child.lines {
            let points: Vec<[f64; 2]> = child.line_points(run).collect();
            if extent(&points) < tolerance {
                continue;
            }
            lines.push((run.level, simplify(&points, tolerance)));
        }
    }
    TileContours::from_lines(tile_corner(pyramid, node), lines)
}

fn extent(points: &[[f64; 2]]) -> f64 {
    let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
    for p in points {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    (hi[0] - lo[0]).max(hi[1] - lo[1])
}

/// Douglas–Peucker: the fewest points that keep the line within `tolerance` of the original. The
/// ends are kept, so a line still meets its neighbour at the tile border.
pub fn simplify(points: &[[f64; 2]], tolerance: f64) -> Vec<[f64; 2]> {
    if points.len() <= 2 {
        return points.to_vec();
    }
    let mut keep = vec![false; points.len()];
    keep[0] = true;
    keep[points.len() - 1] = true;
    let mut stack = vec![(0usize, points.len() - 1)];
    while let Some((a, b)) = stack.pop() {
        let (mut far, mut far_d) = (a, 0.0);
        for (i, p) in points.iter().enumerate().take(b).skip(a + 1) {
            let d = distance_to_segment(*p, points[a], points[b]);
            if d > far_d {
                (far, far_d) = (i, d);
            }
        }
        if far_d > tolerance {
            keep[far] = true;
            stack.push((a, far));
            stack.push((far, b));
        }
    }
    points
        .iter()
        .zip(keep)
        .filter_map(|(p, k)| k.then_some(*p))
        .collect()
}

fn distance_to_segment(p: [f64; 2], a: [f64; 2], b: [f64; 2]) -> f64 {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len2 = dx * dx + dy * dy;
    let t = if len2 > 0.0 {
        (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
    } else {
        0.0
    };
    (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
}

/// Intermediate lines show while the camera is close enough that a metre of plan takes at least
/// this many pixels per metre of interval: farther, only the index lines (F21-02).
const INTERMEDIATE_MAX_METRES_PER_PX_PER_INTERVAL: f64 = 0.8;

/// Whether a tile at `distance` metres from the eye shows its intermediate lines.
pub fn shows_intermediate(distance: f64, pixels_per_radian: f64, interval_m: f64) -> bool {
    let metres_per_px = distance.max(1e-3) / pixels_per_radian.max(1e-6);
    metres_per_px <= INTERMEDIATE_MAX_METRES_PER_PX_PER_INTERVAL * interval_m
}

/// Bytes of one segment for the GPU: both ends (x, y, z) and whether it is an index line.
pub const SEGMENT_BYTES: usize = 28;

/// The GPU instances of a tile: its segments with ends relative to `origin` (subtracted in
/// `f64`), index lines first. Heights are the level's raised by `lift_m`, the vertical error of
/// the terrain mesh drawn with this tile, so the line is never under it. Returns the bytes and
/// how many index and intermediate segments they hold.
pub fn gpu_segments(
    tile: &TileContours,
    settings: &ContourSettings,
    origin: P2,
    lift_m: f64,
) -> (Vec<u8>, u32, u32) {
    let mut index = Vec::new();
    let mut intermediate = Vec::new();
    for line in &tile.lines {
        let is_index = settings.is_index(line.level);
        let z = (line.level as f64 * settings.interval_m + lift_m) as f32;
        let target = if is_index {
            &mut index
        } else {
            &mut intermediate
        };
        let points: Vec<[f64; 2]> = tile.line_points(line).collect();
        for w in points.windows(2) {
            let mut bytes = [0u8; SEGMENT_BYTES];
            let values = [
                (w[0][0] - origin.x) as f32,
                (w[0][1] - origin.y) as f32,
                z,
                (w[1][0] - origin.x) as f32,
                (w[1][1] - origin.y) as f32,
                z,
                if is_index { 1.0 } else { 0.0 },
            ];
            for (k, v) in values.iter().enumerate() {
                bytes[k * 4..k * 4 + 4].copy_from_slice(&v.to_le_bytes());
            }
            target.extend_from_slice(&bytes);
        }
    }
    let (n_index, n_inter) = (
        (index.len() / SEGMENT_BYTES) as u32,
        (intermediate.len() / SEGMENT_BYTES) as u32,
    );
    index.extend_from_slice(&intermediate);
    (index, n_index, n_inter)
}

/// The contours a view draws: the set, the user's settings, and whether missing tiles are traced
/// on the spot (a capture, a test) or left for the background.
#[derive(Clone, Debug)]
pub struct ContourOverlay {
    pub set: Arc<ContourSet>,
    pub settings: ContourSettings,
    pub trace_now: bool,
}

impl ContourOverlay {
    fn tile(&self, t: &Terrain, node: u32) -> Option<Arc<TileContours>> {
        if self.trace_now {
            self.set.tile(t, node)
        } else {
            self.set.ready(node)
        }
    }
}

/// The painter's contours: lines over the terrain and the labels of the index lines.
#[derive(Clone, Debug, Default)]
pub struct PainterContours {
    pub prims: Vec<Prim>,
    pub labels: Vec<Etiqueta>,
}

/// Triangles of the painter's cut of the pyramid that sizes the contour tiles it draws.
const PAINTER_TILE_BUDGET: usize = 400_000;

/// The contour colour, linear: a dark earth brown that reads on every ramp.
pub const LINE_COLOUR: [f32; 3] = [0.16, 0.10, 0.05];
pub const INDEX_OPACITY: f32 = 0.9;
pub const INTERMEDIATE_OPACITY: f32 = 0.5;
pub const INDEX_WIDTH_PX: f32 = 1.6;
pub const INTERMEDIATE_WIDTH_PX: f32 = 0.9;

/// The painter's contour lines and labels for `cam`: the tiles the camera would choose, their
/// lines projected like the terrain (`to_local` applies the origin and the exaggeration), none
/// inside the works window.
pub fn painter_lines(
    overlay: &ContourOverlay,
    t: &Terrain,
    cam: &Camera,
    origin: P2,
    pr: &Proyector,
    to_local: &dyn Fn(P3) -> [f64; 3],
    window: Option<&WorksMask>,
) -> PainterContours {
    let Some(pyramid) = t.pyramid() else {
        return PainterContours::default();
    };
    let view =
        crate::terrain_tiles::lod_view(cam, origin, crate::terrain_tiles::TERRAIN_TOLERANCE_PX);
    let settings = overlay.settings;
    let mut out = PainterContours::default();
    let nodes: Vec<u32> = pyramid
        .select_tiles(&view, PAINTER_TILE_BUDGET)
        .iter()
        .map(|s| s.node)
        .collect();
    for &node in &nodes {
        let Some(tile) = overlay.tile(t, node) else {
            continue;
        };
        let bounds = pyramid.nodes()[node as usize].bounds;
        let near = shows_intermediate(
            bounds.distance_to(view.eye),
            view.pixels_per_radian,
            settings.interval_m,
        );
        for line in &tile.lines {
            let is_index = settings.is_index(line.level);
            if !is_index && !near {
                continue;
            }
            let z = line.level as f64 * settings.interval_m;
            let (width, alpha) = if is_index {
                (INDEX_WIDTH_PX, INDEX_OPACITY)
            } else {
                (INTERMEDIATE_WIDTH_PX, INTERMEDIATE_OPACITY)
            };
            let points: Vec<[f64; 2]> = tile.line_points(line).collect();
            for w in points.windows(2) {
                let mid = [
                    (w[0][0] + w[1][0]) * 0.5 - origin.x,
                    (w[0][1] + w[1][1]) * 0.5 - origin.y,
                ];
                if window.is_some_and(|m| m.contains(mid)) {
                    continue;
                }
                let a = to_local(P3::new(w[0][0], w[0][1], z));
                let b = to_local(P3::new(w[1][0], w[1][1], z));
                let Some((sa, sb)) = pr.project_segment(a, b) else {
                    continue;
                };
                out.prims.push(Prim::Line {
                    a: sa,
                    b: sb,
                    w: width,
                    color: [LINE_COLOUR[0], LINE_COLOUR[1], LINE_COLOUR[2], alpha],
                    depth: ((pr.depth(a) + pr.depth(b)) * 0.5) as f32,
                });
            }
        }
    }
    if settings.labels {
        out.labels = labels(overlay, t, &nodes, cam.viewport, pr, to_local, window);
    }
    out
}

/// Screen pixels between two labels along a line.
const LABEL_SPACING_PX: f64 = 320.0;
const LABEL_FIRST_AFTER_PX: f64 = 40.0;
/// The box a label takes on screen, to keep them apart.
const LABEL_BOX_PX: [f32; 2] = [46.0, 16.0];
/// Most labels on screen at once.
pub const MAX_LABELS: usize = 60;

/// The elevation labels of the index lines of `nodes` on screen: one every
/// [`LABEL_SPACING_PX`] along each line, none overlapping another, none off screen or in the
/// works window, at most [`MAX_LABELS`].
pub fn labels(
    overlay: &ContourOverlay,
    t: &Terrain,
    nodes: &[u32],
    viewport: [f32; 2],
    pr: &Proyector,
    to_local: &dyn Fn(P3) -> [f64; 3],
    window: Option<&WorksMask>,
) -> Vec<Etiqueta> {
    let settings = overlay.settings;
    let mut placed: Vec<Etiqueta> = Vec::new();
    for &node in nodes {
        let Some(tile) = overlay.tile(t, node) else {
            continue;
        };
        for line in tile.lines.iter().filter(|l| settings.is_index(l.level)) {
            let z = line.level as f64 * settings.interval_m;
            // The first label after a short run: far away a tile, and so a line, may span less
            // than the spacing on screen.
            let mut run = LABEL_SPACING_PX - LABEL_FIRST_AFTER_PX;
            let mut previous: Option<[f32; 2]> = None;
            for p in tile.line_points(line) {
                let Some((screen, depth)) = pr.proyectar(to_local(P3::new(p[0], p[1], z))) else {
                    previous = None;
                    continue;
                };
                if let Some(q) = previous {
                    run += f64::from((screen[0] - q[0]).hypot(screen[1] - q[1]));
                }
                previous = Some(screen);
                if run < LABEL_SPACING_PX {
                    continue;
                }
                let on_screen = screen[0] > LABEL_BOX_PX[0]
                    && screen[1] > LABEL_BOX_PX[1]
                    && screen[0] < viewport[0] - LABEL_BOX_PX[0]
                    && screen[1] < viewport[1] - LABEL_BOX_PX[1];
                let local = to_local(P3::new(p[0], p[1], z));
                let in_window = window.is_some_and(|m| m.contains([local[0], local[1]]));
                let clear = placed.iter().all(|l| {
                    (l.pos[0] - screen[0]).abs() > LABEL_BOX_PX[0]
                        || (l.pos[1] - screen[1]).abs() > LABEL_BOX_PX[1]
                });
                if on_screen && !in_window && clear {
                    placed.push(Etiqueta {
                        pos: screen,
                        texto: settings.label(line.level),
                        seleccion: false,
                        depth: depth as f32,
                    });
                    run = 0.0;
                    if placed.len() >= MAX_LABELS {
                        return placed;
                    }
                }
            }
        }
    }
    placed
}

#[cfg(test)]
mod tests;
