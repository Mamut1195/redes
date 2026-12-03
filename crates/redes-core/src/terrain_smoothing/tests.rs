use super::*;
use crate::terrain::{SurfacePoint, TinInput, VerticalDatum};

const SPACING: f64 = 40.0;
const SIDE: u32 = 16;
const GULLY_COLUMN: u32 = 7;

/// Rolling ground surveyed every 40 m (a sparse survey), with a V gully whose bottom is a
/// breakline, cut into several leaf tiles.
fn sparse_site() -> (Terrain, TerrainPyramid) {
    let gully_x = f64::from(GULLY_COLUMN) * SPACING;
    let points: Vec<SurfacePoint> = (0..SIDE)
        .flat_map(|j| {
            (0..SIDE).map(move |i| {
                let (x, y) = (f64::from(i) * SPACING, f64::from(j) * SPACING);
                let z = 2_500.0
                    + 9.0 * (x / 95.0).sin() * (y / 70.0).cos()
                    + 0.12 * (x - gully_x).abs()
                    + 0.03 * y;
                SurfacePoint::new(760_000.0 + x, 9_796_000.0 + y, z)
            })
        })
        .collect();
    let bottom: Vec<[u32; 2]> = (0..SIDE - 1)
        .map(|j| [j * SIDE + GULLY_COLUMN, (j + 1) * SIDE + GULLY_COLUMN])
        .collect();
    let t = Terrain::triangulate(
        "quebrada escasa",
        VerticalDatum::Egm2008,
        TinInput {
            points,
            constraints: bottom,
            ..Default::default()
        },
    )
    .unwrap();
    let pyramid = TerrainPyramid::build_with_leaf_size(&t, 96);
    (t, pyramid)
}

fn leaves(p: &TerrainPyramid) -> Vec<u32> {
    (0..p.nodes().len() as u32)
        .filter(|&n| p.nodes()[n as usize].is_leaf())
        .collect()
}

fn plan_cross(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])
}

fn vertex_set(chunks: &[TileChunk]) -> HashSet<Vec<u8>> {
    chunks
        .iter()
        .flat_map(|c| c.vertices.chunks_exact(TILE_VERTEX_BYTES))
        .map(<[u8]>::to_vec)
        .collect()
}

#[test]
fn edges_split_by_length_and_the_offset_is_bounded() {
    assert_eq!(edge_segments(4.0), 1, "a dense survey stays as it is");
    assert_eq!(edge_segments(MIN_SPLIT_EDGE_M), 1);
    assert_eq!(edge_segments(12.0), 3);
    assert_eq!(edge_segments(40.0), 8);
    assert_eq!(edge_segments(400.0), MAX_SEGMENTS);
    assert_eq!(edge_segments(f64::NAN), 1);
    assert_eq!(offset_bound(20.0), 1.0);
    assert_eq!(offset_bound(400.0), MAX_OFFSET_M);
}

/// The surveyed vertices go to the GPU with exactly the bytes the surveyed tile gives them.
#[test]
fn surveyed_vertices_keep_their_bytes() {
    let (t, p) = sparse_site();
    let s = TerrainShading::build(&t);
    let origin = P2::new(760_100.0, 9_796_100.0);
    for leaf in leaves(&p) {
        let plain = terrain_tiles::tile_chunks(&t, &p, &s, leaf, origin, u64::MAX);
        let smooth = smoothed_tile_chunks(&t, &p, &s, leaf, origin, u64::MAX).unwrap();
        let smoothed = vertex_set(&smooth.chunks);
        let surveyed = vertex_set(&plain);
        assert!(
            surveyed.is_subset(&smoothed),
            "leaf {leaf}: a surveyed vertex moved or changed its normal"
        );
        assert!(smoothed.len() > surveyed.len(), "leaf {leaf} is subdivided");
        let mesh = smooth_leaf(&t, &p, &s, leaf).unwrap();
        for v in mesh
            .vertices
            .iter()
            .filter_map(|v| v.tin_vertex.map(|i| (v, i)))
        {
            let q = t.points[v.1 as usize];
            assert_eq!(v.0.position, [q.e, q.n, q.z]);
        }
    }
}

