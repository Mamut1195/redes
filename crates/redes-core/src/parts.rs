//! Geometría paramétrica de las piezas de la red: pozos, tuberías, válvulas, hidrantes, tanques,
//! descargas, cámaras y sumideros.
//!
//! Todo se genera como **triángulos con su normal y su color** en coordenadas locales; la vista
//! los coloca, los ordena por profundidad y los dibuja. No hay mallas externas ni texturas: la
//! forma sale de los parámetros (diámetro, profundidad, tipo), que son los mismos que el
//! inspector muestra.
//!
//! Reglas:
//! - El origen local de cada pieza es el **centro de su base** (z = 0), salvo los tubos, que se
//!   generan directamente en coordenadas de mundo.
//! - El color se calcula aquí: normal · luz + ambiente, para que una tapa metálica y un muro de
//!   hormigón se distingan sin texturas.

use serde::{Deserialize, Serialize};

use crate::geom::P3;

/// Luz direccional normalizada (desde el noroeste, 45°).
const LUZ: [f32; 3] = [0.45, 0.52, 0.72];

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Material {
    pub color: [f32; 3],
    /// Metal: refleja más y tiene brillo especular aproximado.
    pub metal: bool,
}

impl Material {
    pub const fn new(r: f32, g: f32, b: f32) -> Material {
        Material {
            color: [r, g, b],
            metal: false,
        }
    }
    pub const fn metal(r: f32, g: f32, b: f32) -> Material {
        Material {
            color: [r, g, b],
            metal: true,
        }
    }
}

pub const HORMIGON: Material = Material::new(0.66, 0.63, 0.57);
pub const HORMIGON_OSCURO: Material = Material::new(0.42, 0.41, 0.39);
pub const HIERRO: Material = Material::metal(0.42, 0.45, 0.52);
pub const PVC: Material = Material::new(0.80, 0.77, 0.64);
pub const AGUA: Material = Material::new(0.25, 0.48, 0.78);
pub const PLASTICO: Material = Material::new(0.30, 0.36, 0.42);
pub const LATON: Material = Material::metal(0.68, 0.58, 0.34);

/// Un triángulo listo para dibujar: tres vértices y su color ya sombreado.
#[derive(Clone, Copy, Debug)]
pub struct Tri {
    pub p: [[f32; 3]; 3],
    /// The light of its face: what the painter fills it with and the `.glb` writes.
    pub color: [f32; 4],
    /// On the wall of a solid of revolution, how each corner is lit (VR-04); `None` on a flat
    /// face (caps, discs, slabs, boxes), whose edges stay sharp.
    pub round: Option<RoundCorners>,
}

/// The corners of a triangle on a round wall: the normal of each, square to the wall at that
/// corner (radial on a cylinder), and the colour that normal lights it with. The GPU interpolates
/// them across the face, so the wall shows no facets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RoundCorners {
    pub normals: [[f32; 3]; 3],
    pub colors: [[f32; 3]; 3],
}

/// Conjunto de triángulos de una pieza, en coordenadas locales.
#[derive(Clone, Debug, Default)]
pub struct Mesh {
    pub tris: Vec<Tri>,
    /// Triangle indices where an appended part starts. The GPU scene splits the mesh there and
    /// shares identical parts between pieces (F14-05).
    pub part_breaks: Vec<u32>,
}

impl Mesh {
    pub fn is_empty(&self) -> bool {
        self.tris.is_empty()
    }

    pub fn len(&self) -> usize {
        self.tris.len()
    }

    /// Appends a triangle shaded with the light of every piece.
    pub fn tri(&mut self, a: [f32; 3], b: [f32; 3], c: [f32; 3], m: Material) {
        self.tris.push(Tri {
            p: [a, b, c],
            color: lit(normal(a, b, c), m),
            round: None,
        });
    }

    /// Appends a triangle of a round wall with the normal of the wall at each corner, turned to
    /// the side its face looks to; the face keeps its own light for the painter.
    fn round_tri(&mut self, p: [[f32; 3]; 3], wall_normals: [[f32; 3]; 3], m: Material) {
        let face = normal(p[0], p[1], p[2]);
        let normals = wall_normals.map(|n| {
            let towards_face = n[0] * face[0] + n[1] * face[1] + n[2] * face[2];
            if towards_face < 0.0 { n.map(|v| -v) } else { n }
        });
        let colors = normals.map(|n| {
            let [r, g, b, _] = lit(n, m);
            [r, g, b]
        });
        self.tris.push(Tri {
            p,
            color: lit(face, m),
            round: Some(RoundCorners { normals, colors }),
        });
    }

    pub fn extend(&mut self, other: Mesh) {
        let start = self.tris.len() as u32;
        if start > 0 && !other.is_empty() {
            self.part_breaks.push(start);
        }
        self.part_breaks
            .extend(other.part_breaks.iter().map(|b| b + start));
        self.tris.extend(other.tris);
    }

    /// [`Mesh::extend`] with `other` moved by `d`, without copying it first.
    fn extend_moved(&mut self, other: &Mesh, d: [f32; 3]) {
        let start = self.tris.len() as u32;
        if start > 0 && !other.is_empty() {
            self.part_breaks.push(start);
        }
        self.part_breaks
            .extend(other.part_breaks.iter().map(|b| b + start));
        self.tris.extend(other.tris.iter().map(|t| Tri {
            p: t.p.map(|q| [q[0] + d[0], q[1] + d[1], q[2] + d[2]]),
            ..*t
        }));
    }

    /// Traslada la pieza.
    pub fn mover(mut self, d: [f32; 3]) -> Mesh {
        for t in &mut self.tris {
            for p in &mut t.p {
                p[0] += d[0];
                p[1] += d[1];
                p[2] += d[2];
            }
        }
        self
    }

    /// Gira la pieza alrededor de Z (planta), en radianes.
    pub fn girar(mut self, ang: f32) -> Mesh {
        let (s, c) = ang.sin_cos();
        let turn = |p: &mut [f32; 3]| {
            let (x, y) = (p[0], p[1]);
            p[0] = x * c - y * s;
            p[1] = x * s + y * c;
        };
        for t in &mut self.tris {
            t.p.iter_mut().for_each(turn);
            if let Some(round) = &mut t.round {
                round.normals.iter_mut().for_each(turn);
            }
        }
        self
    }

    /// Mirrors the piece across the XZ plane; the winding flips too, so its faces stay outward.
    pub fn mirror_y(mut self) -> Mesh {
        for t in &mut self.tris {
            for p in &mut t.p {
                p[1] = -p[1];
            }
            t.p.swap(1, 2);
            if let Some(round) = &mut t.round {
                for n in &mut round.normals {
                    n[1] = -n[1];
                }
                round.normals.swap(1, 2);
                round.colors.swap(1, 2);
            }
        }
        self
    }

    /// Caja envolvente local `(min, max)`.
    pub fn bbox(&self) -> ([f32; 3], [f32; 3]) {
        let mut lo = [f32::INFINITY; 3];
        let mut hi = [f32::NEG_INFINITY; 3];
        for t in &self.tris {
            for p in &t.p {
                for i in 0..3 {
                    lo[i] = lo[i].min(p[i]);
                    hi[i] = hi[i].max(p[i]);
                }
            }
        }
        (lo, hi)
    }
}

/// The colour `m` takes under the light of every piece on a surface facing `n`.
fn lit(n: [f32; 3], m: Material) -> [f32; 4] {
    let lambert = (n[0] * LUZ[0] + n[1] * LUZ[1] + n[2] * LUZ[2]).max(0.0);
    let ambiente = 0.50;
    let mut k = ambiente + 0.62 * lambert;
    if m.metal {
        // Brillo especular barato: la cara que mira a la luz se aclara más.
        k += 0.22 * lambert.powi(8);
    }
    let k = k.min(1.35);
    [m.color[0] * k, m.color[1] * k, m.color[2] * k, 1.0]
}

/// The normal of a swept wall where the circle it runs along (`tangent`) meets the line it is
/// swept along (`generatrix`); its sense comes from the triangle it lights.
fn wall_normal(tangent: [f32; 3], generatrix: [f32; 3]) -> [f32; 3] {
    let [u, v] = [tangent, generatrix];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    [n[0] / l, n[1] / l, n[2] / l]
}

fn normal(a: [f32; 3], b: [f32; 3], c: [f32; 3]) -> [f32; 3] {
    let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let v = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
    let n = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let l = (n[0] * n[0] + n[1] * n[1] + n[2] * n[2]).sqrt().max(1e-6);
    [n[0] / l, n[1] / l, n[2] / l]
}

// ---------------------------------------------------------------------------------------------
// Primitivas

/// Caja apoyada en z = 0, centrada en planta.
pub fn caja(ancho: f32, fondo: f32, alto: f32, m: Material) -> Mesh {
    let (x, y, z) = (ancho * 0.5, fondo * 0.5, alto);
    let v = |sx: f32, sy: f32, sz: f32| [sx * x, sy * y, sz * z];
    let mut mesh = Mesh::default();
    // Caras laterales (dos triángulos cada una).
    let caras = [
        (
            v(-1.0, -1.0, 0.0),
            v(1.0, -1.0, 0.0),
            v(1.0, -1.0, 1.0),
            v(-1.0, -1.0, 1.0),
        ),
        (
            v(1.0, -1.0, 0.0),
            v(1.0, 1.0, 0.0),
            v(1.0, 1.0, 1.0),
            v(1.0, -1.0, 1.0),
        ),
        (
            v(1.0, 1.0, 0.0),
            v(-1.0, 1.0, 0.0),
            v(-1.0, 1.0, 1.0),
            v(1.0, 1.0, 1.0),
        ),
        (
            v(-1.0, 1.0, 0.0),
            v(-1.0, -1.0, 0.0),
            v(-1.0, -1.0, 1.0),
            v(-1.0, 1.0, 1.0),
        ),
    ];
    for (a, b, c, d) in caras {
        mesh.tri(a, b, c, m);
        mesh.tri(a, c, d, m);
    }
    // Tapa.
    let (a, b, c, d) = (
        v(-1.0, -1.0, 1.0),
        v(1.0, -1.0, 1.0),
        v(1.0, 1.0, 1.0),
        v(-1.0, 1.0, 1.0),
    );
    mesh.tri(a, b, c, m);
    mesh.tri(a, c, d, m);
    mesh
}

/// Cilindro apoyado en z = 0.
pub fn cilindro(radio: f32, alto: f32, caras: usize, m: Material) -> Mesh {
    tronco(radio, radio, alto, caras, m)
}

/// Tronco de cono apoyado en z = 0.
pub fn tronco(r1: f32, r2: f32, alto: f32, caras: usize, m: Material) -> Mesh {
    let n = caras.max(6);
    let mut mesh = Mesh::default();
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let (c0, s0) = a0.sin_cos();
        let (c1, s1) = a1.sin_cos();
        let b0 = [r1 * c0, r1 * s0, 0.0];
        let b1 = [r1 * c1, r1 * s1, 0.0];
        let t0 = [r2 * c0, r2 * s0, alto];
        let t1 = [r2 * c1, r2 * s1, alto];
        let side = |c: f32, s: f32| wall_normal([s, -c, 0.0], [(r2 - r1) * c, (r2 - r1) * s, alto]);
        let (n0, n1) = (side(c0, s0), side(c1, s1));
        mesh.round_tri([b0, b1, t1], [n0, n1, n1], m);
        mesh.round_tri([b0, t1, t0], [n0, n1, n0], m);
        // Tapa superior (si no es un cono cerrado en punta).
        if r2 > 1e-4 {
            mesh.tri([0.0, 0.0, alto], t0, t1, m);
        }
    }
    mesh
}

/// Disco horizontal en z = 0.
pub fn disco(radio: f32, caras: usize, m: Material) -> Mesh {
    let n = caras.max(6);
    let mut mesh = Mesh::default();
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
        mesh.tri(
            [0.0, 0.0, 0.0],
            [radio * a0.cos(), radio * a0.sin(), 0.0],
            [radio * a1.cos(), radio * a1.sin(), 0.0],
            m,
        );
    }
    mesh
}

/// Anillo horizontal (marco de tapa, brida) en z = 0.
pub fn anillo(r_ext: f32, r_int: f32, caras: usize, m: Material) -> Mesh {
    let n = caras.max(6);
    let mut mesh = Mesh::default();
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let (c0, s0) = a0.sin_cos();
        let (c1, s1) = a1.sin_cos();
        let e0 = [r_ext * c0, r_ext * s0, 0.0];
        let e1 = [r_ext * c1, r_ext * s1, 0.0];
        let i0 = [r_int * c0, r_int * s0, 0.0];
        let i1 = [r_int * c1, r_int * s1, 0.0];
        mesh.tri(e0, e1, i1, m);
        mesh.tri(e0, i1, i0, m);
    }
    mesh
}

/// Tubo vertical (pared interior + exterior) apoyado en z = 0.
pub fn tubo(r_ext: f32, r_int: f32, alto: f32, caras: usize, m: Material) -> Mesh {
    let n = caras.max(6);
    let mut mesh = Mesh::default();
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let (c0, s0) = a0.sin_cos();
        let (c1, s1) = a1.sin_cos();
        let eb0 = [r_ext * c0, r_ext * s0, 0.0];
        let eb1 = [r_ext * c1, r_ext * s1, 0.0];
        let et0 = [r_ext * c0, r_ext * s0, alto];
        let et1 = [r_ext * c1, r_ext * s1, alto];
        let ib0 = [r_int * c0, r_int * s0, 0.0];
        let ib1 = [r_int * c1, r_int * s1, 0.0];
        let it0 = [r_int * c0, r_int * s0, alto];
        let it1 = [r_int * c1, r_int * s1, alto];
        let (n0, n1) = ([c0, s0, 0.0], [c1, s1, 0.0]);
        // Exterior.
        mesh.round_tri([eb0, eb1, et1], [n0, n1, n1], m);
        mesh.round_tri([eb0, et1, et0], [n0, n1, n0], m);
        // Interior (normal hacia dentro: se invierte el orden).
        mesh.round_tri([ib0, it1, ib1], [n0, n1, n1], m);
        mesh.round_tri([ib0, it0, it1], [n0, n0, n1], m);
        // Boca superior.
        mesh.tri(et0, et1, it1, m);
        mesh.tri(et0, it1, it0, m);
    }
    mesh
}

