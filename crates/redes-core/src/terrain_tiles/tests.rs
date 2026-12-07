use super::*;
use crate::demo_terrain::{self, BENCH_SEED};
use crate::terrain::shading::SMOOTH;
use crate::terrain::{SurfacePoint, TinInput, VerticalDatum};

/// The bench site with small tiles: several levels from a few thousand points.
fn bench() -> (Terrain, TerrainPyramid, TerrainShading) {
    let survey = demo_terrain::bench_survey(30_000, BENCH_SEED);
    let t = Terrain::triangulate("banco", VerticalDatum::Egm2008, survey.tin_input()).unwrap();
    let pyramid = TerrainPyramid::build_with_leaf_size(&t, 2_048);
    let shading = TerrainShading::build(&t);
    (t, pyramid, shading)
}

fn read_f32(b: &[u8], at: usize) -> f32 {
    f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]])
}

/// Every vertex of the chunks: position bits and normal.
fn decoded(chunks: &[TileChunk]) -> Vec<([u32; 3], PackedNormal)> {
    chunks
        .iter()
        .flat_map(|c| c.vertices.chunks_exact(TILE_VERTEX_BYTES))
        .map(|v| {
            let pos = [0, 1, 2].map(|k| read_f32(v, k * 4).to_bits());
            let normal = [12, 14].map(|at| i16::from_le_bytes([v[at], v[at + 1]]));
            (pos, normal)
        })
        .collect()
}

fn triangles(chunks: &[TileChunk]) -> usize {
    chunks.iter().map(|c| c.index_count() as usize / 3).sum()
}

#[test]
fn no_tile_buffer_passes_a_small_device_limit() {
    let (t, p, s) = bench();
    let origin = P2::new(t.bbox.xmin, t.bbox.ymin);
    let root = p.root().unwrap();
    let limit = 4_096;
    for node in [root, 0, p.nodes().len() as u32 / 2] {
        let want = p.nodes()[node as usize].triangle_count;
        let whole = tile_chunks(&t, &p, &s, node, origin, u64::MAX);
        assert_eq!(whole.len(), 1, "a tile fits one buffer of a normal device");
        assert_eq!(triangles(&whole), want);
        let small = tile_chunks(&t, &p, &s, node, origin, limit);
        assert!(small.len() > 1, "node {node} is split");
        for c in &small {
            assert!(
                c.vertices.len() as u64 <= limit,
                "vertices {}",
                c.vertices.len()
            );
            assert!(
                c.indices.len() as u64 <= limit,
                "indices {}",
                c.indices.len()
            );
            let n = (c.vertices.len() / TILE_VERTEX_BYTES) as u32;
            assert!(
                c.indices
                    .chunks_exact(4)
                    .all(|i| u32::from_le_bytes([i[0], i[1], i[2], i[3]]) < n),
                "an index points outside its own chunk"
            );
        }
        assert_eq!(triangles(&small), want, "no triangle lost in the split");
    }
}

/// docs/15: the origin is subtracted in f64 and only then cast. A site 9 800 km north keeps its
/// millimetres; subtracting in f32 would move vertices by up to half a metre.
#[test]
fn a_far_from_origin_terrain_keeps_its_millimetres() {
    let (e0, n0) = (712_345.678, 9_812_345.678);
    let mut points = Vec::new();
    for j in 0..40 {
        for i in 0..40 {
            let (e, n) = (e0 + i as f64 * 1.0037, n0 + j as f64 * 0.9973);
            points.push(SurfacePoint::new(e, n, 2_480.0 + (i + j) as f64 * 0.01));
        }
    }
    let t = Terrain::build("lejos", points);
    let p = TerrainPyramid::build_with_leaf_size(&t, 512);
    let s = TerrainShading::build(&t);
    let origin = P2::new(712_300.0, 9_812_300.0);
    let mut checked = 0;
    for node in 0..p.nodes().len() as u32 {
        let mesh = p.tile_mesh(&t, node);
        let chunks = tile_chunks(&t, &p, &s, node, origin, u64::MAX);
        let got = decoded(&chunks);
        for v in &mesh.vertices {
            let q = t.points[*v as usize];
            let want = [q.e - origin.x, q.n - origin.y];
            let best = got
                .iter()
                .map(|(pos, _)| {
                    let x = f32::from_bits(pos[0]) as f64 - want[0];
                    let y = f32::from_bits(pos[1]) as f64 - want[1];
                    x.hypot(y)
                })
                .fold(f64::INFINITY, f64::min);
            assert!(best < 1e-4, "vertex {v} moved {best} m");
            checked += 1;
        }
    }
    assert!(checked > 1_000);
}

