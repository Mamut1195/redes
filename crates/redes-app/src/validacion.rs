//! Panel «Validación» (F13-01): el botón **Validar** corre `redes_core::validar` con los umbrales
//! del proyecto (o los de referencia) y lista los hallazgos; un clic en uno selecciona el objeto
//! y lleva la cámara a su ubicación. Es lo mismo que `redes validar` en la CLI.

use redes_core::api::escena::Camera;
use redes_core::api::validar::{Hallazgo, Informe, Severidad};
use redes_core::api::{self, P2, P3, Project, closest_on_segment};
use rune::tok::type_;
use rune::{El, col, el, row, text};

use crate::State;
use crate::look::pal;

/// Cuántos hallazgos se listan como mucho (el resto se ve con la CLI).
const MAX_LISTA: usize = 60;

/// The chosen finding as the view marks it: where, and what the report says of it.
#[derive(Clone, Debug, PartialEq)]
pub struct Marker {
    pub at: P3,
    pub message: String,
}

/// Resultado de la última validación.
#[derive(Default)]
pub struct Panel {
    pub informe: Option<Informe>,
    /// Where the chosen finding is, in UTM with its height: the view rings it, so a reviewer sees
    /// the spot the message speaks of even when it lies under the ground or inside a piece.
    pub marker: Option<Marker>,
    /// The finding the reviewer went to: the list shows it first, so the panel speaks of the
    /// spot the view rings instead of the first failures of the report.
    pub chosen: Option<usize>,
    /// How many times it ran: the network tree marks the failing objects of the last run.
    pub runs: u64,
}

impl State {
    /// Valida el proyecto tal como está ahora.
    pub fn validar(&mut self) {
        let reglas = self.project.reglas_validacion.clone().unwrap_or_default();
        let informe = api::validar::validar(&self.project, &reglas, None);
        self.aviso = Some(format!(
            "Validación: {} incumplen, {} no evaluables",
            informe.incumplen(),
            informe.no_evaluables()
        ));
        self.validacion.informe = Some(informe);
        self.validacion.runs += 1;
        self.validacion.marker = None;
        self.validacion.chosen = None;
    }

    /// Selecciona el objeto principal del hallazgo `i` y centra la cámara en su ubicación.
    pub fn ir_a_hallazgo(&mut self, i: usize) {
        let Some(h) = self
            .validacion
            .informe
            .as_ref()
            .and_then(|inf| inf.hallazgos.get(i))
            .cloned()
        else {
            return;
        };
        let Some(code) = h.objetos.first().cloned() else {
            return;
        };
        let p = &self.project;
        let at = finding_point(p, &h);
        if let Some(at) = at {
            self.cam.distance = framing_distance(p, &h.objetos);
            self.cam.elevation = 35.0;
            let local = [at.x - p.origin.x, at.y - p.origin.y, at.z];
            self.look_at_in_the_clear(local);
            self.fitted = true;
        }
        self.validacion.marker = at.map(|at| Marker {
            at,
            message: h.mensaje.clone(),
        });
        self.validacion.chosen = Some(i);
        self.sel = Some(code);
        self.opts.foco = None;
        // A finding often lies on a buried pipe, which the ground hid under the ring (F18-16e).
        self.open_the_ground_around_the_selection();
        self.rebuild();
    }

    /// Points the camera at `local` (origin subtracted) with it in the middle of the part of the
    /// view no panel covers (F18-16b): at the middle of the view, the glass bar hid the ring.
    pub(crate) fn look_at_in_the_clear(&mut self, local: [f64; 3]) {
        self.cam.target = local;
        self.cam.viewport = self.viewport;
        let clear = crate::view_room::clear_area(self.viewport);
        let want = [clear[0] + clear[2] * 0.5, clear[1] + clear[3] * 0.5];
        // The vertical exaggeration scales heights about the target's, which a move shifts too:
        // Newton steps on the move settle the point where the ring draws it.
        let drawn = |cam: &Camera| {
            let zr = cam.target[2];
            cam.project([local[0], local[1], (local[2] - zr) * cam.z_scale + zr])
        };
        let moved = |cam: &Camera, d: [f32; 2]| {
            let mut c = cam.clone();
            c.pan(d[0], d[1]);
            c
        };
        for _ in 0..4 {
            let base = self.cam.clone();
            let (Some(at), Some(ax), Some(ay)) = (
                drawn(&base),
                drawn(&moved(&base, [1.0, 0.0])),
                drawn(&moved(&base, [0.0, 1.0])),
            ) else {
                break;
            };
            let miss = [want[0] - at[0], want[1] - at[1]];
            let (j00, j01, j10, j11) = (ax[0] - at[0], ay[0] - at[0], ax[1] - at[1], ay[1] - at[1]);
            let det = j00 * j11 - j01 * j10;
            if det.abs() < 1e-6 {
                break;
            }
            let step = [
                (j11 * miss[0] - j01 * miss[1]) / det,
                (j00 * miss[1] - j10 * miss[0]) / det,
            ];
            self.cam = moved(&base, step);
        }
    }
}

/// Where a finding is, with a height to draw it at: its location (or its first object's place)
/// at the height of the object there. The height is drawing geometry, not a datum of the report.
fn finding_point(p: &Project, h: &Hallazgo) -> Option<P3> {
    let located = h.ubicacion.map(|u| P2::new(u[0], u[1]));
    let height_near = |at: P2| {
        h.objetos.iter().find_map(|c| {
            if let Some(n) = p.node_by_code(c) {
                return Some(node_height(p, n));
            }
            let l = p.link_by_code(c)?;
            l.path
                .windows(2)
                .map(|w| {
                    let (q, t) = closest_on_segment(at, w[0].p2(), w[1].p2());
                    (q.dist(at), w[0].z + (w[1].z - w[0].z) * t)
                })
                .min_by(|a, b| a.0.total_cmp(&b.0))
                .map(|(_, z)| z)
        })
    };
    let first_place = h.objetos.first().and_then(|c| {
        p.node_by_code(c)
            .map(|n| n.pos)
            .or_else(|| p.link_by_code(c)?.path.first().map(|q| q.p2()))
    });
    let at = located.or(first_place)?;
    Some(P3::new(at.x, at.y, height_near(at)?))
}