/// Cono de reducción excéntrico: base de radio `r_base` centrada en el origen y boca de radio
/// `r_boca` desplazada `dx` en X. Con `dx = -(r_base - r_boca)` la generatriz del lado −X queda
/// vertical, alineada con la pared del fuste: es la cara por la que baja la escalera.
///
/// Con `espesor` se dibuja hueco (pared exterior, interior y canto de la boca), para que el corte y
/// la vista por la boca muestren el interior; sin él es la superficie exterior con la boca tapada.
pub fn tronco_excentrico(
    r_base: f32,
    r_boca: f32,
    alto: f32,
    dx: f32,
    espesor: Option<f32>,
    caras: usize,
    m: Material,
) -> Mesh {
    let n = caras.max(6);
    let mut mesh = Mesh::default();
    let e = espesor.unwrap_or(0.0).clamp(0.0, r_boca.min(r_base) - 0.01);
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let (c0, s0) = a0.sin_cos();
        let (c1, s1) = a1.sin_cos();
        let base = |r: f32, c: f32, s: f32| [r * c, r * s, 0.0];
        let boca = |r: f32, c: f32, s: f32| [dx + r * c, r * s, alto];
        let (eb0, eb1) = (base(r_base, c0, s0), base(r_base, c1, s1));
        let (et0, et1) = (boca(r_boca, c0, s0), boca(r_boca, c1, s1));
        // The cone is swept along the line from the base to the mouth at each angle.
        let side = |rb: f32, rt: f32, c: f32, s: f32| {
            wall_normal([s, -c, 0.0], [dx + (rt - rb) * c, (rt - rb) * s, alto])
        };
        let (n0, n1) = (side(r_base, r_boca, c0, s0), side(r_base, r_boca, c1, s1));
        mesh.round_tri([eb0, eb1, et1], [n0, n1, n1], m);
        mesh.round_tri([eb0, et1, et0], [n0, n1, n0], m);
        if espesor.is_some() {
            let (ib0, ib1) = (base(r_base - e, c0, s0), base(r_base - e, c1, s1));
            let (it0, it1) = (boca(r_boca - e, c0, s0), boca(r_boca - e, c1, s1));
            let (rb, rt) = (r_base - e, r_boca - e);
            let (i0, i1) = (side(rb, rt, c0, s0), side(rb, rt, c1, s1));
            mesh.round_tri([ib0, it1, ib1], [i0, i1, i1], m);
            mesh.round_tri([ib0, it0, it1], [i0, i0, i1], m);
            mesh.tri(et0, et1, it1, m);
            mesh.tri(et0, it1, it0, m);
        } else {
            mesh.tri([dx, 0.0, alto], et0, et1, m);
        }
    }
    mesh
}

/// Barra cilíndrica entre dos puntos (escalera, vástago, pasamanos).
pub fn barra(a: [f32; 3], b: [f32; 3], radio: f32, caras: usize, m: Material) -> Mesh {
    bar_sides(a, b, radio, caras.max(4), m, Sides::Round)
}

/// How the sides of a bar are lit.
#[derive(Clone, Copy, PartialEq)]
enum Sides {
    /// Smooth around the axis: a round bar.
    Round,
    /// Each side with the light of its face: the far pipes, a prism of three or six sides.
    Faceted,
}

/// The sides of a bar with `n` faces (three at least): a far pipe can be a triangular prism.
fn bar_sides(a: [f32; 3], b: [f32; 3], radio: f32, n: usize, m: Material, sides: Sides) -> Mesh {
    let n = n.max(3);
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-5);
    let u = [d[0] / l, d[1] / l, d[2] / l];
    // Base ortonormal alrededor de u.
    let aux = if u[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let mut v = [
        u[1] * aux[2] - u[2] * aux[1],
        u[2] * aux[0] - u[0] * aux[2],
        u[0] * aux[1] - u[1] * aux[0],
    ];
    let vl = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-5);
    v = [v[0] / vl, v[1] / vl, v[2] / vl];
    let w = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    let mut mesh = Mesh::default();
    for k in 0..n {
        let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
        let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
        let p0 = [
            a[0] + radio * (v[0] * a0.cos() + w[0] * a0.sin()),
            a[1] + radio * (v[1] * a0.cos() + w[1] * a0.sin()),
            a[2] + radio * (v[2] * a0.cos() + w[2] * a0.sin()),
        ];
        let p1 = [
            a[0] + radio * (v[0] * a1.cos() + w[0] * a1.sin()),
            a[1] + radio * (v[1] * a1.cos() + w[1] * a1.sin()),
            a[2] + radio * (v[2] * a1.cos() + w[2] * a1.sin()),
        ];
        let q0 = [p0[0] + d[0], p0[1] + d[1], p0[2] + d[2]];
        let q1 = [p1[0] + d[0], p1[1] + d[1], p1[2] + d[2]];
        match sides {
            Sides::Round => {
                let radial = |a: f32| [0, 1, 2].map(|k| v[k] * a.cos() + w[k] * a.sin());
                let (n0, n1) = (radial(a0), radial(a1));
                mesh.round_tri([p0, p1, q1], [n0, n1, n1], m);
                mesh.round_tri([p0, q1, q0], [n0, n1, n0], m);
            }
            Sides::Faceted => {
                mesh.tri(p0, p1, q1, m);
                mesh.tri(p0, q1, q0, m);
            }
        }
    }
    mesh
}

/// Barra cilíndrica **cerrada** entre dos puntos (cuerpo de válvula, brida, tubo corto).
pub fn barra_tapada(a: [f32; 3], b: [f32; 3], radio: f32, caras: usize, m: Material) -> Mesh {
    let mut mesh = barra(a, b, radio, caras, m);
    let n = caras.max(4);
    // Tapas: abanico en cada extremo, orientado por la normal del eje.
    let d = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
    let l = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-5);
    let u = [d[0] / l, d[1] / l, d[2] / l];
    let aux = if u[2].abs() < 0.9 {
        [0.0, 0.0, 1.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let mut v = [
        u[1] * aux[2] - u[2] * aux[1],
        u[2] * aux[0] - u[0] * aux[2],
        u[0] * aux[1] - u[1] * aux[0],
    ];
    let vl = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-5);
    v = [v[0] / vl, v[1] / vl, v[2] / vl];
    let w = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    for (centro, signo) in [(a, -1.0f32), (b, 1.0)] {
        for k in 0..n {
            let a0 = k as f32 / n as f32 * std::f32::consts::TAU;
            let a1 = (k + 1) as f32 / n as f32 * std::f32::consts::TAU;
            let p0 = [
                centro[0] + radio * (v[0] * a0.cos() + w[0] * a0.sin()),
                centro[1] + radio * (v[1] * a0.cos() + w[1] * a0.sin()),
                centro[2] + radio * (v[2] * a0.cos() + w[2] * a0.sin()),
            ];
            let p1 = [
                centro[0] + radio * (v[0] * a1.cos() + w[0] * a1.sin()),
                centro[1] + radio * (v[1] * a1.cos() + w[1] * a1.sin()),
                centro[2] + radio * (v[2] * a1.cos() + w[2] * a1.sin()),
            ];
            if signo > 0.0 {
                mesh.tri(centro, p0, p1, m);
            } else {
                mesh.tri(centro, p1, p0, m);
            }
        }
    }
    mesh
}
/// Placa inclinada entre dos cotas: el polígono se dibuja a `z0` y `z1` y se une con paredes.
///
/// Sirve para placas de sedimentador, taludes de laguna y transiciones de aforador: `Mesh::girar`
/// solo gira alrededor de Z, así que una superficie inclinada no se podía componer con lo que
/// había.
pub fn rampa(poly: &[[f32; 2]], z0: f32, z1: f32, m: Material) -> Mesh {
    let mut mesh = Mesh::default();
    if poly.len() < 3 {
        return mesh;
    }
    let n = poly.len();
    let (cx, cy) = (
        poly.iter().map(|q| q[0]).sum::<f32>() / n as f32,
        poly.iter().map(|q| q[1]).sum::<f32>() / n as f32,
    );
    // Cara superior.
    for k in 0..n {
        let a = poly[k];
        let b = poly[(k + 1) % n];
        mesh.tri([cx, cy, z1], [a[0], a[1], z1], [b[0], b[1], z1], m);
    }
    // Cara inferior (girada) y paredes laterales.
    for k in 0..n {
        let a = poly[k];
        let b = poly[(k + 1) % n];
        mesh.tri([cx, cy, z0], [b[0], b[1], z0], [a[0], a[1], z0], m);
        mesh.tri([a[0], a[1], z0], [b[0], b[1], z0], [b[0], b[1], z1], m);
        mesh.tri([a[0], a[1], z0], [b[0], b[1], z1], [a[0], a[1], z1], m);
    }
    mesh
}

/// Marco rectangular (hueco) para rejas y compuertas: cuatro barras de sección cuadrada.
pub fn marco_rectangular(ancho: f32, alto: f32, espesor: f32, m: Material) -> Mesh {
    let mut mesh = Mesh::default();
    let (w, h, e) = (ancho.max(0.2), alto.max(0.2), espesor.max(0.02));
    mesh.extend(caja(w, e, e, m).mover([0.0, 0.0, h * 0.5]));
    mesh.extend(caja(w, e, e, m).mover([0.0, 0.0, -h * 0.5]));
    mesh.extend(caja(e, e, h, m).mover([w * 0.5, 0.0, 0.0]));
    mesh.extend(caja(e, e, h, m).mover([-w * 0.5, 0.0, 0.0]));
    mesh
}

/// Prisma extruido desde un polígono en planta (muros de cabeza, alas de descarga).
pub fn prisma(poly: &[[f32; 2]], alto: f32, m: Material) -> Mesh {
    if poly.len() < 3 {
        return Mesh::default();
    }
    let mut mesh = Mesh::default();
    let n = poly.len();
    // Laterales.
    for k in 0..n {
        let a = poly[k];
        let b = poly[(k + 1) % n];
        let a0 = [a[0], a[1], 0.0];
        let b0 = [b[0], b[1], 0.0];
        let a1 = [a[0], a[1], alto];
        let b1 = [b[0], b[1], alto];
        mesh.tri(a0, b0, b1, m);
        mesh.tri(a0, b1, a1, m);
    }
    // Tapa (abanico).
    let cx = poly.iter().map(|p| p[0]).sum::<f32>() / n as f32;
    let cy = poly.iter().map(|p| p[1]).sum::<f32>() / n as f32;
    for k in 0..n {
        let a = poly[k];
        let b = poly[(k + 1) % n];
        mesh.tri([cx, cy, alto], [a[0], a[1], alto], [b[0], b[1], alto], m);
    }
    mesh
}

// ---------------------------------------------------------------------------------------------
// Piezas

/// Parámetros que definen el dibujo de un pozo.
#[derive(Clone, Copy, Debug)]
pub struct PozoParams {
    /// Clear inner diameter (m): the declared one is the inside of the shaft (RD-I3).
    pub inner_diameter: f32,
    /// Wall of the shaft and the cone (m); the wall goes outward from the inner diameter.
    pub wall: f32,
    pub rim: f32,
    pub invert: f32,
    /// The accessory the manhole carries.
    pub kind: ManholeKind,
    /// Detalle: 0 símbolo, 1 simple, 2 completo.
    pub lod: u8,
}

/// The accessory a manhole carries besides its shaft, cone, cover and ladder.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum ManholeKind {
    #[default]
    Inspection,
    /// A vertical drop pipe against the shaft.
    Drop,
    /// A step on the floor (resalto).
    Step,
    /// No outlet: an infiltration grid on the floor (ciego).
    Blind,
    /// Two submersible pumps.
    Pumping,
    /// A square cover (caja de revisión, limpieza).
    SquareCover,
    /// A settling pit under the floor (con arenero).
    GritPit,
    /// A deflector block on the floor (disipador).
    Dissipator,
}

/// Altura del cono de reducción de un pozo (m): 0,6–0,9 m es lo habitual en obra.
pub const ALTO_CONO_MIN: f32 = 0.6;
pub const ALTO_CONO_MAX: f32 = 0.9;
/// Radio libre de la boca de acceso (m): 600 mm de paso, el de una tapa normalizada.
pub const RADIO_BOCA_LIBRE: f32 = 0.30;
/// Separación entre la pared y el eje de los largueros de la escalera (m).
const SEPARACION_ESCALERA: f32 = 0.15;

/// Una parte del ensamblaje, con nombre, para poder separarla en la explosión.
#[derive(Clone, Debug)]
pub struct Parte {
    pub nombre: &'static str,
    pub mesh: Mesh,
}

/// Pozo de inspección con cono, marco, tapa y escalera. Origen en el centro de la solera.
pub fn pozo(p: PozoParams) -> Mesh {
    let mut mesh = Mesh::default();
    for parte in pozo_partes(p) {
        mesh.extend(parte.mesh);
    }
    mesh
}

