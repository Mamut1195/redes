use super::*;
use crate::terrain::{SurfacePoint, TinInput, VerticalDatum};
use crate::terrain_quality::{QualityOptions, assess};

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