/// Where a node's piece is: at the end of the pipe nearest to it (a valve or a fitting sits on
/// its pipes, below the cover height the plan gives), else at its invert.
fn node_height(p: &Project, n: &redes_core::api::Node) -> f64 {
    p.tramos_de(n.id)
        .flat_map(|l| [l.path.first(), l.path.last()])
        .flatten()
        .min_by(|a, b| a.p2().dist(n.pos).total_cmp(&b.p2().dist(n.pos)))
        .map_or(n.z_invert, |q| q.z)
}
/// Screen point of a place in UTM, with the same vertical exaggeration the scene uses.
pub(crate) fn on_screen(p: &Project, cam: &Camera, at: P3) -> Option<[f32; 2]> {
    let zr = cam.target[2];
    cam.project([
        at.x - p.origin.x,
        at.y - p.origin.y,
        (at.z - zr) * cam.z_scale + zr,
    ])
}

/// Diameter of the ring around the chosen finding, in points: wide enough to read around a
/// piece seen up close, small enough not to hide its neighbours.
pub const MARKER_PX: f32 = 46.0;

/// Where the chosen finding's ring is on the canvas, in points, when it is drawn: in the part no
/// panel covers.
pub fn marker_centre(s: &State) -> Option<[f32; 2]> {
    let marker = s.validacion.marker.as_ref()?;
    let xy = on_screen(&s.project, &s.cam, marker.at)?;
    crate::view_room::is_clear(xy, crate::view_room::clear_area(s.viewport)).then_some(xy)
}

/// A label box at `origin` of `size` moved sideways off the ring at `centre` (F18-16d: the
/// label of the ringed object was drawn across the ring): to the ring's right, or to its left
/// when the right side has no room in `clear`.
pub fn off_the_ring(
    origin: [f32; 2],
    size: [f32; 2],
    centre: [f32; 2],
    clear: [f32; 4],
) -> [f32; 2] {
    let r = MARKER_PX * 0.5 + 4.0;
    let crosses = origin[0] < centre[0] + r
        && origin[0] + size[0] > centre[0] - r
        && origin[1] < centre[1] + r
        && origin[1] + size[1] > centre[1] - r;
    if !crosses {
        return origin;
    }
    let right = centre[0] + r;
    let x = if right + size[0] <= clear[0] + clear[2] {
        right
    } else {
        centre[0] - r - size[0]
    };
    [x, origin[1]]
}

/// The ring around the chosen finding, laid over the view (CPU painter and 3D pass alike), so it
/// shows through the ground and through the piece it points at. What the finding says is in the
/// inspector's card (F18-17), not over the view where it hid the network; nothing under a panel.
pub fn marker(s: &State) -> Vec<El> {
    let Some([x, y]) = marker_centre(s) else {
        return Vec::new();
    };
    let ring = |key: &'static str, size: f32, width: f32, colour: rune::Color| {
        el().key(key)
            .absolute(x - size * 0.5, y - size * 0.5)
            .size(size, size)
            .radius(size * 0.5)
            .border(width, colour)
    };
    // A dark ring under the magenta one keeps it legible over light ground and pale pieces.
    let outline = ring("marca-hallazgo-borde", MARKER_PX + 4.0, 5.0, DARK);
    let mark = ring("marca-hallazgo", MARKER_PX, 3.0, MARKER_COLOR);
    vec![outline, mark]
}

const DARK: rune::Color = rune::Color {
    r: 0.04,
    g: 0.045,
    b: 0.055,
    a: 0.86,
};
/// Magenta: no piece, pipe, terrain or network colour of the view uses it.
const MARKER_COLOR: rune::Color = rune::Color {
    r: 1.0,
    g: 0.16,
    b: 0.78,
    a: 1.0,
};

/// Camera distance that shows the finding's objects whole: a tight curve of a few metres is seen
/// up close, a long link from afar.
fn framing_distance(p: &redes_core::api::Project, codes: &[String]) -> f64 {
    let points = codes.iter().flat_map(|c| {
        let node = p.node_by_code(c).map(|n| n.pos);
        let path = p
            .link_by_code(c)
            .map(|l| l.path.iter().map(|q| q.p2()).collect::<Vec<_>>())
            .unwrap_or_default();
        node.into_iter().chain(path)
    });
    let (mut lo, mut hi) = ([f64::INFINITY; 2], [f64::NEG_INFINITY; 2]);
    for q in points {
        lo = [lo[0].min(q.x), lo[1].min(q.y)];
        hi = [hi[0].max(q.x), hi[1].max(q.y)];
    }
    let extent = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    if extent.is_finite() {
        (extent * 3.0).clamp(MIN_FRAMING_M, MAX_FRAMING_M)
    } else {
        MAX_FRAMING_M
    }
}

const MIN_FRAMING_M: f64 = 8.0;
const MAX_FRAMING_M: f64 = 40.0;

/// Where a `--scene validar` capture looks at its finding from.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub enum ShotView {
    /// From the south-east and above, as the list's click does.
    #[default]
    Oblique,
    /// From above: overlaps, crossings and bends in plan.
    Plan,
    /// From the side of the pipe, level with it: a change of slope.
    Profile,
}

/// The finding a `--scene validar` capture shows and how: `--objeto <código>` and `--regla
/// <regla>` choose it (the first failure that matches both), `--vista oblicua|planta|perfil` the
/// camera, `--distancia <m>` how far it stands.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Shot {
    pub object: Option<String>,
    pub rule: Option<String>,
    pub view: ShotView,
    pub distance_m: Option<f64>,
    /// `--azimut <grados>`: where the camera stands around the finding, over the view's own,
    /// so the side of a piece that shows the defect faces the reviewer.
    pub azimuth_deg: Option<f32>,
    /// `--elevacion <grados>`: how high the camera looks from, over the view's own.
    pub elevation_deg: Option<f32>,
}

