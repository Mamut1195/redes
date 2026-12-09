use super::*;
use crate::terrain::{SurfacePoint, TinInput, VerticalDatum};
use crate::terrain_quality::{QualityOptions, assess};
use std::collections::{HashMap, HashSet};

fn tin(points: &[(f64, f64, f64)], chains: &[&[u32]]) -> Terrain {
    let constraints = chains
        .iter()
        .flat_map(|c| c.windows(2).map(|w| [w[0], w[1]]))
        .collect();
    let input = TinInput {
        points: points
            .iter()
            .map(|&(e, n, z)| SurfacePoint::new(e, n, z))
            .collect(),
        constraints,
        ..TinInput::default()
    };
    Terrain::triangulate("curvas", VerticalDatum::Undeclared, input).expect("no crossing")
}

/// A contour at 10 m bending up into a valley between two straight contours at 9 m and 11 m:
/// the Delaunay triangle across the bend joins three points of the 10 m contour.
fn bend() -> Terrain {
    tin(
        &[
            (0.0, 0.0, 10.0),
            (5.0, 4.0, 10.0),
            (10.0, 0.0, 10.0),
            (0.0, -3.0, 9.0),
            (10.0, -3.0, 9.0),
            (0.0, 9.0, 11.0),
            (10.0, 9.0, 11.0),
        ],
        &[&[0, 1, 2], &[3, 4], &[5, 6]],
    )
}

fn edges(t: &Terrain) -> HashSet<[u32; 2]> {
    t.tris
        .iter()
        .flat_map(|tri| (0..3).map(move |k| edge_key(tri[k], tri[(k + 1) % 3])))
        .collect()
}

fn signed_area(t: &Terrain, tri: &[u32; 3]) -> f64 {
    let [a, b, c] = tri.map(|i| t.points[i as usize]);
    ((b.e - a.e) * (c.n - a.n) - (c.e - a.e) * (b.n - a.n)) * 0.5
}

#[test]
fn the_bend_of_a_contour_makes_a_flat_triangle_and_the_flip_removes_it() {
    let mut t = bend();
    assert_eq!(count_flat(&t), 1, "{:?}", t.tris);
    let flips = flip_flat_triangles(&mut t);
    assert_eq!(
        flips,
        TerraceFlips {
            flat_before: 1,
            flat_after: 0,
            flipped_edges: 1
        }
    );
    assert_eq!(count_flat(&t), 0);
}

#[test]
fn the_flip_keeps_heights_constraints_winding_and_area() {
    let before = bend();
    let mut after = bend();
    flip_flat_triangles(&mut after);
    assert_eq!(before.points, after.points);
    assert_eq!(before.tris.len(), after.tris.len());
    for p in &before.points {
        let at = P2::new(p.e, p.n);
        assert_eq!(after.z_at(at), Some(p.z), "surveyed point {p:?}");
    }
    let kept = edges(&after);
    for &[a, b] in &after.constraints {
        assert!(kept.contains(&edge_key(a, b)), "constraint {a}-{b} lost");
    }
    for tri in &after.tris {
        assert!(signed_area(&after, tri) > 0.0, "{tri:?} turned clockwise");
    }
    let total = |t: &Terrain| t.tris.iter().map(|tri| signed_area(t, tri)).sum::<f64>();
    assert!((total(&before) - total(&after)).abs() < 1e-9);
    // In the bend the flipped TIN now rises from the 10 m contour to the 11 m one.
    let mid_bend = P2::new(5.0, 2.0);
    assert_eq!(before.z_at(mid_bend), Some(10.0));
    assert!(after.z_at(mid_bend).unwrap() < 10.0);
}

