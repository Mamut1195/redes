use super::*;
use crate::geom::P2;
use crate::terrain::{Terrain, VerticalDatum};

const NODATA: f64 = -9999.0;

fn geometry(rows: usize, cols: usize) -> GridGeometry {
    GridGeometry {
        northwest_e: 500_000.0,
        northwest_n: 9_800_000.0,
        cell_m: 2.0,
        rows,
        cols,
    }
}

fn z_of(e: f64, n: f64) -> f64 {
    100.0 + 0.3 * (e - 500_000.0) - 0.2 * (n - 9_800_000.0) + ((e * 0.7).sin() * (n * 0.3).cos())
}

fn values(g: &GridGeometry) -> Vec<f64> {
    (0..g.rows * g.cols)
        .map(|k| {
            let (e, n) = g.node(k / g.cols, k % g.cols);
            z_of(e, n)
        })
        .collect()
}

fn has_height(z: f64) -> bool {
    z != NODATA
}

fn area(points: &[SurfacePoint], t: [u32; 3]) -> f64 {
    let [a, b, c] = t.map(|i| points[i as usize]);
    0.5 * ((b.e - a.e) * (c.n - a.n) - (c.e - a.e) * (b.n - a.n))
}

/// Two counter-clockwise triangles per cell, every node a vertex, nothing more.
#[test]
fn a_full_grid_gives_two_counter_clockwise_triangles_per_cell() {
    let g = geometry(5, 7);
    let tin = triangulate(&g, &values(&g), has_height);
    assert_eq!(tin.points.len(), 35);
    assert_eq!(tin.tris.len(), 2 * 4 * 6);
    assert_eq!(tin.nodata_nodes, 0);
    for &t in &tin.tris {
        assert!((area(&tin.points, t) - 2.0).abs() < 1e-6, "{t:?}");
    }
}

/// Inside a cell the height is the plane of the half the north-west–south-east diagonal puts the
/// point in: what `z_at` of the TIN answers is that interpolation, nothing smoother.
#[test]
fn the_height_inside_a_cell_is_the_plane_of_its_half() {
    let g = geometry(6, 6);
    let v = values(&g);
    let tin = triangulate(&g, &v, has_height);
    let terrain = Terrain::from_triangles("malla", VerticalDatum::Egm2008, tin.points, tin.tris);
    let (row, col) = (2, 3);
    let (w, n) = g.node(row, col);
    let at = |r: usize, c: usize| v[r * g.cols + c];
    let (nw, ne, sw, se) = (
        at(row, col),
        at(row, col + 1),
        at(row + 1, col),
        at(row + 1, col + 1),
    );
    for (u, d) in [
        (0.25, 0.75),
        (0.75, 0.25),
        (0.1, 0.2),
        (0.6, 0.9),
        (0.5, 0.5),
    ] {
        let p = P2::new(w + u * g.cell_m, n - d * g.cell_m);
        let expected = if d >= u {
            nw + u * (se - sw) + d * (sw - nw)
        } else {
            nw + u * (ne - nw) + d * (se - ne)
        };
        let z = terrain.z_at(p).unwrap();
        assert!((z - expected).abs() < 1e-9, "({u}, {d}): {z} vs {expected}");
    }
    for r in 0..g.rows {
        for c in 0..g.cols {
            let (e, n) = g.node(r, c);
            assert!((terrain.z_at(P2::new(e, n)).unwrap() - at(r, c)).abs() < 1e-9);
        }
    }
}

/// A nodata node takes out the triangles that touch it, and an isolated node is no vertex.
#[test]
fn a_nodata_node_leaves_its_triangles_out() {
    let g = geometry(4, 4);
    let mut v = values(&g);
    v[g.cols + 1] = NODATA;
    v[3 * g.cols + 3] = f64::NAN;
    let tin = triangulate(&g, &v, |z| z.is_finite() && z != NODATA);
    assert_eq!(tin.nodata_nodes, 2);
    // Node (1, 1) touches six triangles; node (3, 3), the south-east corner, both of its cell.
    assert_eq!(tin.tris.len(), 18 - 6 - 2);
    // Node (0, 0) is left in no triangle.
    assert_eq!(tin.points.len(), 16 - 2 - 1);
    let terrain = Terrain::from_triangles("malla", VerticalDatum::Egm2008, tin.points, tin.tris);
    let (e, n) = g.node(1, 1);
    assert_eq!(terrain.z_at(P2::new(e + 0.5, n - 0.2)), None);
    assert!(terrain.z_at(P2::new(e + 2.5, n - 0.5)).is_some());
}