/// El mismo pozo, despiezado: solera, fuste, cono, marco, tapa, escalera y accesorio del tipo.
pub fn pozo_partes(p: PozoParams) -> Vec<Parte> {
    let d = ManholeDims::of(&p);
    let mut partes = vec![
        Parte {
            nombre: "solera",
            mesh: cilindro(
                d.r + 0.12,
                0.16,
                if p.lod >= 2 { 16 } else { 8 },
                HORMIGON_OSCURO,
            ),
        },
        // Hollow shaft: with a wall, the section shows thickness and the manhole does not look
        // like a solid drum.
        Parte {
            nombre: "fuste",
            mesh: tubo(d.r, d.r_int, d.cuerpo, d.caras, HORMIGON).mover([0.0, 0.0, d.arranque]),
        },
    ];
    // Reducing cone up to the frame: hollow in full detail, to see the ladder through the mouth
    // and in the cut.
    if d.alto_cono > 0.05 {
        partes.push(Parte {
            nombre: "cono",
            mesh: tronco_excentrico(
                d.r,
                d.r_boca,
                d.alto_cono,
                d.x_boca,
                (p.lod >= 2).then_some(d.wall),
                d.caras,
                HORMIGON,
            )
            .mover([0.0, 0.0, d.arranque + d.cuerpo]),
        });
    }
    partes.extend(manhole_frame_and_cover(&d, p.lod));
    if p.lod >= 2 {
        partes.push(Parte {
            nombre: "escalera",
            mesh: manhole_ladder(&d),
        });
    }
    let extra = manhole_accessory(&p, &d);
    if !extra.is_empty() {
        partes.push(Parte {
            nombre: "accesorio",
            mesh: extra,
        });
    }
    partes
}

/// The measures of a manhole every part is placed with.
struct ManholeDims {
    wall: f32,
    r_int: f32,
    /// Outer radius of the shaft.
    r: f32,
    h: f32,
    /// Height of the shaft's start, over the base slab.
    arranque: f32,
    caras: usize,
    alto_cono: f32,
    /// Height of the shaft.
    cuerpo: f32,
    r_boca: f32,
    /// Centre of the mouth (and of frame and cover): moved towards the ladder.
    x_boca: f32,
    z_marco: f32,
}

impl ManholeDims {
    fn of(p: &PozoParams) -> ManholeDims {
        let wall = p.wall.max(0.01);
        let r_int = (p.inner_diameter * 0.5).max(0.05);
        let r = r_int + wall;
        let h = (p.rim - p.invert).max(0.8);
        let arranque = 0.16;
        // Eccentric cone of 0.6–0.9 m (F12-11): the mouth lines up with the wall on the −X side,
        // which stays vertical up to the cover, and the ladder goes down against that wall right
        // under the mouth. In shallow manholes the cone gives up height so there is some shaft.
        // It is what makes a manhole recognisable: it is drawn at every level of detail, with the
        // same height.
        let alto_cono = (h * 0.25)
            .clamp(ALTO_CONO_MIN, ALTO_CONO_MAX)
            .min(h - arranque - 0.2)
            .max(0.0);
        let cuerpo = (h - arranque - alto_cono).max(0.2);
        let r_boca = (RADIO_BOCA_LIBRE + wall).min(r);
        ManholeDims {
            wall,
            r_int,
            r,
            h,
            arranque,
            caras: if p.lod >= 2 { 16 } else { 8 },
            alto_cono,
            cuerpo,
            r_boca,
            x_boca: -(r - r_boca),
            z_marco: arranque + cuerpo + alto_cono,
        }
    }
}

/// Frame and cover: the frame has an edge (seen in the cut) and the cover a hinge, which is what
/// makes a manhole recognisable at 40 px.
fn manhole_frame_and_cover(d: &ManholeDims, lod: u8) -> [Parte; 2] {
    let r_tapa = if lod >= 2 { 0.34f32 } else { 0.30 };
    let marco = tubo(r_tapa + 0.10, r_tapa + 0.02, 0.07, 16, HIERRO).mover([
        d.x_boca,
        0.0,
        d.z_marco - 0.07,
    ]);
    // The top face of the cover is flush with the rim height (the street), not above it.
    let mut tapa = cilindro(r_tapa, 0.055, 16, HIERRO).mover([d.x_boca, 0.0, d.z_marco - 0.0275]);
    if lod >= 2 {
        // Engraved (sunk) pattern and hinge on the +X side, both within the cover's thickness.
        tapa.extend(cilindro(r_tapa * 0.55, 0.012, 12, HORMIGON_OSCURO).mover([
            d.x_boca,
            0.0,
            d.z_marco - 0.05,
        ]));
        tapa.extend(caja(0.10, 0.05, 0.035, HIERRO).mover([
            d.x_boca + r_tapa * 0.85,
            0.0,
            d.z_marco - 0.05,
        ]));
    }
    [
        Parte {
            nombre: "marco",
            mesh: marco,
        },
        Parte {
            nombre: "tapa",
            mesh: tapa,
        },
    ]
}

/// Access ladder (two stringers, rungs and anchors to the wall) on the −X side, 15 cm off the
/// wall and under the mouth: the wall on that side is vertical from the base to the cover, so it
/// rises to 30 cm under the frame without cutting the cone.
fn manhole_ladder(d: &ManholeDims) -> Mesh {
    let mut esc = Mesh::default();
    let x_pared = -d.r_int;
    let x = x_pared + SEPARACION_ESCALERA;
    // Half width that fits in the mouth at that distance from the centre, with clearance.
    let libre = d.r_boca - d.wall;
    let dx = x - d.x_boca;
    let semi = (libre * libre - dx * dx).max(0.0).sqrt();
    let lado = 0.16f32.min(semi * 0.8);
    let suelo_escalera = d.arranque + 0.3;
    let techo_escalera = (d.z_marco - 0.30).max(suelo_escalera + 0.1);
    for y in [-lado, lado] {
        esc.extend(barra(
            [x, y, suelo_escalera],
            [x, y, techo_escalera],
            0.022,
            5,
            HIERRO,
        ));
        for z in [suelo_escalera + 0.05, techo_escalera - 0.05] {
            esc.extend(barra([x_pared, y, z], [x, y, z], 0.015, 4, HIERRO));
        }
    }
    let mut z = d.arranque + 0.45;
    while z < techo_escalera - 0.05 {
        esc.extend(barra([x, -lado, z], [x, lado, z], 0.018, 5, HIERRO));
        z += 0.3;
    }
    esc
}

/// What the manhole's kind adds to it; empty for an inspection manhole.
fn manhole_accessory(p: &PozoParams, d: &ManholeDims) -> Mesh {
    let mut extra = Mesh::default();
    let arranque = d.arranque;
    match p.kind {
        // Drop manhole: a vertical drop pipe against the shaft.
        ManholeKind::Drop => {
            let r_caida = 0.10f32.max(p.inner_diameter * 0.10);
            let h_caida = (d.h * 0.55).min(2.5);
            extra.extend(tubo(r_caida + 0.02, r_caida, h_caida, 10, PVC).mover([
                d.r * 0.55,
                0.0,
                arranque + 0.2,
            ]));
        }
        ManholeKind::Step => {
            extra.extend(caja(0.5, 0.35, 0.20, HORMIGON_OSCURO).mover([0.0, 0.0, arranque]));
        }
        // Blind manhole: no outlet, with an infiltration grid on the floor.
        ManholeKind::Blind => {
            for k in 0..5 {
                let y = -0.3 + k as f32 * 0.15;
                extra.extend(barra([-0.35, y, 0.17], [0.35, y, 0.17], 0.012, 4, HIERRO));
            }
        }
        ManholeKind::Pumping => {
            for lado in [-0.28f32, 0.28] {
                extra.extend(cilindro(0.13, 0.55, 10, PLASTICO).mover([lado, 0.0, arranque]));
                extra.extend(barra(
                    [lado, 0.0, arranque + 0.55],
                    [lado, 0.0, arranque + 0.9],
                    0.04,
                    6,
                    HIERRO,
                ));
            }
        }
        // Settling pit under the floor.
        ManholeKind::GritPit => {
            extra.extend(cilindro(d.r * 0.75, 0.35, 10, HORMIGON_OSCURO).mover([0.0, 0.0, -0.30]));
        }
        // Deflector block on the floor.
        ManholeKind::Dissipator => {
            extra.extend(
                prisma(
                    &[[-0.35, -0.25], [0.35, -0.25], [0.35, 0.25], [-0.35, 0.25]],
                    0.35,
                    HORMIGON_OSCURO,
                )
                .mover([0.0, 0.0, arranque]),
            );
        }
        ManholeKind::SquareCover => {
            extra.extend(caja(0.7, 0.7, 0.06, HIERRO).mover([0.0, 0.0, d.z_marco + 0.02]));
        }
        ManholeKind::Inspection => {}
    }
    extra
}

/// Válvula con cuerpo horizontal, bridas y accionamiento. Origen en el centro del cuerpo.
pub fn valvula(dn_mm: u32, tipo: &str, lod: u8) -> Mesh {
    let mut mesh = Mesh::default();
    for parte in valvula_partes(dn_mm, tipo, lod) {
        mesh.extend(parte.mesh);
    }
    mesh
}

/// La misma válvula despiezada: cuerpo, bridas y accionamiento.
pub fn valvula_partes(dn_mm: u32, tipo: &str, lod: u8) -> Vec<Parte> {
    let d = (dn_mm as f32 / 1000.0).max(0.05);
    let r = d * 0.62;
    let largo = (d * 1.9).max(0.22);
    let caras = if lod >= 2 { 14 } else { 8 };
    let mut partes = Vec::new();

    // Cuerpo: eje horizontal a lo largo de Y (el tubo llega por los extremos).
    partes.push(Parte {
        nombre: "cuerpo",
        mesh: barra_tapada(
            [0.0, -largo * 0.5, 0.0],
            [0.0, largo * 0.5, 0.0],
            r,
            caras,
            HIERRO,
        ),
    });
    // Bridas: discos cortos en los extremos.
    let mut bridas = Mesh::default();
    for lado in [-1.0f32, 1.0] {
        let y = lado * largo * 0.5;
        bridas.extend(barra_tapada(
            [0.0, y - 0.02, 0.0],
            [0.0, y + 0.02, 0.0],
            r * 1.45,
            caras,
            HIERRO,
        ));
    }
    partes.push(Parte {
        nombre: "bridas",
        mesh: bridas,
    });

    let mut acc = Mesh::default();
    match tipo {
        "mariposa" => {
            acc.extend(barra(
                [0.0, 0.0, r * 0.9],
                [0.0, 0.0, r * 0.9 + 0.06],
                0.05,
                8,
                HIERRO,
            ));
            acc.extend(barra(
                [0.0, 0.0, r * 0.9 + 0.05],
                [r * 1.9, 0.0, r * 0.9 + 0.22],
                0.018,
                6,
                HIERRO,
            ));
        }
        "retencion" => {
            for lado in [-1.0f32, 1.0] {
                acc.extend(barra(
                    [lado * r * 1.1, 0.0, 0.0],
                    [lado * r * 1.5, 0.0, 0.0],
                    0.03,
                    6,
                    HIERRO,
                ));
            }
        }
        "aire" | "purga" => {
            acc.extend(barra(
                [0.0, 0.0, 0.0],
                [0.0, 0.0, 0.18],
                r * 0.8,
                caras,
                HIERRO,
            ));
            acc.extend(tronco(r * 0.8, 0.04, 0.12, caras, HIERRO).mover([0.0, 0.0, 0.18]));
            acc.extend(cilindro(0.03, 0.05, 8, LATON).mover([0.0, 0.0, 0.30]));
        }
        "reduccion_presion" | "reguladora" | "reguladora_caudal" | "sostenedora" => {
            acc.extend(cilindro(r * 1.15, 0.14, caras, HIERRO).mover([0.0, 0.0, r * 0.75]));
            acc.extend(tronco(r * 1.15, r * 0.55, 0.10, caras, HIERRO).mover([
                0.0,
                0.0,
                r * 0.75 + 0.14,
            ]));
            acc.extend(barra(
                [0.0, 0.0, r * 0.75 + 0.24],
                [0.0, 0.0, r * 0.75 + 0.36],
                0.02,
                6,
                LATON,
            ));
        }
        _ => {
            // Compuerta u otras: vástago, volante y radios.
            let alto = 0.34 + d * 0.8;
            acc.extend(barra(
                [0.0, 0.0, r * 0.55],
                [0.0, 0.0, r * 0.55 + alto],
                0.025,
                6,
                HIERRO,
            ));
            let z = r * 0.55 + alto;
            acc.extend(anillo(0.12, 0.09, 12, HIERRO).mover([0.0, 0.0, z]));
            for k in 0..3 {
                let a = k as f32 / 3.0 * std::f32::consts::TAU;
                acc.extend(barra(
                    [0.0, 0.0, z],
                    [0.12 * a.cos(), 0.12 * a.sin(), z],
                    0.008,
                    4,
                    HIERRO,
                ));
            }
        }
    }
    partes.push(Parte {
        nombre: "accionamiento",
        mesh: acc,
    });
    partes
}

/// How much thicker a leg of a fallback fitting is than the pipe drawn into its mouth: a drawing
/// proportion, never data (VR-05, GLOSSARY «Pieza de respaldo»). Even across the flats of its
/// eight sides it covers the pipe.
pub const FITTING_BODY_OVER_PIPE: f32 = 1.15;

