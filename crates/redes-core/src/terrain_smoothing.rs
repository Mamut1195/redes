//! «Vista suavizada» (F21-05): a smoother *displayed* mesh for sparse surveys. Presentation only
//! (D4, D21): `z_at`, the profile, `validar`, the quantities, the exports, the contours and the
//! «Densidad» layer read the surveyed TIN, never this.
//!
//! Scheme: curved point-normal triangles in height only (PN triangles, Vlachos et al. 2001, with
//! the control points moved vertically instead of along the normal), evaluated on the CPU per
//! leaf tile when it is built for the GPU:
//!
//! - Every surveyed vertex keeps its position and its normal: the patch interpolates them.
//! - A TIN edge is split in segments of about [`SEGMENT_M`] when it is longer than
//!   [`MIN_SPLIT_EDGE_M`] (dense surveys stay as they are). Its points depend on the edge alone,
//!   so both triangles share them: no cracks.
//! - Breaklines (and every constraint: outline, holes) stay straight in 3D: no smoothing across
//!   them. Edges on the border of the leaf (the outline, a hole, the neighbouring tile) are not
//!   split at all, so a smoothed tile meets an unsmoothed neighbour, or the outline, exactly as
//!   before.
//! - The displayed height never leaves the surveyed triangle's plane by more than
//!   [`offset_bound`]: 5 % of the triangle's longest side, at most 2 m.

use std::collections::{HashMap, HashSet};

use crate::geom::P2;
use crate::terrain::Terrain;
use crate::terrain::lod::{SelectedTile, TerrainPyramid};
use crate::terrain_tiles::{
    self, INDEX_BYTES, PackedNormal, TILE_VERTEX_BYTES, TerrainShading, TileChunk,
};

/// Edges shorter than this, in plan, are drawn as surveyed.
pub const MIN_SPLIT_EDGE_M: f64 = 10.0;
/// Length the split edges aim at, in plan.
pub const SEGMENT_M: f64 = 5.0;
/// At most this many segments per edge, so a triangle gives at most 64.
pub const MAX_SEGMENTS: u32 = 8;
/// The displayed surface stays within this fraction of a triangle's longest side of its plane…
pub const MAX_OFFSET_FRACTION: f64 = 0.05;
/// …and never further than this, in metres.
pub const MAX_OFFSET_M: f64 = 2.0;
/// A normal this close to horizontal gives no usable slope.
const MIN_NORMAL_Z: f64 = 0.05;

/// Segments an edge of this plan length is split into (1: not split).
pub fn edge_segments(plan_length_m: f64) -> u32 {
    if plan_length_m.is_nan() || plan_length_m <= MIN_SPLIT_EDGE_M {
        return 1;
    }
    ((plan_length_m / SEGMENT_M).ceil() as u32).clamp(2, MAX_SEGMENTS)
}

/// Largest vertical distance, in metres, between the displayed surface and the plane of a
/// surveyed triangle (or edge) whose longest side is `longest_side_m`.
pub fn offset_bound(longest_side_m: f64) -> f64 {
    (MAX_OFFSET_FRACTION * longest_side_m).clamp(0.0, MAX_OFFSET_M)
}

/// A leaf tile, smoothed: vertices (surveyed ones flagged) and triangles.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmoothMesh {
    pub vertices: Vec<SmoothVertex>,
    pub triangles: Vec<[u32; 3]>,
    /// Surveyed triangles that were split.
    pub split_triangles: usize,
    /// Largest vertical distance from the surveyed plane actually used, metres.
    pub max_offset_m: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SmoothVertex {
    /// Projected coordinates and height (no origin subtracted).
    pub position: [f64; 3],
    pub normal: PackedNormal,
    /// The TIN vertex this is, for the surveyed ones.
    pub tin_vertex: Option<u32>,
}

/// How a TIN edge is drawn inside a smoothed tile.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum EdgeKind {
    Curved,
    /// A breakline, the outline or a hole: split, but straight.
    Straight,
    /// On the border of the tile: not split, so it meets the neighbour as before.
    Kept,
}

#[derive(Clone, Copy, Debug)]
struct Corner {
    v: u32,
    p: [f64; 3],
    normal: [f64; 3],
    packed: PackedNormal,
    wedge: u16,
}