/// No point of the smoothed surface leaves the plane of its surveyed triangle by more than the
/// bound, and the surface does move (it is not the TIN again).
#[test]
fn the_smoothed_surface_stays_within_its_bound() {
    let (t, p) = sparse_site();
    let s = TerrainShading::build(&t);
    let longest = SPACING * std::f64::consts::SQRT_2;
    let bound = offset_bound(longest);
    let mut largest: f64 = 0.0;
    for leaf in leaves(&p) {
        let mesh = smooth_leaf(&t, &p, &s, leaf).unwrap();
        assert!(mesh.max_offset_m <= bound + 1e-12);
        assert!(smoothing_lift(&t, &p, leaf) >= mesh.max_offset_m);
        for v in &mesh.vertices {
            let surveyed = t.z_at(P2::new(v.position[0], v.position[1])).unwrap();
            let off = (v.position[2] - surveyed).abs();
            assert!(
                off <= bound + 1e-6,
                "{off} m off the TIN at {:?}",
                v.position
            );
            largest = largest.max(off);
        }
    }
    assert!(largest > 0.05, "the view is smoothed: {largest} m");
}

/// Ground folded every 40 m (no breaklines) bends the cubic patch far beyond the bound: the
/// smoothed surface stops at the bound, inside the triangles as well as on their edges.
#[test]
fn a_folded_survey_is_held_at_the_bound() {
    let points: Vec<SurfacePoint> = (0..SIDE)
        .flat_map(|j| {
            (0..SIDE).map(move |i| {
                let (x, y) = (f64::from(i) * SPACING, f64::from(j) * SPACING);
                let z = 2_500.0 + if (i + j).is_multiple_of(2) { 0.0 } else { 18.0 };
                SurfacePoint::new(760_000.0 + x, 9_796_000.0 + y, z)
            })
        })
        .collect();
    let t = Terrain::triangulate(
        "pliegues",
        VerticalDatum::Egm2008,
        TinInput {
            points,
            ..Default::default()
        },
    )
    .unwrap();
    let p = TerrainPyramid::build_with_leaf_size(&t, 96);
    let s = TerrainShading::build(&t);
    let bound = offset_bound(SPACING * std::f64::consts::SQRT_2);
    let mut held_inside = 0;
    for leaf in leaves(&p) {
        let Some(mesh) = smooth_leaf(&t, &p, &s, leaf) else {
            continue;
        };
        for v in mesh.vertices.iter().filter(|v| v.tin_vertex.is_none()) {
            let surveyed = t.z_at(P2::new(v.position[0], v.position[1])).unwrap();
            let off = (v.position[2] - surveyed).abs();
            assert!(
                off <= bound + 1e-6,
                "{off} m off the TIN at {:?}",
                v.position
            );
            let on_an_edge = t.tris.iter().any(|tri| {
                (0..3).any(|k| {
                    let a = t.points[tri[k] as usize];
                    let b = t.points[tri[(k + 1) % 3] as usize];
                    let cross =
                        (b.e - a.e) * (v.position[1] - a.n) - (b.n - a.n) * (v.position[0] - a.e);
                    cross.abs() < 1e-6
                })
            });
            if !on_an_edge && off > bound - 1e-6 {
                held_inside += 1;
            }
        }
    }
    assert!(held_inside > 0, "no interior point reached the bound");
}

/// The gully's breakline stays a straight 3D line: every smoothed point on it lies on the
/// surveyed segment, and its two sides keep their own normals (a sharp edge).
#[test]
fn breaklines_stay_straight_and_sharp() {
    let (t, p) = sparse_site();
    let s = TerrainShading::build(&t);
    let mut on_line = 0;
    for leaf in leaves(&p) {
        let mesh = smooth_leaf(&t, &p, &s, leaf).unwrap();
        for v in mesh.vertices.iter().filter(|v| v.tin_vertex.is_none()) {
            for &[a, b] in &t.constraints {
                let (a, b) = (t.points[a as usize], t.points[b as usize]);
                let (dx, dy) = (b.e - a.e, b.n - a.n);
                let along =
                    ((v.position[0] - a.e) * dx + (v.position[1] - a.n) * dy) / (dx * dx + dy * dy);
                let across =
                    ((v.position[0] - a.e) * dy - (v.position[1] - a.n) * dx).abs() / dx.hypot(dy);
                if across < 1e-6 && (1e-9..1.0 - 1e-9).contains(&along) {
                    let straight = a.z + (b.z - a.z) * along;
                    assert!((v.position[2] - straight).abs() < 1e-9, "bent breakline");
                    on_line += 1;
                }
            }
        }
    }
    assert!(on_line > 50, "the breakline is split: {on_line} points");
    let gully = |v: &SmoothVertex| {
        v.tin_vertex.is_none()
            && (v.position[0] - 760_000.0 - f64::from(GULLY_COLUMN) * SPACING).abs() < 1e-6
    };
    let mesh = smooth_leaf(&t, &p, &s, leaves(&p)[0]).unwrap();
    let mut normals_at: HashMap<[u64; 2], HashSet<PackedNormal>> = HashMap::new();
    for v in mesh.vertices.iter().filter(|v| gully(v)) {
        normals_at
            .entry([v.position[0].to_bits(), v.position[1].to_bits()])
            .or_default()
            .insert(v.normal);
    }
    assert!(
        normals_at.values().any(|n| n.len() == 2),
        "both sides of the gully keep their own normal"
    );
}

