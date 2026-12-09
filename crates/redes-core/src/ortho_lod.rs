//! Which tiles of the orthophoto a camera needs (F21-03), presentation only (D21).
//!
//! The same rules as the rest of the scene (F21-12): a tile is refined while one of its pixels
//! would cover more than the tolerance in screen pixels at its nearest distance to the eye,
//! nearest the orbit pivot first, within the slots the GPU keeps for the photo, with a 20 %
//! hysteresis so a tile at the threshold does not flicker between two levels. The cut always
//! covers the whole image, so nothing is ever left without a level to draw it with.
//!
//! The GPU finds each fragment's tile through an index over the finest level's tiles: every
//! cell names the slot and level that draw it, the selected tile if it is on the GPU, else its
//! nearest ancestor that is (the root is pinned): a coarser level stays until the finer arrives.

use std::collections::{BinaryHeap, HashSet};
use std::sync::Arc;

use crate::ortho_file::{OrthoIndex, PhotoTile};
use crate::terrain::Terrain;
use crate::terrain::lod::{Bounds3, LodView};

/// A cell of the index with nothing to draw: transparent.
pub const EMPTY_CELL: u32 = u32::MAX;

/// What the selection needs of the camera: the terrain's view (eye, frustum, pivot, all in
/// projected coordinates and real heights), the device pixels per radian without the vertical
/// exaggeration (a photo pixel lies on the ground), the heights the terrain spans and, once
/// known, the heights under each tile.
#[derive(Clone, Debug, PartialEq)]
pub struct PhotoView {
    pub lod: LodView,
    pub pixels_per_radian: f64,
    pub tolerance_px: f64,
    pub z_range: (f64, f64),
    pub heights: Option<Arc<TileHeights>>,
}

/// The lowest and highest ground under every tile of the photo's pyramid (F21-03k). With the
/// terrain's whole span as every tile's height a tile 300 m ahead of an eye on a summit was taken
/// to reach the eye's height: on 500 m of relief the selection spent the slots on ground below
/// the view and left the slopes in sight a level or more short of the delivered resolution.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TileHeights {
    /// Per level, the index's tiles row by row; `None` where no triangle of the terrain lies.
    levels: Vec<Vec<Option<(f64, f64)>>>,
}

impl TileHeights {
    /// The heights of `terrain`'s triangles under each tile of `index`: every triangle counts in
    /// all the finest tiles its plan box touches, so a tile's range holds all the ground drawn
    /// over it; the coarser levels join their children's.
    pub fn of_terrain(index: &OrthoIndex, terrain: &Terrain) -> TileHeights {
        let Some(finest) = index.levels.first() else {
            return TileHeights::default();
        };
        let mut cells = vec![None; (finest.tiles_x * finest.tiles_y) as usize];
        for tri in &terrain.tris {
            let corners = tri.map(|i| terrain.points.get(i as usize));
            let [Some(a), Some(b), Some(c)] = corners else {
                continue;
            };
            let low = a.z.min(b.z).min(c.z);
            let high = a.z.max(b.z).max(c.z);
            let plan = [
                a.e.min(b.e).min(c.e),
                a.n.min(b.n).min(c.n),
                a.e.max(b.e).max(c.e),
                a.n.max(b.n).max(c.n),
            ];
            let Some([x0, y0, x1, y1]) = finest_tiles_under(index, plan) else {
                continue;
            };
            for y in y0..=y1 {
                for x in x0..=x1 {
                    let cell = &mut cells[(y * finest.tiles_x + x) as usize];
                    *cell = Some(join(*cell, (low, high)));
                }
            }
        }
        let mut levels = vec![cells];
        for pair in index.levels.windows(2) {
            let (finer, coarser) = (pair[0], pair[1]);
            let below = &levels[levels.len() - 1];
            let mut up = vec![None; (coarser.tiles_x * coarser.tiles_y) as usize];
            for y in 0..finer.tiles_y {
                for x in 0..finer.tiles_x {
                    if let Some(range) = below[(y * finer.tiles_x + x) as usize] {
                        let cell = &mut up[((y / 2) * coarser.tiles_x + x / 2) as usize];
                        *cell = Some(join(*cell, range));
                    }
                }
            }
            levels.push(up);
        }
        TileHeights { levels }
    }

    /// Lowest and highest ground under `t`; `None` where the terrain does not reach.
    pub fn of(&self, index: &OrthoIndex, t: PhotoTile) -> Option<(f64, f64)> {
        let l = index.levels.get(t.level as usize)?;
        if t.tx >= l.tiles_x || t.ty >= l.tiles_y {
            return None;
        }
        *self
            .levels
            .get(t.level as usize)?
            .get((t.ty * l.tiles_x + t.tx) as usize)?
    }
}

fn join(range: Option<(f64, f64)>, other: (f64, f64)) -> (f64, f64) {
    range.map_or(other, |(lo, hi)| (lo.min(other.0), hi.max(other.1)))
}

