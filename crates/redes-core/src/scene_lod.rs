//! One level-of-detail rule for everything the 3D view draws (F21-12): pieces, baked models,
//! pipes and terrain tiles.
//!
//! - **Level by size on screen.** An object's level comes from its radius in pixels against two
//!   thresholds (14 and 3 px at the reference detail), scaled by the detail the F21-11 controller
//!   holds: the coarser the detail, the larger an object must look before it gets more triangles.
//! - **Hysteresis.** An object that already has a level keeps it until its size passes the
//!   threshold by [`HYSTERESIS`] either way, so orbiting around a threshold does not flicker.
//! - **Budget with priority to what is looked at.** When the wanted levels pass the triangle
//!   budget of the detail, every object starts at its lowest level and the budget goes first to the
//!   largest priority: size on screen times [`focus_boost`], four times as much at the orbit pivot
//!   (the centre of the screen and where the zoom goes) as far from it. The terrain refines its
//!   tiles in the same order and streams them in it.
//! - **Levels of a baked model** come from its full mesh ([`reduced_model`]): deterministic, the
//!   same for a recipe and for a user's own piece, and the `.glb` does not change.
//!
//! Presentation only: quantities, the breakdown and every export read the project and the full
//! meshes, never a level (D21).

use std::collections::{HashMap, HashSet};

use crate::gltf::Vertice;

/// Level of detail: box, simple or full.
pub type Lod = usize;
pub const LOD_BOX: Lod = 0;
pub const LOD_SIMPLE: Lod = 1;
pub const LOD_FULL: Lod = 2;

/// On-screen radius (points) from which the full mesh is drawn at the reference detail: the
/// threshold the painter (`view.rs`) also uses.
pub const FULL_DETAIL_PX: f32 = 14.0;
/// Below this on-screen radius (points) the box is enough, at the reference detail.
pub const SIMPLE_DETAIL_PX: f32 = 3.0;
/// The terrain tolerance of the reference detail (F21-06's fixed cut): thresholds scale with the
/// detail's tolerance over this one.
pub const REFERENCE_TOLERANCE_PX: f64 = 1.5;
/// How far past a threshold an object must go to change level: 20 % of it.
pub const HYSTERESIS: f32 = 0.2;

/// How much the 3D view draws: the triangle budget and the thresholds of the current detail.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SceneDetail {
    pub triangle_budget: u64,
    /// Multiplies [`FULL_DETAIL_PX`] and [`SIMPLE_DETAIL_PX`].
    pub threshold_scale: f32,
}

impl SceneDetail {
    /// The F14-05 rule: fixed thresholds and no budget.
    pub const REFERENCE: SceneDetail = SceneDetail {
        triangle_budget: u64::MAX,
        threshold_scale: 1.0,
    };

    /// The detail of a level of the F21-11 ladder: the same budget and tolerance the terrain gets.
    pub fn of_level(triangle_budget: usize, tolerance_px: f64) -> SceneDetail {
        SceneDetail {
            triangle_budget: triangle_budget as u64,
            threshold_scale: (tolerance_px / REFERENCE_TOLERANCE_PX) as f32,
        }
    }

    fn threshold(&self, lod: Lod) -> f32 {
        match lod {
            LOD_BOX => 0.0,
            LOD_SIMPLE => SIMPLE_DETAIL_PX * self.threshold_scale,
            _ => FULL_DETAIL_PX * self.threshold_scale,
        }
    }
}

impl Default for SceneDetail {
    fn default() -> Self {
        SceneDetail::REFERENCE
    }
}

/// The level an object of `radius_px` wants. With the level it had, it only rises once it passes
/// the next threshold by [`HYSTERESIS`] and only drops once it falls that far below its own.
pub fn wanted_level(radius_px: f32, detail: &SceneDetail, previous: Option<Lod>) -> Lod {
    let Some(mut lod) = previous.map(|l| l.min(LOD_FULL)) else {
        return [LOD_FULL, LOD_SIMPLE]
            .into_iter()
            .find(|l| radius_px >= detail.threshold(*l))
            .unwrap_or(LOD_BOX);
    };
    while lod < LOD_FULL && radius_px >= detail.threshold(lod + 1) * (1.0 + HYSTERESIS) {
        lod += 1;
    }
    while lod > LOD_BOX && radius_px < detail.threshold(lod) * (1.0 - HYSTERESIS) {
        lod -= 1;
    }
    lod
}

/// How much more the pivot weighs than what is far from it.
pub const FOCUS_WEIGHT: f64 = 4.0;

/// Weight of what is near the orbit pivot, from 1 far away to [`FOCUS_WEIGHT`] on it: `distance`
/// from the thing to the pivot over `eye_distance` from the eye to the pivot. One eye distance
/// away it is 2.5.
pub fn focus_boost(distance: f64, eye_distance: f64) -> f64 {
    let r = distance.max(0.0) / eye_distance.max(1e-3);
    1.0 + (FOCUS_WEIGHT - 1.0) / (1.0 + r * r)
}

/// The orbit pivot: what the user looks at and zooms to.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Focus {
    pub point: [f64; 3],
    pub eye_distance: f64,
}

impl Focus {
    pub fn boost_at(&self, p: [f64; 3]) -> f64 {
        let d = [0, 1, 2].map(|k| p[k] - self.point[k]);
        focus_boost(
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt(),
            self.eye_distance,
        )
    }
}