impl Corner {
    /// Rise of the corner's tangent plane over the plan step towards `to`.
    fn rise_towards(&self, to: &Corner) -> f64 {
        let nz = self.normal[2].max(MIN_NORMAL_Z);
        let (gx, gy) = (-self.normal[0] / nz, -self.normal[1] / nz);
        gx * (to.p[0] - self.p[0]) + gy * (to.p[1] - self.p[1])
    }
}

fn plan_length(a: &Corner, b: &Corner) -> f64 {
    (b.p[0] - a.p[0]).hypot(b.p[1] - a.p[1])
}

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
enum VertexKey {
    Tin(u32, u16),
    New([u64; 3], PackedNormal),
}

#[derive(Default)]
struct MeshBuilder {
    mesh: SmoothMesh,
    index: HashMap<VertexKey, u32>,
}

impl MeshBuilder {
    fn corner(&mut self, c: &Corner) -> u32 {
        let SmoothMesh { vertices, .. } = &mut self.mesh;
        *self
            .index
            .entry(VertexKey::Tin(c.v, c.wedge))
            .or_insert_with(|| {
                vertices.push(SmoothVertex {
                    position: c.p,
                    normal: c.packed,
                    tin_vertex: Some(c.v),
                });
                (vertices.len() - 1) as u32
            })
    }

    fn point(&mut self, position: [f64; 3], normal: [f64; 3]) -> u32 {
        let packed = terrain_tiles::encode_normal(normal);
        let SmoothMesh { vertices, .. } = &mut self.mesh;
        *self
            .index
            .entry(VertexKey::New(position.map(f64::to_bits), packed))
            .or_insert_with(|| {
                vertices.push(SmoothVertex {
                    position,
                    normal: packed,
                    tin_vertex: None,
                });
                (vertices.len() - 1) as u32
            })
    }
}

/// One surveyed triangle as a height patch: corners counter-clockwise as the TIN has them, edge
/// `k` from corner `k` to corner `k + 1`.
struct Patch {
    corners: [Corner; 3],
    kinds: [EdgeKind; 3],
    segments: [u32; 3],
    /// The two inner control heights of each edge: near its start, near its end.
    controls: [[f64; 2]; 3],
    centre: f64,
    edge_normals: [[f64; 3]; 3],
    bound: f64,
}

impl Patch {
    fn new(corners: [Corner; 3], kinds: [EdgeKind; 3]) -> Patch {
        let segments = std::array::from_fn(|k| match kinds[k] {
            EdgeKind::Kept => 1,
            _ => edge_segments(plan_length(&corners[k], &corners[(k + 1) % 3])),
        });
        let controls = std::array::from_fn(|k| {
            let (s, e) = (&corners[k], &corners[(k + 1) % 3]);
            match kinds[k] {
                EdgeKind::Curved => [
                    s.p[2] + s.rise_towards(e) / 3.0,
                    e.p[2] + e.rise_towards(s) / 3.0,
                ],
                _ => [
                    s.p[2] + (e.p[2] - s.p[2]) / 3.0,
                    e.p[2] + (s.p[2] - e.p[2]) / 3.0,
                ],
            }
        });
        let edges_mean = controls.iter().flatten().sum::<f64>() / 6.0;
        let corners_mean = corners.iter().map(|c| c.p[2]).sum::<f64>() / 3.0;
        let longest = (0..3)
            .map(|k| plan_length(&corners[k], &corners[(k + 1) % 3]))
            .fold(0.0, f64::max);
        Patch {
            corners,
            kinds,
            segments,
            controls,
            centre: edges_mean + (edges_mean - corners_mean) / 2.0,
            edge_normals: std::array::from_fn(|k| {
                edge_normal(&corners[k], &corners[(k + 1) % 3], kinds[k])
            }),
            bound: offset_bound(longest),
        }
    }

    fn is_split(&self) -> bool {
        self.segments.iter().any(|&n| n > 1)
    }

