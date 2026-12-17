//! Selección por clic con rejilla en pantalla (F14-07), medida contra lo que se dibuja (VR-02).
//!
//! A click is measured against what the painter draws, with the painter's own measures
//! ([`crate::view`], [`crate::screen`]): every segment of a link's drawn axis
//! (`pipe_layout::drawn_axis`), raised by the camera's vertical exaggeration and cut at the near
//! plane as the painter cuts it, so a link counts though one end is behind the camera; and each
//! node's mark, the run from its rim to its invert as wide as its piece on screen (never thinner
//! than a far node's diamond). Reach stays in screen points: 14 pt from the edge of the drawn pipe
//! (its radius on screen plus 14 pt), 18 pt to a node (or its mark, if wider). A node beats a link
//! when the click falls on its drawn piece; a far node is drawn as a symbol, not its piece, and
//! its symbol yields to a run nearer to the click (B2 of Vista de cerca's review); off both, the
//! nearest run wins, and without one the nearest node in reach.
//!
//! The grid projects the network once per camera and files each candidate in the cells within
//! its reach; a link whose box cannot reach the view is left out before its drawn axis is made.
//! A click looks only at its cell. It picks exactly what the linear walk [`elegir_lineal`] picks
//! without leaving anything out (test `la_rejilla_elige_lo_mismo_que_el_recorrido_lineal`): same
//! candidates, same distances and, at equal distance, the first in the walk's order (nodes, then
//! links, in project order).

use crate::geom::P3;
use crate::model::{Link, Node, Project};
use crate::pipe_layout::{NodeAnchors, drawn_axis};
use crate::screen::{NEAR_CUT_M, NEAR_KEPT_M};
use crate::view::{
    Camera, FAR_NODE_PX, Proyector, SYMBOL_BELOW_PX, exaggerated_local, node_radius_px,
    nodo_en_pantalla, pipe_px,
};

/// Alcance de un nodo en puntos: más lejos del clic no se elige.
pub const ALCANCE_NODO: f32 = 18.0;
/// Alcance de un tramo en puntos (distancia a cada segmento de su recorrido dibujado).
pub const ALCANCE_TRAMO: f32 = 14.0;
/// Lado de la celda en puntos.
const CELDA: f32 = 32.0;

