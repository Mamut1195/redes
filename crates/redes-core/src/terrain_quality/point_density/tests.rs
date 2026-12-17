//! Paridad CLI–app (ticket 02): the survey's density at a spot is the «Densidad» layer's, without
//! building the mask.

use super::*;
use crate::model::Project;

const E0: f64 = 500_000.0;
const N0: f64 = 9_700_000.0;

/// A survey every `step` metres over a `side` metre square, on a gentle slope, without the points
/// `skip` leaves out.
fn surveyed(side: f64, step: f64, skip: impl Fn(f64, f64) -> bool) -> Terrain {
    let n = (side / step) as i32;
    let mut points = Vec::new();
    for j in 0..=n {
        for i in 0..=n {
            let (x, y) = (f64::from(i) * step, f64::from(j) * step);
            if !skip(x, y) {
                points.push(format!(
                    r#"{{"numero":"{}","e":{:.3},"n":{:.3},"z":{:.3},"descripcion":"TN","clase":"terreno"}}"#,
                    points.len() + 1,
                    E0 + x,
                    N0 + y,
                    2400.0 + 0.05 * x + 0.02 * y
                ));
            }
        }
    }
    let json = format!(
        r#"{{"schema":"redes.topografia/1","nombre":"densidad","crs":"EPSG:32717","datum_vertical":"egm2008","puntos":[{}],"quiebres":[],"contorno":[]}}"#,
        points.join(",")
    );
    let p = Project::new("densidad", "EPSG:32717");
    crate::survey::survey_terrain(&p, &json, std::path::Path::new("densidad.json"))
        .expect("the fixture imports")
        .0
}
/// A 1 km survey every 10 m with a 400 m square nobody walked into: hectares with no point at
/// all, inside the surface where long triangles cover them.
fn hectares_without_points() -> Terrain {
    let gap = |v: f64| (300.0 + 1e-9..700.0 - 1e-9).contains(&v);
    surveyed(1000.0, 10.0, |x, y| gap(x) && gap(y))
}

const COARSE_SIDE: u32 = 7;

/// Probes every 37 m from 100 m outside the terrain to 100 m beyond it.
fn probes_over(t: &Terrain) -> Vec<P2> {
    let mut out = Vec::new();
    let mut y = t.bbox.ymin - 100.0;
    while y <= t.bbox.ymax + 100.0 {
        let mut x = t.bbox.xmin - 100.0;
        while x <= t.bbox.xmax + 100.0 {
            out.push(P2::new(x, y));
            x += 37.0;
        }
        y += 37.0;
    }
    out
}

/// Paridad CLI–app (ticket 02): the density at a spot is the mask's, cell by cell, for a strict
/// and a lax threshold: surveyed hectares, empty ones a long triangle covers, empty ones it does
/// not, and off the surface.
#[test]
fn the_density_at_a_spot_is_the_masks() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    let probes = probes_over(&t);
    for max_edge in [DEFAULT_MAX_EDGE_M, 500.0] {
        let mask = SparseMask::build(&t, origin, max_edge, SPARSE_MASK_SIDE);
        // A coarse mask, where the cell under a centroid is often not one whose centre the
        // triangle holds.
        let coarse = SparseMask::build(&t, origin, max_edge, COARSE_SIDE);
        let (mut zero, mut none) = (0, 0);
        for &p in &probes {
            let expected = mask.points_per_ha(p);
            assert_eq!(
                survey_density_at(&t, origin, max_edge, p),
                expected,
                "at ({}, {}) with {max_edge} m",
                p.x - E0,
                p.y - N0
            );
            assert_eq!(
                density_probe(&t, origin, max_edge, COARSE_SIDE, p).0,
                coarse.points_per_ha(p),
                "coarse, at ({}, {}) with {max_edge} m",
                p.x - E0,
                p.y - N0
            );
            zero += usize::from(expected == Some(0.0));
            none += usize::from(expected.is_none());
        }
        assert!(none > 0, "probes off the surface");
        if max_edge == DEFAULT_MAX_EDGE_M {
            assert!(zero > 0, "empty hectares the long triangles cover");
        } else {
            assert_eq!(zero, 0, "nothing is long at {max_edge} m");
        }
    }
}