impl Shot {
    pub fn from_args(args: &[String]) -> Shot {
        let value = |flag: &str| {
            args.iter()
                .skip_while(|a| *a != flag)
                .nth(1)
                .filter(|v| !v.starts_with("--"))
                .cloned()
        };
        let degrees = |flag: &str| {
            args.iter()
                .skip_while(|a| *a != flag)
                .nth(1)
                .and_then(|v| v.parse::<f32>().ok())
                .filter(|v| v.is_finite())
        };
        let view = match value("--vista").as_deref() {
            Some("planta") => ShotView::Plan,
            Some("perfil") => ShotView::Profile,
            _ => ShotView::Oblique,
        };
        Shot {
            object: value("--objeto"),
            rule: value("--regla"),
            view,
            distance_m: value("--distancia")
                .and_then(|d| d.parse::<f64>().ok())
                .filter(|d| d.is_finite() && *d > 0.0),
            azimuth_deg: degrees("--azimut").filter(|a| (-360.0..=360.0).contains(a)),
            elevation_deg: degrees("--elevacion").filter(|e| (-89.0..=89.0).contains(e)),
        }
    }

    fn shows(&self, h: &Hallazgo) -> bool {
        matches!(h.severidad, Severidad::Grave | Severidad::Aviso)
            && self
                .object
                .as_deref()
                .is_none_or(|o| h.objetos.iter().any(|c| c == o))
            && self.rule.as_deref().is_none_or(|r| h.regla == r)
    }
}

/// Escena `--scene validar`: valida y va al primer incumplimiento que pide [`Shot`], a escala
/// real (sin exageración vertical), con el anillo sobre el hallazgo (para capturas `--snap`).
pub fn escena(s: &mut State, shot: &Shot) {
    s.cam.azimuth = -55.0;
    s.cam.elevation = 32.0;
    s.cam.z_scale = 1.0;
    s.fitted = true;
    s.validar();
    let chosen = s
        .validacion
        .informe
        .as_ref()
        .and_then(|inf| inf.hallazgos.iter().position(|h| shot.shows(h)));
    let Some(i) = chosen else {
        // An object without findings is still shown where it is, so the capture template works
        // for any piece (its inspector, its breakdown), not only for defects.
        if let Some(code) = shot.object.as_deref() {
            frame_object(s, code, shot);
        }
        s.rebuild();
        return;
    };
    s.ir_a_hallazgo(i);
    let (azimuth, elevation) = match shot.view {
        ShotView::Oblique => (s.cam.azimuth, s.cam.elevation),
        ShotView::Plan => (-90.0, 88.0),
        ShotView::Profile => (side_azimuth(s, i).unwrap_or(-90.0), 6.0),
    };
    s.cam.azimuth = shot.azimuth_deg.unwrap_or(azimuth);
    s.cam.elevation = shot.elevation_deg.unwrap_or(elevation);
    if let Some(d) = shot.distance_m {
        s.cam.distance = d;
    }
    let o = s.project.origin;
    let ring = s
        .validacion
        .marker
        .as_ref()
        .map(|m| [m.at.x - o.x, m.at.y - o.y, m.at.z]);
    let shown = shot.object.clone().or_else(|| finding_object(s, i));
    let piece_framed =
        shown.is_some_and(|c| s.frame_piece_in_the_clear(&c, ring.as_slice(), shot.distance_m));
    if let (false, Some(ring)) = (piece_framed, ring) {
        s.look_at_in_the_clear(ring);
    }
    s.rebuild();
}

/// The first object finding `i` speaks of.
fn finding_object(s: &State, i: usize) -> Option<String> {
    s.validacion
        .informe
        .as_ref()?
        .hallazgos
        .get(i)?
        .objetos
        .first()
        .cloned()
}

/// Selects the object named by the capture and points the camera at it: a node at the height its
/// pipes reach it, a link at the middle vertex of its path. The view and distance are the shot's.
fn frame_object(s: &mut State, code: &str, shot: &Shot) {
    let p = &s.project;
    let at = match (p.node_by_code(code), p.link_by_code(code)) {
        (Some(n), _) => P3::new(n.pos.x, n.pos.y, node_height(p, n)),
        (None, Some(l)) if !l.path.is_empty() => l.path[l.path.len() / 2],
        _ => return,
    };
    let local = [at.x - p.origin.x, at.y - p.origin.y, at.z];
    s.cam.distance = shot
        .distance_m
        .unwrap_or_else(|| framing_distance(p, &[code.to_string()]));
    let (azimuth, elevation) = match shot.view {
        ShotView::Plan => (-90.0, 88.0),
        ShotView::Profile => (-90.0, 6.0),
        ShotView::Oblique => (s.cam.azimuth, s.cam.elevation),
    };
    s.cam.azimuth = shot.azimuth_deg.unwrap_or(azimuth);
    s.cam.elevation = shot.elevation_deg.unwrap_or(elevation);
    if !s.frame_piece_in_the_clear(code, &[], shot.distance_m) {
        s.look_at_in_the_clear(local);
    }
    s.sel = Some(code.to_string());
    s.opts.foco = None;
    s.fitted = true;
}

/// Azimuth (degrees) of a camera beside the finding's pipe, square to it where the finding is.
fn side_azimuth(s: &State, finding: usize) -> Option<f32> {
    let h = s.validacion.informe.as_ref()?.hallazgos.get(finding)?;
    let at = s.validacion.marker.as_ref()?.at.p2();
    let l = h.objetos.iter().find_map(|c| s.project.link_by_code(c))?;
    let w = l.path.windows(2).min_by(|a, b| {
        let d = |w: &[P3]| closest_on_segment(at, w[0].p2(), w[1].p2()).0.dist(at);
        d(a).total_cmp(&d(b))
    })?;
    let along = (w[1].y - w[0].y).atan2(w[1].x - w[0].x).to_degrees();
    Some((along - 90.0) as f32)
}

fn glifo(s: Severidad) -> (&'static str, rune::Color) {
    match s {
        Severidad::Grave => ("✕", pal::observed()),
        Severidad::Aviso => ("▲", pal::pending()),
        Severidad::Informativo => ("i", pal::approved()),
        Severidad::NoEvaluable => ("?", pal::muted()),
    }
}

