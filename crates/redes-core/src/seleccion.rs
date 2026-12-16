//! Selección por clic con rejilla en pantalla (F14-07), medida contra lo que se dibuja (VR-02).
//!
//! A click is measured against what the painter draws: every segment of a link's drawn axis
//! (`pipe_layout::drawn_axis`), raised by the camera's vertical exaggeration and cut at the near
//! plane as the painter cuts it, so a link counts though one end is behind the camera; and each
//! node's mark, the run from its rim to its invert as wide as its piece on screen (never thinner
//! than a far node's diamond). Reach stays in screen points: 14 pt from the edge of the drawn pipe
//! (its radius on screen plus 14 pt), 18 pt to a node (or its mark, if wider). A node beats a link
//! only when the click falls on its drawn mark; off it, the nearest run wins, and without one the
//! nearest node in reach.
//!
//! The grid projects the network once per camera and files each candidate in the cells within
//! its reach; a click looks only at its cell. It picks exactly what the linear walk
//! [`elegir_lineal`] picks (test `la_rejilla_elige_lo_mismo_que_el_recorrido_lineal`): same
//! candidates, same distances and, at equal distance, the first in the walk's order (nodes, then
//! links, in project order).

use crate::geom::P3;
use crate::model::{Link, Node, Project};
use crate::pipe_layout::{NodeAnchors, drawn_axis};
use crate::view::{Camera, FAR_NODE_PX, Proyector};

/// Alcance de un nodo en puntos: más lejos del clic no se elige.
pub const ALCANCE_NODO: f32 = 18.0;
/// Alcance de un tramo en puntos (distancia a cada segmento de su recorrido dibujado).
pub const ALCANCE_TRAMO: f32 = 14.0;
/// `Proyector::segmento` cuts a segment whose end is this near the camera or behind (m)...
const NEAR_CUT_M: f64 = 0.05;
/// ...at this depth (m).
const NEAR_KEPT_M: f64 = 0.06;
/// Lado de la celda en puntos.
const CELDA: f32 = 32.0;

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// A node whose piece is drawn `mark_px` points around the run from its rim to its invert.
    Node { mark_px: f32 },
    /// One segment of a link's drawn run, its pipe `radius_px_at_1_m` points around the axis at
    /// a depth of 1 m: `1 / depth` at each end (`a`, `b`) gives its radius along the segment.
    Run {
        radius_px_at_1_m: f32,
        inverse_depth: [f32; 2],
    },
}

/// A segment on screen (a point when both ends meet) that a click may pick.
#[derive(Clone, Debug)]
struct Candidate {
    /// Index of the object's code in the grid's code list.
    object: u32,
    a: [f32; 2],
    b: [f32; 2],
    kind: Kind,
}

impl Candidate {
    /// The farthest a click can stand from the axis and still pick it (for filing in cells).
    fn reach(&self) -> f32 {
        match self.kind {
            Kind::Node { mark_px } => ALCANCE_NODO.max(mark_px),
            Kind::Run {
                radius_px_at_1_m,
                inverse_depth: [ia, ib],
            } => ALCANCE_TRAMO + pipe_radius_px(radius_px_at_1_m, ia.max(ib)),
        }
    }

    /// Distance from the click to the axis, if within reach: a run's reach starts at the edge of
    /// its pipe where the click is nearest.
    fn distance(&self, at: [f32; 2]) -> Option<f32> {
        let (d, t) = nearest_on_segment(at, self.a, self.b);
        let reach = match self.kind {
            Kind::Node { .. } => self.reach(),
            Kind::Run {
                radius_px_at_1_m,
                inverse_depth: [ia, ib],
            } => ALCANCE_TRAMO + pipe_radius_px(radius_px_at_1_m, ia + (ib - ia) * t),
        };
        (d < reach).then_some(d)
    }
}

/// Distancia de `p` al segmento `a`–`b`, en pantalla.
pub fn distancia_a_segmento(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    nearest_on_segment(p, a, b).0
}

