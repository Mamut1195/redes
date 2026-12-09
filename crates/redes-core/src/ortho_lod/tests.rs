use std::collections::{HashMap, HashSet};

use super::*;
use crate::ortho_file::{Placement, build_pyramid};
use crate::terrain::lod::LodView;

/// A 4096 × 4096 photo at 0.25 m/px (1 km a side): 16 × 16 tiles at level 0, five levels.
fn index() -> OrthoIndex {
    let image = image::RgbaImage::from_pixel(4096, 4096, image::Rgba([90, 120, 80, 255]));
    build_pyramid(
        image,
        Placement {
            west: 0.0,
            north: 1024.0,
            px_x: 0.25,
            px_y: 0.25,
        },
    )
    .unwrap()
    .index
}

/// A camera looking straight down from `height` over (`x`, `y`), seeing everything.
fn view_from(x: f64, y: f64, height: f64, focus: Option<[f64; 3]>) -> PhotoView {
    PhotoView {
        lod: LodView {
            eye: [x, y, height],
            pixels_per_radian: 800.0,
            tolerance_px: 1.5,
            frustum: Vec::new(),
            focus,
        },
        pixels_per_radian: 800.0,
        tolerance_px: PHOTO_TOLERANCE_PX,
        z_range: (0.0, 10.0),
        heights: None,
    }
}

fn covers_once(index: &OrthoIndex, tiles: &[PhotoTile]) {
    let (cx, cy) = index_size(index);
    let mut seen = vec![0u8; (cx * cy) as usize];
    for t in tiles {
        let span = 1u32 << t.level;
        for y in t.ty * span..((t.ty + 1) * span).min(cy) {
            for x in t.tx * span..((t.tx + 1) * span).min(cx) {
                seen[(y * cx + x) as usize] += 1;
            }
        }
    }
    assert!(
        seen.iter().all(|&s| s == 1),
        "the cut covers every cell once"
    );
}

#[test]
fn a_far_camera_draws_the_root_and_a_near_one_refines_under_it() {
    let index = index();
    let far = select_photo_tiles(
        &index,
        &view_from(512.0, 512.0, 200_000.0, None),
        100,
        &HashSet::new(),
    );
    assert_eq!(far.tiles, vec![index.root()]);
    let near = select_photo_tiles(
        &index,
        &view_from(100.0, 100.0, 40.0, None),
        200,
        &HashSet::new(),
    );
    covers_once(&index, &near.tiles);
    let under = near
        .tiles
        .iter()
        .find(|t| {
            let [w, s, e, n] = index.tile_extent(**t);
            (w..=e).contains(&100.0) && (s..=n).contains(&100.0)
        })
        .unwrap();
    assert_eq!(under.level, 0, "full resolution under the eye");
    let far_corner = near
        .tiles
        .iter()
        .find(|t| {
            let [w, s, e, n] = index.tile_extent(**t);
            (w..=e).contains(&1000.0) && (s..=n).contains(&1000.0)
        })
        .unwrap();
    assert!(far_corner.level > 0, "coarser far away");
}

#[test]
fn the_cut_stays_within_the_slots() {
    let index = index();
    for slots in [1, 4, 7, 20, 60] {
        let s = select_photo_tiles(
            &index,
            &view_from(512.0, 512.0, 5.0, None),
            slots,
            &HashSet::new(),
        );
        assert!(s.tiles.len() <= slots.max(1), "{} > {slots}", s.tiles.len());
        covers_once(&index, &s.tiles);
    }
}

#[test]
fn a_tight_budget_refines_the_pivot_first() {
    let index = index();
    let pivot = [900.0, 900.0, 0.0];
    let view = view_from(512.0, 512.0, 30.0, Some(pivot));
    let s = select_photo_tiles(&index, &view, 13, &HashSet::new());
    let level_at = |x: f64, y: f64| {
        s.tiles
            .iter()
            .find(|t| {
                let [w, so, e, n] = index.tile_extent(**t);
                (w..=e).contains(&x) && (so..=n).contains(&y)
            })
            .unwrap()
            .level
    };
    assert!(
        level_at(900.0, 900.0) < level_at(100.0, 100.0),
        "the pivot gets the finer level"
    );
}