/// The fittings whose fallback piece has a mouth per leg, where their pipes are drawn from.
const FITTINGS_WITH_MOUTHS: &[&str] = &["codo", "tee", "cruz", "reduccion", "union"];

fn leg_of_dn(dn_mm: u32) -> f32 {
    ((dn_mm as f32 / 1000.0).max(0.02) * 2.2).max(0.12)
}

/// From the centre of a fallback fitting to the mouth of each of its legs, where the pipe is
/// drawn from (VR-05): a drawing proportion of its DN. The piece ([`accesorio`]) and the trim of
/// its pipes (`pipe_layout`) both read it, so the mouth and the pipe end never part. `None` for a
/// piece without legs (a cap).
pub fn fitting_leg_m(
    tipo: &str,
    dn_mm: u32,
    branches_angle_deg: f32,
    declared_bend_radius_m: Option<f64>,
    pipe_outer_m: Option<f32>,
) -> Option<f32> {
    match tipo {
        "codo" => Some(
            bend_layout(
                dn_mm,
                branches_angle_deg,
                declared_bend_radius_m,
                fitting_body_radius_m(dn_mm, pipe_outer_m),
            )
            .mouth_m,
        ),
        _ => FITTINGS_WITH_MOUTHS
            .contains(&tipo)
            .then(|| leg_of_dn(dn_mm)),
    }
}

/// The drawn outer radius of each leg of a fallback fitting of `dn_mm` whose widest pipe is drawn
/// `pipe_outer_m` across: [`FITTING_BODY_OVER_PIPE`] times the pipe's, never thinner than its
/// proportion of the DN.
pub fn fitting_body_radius_m(dn_mm: u32, pipe_outer_m: Option<f32>) -> f32 {
    let by_dn = (dn_mm as f32 / 1000.0).max(0.02) * 0.55;
    let over_pipe = pipe_outer_m.map_or(0.0, |d| d * 0.5 * FITTING_BODY_OVER_PIPE);
    by_dn.max(over_pipe)
}

/// Where the radius a fallback bend is drawn with comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BendRadius {
    /// Its declared `radio_curvatura`, as declared (decisión de Jonnathan del 18/12, D22).
    Declared,
    /// [`BEND_RADIUS_DN`] times its DN: it declares none, or one that is not a positive number.
    Proportion,
    /// [`BEND_RADIUS_DN`] times its DN: its declared one draws no piece, being smaller than the
    /// drawn outer radius of the bend, its legs folding back on each other (a 180° turn, with no
    /// arc tangent to both from its vertex) or its arc not fitting a drawing (`f32`). The declared
    /// value is not touched.
    Impossible,
}

/// How a fallback bend is laid out (VR-05, CA-21).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BendLayout {
    /// Radius of the arc of its axis (m).
    pub radius_m: f32,
    pub radius: BendRadius,
    /// From the corner where its legs meet to where the arc leaves each leg (m).
    pub tangent_m: f32,
    /// From that corner to each mouth (m): the tangent and a straight socket.
    pub mouth_m: f32,
}

/// Radius of the axis of a fallback bend that declares none, in DN: the elbow recipe's shape
/// (`build_elbow.receta.json`, `bend_radius_dn`, «forma, sin fuente»), a drawing proportion.
pub const BEND_RADIUS_DN: f32 = 1.0;
/// Straight socket from the arc to each mouth, in DN (`socket_length_dn` of the same recipe).
pub const BEND_SOCKET_DN: f32 = 0.6;
/// Longest tangent of an arm of the proportion, in DN (`max_arm_dn` of the same recipe,
/// docs/familias/F17-05): the recipe's rule for its own shape radius, never for a declared one.
pub const BEND_MAX_ARM_DN: f32 = 3.0;

/// The layout of a fallback bend of `dn_mm` whose legs meet at `branches_angle_deg` and whose
/// body is `body_radius_m` thick ([`fitting_body_radius_m`]). A declared radius is drawn as
/// declared, however long its arms (decisión de Jonnathan del 18/12, ADV-09-04).
pub fn bend_layout(
    dn_mm: u32,
    branches_angle_deg: f32,
    declared_radius_m: Option<f64>,
    body_radius_m: f32,
) -> BendLayout {
    let d = f64::from(dn_mm).max(20.0) / 1000.0;
    let half = bend_deflection_rad(branches_angle_deg) * 0.5;
    let laid = |radius_m: f64, tangent_m: f64, radius: BendRadius| BendLayout {
        radius_m: radius_m as f32,
        radius,
        tangent_m: tangent_m as f32,
        mouth_m: (tangent_m + f64::from(BEND_SOCKET_DN) * d) as f32,
    };
    let drawable = |r: f64| {
        r >= f64::from(body_radius_m)
            && half < std::f64::consts::FRAC_PI_2
            && [r, r * half.tan(), r / half.cos()]
                .iter()
                .all(|v| (*v as f32).is_finite())
    };
    match declared_radius_m.filter(|r| r.is_finite() && *r > 0.0) {
        Some(r) if drawable(r) => laid(r, r * half.tan(), BendRadius::Declared),
        declared => {
            let radius = if declared.is_some() {
                BendRadius::Impossible
            } else {
                BendRadius::Proportion
            };
            // Near a U-turn the tangent of the proportion runs away: it stops at
            // `BEND_MAX_ARM_DN`, as the elbow recipe draws its own shape.
            let max_arm = f64::from(BEND_MAX_ARM_DN) * d;
            let radius_m = f64::from(BEND_RADIUS_DN) * d;
            let tangent_m = radius_m * half.tan();
            if tangent_m <= max_arm {
                laid(radius_m, tangent_m, radius)
            } else {
                laid(max_arm / half.tan(), max_arm, radius)
            }
        }
    }
}

/// How far a bend whose legs meet at `branches_angle_deg` turns the flow, in [0, π].
fn bend_deflection_rad(branches_angle_deg: f32) -> f64 {
    let between = f64::from(branches_angle_deg)
        .to_radians()
        .cos()
        .clamp(-1.0, 1.0)
        .acos();
    std::f64::consts::PI - between
}

/// The body of a fallback bend (VR-05, CA-21): a tube of radius `rho` swept from the mouth of its
/// first leg (+X) to the corner's tangent point, round the arc of its axis to the tangent point of
/// its second leg (at `branches_angle_deg`) and out to its mouth; the wall lit radially from the
/// axis, each mouth closed by a flat face.
fn bend_body(
    layout: BendLayout,
    branches_angle_deg: f32,
    rho: f32,
    sides: usize,
    lod: u8,
    m: Material,
) -> Mesh {
    let a = f64::from(branches_angle_deg).to_radians();
    let u2 = [a.cos(), a.sin()];
    let deflection = bend_deflection_rad(branches_angle_deg);
    // The arc's centre lies on the side of the first leg the second one leaves towards.
    let side = if u2[1] >= 0.0 { 1.0 } else { -1.0 };
    let (radius, tangent, mouth) = (
        f64::from(layout.radius_m),
        f64::from(layout.tangent_m),
        f64::from(layout.mouth_m),
    );
    let centre = [tangent, side * radius];
    // From the arc's centre to its axis: −Y (+Y mirrored) at the first leg, turning clockwise
    // (counter-clockwise mirrored) as the arc runs on.
    let radial = |turn: f64| {
        let (s, c) = turn.sin_cos();
        [-s, -side * c]
    };
    let step = if lod >= 2 { 15f64 } else { 30.0 }.to_radians();
    let arcs = if deflection < 1e-6 {
        0
    } else {
        (deflection / step).ceil() as usize
    };
    // Each ring: its centre on the axis and the horizontal radial its circle turns about.
    let mut rings: Vec<([f64; 3], [f64; 2])> = vec![([mouth, 0.0, 0.0], radial(0.0))];
    for k in 0..=arcs {
        let turn = if arcs == 0 {
            0.0
        } else {
            deflection * k as f64 / arcs as f64
        };
        let e = radial(turn);
        rings.push((
            [centre[0] + radius * e[0], centre[1] + radius * e[1], 0.0],
            e,
        ));
    }
    rings.push(([mouth * u2[0], mouth * u2[1], 0.0], radial(deflection)));

    let sides = sides.max(4);
    let around = |(at, e): &([f64; 3], [f64; 2]), k: usize| {
        let theta = std::f64::consts::TAU * (k % sides) as f64 / sides as f64;
        let n = [theta.cos() * e[0], theta.cos() * e[1], theta.sin()];
        let p = [0, 1, 2].map(|i| (at[i] + f64::from(rho) * n[i]) as f32);
        (p, n.map(|v| v as f32))
    };
    let wall = |mesh: &mut Mesh, rings: &[([f64; 3], [f64; 2])]| {
        for pair in rings.windows(2) {
            for k in 0..sides {
                let (p0, n0) = around(&pair[0], k);
                let (p1, n1) = around(&pair[0], k + 1);
                let (q0, m0) = around(&pair[1], k);
                let (q1, m1) = around(&pair[1], k + 1);
                for (p, n) in [([p0, p1, q1], [n0, n1, m1]), ([p0, q1, q0], [n0, m1, m0])] {
                    push_outward_wall(mesh, p, n, m);
                }
            }
        }
    };
    // The mouth's flat face, looking out along its leg.
    let mouth_face = |mesh: &mut Mesh, ring: &([f64; 3], [f64; 2]), out: [f64; 2]| {
        let at = ring.0.map(|v| v as f32);
        for k in 0..sides {
            let (p0, _) = around(ring, k);
            let (p1, _) = around(ring, k + 1);
            let face = normal(at, p0, p1);
            if f64::from(face[0]) * out[0] + f64::from(face[1]) * out[1] >= 0.0 {
                mesh.tri(at, p0, p1, m);
            } else {
                mesh.tri(at, p1, p0, m);
            }
        }
    };
    // Three parts, as the elbow recipe's: a socket, the curved body and the other socket.
    let last = rings.len() - 1;
    let mut first_socket = Mesh::default();
    wall(&mut first_socket, &rings[..2]);
    mouth_face(&mut first_socket, &rings[0], [1.0, 0.0]);
    let mut body = Mesh::default();
    wall(&mut body, &rings[1..last]);
    let mut second_socket = Mesh::default();
    wall(&mut second_socket, &rings[last - 1..]);
    mouth_face(&mut second_socket, &rings[last], u2);
    let mut mesh = Mesh::default();
    for part in [first_socket, body, second_socket] {
        mesh.extend(part);
    }
    mesh
}

/// A triangle of a swept wall, wound so its face looks the way its corners' normals do, and lit
/// with them; one with no area is left out.
fn push_outward_wall(mesh: &mut Mesh, p: [[f32; 3]; 3], n: [[f32; 3]; 3], m: Material) {
    let u = [0, 1, 2].map(|k| p[1][k] - p[0][k]);
    let v = [0, 1, 2].map(|k| p[2][k] - p[0][k]);
    let cross = [
        u[1] * v[2] - u[2] * v[1],
        u[2] * v[0] - u[0] * v[2],
        u[0] * v[1] - u[1] * v[0],
    ];
    if cross.iter().map(|c| c * c).sum::<f32>() < 1e-14 {
        return;
    }
    let outward: f32 = (0..3)
        .map(|k| cross[k] * (n[0][k] + n[1][k] + n[2][k]))
        .sum();
    let (p, n) = if outward >= 0.0 {
        (p, n)
    } else {
        ([p[0], p[2], p[1]], [n[0], n[2], n[1]])
    };
    mesh.round_tri(p, n, m);
}

/// Where each leg of a fallback fitting points in plan, in the piece's own frame, as [`accesorio`]
/// draws it: a bend along +X and at `branches_angle_deg` from it, a tee along ±X and +Y, a cross
/// along ±X and ±Y, a reducer and a union along ±X. Empty for a piece without legs (a cap).
pub fn fitting_leg_directions(tipo: &str, branches_angle_deg: f64) -> Vec<[f64; 2]> {
    let ang = branches_angle_deg.to_radians();
    match tipo {
        "codo" => vec![[1.0, 0.0], [ang.cos(), ang.sin()]],
        "tee" => vec![[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0]],
        "cruz" => vec![[1.0, 0.0], [-1.0, 0.0], [0.0, 1.0], [0.0, -1.0]],
        "reduccion" | "union" => vec![[1.0, 0.0], [-1.0, 0.0]],
        _ => Vec::new(),
    }
}