/// Distance from `p` to the segment `a`–`b` and where along it (0 at `a`, 1 at `b`) the nearest
/// point is.
fn nearest_on_segment(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> (f32, f32) {
    let ab = [b[0] - a[0], b[1] - a[1]];
    let len2 = ab[0] * ab[0] + ab[1] * ab[1];
    if len2 <= 1e-6 {
        return (((p[0] - a[0]).powi(2) + (p[1] - a[1]).powi(2)).sqrt(), 0.0);
    }
    let t = (((p[0] - a[0]) * ab[0] + (p[1] - a[1]) * ab[1]) / len2).clamp(0.0, 1.0);
    let q = [a[0] + ab[0] * t, a[1] + ab[1] * t];
    (((p[0] - q[0]).powi(2) + (p[1] - q[1]).powi(2)).sqrt(), t)
}

/// How many points a pipe is drawn around its axis where `1 / depth` is `inverse_depth`, as the
/// painter sizes it (`view::pipe_px`, never nearer than 1 m). On screen `1 / depth` changes
/// linearly along a projected segment, so it is interpolated, not the radius.
fn pipe_radius_px(radius_px_at_1_m: f32, inverse_depth: f32) -> f32 {
    radius_px_at_1_m * inverse_depth.min(1.0)
}

/// `1 / depth` of a segment's end as it lands on screen: one behind the near plane is cut there.
fn inverse_depth(pr: &Proyector, q: [f64; 3]) -> f32 {
    let depth = pr.depth(q);
    let kept = if depth <= NEAR_CUT_M {
        NEAR_KEPT_M
    } else {
        depth
    };
    (1.0 / kept) as f32
}

/// Half the outer diameter the painter draws `l` with; 0 for a link drawn as a line.
fn drawn_radius_m(l: &Link) -> f64 {
    let d = l.diametro_exterior_m();
    if l.drawn_as_line() || !d.is_finite() || d <= 0.0 {
        0.0
    } else {
        d * 0.5
    }
}

/// A local segment on screen, cut at the near plane as the painter cuts a pipe drawn as a line;
/// `None` when all of it is behind the camera or it does not land on finite points.
fn on_screen(pr: &Proyector, a: [f64; 3], b: [f64; 3]) -> Option<([f32; 2], [f32; 2])> {
    let (sa, sb) = pr.segmento(a, b, pr.depth(a), pr.depth(b))?;
    sa.iter()
        .chain(&sb)
        .all(|v| v.is_finite())
        .then_some((sa, sb))
}

/// A node's drawn mark on screen: the run from its rim to its invert and how wide its piece is
/// drawn there (as `view::nodo_en_pantalla` measures it), never less than a far node's diamond.
fn node_mark(
    n: &Node,
    pr: &Proyector,
    local: &impl Fn(P3) -> [f64; 3],
) -> Option<([f32; 2], [f32; 2], f32)> {
    let top = local(P3::new(n.pos.x, n.pos.y, n.z_rim));
    let invert = local(P3::new(n.pos.x, n.pos.y, n.z_invert));
    let bottom = if invert[2].is_finite() { invert } else { top };
    let (a, b) = on_screen(pr, top, bottom)?;
    let radius_m = n.drawing_diameter_m() * 0.5;
    let mark_px = [top, bottom]
        .iter()
        .filter_map(|c| {
            let centre = pr.project(*c)?;
            let edge = pr.project([c[0] + radius_m, c[1], c[2]])?;
            Some((centre[0] - edge[0]).hypot(centre[1] - edge[1]))
        })
        .fold(FAR_NODE_PX, f32::max);
    Some((a, b, mark_px))
}

/// The candidates in the linear walk's order (live nodes, then the drawn segments of live links
/// with at least two vertices) and the code of each object that has one.
fn candidates(p: &Project, cam: &Camera) -> (Vec<String>, Vec<Candidate>) {
    let o = p.origin;
    let (zr, k) = (cam.target[2], cam.z_scale);
    // UTM to local with the painter's vertical exaggeration (`view::Contexto::local`).
    let local = |q: P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
    let pr = cam.proyector();
    let mut codes = Vec::new();
    let mut out = Vec::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some((a, b, mark_px)) = node_mark(n, &pr, &local) {
            out.push(Candidate {
                object: codes.len() as u32,
                a,
                b,
                kind: Kind::Node { mark_px },
            });
            codes.push(n.code.clone());
        }
    }
    // Without the baked pieces' anchors: the run ends at the fallback piece's wall, a few
    // centimetres from where a baked anchor ends it.
    let anchors = NodeAnchors::default();
    let mut axis = Vec::new();
    for l in p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2) {
        drawn_axis(p, l, &anchors, &mut axis);
        let object = codes.len() as u32;
        let before = out.len();
        let radius_px_at_1_m = (drawn_radius_m(l) * pr.focal()) as f32;
        for w in axis.windows(2) {
            let (wa, wb) = (local(w[0]), local(w[1]));
            if let Some((a, b)) = on_screen(&pr, wa, wb) {
                out.push(Candidate {
                    object,
                    a,
                    b,
                    kind: Kind::Run {
                        radius_px_at_1_m,
                        inverse_depth: [inverse_depth(&pr, wa), inverse_depth(&pr, wb)],
                    },
                });
            }
        }
        if out.len() > before {
            codes.push(l.code.clone());
        }
    }
    (codes, out)
}