/// A V gully with a breakline along its bottom: the bottom vertices keep one normal per side
/// (a sharp edge); without the breakline they get one averaged normal (a soft one).
#[test]
fn a_breakline_keeps_a_sharp_edge_in_the_normals() {
    let points: Vec<SurfacePoint> = (0..21)
        .flat_map(|j| {
            (0..21).map(move |i| {
                let x = i as f64 * 5.0;
                SurfacePoint::new(x, j as f64 * 5.0, 100.0 + (x - 50.0).abs() * 0.5)
            })
        })
        .collect();
    let bottom: Vec<[u32; 2]> = (0..20).map(|j| [j * 21 + 10, (j + 1) * 21 + 10]).collect();
    let with_line = Terrain::triangulate(
        "quebrada",
        VerticalDatum::Egm2008,
        TinInput {
            points: points.clone(),
            constraints: bottom,
            ..Default::default()
        },
    )
    .unwrap();
    let without = Terrain::build("quebrada", points);
    let vertex = 10 * 21 + 10;
    let west = vertex - 1;
    let east = vertex + 1;
    let north = vertex + 21;

    let sharp = TerrainShading::build(&with_line);
    let w = decode_normal(sharp.normal_at(&with_line, vertex, west, north).0);
    let e = decode_normal(sharp.normal_at(&with_line, vertex, north, east).0);
    assert!(w[0] > 0.3, "the west slope faces east: {w:?}");
    assert!(e[0] < -0.3, "the east slope faces west: {e:?}");

    let soft = TerrainShading::build(&without);
    let (n, wedge) = soft.normal_at(&without, vertex, west, north);
    let n = decode_normal(n);
    assert_eq!(wedge, SMOOTH);
    assert!(
        n[0].abs() < w[0] / 2.0,
        "averaged across the bottom: {n:?} vs {w:?}"
    );
}

/// A vertex shared by two tiles (any levels) shades the same in both: no seams at the borders.
#[test]
fn a_shared_vertex_has_the_same_normal_in_every_tile() {
    let (t, p, s) = bench();
    let origin = P2::new(t.bbox.xmin, t.bbox.ymin);
    let mut normals: HashMap<[u32; 3], HashSet<PackedNormal>> = HashMap::new();
    for node in 0..p.nodes().len() as u32 {
        for (pos, normal) in decoded(&tile_chunks(&t, &p, &s, node, origin, u64::MAX)) {
            normals.entry(pos).or_default().insert(normal);
        }
    }
    let crease_positions: HashSet<[u32; 3]> = s
        .creases
        .keys()
        .map(|&v| {
            let q = t.points[v as usize];
            [
                ((q.e - origin.x) as f32).to_bits(),
                ((q.n - origin.y) as f32).to_bits(),
                (q.z as f32).to_bits(),
            ]
        })
        .collect();
    let mismatched = normals
        .iter()
        .filter(|(pos, set)| set.len() > 1 && !crease_positions.contains(*pos))
        .count();
    assert_eq!(mismatched, 0, "vertices with two normals across tiles");
}

fn view_camera() -> Camera {
    Camera {
        target: [100.0, 50.0, 2_000.0],
        azimuth: 30.0,
        elevation: 25.0,
        distance: 400.0,
        viewport: [900.0, 600.0],
        z_scale: 2.6,
        ..Camera::default()
    }
}

fn inside(view: &LodView, p: [f64; 3]) -> bool {
    view.frustum
        .iter()
        .all(|[a, b, c, d]| a * p[0] + b * p[1] + c * p[2] + d >= 0.0)
}