/// Accesorio de tubería (codo, tee, reducción, unión, tapón). Origen en el centro.
///
/// A bend's first leg runs along +X and its second leaves at `branches_angle_deg` from it,
/// counter-clockwise: 135° for a bend that deflects the flow 45° (D45). A tee runs along X with
/// its branch on +Y; a reducer has its large end on −X; a cap closes toward +X. Each leg is
/// [`FITTING_BODY_OVER_PIPE`] times as thick as the widest pipe drawn into it (`pipe_outer_m`,
/// its outer diameter), and never thinner than its proportion of the DN.
pub fn accesorio(
    tipo: &str,
    dn_mm: u32,
    branches_angle_deg: f32,
    declared_bend_radius_m: Option<f64>,
    pipe_outer_m: Option<f32>,
    lod: u8,
) -> Mesh {
    let d = (dn_mm as f32 / 1000.0).max(0.02);
    let r = d * 0.55;
    let largo = fitting_leg_m(
        tipo,
        dn_mm,
        branches_angle_deg,
        declared_bend_radius_m,
        pipe_outer_m,
    )
    .unwrap_or_else(|| leg_of_dn(dn_mm));
    // Every leg covers the pipe drawn into its mouth, so no pipe shows through the body (VR-05).
    let over_pipe = pipe_outer_m.map_or(0.0, |d| d * 0.5 * FITTING_BODY_OVER_PIPE);
    let leg = fitting_body_radius_m(dn_mm, pipe_outer_m);
    let caras = if lod >= 2 { 12 } else { 8 };
    let mut mesh = Mesh::default();

    match tipo {
        "codo" => {
            let layout = bend_layout(dn_mm, branches_angle_deg, declared_bend_radius_m, leg);
            mesh.extend(bend_body(layout, branches_angle_deg, leg, caras, lod, PVC));
        }
        "tee" => {
            mesh.extend(barra_tapada(
                [-largo, 0.0, 0.0],
                [largo, 0.0, 0.0],
                leg,
                caras,
                PVC,
            ));
            mesh.extend(barra_tapada(
                [0.0, 0.0, 0.0],
                [0.0, largo, 0.0],
                leg,
                caras,
                PVC,
            ));
        }
        "cruz" => {
            mesh.extend(barra_tapada(
                [-largo, 0.0, 0.0],
                [largo, 0.0, 0.0],
                leg,
                caras,
                PVC,
            ));
            mesh.extend(barra_tapada(
                [0.0, -largo, 0.0],
                [0.0, largo, 0.0],
                leg,
                caras,
                PVC,
            ));
        }
        "reduccion" => {
            mesh.extend(barra_tapada(
                [-largo, 0.0, 0.0],
                [0.0, 0.0, 0.0],
                (r * 1.35).max(over_pipe),
                caras,
                PVC,
            ));
            mesh.extend(barra_tapada(
                [0.0, 0.0, 0.0],
                [largo, 0.0, 0.0],
                (r * 0.8).max(over_pipe),
                caras,
                PVC,
            ));
        }
        "union" => {
            mesh.extend(barra_tapada(
                [-largo, 0.0, 0.0],
                [largo, 0.0, 0.0],
                leg,
                caras,
                PVC,
            ));
            mesh.extend(barra_tapada(
                [-0.03, 0.0, 0.0],
                [0.03, 0.0, 0.0],
                leg * 1.3,
                caras,
                HIERRO,
            ));
        }
        _ => {
            // Tapón: cuerpo corto y tapa.
            mesh.extend(barra_tapada(
                [0.0, 0.0, 0.0],
                [largo * 0.6, 0.0, 0.0],
                r,
                caras,
                PVC,
            ));
            mesh.extend(barra_tapada(
                [largo * 0.6, 0.0, 0.0],
                [largo * 0.68, 0.0, 0.0],
                r * 1.2,
                caras,
                HIERRO,
            ));
        }
    }
    mesh
}

/// Hidrante: cuerpo, brida, bonete y bocas.
pub fn hidrante(dn_mm: u32) -> Mesh {
    let d = (dn_mm as f32 / 1000.0).max(0.08);
    let r = (d * 0.55).max(0.06);
    let alto = 0.75;
    let mut mesh = Mesh::default();
    mesh.extend(cilindro(r * 1.5, 0.08, 12, HIERRO));
    mesh.extend(cilindro(r, alto, 12, HIERRO).mover([0.0, 0.0, 0.08]));
    mesh.extend(tronco(r, r * 0.55, 0.12, 12, HIERRO).mover([0.0, 0.0, 0.08 + alto]));
    // Bocas laterales.
    for lado in [-1.0f32, 1.0] {
        mesh.extend(barra_tapada(
            [lado * r * 0.95, 0.0, 0.08 + alto * 0.62],
            [lado * (r * 0.95 + 0.09), 0.0, 0.08 + alto * 0.62],
            0.05,
            8,
            LATON,
        ));
    }
    // Boca frontal.
    mesh.extend(barra_tapada(
        [0.0, r * 0.95, 0.08 + alto * 0.62],
        [0.0, r * 0.95 + 0.09, 0.08 + alto * 0.62],
        0.055,
        8,
        LATON,
    ));
    mesh
}

/// Ground tank: the clear diameter inside, the wall outward (RD-M10), a flat roof slab and, when
/// the design declares its material, the outside ladder (RD-M10b).
pub fn tanque(inner_diameter: f32, wall: f32, altura: f32, roof: f32, ladder: bool) -> Mesh {
    let r = inner_diameter * 0.5 + wall;
    let mut mesh = Mesh::default();
    mesh.extend(cilindro(r, altura, 18, HORMIGON));
    mesh.extend(cilindro(r, roof, 18, HORMIGON_OSCURO).mover([0.0, 0.0, altura]));
    if ladder {
        for lado in [-0.14f32, 0.14] {
            mesh.extend(barra(
                [r + 0.1, lado, 0.2],
                [r + 0.1, lado, altura],
                0.02,
                4,
                HIERRO,
            ));
        }
    }
    mesh
}

/// An outfall's headwall, `width` along X and `thickness` toward +Y, from the bottom of its apron
/// up to `height` over the invert, and the declared apron (length, thickness) toward −Y; no
/// wingwalls, which the design does not give (RD-M10b).
pub fn descarga(width: f32, height: f32, thickness: f32, apron: Option<(f32, f32)>) -> Mesh {
    let below = apron.map_or(0.0, |(_, t)| t);
    let mut mesh = Mesh::default();
    mesh.extend(caja(width, thickness, height + below, HORMIGON).mover([
        0.0,
        thickness * 0.5,
        -below,
    ]));
    if let Some((length, t)) = apron {
        mesh.extend(caja(width, length, t, HORMIGON_OSCURO).mover([0.0, -length * 0.5, -t]));
    }
    mesh
}

/// A storm inlet: its box of the declared plan down `depth` (none without one) and its grate,
/// with the declared number of bars (RD-M10b).
pub fn sumidero(length: f32, width: f32, depth: f32, bars: Option<u32>) -> Mesh {
    let mut mesh = Mesh::default();
    if depth > 0.0 {
        mesh.extend(caja(length, width, depth, HORMIGON_OSCURO));
    }
    mesh.extend(caja(length, width, 0.05, HIERRO).mover([0.0, 0.0, depth]));
    let bars = bars.unwrap_or(0);
    for k in 0..bars {
        let x = -length * 0.5 + (k as f32 + 0.5) * length / bars as f32;
        mesh.extend(barra(
            [x, -width * 0.4, depth + 0.06],
            [x, width * 0.4, depth + 0.06],
            0.015,
            4,
            HIERRO,
        ));
    }
    mesh
}

/// Medidor domiciliario con carátula.
pub fn medidor(dn_mm: u32) -> Mesh {
    let d = (dn_mm as f32 / 1000.0).max(0.02);
    let r = d * 0.9;
    let mut mesh = Mesh::default();
    mesh.extend(cilindro(r, 0.16, 12, LATON));
    mesh.extend(disco(r * 0.8, 12, PLASTICO).mover([0.0, 0.0, 0.16]));
    mesh
}

/// Treatment plant inside its declared plan (`length` × `width`, m; RD-M4): yard, building and
/// two tanks, all within the footprint. The layout inside is drawing, not data.
pub fn planta(length: f32, width: f32, height: f32) -> Mesh {
    let mut m = Mesh::default();
    m.extend(caja(length, width, 0.12, HORMIGON_OSCURO));
    m.extend(caja(length * 0.45, width * 0.6, height, HORMIGON).mover([-length * 0.22, 0.0, 0.0]));
    let tank_r = (length * 0.12).min(width * 0.2);
    for y in [width * 0.22, -width * 0.22] {
        m.extend(cilindro(tank_r, height * 0.6, 16, HORMIGON_OSCURO).mover([
            length * 0.25,
            y,
            0.0,
        ]));
    }
    m
}

/// A chamber, box or storm tank from its declared plan (RD-I5, RD-M10): floor, walls going
/// outward from the clear plan, and a roof slab with an access hatch. Origin at the centre of the
/// floor's top.
pub fn closed_chamber(plan: TankShape, height: f32, wall: f32, lod: u8) -> Mesh {
    let height = height.max(0.2);
    let mut m = Mesh::default();
    match plan {
        TankShape::Rectangle { length, width } => {
            let (outer_l, outer_w) = (length + 2.0 * wall, width + 2.0 * wall);
            m.extend(caja(outer_l, outer_w, wall, HORMIGON_OSCURO).mover([0.0, 0.0, -wall]));
            for side in [-1.0f32, 1.0] {
                m.extend(caja(outer_l, wall, height, HORMIGON).mover([
                    0.0,
                    side * (width + wall) * 0.5,
                    0.0,
                ]));
                m.extend(caja(wall, width, height, HORMIGON).mover([
                    side * (length + wall) * 0.5,
                    0.0,
                    0.0,
                ]));
            }
            m.extend(caja(outer_l, outer_w, wall, HORMIGON).mover([0.0, 0.0, height]));
            m.extend(caja(0.7, 0.7, 0.04, HIERRO).mover([-length * 0.5 + 0.6, 0.0, height + wall]));
        }
        TankShape::Circle { inner_diameter } => {
            let r_int = inner_diameter * 0.5;
            let r = r_int + wall;
            let faces = if lod >= 2 { 24 } else { 12 };
            m.extend(cilindro(r, wall, faces, HORMIGON_OSCURO).mover([0.0, 0.0, -wall]));
            m.extend(tubo(r, r_int, height, faces, HORMIGON));
            m.extend(cilindro(r, wall, faces, HORMIGON).mover([0.0, 0.0, height]));
            m.extend(cilindro(0.35, 0.04, 12, HIERRO).mover([-r_int + 0.6, 0.0, height + wall]));
        }
    }
    m
}

/// Clear plan of a tank, in metres.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TankShape {
    Rectangle { length: f32, width: f32 },
    Circle { inner_diameter: f32 },
}

/// Benchmark: a shaft of `shaft` section and `height`, with its plate of side `plate` when the
/// design declares one (RD-M10b).
pub fn hito(height: f32, shaft: f32, plate: Option<f32>) -> Mesh {
    let mut m = Mesh::default();
    m.extend(cilindro(shaft * 0.5, height, 8, HORMIGON));
    if let Some(side) = plate {
        m.extend(caja(side, 0.01, side, LATON).mover([0.0, -shaft * 0.5 - 0.005, height - side]));
    }
    m
}

/// Receiving body: the water sheet of its declared width over a stretch of `length` (RD-M10b).
pub fn cuerpo_receptor(width: f32, length: f32) -> Mesh {
    caja(length, width, 0.05, AGUA)
}

/// Crossing: a sleeve of `radius` along X over its declared `length`, resting on the node
/// (RD-M10b).
pub fn cruce(length: f32, radius: f32) -> Mesh {
    barra_tapada(
        [-length * 0.5, 0.0, radius],
        [length * 0.5, 0.0, radius],
        radius,
        12,
        HIERRO,
    )
}

/// Road culvert (RD-M9): its barrel of `outer_diameter` along X over `length`, resting on the
/// node, and a headwall of `(width, height, thickness)` outside each mouth when declared.
pub fn alcantarilla(length: f32, outer_diameter: f32, headwall: Option<(f32, f32, f32)>) -> Mesh {
    let radius = outer_diameter * 0.5;
    let half = length * 0.5;
    let mut mesh = barra_tapada(
        [-half, 0.0, radius],
        [half, 0.0, radius],
        radius,
        16,
        HORMIGON,
    );
    if let Some((width, height, thickness)) = headwall {
        for side in [-1.0, 1.0] {
            let wall = caja(thickness, width, height, HORMIGON_OSCURO);
            mesh.extend(wall.mover([side * (half + thickness * 0.5), 0.0, 0.0]));
        }
    }
    mesh
}

/// Dismantling joint or flange adapter (RD-M9): a body of drawing along X over its declared
/// face-to-face `length`, with a flange of its declared diameter at each end, or only at the
/// reference end (−X) for an adapter.
pub fn junta_bridada(
    length: f32,
    flange_diameter: f32,
    flange_thickness: f32,
    dn_mm: u32,
    one_flange: bool,
    lod: u8,
) -> Mesh {
    let half = length * 0.5;
    let body_radius = dn_mm as f32 / 1000.0 * 0.55;
    let flange = flange_thickness.min(half);
    let faces = if lod >= 2 { 16 } else { 10 };
    let mut mesh = barra_tapada(
        [-half, 0.0, 0.0],
        [half, 0.0, 0.0],
        body_radius,
        faces,
        HIERRO,
    );
    let flange_radius = flange_diameter * 0.5;
    mesh.extend(barra_tapada(
        [-half, 0.0, 0.0],
        [-half + flange, 0.0, 0.0],
        flange_radius,
        faces,
        HIERRO,
    ));
    if !one_flange {
        mesh.extend(barra_tapada(
            [half - flange, 0.0, 0.0],
            [half, 0.0, 0.0],
            flange_radius,
            faces,
            HIERRO,
        ));
    }
    mesh
}

/// Elevated tank: the shaft of its declared diameter, or four legs of drawing, as tall as the
/// shaft; the bowl on top and its flat roof slab (RD-M10, RD-M10b).
pub fn tanque_elevado(
    bowl_diameter: f32,
    shaft_height: f32,
    bowl_height: f32,
    shaft_diameter: Option<f32>,
    roof: f32,
) -> Mesh {
    let (r, h) = (bowl_diameter * 0.5, shaft_height);
    let mut m = Mesh::default();
    match shaft_diameter {
        Some(d) => m.extend(cilindro(d * 0.5, h, 18, HORMIGON)),
        None => {
            for k in 0..4 {
                let a = k as f32 / 4.0 * std::f32::consts::TAU + 0.78;
                m.extend(barra(
                    [r * 0.75 * a.cos(), r * 0.75 * a.sin(), 0.0],
                    [r * 0.75 * a.cos(), r * 0.75 * a.sin(), h],
                    0.16,
                    8,
                    HORMIGON,
                ));
            }
        }
    }
    m.extend(cilindro(r, bowl_height, 18, HORMIGON).mover([0.0, 0.0, h]));
    m.extend(cilindro(r, roof, 18, HORMIGON_OSCURO).mover([0.0, 0.0, h + bowl_height]));
    m
}

