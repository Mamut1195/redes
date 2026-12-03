//! A window in the terrain around the works (F21-09): over the plan footprint of each structure
//! and along each pipe the ground is drawn translucent or left out ([`WorksStyle`]), so a buried
//! intake, chamber or plant shows.
//!
//! Presentation only (D4, D21): the terrain, `z_at`, the profile and `validar` never see it, and
//! nothing is dug: no excavation volume, slope or floor is drawn or computed. Footprints come
//! from what is drawn for each object (its baked piece or its parametric one) and the pipe's
//! outside diameter, plus the user's margin.

use std::collections::HashMap;

use crate::model::{ElementId, Link, Node, Project};
use crate::view::Layers;

/// Which works the terrain leaves visible.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorksVisible {
    #[default]
    None,
    /// The selected object and what it connects to: its pipes, or the ends of a pipe.
    AroundSelection,
    All,
}

impl WorksVisible {
    pub const ALL: [WorksVisible; 3] = [
        WorksVisible::None,
        WorksVisible::AroundSelection,
        WorksVisible::All,
    ];

    /// The name of the command line and the keys.
    pub fn name(self) -> &'static str {
        match self {
            WorksVisible::None => "no",
            WorksVisible::AroundSelection => "seleccion",
            WorksVisible::All => "todas",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorksVisible::None => "No",
            WorksVisible::AroundSelection => "Selección",
            WorksVisible::All => "Todas",
        }
    }

    pub fn from_name(name: &str) -> Option<WorksVisible> {
        match name {
            "selección" => Some(WorksVisible::AroundSelection),
            _ => WorksVisible::ALL.into_iter().find(|w| w.name() == name),
        }
    }
}

/// Margin around each footprint when the user has not chosen one.
pub const DEFAULT_MARGIN_M: f64 = 1.0;
pub const MAX_MARGIN_M: f64 = 20.0;

/// The plan extent of what is drawn for a node, in the node's frame before its rotation.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PieceExtent {
    pub lo: [f64; 2],
    pub hi: [f64; 2],
    pub rotation_deg: f64,
}

/// A rectangle in plan, in project-local metres (the origin subtracted in `f64`, docs/15).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Footprint {
    pub centre: [f64; 2],
    /// Unit direction of the long side.
    pub axis: [f64; 2],
    pub half_length: f64,
    pub half_width: f64,
}

impl Footprint {
    pub fn contains(&self, p: [f64; 2]) -> bool {
        let d = [p[0] - self.centre[0], p[1] - self.centre[1]];
        let along = d[0] * self.axis[0] + d[1] * self.axis[1];
        let across = -d[0] * self.axis[1] + d[1] * self.axis[0];
        along.abs() <= self.half_length && across.abs() <= self.half_width
    }