#[test]
fn the_camera_view_sees_what_is_in_front_and_not_behind() {
    let origin = P2::new(500_000.0, 9_800_000.0);
    let cam = view_camera();
    let view = lod_view(&cam, origin, 1.5);
    let target = [500_100.0, 9_800_050.0, 2_000.0];
    assert!(inside(&view, target), "the target is in view");
    let eye = view.eye;
    let behind = [
        2.0 * eye[0] - target[0],
        2.0 * eye[1] - target[1],
        2.0 * eye[2] - target[2],
    ];
    assert!(!inside(&view, behind), "behind the camera is out");
    let aside = [
        target[0] - 2_000.0 * 30f64.to_radians().sin(),
        target[1] + 2_000.0 * 30f64.to_radians().cos(),
        2_000.0,
    ];
    assert!(!inside(&view, aside), "far to the side is out");
    let local_eye = cam.eye();
    assert!((eye[0] - (local_eye[0] + origin.x)).abs() < 1e-6);
    assert!(
        (eye[2] - (2_000.0 + (local_eye[2] - 2_000.0) / 2.6)).abs() < 1e-6,
        "the eye at real height"
    );
    let flat = lod_view(
        &Camera {
            z_scale: 1.0,
            ..cam
        },
        origin,
        1.5,
    );
    assert!(
        (view.pixels_per_radian / flat.pixels_per_radian - 2.6).abs() < 1e-9,
        "the vertical error grows with the exaggeration"
    );
}

/// The real camera over the bench pyramid: a close view leaves tiles out and stays within the
/// triangle budget.
#[test]
fn the_camera_selection_stays_within_budget_and_view() {
    let (t, p, _) = bench();
    let origin = P2::new(t.bbox.xmin, t.bbox.ymin);
    let root = &p.nodes()[p.root().unwrap() as usize];
    let cam = Camera {
        target: [200.0, 200.0, root.bounds.min[2]],
        distance: 300.0,
        viewport: [900.0, 600.0],
        z_scale: 2.0,
        ..Camera::default()
    };
    let view = lod_view(&cam, origin, 1.0);
    let everything = p.select_tiles(
        &LodView {
            frustum: Vec::new(),
            ..view.clone()
        },
        usize::MAX,
    );
    let seen = p.select_tiles(&view, usize::MAX);
    assert!(
        selected_triangles(&p, &seen) < selected_triangles(&p, &everything),
        "the frustum leaves tiles out"
    );
    let budget = root.triangle_count * 2;
    assert!(selected_triangles(&p, &p.select_tiles(&view, budget)) <= budget);
}

#[test]
fn the_lru_keeps_its_budget_and_what_this_frame_draws() {
    let mut r = TileResidency::new(100);
    r.pin(0);
    assert_eq!(r.admit(0, 30, 1), Some(vec![]));
    assert_eq!(r.admit(1, 30, 1), Some(vec![]));
    assert_eq!(r.admit(2, 30, 2), Some(vec![]));
    assert_eq!(r.used(), 90);
    r.touch(1, 3);
    // Tile 2 was drawn at frame 2, tile 1 at 3: the least recent goes first; the root stays.
    assert_eq!(r.admit(3, 30, 4), Some(vec![2]));
    assert!(r.used() <= r.budget());
    assert!(r.contains(0) && r.contains(1) && r.contains(3));
    // Everything but the root drawn this frame: no room, nothing changes.
    r.touch(1, 5);
    r.touch(3, 5);
    assert_eq!(r.admit(4, 30, 5), None);
    assert_eq!(r.used(), 90);
    assert!(!r.contains(4));
    // Too big for the budget at all.
    assert_eq!(r.admit(5, 101, 6), None);
    // A later frame frees the old ones, least recent first, as many as needed.
    assert_eq!(r.admit(6, 70, 6), Some(vec![1, 3]));
    assert_eq!(r.used(), 100);
    for frame in 7..40 {
        r.admit(frame as u32 + 100, 10 + frame % 25, frame);
        assert!(r.used() <= r.budget(), "frame {frame}: {} bytes", r.used());
        assert!(r.contains(0), "the pinned root is never evicted");
    }
}

#[test]
fn the_upload_cap_spreads_the_tiles_over_frames() {
    let five = 5 * MB;
    assert_eq!(uploads_this_frame(&[five; 10], UPLOAD_CAP), 2);
    assert_eq!(uploads_this_frame(&[MB; 10], UPLOAD_CAP), UPLOAD_CAP.tiles);
    assert_eq!(
        uploads_this_frame(&[40 * MB, MB], UPLOAD_CAP),
        1,
        "a large tile still goes, alone"
    );
    assert_eq!(uploads_this_frame(&[], UPLOAD_CAP), 0);
}