/// Canal abierto a lo largo de un tramo: plantilla y dos muros.
pub fn canal(a: P3, b: P3, ancho: f32, alto: f32) -> Mesh {
    let (ax, ay, az) = (a.x as f32, a.y as f32, a.z as f32);
    let (bx, by, bz) = (b.x as f32, b.y as f32, b.z as f32);
    let dx = bx - ax;
    let dy = by - ay;
    let l = (dx * dx + dy * dy).sqrt().max(0.1);
    let (ux, uy) = (dx / l, dy / l);
    let (nx, ny) = (-uy, ux);
    let hw = ancho.max(0.3) * 0.5;
    let mut m = Mesh::default();
    // Solera.
    m.extend(prisma(
        &[
            [ax + nx * hw, ay + ny * hw],
            [bx + nx * hw, by + ny * hw],
            [bx - nx * hw, by - ny * hw],
            [ax - nx * hw, ay - ny * hw],
        ],
        0.2,
        HORMIGON_OSCURO,
    ));
    // Muros.
    for lado in [-1.0f32, 1.0] {
        m.extend(prisma(
            &[
                [ax + nx * hw * lado, ay + ny * hw * lado],
                [bx + nx * hw * lado, by + ny * hw * lado],
                [bx + nx * (hw + 0.25) * lado, by + ny * (hw + 0.25) * lado],
                [ax + nx * (hw + 0.25) * lado, ay + ny * (hw + 0.25) * lado],
            ],
            alto.max(0.4),
            HORMIGON,
        ));
    }
    let _ = az;
    let _ = bz;
    m
}

/// Separación entre juntas (m) según el material (`attrs.material`). Es una convención de
/// dibujo: PVC/PEAD 6 m, hormigón 2,5 m, hierro dúctil 6 m, acero 12 m; otro, 6 m.
pub fn separacion_juntas(material: &str) -> f32 {
    let m = material.to_lowercase();
    if m.contains("hormig") || m.contains("concret") || m.contains("cemento") || m == "hc" {
        2.5
    } else if m.contains("acero") || m.contains("steel") || m == "ac" {
        12.0
    } else {
        // PVC, PEAD, hierro dúctil y cualquier otro: 6 m.
        6.0
    }
}

/// Tubería con juntas cada 6 m (material desconocido). Ver [`tuberia_de_material`].
pub fn tuberia(a: P3, b: P3, d_ext: f32, lod: u8, m: Material) -> Mesh {
    tuberia_de_material(a, b, d_ext, lod, m, "")
}

/// Sides of a pipe at level 0: a triangular prism, for the 3D view when the pipe is a few pixels
/// thick on screen (F21-12).
pub const FAR_PIPE_SIDES: usize = 3;

/// How much wider than the pipe a joint of the fallback pipe is drawn, and how long along it: a
/// drawing proportion of its outer diameter, never data (VR-05, GLOSSARY «Pieza de respaldo»).
pub const JOINT_OVER_PIPE: f32 = 1.12;
const JOINT_LENGTH_OVER_PIPE: f32 = 0.6;

/// The shape of the joints of a fallback pipe up close.
#[derive(Clone, Copy, PartialEq)]
enum JointShape {
    /// A short ring coaxial with the pipe, its wall smooth and its two faces flat (VR-05, CA-22).
    Ring,
    /// A box square to the world, as `redes exportar blender` still draws it (VR-05: out of scope).
    WorldBox,
}

/// Tubería entre dos puntos con juntas cada [`separacion_juntas`]`(material)` metros. Se genera
/// en coordenadas de mundo. Lados por nivel: 0 → [`FAR_PIPE_SIDES`], 1 → 6, 2 → 12 con juntas y la
/// pared lisa (VR-04); cada junta, un anillo corto coaxial con el tubo (VR-05).
pub fn tuberia_de_material(a: P3, b: P3, d_ext: f32, lod: u8, m: Material, material: &str) -> Mesh {
    pipe_with_joints(a, b, d_ext, lod, m, material, JointShape::Ring)
}

/// [`tuberia_de_material`] with the joints of before VR-05, boxes square to the world: the pipe
/// `redes exportar blender` draws, which that change leaves as it was.
pub fn tuberia_con_juntas_de_caja(
    a: P3,
    b: P3,
    d_ext: f32,
    lod: u8,
    m: Material,
    material: &str,
) -> Mesh {
    pipe_with_joints(a, b, d_ext, lod, m, material, JointShape::WorldBox)
}

fn pipe_with_joints(
    a: P3,
    b: P3,
    d_ext: f32,
    lod: u8,
    m: Material,
    material: &str,
    joint: JointShape,
) -> Mesh {
    let paso = separacion_juntas(material);
    let caras = match lod {
        0 => FAR_PIPE_SIDES,
        1 => 6,
        _ => 12,
    };
    let direccion = [b.x - a.x, b.y - a.y, b.z - a.z];
    let largo =
        (direccion[0] * direccion[0] + direccion[1] * direccion[1] + direccion[2] * direccion[2])
            .sqrt();
    if largo < 0.05 {
        return Mesh::default();
    }
    let p0 = [a.x as f32, a.y as f32, a.z as f32];
    let p1 = [b.x as f32, b.y as f32, b.z as f32];
    let mut mesh = Mesh::default();
    let sides = if lod >= 2 {
        Sides::Round
    } else {
        Sides::Faceted
    };
    mesh.extend(bar_sides(p0, p1, d_ext * 0.5, caras, m, sides));
    if lod >= 2 {
        // Campanas cada `paso` m: anillos cortos y algo más gruesos. One ring, centred on the
        // origin and along the pipe, moved to each joint: the scene builds every near pipe at load.
        let ring = (joint == JointShape::Ring).then(|| {
            let half = [0, 1, 2]
                .map(|k| direccion[k] as f32 / largo as f32 * d_ext * JOINT_LENGTH_OVER_PIPE * 0.5);
            barra_tapada(
                half.map(|v| -v),
                half,
                d_ext * JOINT_OVER_PIPE * 0.5,
                caras,
                m,
            )
        });
        let n = (largo as f32 / paso).floor() as usize;
        for k in 1..=n {
            let t = k as f32 * paso / largo as f32;
            if t >= 1.0 {
                break;
            }
            let centro = [
                p0[0] + (p1[0] - p0[0]) * t,
                p0[1] + (p1[1] - p0[1]) * t,
                p0[2] + (p1[2] - p0[2]) * t,
            ];
            match &ring {
                Some(ring) => mesh.extend_moved(ring, centro),
                None => mesh.extend(caja(d_ext * 1.12, d_ext * 1.12, d_ext * 1.25, m).mover([
                    centro[0] - d_ext * 0.56,
                    centro[1] - d_ext * 0.56,
                    centro[2] - d_ext * 0.62,
                ])),
            }
        }
    }
    mesh
}

/// The ball joint that caps the mitre where a pipe turns (VR-05): a sphere of the pipe's outer
/// diameter centred on the vertex, a drawing convention of the fallback pipe, never data. None at
/// level 0, where the pipe is a thin prism from afar; at 1 faceted with the six-sided pipe, at 2
/// smooth with the twelve-sided one, every face looking outward.
pub fn ball_joint(centre: P3, outer_diameter_m: f32, lod: u8, m: Material) -> Mesh {
    let mut mesh = Mesh::default();
    let (around, bands) = match lod {
        0 => return mesh,
        1 => (6, 3),
        _ => (12, 6),
    };
    let radius = outer_diameter_m * 0.5;
    let c = [centre.x as f32, centre.y as f32, centre.z as f32];
    // Band 0 is the top pole; the angle around grows to the left seen from above.
    let direction = |band: usize, k: usize| {
        let down = std::f32::consts::PI * band as f32 / bands as f32;
        let round = std::f32::consts::TAU * (k % around) as f32 / around as f32;
        [
            down.sin() * round.cos(),
            down.sin() * round.sin(),
            down.cos(),
        ]
    };
    let point = |n: [f32; 3]| [0, 1, 2].map(|i| c[i] + radius * n[i]);
    for band in 0..bands {
        for k in 0..around {
            let n = [
                direction(band, k),
                direction(band, k + 1),
                direction(band + 1, k),
                direction(band + 1, k + 1),
            ];
            let mut face = |corners: [usize; 3]| {
                let wall = corners.map(|i| n[i]);
                let p = wall.map(point);
                if lod >= 2 {
                    mesh.round_tri(p, wall, m);
                } else {
                    mesh.tri(p[0], p[1], p[2], m);
                }
            };
            // Below the top pole and above the bottom one: the triangle there would have no area.
            if band + 1 < bands {
                face([0, 2, 3]);
            }
            if band > 0 {
                face([0, 3, 1]);
            }
        }
    }
    mesh
}

#[cfg(test)]
mod tests {
    use super::*;

    /// CA-07: the ball joint is a closed sphere of the outer diameter around its vertex, faces
    /// outward, smooth at level 2 and faceted at 1, and absent from afar (level 0).
    #[test]
    fn a_ball_joint_is_a_sphere_of_the_outer_diameter_looking_outward() {
        let centre = P3::new(123.4, -56.7, 2510.25);
        let (d, m) = (0.268f32, Material::new(0.5, 0.5, 0.5));
        assert!(ball_joint(centre, d, 0, m).is_empty(), "no joint from afar");
        let c = [centre.x as f32, centre.y as f32, centre.z as f32];
        let from_centre = |v: [f32; 3]| [0, 1, 2].map(|k| f64::from(v[k] - c[k]));
        for lod in [1, 2] {
            let joint = ball_joint(centre, d, lod, m);
            assert!(joint.len() >= 24, "lod {lod}: {} triangles", joint.len());
            for t in &joint.tris {
                for v in t.p {
                    let r = from_centre(v).iter().map(|x| x * x).sum::<f64>().sqrt();
                    assert!(
                        (r - f64::from(d) / 2.0).abs() < 1e-4,
                        "lod {lod}: radius {r}"
                    );
                }
                let face = normal(t.p[0], t.p[1], t.p[2]);
                let mid = from_centre([0, 1, 2].map(|k| (t.p[0][k] + t.p[1][k] + t.p[2][k]) / 3.0));
                let outward: f64 = (0..3).map(|k| f64::from(face[k]) * mid[k]).sum();
                assert!(outward > 0.0, "lod {lod}: a face looks inward");
                assert_eq!(
                    t.round.is_some(),
                    lod == 2,
                    "lod {lod}: smooth only up close"
                );
            }
            let (lo, hi) = joint.bbox();
            for k in 0..3 {
                assert!(hi[k] - lo[k] > d * 0.7, "lod {lod}: flat along {k}");
            }
        }
        assert!(ball_joint(centre, d, 2, m).len() > ball_joint(centre, d, 1, m).len());
    }

    fn sub64(a: [f32; 3], b: [f64; 3]) -> [f64; 3] {
        [0, 1, 2].map(|k| f64::from(a[k]) - b[k])
    }

    fn dot64(a: [f64; 3], b: [f64; 3]) -> f64 {
        a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
    }

    fn unit64(a: [f64; 3]) -> [f64; 3] {
        let l = dot64(a, a).sqrt().max(1e-12);
        a.map(|v| v / l)
    }

    fn face64(t: &Tri) -> [f64; 3] {
        let [a, b, c] = t.p.map(|v| v.map(f64::from));
        let (u, v) = (
            [0, 1, 2].map(|k| b[k] - a[k]),
            [0, 1, 2].map(|k| c[k] - a[k]),
        );
        unit64([
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ])
    }

