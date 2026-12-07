//! Shading normals of a terrain's GPU tiles (F21-06 part B, F21-01): derived from the full TIN
//! and cached by [`Terrain`] like its pyramid, so they live with it (F15-15b).

use std::collections::HashMap;

use crate::terrain::Terrain;

pub(crate) const SMOOTH: u16 = u16::MAX;

/// Per-vertex normals of the full TIN, split at the breaklines: a vertex on a breakline has one
/// normal per wedge between its breakline edges, so a gully or a cut keeps its sharp edge. Taken
/// from the full TIN (not from each tile), a vertex shades the same in every tile and level that
/// shows it: no seams at the tile borders.
#[derive(Clone, Debug, Default)]
pub struct TerrainShading {
    smooth: Vec<PackedNormal>,
    pub(crate) creases: HashMap<u32, Crease>,
}

/// A breakline vertex: the plan angles of its breakline edges, sorted, and the normal of each
/// wedge of triangles from one of those edges to the next.
#[derive(Clone, Debug)]
pub(crate) struct Crease {
    from: Vec<f64>,
    normals: Vec<PackedNormal>,
}

impl TerrainShading {
    pub fn build(t: &Terrain) -> TerrainShading {
        let n = t.points.len();
        let mut directions: HashMap<u32, Vec<f64>> = HashMap::new();
        for &[a, b] in &t.constraints {
            if a == b || a as usize >= n || b as usize >= n {
                continue;
            }
            directions.entry(a).or_default().push(edge_angle(t, a, b));
            directions.entry(b).or_default().push(edge_angle(t, b, a));
        }
        for d in directions.values_mut() {
            d.sort_by(f64::total_cmp);
            d.dedup();
        }
        let mut smooth = vec![[0f32; 3]; n];
        let mut wedge_sums: HashMap<u32, Vec<[f64; 3]>> = directions
            .iter()
            .map(|(v, d)| (*v, vec![[0.0; 3]; d.len()]))
            .collect();
        for tri in &t.tris {
            let face = face_normal(t, *tri);
            for k in 0..3 {
                let v = tri[k];
                match directions.get(&v).zip(wedge_sums.get_mut(&v)) {
                    None => {
                        let s = &mut smooth[v as usize];
                        for i in 0..3 {
                            s[i] += face[i] as f32;
                        }
                    }
                    Some((dirs, sums)) => {
                        let at = corner_angle(t, v, tri[(k + 1) % 3], tri[(k + 2) % 3]);
                        let sum = &mut sums[wedge_of(dirs, at)];
                        for i in 0..3 {
                            sum[i] += face[i];
                        }
                    }
                }
            }
        }
        let creases = directions
            .into_iter()
            .map(|(v, dirs)| {
                let normals = wedge_sums[&v].iter().map(|s| encode_normal(*s)).collect();
                (
                    v,
                    Crease {
                        from: dirs,
                        normals,
                    },
                )
            })
            .collect();
        TerrainShading {
            smooth: smooth
                .into_iter()
                .map(|s| encode_normal(s.map(f64::from)))
                .collect(),
            creases,
        }
    }

    /// The normal of vertex `v` in a triangle whose other corners are `a` and `b`, and which of
    /// its wedges that is ([`SMOOTH`] off the breaklines).
    pub(crate) fn normal_at(&self, t: &Terrain, v: u32, a: u32, b: u32) -> (PackedNormal, u16) {
        match self.creases.get(&v) {
            None => (self.smooth[v as usize], SMOOTH),
            Some(crease) => {
                let w = wedge_of(&crease.from, corner_angle(t, v, a, b));
                (crease.normals[w], w as u16)
            }
        }
    }

    /// Bytes this shading keeps in memory.
    pub fn memory_bytes(&self) -> usize {
        self.smooth.len() * 4
            + self
                .creases
                .values()
                .map(|c| 64 + c.from.len() * 12)
                .sum::<usize>()
    }
}

fn edge_angle(t: &Terrain, from: u32, to: u32) -> f64 {
    let (a, b) = (t.points[from as usize], t.points[to as usize]);
    (b.n - a.n).atan2(b.e - a.e)
}

/// Direction of the bisector of the corner at `v` between `a` and `b`, in plan.
fn corner_angle(t: &Terrain, v: u32, a: u32, b: u32) -> f64 {
    let p = t.points[v as usize];
    let unit = |q: u32| {
        let q = t.points[q as usize];
        let (dx, dy) = (q.e - p.e, q.n - p.n);
        let len = dx.hypot(dy).max(1e-12);
        (dx / len, dy / len)
    };
    let (ua, ub) = (unit(a), unit(b));
    (ua.1 + ub.1).atan2(ua.0 + ub.0)
}

/// The wedge (index of its starting breakline direction, sorted ascending) holding `angle`.
fn wedge_of(directions: &[f64], angle: f64) -> usize {
    match directions.iter().rposition(|&d| d <= angle) {
        Some(i) => i,
        None => directions.len() - 1,
    }
}

/// Upward face normal weighted by the triangle's area, from coordinates relative to its first
/// vertex (absolute UTM products would lose the small differences).
fn face_normal(t: &Terrain, tri: [u32; 3]) -> [f64; 3] {
    let [a, b, c] = tri.map(|i| t.points[i as usize]);
    let u = [b.e - a.e, b.n - a.n, b.z - a.z];
    let w = [c.e - a.e, c.n - a.n, c.z - a.z];
    let n = [
        u[1] * w[2] - u[2] * w[1],
        u[2] * w[0] - u[0] * w[2],
        u[0] * w[1] - u[1] * w[0],
    ];
    if n[2] < 0.0 { n.map(|v| -v) } else { n }
}

/// A unit normal in 4 bytes: octahedral, two snorm16 (F21-01). The three snorm8 used before
/// moved the normal in steps of ~0.45°, and the vertical exaggeration multiplied them: a smooth
/// slope lit at a grazing angle showed bands one or two grey levels apart. This keeps the vertex at
/// 16 bytes with steps of ~0.005°.
pub type PackedNormal = [i16; 2];

/// Packs a normal (any length; a degenerate one becomes vertical) octahedrally in two snorm16.
pub fn encode_normal(n: [f64; 3]) -> PackedNormal {
    let len = n[0].abs() + n[1].abs() + n[2].abs();
    if len < 1e-12 || !len.is_finite() {
        return [0, 0];
    }
    let (x, y, z) = (n[0] / len, n[1] / len, n[2] / len);
    let (x, y) = if z >= 0.0 {
        (x, y)
    } else {
        ((1.0 - y.abs()) * x.signum(), (1.0 - x.abs()) * y.signum())
    };
    [x, y].map(|v| (v * 32767.0).round().clamp(-32767.0, 32767.0) as i16)
}

/// The unit normal of [`encode_normal`], as the shader decodes it.
pub fn decode_normal(e: PackedNormal) -> [f64; 3] {
    let (x, y) = (f64::from(e[0]) / 32767.0, f64::from(e[1]) / 32767.0);
    let z = 1.0 - x.abs() - y.abs();
    let t = (-z).max(0.0);
    let x = if x >= 0.0 { x - t } else { x + t };
    let y = if y >= 0.0 { y - t } else { y + t };
    let len = (x * x + y * y + z * z).sqrt().max(1e-12);
    [x / len, y / len, z / len]
}