/// What the ribbon's «Validación» group shows after its «Validar» (F18-14d): the «⌄» with the
/// findings to go to and the counts on one line, so the ribbon keeps its height.
pub fn ribbon_group(s: &State, kit: &rune_kit::Kit, layer: &mut Vec<El>) -> El {
    let Some(inf) = s.validacion.informe.as_ref() else {
        return text("Sin validar")
            .key("validacion-cuenta")
            .help("Comprobaciones geométricas; umbrales del proyecto o de referencia")
            .font(type_::LABEL)
            .color(pal::muted());
    };
    let findings = crate::ribbon::drop_down(
        s,
        kit,
        layer,
        "cinta-hallazgos",
        Some("Hallazgos"),
        "Hallazgos de la validación",
        || findings_list(s),
    );
    let (inc, ne) = (inf.incumplen(), inf.no_evaluables());
    let mut counts = row()
        .key("validacion-cuenta")
        .gap(5.0)
        .items_center()
        .child(text(format!("{inc}")).font(type_::LABEL).color(if inc > 0 {
            pal::pending()
        } else {
            pal::approved()
        }))
        .child(text("incumplen").font(type_::LABEL).color(pal::muted()))
        .child(text(format!("{ne}")).font(type_::LABEL).color(pal::ink()))
        .child(text("sin dato").font(type_::LABEL).color(pal::muted()));
    let notices = inf.informativos();
    if notices > 0 {
        counts = counts
            .child(
                text(format!("{notices}"))
                    .font(type_::LABEL)
                    .color(pal::approved()),
            )
            .child(text("informativos").font(type_::LABEL).color(pal::muted()));
    }
    col().gap(4.0).child(findings).child(counts)
}

/// The findings to go to, in a list of its own height, under the ribbon's «Hallazgos ⌄».
fn findings_list(s: &State) -> El {
    let mut c = col()
        .key("hallazgos")
        .w(296.0)
        .max_h(420.0)
        .shrink()
        .min_h(0.0)
        .gap(3.0)
        .scroll(rune::ScrollSpec {
            stick_bottom: false,
        });
    let Some(inf) = s.validacion.informe.as_ref() else {
        return c;
    };
    let chosen = s.validacion.chosen;
    let rows = chosen_first(listed_findings(inf), chosen);
    for &(i, gathered) in rows.iter().take(MAX_LISTA) {
        let h = &inf.hallazgos[i];
        let (g, color) = glifo(h.severidad);
        let elegido = chosen.map_or(h.objetos.first() == s.sel.as_ref(), |c| c == i);
        let message = if gathered > 1 {
            format!(
                "{}: {gathered} sin dato; el primero, {}",
                h.regla, h.mensaje
            )
        } else {
            h.mensaje.clone()
        };
        let mut lines = col().gap(1.0).grow(1.0).min_w(0.0).child(
            text(message)
                .font(type_::LABEL)
                .color(if elegido { pal::ink() } else { pal::muted() })
                .wrap()
                .max_lines(3),
        );
        if let Some(chainage) = chainage_line(h) {
            lines = lines.child(
                text(chainage)
                    .key(format!("hallazgo-{i}-abscisa"))
                    .font(type_::LABEL)
                    .color(if elegido { pal::ink() } else { pal::muted() }),
            );
        }
        lines = lines.child(
            text(threshold_line(h))
                .key(format!("hallazgo-{i}-fuente"))
                .font(type_::LABEL)
                .color(pal::muted())
                .wrap()
                .max_lines(2),
        );
        c = c.child(
            row()
                .key(format!("hallazgo-{i}"))
                .w_full()
                .gap(5.0)
                .padding(3.0)
                .radius(4.0)
                .fill(if elegido { pal::raised() } else { pal::panel() })
                .cursor(rune::Cursor::Pointer)
                .child(text(g).font(type_::LABEL).color(color))
                .child(lines)
                .on_press(move |s: &mut State| s.ir_a_hallazgo(i)),
        );
    }
    if rows.len() > MAX_LISTA {
        c = c.child(
            text(format!(
                "… y {} más: `redes validar`",
                rows.len() - MAX_LISTA
            ))
            .font(type_::LABEL)
            .color(pal::muted()),
        );
    }
    c.child(el().h(4.0))
}

/// The chainage along its pipe where a finding falls (RD-I4, RD-I4c), on a line of its own so a
/// long message that wraps does not hide it.
fn chainage_line(h: &Hallazgo) -> Option<String> {
    let chainage = h.abscisa.filter(|a| a.is_finite())?;
    Some(match h.objetos.first() {
        Some(pipe) => format!("abscisa {chainage:.2} m de {pipe}"),
        None => format!("abscisa {chainage:.2} m"),
    })
}

/// Where the finding's threshold comes from (D28): read as a norm otherwise.
fn threshold_line(h: &Hallazgo) -> String {
    format!("umbral: {}", h.threshold_source)
}

/// The rows of the list: each finding that is a failure or a notice on its own, and the ones
/// without data gathered by rule, so a missing datum repeated on every pipe does not bury the
/// failures. Each row is `(index of its first finding, how many it gathers)`.
fn listed_findings(inf: &Informe) -> Vec<(usize, usize)> {
    let mut rows: Vec<(usize, usize)> = Vec::new();
    let mut by_rule: Vec<(&str, usize, usize)> = Vec::new();
    for (i, h) in inf.hallazgos.iter().enumerate() {
        if h.severidad != Severidad::NoEvaluable {
            rows.push((i, 1));
        } else if let Some(group) = by_rule.iter_mut().find(|(r, _, _)| *r == h.regla) {
            group.2 += 1;
        } else {
            by_rule.push((h.regla.as_str(), i, 1));
        }
    }
    rows.extend(by_rule.into_iter().map(|(_, i, n)| (i, n)));
    rows
}