/// Keeps `c` in `slot` if it is strictly nearer than what the slot holds.
fn keep_nearer<'a>(slot: &mut Option<(f32, &'a Candidate)>, d: f32, c: &'a Candidate) {
    if slot.is_none_or(|(best, _)| d < best) {
        *slot = Some((d, c));
    }
}

/// What a click at `at` picks among `list`: the nearest node whose drawn mark it falls on; else
/// the nearest run; else the nearest node within reach. Ties go to the first in `list`.
fn choose<'a>(list: impl Iterator<Item = &'a Candidate>, at: [f32; 2]) -> Option<&'a Candidate> {
    let (mut on_mark, mut run, mut near_node) = (None, None, None);
    for c in list {
        let Some(d) = c.distance(at) else {
            continue;
        };
        match c.kind {
            Kind::Run { .. } => keep_nearer(&mut run, d, c),
            Kind::Node { mark_px } => {
                if d <= mark_px {
                    keep_nearer(&mut on_mark, d, c);
                }
                keep_nearer(&mut near_node, d, c);
            }
        }
    }
    on_mark.or(run).or(near_node).map(|(_, c)| c)
}

/// Rejilla de selección de una cámara. Se construye una vez por cámara (y por proyecto) y se
/// consulta en cada clic.
#[derive(Clone, Debug)]
pub struct RejillaSeleccion {
    codes: Vec<String>,
    candidatos: Vec<Candidate>,
    /// Esquina superior izquierda de la rejilla en puntos (el viewport menos el alcance).
    x0: f32,
    y0: f32,
    cols: usize,
    filas: usize,
    /// Índices de candidato por celda, en orden creciente (el del recorrido lineal).
    celdas: Vec<Vec<u32>>,
}

impl RejillaSeleccion {
    /// Proyecta la red con `cam` y reparte los candidatos en celdas. Lo que no alcanza el
    /// viewport no entra: un clic dentro del lienzo nunca lo elegiría.
    pub fn nueva(p: &Project, cam: &Camera) -> RejillaSeleccion {
        let (codes, candidatos) = candidates(p, cam);
        let m = ALCANCE_NODO.max(ALCANCE_TRAMO);
        let (x0, y0) = (-m, -m);
        let cols = (((cam.viewport[0] + 2.0 * m) / CELDA).ceil() as usize).max(1);
        let filas = (((cam.viewport[1] + 2.0 * m) / CELDA).ceil() as usize).max(1);
        let mut celdas = vec![Vec::new(); cols * filas];
        // Rango de celdas que toca un intervalo, recortado a la rejilla.
        let rango = |lo: f32, hi: f32, o: f32, n: usize| -> Option<(usize, usize)> {
            if !(lo.is_finite() && hi.is_finite()) {
                return None;
            }
            let a = ((lo - o) / CELDA).floor().max(0.0);
            let b = ((hi - o) / CELDA).floor().min(n as f32 - 1.0);
            (a <= b).then_some((a as usize, b as usize))
        };
        // Media diagonal de la celda: un punto de la celda está a lo sumo a eso del centro.
        let media = CELDA * std::f32::consts::FRAC_1_SQRT_2;
        for (i, c) in candidatos.iter().enumerate() {
            let (a, b, r) = (c.a, c.b, c.reach());
            let (Some((c0, c1)), Some((f0, f1))) = (
                rango(a[0].min(b[0]) - r, a[0].max(b[0]) + r, x0, cols),
                rango(a[1].min(b[1]) - r, a[1].max(b[1]) + r, y0, filas),
            ) else {
                continue;
            };
            for f in f0..=f1 {
                for col in c0..=c1 {
                    // Un segmento largo en diagonal no llena su caja: solo las celdas que roza.
                    let centro = [
                        x0 + (col as f32 + 0.5) * CELDA,
                        y0 + (f as f32 + 0.5) * CELDA,
                    ];
                    if distancia_a_segmento(centro, a, b) > r + media {
                        continue;
                    }
                    celdas[f * cols + col].push(i as u32);
                }
            }
        }
        RejillaSeleccion {
            codes,
            candidatos,
            x0,
            y0,
            cols,
            filas,
            celdas,
        }
    }