    /// The point `k` of `n` along edge `e` from its start, the same from both of its triangles:
    /// it is evaluated from the edge's lower vertex id.
    fn edge_point(&self, b: &mut MeshBuilder, e: usize, k: u32, n: u32, offset: &mut f64) -> u32 {
        let (start, end) = (&self.corners[e], &self.corners[(e + 1) % 3]);
        if k == 0 {
            return b.corner(start);
        }
        if k == n {
            return b.corner(end);
        }
        let (lo, hi, s) = if start.v < end.v {
            (start, end, k)
        } else {
            (end, start, n - k)
        };
        let t = f64::from(s) / f64::from(n);
        let along = |i: usize| lo.p[i] + (hi.p[i] - lo.p[i]) * t;
        let linear = along(2);
        let z = match self.kinds[e] {
            EdgeKind::Curved => {
                let (c1, c2) = (
                    lo.p[2] + lo.rise_towards(hi) / 3.0,
                    hi.p[2] + hi.rise_towards(lo) / 3.0,
                );
                let u = 1.0 - t;
                let cubic = u * u * u * lo.p[2]
                    + 3.0 * u * u * t * c1
                    + 3.0 * u * t * t * c2
                    + t * t * t * hi.p[2];
                let bound = offset_bound(plan_length(lo, hi));
                linear + (cubic - linear).clamp(-bound, bound)
            }
            _ => linear,
        };
        *offset = offset.max((z - linear).abs());
        let mid = edge_normal(lo, hi, self.kinds[e]);
        let u = 1.0 - t;
        let normal: [f64; 3] =
            std::array::from_fn(|i| lo.normal[i] * u * u + hi.normal[i] * t * t + mid[i] * u * t);
        b.point([along(0), along(1), z], normal)
    }

    /// An inside point at barycentric weights `w` (summing to 1) of corners 0, 1 and 2.
    fn inside_point(&self, b: &mut MeshBuilder, w: [f64; 3], offset: &mut f64) -> u32 {
        let [a, bb, c] = &self.corners;
        let at = |i: usize| a.p[i] * w[0] + bb.p[i] * w[1] + c.p[i] * w[2];
        let linear = at(2);
        let [ab, bc, ca] = self.controls;
        let cubic = a.p[2] * w[0].powi(3)
            + bb.p[2] * w[1].powi(3)
            + c.p[2] * w[2].powi(3)
            + 3.0
                * (ab[0] * w[0] * w[0] * w[1]
                    + ab[1] * w[0] * w[1] * w[1]
                    + bc[0] * w[1] * w[1] * w[2]
                    + bc[1] * w[1] * w[2] * w[2]
                    + ca[0] * w[2] * w[2] * w[0]
                    + ca[1] * w[2] * w[0] * w[0])
            + 6.0 * self.centre * w[0] * w[1] * w[2];
        let z = linear + (cubic - linear).clamp(-self.bound, self.bound);
        *offset = offset.max((z - linear).abs());
        let [h0, h1, h2] = self.edge_normals;
        let normal: [f64; 3] = std::array::from_fn(|i| {
            a.normal[i] * w[0] * w[0]
                + bb.normal[i] * w[1] * w[1]
                + c.normal[i] * w[2] * w[2]
                + h0[i] * w[0] * w[1]
                + h1[i] * w[1] * w[2]
                + h2[i] * w[2] * w[0]
        });
        b.point([at(0), at(1), z], normal)
    }

    /// Adds the triangle, split or as it is.
    fn emit(&self, b: &mut MeshBuilder) {
        let mut offset = 0.0;
        if !self.is_split() {
            let tri = self.corners.map(|c| b.corner(&c));
            b.mesh.triangles.push(tri);
            return;
        }
        let m = self.segments.iter().copied().max().unwrap_or(1);
        if self.segments.iter().all(|&n| n == m) {
            self.emit_regular(b, m, &mut offset);
        } else {
            self.emit_stitched(b, m.max(3), &mut offset);
        }
        b.mesh.split_triangles += 1;
        b.mesh.max_offset_m = b.mesh.max_offset_m.max(offset);
    }

    /// The point at integer weights `w` (summing to `m`) of a triangle whose edges all have `m`
    /// segments.
    fn grid_point(&self, b: &mut MeshBuilder, w: [u32; 3], m: u32, offset: &mut f64) -> u32 {
        match w.iter().position(|&x| x == 0) {
            Some(zero) => {
                let e = (zero + 1) % 3;
                self.edge_point(b, e, w[(e + 1) % 3], m, offset)
            }
            None => self.inside_point(b, w.map(|x| f64::from(x) / f64::from(m)), offset),
        }
    }

