//! False terraces of a TIN built from contours (F21-08): flat triangles whose three corners have
//! the same height, typically three vertices of one contour where it bends. The quality report
//! counts them (`W_TOPO_TERRAZAS`); `importar topografia --sin-terrazas` flips them away here.
//!
//! The flip only re-pairs surveyed vertices: no vertex is added, moved or given a height, and no
//! constraint edge (a breakline, a contour, the boundary) is touched, so `z_at` at every surveyed
//! point stays the same. What changes is the interpolation between contours, which is why it is an
//! explicit choice of the user and the project's `fuentes` records it (D21).

use std::collections::{HashMap, HashSet};

use serde::Serialize;

use crate::geom::P2;
use crate::terrain::{Terrain, segments_cross};

/// Heights closer than this are the same height (the import's rule for repeated points); a
/// triangle with its three corners this close is flat.
pub const SAME_HEIGHT_M: f64 = 0.001;

/// What `--sin-terrazas` did, for the envelope and the project's sources.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
pub struct TerraceFlips {
    #[serde(rename = "triangulos_planos_antes")]
    pub flat_before: usize,
    #[serde(rename = "triangulos_planos_despues")]
    pub flat_after: usize,
    #[serde(rename = "aristas_volteadas")]
    pub flipped_edges: usize,
}

impl TerraceFlips {
    /// The line the project's `fuentes` keep for the surface.
    pub fn source_note(&self) -> String {
        format!(
            "sin terrazas (--sin-terrazas): {} arista(s) volteada(s), triángulos planos {} → {}; las cotas de los puntos no cambian",
            self.flipped_edges, self.flat_before, self.flat_after
        )
    }
}

/// The three corners of the triangle have the same height (within a millimetre).
pub fn is_flat(t: &Terrain, tri: &[u32; 3]) -> bool {
    let [a, b, c] = tri.map(|i| t.points[i as usize].z);
    a.max(b).max(c) - a.min(b).min(c) <= SAME_HEIGHT_M
}

pub fn count_flat(t: &Terrain) -> usize {
    t.tris.iter().filter(|tri| is_flat(t, tri)).count()
}

fn edge_key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

/// Flips the edges of flat triangles where the quadrilateral with the neighbour is convex, the
/// edge is not a constraint and the neighbour's far corner has another height. Each flip leaves
/// two triangles that both hold that corner, so the count of flat triangles drops by one and never
/// grows: the loop ends. A flat triangle with no such edge (inside the top contour of a summit,
/// against the hull) stays, and the quality report still lists it.
pub fn flip_flat_triangles(t: &mut Terrain) -> TerraceFlips {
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
            match best_flip(t, &tris, k, &sharing, &constraints) {
                Some(flip) => {
                    apply(&mut tris, &mut sharing, flip);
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

/// A flip of the edge `a`–`b` between the flat triangle `flat` (far corner `c`) and its neighbour
/// `other` (far corner `d`).
#[derive(Clone, Copy, Debug)]
struct Flip {
    flat: usize,
    other: usize,
    a: u32,
    b: u32,
    c: u32,
    d: u32,
}

/// The longest flippable edge first: in a bend of a contour that is the chord across it.
fn best_flip(
    t: &Terrain,
    tris: &[[u32; 3]],
    k: usize,
    sharing: &HashMap<[u32; 2], Vec<usize>>,
    constraints: &HashSet<[u32; 2]>,
) -> Option<Flip> {
    let tri = tris[k];
    let plan = |i: u32| {
        let p = t.points[i as usize];
        P2::new(p.e, p.n)
    };
    let mut edges: Vec<(f64, Flip)> = Vec::with_capacity(3);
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
            Flip {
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

/// Replaces `a b c` and `b a d` with `c a d` and `c d b`, keeping the winding of the original
/// triangle, and moves the edges `b c` and `a d` to the triangle that now holds them.
fn apply(tris: &mut [[u32; 3]], sharing: &mut HashMap<[u32; 2], Vec<usize>>, f: Flip) {
    let Flip {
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

#[cfg(test)]
mod tests;