/// The finest level's tiles a plan box `[w, s, e, n]` touches, as first and last column and row;
/// `None` if it misses the image.
fn finest_tiles_under(index: &OrthoIndex, [w, s, e, n]: [f64; 4]) -> Option<[u32; 4]> {
    let p = index.placement;
    let finest = index.levels.first()?;
    let side_x = p.px_x * f64::from(crate::ortho_file::TILE_PX);
    let side_y = p.px_y * f64::from(crate::ortho_file::TILE_PX);
    let column = |x: f64| ((x - p.west) / side_x).floor();
    let row = |y: f64| ((p.north - y) / side_y).floor();
    let (c0, c1, r0, r1) = (column(w), column(e), row(n), row(s));
    let (cols, rows) = (f64::from(finest.tiles_x), f64::from(finest.tiles_y));
    if !(c1 >= 0.0 && r1 >= 0.0 && c0 < cols && r0 < rows) {
        return None;
    }
    let clamp = |v: f64, count: f64| v.clamp(0.0, count - 1.0) as u32;
    Some([
        clamp(c0, cols),
        clamp(r0, rows),
        clamp(c1, cols),
        clamp(r1, rows),
    ])
}

/// One photo pixel per device pixel at the reference detail; the controller of F21-11 scales it
/// like the network's thresholds (`tolerance / 1.5`).
pub const PHOTO_TOLERANCE_PX: f64 = 1.0;
/// A tile goes up a level 20 % past the threshold and down 20 % under it (F21-12).
pub const HYSTERESIS: f64 = 1.2;

impl PhotoView {
    /// The photo's view for the terrain's `lod` view, drawn with vertical exaggeration `z_scale`
    /// at the detail whose terrain tolerance is `terrain_tolerance_px`, on a screen with
    /// `device_px_per_point` device pixels per point. The terrain's view counts in points, as
    /// the layout does; the photo counts the pixels the GPU fills: at 2 (a `--snap`, a HiDPI
    /// screen) it stopped a level short of the delivered resolution (F21-03k).
    pub fn new(
        lod: &LodView,
        z_scale: f64,
        terrain_tolerance_px: f64,
        z_range: (f64, f64),
        device_px_per_point: f64,
    ) -> PhotoView {
        PhotoView {
            lod: lod.clone(),
            pixels_per_radian: lod.pixels_per_radian * device_px_per_point.max(0.1)
                / z_scale.max(1e-3),
            tolerance_px: PHOTO_TOLERANCE_PX * terrain_tolerance_px / 1.5,
            z_range,
            heights: None,
        }
    }

    /// The same view, with the ground's heights under each tile.
    pub fn with_heights(mut self, heights: Arc<TileHeights>) -> PhotoView {
        self.heights = Some(heights);
        self
    }
}

/// A tile's box: its plan and the heights of the ground under it (the terrain's whole span
/// until they are known, or where the terrain does not reach).
pub fn tile_bounds(index: &OrthoIndex, t: PhotoTile, view: &PhotoView) -> Bounds3 {
    let [w, s, e, n] = index.tile_extent(t);
    let (low, high) = view
        .heights
        .as_ref()
        .and_then(|h| h.of(index, t))
        .unwrap_or(view.z_range);
    Bounds3 {
        min: [w, s, low],
        max: [e, n, high],
    }
}

/// How many screen pixels one pixel of `t` covers at its nearest point to the eye.
pub fn screen_texel_px(index: &OrthoIndex, t: PhotoTile, view: &PhotoView) -> f64 {
    let d = tile_bounds(index, t, view)
        .distance_to(view.lod.eye)
        .max(1e-3);
    index.texel_m(t.level) * view.pixels_per_radian / d
}

fn sees(view: &PhotoView, b: &Bounds3) -> bool {
    let corners: [[f64; 3]; 8] = std::array::from_fn(|i| {
        [
            if i & 1 == 0 { b.min[0] } else { b.max[0] },
            if i & 2 == 0 { b.min[1] } else { b.max[1] },
            if i & 4 == 0 { b.min[2] } else { b.max[2] },
        ]
    });
    view.lod.frustum.iter().all(|[a, bb, c, d]| {
        corners
            .iter()
            .any(|p| a * p[0] + bb * p[1] + c * p[2] + d >= 0.0)
    })
}

struct Pending(f64, PhotoTile);

impl PartialEq for Pending {
    fn eq(&self, other: &Self) -> bool {
        self.0.total_cmp(&other.0).is_eq() && self.1 == other.1
    }
}
impl Eq for Pending {}
impl PartialOrd for Pending {
    fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}
impl Ord for Pending {
    fn cmp(&self, other: &Self) -> std::cmp::Ordering {
        self.0
            .total_cmp(&other.0)
            .then_with(|| other.1.cmp(&self.1))
    }
}

/// The cut of the photo's pyramid a camera draws, and the tiles it refined (the hysteresis's
/// memory for the next frame).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct PhotoSelection {
    pub tiles: Vec<PhotoTile>,
    pub refined: HashSet<PhotoTile>,
}