    pub fn corners(&self) -> [[f64; 2]; 4] {
        let [ax, ay] = self.axis;
        let (l, w) = (self.half_length, self.half_width);
        let [cx, cy] = self.centre;
        [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
            .map(|(a, b)| [cx + a * l * ax - b * w * ay, cy + a * l * ay + b * w * ax])
    }
}

/// The footprints of the works `scope` leaves visible, each grown by `margin_m`. `extents` gives
/// the baked pieces; a node without one takes its parametric piece.
pub fn footprints(
    p: &Project,
    layers: Layers,
    scope: WorksVisible,
    selected: Option<&str>,
    margin_m: f64,
    extents: &HashMap<ElementId, PieceExtent>,
) -> Vec<Footprint> {
    let margin = if margin_m.is_finite() {
        margin_m.clamp(0.0, MAX_MARGIN_M)
    } else {
        DEFAULT_MARGIN_M
    };
    let (nodes, links) = works_in_scope(p, layers, scope, selected);
    let mut out: Vec<Footprint> = nodes
        .into_iter()
        .filter_map(|n| node_footprint(p, n, extents.get(&n.id), margin))
        .collect();
    for l in links {
        out.extend(trench(p, l, margin));
    }
    out
}

fn works_in_scope<'a>(
    p: &'a Project,
    layers: Layers,
    scope: WorksVisible,
    selected: Option<&str>,
) -> (Vec<&'a Node>, Vec<&'a Link>) {
    let node_shown =
        |n: &Node| !n.deleted && layers.nodos && crate::scene3d::family_visible(&n.family, layers);
    let link_shown = |l: &Link| !l.deleted && link_layer_on(l, layers);
    match scope {
        WorksVisible::None => (Vec::new(), Vec::new()),
        WorksVisible::All => (
            p.nodes.iter().filter(|n| node_shown(n)).collect(),
            p.links.iter().filter(|l| link_shown(l)).collect(),
        ),
        WorksVisible::AroundSelection => {
            let Some(code) = selected else {
                return (Vec::new(), Vec::new());
            };
            if let Some(n) = p.node_by_code(code) {
                let links = p
                    .links
                    .iter()
                    .filter(|l| link_shown(l) && (l.from == n.id || l.to == n.id))
                    .collect();
                let nodes = node_shown(n).then_some(n).into_iter().collect();
                (nodes, links)
            } else if let Some(l) = p.link_by_code(code) {
                let ends = p
                    .nodes
                    .iter()
                    .filter(|n| node_shown(n) && (n.id == l.from || n.id == l.to))
                    .collect();
                (ends, link_shown(l).then_some(l).into_iter().collect())
            } else {
                (Vec::new(), Vec::new())
            }
        }
    }
}

/// The painter's layer rule for pipes: water under «agua», the rest under «alcantarillado».
fn link_layer_on(l: &Link, layers: Layers) -> bool {
    if l.family.starts_with("agua") {
        layers.agua
    } else {
        layers.alcantarillado
    }
}

fn node_footprint(
    p: &Project,
    n: &Node,
    baked: Option<&PieceExtent>,
    margin: f64,
) -> Option<Footprint> {
    let extent = baked.copied().or_else(|| parametric_extent(p, n))?;
    let mid = [
        (extent.lo[0] + extent.hi[0]) * 0.5,
        (extent.lo[1] + extent.hi[1]) * 0.5,
    ];
    let (sin, cos) = extent.rotation_deg.to_radians().sin_cos();
    Some(Footprint {
        centre: [
            n.pos.x - p.origin.x + mid[0] * cos - mid[1] * sin,
            n.pos.y - p.origin.y + mid[0] * sin + mid[1] * cos,
        ],
        axis: [cos, sin],
        half_length: (extent.hi[0] - extent.lo[0]) * 0.5 + margin,
        half_width: (extent.hi[1] - extent.lo[1]) * 0.5 + margin,
    })
}

fn parametric_extent(p: &Project, n: &Node) -> Option<PieceExtent> {
    let (lo, hi) = crate::view::pieza_con_detalle(p, n, 1).bbox();
    (lo[0] <= hi[0] && lo[1] <= hi[1]).then(|| PieceExtent {
        lo: [f64::from(lo[0]), f64::from(lo[1])],
        hi: [f64::from(hi[0]), f64::from(hi[1])],
        rotation_deg: 0.0,
    })
}

/// The trench of a pipe: one rectangle per segment of its path, as wide as the pipe's outside
/// diameter (none when the source did not give the DN) plus the margin on each side.
fn trench(p: &Project, l: &Link, margin: f64) -> Vec<Footprint> {
    let half_pipe = if l.drawn_as_line() {
        0.0
    } else {
        l.diametro_exterior_m() * 0.5
    };
    let half_width = half_pipe + margin;
    l.path
        .windows(2)
        .filter_map(|w| {
            let a = [w[0].x - p.origin.x, w[0].y - p.origin.y];
            let b = [w[1].x - p.origin.x, w[1].y - p.origin.y];
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let length = dx.hypot(dy);
            (length > 1e-9).then(|| Footprint {
                centre: [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
                axis: [dx / length, dy / length],
                half_length: length * 0.5 + margin,
                half_width,
            })
        })
        .collect()
}

/// How the terrain shows over the works (F21-09b).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum WorksStyle {
    /// The ground stays as a faint reference and the works show through it.
    #[default]
    Translucent,
    /// The ground is left out: the canvas shows through the hole.
    Hole,
}