#[test]
fn a_missing_tile_is_drawn_by_its_nearest_resident_ancestor_without_overlap() {
    // 0 is the root; 1 and 2 its children; 3 and 4 children of 1.
    let parents = vec![None, Some(0), Some(0), Some(1), Some(1)];
    let sel = |nodes: &[u32]| -> Vec<SelectedTile> {
        nodes
            .iter()
            .map(|&node| SelectedTile { node, level: 0 })
            .collect()
    };
    let resident = |set: &'static [u32]| move |n: u32| set.contains(&n);
    assert_eq!(
        tiles_to_draw(&sel(&[3, 4, 2]), resident(&[0, 3, 4, 2]), &parents),
        vec![2, 3, 4]
    );
    assert_eq!(
        tiles_to_draw(&sel(&[3, 4, 2]), resident(&[0, 1, 3, 2]), &parents),
        vec![1, 2],
        "4 is missing: its parent 1 stands in and hides 3"
    );
    assert_eq!(
        tiles_to_draw(&sel(&[3, 4, 2]), resident(&[0]), &parents),
        vec![0]
    );
    assert!(tiles_to_draw(&sel(&[3]), resident(&[]), &parents).is_empty());
}

#[test]
fn the_tile_cache_is_sized_from_the_device() {
    assert_eq!(tile_cache_budget(256 * MB), 128 * MB);
    assert_eq!(tile_cache_budget(16 * MB), 64 * MB);
    assert_eq!(tile_cache_budget(u64::MAX), 256 * MB);
    let selection_bytes = TERRAIN_TRIANGLE_BUDGET as u64 * 24;
    assert!(
        selection_bytes * 2 <= tile_cache_budget(0),
        "the largest selection fits twice in the smallest cache"
    );
}

fn angle_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    let d = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    d.clamp(-1.0, 1.0).acos().to_degrees()
}

fn unit(n: [f64; 3]) -> [f64; 3] {
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt();
    n.map(|v| v / l)
}

/// F21-01: the octahedral snorm16 normal comes back within a hundredth of a degree over the whole
/// sphere (the three snorm8 of F21-06 B were off by up to ~0.5°).
#[test]
fn a_packed_normal_keeps_a_hundredth_of_a_degree() {
    let mut worst: f64 = 0.0;
    for i in 0..60 {
        for j in 0..120 {
            let polar = std::f64::consts::PI * (i as f64 + 0.5) / 60.0;
            let az = 2.0 * std::f64::consts::PI * j as f64 / 120.0;
            let n = [polar.sin() * az.cos(), polar.sin() * az.sin(), polar.cos()];
            worst = worst.max(angle_deg(n, decode_normal(encode_normal(n))));
        }
    }
    for n in [
        [0.0, 0.0, 1.0],
        [0.0, 0.0, -1.0],
        [1.0, 0.0, 0.0],
        [0.0, -1.0, 0.0],
    ] {
        worst = worst.max(angle_deg(n, decode_normal(encode_normal(n))));
    }
    assert!(worst < 0.01, "worst error {worst}°");
    assert_eq!(decode_normal(encode_normal([0.0; 3])), [0.0, 0.0, 1.0]);
    assert_eq!(
        decode_normal(encode_normal([f64::NAN, 0.0, 1.0])),
        [0.0, 0.0, 1.0]
    );
}

/// The banding F21-06 B saw on smooth slopes: a slope whose grade changes slowly, lit at the
/// conventional 45° and exaggerated ×3 as the views do. With three snorm8 the brightness moved in
/// steps of more than one grey level (bands); packed now it stays within a quarter of one.
#[test]
fn a_smooth_slope_shades_without_bands() {
    let look = crate::terrain_look::TerrainLook::default();
    let k = 3.0;
    let lit = |n: [f64; 3]| look.brightness(unit([n[0], n[1], n[2] / k]));
    let snorm8 = |n: [f64; 3]| unit(n).map(|v| (v * 127.0).round() / 127.0);
    let (mut packed_worst, mut snorm8_worst): (f64, f64) = (0.0, 0.0);
    for i in 0..2_000 {
        let grade = 0.0001 * i as f64;
        let az: f64 = 0.7;
        let n = unit([-grade * az.cos(), -grade * az.sin(), 1.0]);
        let exact = lit(n);
        packed_worst = packed_worst.max((lit(decode_normal(encode_normal(n))) - exact).abs());
        snorm8_worst = snorm8_worst.max((lit(snorm8(n)) - exact).abs());
    }
    let grey = 1.0 / 255.0;
    assert!(snorm8_worst > grey, "snorm8 error {snorm8_worst}");
    assert!(packed_worst < grey / 4.0, "packed error {packed_worst}");
}