#[derive(Clone, Copy, Debug)]
enum Kind {
    /// A node whose piece is drawn `mark_px` points around the run from its rim to its invert;
    /// `symbol` when the painter draws it far off as a symbol instead of its piece.
    Node { mark_px: f32, symbol: bool },
    /// One segment of a link's drawn run, its pipe `diameter_m` across (0 for a line): `1 /
    /// depth` at each end (`a`, `b`) gives its drawn radius along the segment.
    Run {
        diameter_m: f32,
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
    fn reach(&self, focal: f64) -> f32 {
        match self.kind {
            Kind::Node { mark_px, .. } => ALCANCE_NODO.max(mark_px),
            Kind::Run {
                diameter_m,
                inverse_depth: [ia, ib],
            } => ALCANCE_TRAMO + drawn_radius_px(diameter_m, ia.max(ib), focal),
        }
    }

    /// Distance from the click to the axis, if within reach: a run's reach starts at the edge of
    /// its pipe where the click is nearest.
    fn distance(&self, at: [f32; 2], focal: f64) -> Option<f32> {
        let (d, t) = nearest_on_segment(at, self.a, self.b);
        let reach = match self.kind {
            Kind::Node { .. } => self.reach(focal),
            Kind::Run {
                diameter_m,
                inverse_depth: [ia, ib],
            } => ALCANCE_TRAMO + drawn_radius_px(diameter_m, ia + (ib - ia) * t, focal),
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

/// How many points the painter draws a pipe `diameter_m` across around its axis where `1 /
/// depth` is `inverse_depth` ([`pipe_px`]). On screen `1 / depth` changes linearly along a
/// projected segment, so it is interpolated, not the radius.
fn drawn_radius_px(diameter_m: f32, inverse_depth: f32, focal: f64) -> f32 {
    pipe_px(diameter_m as f64, 1.0 / inverse_depth, focal)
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

/// The outer diameter the painter draws `l` with; 0 for a link drawn as a line.
fn drawn_diameter_m(l: &Link) -> f64 {
    let d = l.diametro_exterior_m();
    if l.drawn_as_line() || !d.is_finite() || d <= 0.0 {
        0.0
    } else {
        d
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
/// drawn there (as the painter measures it), never less than a far node's diamond; and whether
/// the painter draws it as a symbol.
fn node_mark(
    n: &Node,
    pr: &Proyector,
    local: &impl Fn(P3) -> [f64; 3],
) -> Option<([f32; 2], [f32; 2], Kind)> {
    let (top, top_radius, _) = nodo_en_pantalla(n, pr, local);
    let invert = local(P3::new(n.pos.x, n.pos.y, n.z_invert));
    let (bottom, bottom_radius) = if invert[2].is_finite() {
        (invert, node_radius_px(n, n.z_invert, pr, local))
    } else {
        (top, top_radius)
    };
    let (a, b) = on_screen(pr, top, bottom)?;
    let mark_px = top_radius.max(bottom_radius).max(FAR_NODE_PX);
    Some((
        a,
        b,
        Kind::Node {
            mark_px,
            symbol: top_radius < SYMBOL_BELOW_PX,
        },
    ))
}

/// Whether the drawn run of `l` may land in view: its path's box, widened by its pipe and by
/// what its drawn axis may rise, raised by the exaggeration. Cheap, and never false for a link
/// a click in the canvas could pick.
fn may_be_seen(l: &Link, pr: &Proyector, local: &impl Fn(P3) -> [f64; 3], diameter_m: f64) -> bool {
    let (mut lo, mut hi) = ([f64::INFINITY; 3], [f64::NEG_INFINITY; 3]);
    // The axis may stand a bore above the declared path (D27); a metre more covers the walls.
    let margin = 2.0 * diameter_m.max(l.diametro_exterior_m().max(0.0)) + 1.0;
    for q in &l.path {
        for z in [q.z - margin, q.z + margin] {
            let c = local(P3::new(q.x, q.y, z));
            for k in 0..3 {
                lo[k] = lo[k].min(c[k] - if k < 2 { margin } else { 0.0 });
                hi[k] = hi[k].max(c[k] + if k < 2 { margin } else { 0.0 });
            }
        }
    }
    // A path without finite vertices is measured as before: the box tells nothing.
    if !(lo.iter().chain(&hi).all(|v| v.is_finite())) {
        return true;
    }
    pr.may_see_box(lo, hi, ALCANCE_NODO.max(ALCANCE_TRAMO) + 1.0)
}

/// The candidates of a camera and what it took to find them.
struct Candidates {
    /// The code of each object that has a candidate.
    codes: Vec<String>,
    /// In the linear walk's order: live nodes, then the drawn segments of live links with at
    /// least two vertices.
    list: Vec<Candidate>,
    /// Links whose drawn axis was made (the others were out of view).
    measured_links: usize,
}

/// The candidates of `cam`; with `cull`, links whose box cannot reach the view are left out
/// before their drawn axis is made.
fn candidates(p: &Project, cam: &Camera, cull: bool) -> Candidates {
    let (zr, k) = (cam.target[2], cam.z_scale);
    let local = |q: P3| exaggerated_local(p.origin, zr, k, q);
    let pr = cam.proyector();
    let mut codes = Vec::new();
    let mut list = Vec::new();
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some((a, b, kind)) = node_mark(n, &pr, &local) {
            list.push(Candidate {
                object: codes.len() as u32,
                a,
                b,
                kind,
            });
            codes.push(n.code.clone());
        }
    }
    // Without the baked pieces' anchors: the run ends at the fallback piece's wall, a few
    // centimetres from where a baked anchor ends it.
    let anchors = NodeAnchors::default();
    let mut axis = Vec::new();
    let mut measured_links = 0;
    for l in p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2) {
        let diameter_m = drawn_diameter_m(l);
        if cull && !may_be_seen(l, &pr, &local, diameter_m) {
            continue;
        }
        measured_links += 1;
        drawn_axis(p, l, &anchors, &mut axis);
        let object = codes.len() as u32;
        let before = list.len();
        for w in axis.windows(2) {
            let (wa, wb) = (local(w[0]), local(w[1]));
            if let Some((a, b)) = on_screen(&pr, wa, wb) {
                list.push(Candidate {
                    object,
                    a,
                    b,
                    kind: Kind::Run {
                        diameter_m: diameter_m as f32,
                        inverse_depth: [inverse_depth(&pr, wa), inverse_depth(&pr, wb)],
                    },
                });
            }
        }
        if list.len() > before {
            codes.push(l.code.clone());
        }
    }
    Candidates {
        codes,
        list,
        measured_links,
    }
}

/// Keeps `c` in `slot` if it is strictly nearer than what the slot holds.
fn keep_nearer<'a>(slot: &mut Option<(f32, &'a Candidate)>, d: f32, c: &'a Candidate) {
    if slot.is_none_or(|(best, _)| d < best) {
        *slot = Some((d, c));
    }
}

/// What a click at `at` picks among `list`: the nearest node whose drawn piece it falls on; else
/// the nearest of the runs and the far nodes' symbols it falls on, a symbol only if no run is
/// nearer; else the nearest node within reach. Ties go to the first in `list`.
fn choose<'a>(
    list: impl Iterator<Item = &'a Candidate>,
    at: [f32; 2],
    focal: f64,
) -> Option<&'a Candidate> {
    let (mut on_piece, mut on_symbol, mut run, mut near_node) = (None, None, None, None);
    for c in list {
        let Some(d) = c.distance(at, focal) else {
            continue;
        };
        match c.kind {
            Kind::Run { .. } => keep_nearer(&mut run, d, c),
            Kind::Node { mark_px, symbol } => {
                if d <= mark_px {
                    keep_nearer(
                        if symbol {
                            &mut on_symbol
                        } else {
                            &mut on_piece
                        },
                        d,
                        c,
                    );
                }
                keep_nearer(&mut near_node, d, c);
            }
        }
    }
    let symbol_or_run = match (on_symbol, run) {
        (Some((ds, s)), Some((dr, r))) => Some(if dr < ds { (dr, r) } else { (ds, s) }),
        (symbol, run) => symbol.or(run),
    };
    on_piece.or(symbol_or_run).or(near_node).map(|(_, c)| c)
}

/// Rejilla de selección de una cámara. Se construye una vez por cámara (y por proyecto) y se
/// consulta en cada clic.
#[derive(Clone, Debug)]
pub struct RejillaSeleccion {
    codes: Vec<String>,
    candidatos: Vec<Candidate>,
    /// La focal de la cámara, que da el radio dibujado de cada tubo.
    focal: f64,
    /// Tramos cuyo eje dibujado se proyectó: los demás no alcanzan la vista.
    measured_links: usize,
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
        let Candidates {
            codes,
            list: candidatos,
            measured_links,
        } = candidates(p, cam, true);
        let focal = cam.proyector().focal();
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
            let (a, b, r) = (c.a, c.b, c.reach(focal));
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
            focal,
            measured_links,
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