impl WorksStyle {
    pub const ALL: [WorksStyle; 2] = [WorksStyle::Translucent, WorksStyle::Hole];

    pub fn name(self) -> &'static str {
        match self {
            WorksStyle::Translucent => "translucido",
            WorksStyle::Hole => "hueco",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            WorksStyle::Translucent => "Translúcido",
            WorksStyle::Hole => "Hueco",
        }
    }

    pub fn from_name(name: &str) -> Option<WorksStyle> {
        match name {
            "translúcido" => Some(WorksStyle::Translucent),
            _ => WorksStyle::ALL.into_iter().find(|w| w.name() == name),
        }
    }
}

/// Opacity of the ground over the works in [`WorksStyle::Translucent`]: enough to read the
/// surface, little enough to read what is under it.
pub const TRANSLUCENT_ALPHA: f32 = 0.3;

/// The footprints as a signed distance field in plan, one byte per cell: [`EDGE_LEVEL`] on a
/// footprint's outline, more inside, less outside, [`LEVELS_PER_CELL`] steps per cell side. Read
/// with bilinear filtering its edge is the outline itself, not the stair steps of a grid of
/// inside/outside cells (F21-09c). The GPU samples it as a texture; the painter clips against the
/// footprints themselves.
#[derive(Clone, Debug, PartialEq)]
pub struct WorksMask {
    /// Corner of the first cell, project-local metres.
    pub min: [f64; 2],
    pub cell_m: f64,
    pub width: u32,
    pub height: u32,
    pub cells: Vec<u8>,
    footprints: Vec<Footprint>,
    buckets: Buckets,
}

/// The byte of the distance field on a footprint's outline.
pub const EDGE_LEVEL: u8 = 128;
/// Steps of the distance field per cell side.
pub const LEVELS_PER_CELL: f64 = 32.0;
/// Cells each way the field reaches before it saturates.
const FIELD_REACH_CELLS: f64 = 4.0;

/// The cell side the mask aims at: a narrow trench stays a trench.
pub const TARGET_CELL_M: f64 = 0.2;

impl WorksMask {
    /// The mask of `footprints` with no side over `max_side` cells (the cells grow instead);
    /// `None` without footprints.
    pub fn build(footprints: &[Footprint], max_side: u32) -> Option<WorksMask> {
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for c in footprints.iter().flat_map(Footprint::corners) {
            for k in 0..2 {
                lo[k] = lo[k].min(c[k]);
                hi[k] = hi[k].max(c[k]);
            }
        }
        if !(lo[0] <= hi[0] && lo[1] <= hi[1]) {
            return None;
        }
        let max_side = max_side.max(1);
        // The field needs room outside the outline to fall below the edge level.
        let pad_cells = FIELD_REACH_CELLS.min(f64::from(max_side) / 4.0);
        let usable = (f64::from(max_side) - 2.0 * pad_cells).max(1.0);
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(TARGET_CELL_M);
        let cell_m = TARGET_CELL_M.max(span / usable);
        let pad = pad_cells * cell_m;
        let (lo, hi) = ([lo[0] - pad, lo[1] - pad], [hi[0] + pad, hi[1] + pad]);
        let side = |s: f64| ((s / cell_m).ceil() as u32).clamp(1, max_side);
        let (width, height) = (side(hi[0] - lo[0]), side(hi[1] - lo[1]));
        let mut mask = WorksMask {
            min: lo,
            cell_m,
            width,
            height,
            cells: vec![0; width as usize * height as usize],
            footprints: footprints.to_vec(),
            buckets: Buckets::new(footprints, lo, hi),
        };
        for f in footprints {
            mask.raise_field(f);
        }
        Some(mask)
    }