#[test]
fn a_flat_top_inside_a_summit_contour_stays_flat() {
    let mut t = tin(
        &[
            (0.0, 0.0, 20.0),
            (10.0, 0.0, 20.0),
            (10.0, 10.0, 20.0),
            (0.0, 10.0, 20.0),
            (-10.0, -10.0, 19.0),
            (20.0, -10.0, 19.0),
            (20.0, 20.0, 19.0),
            (-10.0, 20.0, 19.0),
        ],
        &[&[0, 1, 2, 3, 0], &[4, 5, 6, 7, 4]],
    );
    assert_eq!(count_flat(&t), 2);
    let flips = flip_flat_triangles(&mut t);
    assert_eq!(flips.flipped_edges, 0);
    assert_eq!(
        flips.flat_after, 2,
        "no height to flip to: only a spot height would do"
    );
}

#[test]
fn the_flip_never_touches_a_constraint() {
    // The same bend with the chord across it given as a breakline: it must stay.
    let mut t = tin(
        &[
            (0.0, 0.0, 10.0),
            (5.0, 4.0, 10.0),
            (10.0, 0.0, 10.0),
            (0.0, -3.0, 9.0),
            (10.0, -3.0, 9.0),
            (0.0, 9.0, 11.0),
            (10.0, 9.0, 11.0),
        ],
        &[&[0, 1, 2, 0], &[3, 4], &[5, 6]],
    );
    let flips = flip_flat_triangles(&mut t);
    assert_eq!(flips.flipped_edges, 0);
    assert_eq!(flips.flat_after, 1);
}

#[test]
fn the_quality_report_warns_of_the_flat_triangles_with_their_place() {
    let t = bend();
    let q = assess(&t, &QualityOptions::default(), Default::default());
    assert_eq!(q.terraces.total, 1);
    let place = &q.terraces.locations[0];
    assert!((place.e - 5.0).abs() < 1e-9 && (place.n - 4.0 / 3.0).abs() < 1e-9);
    assert_eq!(place.z, Some(10.0));
    assert!((place.value - 20.0).abs() < 1e-9, "area {}", place.value);
    let warning = q
        .warnings()
        .into_iter()
        .find(|d| d.code == "W_TOPO_TERRAZAS")
        .expect("W_TOPO_TERRAZAS");
    assert!(
        warning.message.starts_with("1 triángulo(s) planos"),
        "{}",
        warning.message
    );
    let mut flipped = bend();
    flip_flat_triangles(&mut flipped);
    let q = assess(&flipped, &QualityOptions::default(), Default::default());
    assert_eq!(q.terraces.total, 0);
    assert!(q.warnings().iter().all(|d| d.code != "W_TOPO_TERRAZAS"));
}

#[test]
fn a_flat_triangle_within_a_millimetre_counts_and_one_beyond_does_not() {
    let mut t = bend();
    t.points[1].z = 10.0 + SAME_HEIGHT_M * 0.9;
    assert_eq!(count_flat(&t), 1);
    t.points[1].z = 10.0 + SAME_HEIGHT_M * 1.5;
    assert_eq!(count_flat(&t), 0);
}

#[test]
fn a_flip_that_would_fold_a_triangle_over_is_not_made() {
    // The neighbour's far corner lies beyond the end of the flat triangle's edge: the two
    // triangles make a non-convex quadrilateral and the other diagonal would leave it.
    let points = vec![
        SurfacePoint::new(0.0, 0.0, 10.0),
        SurfacePoint::new(10.0, 0.0, 10.0),
        SurfacePoint::new(5.0, 2.0, 10.0),
        SurfacePoint::new(14.0, -1.0, 9.0),
    ];
    let mut t = Terrain::from_mesh(&bend(), points, vec![[0, 1, 2], [1, 0, 3]]);
    let flips = flip_flat_triangles(&mut t);
    assert_eq!(flips.flipped_edges, 0);
    assert_eq!(flips.flat_after, 1);
    assert_eq!(t.tris, vec![[0, 1, 2], [1, 0, 3]]);
}