/// Paridad CLI–app (ticket 02): asked about one cell, a triangle marks exactly the cells the mask
/// marks for it, also the one under the centroid of a sliver narrower than a cell.
#[test]
fn a_spot_is_marked_by_the_same_cells_as_the_mask() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    let sliver = [[512.0, 512.0], [530.0, 512.5], [521.0, 513.0]];
    let wide = [[300.0, 300.0], [700.0, 320.0], [480.0, 690.0]];
    for corners in [sliver, wide] {
        let mut mask = SparseMask::build(&t, origin, f64::INFINITY, 64);
        assert!(mask.cells.iter().all(|c| *c == 0));
        mask.mark_triangle(corners);
        let grid = mask.grid();
        let mut marked = 0;
        for r in 0..grid.height {
            for k in 0..grid.width {
                let in_mask = mask.cells[grid.index(k, r)] == MARKED;
                assert_eq!(grid.marks(corners, k, r), in_mask, "cell ({k}, {r})");
                marked += usize::from(in_mask);
            }
        }
        assert!(marked > 0);
    }
}

/// Paridad CLI–app (ticket 02): on every node of the chain demo, which lies on its surveyed crop,
/// the density is the one the app's inspector reads from the «Densidad» layer.
#[test]
fn the_density_on_each_node_of_the_chain_is_the_inspectors() {
    let p = crate::demo_cadena::cadena().unwrap();
    let t = p.terrain.as_ref().expect("the chain lies on its crop");
    let origin = P2::new(p.origin.x, p.origin.y);
    for max_edge in [DEFAULT_MAX_EDGE_M, 10.0] {
        let mask = SparseMask::build(t, origin, max_edge, SPARSE_MASK_SIDE);
        for n in p.nodes.iter().filter(|n| !n.deleted) {
            let density = survey_density_at(t, origin, max_edge, n.pos);
            assert_eq!(density, mask.points_per_ha(n.pos), "{}", n.code);
            assert!(density.is_some(), "{} is on the crop", n.code);
        }
    }
    let far = P2::new(t.bbox.xmax + 1_000.0, t.bbox.ymax + 1_000.0);
    assert_eq!(survey_density_at(t, origin, DEFAULT_MAX_EDGE_M, far), None);
}

/// Paridad CLI–app (ticket 02, REN): an empty hectare is judged by the triangles around it, not
/// by every triangle of the surface.
#[test]
fn the_density_at_a_spot_looks_only_at_the_triangles_near_it() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    let middle = P2::new(E0 + 450.0, N0 + 450.0);
    let (density, examined) =
        density_probe(&t, origin, DEFAULT_MAX_EDGE_M, SPARSE_MASK_SIDE, middle);
    assert_eq!(density, Some(0.0));
    assert!(examined > 0, "the long triangles over the gap");
    assert!(
        examined * 100 < t.tris.len(),
        "{examined} of {} triangles",
        t.tris.len()
    );
}

/// Paridad CLI–app (ticket 07, CA-15): `terreno aspecto` counts the triangles the «Densidad»
/// layer's legend counts, without building the mask.
#[test]
fn ca_15_the_long_triangles_are_the_legend_s() {
    let t = hectares_without_points();
    let origin = P2::new(E0, N0);
    for max_edge in [10.0, 14.0, 15.0, 50.0, 1000.0] {
        let mask = SparseMask::build(&t, origin, max_edge, SPARSE_MASK_SIDE);
        assert_eq!(
            long_triangle_count(&t, max_edge),
            mask.long_triangles,
            "{max_edge}"
        );
    }
    assert!(long_triangle_count(&t, 15.0) > 0, "the gap is marked");
    assert_eq!(long_triangle_count(&t, 1000.0), 0);
}