    /// Raises the field to the signed distance to `f` in the cells within its reach. A footprint
    /// narrower than a cell is drawn a little wider, as wide as the cells can show it.
    fn raise_field(&mut self, f: &Footprint) {
        let shown = Footprint {
            half_length: f.half_length.max(0.75 * self.cell_m),
            half_width: f.half_width.max(0.75 * self.cell_m),
            ..*f
        };
        let reach = FIELD_REACH_CELLS * self.cell_m;
        let corners = Footprint {
            half_length: shown.half_length + reach,
            half_width: shown.half_width + reach,
            ..shown
        }
        .corners();
        let (y0, y1) = corners
            .iter()
            .fold((f64::MAX, f64::MIN), |(a, b), c| (a.min(c[1]), b.max(c[1])));
        let cell_index = |v: f64, min: f64, count: u32| {
            ((v - min) / self.cell_m)
                .floor()
                .clamp(0.0, f64::from(count) - 1.0) as u32
        };
        let first = cell_index(y0, self.min[1], self.height);
        let last = cell_index(y1, self.min[1], self.height);
        for row in first..=last {
            let ya = self.min[1] + f64::from(row) * self.cell_m;
            let Some((x0, x1)) = span_in_strip(&corners, ya, ya + self.cell_m) else {
                continue;
            };
            let y = ya + 0.5 * self.cell_m;
            for col in
                cell_index(x0, self.min[0], self.width)..=cell_index(x1, self.min[0], self.width)
            {
                let x = self.min[0] + (f64::from(col) + 0.5) * self.cell_m;
                let level = field_level(shown.signed_distance([x, y]) / self.cell_m);
                let cell = &mut self.cells[row as usize * self.width as usize + col as usize];
                *cell = (*cell).max(level);
            }
        }
    }

    /// The distance from `p` (project-local) to the outline of the works, positive inside, as the
    /// GPU reads it: the field with bilinear filtering, saturated a few cells away.
    pub fn distance_m(&self, p: [f64; 2]) -> f64 {
        let u = (p[0] - self.min[0]) / self.cell_m;
        let v = (p[1] - self.min[1]) / self.cell_m;
        if u < 0.0 || v < 0.0 || u > f64::from(self.width) || v > f64::from(self.height) {
            return -FIELD_REACH_CELLS * self.cell_m;
        }
        let level_at = |i: f64, j: f64| {
            let i = i.clamp(0.0, f64::from(self.width) - 1.0) as usize;
            let j = j.clamp(0.0, f64::from(self.height) - 1.0) as usize;
            f64::from(self.cells[j * self.width as usize + i])
        };
        let (fx, fy) = (u - 0.5, v - 0.5);
        let (i, j) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - i, fy - j);
        let below = level_at(i, j) * (1.0 - tx) + level_at(i + 1.0, j) * tx;
        let above = level_at(i, j + 1.0) * (1.0 - tx) + level_at(i + 1.0, j + 1.0) * tx;
        let level = below * (1.0 - ty) + above * ty;
        (level - f64::from(EDGE_LEVEL)) / LEVELS_PER_CELL * self.cell_m
    }

    /// `p` (project-local) is inside the window, as the GPU draws it.
    pub fn contains(&self, p: [f64; 2]) -> bool {
        self.distance_m(p) >= 0.0
    }

    /// The convex polygon `poly` (project-local plan, heights carried along) cut by the
    /// footprints into convex pieces outside all of them and pieces inside one. The painter
    /// draws the first as ground and the second as the window (F21-09d): a 30 m triangle crossed
    /// by a trench loses the trench, not the whole triangle.
    pub fn split_polygon(&self, poly: &[[f64; 3]]) -> PolygonSplit {
        let mut outside = vec![poly.to_vec()];
        let mut inside = Vec::new();
        for f in self.buckets.near(poly, &self.footprints) {
            let mut kept = Vec::new();
            for piece in outside {
                let mut rest = piece;
                for side in f.sides() {
                    let beyond = clip_to_half_plane(&rest, side.flipped());
                    if has_area(&beyond) {
                        kept.push(beyond);
                    }
                    rest = clip_to_half_plane(&rest, side);
                    if !has_area(&rest) {
                        break;
                    }
                }
                if has_area(&rest) {
                    inside.push(rest);
                }
            }
            outside = kept;
        }
        PolygonSplit { outside, inside }
    }
}

