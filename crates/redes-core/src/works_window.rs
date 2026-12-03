//! A window in the terrain around the works (F21-09): the ground is not drawn over the plan
//! footprint of each structure and along each pipe, so a buried intake, chamber or plant shows.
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
    let extent = baked.copied().or_else(|| parametric_extent(n))?;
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

fn parametric_extent(n: &Node) -> Option<PieceExtent> {
    let (lo, hi) = crate::view::pieza_con_detalle(n, 1).bbox();
    (lo[0] <= hi[0] && lo[1] <= hi[1]).then(|| PieceExtent {
        lo: [f64::from(lo[0]), f64::from(lo[1])],
        hi: [f64::from(hi[0]), f64::from(hi[1])],
        rotation_deg: 0.0,
    })
}

/// The trench of a pipe: one rectangle per segment of its path, as wide as the pipe's outside
/// diameter (none when the source did not give the DN) plus the margin on each side.
fn trench(p: &Project, l: &Link, margin: f64) -> Vec<Footprint> {
    let half_pipe = if l.dibujo_sin_dato() {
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

/// The footprints as a grid in plan, one byte per cell (255 inside): the GPU reads it as a
/// texture and the painter tests points on it. A cell is inside when a footprint touches it.
#[derive(Clone, Debug, PartialEq)]
pub struct WorksMask {
    /// Corner of the first cell, project-local metres.
    pub min: [f64; 2],
    pub cell_m: f64,
    pub width: u32,
    pub height: u32,
    pub cells: Vec<u8>,
}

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
        let span = (hi[0] - lo[0]).max(hi[1] - lo[1]).max(TARGET_CELL_M);
        let cell_m = TARGET_CELL_M.max(span / f64::from(max_side));
        let side = |s: f64| ((s / cell_m).ceil() as u32).clamp(1, max_side);
        let (width, height) = (side(hi[0] - lo[0]), side(hi[1] - lo[1]));
        let mut mask = WorksMask {
            min: lo,
            cell_m,
            width,
            height,
            cells: vec![0; width as usize * height as usize],
        };
        for f in footprints {
            mask.fill(f);
        }
        Some(mask)
    }

    /// Fills every cell `f` touches, row by row over its span on that row: with coarse cells a
    /// narrow trench still shows, a little wider.
    fn fill(&mut self, f: &Footprint) {
        let corners = f.corners();
        let ys = corners.map(|c| c[1]);
        let (y0, y1) = (
            ys.iter().cloned().fold(f64::MAX, f64::min),
            ys.iter().cloned().fold(f64::MIN, f64::max),
        );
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
            let a = cell_index(x0, self.min[0], self.width) as usize;
            let b = cell_index(x1, self.min[0], self.width) as usize;
            let start = row as usize * self.width as usize;
            self.cells[start + a..=start + b].fill(255);
        }
    }

    /// The cell under `p` (project-local) is inside a footprint.
    pub fn contains(&self, p: [f64; 2]) -> bool {
        let i = ((p[0] - self.min[0]) / self.cell_m).floor();
        let j = ((p[1] - self.min[1]) / self.cell_m).floor();
        if i < 0.0 || j < 0.0 || i >= f64::from(self.width) || j >= f64::from(self.height) {
            return false;
        }
        self.cells[j as usize * self.width as usize + i as usize] > 0
    }

    /// Whether the painter leaves out the terrain triangle `tri` (project-local plan): one of its
    /// corners, edge midpoints or inner points falls in the window. The painter cuts whole
    /// triangles; the GPU cuts per pixel.
    pub fn covers_triangle(&self, tri: [[f64; 2]; 3]) -> bool {
        const WEIGHTS: [[f64; 3]; 10] = [
            [1.0, 0.0, 0.0],
            [0.0, 1.0, 0.0],
            [0.0, 0.0, 1.0],
            [0.5, 0.5, 0.0],
            [0.0, 0.5, 0.5],
            [0.5, 0.0, 0.5],
            [1.0 / 3.0, 1.0 / 3.0, 1.0 / 3.0],
            [2.0 / 3.0, 1.0 / 6.0, 1.0 / 6.0],
            [1.0 / 6.0, 2.0 / 3.0, 1.0 / 6.0],
            [1.0 / 6.0, 1.0 / 6.0, 2.0 / 3.0],
        ];
        WEIGHTS.iter().any(|w| {
            self.contains([
                w[0] * tri[0][0] + w[1] * tri[1][0] + w[2] * tri[2][0],
                w[0] * tri[0][1] + w[1] * tri[1][1] + w[2] * tri[2][1],
            ])
        })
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