    fn emit_regular(&self, b: &mut MeshBuilder, m: u32, offset: &mut f64) {
        let mut ids: HashMap<[u32; 3], u32> = HashMap::new();
        for w0 in 0..=m {
            for w1 in 0..=m - w0 {
                let w = [w0, w1, m - w0 - w1];
                let id = self.grid_point(b, w, m, offset);
                ids.insert(w, id);
            }
        }
        for tri in grid_triangles(m) {
            b.mesh.triangles.push(tri.map(|w| ids[&w]));
        }
    }

    /// Edges with different segment counts: the inner points of a grid of `m` per side, and a
    /// strip along each edge stitching its own points to the inner ones.
    fn emit_stitched(&self, b: &mut MeshBuilder, m: u32, offset: &mut f64) {
        let mut inner: HashMap<[u32; 3], u32> = HashMap::new();
        for w0 in 1..m {
            for w1 in 1..m - w0 {
                let w = [w0, w1, m - w0 - w1];
                let id = self.inside_point(b, w.map(|x| f64::from(x) / f64::from(m)), offset);
                inner.insert(w, id);
            }
        }
        for tri in grid_triangles(m) {
            if tri.iter().all(|w| inner.contains_key(w)) {
                b.mesh.triangles.push(tri.map(|w| inner[&w]));
            }
        }
        for e in 0..3 {
            let n = self.segments[e];
            let outer: Vec<u32> = (0..=n)
                .map(|k| self.edge_point(b, e, k, n, offset))
                .collect();
            let side: Vec<u32> = (0..=m - 3)
                .map(|s| {
                    let mut w = [1u32; 3];
                    w[e] = m - 2 - s;
                    w[(e + 1) % 3] = 1 + s;
                    inner[&w]
                })
                .collect();
            stitch(b, &outer, &side);
        }
    }
}

/// The normal of the middle of an edge (PN triangles): the mean of its ends, mirrored across the
/// plane normal to the edge on curved edges so the shading bends with the surface.
fn edge_normal(s: &Corner, e: &Corner, kind: EdgeKind) -> [f64; 3] {
    let sum: [f64; 3] = std::array::from_fn(|i| s.normal[i] + e.normal[i]);
    let mirrored = if kind == EdgeKind::Curved {
        let d: [f64; 3] = std::array::from_fn(|i| e.p[i] - s.p[i]);
        let dd = d.iter().map(|v| v * v).sum::<f64>().max(1e-12);
        let v = 2.0 * (0..3).map(|i| d[i] * sum[i]).sum::<f64>() / dd;
        std::array::from_fn(|i| sum[i] - v * d[i])
    } else {
        sum
    };
    let len = mirrored.iter().map(|v| v * v).sum::<f64>().sqrt();
    if len < 1e-12 {
        return [0.0, 0.0, 1.0];
    }
    mirrored.map(|v| v / len)
}

/// The triangles of a regular grid with `m` segments per side, as integer weights, wound like the
/// triangle itself.
fn grid_triangles(m: u32) -> Vec<[[u32; 3]; 3]> {
    let mut out = Vec::with_capacity((m * m) as usize);
    for a in 1..=m {
        for bw in 0..=m - a {
            let c = m - a - bw;
            out.push([[a, bw, c], [a - 1, bw + 1, c], [a - 1, bw, c + 1]]);
            if a >= 2 {
                out.push([
                    [a - 1, bw + 1, c],
                    [a - 2, bw + 1, c + 1],
                    [a - 1, bw, c + 1],
                ]);
            }
        }
    }
    out
}

/// Joins the points along an edge (`outer`, start to end) to the inner side that faces it (in the
/// same direction) with triangles wound like the surveyed one, advancing on whichever side is
/// behind along the edge.
fn stitch(b: &mut MeshBuilder, outer: &[u32], side: &[u32]) {
    let pos = |b: &MeshBuilder, v: u32| b.mesh.vertices[v as usize].position;
    let (start, end) = (pos(b, outer[0]), pos(b, outer[outer.len() - 1]));
    let dir = [end[0] - start[0], end[1] - start[1]];
    let len2 = (dir[0] * dir[0] + dir[1] * dir[1]).max(1e-12);
    let along = |b: &MeshBuilder, v: u32| {
        let p = pos(b, v);
        ((p[0] - start[0]) * dir[0] + (p[1] - start[1]) * dir[1]) / len2
    };
    let (mut i, mut j) = (0, 0);
    while i + 1 < outer.len() || j + 1 < side.len() {
        let advance_outer = if j + 1 >= side.len() {
            true
        } else if i + 1 >= outer.len() {
            false
        } else {
            along(b, outer[i + 1]) <= along(b, side[j + 1])
        };
        if advance_outer {
            b.mesh.triangles.push([outer[i], outer[i + 1], side[j]]);
            i += 1;
        } else {
            b.mesh.triangles.push([outer[i], side[j + 1], side[j]]);
            j += 1;
        }
    }
}