/// [`WorksMask::split_polygon`]'s convex pieces.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PolygonSplit {
    pub outside: Vec<Vec<[f64; 3]>>,
    pub inside: Vec<Vec<[f64; 3]>>,
}

/// The field's byte for a signed distance in cells.
fn field_level(distance_cells: f64) -> u8 {
    (f64::from(EDGE_LEVEL) + distance_cells * LEVELS_PER_CELL)
        .round()
        .clamp(0.0, 255.0) as u8
}

/// The points with `normal · (p − point) ≤ offset` in plan.
#[derive(Clone, Copy, Debug)]
struct HalfPlane {
    normal: [f64; 2],
    point: [f64; 2],
    offset: f64,
}

impl HalfPlane {
    fn excess(&self, p: [f64; 3]) -> f64 {
        self.normal[0] * (p[0] - self.point[0]) + self.normal[1] * (p[1] - self.point[1])
            - self.offset
    }

    fn flipped(self) -> HalfPlane {
        HalfPlane {
            normal: [-self.normal[0], -self.normal[1]],
            offset: -self.offset,
            ..self
        }
    }
}

impl Footprint {
    /// Distance from `p` to the rectangle's outline, positive inside.
    pub fn signed_distance(&self, p: [f64; 2]) -> f64 {
        let d = [p[0] - self.centre[0], p[1] - self.centre[1]];
        let along = (d[0] * self.axis[0] + d[1] * self.axis[1]).abs() - self.half_length;
        let across = (-d[0] * self.axis[1] + d[1] * self.axis[0]).abs() - self.half_width;
        let outside = along.max(0.0).hypot(across.max(0.0));
        let inside = along.max(across).min(0.0);
        -(outside + inside)
    }

    /// The rectangle as the four half-planes it is the meeting of.
    fn sides(&self) -> [HalfPlane; 4] {
        let [ax, ay] = self.axis;
        let side = |normal: [f64; 2], offset: f64| HalfPlane {
            normal,
            point: self.centre,
            offset,
        };
        [
            side([ax, ay], self.half_length),
            side([-ax, -ay], self.half_length),
            side([-ay, ax], self.half_width),
            side([ay, -ax], self.half_width),
        ]
    }
}

/// The part of the convex polygon `poly` inside `h` (Sutherland–Hodgman over one line). Heights
/// are interpolated along the cut edges, so pieces of a terrain triangle stay on its plane.
fn clip_to_half_plane(poly: &[[f64; 3]], h: HalfPlane) -> Vec<[f64; 3]> {
    let mut out = Vec::with_capacity(poly.len() + 1);
    for (k, &a) in poly.iter().enumerate() {
        let b = poly[(k + 1) % poly.len()];
        let (ea, eb) = (h.excess(a), h.excess(b));
        if ea <= 0.0 {
            out.push(a);
        }
        if (ea < 0.0 && eb > 0.0) || (ea > 0.0 && eb < 0.0) {
            let t = ea / (ea - eb);
            out.push([0, 1, 2].map(|i| a[i] + (b[i] - a[i]) * t));
        }
    }
    out
}

/// A cut along an edge leaves slivers with no area: they are not pieces.
fn has_area(poly: &[[f64; 3]]) -> bool {
    poly.len() >= 3 && plan_area(poly) > 1e-9
}