/// Watertight and as wound as the TIN: every inner edge of the smoothed mesh has two triangles;
/// the only edges with one are the tile's own border, unsplit, so it meets an unsmoothed
/// neighbour (or the outline) exactly as before; the plan area is the surveyed one.
#[test]
fn the_smoothed_tile_has_no_cracks_and_keeps_its_border() {
    let (t, p) = sparse_site();
    let s = TerrainShading::build(&t);
    let tin_sign = {
        let [a, b, c] = t.tris[0].map(|v| {
            let q = t.points[v as usize];
            [q.e, q.n, q.z]
        });
        plan_cross(a, b, c).signum()
    };
    for leaf in leaves(&p) {
        let ids = p.leaf_triangle_ids(leaf).unwrap();
        let mut tin_border: HashMap<[u32; 2], u8> = HashMap::new();
        let mut surveyed_area = 0.0;
        for &id in ids {
            let [a, b, c] = t.tris[id as usize];
            for (x, y) in [(a, b), (b, c), (c, a)] {
                *tin_border.entry(edge_key(x, y)).or_default() += 1;
            }
            let q = [a, b, c].map(|v| {
                let q = t.points[v as usize];
                [q.e, q.n, q.z]
            });
            surveyed_area += plan_cross(q[0], q[1], q[2]).abs() / 2.0;
        }
        tin_border.retain(|_, n| *n == 1);
        let mesh = smooth_leaf(&t, &p, &s, leaf).unwrap();
        // A breakline point has one vertex per side (its own normal): weld by position.
        let mut welded: HashMap<[u64; 3], u32> = HashMap::new();
        let weld: Vec<u32> = mesh
            .vertices
            .iter()
            .enumerate()
            .map(|(i, v)| {
                *welded
                    .entry(v.position.map(f64::to_bits))
                    .or_insert(i as u32)
            })
            .collect();
        let mut uses: HashMap<[u32; 2], u8> = HashMap::new();
        let mut area = 0.0;
        for tri in &mesh.triangles {
            let q = tri.map(|v| mesh.vertices[v as usize].position);
            let tri = tri.map(|v| weld[v as usize]);
            let cross = plan_cross(q[0], q[1], q[2]);
            assert_eq!(
                cross.signum(),
                tin_sign,
                "leaf {leaf}: a triangle is flipped"
            );
            area += cross.abs() / 2.0;
            for (x, y) in [(tri[0], tri[1]), (tri[1], tri[2]), (tri[2], tri[0])] {
                *uses.entry(edge_key(x, y)).or_default() += 1;
            }
        }
        assert!(
            (area - surveyed_area).abs() < 1e-6 * surveyed_area,
            "leaf {leaf}: {area} m² vs {surveyed_area} m²"
        );
        let tin = |v: u32| mesh.vertices[v as usize].tin_vertex;
        let mut border = HashSet::new();
        for (edge, n) in &uses {
            assert!(*n <= 2, "leaf {leaf}: an edge with {n} triangles");
            if *n == 1 {
                let (Some(a), Some(b)) = (tin(edge[0]), tin(edge[1])) else {
                    panic!("leaf {leaf}: a crack inside the tile");
                };
                assert!(tin_border.contains_key(&edge_key(a, b)), "leaf {leaf}");
                border.insert(edge_key(a, b));
            }
        }
        assert_eq!(
            border.len(),
            tin_border.len(),
            "leaf {leaf}: the border is kept"
        );
    }
}