/// The share of the selected triangles west of `middle`.
fn west_share(p: &TerrainPyramid, selection: &[SelectedTile], middle: f64) -> f64 {
    let (mut west, mut all) = (0usize, 0usize);
    for s in selection {
        let n = &p.nodes()[s.node as usize];
        all += n.triangle_count;
        if (n.bounds.min[0] + n.bounds.max[0]) / 2.0 < middle {
            west += n.triangle_count;
        }
    }
    west as f64 / all.max(1) as f64
}

/// Under a tight budget the tiles near the pivot refine first (F21-12): the same view, with the
/// pivot at the west or at the east end, gives the detail to that end. With room to spare the
/// pivot changes nothing.
#[test]
fn a_tight_budget_refines_the_pivot_first() {
    let (_, p, _) = bench();
    let b = p.nodes()[p.root().unwrap() as usize].bounds;
    let middle = (b.min[0] + b.max[0]) / 2.0;
    let centre_y = (b.min[1] + b.max[1]) / 2.0;
    // High above the middle: every tile is about as far from the eye, so the pivot decides.
    let view = |focus_x: f64| LodView {
        eye: [middle, centre_y, b.max[2] + 3_000.0],
        pixels_per_radian: 20_000.0,
        tolerance_px: 0.5,
        frustum: Vec::new(),
        focus: Some([focus_x, centre_y, b.min[2]]),
    };
    let wanted = selected_triangles(&p, &p.select_tiles(&view(b.min[0]), usize::MAX));
    // Tiles keep their borders at full resolution, so the root alone is ~40 % of the leaves.
    let budget = wanted * 3 / 4;
    let west = p.select_tiles(&view(b.min[0]), budget);
    let east = p.select_tiles(&view(b.max[0]), budget);
    assert!(
        west_share(&p, &west, middle) > west_share(&p, &east, middle) + 0.05,
        "west pivot {} / east pivot {}",
        west_share(&p, &west, middle),
        west_share(&p, &east, middle)
    );
    assert_eq!(
        p.select_tiles(&view(b.min[0]), usize::MAX),
        p.select_tiles(&view(b.max[0]), usize::MAX),
        "no budget pressure: the same cut"
    );
}

/// Missing tiles are asked for nearest the pivot first.
#[test]
fn missing_tiles_stream_nearest_the_pivot_first() {
    let (_, p, _) = bench();
    let b = p.nodes()[p.root().unwrap() as usize].bounds;
    let view = LodView {
        eye: [b.max[0], b.max[1], b.max[2] + 500.0],
        pixels_per_radian: 1_000.0,
        tolerance_px: 1.0,
        frustum: Vec::new(),
        focus: Some([b.min[0], b.min[1], b.min[2]]),
    };
    let mut tiles: Vec<SelectedTile> = (0..p.nodes().len() as u32)
        .filter(|n| p.nodes()[*n as usize].children.is_empty())
        .map(|node| SelectedTile { node, level: 0 })
        .collect();
    order_by_focus(&p, &view, &mut tiles);
    let leaves: Vec<u32> = tiles.iter().map(|t| t.node).collect();
    let distance = |n: u32| {
        p.nodes()[n as usize]
            .bounds
            .distance_to(view.focus.unwrap())
    };
    let nearest = leaves.iter().map(|n| distance(*n)).fold(f64::MAX, f64::min);
    assert_eq!(
        distance(leaves[0]),
        nearest,
        "the tile nearest the pivot goes first"
    );
    assert!(distance(*leaves.last().unwrap()) > nearest);
    for pair in leaves.windows(2) {
        assert!(distance(pair[0]) <= distance(pair[1]) + 1e-9);
    }
}

/// F21-07: two visible surfaces share one surface's budget, and a smaller budget lets the
/// oldest tiles go, never the pinned root.
#[test]
fn surfaces_share_the_budget_and_a_smaller_one_evicts_the_oldest() {
    assert_eq!(split_budget(256, 1), 256);
    assert_eq!(split_budget(256, 2), 128);
    assert_eq!(split_budget(256, 0), 256);
    let mut r = TileResidency::new(100);
    r.pin(0);
    for (node, frame) in [(0, 1), (1, 2), (2, 3), (3, 4)] {
        r.admit(node, 25, frame).unwrap();
    }
    assert_eq!(r.set_budget(50), vec![1, 2]);
    assert_eq!((r.budget(), r.used()), (50, 50));
    assert!(r.contains(0) && r.contains(3));
    assert_eq!(r.set_budget(10), vec![3]);
    assert!(r.contains(0));
    assert!(r.set_budget(1000).is_empty());
}