fn edge_key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// The leaf tile `node`, smoothed; `None` if it is not a leaf or nothing in it needs smoothing
/// (every edge shorter than [`MIN_SPLIT_EDGE_M`]).
pub fn smooth_leaf(
    t: &Terrain,
    pyramid: &TerrainPyramid,
    shading: &TerrainShading,
    node: u32,
) -> Option<SmoothMesh> {
    smooth_triangles(t, shading, pyramid.leaf_triangle_ids(node)?)
}

/// The TIN triangles `ids` (one tile), smoothed; `None` when none is split.
pub fn smooth_triangles(t: &Terrain, shading: &TerrainShading, ids: &[u32]) -> Option<SmoothMesh> {
    let mut uses: HashMap<[u32; 2], u8> = HashMap::new();
    for &id in ids {
        let [a, b, c] = t.tris[id as usize];
        for (x, y) in [(a, b), (b, c), (c, a)] {
            let n = uses.entry(edge_key(x, y)).or_default();
            *n = n.saturating_add(1);
        }
    }
    let constraints: HashSet<[u32; 2]> =
        t.constraints.iter().map(|&[a, b]| edge_key(a, b)).collect();
    let kind = |a: u32, b: u32| {
        let key = edge_key(a, b);
        if uses.get(&key).copied().unwrap_or(0) < 2 {
            EdgeKind::Kept
        } else if constraints.contains(&key) {
            EdgeKind::Straight
        } else {
            EdgeKind::Curved
        }
    };
    let mut builder = MeshBuilder::default();
    for &id in ids {
        let tri = t.tris[id as usize];
        let corners = std::array::from_fn(|k| {
            let v = tri[k];
            let (packed, wedge) = shading.normal_at(t, v, tri[(k + 1) % 3], tri[(k + 2) % 3]);
            let p = t.points[v as usize];
            Corner {
                v,
                p: [p.e, p.n, p.z],
                normal: terrain_tiles::decode_normal(packed),
                packed,
                wedge,
            }
        });
        let kinds = std::array::from_fn(|k| kind(tri[k], tri[(k + 1) % 3]));
        Patch::new(corners, kinds).emit(&mut builder);
    }
    (builder.mesh.split_triangles > 0).then_some(builder.mesh)
}

/// How far the displayed surface of leaf `node` may lie over its surveyed triangles when smoothed:
/// the contours, traced on the TIN, rise this much so the smoothed ground never hides them.
pub fn smoothing_lift(t: &Terrain, pyramid: &TerrainPyramid, node: u32) -> f64 {
    let Some(ids) = pyramid.leaf_triangle_ids(node) else {
        return 0.0;
    };
    ids.iter()
        .map(|&id| {
            let c = t.tris[id as usize].map(|v| t.points[v as usize]);
            let longest = (0..3)
                .map(|k| {
                    let (a, b) = (c[k], c[(k + 1) % 3]);
                    (b.e - a.e).hypot(b.n - a.n)
                })
                .fold(0.0, f64::max);
            if edge_segments(longest) > 1 {
                offset_bound(longest)
            } else {
                0.0
            }
        })
        .fold(0.0, f64::max)
}

/// The smoothed leaf as GPU buffers, like [`terrain_tiles::tile_chunks`]: a surveyed vertex keeps
/// its position and normal, so it has exactly the bytes it has there.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct SmoothedTile {
    pub chunks: Vec<TileChunk>,
    pub triangles: usize,
    pub split_triangles: usize,
    pub max_offset_m: f64,
}