/// An object competing for the budget.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Candidate {
    pub wanted: Lod,
    pub priority: f64,
    /// Triangles at each level.
    pub triangles: [u64; 3],
}

/// The levels drawn: the wanted ones if they fit `budget`; otherwise every object starts at its
/// box and, from the largest priority down, gets the highest wanted level the budget still has
/// room for. Nothing goes below its box: no object ever disappears.
pub fn fit_to_budget(candidates: &[Candidate], budget: u64) -> Vec<Lod> {
    let wanted: u64 = candidates.iter().map(|c| c.triangles[c.wanted]).sum();
    if wanted <= budget {
        return candidates.iter().map(|c| c.wanted).collect();
    }
    let mut levels = vec![LOD_BOX; candidates.len()];
    let mut used: u64 = candidates.iter().map(|c| c.triangles[LOD_BOX]).sum();
    let mut order: Vec<usize> = (0..candidates.len()).collect();
    order.sort_by(|a, b| {
        candidates[*b]
            .priority
            .total_cmp(&candidates[*a].priority)
            .then(a.cmp(b))
    });
    for i in order {
        let c = &candidates[i];
        let base = c.triangles[LOD_BOX];
        let fitting = (LOD_BOX + 1..=c.wanted)
            .rev()
            .find(|l| used + c.triangles[*l].saturating_sub(base) <= budget);
        if let Some(l) = fitting {
            used += c.triangles[l].saturating_sub(base);
            levels[i] = l;
        }
    }
    levels
}

/// Models with this many triangles or fewer keep their mesh as the simple level.
pub const SMALL_MODEL_TRIANGLES: usize = 64;
/// The simple level of a model has at most this fraction of its triangles, if the coarsest grid
/// gets there.
const REDUCED_FRACTION: usize = 3;
/// Cells along the longest side of the model, tried finest first.
const CLUSTER_GRIDS: [u32; 5] = [32, 24, 16, 12, 8];

/// The simple level of a baked model: its vertices snapped to the mean of their cell of a grid
/// over its box (the finest of [`CLUSTER_GRIDS`] that keeps at most a third of the triangles),
/// with the triangles that collapse or repeat dropped. Deterministic: the same mesh always gives
/// the same level. It may be empty (a model thinner than a cell): then the box stands in.
pub fn reduced_model(mesh: &[Vertice]) -> Vec<Vertice> {
    let triangles = mesh.len() / 3;
    let mut lo = [f32::INFINITY; 3];
    let mut hi = [f32::NEG_INFINITY; 3];
    for v in mesh {
        for k in 0..3 {
            lo[k] = lo[k].min(v.pos[k]);
            hi[k] = hi[k].max(v.pos[k]);
        }
    }
    let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0f32, f32::max);
    if triangles <= SMALL_MODEL_TRIANGLES || !extent.is_finite() || extent <= 0.0 {
        return mesh.to_vec();
    }
    let mut reduced = Vec::new();
    for cells in CLUSTER_GRIDS {
        reduced = clustered(mesh, lo, extent / cells as f32);
        if reduced.len() / 3 <= triangles / REDUCED_FRACTION {
            break;
        }
    }
    reduced
}

type Cell = [i32; 3];

fn clustered(mesh: &[Vertice], lo: [f32; 3], step: f32) -> Vec<Vertice> {
    let cell_of =
        |p: [f32; 3]| -> Cell { [0, 1, 2].map(|k| ((p[k] - lo[k]) / step).floor() as i32) };
    let mut sums: HashMap<Cell, ([f64; 3], u32)> = HashMap::new();
    for v in mesh {
        let entry = sums.entry(cell_of(v.pos)).or_insert(([0.0; 3], 0));
        for k in 0..3 {
            entry.0[k] += f64::from(v.pos[k]);
        }
        entry.1 += 1;
    }
    let centre = |c: &Cell| -> [f32; 3] {
        let (sum, n) = sums[c];
        sum.map(|s| (s / f64::from(n)) as f32)
    };
    let mut seen: HashSet<[Cell; 3]> = HashSet::new();
    let mut out = Vec::new();
    for t in mesh.chunks_exact(3) {
        let cells = [cell_of(t[0].pos), cell_of(t[1].pos), cell_of(t[2].pos)];
        if cells[0] == cells[1] || cells[1] == cells[2] || cells[0] == cells[2] {
            continue;
        }
        // The same winding from its smallest cell: a thin wall keeps both of its faces.
        let first = (0..3).min_by_key(|i| cells[*i]).unwrap_or(0);
        let key = [0, 1, 2].map(|i| cells[(first + i) % 3]);
        if !seen.insert(key) {
            continue;
        }
        let pos = cells.map(|c| centre(&c));
        let normal = flat_normal(pos);
        out.extend(pos.map(|p| Vertice {
            pos: p,
            normal,
            color: t[0].color,
        }));
    }
    out
}

fn flat_normal(p: [[f32; 3]; 3]) -> [f32; 3] {
    let u = [0, 1, 2].map(|k| p[1][k] - p[0][k]);
    let v = [0, 1, 2].map(|k| p[2][k] - p[0][k]);
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let len = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    if len > 0.0 {
        n.map(|c| c / len)
    } else {
        [0.0, 0.0, 1.0]
    }
}

#[cfg(test)]
mod tests;