#[test]
fn a_dense_survey_is_left_as_it_is() {
    let points: Vec<SurfacePoint> = (0..30)
        .flat_map(|j| {
            (0..30).map(move |i| {
                SurfacePoint::new(
                    f64::from(i) * 2.0,
                    f64::from(j) * 2.0,
                    f64::from(i * j) * 0.01,
                )
            })
        })
        .collect();
    let t = Terrain::build("denso", points);
    let p = TerrainPyramid::build_with_leaf_size(&t, 256);
    let s = TerrainShading::build(&t);
    for leaf in leaves(&p) {
        assert!(smooth_leaf(&t, &p, &s, leaf).is_none());
        assert_eq!(smoothing_lift(&t, &p, leaf), 0.0);
    }
}

#[test]
fn smoothing_is_deterministic_and_fits_small_buffers() {
    let (t, p) = sparse_site();
    let s = TerrainShading::build(&t);
    let origin = P2::new(760_000.0, 9_796_000.0);
    let leaf = leaves(&p)[1];
    let a = smoothed_tile_chunks(&t, &p, &s, leaf, origin, u64::MAX).unwrap();
    let b = smoothed_tile_chunks(&t, &p, &s, leaf, origin, u64::MAX).unwrap();
    assert_eq!(a, b);
    assert_eq!(a.chunks.len(), 1);
    let small = smoothed_tile_chunks(&t, &p, &s, leaf, origin, 4_096).unwrap();
    assert!(small.chunks.len() > 1);
    let triangles: usize = small
        .chunks
        .iter()
        .map(|c| c.index_count() as usize / 3)
        .sum();
    assert_eq!(triangles, a.triangles);
    for c in &small.chunks {
        assert!(c.vertices.len() <= 4_096 && c.indices.len() <= 4_096);
        let n = (c.vertices.len() / TILE_VERTEX_BYTES) as u32;
        assert!(
            c.indices
                .chunks_exact(4)
                .all(|i| u32::from_le_bytes([i[0], i[1], i[2], i[3]]) < n)
        );
    }
    assert!(smoothed_tile_chunks(&t, &p, &s, p.root().unwrap(), origin, u64::MAX).is_none());
}

/// Leaves nearest the pivot are smoothed first while the budget lasts; parents never; a leaf
/// with nothing to smooth stays as surveyed; a leaf not built yet is asked for.
#[test]
fn the_budget_smooths_the_nearest_leaves_first() {
    let (_, p) = sparse_site();
    let all = leaves(&p);
    let parent = (0..p.nodes().len() as u32)
        .find(|&n| !p.nodes()[n as usize].is_leaf())
        .unwrap();
    let selected: Vec<SelectedTile> = all[..3]
        .iter()
        .chain([&parent])
        .map(|&node| SelectedTile {
            node,
            level: p.nodes()[node as usize].level,
        })
        .collect();
    let plain: usize = selected
        .iter()
        .map(|s| p.nodes()[s.node as usize].triangle_count)
        .sum();
    let extra = 1_000;
    let size = |n: u32| SmoothedSize::Triangles(p.nodes()[n as usize].triangle_count + extra);
    let roomy = choose_smoothed(&p, &selected, size, usize::MAX);
    assert_eq!(roomy.iter().filter(|s| is_smoothed_key(s.node)).count(), 3);
    assert_eq!(roomy[3].node, parent, "a parent is never smoothed");
    let two = choose_smoothed(&p, &selected, size, plain + 2 * extra);
    let smoothed: Vec<bool> = two.iter().map(|s| is_smoothed_key(s.node)).collect();
    assert_eq!(smoothed, [true, true, false, false], "nearest first");
    for (chosen, asked) in two.iter().zip(&selected) {
        assert_eq!(node_of_key(chosen.node), asked.node);
    }
    let none = choose_smoothed(&p, &selected, |_| SmoothedSize::NothingToSmooth, usize::MAX);
    assert_eq!(none, selected);
    let unknown = choose_smoothed(&p, &selected, |_| SmoothedSize::Unknown, plain);
    assert_eq!(
        unknown.iter().filter(|s| is_smoothed_key(s.node)).count(),
        3
    );
}