    /// Índices de los candidatos de la celda de `at` (vacío fuera de la rejilla).
    fn celda(&self, at: [f32; 2]) -> &[u32] {
        let i = ((at[0] - self.x0) / CELDA).floor();
        let j = ((at[1] - self.y0) / CELDA).floor();
        if !(i.is_finite() && j.is_finite()) || i < 0.0 || j < 0.0 {
            return &[];
        }
        let (i, j) = (i as usize, j as usize);
        if i >= self.cols || j >= self.filas {
            return &[];
        }
        &self.celdas[j * self.cols + i]
    }

    /// Cuántos candidatos (nodos y segmentos de tramo) mira un clic en `at` (para las pruebas y
    /// el banco).
    pub fn examinados(&self, at: [f32; 2]) -> usize {
        self.celda(at).len()
    }

    /// Candidatos de la rejilla: los nodos y los segmentos de tramo que se proyectan.
    pub fn len(&self) -> usize {
        self.candidatos.len()
    }

    pub fn is_empty(&self) -> bool {
        self.candidatos.is_empty()
    }

    /// Código del objeto que elige un clic en `at`, si alguno está a su alcance.
    pub fn elegir(&self, at: [f32; 2]) -> Option<&str> {
        choose(
            self.celda(at).iter().map(|&i| &self.candidatos[i as usize]),
            at,
        )
        .map(|c| self.codes[c.object as usize].as_str())
    }
}

/// Selección recorriendo toda la red: la referencia de las pruebas, con la misma regla.
pub fn elegir_lineal(p: &Project, cam: &Camera, at: [f32; 2]) -> Option<String> {
    let (codes, lista) = candidates(p, cam);
    choose(lista.iter(), at).map(|c| codes[c.object as usize].clone())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn camara(p: &Project, distancia: Option<f64>) -> Camera {
        // With the app's exaggeration (VR-02): the grid and the walk raise heights alike.
        let mut c = Camera {
            viewport: [900.0, 600.0],
            z_scale: 2.0,
            ..Camera::default()
        };
        c.fit(p);
        if let Some(d) = distancia {
            c.distance = d;
        }
        c
    }

    /// Mismo resultado que el recorrido lineal en una malla de clics que cubre el lienzo, con la
    /// red encuadrada y de cerca.
    #[test]
    fn la_rejilla_elige_lo_mismo_que_el_recorrido_lineal() {
        for p in [
            crate::demo::project().unwrap(),
            crate::demo_city::ciudad().unwrap(),
        ] {
            for distancia in [None, Some(80.0)] {
                let cam = camara(&p, distancia);
                let rejilla = RejillaSeleccion::nueva(&p, &cam);
                assert!(!rejilla.is_empty());
                let mut aciertos = 0;
                let mut y = -10.0;
                while y < 610.0 {
                    let mut x = -10.0;
                    while x < 910.0 {
                        let lineal = elegir_lineal(&p, &cam, [x, y]);
                        assert_eq!(
                            rejilla.elegir([x, y]).map(str::to_string),
                            lineal,
                            "clic en ({x}, {y})"
                        );
                        aciertos += lineal.is_some() as usize;
                        x += 7.0;
                    }
                    y += 7.0;
                }
                assert!(aciertos > 50, "pocos clics sobre objetos: {aciertos}");
            }
        }
    }

    #[test]
    fn fuera_del_lienzo_no_elige_nada() {
        let p = crate::demo::project().unwrap();
        let cam = camara(&p, None);
        let rejilla = RejillaSeleccion::nueva(&p, &cam);
        assert_eq!(rejilla.elegir([-500.0, 300.0]), None);
        assert_eq!(rejilla.elegir([f32::NAN, 0.0]), None);
    }
}