/// At the threshold a tile refined last frame stays refined and one that was not stays coarse.
#[test]
fn hysteresis_holds_the_level_across_the_threshold() {
    let index = index();
    let root = index.root();
    let texel = index.texel_m(root.level);
    // Eye height where the root's pixel is exactly one screen pixel.
    let at_threshold = texel * 800.0 / PHOTO_TOLERANCE_PX + 10.0;
    let view = view_from(512.0, 512.0, at_threshold, None);
    let fresh = select_photo_tiles(&index, &view, 100, &HashSet::new());
    assert_eq!(fresh.tiles, vec![root], "not 20 % over: stays coarse");
    let kept = select_photo_tiles(&index, &view, 100, &HashSet::from([root]));
    assert!(
        kept.tiles.len() > 1,
        "refined before and not 20 % under: stays refined"
    );
    let higher = view_from(512.0, 512.0, at_threshold * 1.3, None);
    let dropped = select_photo_tiles(&index, &higher, 100, &HashSet::from([root]));
    assert_eq!(dropped.tiles, vec![root], "30 % under: goes back down");
}

#[test]
fn a_missing_tile_is_drawn_by_its_nearest_resident_ancestor() {
    let index = index();
    let s = select_photo_tiles(
        &index,
        &view_from(100.0, 100.0, 40.0, None),
        200,
        &HashSet::new(),
    );
    let root = index.root();
    let only_root = HashMap::from([(root, 7u16)]);
    let (cells, stand_ins) = index_cells(&index, &s.tiles, |t| only_root.get(&t).copied());
    assert!(
        cells
            .iter()
            .all(|&c| c == 7 | (u32::from(root.level) << 16))
    );
    assert_eq!(stand_ins, s.tiles.len());
    let all: HashMap<PhotoTile, u16> = s
        .tiles
        .iter()
        .enumerate()
        .map(|(i, t)| (*t, i as u16))
        .chain([(root, 999)])
        .collect();
    let (cells, stand_ins) = index_cells(&index, &s.tiles, |t| all.get(&t).copied());
    assert_eq!(stand_ins, 0);
    let north_west = s.tiles.iter().find(|t| t.tx == 0 && t.ty == 0).unwrap();
    assert_eq!(cells[0] >> 16, u32::from(north_west.level));
    assert_eq!(cells[0] & 0xffff, u32::from(all[north_west]));
    let (none, _) = index_cells(&index, &s.tiles, |_| None);
    assert!(
        none.iter().all(|&c| c == EMPTY_CELL),
        "nothing yet: transparent, not garbage"
    );
}

#[test]
fn transparent_tiles_are_neither_refined_nor_drawn() {
    let image = image::RgbaImage::from_fn(4096, 4096, |x, _| {
        image::Rgba([90, 120, 80, if x < 1024 { 255 } else { 0 }])
    });
    let index = build_pyramid(
        image,
        Placement {
            west: 0.0,
            north: 1024.0,
            px_x: 0.25,
            px_y: 0.25,
        },
    )
    .unwrap()
    .index;
    let s = select_photo_tiles(
        &index,
        &view_from(900.0, 500.0, 5.0, None),
        400,
        &HashSet::new(),
    );
    let empty: Vec<_> = s.tiles.iter().filter(|t| index.is_empty(**t)).collect();
    assert!(!empty.is_empty());
    assert!(
        empty.iter().all(|t| t.level > 0),
        "an empty tile is never refined"
    );
    let (cells, _) = index_cells(&index, &s.tiles, |_| Some(1));
    let (cx, _) = index_size(&index);
    assert_eq!(cells[(cx - 1) as usize], EMPTY_CELL);
    assert_ne!(cells[0], EMPTY_CELL);
}

#[test]
fn the_photo_view_drops_the_exaggeration_and_follows_the_detail() {
    let lod = view_from(0.0, 0.0, 100.0, None).lod;
    let v = PhotoView::new(&lod, 2.0, 3.0, (0.0, 1.0), 1.0);
    assert_eq!(v.pixels_per_radian, 400.0);
    assert_eq!(v.tolerance_px, 2.0 * PHOTO_TOLERANCE_PX);
}

/// Flat ground at 0 m over the photo of `index()` with one summit of 500 m near its north-east
/// corner.
fn ground_with_a_summit() -> crate::terrain::Terrain {
    let points = (0..=8)
        .flat_map(|j| {
            (0..=8).map(move |i| {
                let (e, n) = (f64::from(i) * 128.0, f64::from(j) * 128.0);
                let z = if (i, j) == (7, 7) { 500.0 } else { 0.0 };
                crate::tin_blocks::SurfacePoint::new(e, n, z)
            })
        })
        .collect();
    crate::terrain::Terrain::build("cumbre", points)
}

fn level_at(index: &OrthoIndex, s: &PhotoSelection, x: f64, y: f64) -> u8 {
    s.tiles
        .iter()
        .find(|t| {
            let [w, so, e, n] = index.tile_extent(**t);
            (w..=e).contains(&x) && (so..=n).contains(&y)
        })
        .unwrap()
        .level
}