/// The coarsest cut whose pixels stay within the tolerance on screen, refining first where the
/// screen size times the pivot's weight is largest, in at most `max_tiles` tiles. A tile out of
/// view or transparent is not refined. `refined_before` is the last frame's `refined`: a tile it
/// holds stays refined until it is 20 % under the threshold, another refines 20 % over it.
pub fn select_photo_tiles(
    index: &OrthoIndex,
    view: &PhotoView,
    max_tiles: usize,
    refined_before: &HashSet<PhotoTile>,
) -> PhotoSelection {
    let root = index.root();
    let priority = |t: PhotoTile| {
        screen_texel_px(index, t, view) * view.lod.focus_boost(&tile_bounds(index, t, view))
    };
    let threshold = |t: PhotoTile| {
        if refined_before.contains(&t) {
            view.tolerance_px / HYSTERESIS
        } else {
            view.tolerance_px * HYSTERESIS
        }
    };
    let mut open = BinaryHeap::new();
    open.push(Pending(priority(root), root));
    let mut count = 1usize;
    let mut selection = PhotoSelection::default();
    while let Some(Pending(_, t)) = open.pop() {
        let children = index.children(t);
        let wanted = !children.is_empty()
            && !index.is_empty(t)
            && screen_texel_px(index, t, view) > threshold(t)
            && sees(view, &tile_bounds(index, t, view));
        if !wanted || count - 1 + children.len() > max_tiles {
            selection.tiles.push(t);
            continue;
        }
        count = count - 1 + children.len();
        selection.refined.insert(t);
        for c in children {
            open.push(Pending(priority(c), c));
        }
    }
    selection.tiles.sort_unstable();
    selection
}

/// Bytes a slot of the GPU's atlas takes: the tile with its border and two smaller mips.
pub const SLOT_BYTES: u64 = {
    let side = crate::ortho_file::SLOT_PX as u64;
    4 * (side * side + (side / 2) * (side / 2) + (side / 4) * (side / 4))
};

/// Slots the photo keeps on the GPU: as many bytes as the terrain's tile cache for a device whose
/// largest buffer is `max_buffer_size` (64 MB to 256 MB, so 183 to 733 slots), within the array
/// layers it allows: 256 with Rune's limits, 89 MB. A quarter of the cache (91 slots) left the
/// far slopes of a close mountain view at 2.4 m/px where the delivered 0.30 m/px asked for 235
/// tiles; more slots did not slow the frame (F21-03m, D93, docs/21 §4.37).
pub fn photo_slots(max_buffer_size: u64, max_layers: u32) -> usize {
    let budget = crate::terrain_tiles::tile_cache_budget(max_buffer_size);
    ((budget / SLOT_BYTES) as usize).clamp(8, max_layers.max(8) as usize)
}

/// Orders `tiles` for loading: coarser levels first (they stand in for the rest), then the
/// largest on screen times the pivot's weight.
pub fn order_for_loading(index: &OrthoIndex, view: &PhotoView, tiles: &mut [PhotoTile]) {
    let weight = |t: &PhotoTile| {
        screen_texel_px(index, *t, view) * view.lod.focus_boost(&tile_bounds(index, *t, view))
    };
    tiles.sort_by(|a, b| {
        b.level
            .cmp(&a.level)
            .then(weight(b).total_cmp(&weight(a)))
            .then(a.cmp(b))
    });
}

/// Side of the GPU's index, in cells: one per tile of the finest level.
pub fn index_size(index: &OrthoIndex) -> (u32, u32) {
    let l = index.levels[0];
    (l.tiles_x, l.tiles_y)
}

/// The GPU's index for `selection`: for every cell, `slot | level << 16` of the tile that draws
/// it (the selected one if `slot_of` has it, else its nearest ancestor that has), or
/// [`EMPTY_CELL`] where the photo is transparent or nothing is on the GPU yet. Row-major, north
/// first. Also returns how many selected tiles were drawn by a coarser stand-in.
pub fn index_cells(
    index: &OrthoIndex,
    selection: &[PhotoTile],
    slot_of: impl Fn(PhotoTile) -> Option<u16>,
) -> (Vec<u32>, usize) {
    let (cx, cy) = index_size(index);
    let mut cells = vec![EMPTY_CELL; (cx * cy) as usize];
    let mut stand_ins = 0usize;
    for &t in selection {
        let mut drawn_by = Some(t);
        let value = loop {
            let Some(d) = drawn_by else {
                break EMPTY_CELL;
            };
            if index.is_empty(d) {
                break EMPTY_CELL;
            }
            if let Some(slot) = slot_of(d) {
                break u32::from(slot) | (u32::from(d.level) << 16);
            }
            drawn_by = index.parent(d);
        };
        if drawn_by != Some(t) && !index.is_empty(t) {
            stand_ins += 1;
        }
        let span = 1u32 << t.level;
        let (x0, y0) = (t.tx * span, t.ty * span);
        for y in y0..(y0 + span).min(cy) {
            for x in x0..(x0 + span).min(cx) {
                cells[(y * cx + x) as usize] = value;
            }
        }
    }
    (cells, stand_ins)
}

#[cfg(test)]
mod tests;