/// The Civil 3D contours of the F21-08 fixture, as the import triangulates them: their bends in
/// the ravine and on the ridge leave fans of flat triangles.
fn fixture_contours() -> Terrain {
    let survey: serde_json::Value = serde_json::from_str(include_str!(
        "../../../redes-cli/tests/fixtures/curvas_civil3d/curvas_civil3d.topografia.json"
    ))
    .expect("the fixture is JSON");
    let mut index = HashMap::new();
    let mut points = Vec::new();
    for (k, q) in survey["puntos"]
        .as_array()
        .expect("points")
        .iter()
        .enumerate()
    {
        index.insert(q["numero"].as_str().expect("number").to_string(), k as u32);
        let at = |c: &str| q[c].as_f64().expect("coordinate");
        points.push((at("e"), at("n"), at("z")));
    }
    let chains: Vec<Vec<u32>> = survey["quiebres"]
        .as_array()
        .expect("breaklines")
        .iter()
        .map(|b| {
            b["puntos"]
                .as_array()
                .expect("breakline points")
                .iter()
                .map(|n| index[n.as_str().expect("number")])
                .collect()
        })
        .collect();
    let chains: Vec<&[u32]> = chains.iter().map(Vec::as_slice).collect();
    tin(&points, &chains)
}

#[test]
fn the_compact_neighbourhood_flips_the_same_tin_as_the_map_of_every_edge() {
    let mut compact = fixture_contours();
    let mut reference = fixture_contours();
    assert!(count_flat(&compact) > 50, "{}", count_flat(&compact));
    let flips = flip_flat_triangles(&mut compact);
    let expected = reference_flip(&mut reference);
    assert_eq!(flips, expected);
    assert!(flips.flipped_edges > 50, "{flips:?}");
    assert_eq!(compact.tris, reference.tris);
}

#[test]
fn the_neighbourhood_holds_only_the_edges_of_the_flat_triangles() {
    let t = fixture_contours();
    let flat: Vec<u32> = (0..t.tris.len() as u32)
        .filter(|&k| is_flat(&t, &t.tris[k as usize]))
        .collect();
    let around = FlatEdges::around(&t, &t.tris, &flat);
    let flat_edges: HashSet<[u32; 2]> = flat
        .iter()
        .flat_map(|&k| triangle_edges(t.tris[k as usize]))
        .collect();
    assert_eq!(around.keys.len(), flat_edges.len());
    assert!(
        around.keys.len() < edges(&t).len() / 2,
        "{}",
        around.keys.len()
    );
    for (key, owners) in around.keys.iter().zip(&around.owners) {
        let holders = t
            .tris
            .iter()
            .enumerate()
            .filter(|(_, tri)| triangle_edges(**tri).contains(key))
            .map(|(k, _)| k as u32)
            .collect::<Vec<_>>();
        let mut kept: Vec<u32> = owners.iter().copied().filter(|&o| o != NONE).collect();
        kept.sort_unstable();
        assert_eq!(kept, holders, "edge {key:?}");
    }
    let constraints = t
        .constraints
        .iter()
        .map(|&[a, b]| edge_key(a, b))
        .collect::<HashSet<_>>();
    for (key, is) in around.keys.iter().zip(&around.constraint) {
        assert_eq!(*is, constraints.contains(key), "edge {key:?}");
    }
}