/// The rows with the chosen finding on top, on its own even if the list gathers it with others
/// of its rule: the left panel is short and the chosen one must be seen without scrolling.
fn chosen_first(mut rows: Vec<(usize, usize)>, chosen: Option<usize>) -> Vec<(usize, usize)> {
    let Some(i) = chosen else {
        return rows;
    };
    let own = match rows.iter().position(|&(first, _)| first == i) {
        Some(at) => rows.remove(at),
        None => (i, 1),
    };
    rows.insert(0, own);
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view;
    use rune::{Env, Runtime};

    /// Validar lista hallazgos y un clic en uno selecciona su objeto y mueve la cámara.
    #[test]
    fn validar_y_navegar_a_un_hallazgo() {
        let mut st = State::new();
        // Un pozo demasiado profundo para tener al menos un hallazgo con ubicación.
        st.apply(redes_core::api::Comando::GuardarReglasValidacion {
            reglas: redes_core::api::ReglasValidacion {
                profundidad_max_pozo_m: 0.1,
                ..Default::default()
            },
        })
        .unwrap();
        st.rebuild();
        let mut rt = Runtime::new(
            st,
            view,
            // Tall enough for the findings under the left panel's search and filter (F18-21).
            (1280.0, 1100.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        let (x, y) =
            crate::ribbon::testing::find(&mut rt, "btn-validar").expect("botón Validar montado");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        let inf = rt.state.validacion.informe.clone().expect("hay informe");
        assert!(inf.incumplen() > 0, "{:?}", inf.resumen);
        let objetivo = inf.hallazgos[0].objetos[0].clone();
        let destino = inf.hallazgos[0].ubicacion.expect("con ubicación");
        rt.frame(1.0 / 60.0);
        assert!(
            crate::ribbon::testing::find(&mut rt, "hallazgo-0-fuente").is_some(),
            "each listed finding says where its threshold comes from"
        );
        let (x, y) = crate::ribbon::testing::find(&mut rt, "hallazgo-0")
            .expect("lista de hallazgos montada");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        assert_eq!(rt.state.sel.as_deref(), Some(objetivo.as_str()));
        let marker = rt
            .state
            .validacion
            .marker
            .clone()
            .expect("the finding is ringed");
        assert_eq!([marker.at.x, marker.at.y], destino);
        assert_eq!(marker.message, inf.hallazgos[0].mensaje);
        rt.frame(1.0 / 60.0);
        let (x, y) = rt.find("marca-hallazgo").expect("ring laid over the view");
        let (view, _) = rt.presented(crate::VIEW_KEY).expect("the view");
        let clear = crate::view_room::clear_area([view[2], view[3]]);
        let (cx, cy) = (
            view[0] + clear[0] + clear[2] * 0.5,
            view[1] + clear[1] + clear[3] * 0.5,
        );
        assert!(
            (x - cx).abs() < 2.0 && (y - cy).abs() < 2.0,
            "the camera looks at the finding, so its ring sits in the middle of what the panels leave clear (F18-16b): ring ({x}, {y}), middle ({cx}, {cy})"
        );
        let (bar, _) = rt.presented("barra-vidrio").expect("the glass bar");
        assert!(
            y - MARKER_PX * 0.5 > bar[1] + bar[3],
            "the ring is not under the bar"
        );
    }

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    /// F18-16c: `--scene validar --objeto CL-307 --seleccion CL-307` keeps the ring in the
    /// middle of what the panels leave clear: the selection put the camera on the review view
    /// after the scene had centred the finding.
    #[test]
    fn the_validar_scene_with_its_object_selected_keeps_the_ring_in_the_middle() {
        let mut st = State::open(api::demos::cadena().unwrap(), None, None);
        let capture = args(&[
            "--scene",
            "validar",
            "--objeto",
            "CL-307",
            "--seleccion",
            "CL-307",
        ]);
        escena(&mut st, &Shot::from_args(&capture));
        crate::snapshot_scenes::select_requested(&mut st, &capture).unwrap();
        assert_eq!(st.sel.as_deref(), Some("CL-307"));
        let at = st.validacion.marker.as_ref().expect("the ring").at;
        let [x, y] = on_screen(&st.project, &st.cam, at).expect("on the canvas");
        let clear = crate::view_room::clear_area(st.viewport);
        let middle = [clear[0] + clear[2] * 0.5, clear[1] + clear[3] * 0.5];
        assert!(
            (x - middle[0]).abs() < 2.0 && (y - middle[1]).abs() < 2.0,
            "ring ({x}, {y}), middle {middle:?}"
        );
    }

    /// F18-16e: the buried CL-307 lay under the ground beneath its ring; going to its finding opens
    /// the ground around it, as the review view does, and a window the reviewer chose stays.
    #[test]
    fn going_to_a_finding_opens_the_ground_over_its_buried_pipe() {
        let mut st = State::open(api::demos::cadena().unwrap(), None, None);
        escena(&mut st, &Shot::from_args(&args(&["--objeto", "CL-307"])));
        assert_eq!(st.works_visible, api::escena::WorksVisible::AroundSelection);
        let at = st.validacion.marker.as_ref().expect("the ring").at;
        let o = st.project.origin;
        let window = st.works_window.clone().expect("the ground opened");
        assert!(
            window.contains([at.x - o.x, at.y - o.y]),
            "the ring's spot is inside the window"
        );
        let mut chosen = State::open(api::demos::cadena().unwrap(), None, None);
        chosen.works_visible = api::escena::WorksVisible::All;
        escena(
            &mut chosen,
            &Shot::from_args(&args(&["--objeto", "CL-307"])),
        );
        assert_eq!(chosen.works_visible, api::escena::WorksVisible::All);
    }

    /// F18-23: `--scene validar --objeto X --seleccion X` of a plant unit framed the height of its
    /// pipes, and the septic tank with filter, the Imhoff tank and the trickling filter fell under
    /// the inspector's card and off the view's bottom; every corner of their piece is now in the
    /// part of the view no panel covers, from the angles the capture asks for and from the scene's
    /// own, on the launch's canvas and with the profile folded.
    #[test]
    fn the_validar_scene_frames_a_unit_s_whole_piece_in_the_clear() {
        for folded in [false, true] {
            for code in ["TF-001", "TI-001", "FP-001"] {
                for angles in [&["--azimut", "210", "--elevacion", "40"][..], &[][..]] {
                    let mut st = State::open(api::demos::cadena().unwrap(), None, None);
                    if folded {
                        st.profile.folded = true;
                        let canvas = crate::first_canvas(st.ribbon, st.profile.height());
                        st.viewport = [canvas[2], canvas[3]];
                    }
                    let mut capture =
                        args(&["--scene", "validar", "--objeto", code, "--seleccion", code]);
                    capture.extend(args(angles));
                    escena(&mut st, &Shot::from_args(&capture));
                    crate::snapshot_scenes::select_requested(&mut st, &capture).unwrap();
                    let clear = crate::view_room::clear_area(st.viewport);
                    let o = st.project.origin;
                    let (lo, hi) = st.node_box(code).expect("the unit's piece");
                    for i in 0..8 {
                        let pick = |k: usize| if i >> k & 1 == 0 { lo[k] } else { hi[k] };
                        let corner = P3::new(pick(0) + o.x, pick(1) + o.y, pick(2));
                        let xy = on_screen(&st.project, &st.cam, corner).expect("in front");
                        assert!(
                            crate::view_room::is_clear(xy, clear),
                            "{code} {angles:?} folded {folded}: corner {corner:?} at {xy:?}, clear {clear:?}"
                        );
                    }
                }
            }
        }
    }

    /// F18-23b: with a baked model smaller than its parametric piece (as the Imhoff's frame was
    /// bigger than its baked tank), the camera framed the model and the frame, which wraps the
    /// parametric piece, went under the glass bar; now the frame stays in the clear part.
    #[test]
    fn a_frame_bigger_than_the_baked_piece_stays_in_the_clear() {
        let dir = crate::scratch::scratch_dir("marco-pieza-horneada");
        let mut st = chain_with_a_one_metre_imhoff(&dir);
        let capture = args(&[
            "--scene",
            "validar",
            "--objeto",
            "TI-001",
            "--seleccion",
            "TI-001",
            "--azimut",
            "210",
            "--elevacion",
            "40",
        ]);
        escena(&mut st, &Shot::from_args(&capture));
        crate::snapshot_scenes::select_requested(&mut st, &capture).unwrap();
        let (lo, hi) = st.node_box("TI-001").expect("the baked cube");
        assert!(
            hi[0] - lo[0] < 2.0,
            "the cube is the drawn piece: {lo:?} {hi:?}"
        );
        let clear = crate::view_room::clear_area(st.viewport);
        let ends = frame_ends(&st, "TI-001");
        assert!(!ends.is_empty(), "the selection is framed");
        for xy in ends {
            assert!(
                crate::view_room::is_clear(xy, clear),
                "frame at {xy:?}, clear {clear:?}"
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The ends of the strokes of the selection's frame around `code`, on the canvas.
    fn frame_ends(st: &State, code: &str) -> Vec<[f32; 2]> {
        api::escena::filtered_node_marks(&st.project, &st.cam, st.layers, Some(code))
            .iter()
            .filter_map(|m| match m {
                api::escena::Prim::Line { a, b, .. } => Some([*a, *b]),
                _ => None,
            })
            .flatten()
            .collect()
    }

    /// The chain demo saved in `dir` with TI-001 drawn by a baked 1 m cube.
    fn chain_with_a_one_metre_imhoff(dir: &std::path::Path) -> State {
        use api::biblioteca::Vertice;
        let corner = |i: usize| {
            [
                if i & 1 == 0 { -0.5 } else { 0.5 },
                if i & 2 == 0 { -0.5 } else { 0.5 },
                if i & 4 == 0 { 0.0 } else { 1.0 },
            ]
        };
        let faces = [
            [0, 2, 1],
            [1, 2, 3],
            [4, 5, 6],
            [5, 7, 6],
            [0, 1, 4],
            [1, 5, 4],
            [2, 6, 3],
            [3, 6, 7],
            [0, 4, 2],
            [2, 4, 6],
            [1, 3, 5],
            [3, 7, 5],
        ];
        let vertices = faces
            .iter()
            .flatten()
            .map(|&i| Vertice {
                pos: corner(i),
                normal: [0.0, 0.0, 1.0],
                color: [0.6; 3],
            })
            .collect();
        let glb = api::biblioteca::glb_desde_vertices(&std::collections::BTreeMap::from([(
            "cuerpo".to_string(),
            vertices,
        )]))
        .unwrap();
        std::fs::write(dir.join("cubo.glb"), &glb).unwrap();
        let mut p = api::demos::cadena().unwrap();
        let imhoff = p.node_by_code("TI-001").unwrap().clone();
        let manifest = serde_json::json!({
            "schema": "redes.biblioteca.proyecto/1",
            "piezas": [{
                "id": "cubo", "familia": imhoff.family, "subtipo": imhoff.ty,
                "archivo": "cubo.glb", "escala": 1.0, "triangulos": 12,
                "dimensiones_m": [1.0, 1.0, 1.0], "bytes": glb.len()
            }]
        });
        std::fs::write(dir.join("biblioteca.json"), manifest.to_string()).unwrap();
        p.biblioteca = Some("biblioteca.json".into());
        for n in p.nodes.iter_mut().filter(|n| n.code == "TI-001") {
            n.modelo = Some("cubo".into());
        }
        let path = dir.join("p.redes");
        api::guardar(&p, &path).unwrap();
        let mut st = State::open(api::abrir(&path).unwrap(), Some(path), None);
        st.rebuild();
        st
    }

    /// F18-23: a node's finding is framed by the node's piece, not by the ring at its pipes'
    /// height: at the distance the capture asks for, the middle of the piece is in the middle of
    /// the clear part and the ring is still drawn.
    #[test]
    fn a_node_s_finding_is_framed_by_its_piece_with_the_ring_in_view() {
        let mut st = State::open(api::demos::cadena().unwrap(), None, None);
        st.apply(redes_core::api::Comando::GuardarReglasValidacion {
            reglas: redes_core::api::ReglasValidacion {
                profundidad_max_pozo_m: 0.1,
                ..Default::default()
            },
        })
        .unwrap();
        let capture = args(&["--objeto", "PZ-403", "--distancia", "4"]);
        escena(&mut st, &Shot::from_args(&capture));
        assert!(st.validacion.chosen.is_some(), "PZ-403 is too deep");
        assert!(
            marker_centre(&st).is_some(),
            "the ring is in the clear part"
        );
        let (lo, hi) = st.node_box("PZ-403").expect("the manhole's piece");
        let o = st.project.origin;
        let middle = P3::new(
            (lo[0] + hi[0]) * 0.5 + o.x,
            (lo[1] + hi[1]) * 0.5 + o.y,
            (lo[2] + hi[2]) * 0.5,
        );
        let [x, y] = on_screen(&st.project, &st.cam, middle).expect("in front");
        let clear = crate::view_room::clear_area(st.viewport);
        assert!(
            (x - (clear[0] + clear[2] * 0.5)).abs() < 0.5
                && (y - (clear[1] + clear[3] * 0.5)).abs() < 0.5,
            "the manhole's middle at ({x}, {y}) in {clear:?}"
        );
    }

    /// F18-16d: in `--scene validar` the ringed object's label went across the ring; it now
    /// starts past the ring's right side, or ends before its left one near the view's edge.
    #[test]
    fn a_label_on_the_ring_moves_off_it_sideways() {
        let clear = [0.0, 0.0, 800.0, 600.0];
        let centre = [400.0, 300.0];
        let size = [120.0, 16.0];
        let r = MARKER_PX * 0.5 + 4.0;
        assert_eq!(
            off_the_ring([408.0, 294.0], size, centre, clear),
            [400.0 + r, 294.0]
        );
        let near_edge = [760.0, 300.0];
        assert_eq!(
            off_the_ring([700.0, 294.0], size, near_edge, clear),
            [760.0 - r - 120.0, 294.0]
        );
        assert_eq!(
            off_the_ring([100.0, 294.0], size, centre, clear),
            [100.0, 294.0],
            "a label away from the ring stays"
        );
        assert_eq!(
            off_the_ring([408.0, 340.0], size, centre, clear),
            [408.0, 340.0],
            "nor one below it"
        );
    }

    #[test]
    fn the_listed_finding_names_its_threshold_source() {
        let mut h = finding("profundidad_pozo", Severidad::Aviso, "PZ-01");
        h.threshold_source = api::validar::REDES_REFERENCE.into();
        assert_eq!(threshold_line(&h), "umbral: referencia de Redes, no norma");
    }

    #[test]
    fn a_capture_chooses_its_finding_view_and_distance_on_the_command_line() {
        let shot = Shot::from_args(&args(&[
            "--snap",
            "x.png",
            "--regla",
            "cruce_sin_nodo",
            "--vista",
            "planta",
            "--distancia",
            "30",
        ]));
        assert_eq!(
            shot,
            Shot {
                object: None,
                rule: Some("cruce_sin_nodo".into()),
                view: ShotView::Plan,
                distance_m: Some(30.0),
                azimuth_deg: None,
                elevation_deg: None,
            }
        );
        let turned = Shot::from_args(&args(&["--azimut", "-120", "--elevacion", "40"]));
        assert_eq!(
            (turned.azimuth_deg, turned.elevation_deg),
            (Some(-120.0), Some(40.0))
        );
        let level = Shot::from_args(&args(&["--elevacion", "95"]));
        assert_eq!(
            level.elevation_deg, None,
            "the camera cannot look past the zenith"
        );
        let side = Shot::from_args(&args(&["--vista", "perfil", "--distancia", "-4"]));
        assert_eq!(side.view, ShotView::Profile);
        assert_eq!(side.distance_m, None, "a distance must be positive");
        assert_eq!(Shot::from_args(&args(&["--regla"])), Shot::default());
    }

    #[test]
    fn a_capture_of_an_object_without_findings_still_frames_and_selects_it() {
        let mut st = State::new();
        let n = st
            .project
            .nodes
            .iter()
            .find(|n| !n.deleted)
            .unwrap()
            .clone();
        let shot = Shot {
            object: Some(n.code.clone()),
            distance_m: Some(3.0),
            azimuth_deg: Some(40.0),
            elevation_deg: Some(25.0),
            ..Shot::default()
        };
        frame_object(&mut st, &n.code, &shot);
        assert_eq!(st.sel.as_deref(), Some(n.code.as_str()));
        assert_eq!(st.cam.distance, 3.0);
        assert_eq!((st.cam.azimuth, st.cam.elevation), (40.0, 25.0));
        let (lo, hi) = st.node_box(&n.code).expect("a node has a piece");
        let o = st.project.origin;
        let at = P3::new(
            (lo[0] + hi[0]) * 0.5 + o.x,
            (lo[1] + hi[1]) * 0.5 + o.y,
            (lo[2] + hi[2]) * 0.5,
        );
        let [x, y] = on_screen(&st.project, &st.cam, at).expect("in front of the camera");
        let clear = crate::view_room::clear_area(st.viewport);
        assert!(
            (x - (clear[0] + clear[2] * 0.5)).abs() < 0.5
                && (y - (clear[1] + clear[3] * 0.5)).abs() < 0.5,
            "the middle of the node's piece in the middle of the clear part: ({x}, {y}) in {clear:?}"
        );
        let before = st.cam.target;
        frame_object(&mut st, "NO-EXISTE", &shot);
        assert_eq!(st.cam.target, before, "an unknown code moves nothing");
    }

    #[test]
    fn a_capture_shows_the_first_failure_of_the_rule_it_names() {
        let shot = Shot {
            rule: Some("duplicado".into()),
            ..Shot::default()
        };
        assert!(!shot.shows(&finding("cruce_sin_nodo", Severidad::Aviso, "TB-01")));
        assert!(!shot.shows(&finding("duplicado", Severidad::NoEvaluable, "TB-01")));
        assert!(shot.shows(&finding("duplicado", Severidad::Aviso, "TB-01")));
    }

    #[test]
    fn the_ring_sits_at_the_height_of_the_pipe_where_the_finding_is() {
        let st = State::new();
        let p = &st.project;
        let l = p
            .links
            .iter()
            .find(|l| !l.deleted && l.path.len() >= 2 && (l.path[0].z - l.path[1].z).abs() > 0.1)
            .expect("the demo has a sloping link");
        let (a, b) = (l.path[0], l.path[1]);
        let mid = a.p2().lerp(b.p2(), 0.5);
        let mut h = finding("cruce_sin_nodo", Severidad::Aviso, &l.code);
        h.ubicacion = Some([mid.x, mid.y]);
        let at = finding_point(p, &h).expect("located");
        assert!((at.z - (a.z + b.z) * 0.5).abs() < 1e-6, "{at:?}");
    }

    #[test]
    fn the_ring_of_a_piece_sits_on_its_pipes_not_at_its_cover() {
        let st = State::new();
        let p = &st.project;
        let n = p
            .nodes
            .iter()
            .filter(|n| !n.deleted)
            .find_map(|n| {
                let l = p.tramos_de(n.id).next()?;
                let end = [l.path[0], l.path[l.path.len() - 1]]
                    .into_iter()
                    .min_by(|a, b| a.p2().dist(n.pos).total_cmp(&b.p2().dist(n.pos)))?;
                ((end.z - n.z_rim).abs() > 0.1).then_some(n)
            })
            .expect("a node whose pipes arrive below its cover");
        let at =
            finding_point(p, &finding("puerto_libre", Severidad::Aviso, &n.code)).expect("located");
        assert!(
            (at.z - n.z_rim).abs() > 0.1,
            "{at:?} at the cover of {}",
            n.code
        );
        let ends: Vec<f64> = p
            .tramos_de(n.id)
            .flat_map(|l| [l.path[0].z, l.path[l.path.len() - 1].z])
            .collect();
        assert!(
            ends.contains(&at.z),
            "{} not a pipe end of {}: {ends:?}",
            at.z,
            n.code
        );
    }

    fn finding(rule: &str, severity: Severidad, code: &str) -> api::validar::Hallazgo {
        api::validar::Hallazgo {
            regla: rule.into(),
            severidad: severity,
            objetos: vec![code.into()],
            medido: None,
            umbral: None,
            unidad: String::new(),
            mensaje: format!("{code}: {rule}"),
            falta: None,
            ubicacion: None,
            abscisa: None,
            threshold_source: String::new(),
        }
    }

    /// RD-I4c: a finding along a pipe shows its chainage on a line of its own in the panel.
    #[test]
    fn a_finding_along_a_pipe_shows_its_chainage_apart() {
        let mut cover = finding("recubrimiento", Severidad::Aviso, "TB-01");
        cover.abscisa = Some(10.374);
        assert_eq!(
            chainage_line(&cover).as_deref(),
            Some("abscisa 10.37 m de TB-01")
        );
        let manhole = finding("profundidad_pozo", Severidad::Aviso, "PZ-01");
        assert_eq!(chainage_line(&manhole), None);

        let mut st = State::new();
        st.validacion.informe = Some(Informe {
            hallazgos: vec![manhole, cover],
            resumen: Vec::new(),
        });
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 1100.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        assert!(crate::ribbon::testing::find(&mut rt, "hallazgo-1-abscisa").is_some());
        assert!(rt.find("hallazgo-0-abscisa").is_none());
    }

    #[test]
    fn findings_without_data_are_gathered_by_rule_after_the_failures() {
        let inf = Informe {
            hallazgos: vec![
                finding("cambio_direccion", Severidad::Aviso, "TB-01"),
                finding("cambio_direccion", Severidad::Informativo, "AX-01"),
                finding("longitud", Severidad::NoEvaluable, "TB-01"),
                finding("recubrimiento", Severidad::NoEvaluable, "TB-01"),
                finding("longitud", Severidad::NoEvaluable, "TB-02"),
                finding("longitud", Severidad::NoEvaluable, "TB-03"),
            ],
            resumen: Vec::new(),
        };
        assert_eq!(listed_findings(&inf), [(0, 1), (1, 1), (2, 3), (3, 1)]);
    }

    #[test]
    fn the_chosen_finding_heads_the_list() {
        let rows = vec![(0, 1), (1, 1), (2, 3), (3, 1)];
        assert_eq!(chosen_first(rows.clone(), None), rows);
        assert_eq!(
            chosen_first(rows.clone(), Some(3)),
            [(3, 1), (0, 1), (1, 1), (2, 3)]
        );
        assert_eq!(
            chosen_first(rows, Some(4)),
            [(4, 1), (0, 1), (1, 1), (2, 3), (3, 1)],
            "one gathered with its rule is shown on its own"
        );
    }

    /// The demo with a failure on every manhole, gone to its last failure and drawn once.
    fn at_last_failure() -> (Runtime<State>, usize) {
        let mut st = State::new();
        st.apply(redes_core::api::Comando::GuardarReglasValidacion {
            reglas: redes_core::api::ReglasValidacion {
                profundidad_max_pozo_m: 0.1,
                ..Default::default()
            },
        })
        .unwrap();
        st.validar();
        let inf = st.validacion.informe.clone().expect("report");
        let last = (0..inf.hallazgos.len())
            .rev()
            .find(|&i| {
                inf.hallazgos[i].severidad != Severidad::NoEvaluable
                    && !inf.hallazgos[i].objetos.is_empty()
            })
            .expect("a failure");
        assert!(last > 0, "the demo fails more than once");
        st.ir_a_hallazgo(last);
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        (rt, last)
    }

    #[test]
    fn going_to_a_finding_puts_it_first_in_the_panel() {
        let (mut rt, last) = at_last_failure();
        let (_, chosen_y) = crate::ribbon::testing::find(&mut rt, &format!("hallazgo-{last}"))
            .expect("the chosen finding is listed");
        let (_, first_y) = crate::ribbon::testing::find(&mut rt, "hallazgo-0")
            .expect("the first finding is listed");
        assert!(
            chosen_y < first_y,
            "chosen at {chosen_y}, first of the report at {first_y}"
        );
    }

    #[test]
    fn a_small_finding_is_framed_up_close_and_a_long_one_from_afar() {
        let st = State::new();
        let p = &st.project;
        let node = p.nodes.iter().find(|n| !n.deleted).unwrap();
        assert_eq!(
            framing_distance(p, std::slice::from_ref(&node.code)),
            MIN_FRAMING_M
        );
        let long = p
            .links
            .iter()
            .find(|l| l.length_2d() > MAX_FRAMING_M)
            .expect("the demo has a long link");
        assert_eq!(
            framing_distance(p, std::slice::from_ref(&long.code)),
            MAX_FRAMING_M
        );
    }
}