    /// Cuántos tramos se midieron por su eje dibujado al armar la rejilla: los que no alcanzan
    /// la vista se descartan antes (para las pruebas y el banco).
    pub fn tramos_medidos(&self) -> usize {
        self.measured_links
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
            self.focal,
        )
        .map(|c| self.codes[c.object as usize].as_str())
    }
}

/// Selección recorriendo toda la red, sin descartar nada antes: la referencia de las pruebas,
/// con la misma regla.
pub fn elegir_lineal(p: &Project, cam: &Camera, at: [f32; 2]) -> Option<String> {
    let all = candidates(p, cam, false);
    choose(all.list.iter(), at, cam.proyector().focal())
        .map(|c| all.codes[c.object as usize].clone())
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

    /// A node and a run crossing by it, a click 0.8 pt off the node's centre and 0.2 pt off the
    /// run's axis; `symbol` says whether the node is drawn as its far symbol.
    fn node_by_a_run(symbol: bool) -> [Candidate; 2] {
        [
            Candidate {
                object: 0,
                a: [100.0, 100.0],
                b: [100.0, 100.0],
                kind: Kind::Node {
                    mark_px: FAR_NODE_PX,
                    symbol,
                },
            },
            Candidate {
                object: 1,
                a: [80.0, 101.0],
                b: [120.0, 101.0],
                kind: Kind::Run {
                    diameter_m: 0.2,
                    inverse_depth: [0.0003, 0.0003],
                },
            },
        ]
    }

    /// B2 of Vista de cerca's review (CA-09): a far node's symbol, drawn instead of its piece,
    /// yields to a run nearer to the click; on the symbol itself the node is picked, and a node
    /// drawn with its piece beats the run it covers.
    #[test]
    fn b2_a_far_node_s_symbol_yields_to_the_run_under_the_click() {
        let focal = 1000.0;
        let pick =
            |list: &[Candidate], at: [f32; 2]| choose(list.iter(), at, focal).map(|c| c.object);
        let far = node_by_a_run(true);
        assert_eq!(
            pick(&far, [100.0, 100.8]),
            Some(1),
            "the run under the click"
        );
        assert_eq!(
            pick(&far, [100.0, 100.0]),
            Some(0),
            "the click on the symbol"
        );
        assert_eq!(
            pick(&far, [100.0, 100.5]),
            Some(0),
            "as near: the node, first in the walk"
        );
        let drawn = node_by_a_run(false);
        assert_eq!(
            pick(&drawn, [100.0, 100.8]),
            Some(0),
            "the click on the drawn piece"
        );
    }
}