// The flip as it was before F21-06e, with a map of every edge of the TIN: the compact
// neighbourhood must give the same TIN, triangle by triangle.
fn reference_flip(t: &mut Terrain) -> TerraceFlips {
    let flat_before = count_flat(t);
    let mut flips = TerraceFlips {
        flat_before,
        flat_after: flat_before,
        flipped_edges: 0,
    };
    if flat_before == 0 {
        return flips;
    }
    let constraints: HashSet<[u32; 2]> =
        t.constraints.iter().map(|&[a, b]| edge_key(a, b)).collect();
    let mut sharing: HashMap<[u32; 2], Vec<usize>> = HashMap::with_capacity(t.tris.len() * 2);
    for (k, tri) in t.tris.iter().enumerate() {
        for e in 0..3 {
            sharing
                .entry(edge_key(tri[e], tri[(e + 1) % 3]))
                .or_default()
                .push(k);
        }
    }
    let mut tris = std::mem::take(&mut t.tris);
    let mut flat: Vec<usize> = (0..tris.len()).filter(|&k| is_flat(t, &tris[k])).collect();
    // A fan of flat triangles in a bend opens from its outer chord in: each pass flips the ones
    // that now border another height, until a pass flips nothing.
    loop {
        let before_pass = flat.len();
        let mut still_flat = Vec::with_capacity(before_pass);
        for k in flat {
            match reference_best_flip(t, &tris, k, &sharing, &constraints) {
                Some(flip) => {
                    reference_apply(&mut tris, &mut sharing, flip);
                    flips.flipped_edges += 1;
                }
                None => still_flat.push(k),
            }
        }
        flat = still_flat;
        if flat.is_empty() || flat.len() == before_pass {
            break;
        }
    }
    t.tris = tris;
    t.reindexar();
    flips.flat_after = count_flat(t);
    flips
}

#[derive(Clone, Copy, Debug)]
struct ReferenceFlip {
    flat: usize,
    other: usize,
    a: u32,
    b: u32,
    c: u32,
    d: u32,
}

fn reference_best_flip(
    t: &Terrain,
    tris: &[[u32; 3]],
    k: usize,
    sharing: &HashMap<[u32; 2], Vec<usize>>,
    constraints: &HashSet<[u32; 2]>,
) -> Option<ReferenceFlip> {
    let tri = tris[k];
    let plan = |i: u32| {
        let p = t.points[i as usize];
        P2::new(p.e, p.n)
    };
    let mut edges: Vec<(f64, ReferenceFlip)> = Vec::with_capacity(3);
    for e in 0..3 {
        let (a, b, c) = (tri[e], tri[(e + 1) % 3], tri[(e + 2) % 3]);
        let key = edge_key(a, b);
        if constraints.contains(&key) {
            continue;
        }
        let neighbour = sharing
            .get(&key)
            .and_then(|owners| owners.iter().find(|&&o| o != k));
        let Some(&other) = neighbour else {
            continue;
        };
        let Some(&d) = tris[other].iter().find(|&&v| v != a && v != b) else {
            continue;
        };
        let level = t.points[c as usize].z;
        if (t.points[d as usize].z - level).abs() <= SAME_HEIGHT_M {
            continue;
        }
        if !segments_cross(plan(a), plan(b), plan(c), plan(d)) {
            continue;
        }
        let length = plan(a).dist(plan(b));
        edges.push((
            length,
            ReferenceFlip {
                flat: k,
                other,
                a,
                b,
                c,
                d,
            },
        ));
    }
    edges
        .into_iter()
        .max_by(|x, y| x.0.total_cmp(&y.0))
        .map(|(_, f)| f)
}

fn reference_apply(
    tris: &mut [[u32; 3]],
    sharing: &mut HashMap<[u32; 2], Vec<usize>>,
    f: ReferenceFlip,
) {
    let ReferenceFlip {
        flat,
        other,
        a,
        b,
        c,
        d,
    } = f;
    tris[flat] = [c, a, d];
    tris[other] = [c, d, b];
    sharing.remove(&edge_key(a, b));
    sharing.insert(edge_key(c, d), vec![flat, other]);
    let mut move_edge = |edge: [u32; 2], from: usize, to: usize| {
        if let Some(owners) = sharing.get_mut(&edge) {
            for o in owners.iter_mut().filter(|o| **o == from) {
                *o = to;
            }
        }
    };
    move_edge(edge_key(b, c), flat, other);
    move_edge(edge_key(a, d), other, flat);
}