#[test]
fn each_tile_knows_the_ground_under_it() {
    let index = index();
    let heights = TileHeights::of_terrain(&index, &ground_with_a_summit());
    let under = |x: f64, y: f64, level: u8| {
        let side = 64.0 * f64::from(1u32 << level);
        let t = PhotoTile {
            level,
            tx: (x / side) as u32,
            ty: ((1024.0 - y) / side) as u32,
        };
        heights.of(&index, t).unwrap()
    };
    assert_eq!(
        under(100.0, 100.0, 0),
        (0.0, 0.0),
        "flat far from the summit"
    );
    assert_eq!(under(896.0, 896.0, 0).1, 500.0, "the summit's tile");
    assert_eq!(under(850.0, 930.0, 0), (0.0, 500.0), "its slope reaches it");
    assert_eq!(under(512.0, 512.0, 4), (0.0, 500.0), "the root holds all");
    assert_eq!(under(100.0, 100.0, 2), (0.0, 0.0), "a coarser flat tile");
    let beyond = PhotoTile {
        level: 0,
        tx: 16,
        ty: 0,
    };
    assert_eq!(heights.of(&index, beyond), None, "no such tile");
}

/// F21-03k: with the terrain's whole span as every tile's height an eye 20 m over the summit's
/// height was taken to be 20 m from the flat ground 520 m below it, and spent the slots on it.
#[test]
fn ground_far_below_the_eye_is_not_refined_as_if_near() {
    let index = index();
    let terrain = ground_with_a_summit();
    let mut view = view_from(100.0, 100.0, 520.0, None);
    view.z_range = (0.0, 500.0);
    let spanned = select_photo_tiles(&index, &view, 400, &HashSet::new());
    assert_eq!(level_at(&index, &spanned, 100.0, 100.0), 0);
    let grounded = view.with_heights(Arc::new(TileHeights::of_terrain(&index, &terrain)));
    let s = select_photo_tiles(&index, &grounded, 400, &HashSet::new());
    covers_once(&index, &s.tiles);
    assert!(
        level_at(&index, &s, 100.0, 100.0) > 0,
        "0.25 m pixels 520 m away are under a screen pixel"
    );
}

/// F21-03k: the camera counts layout points, the GPU fills device pixels. At two device pixels
/// per point (every `--snap`, a HiDPI screen) the delivered resolution is reached where its pixel
/// covers more than a device pixel, not only where it covers more than a point.
#[test]
fn the_photo_view_counts_device_pixels() {
    let index = index();
    let lod = view_from(512.0, 512.0, 500.0, None).lod;
    let level_under_the_eye = |device_px_per_point: f64| {
        let view = PhotoView::new(&lod, 1.0, 1.5, (0.0, 10.0), device_px_per_point);
        let s = select_photo_tiles(&index, &view, 400, &HashSet::new());
        s.tiles
            .iter()
            .find(|t| {
                let [w, so, e, n] = index.tile_extent(**t);
                (w..=e).contains(&512.0) && (so..=n).contains(&512.0)
            })
            .unwrap()
            .level
    };
    assert_eq!(
        PhotoView::new(&lod, 2.0, 1.5, (0.0, 1.0), 2.0).pixels_per_radian,
        800.0
    );
    assert_eq!(level_under_the_eye(1.0), 1, "one point: a level short");
    assert_eq!(level_under_the_eye(2.0), 0, "two device pixels: delivered");
}

#[test]
fn the_photo_takes_as_much_as_the_terrain_cache_within_the_layers() {
    const MB: u64 = 1 << 20;
    assert_eq!(photo_slots(0, 2048), (64 * MB / SLOT_BYTES) as usize);
    assert_eq!(
        photo_slots(u64::MAX, 2048),
        (256 * MB / SLOT_BYTES) as usize
    );
    assert_eq!(
        photo_slots(256 * MB, 256),
        256,
        "Rune's device: every layer, the 235 tiles a close mountain view asks for (F21-03m)"
    );
    assert_eq!(
        photo_slots(u64::MAX, 100),
        100,
        "no more than the device's layers"
    );
}

#[test]
fn coarser_tiles_load_first_then_nearest_the_pivot() {
    let index = index();
    let view = view_from(512.0, 512.0, 30.0, Some([900.0, 900.0, 0.0]));
    let near = PhotoTile {
        level: 0,
        tx: 14,
        ty: 0,
    };
    let far = PhotoTile {
        level: 0,
        tx: 0,
        ty: 15,
    };
    let coarse = PhotoTile {
        level: 2,
        tx: 0,
        ty: 0,
    };
    let mut tiles = vec![far, near, coarse];
    order_for_loading(&index, &view, &mut tiles);
    assert_eq!(tiles, vec![coarse, near, far]);
}
