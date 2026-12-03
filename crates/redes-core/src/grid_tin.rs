//! An elevation grid triangulated cell by cell (F21-06d): a grid alone needs no Delaunay. Each
//! cell is split by its north-west–south-east diagonal into two triangles, and a triangle enters
//! only if its three nodes have a height; nothing is filled in across a nodata node (D4).

use crate::terrain::SurfacePoint;

/// The diagonal every cell is split by, so `z_at` inside a cell is the plane of one of its halves.
pub const DIAGONAL: &str = "dos triángulos por celda, diagonal noroeste–sureste";

/// A grid node by row (south from the north-west node) and column (east).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridGeometry {
    pub northwest_e: f64,
    pub northwest_n: f64,
    pub cell_m: f64,
    pub rows: usize,
    pub cols: usize,
}

impl GridGeometry {
    pub fn node(&self, row: usize, col: usize) -> (f64, f64) {
        (
            self.northwest_e + col as f64 * self.cell_m,
            self.northwest_n - row as f64 * self.cell_m,
        )
    }
}

/// The TIN of a grid: vertices are the nodes some triangle uses, in row order.
pub struct GridTin {
    pub points: Vec<SurfacePoint>,
    pub tris: Vec<[u32; 3]>,
    /// Nodes without a height (nodata or not finite).
    pub nodata_nodes: usize,
}

/// Triangulates `values` (row by row from the north-west node) with `has_height` telling which
/// nodes have one. Triangles are counter-clockwise in plan.
pub fn triangulate(g: &GridGeometry, values: &[f64], has_height: impl Fn(f64) -> bool) -> GridTin {
    let cols = g.cols;
    let valid: Vec<bool> = values.iter().map(|&z| has_height(z)).collect();
    let nodata_nodes = valid.iter().filter(|v| !**v).count();
    let mut tris: Vec<[u32; 3]> = Vec::with_capacity(2 * g.rows.saturating_sub(1) * cols);
    for row in 0..g.rows.saturating_sub(1) {
        for col in 0..cols.saturating_sub(1) {
            let nw = row * cols + col;
            let (ne, sw, se) = (nw + 1, nw + cols, nw + cols + 1);
            for tri in [[nw, sw, se], [nw, se, ne]] {
                if tri.iter().all(|&k| valid[k]) {
                    tris.push(tri.map(|k| k as u32));
                }
            }
        }
    }
    let mut vertex = vec![u32::MAX; values.len()];
    for tri in &tris {
        for &k in tri {
            vertex[k as usize] = 0;
        }
    }
    let mut points = Vec::new();
    for (k, v) in vertex.iter_mut().enumerate() {
        if *v == 0 {
            *v = points.len() as u32;
            let (e, n) = g.node(k / cols, k % cols);
            points.push(SurfacePoint::new(e, n, values[k]));
        }
    }
    for tri in &mut tris {
        *tri = tri.map(|k| vertex[k as usize]);
    }
    GridTin {
        points,
        tris,
        nodata_nodes,
    }
}

#[cfg(test)]
mod tests;