/// Area in plan of the polygon `poly`.
pub fn plan_area(poly: &[[f64; 3]]) -> f64 {
    let twice: f64 = (0..poly.len())
        .map(|k| {
            let (a, b) = (poly[k], poly[(k + 1) % poly.len()]);
            a[0] * b[1] - b[0] * a[1]
        })
        .sum();
    twice.abs() * 0.5
}

/// The footprints over a coarse grid of the mask, so the painter tests a triangle against the
/// few near it instead of every one.
#[derive(Clone, Debug, PartialEq)]
struct Buckets {
    min: [f64; 2],
    size: [f64; 2],
    lists: Vec<Vec<u32>>,
}

const BUCKETS_PER_SIDE: usize = 64;

impl Buckets {
    fn new(footprints: &[Footprint], lo: [f64; 2], hi: [f64; 2]) -> Buckets {
        let mut b = Buckets {
            min: lo,
            size: [0, 1].map(|k| ((hi[k] - lo[k]) / BUCKETS_PER_SIDE as f64).max(1e-9)),
            lists: vec![Vec::new(); BUCKETS_PER_SIDE * BUCKETS_PER_SIDE],
        };
        for (i, f) in footprints.iter().enumerate() {
            let corners = f.corners().map(|c| [c[0], c[1], 0.0]);
            let (cols, rows) = b.span(&corners);
            for row in rows.0..=rows.1 {
                for col in cols.0..=cols.1 {
                    b.lists[row * BUCKETS_PER_SIDE + col].push(i as u32);
                }
            }
        }
        b
    }

    /// The bucket columns and rows the box of `points` spans, clamped to the grid.
    fn span(&self, points: &[[f64; 3]]) -> ((usize, usize), (usize, usize)) {
        let index = |v: f64, k: usize| {
            ((v - self.min[k]) / self.size[k])
                .floor()
                .clamp(0.0, (BUCKETS_PER_SIDE - 1) as f64) as usize
        };
        let (mut lo, mut hi) = ([f64::MAX; 2], [f64::MIN; 2]);
        for p in points {
            for k in 0..2 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        (
            (index(lo[0], 0), index(hi[0], 0)),
            (index(lo[1], 1), index(hi[1], 1)),
        )
    }

    /// The footprints in the buckets `poly` touches, each once.
    fn near<'a>(&self, poly: &[[f64; 3]], footprints: &'a [Footprint]) -> Vec<&'a Footprint> {
        let end = [0, 1].map(|k| self.min[k] + self.size[k] * BUCKETS_PER_SIDE as f64);
        let off_grid = (0..2)
            .any(|k| poly.iter().all(|p| p[k] < self.min[k]) || poly.iter().all(|p| p[k] > end[k]));
        if off_grid {
            return Vec::new();
        }
        let (cols, rows) = self.span(poly);
        let mut ids: Vec<u32> = (rows.0..=rows.1)
            .flat_map(|row| (cols.0..=cols.1).map(move |col| row * BUCKETS_PER_SIDE + col))
            .flat_map(|b| self.lists[b].iter().copied())
            .collect();
        ids.sort_unstable();
        ids.dedup();
        ids.into_iter().map(|i| &footprints[i as usize]).collect()
    }
}

/// The lowest and highest `x` of the convex polygon `corners` between `ya` and `yb`, or `None`
/// when it misses that strip: the corners inside it and where the edges cross its two sides.
fn span_in_strip(corners: &[[f64; 2]; 4], ya: f64, yb: f64) -> Option<(f64, f64)> {
    let (mut x0, mut x1) = (f64::MAX, f64::MIN);
    let mut take = |x: f64| {
        x0 = x0.min(x);
        x1 = x1.max(x);
    };
    for k in 0..4 {
        let (a, b) = (corners[k], corners[(k + 1) % 4]);
        if (ya..=yb).contains(&a[1]) {
            take(a[0]);
        }
        for y in [ya, yb] {
            if (a[1] - y) * (b[1] - y) < 0.0 {
                take(a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]));
            }
        }
    }
    (x0 <= x1).then_some((x0, x1))
}

#[cfg(test)]
mod tests;