pub fn smoothed_tile_chunks(
    t: &Terrain,
    pyramid: &TerrainPyramid,
    shading: &TerrainShading,
    node: u32,
    origin: P2,
    max_buffer_bytes: u64,
) -> Option<SmoothedTile> {
    let mesh = smooth_leaf(t, pyramid, shading, node)?;
    let limit = (max_buffer_bytes / 4 * 4).max((3 * TILE_VERTEX_BYTES) as u64) as usize;
    let mut chunks = Vec::new();
    let mut chunk = TileChunk::default();
    let mut slots: HashMap<u32, u32> = HashMap::new();
    for tri in &mesh.triangles {
        let room = chunk.vertices.len() + 3 * TILE_VERTEX_BYTES <= limit
            && chunk.indices.len() + 3 * INDEX_BYTES <= limit;
        if !room {
            chunks.push(std::mem::take(&mut chunk));
            slots.clear();
        }
        for &v in tri {
            let next = slots.len() as u32;
            let slot = *slots.entry(v).or_insert_with(|| {
                chunk
                    .vertices
                    .extend_from_slice(&vertex_bytes(&mesh.vertices[v as usize], origin));
                next
            });
            chunk.indices.extend_from_slice(&slot.to_le_bytes());
        }
    }
    if !chunk.indices.is_empty() {
        chunks.push(chunk);
    }
    Some(SmoothedTile {
        chunks,
        triangles: mesh.triangles.len(),
        split_triangles: mesh.split_triangles,
        max_offset_m: mesh.max_offset_m,
    })
}

fn vertex_bytes(v: &SmoothVertex, origin: P2) -> [u8; TILE_VERTEX_BYTES] {
    let local = [
        (v.position[0] - origin.x) as f32,
        (v.position[1] - origin.y) as f32,
        v.position[2] as f32,
    ];
    let mut out = [0u8; TILE_VERTEX_BYTES];
    for (k, c) in local.iter().enumerate() {
        out[k * 4..k * 4 + 4].copy_from_slice(&c.to_le_bytes());
    }
    out[12..14].copy_from_slice(&v.normal[0].to_le_bytes());
    out[14..16].copy_from_slice(&v.normal[1].to_le_bytes());
    out
}

// ---------------------------------------------------------------------------------------------
// Which tiles the frame smooths

/// A smoothed leaf's key in the GPU tile cache: its node id with the high bit set (node ids stay
/// far below it), so the smoothed and the surveyed mesh of a tile are cached apart.
pub const SMOOTHED_BIT: u32 = 1 << 31;

pub fn smoothed_key(node: u32) -> u32 {
    node | SMOOTHED_BIT
}

/// The pyramid node of a cache key, smoothed or not.
pub fn node_of_key(key: u32) -> u32 {
    key & !SMOOTHED_BIT
}

pub fn is_smoothed_key(key: u32) -> bool {
    key & SMOOTHED_BIT != 0
}

/// What the display knows of a leaf's smoothed mesh.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SmoothedSize {
    /// Not built yet.
    Unknown,
    /// Every edge is short: the leaf is drawn as surveyed.
    NothingToSmooth,
    Triangles(usize),
}

/// The selection with its leaves smoothed where the triangle budget allows, nearest the pivot
/// first (the selection comes in that order, F21-12): a smoothed leaf replaces its surveyed
/// triangles by its smoothed ones only if the total stays within `budget`. A leaf not built yet
/// is asked for smoothed; until it arrives its surveyed mesh stands in. Parents never change.
pub fn choose_smoothed(
    pyramid: &TerrainPyramid,
    selected: &[SelectedTile],
    size: impl Fn(u32) -> SmoothedSize,
    budget: usize,
) -> Vec<SelectedTile> {
    let nodes = pyramid.nodes();
    let mut total: usize = selected
        .iter()
        .map(|s| nodes[s.node as usize].triangle_count)
        .sum();
    selected
        .iter()
        .map(|s| {
            let node = &nodes[s.node as usize];
            if !node.is_leaf() {
                return *s;
            }
            let smoothed = SelectedTile {
                node: smoothed_key(s.node),
                level: s.level,
            };
            match size(s.node) {
                SmoothedSize::Unknown => smoothed,
                SmoothedSize::NothingToSmooth => *s,
                SmoothedSize::Triangles(n) => {
                    let with = total - node.triangle_count + n;
                    if with <= budget {
                        total = with;
                        smoothed
                    } else {
                        *s
                    }
                }
            }
        })
        .collect()
}

#[cfg(test)]
mod tests;