    fn angle64_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
        dot64(unit64(a), unit64(b))
            .clamp(-1.0, 1.0)
            .acos()
            .to_degrees()
    }

    /// CA-22: up close every joint of a pipe is a short ring coaxial with it: its wall at one
    /// radius from the pipe's axis, thicker than the pipe, lit radially (± 1°), and its two faces
    /// flat and square to the axis (± 1°), whatever the slope of the pipe; no joint has a face
    /// square to a world axis unless the pipe runs along it. The joints keep their spacing.
    #[test]
    fn ca22_a_joint_is_a_ring_coaxial_with_its_pipe() {
        let m = Material::new(0.5, 0.5, 0.5);
        let cases = [
            (
                "level",
                P3::new(0.0, 0.0, 0.0),
                P3::new(30.0, 0.0, 0.0),
                0.3f32,
            ),
            (
                "sloped and skewed",
                P3::new(10.0, 20.0, 250.0),
                P3::new(31.0, 35.0, 247.0),
                0.168,
            ),
            (
                "vertical",
                P3::new(5.0, 5.0, 0.0),
                P3::new(5.0, 5.0, 20.0),
                0.3,
            ),
            (
                "small DN",
                P3::new(0.0, 0.0, 0.0),
                P3::new(13.0, 7.0, 1.0),
                0.025,
            ),
        ];
        for (case, a, b, d) in cases {
            let at = [a.x, a.y, a.z];
            let dir = unit64([b.x - a.x, b.y - a.y, b.z - a.z]);
            let length = ((b.x - a.x).powi(2) + (b.y - a.y).powi(2) + (b.z - a.z).powi(2)).sqrt();
            let radial = |v: [f32; 3]| {
                let r = sub64(v, at);
                let s = dot64(r, dir);
                [0, 1, 2].map(|k| r[k] - dir[k] * s)
            };
            let radius = |v: [f32; 3]| dot64(radial(v), radial(v)).sqrt();
            let pipe_r = f64::from(d) * 0.5;
            let pipe = tuberia_de_material(a, b, d, 2, m, "PVC");
            let joint: Vec<&Tri> = pipe
                .tris
                .iter()
                .filter(|t| t.p.iter().any(|v| radius(*v) > pipe_r + 1e-3))
                .collect();
            assert!(!joint.is_empty(), "{case}: no joint");
            let ring_r = joint
                .iter()
                .flat_map(|t| t.p)
                .map(radius)
                .fold(0.0, f64::max);
            assert!(
                ring_r > pipe_r * 1.05,
                "{case}: ring {ring_r} m, pipe {pipe_r} m"
            );
            let (mut walls, mut faces) = (0usize, 0usize);
            for t in &joint {
                let face = face64(t);
                let off_axis = angle64_deg(face, dir).min(angle64_deg(face, dir.map(|v| -v)));
                if off_axis <= 1.0 {
                    faces += 1;
                    assert!(t.round.is_none(), "{case}: a face of a joint lit round");
                    for v in t.p {
                        let r = radius(v);
                        assert!(
                            r < 2e-3 || (r - ring_r).abs() < 2e-3,
                            "{case}: a face corner {r:.4} m off the axis, ring {ring_r:.4} m"
                        );
                    }
                } else {
                    walls += 1;
                    assert!(
                        (off_axis - 90.0).abs() <= 1.0,
                        "{case}: a joint triangle {off_axis:.2}° off the pipe's axis"
                    );
                    let round = t.round.expect("the wall of a ring is lit round");
                    for (k, v) in t.p.iter().enumerate() {
                        assert!(
                            (radius(*v) - ring_r).abs() < 2e-3,
                            "{case}: a wall corner {:.4} m off the axis, ring {ring_r:.4} m",
                            radius(*v)
                        );
                        let n = round.normals[k].map(f64::from);
                        let off = angle64_deg(n, radial(*v));
                        assert!(
                            off <= 1.0,
                            "{case}: a wall corner lit {off:.2}° off its radius"
                        );
                    }
                }
                let square_to_the_world = (0..3).any(|k| face[k].abs() > 1.0f64.to_radians().cos());
                let pipe_along_the_world = (0..3).any(|k| dir[k].abs() > 1.0 - 1e-9);
                assert!(
                    !square_to_the_world || pipe_along_the_world,
                    "{case}: a joint face square to the world on a pipe that is not"
                );
            }
            assert!(
                walls > 0 && faces > 0,
                "{case}: {walls} wall and {faces} face triangles"
            );
            // Spacing: one ring every 6 m of PVC, centred on its mark; short along the pipe.
            let mut along: Vec<f64> = joint
                .iter()
                .flat_map(|t| t.p)
                .map(|v| dot64(sub64(v, at), dir))
                .collect();
            along.sort_by(f64::total_cmp);
            let marks: Vec<f64> = (1..)
                .map(|k| f64::from(k as u8) * 6.0)
                .take_while(|s| *s < length)
                .collect();
            for s in &marks {
                let near: Vec<f64> = along
                    .iter()
                    .copied()
                    .filter(|x| (x - s).abs() < 1.0)
                    .collect();
                let (lo, hi) = (near[0], near[near.len() - 1]);
                assert!(
                    ((lo + hi) * 0.5 - s).abs() < 1e-3 && hi - lo < f64::from(d),
                    "{case}: the joint at {s} m runs {lo:.3}–{hi:.3} m"
                );
            }
        }
    }

    /// The triangles of a fallback bend that lie on the torus of its axis arc (every corner at
    /// `rho`, the body's radius, from the arc's circle, within the sector), the worst angle between
    /// a corner's normal and the line from the circle to it, and the angle the sector sweeps.
    fn on_the_torus(
        mesh: &Mesh,
        deflection_deg: f64,
        radius_m: f64,
        rho: f64,
    ) -> (usize, f64, f64) {
        let half = (deflection_deg / 2.0).to_radians();
        let branches = (180.0 - deflection_deg).to_radians();
        let bisector = unit64([1.0 + branches.cos(), branches.sin(), 0.0]);
        let centre = bisector.map(|v| v * radius_m / half.cos());
        let tangent = radius_m * half.tan();
        let from_centre = |p: [f64; 2]| unit64([p[0] - centre[0], p[1] - centre[1], 0.0]);
        let e1 = from_centre([tangent, 0.0]);
        let e2 = from_centre([tangent * branches.cos(), tangent * branches.sin()]);
        let tube = |v: [f32; 3]| {
            let w = sub64(v, centre);
            let plan = w[0].hypot(w[1]);
            let radial = [
                w[0] - w[0] / plan * radius_m,
                w[1] - w[1] / plan * radius_m,
                w[2],
            ];
            let e = unit64([w[0], w[1], 0.0]);
            (dot64(radial, radial).sqrt(), radial, e)
        };
        let within = |e: [f64; 3]| angle64_deg(e, e1) + angle64_deg(e, e2) <= deflection_deg + 0.05;
        let (mut count, mut worst, mut span) = (0usize, 0.0f64, (f64::MAX, f64::MIN));
        for t in &mesh.tris {
            let corners = t.p.map(tube);
            if corners
                .iter()
                .all(|(r, _, e)| (r - rho).abs() < 1e-4 && within(*e))
            {
                count += 1;
                for (k, (_, radial, e)) in corners.iter().enumerate() {
                    let off = t.round.map_or(90.0, |round| {
                        angle64_deg(round.normals[k].map(f64::from), *radial)
                    });
                    worst = worst.max(off);
                    let at = angle64_deg(*e, e1);
                    span = (span.0.min(at), span.1.max(at));
                }
            }
        }
        (count, worst, span.1 - span.0)
    }
    /// The farthest a mesh reaches from its centre along a plan direction.
    fn reach_along(mesh: &Mesh, dir: [f64; 2]) -> f64 {
        mesh.tris
            .iter()
            .flat_map(|t| t.p)
            .map(|v| f64::from(v[0]) * dir[0] + f64::from(v[1]) * dir[1])
            .fold(f64::MIN, f64::max)
    }

    /// CA-21: a fallback bend is a sector of a torus of its declared deflection (D45) around the
    /// arc of radius `radio_curvatura` (the proportion of one DN without it) tangent to both legs,
    /// its wall lit radially from the arc (± 1°); each leg ends in a straight socket whose mouth
    /// is where the shared function puts it (the one the pipe's trim reads) and keeps a flat face.
    #[test]
    fn ca21_a_bend_is_a_torus_sector_between_its_mouths() {
        for (deflection, declared, radius) in [
            (90.0, Some(0.16), 0.16),
            (90.0, None, 0.16),
            (45.0, Some(0.4), 0.4),
            (135.0, None, 0.16),
            (22.5, Some(0.3), 0.3),
        ] {
            let branches = 180.0 - deflection;
            let case = format!("{deflection}° radius {declared:?}");
            let mesh = accesorio("codo", 160, branches as f32, declared, Some(0.16), 2);
            // The body covers the pipe drawn into it: 1.15 times its outer radius (0.092 m).
            let rho = 0.16 * 0.5 * f64::from(FITTING_BODY_OVER_PIPE);
            let (count, worst, span) = on_the_torus(&mesh, deflection, radius, rho);
            // Twelve sides close up, a band at least every 15° of the arc.
            let bands = (deflection / 15.0f64).ceil() as usize;
            assert!(
                count >= 24 * bands,
                "{case}: {count} triangles on the torus"
            );
            assert!(
                worst <= 1.0,
                "{case}: a torus corner lit {worst:.2}° off its radius"
            );
            assert!(
                (span - deflection).abs() < 0.5,
                "{case}: the arc sweeps {span:.2}°, the bend turns {deflection}°"
            );
            let mouth = f64::from(
                fitting_leg_m("codo", 160, branches as f32, declared, Some(0.16)).unwrap(),
            );
            let tangent = radius * (deflection / 2.0f64).to_radians().tan();
            assert!(
                (mouth - tangent - 0.6 * 0.16).abs() < 1e-5,
                "{case}: the mouth is {mouth:.4} m from the corner, tangent {tangent:.4} m"
            );
            let b = branches.to_radians();
            for leg in [[1.0, 0.0], [b.cos(), b.sin()]] {
                let reach = reach_along(&mesh, leg);
                assert!(
                    (reach - mouth).abs() < 1e-4,
                    "{case}: a leg reaches {reach:.4} m, its mouth is at {mouth:.4} m"
                );
                let faces = mesh
                    .tris
                    .iter()
                    .filter(|t| {
                        let f = face64(t);
                        angle64_deg(f, [leg[0], leg[1], 0.0]) < 1.0
                            && t.p.iter().all(|v| {
                                (f64::from(v[0]) * leg[0] + f64::from(v[1]) * leg[1] - mouth).abs()
                                    < 1e-4
                            })
                    })
                    .collect::<Vec<_>>();
                assert!(
                    faces.len() >= 12,
                    "{case}: the mouth has {} face triangles",
                    faces.len()
                );
                assert!(
                    faces.iter().all(|t| t.round.is_none()),
                    "{case}: a mouth face lit round"
                );
            }
        }
    }

    /// CA-21 (FIA): a `radio_curvatura` that is not a positive number draws the proportion, as no
    /// radius does; a declared one is drawn as declared however long its arms (ADV-09-04), unless
    /// it draws no piece (a U-turn, or an arc that does not fit a drawing): then one DN, as the
    /// proportion, whose arms near a U-turn stop at three DN (the recipe's rule for its own shape).
    /// No angle of the legs, a U-turn or a straight run among them, gives a vertex that is not
    /// finite, and the mouth stays where the mesh ends.
    #[test]
    fn a_bend_radius_that_cannot_be_drawn_never_breaks_the_bend() {
        let corners = |m: &Mesh| m.tris.iter().map(|t| t.p).collect::<Vec<_>>();
        let body = fitting_body_radius_m(160, None);
        for branches in [90.0f32, 45.0, 135.0] {
            let proportion = accesorio("codo", 160, branches, None, None, 2);
            for bad in [0.0, -0.2, f64::NAN, f64::INFINITY, f64::NEG_INFINITY] {
                let mesh = accesorio("codo", 160, branches, Some(bad), None, 2);
                assert_eq!(
                    corners(&mesh),
                    corners(&proportion),
                    "{branches}°, radius {bad}"
                );
                assert_eq!(
                    bend_layout(160, branches, Some(bad), body).radius,
                    BendRadius::Proportion
                );
                assert_eq!(
                    fitting_leg_m("codo", 160, branches, Some(bad), None),
                    fitting_leg_m("codo", 160, branches, None, None)
                );
            }
        }
        let body = fitting_body_radius_m(160, Some(0.17));
        for (branches, declared, drawn) in [
            (90.0f32, Some(1e6), BendRadius::Declared),
            (90.0, Some(1e30), BendRadius::Declared),
            (90.0, Some(1e39), BendRadius::Impossible),
            (0.0, None, BendRadius::Proportion),
            (0.0, Some(0.16), BendRadius::Impossible),
            (0.5, Some(0.16), BendRadius::Declared),
            (180.0, Some(0.16), BendRadius::Declared),
            (179.9, None, BendRadius::Proportion),
            (-30.0, None, BendRadius::Proportion),
            (200.0, Some(0.2), BendRadius::Declared),
        ] {
            let case = format!("{branches}° {declared:?}");
            let layout = bend_layout(160, branches, declared, body);
            assert_eq!(layout.radius, drawn, "{case}");
            if drawn == BendRadius::Declared {
                let r = declared.unwrap();
                let half = bend_deflection_rad(branches) * 0.5;
                assert!(
                    (f64::from(layout.radius_m) / r - 1.0).abs() < 1e-6
                        && (f64::from(layout.tangent_m) - r * half.tan()).abs()
                            <= 1e-6 * r * half.tan() + 1e-9,
                    "{case}: drawn with {} m, tangent {} m",
                    layout.radius_m,
                    layout.tangent_m
                );
            } else {
                assert!(
                    layout.tangent_m <= BEND_MAX_ARM_DN * 0.16 + 1e-6,
                    "{case}: tangent {}",
                    layout.tangent_m
                );
            }
            for lod in [0, 1, 2] {
                let mesh = accesorio("codo", 160, branches, declared, Some(0.17), lod);
                assert!(!mesh.is_empty(), "{case}: nothing drawn");
                for t in &mesh.tris {
                    assert!(
                        t.p.iter().flatten().all(|v| v.is_finite()),
                        "{case} lod {lod}: a vertex is not finite"
                    );
                }
                let mouth =
                    f64::from(fitting_leg_m("codo", 160, branches, declared, Some(0.17)).unwrap());
                let reach = reach_along(&mesh, [1.0, 0.0]);
                // Legs almost together drawn with one DN: the arc tightened to three DN arms is a
                // knot of the body's radius at the end of its arm, which may pass the mouth by
                // less than that radius. A declared arc far away reaches its mouth within the
                // precision of an `f32`.
                let knot =
                    drawn != BendRadius::Declared && f64::from(branches).to_radians().cos() > 0.9;
                let precision = 1e-3 + mouth * 1e-6;
                let tolerance = if knot { 0.17 * 0.575 } else { precision };
                assert!(
                    reach >= mouth - precision && reach - mouth < tolerance,
                    "{case} lod {lod}: reaches {reach:.4} m, mouth {mouth:.4} m"
                );
            }
        }
    }

    /// The wall triangles of a fallback bend's curved part (within the sector of its arc of
    /// `radius_m`) whose face looks toward the arc and not away from it: the inside of the wall
    /// turned out, as a radius smaller than the body draws it.
    fn walls_facing_their_arc(mesh: &Mesh, deflection_deg: f64, radius_m: f64) -> usize {
        let half = (deflection_deg / 2.0).to_radians();
        let branches = (180.0 - deflection_deg).to_radians();
        let bisector = unit64([1.0 + branches.cos(), branches.sin(), 0.0]);
        let centre = bisector.map(|v| v * radius_m / half.cos());
        let tangent = radius_m * half.tan();
        let from_centre = |p: [f64; 2]| unit64([p[0] - centre[0], p[1] - centre[1], 0.0]);
        let e1 = from_centre([tangent, 0.0]);
        let e2 = from_centre([tangent * branches.cos(), tangent * branches.sin()]);
        mesh.tris
            .iter()
            .filter(|t| t.round.is_some())
            .filter(|t| {
                let c = [0, 1, 2]
                    .map(|k| t.p.iter().map(|v| f64::from(v[k])).sum::<f64>() / 3.0 - centre[k]);
                let e = unit64([c[0], c[1], 0.0]);
                if angle64_deg(e, e1) + angle64_deg(e, e2) > deflection_deg + 0.05 {
                    return false;
                }
                let off_the_arc = [c[0] - e[0] * radius_m, c[1] - e[1] * radius_m, c[2]];
                dot64(face64(t), off_the_arc) < 0.0
            })
            .count()
    }

    /// CA-21 (ADV-09-04, decisión de Jonnathan del 18/12): a declared `radio_curvatura` is drawn
    /// as declared, however long it makes the arms; the shape of the bend is the manufacturer's.
    #[test]
    fn a_declared_bend_radius_is_drawn_as_declared_however_long_its_arms() {
        for (deflection, declared) in [(90.0, 0.5), (22.5, 2.0), (90.0, 5.0)] {
            let branches = 180.0 - deflection;
            let case = format!("{deflection}° radius {declared} m");
            let body = fitting_body_radius_m(110, Some(0.11));
            let layout = bend_layout(110, branches as f32, Some(declared), body);
            assert_eq!(layout.radius, BendRadius::Declared, "{case}");
            assert!(
                (f64::from(layout.radius_m) - declared).abs() < 1e-6,
                "{case}: drawn with {} m",
                layout.radius_m
            );
            let mesh = accesorio("codo", 110, branches as f32, Some(declared), Some(0.11), 2);
            let rho = 0.11 * 0.5 * f64::from(FITTING_BODY_OVER_PIPE);
            let (count, worst, span) = on_the_torus(&mesh, deflection, declared, rho);
            let bands = (deflection / 15.0f64).ceil() as usize;
            assert!(
                count >= 24 * bands,
                "{case}: {count} triangles on the torus"
            );
            assert!(worst <= 1.0, "{case}: a torus corner lit {worst:.2}° off");
            assert!(
                (span - deflection).abs() < 0.5,
                "{case}: the arc sweeps {span:.2}°"
            );
            let mouth = f64::from(
                fitting_leg_m("codo", 110, branches as f32, Some(declared), Some(0.11)).unwrap(),
            );
            let tangent = declared * (deflection / 2.0f64).to_radians().tan();
            assert!(
                (mouth - tangent - 0.6 * 0.11).abs() < 1e-5,
                "{case}: the mouth is {mouth:.4} m from the corner, tangent {tangent:.4} m"
            );
        }
    }

    /// CA-21 (ADV-09-05, decisión de Jonnathan del 18/12): a `radio_curvatura` smaller than the
    /// drawn outer radius of the bend is a piece no one makes: the bend is drawn with one DN, as
    /// without one (its notes say why), never turned inside out nor past its mouths.
    #[test]
    fn a_bend_radius_smaller_than_its_body_is_drawn_with_one_dn() {
        let corners = |m: &Mesh| m.tris.iter().map(|t| t.p).collect::<Vec<_>>();
        for deflection in [45.0f64, 90.0, 135.0] {
            let branches = (180.0 - deflection) as f32;
            for lod in [0, 1, 2] {
                let case = format!("{deflection}° lod {lod}");
                let mesh = accesorio("codo", 160, branches, Some(0.03), Some(0.16), lod);
                let proportion = accesorio("codo", 160, branches, None, Some(0.16), lod);
                assert_eq!(
                    walls_facing_their_arc(&mesh, deflection, 0.16),
                    0,
                    "{case}: walls turned toward the arc"
                );
                let mouth = f64::from(
                    fitting_leg_m("codo", 160, branches, Some(0.03), Some(0.16)).unwrap(),
                );
                let b = f64::from(branches).to_radians();
                for leg in [[1.0, 0.0], [b.cos(), b.sin()]] {
                    let reach = reach_along(&mesh, leg);
                    assert!(
                        (reach - mouth).abs() < 1e-4,
                        "{case}: a leg reaches {reach:.4} m, its mouth is at {mouth:.4} m"
                    );
                }
                assert_eq!(corners(&mesh), corners(&proportion), "{case}");
            }
        }
    }

    #[test]
    fn las_juntas_dependen_del_material() {
        assert_eq!(separacion_juntas("PVC"), 6.0);
        assert_eq!(separacion_juntas("PEAD"), 6.0);
        assert_eq!(separacion_juntas("Hormigón"), 2.5);
        assert_eq!(separacion_juntas("hierro dúctil"), 6.0);
        assert_eq!(separacion_juntas("Acero"), 12.0);
        assert_eq!(separacion_juntas(""), 6.0);
        let (a, b) = (P3::new(0.0, 0.0, 0.0), P3::new(30.0, 0.0, 0.0));
        let m = Material::new(0.5, 0.5, 0.5);
        let pvc = tuberia_de_material(a, b, 0.3, 2, m, "PVC").len();
        let hormigon = tuberia_de_material(a, b, 0.3, 2, m, "hormigón").len();
        assert!(hormigon > pvc);
    }

    #[test]
    fn las_piezas_generan_triangulos() {
        let p = pozo(PozoParams {
            inner_diameter: 1.2,
            wall: 0.12,
            rim: 2512.0,
            invert: 2510.0,
            kind: ManholeKind::Inspection,
            lod: 2,
        });
        assert!(p.len() > 200, "pozo completo: {} triángulos", p.len());
        let (lo, hi) = p.bbox();
        assert!((lo[2] - 0.0).abs() < 0.2, "arranca en la solera: {lo:?}");
        assert!((hi[2] - 2.0).abs() < 0.1, "la tapa llega al rim: {hi:?}");
    }

    fn parte<'a>(partes: &'a [Parte], nombre: &str) -> &'a Mesh {
        &partes
            .iter()
            .find(|p| p.nombre == nombre)
            .unwrap_or_else(|| panic!("falta la parte {nombre}"))
            .mesh
    }

    /// F12-11: la escalera cae dentro de la boca (se puede bajar) y el cono mide 0,6–0,9 m.
    #[test]
    fn la_escalera_cae_dentro_de_la_boca() {
        const PARED: f32 = 0.12;
        for (diametro, alto) in [(1.2f32, 3.0f32), (1.0, 2.0), (1.5, 5.0), (1.2, 1.6)] {
            let partes = pozo_partes(PozoParams {
                inner_diameter: diametro,
                wall: PARED,
                rim: alto,
                invert: 0.0,
                kind: ManholeKind::Inspection,
                lod: 2,
            });
            // Centro de la boca = centro de la tapa.
            let (lo, hi) = parte(&partes, "tapa").bbox();
            let centro = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
            let (_, alto_fuste) = parte(&partes, "fuste").bbox();
            for t in &parte(&partes, "escalera").tris {
                for v in &t.p {
                    let d = ((v[0] - centro[0]).powi(2) + (v[1] - centro[1]).powi(2)).sqrt();
                    // Los anclajes van a la pared; los largueros y peldaños, bajo la boca.
                    let en_pared = v[0] < -(diametro * 0.5) + 0.05;
                    assert!(
                        en_pared || d < RADIO_BOCA_LIBRE,
                        "DI {diametro}: un punto de la escalera queda a {d:.2} m del eje de la \
                         boca (radio libre {RADIO_BOCA_LIBRE})"
                    );
                }
            }
            // La escalera sube por el cono hasta cerca de la tapa, no se queda en el fuste.
            let (_, hi_esc) = parte(&partes, "escalera").bbox();
            assert!(
                hi_esc[2] > alto_fuste[2] + 0.2,
                "DI {diametro}: la escalera acaba en {:.2}, fuste hasta {:.2}",
                hi_esc[2],
                alto_fuste[2]
            );
            assert!(hi_esc[2] < alto - 0.2, "la escalera no asoma por la tapa");

            let (lo_c, hi_c) = parte(&partes, "cono").bbox();
            let alto_cono = hi_c[2] - lo_c[2];
            if alto >= 2.0 {
                assert!(
                    (ALTO_CONO_MIN - 1e-3..=ALTO_CONO_MAX + 1e-3).contains(&alto_cono),
                    "cono de {alto_cono:.2} m"
                );
            }
            // Excéntrico: la boca toca la pared del lado de la escalera.
            assert!(
                (lo_c[0] + diametro * 0.5 + PARED).abs() < 0.02,
                "la generatriz −X debe seguir la pared: {lo_c:?}"
            );
            assert!(centro[0] < -0.05, "la tapa se desplaza hacia la escalera");
        }
    }

    /// El cono excéntrico se dibuja en todos los niveles de detalle (también en símbolo y simple).
    /// RD-I3: the declared diameter is the clear inside of the shaft; the wall goes outward.
    #[test]
    fn the_declared_inner_diameter_is_the_inside_of_the_shaft() {
        for (inner, wall) in [(1.2f32, 0.15f32), (0.6, 0.10), (1.5, 0.20)] {
            let partes = pozo_partes(PozoParams {
                inner_diameter: inner,
                wall,
                rim: 3.0,
                invert: 0.0,
                kind: ManholeKind::Inspection,
                lod: 2,
            });
            let radii: Vec<f32> = parte(&partes, "fuste")
                .tris
                .iter()
                .flat_map(|t| t.p)
                .map(|v| v[0].hypot(v[1]))
                .collect();
            let min = radii.iter().copied().fold(f32::MAX, f32::min);
            let max = radii.iter().copied().fold(f32::MIN, f32::max);
            assert!(
                (min - inner * 0.5).abs() < 1e-3,
                "DI {inner}: inside at {min}"
            );
            assert!(
                (max - (inner * 0.5 + wall)).abs() < 1e-3,
                "DI {inner}, wall {wall}: outside at {max}"
            );
        }
    }

    /// RD-M4: the plant stays inside its declared plan, whatever its flow.
    #[test]
    fn the_plant_fits_its_declared_plan() {
        let (lo, hi) = planta(30.0, 18.0, 5.0).bbox();
        assert!((hi[0] - lo[0] - 30.0).abs() < 1e-3, "{lo:?} {hi:?}");
        assert!((hi[1] - lo[1] - 18.0).abs() < 1e-3, "{lo:?} {hi:?}");
        assert!((hi[2] - 5.0).abs() < 1e-3);
    }

    /// RD-I5: a storm tank's clear plan is the declared one; walls go outward.
    #[test]
    fn the_storm_tank_keeps_its_clear_plan() {
        let rect = closed_chamber(
            TankShape::Rectangle {
                length: 20.0,
                width: 8.0,
            },
            4.0,
            0.3,
            2,
        );
        let (lo, hi) = rect.bbox();
        assert!((hi[0] - lo[0] - 20.6).abs() < 1e-3, "{lo:?} {hi:?}");
        assert!((hi[1] - lo[1] - 8.6).abs() < 1e-3, "{lo:?} {hi:?}");
        let round = closed_chamber(
            TankShape::Circle {
                inner_diameter: 6.0,
            },
            3.0,
            0.25,
            2,
        );
        let (lo, hi) = round.bbox();
        assert!((hi[0] - lo[0] - 6.5).abs() < 0.01, "{lo:?} {hi:?}");
    }

    #[test]
    fn el_cono_excentrico_respeta_el_lod() {
        for lod in 0..=2u8 {
            let partes = pozo_partes(PozoParams {
                inner_diameter: 1.2,
                wall: 0.12,
                rim: 3.0,
                invert: 0.0,
                kind: ManholeKind::Inspection,
                lod,
            });
            let (lo, hi) = parte(&partes, "cono").bbox();
            assert!(hi[2] - lo[2] >= ALTO_CONO_MIN - 1e-3, "LOD {lod}");
            assert_eq!(
                partes.iter().any(|p| p.nombre == "escalera"),
                lod >= 2,
                "la escalera es solo del detalle completo"
            );
        }
    }

    #[test]
    fn las_valvulas_tienen_forma_distinta() {
        let compuerta = valvula(200, "compuerta", 2);
        let retencion = valvula(200, "retencion", 2);
        assert!(compuerta.len() > retencion.len());
        let (_, hi_c) = compuerta.bbox();
        let (_, hi_r) = retencion.bbox();
        assert!(hi_c[2] > hi_r[2] + 0.10, "la compuerta tiene volante alto");
    }

    #[test]
    fn el_lod_reduce_triangulos() {
        let base = PozoParams {
            inner_diameter: 1.2,
            wall: 0.12,
            rim: 2512.0,
            invert: 2508.0,
            kind: ManholeKind::Inspection,
            lod: 2,
        };
        let mut simple = base;
        simple.lod = 1;
        assert!(pozo(simple).len() < pozo(base).len());
    }
}
