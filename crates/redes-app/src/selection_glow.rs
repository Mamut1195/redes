//! The selection's glow over the view (F18-20): a soft halo and a ring around the selected
//! object, in the accent, or in amber or red when the object has a warning or a severe finding.
//! The halo is the anchor of the warm light the frame hangs over it ([`crate::lighting`]); with
//! the light off (the «Bajo» detail) the halo alone says where the selection is.

use redes_core::api::preferencias::AppPreferences;
use redes_core::api::validar::Severidad;
use redes_core::api::{P2, P3, Project, closest_on_segment};
use rune::{El, Shadow, el};

use crate::State;
use crate::lighting::{Lamp, Tone};

/// The key of the halo: the frame's warm light hangs over its middle.
pub const LAMP_KEY: &str = "luz-seleccion";

/// The key of the ribbon's button that turns the halo on and off (Vista › Capas, VR-08).
pub const HALO_BUTTON_KEY: &str = "cinta-halo";

/// Whether the halo is on at launch: on, unless `--sin-halo` turns it off for a capture
/// (`--snap`, `--video`, `--script`) as for the window.
pub fn halo_at_launch(args: &[String]) -> bool {
    !args.iter().any(|a| a == "--sin-halo")
}

/// The halo at launch: the remembered one (CA-19), off with `--sin-halo` (CA-18).
pub fn launch_halo(args: &[String], remembered: AppPreferences) -> bool {
    halo_at_launch(args) && remembered.halo
}

/// The ribbon's «Halo»: turns the halo and its warm light on or off. Presentation only: the
/// project, its revision and its journal stay as they are (no `Comando`). The window remembers it
/// for the next launch (CA-19); a capture keeps nothing (CA-18), and a preference that cannot be
/// kept is told in the status bar.
pub fn toggle_halo(s: &mut State) {
    s.halo = !s.halo;
    let storage = redes_core::api::DiskStorage;
    if let Some(notice) =
        crate::preferences::remember_halo(&storage, s.preferences.as_deref(), s.halo)
    {
        s.aviso = Some(notice);
    }
}

/// The halo's diameter, in points: as in the approved prototype.
pub const HALO_PX: f32 = 120.0;
/// The ring's diameter, in points.
pub const RING_PX: f32 = 22.0;

/// What the selection's light says: the gravest finding of the last validation on the selected
/// object, if any.
pub fn tone(s: &State) -> Tone {
    let Some(code) = s.sel.as_deref() else {
        return Tone::Selection;
    };
    let gravest = s.validacion.informe.as_ref().and_then(|inf| {
        inf.hallazgos
            .iter()
            .filter(|h| h.objetos.iter().any(|o| o == code))
            .map(|h| h.severidad)
            .min()
    });
    match gravest {
        Some(Severidad::Grave) => Tone::Severe,
        Some(Severidad::Aviso) => Tone::Warning,
        _ => Tone::Selection,
    }
}

/// Where the selected object is drawn, to hang the light over it: a node at its cover, a pipe at
/// the middle of its length. Drawing geometry, not a datum.
fn selection_point(p: &Project, code: &str) -> Option<P3> {
    if let Some(n) = p.node_by_code(code) {
        let z = if n.z_rim.is_finite() {
            n.z_rim
        } else {
            n.z_invert
        };
        return Some(P3::new(n.pos.x, n.pos.y, z));
    }
    middle_of(&p.link_by_code(code)?.path)
}

/// The point halfway along `path` in plan.
fn middle_of(path: &[P3]) -> Option<P3> {
    let lengths: Vec<f64> = path.windows(2).map(|w| w[0].p2().dist(w[1].p2())).collect();
    let half = lengths.iter().sum::<f64>() * 0.5;
    let mut walked = 0.0;
    for (w, len) in path.windows(2).zip(&lengths) {
        if walked + len >= half && *len > 0.0 {
            return Some(w[0].lerp(w[1], (half - walked) / len));
        }
        walked += len;
    }
    path.first().copied()
}

/// The point of `path` nearest to `at` in plan.
fn nearest_on(path: &[P3], at: P2) -> Option<P3> {
    path.windows(2)
        .map(|w| {
            let (q, t) = closest_on_segment(at, w[0].p2(), w[1].p2());
            (q.dist(at), w[0].lerp(w[1], t))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, p)| p)
        .or_else(|| path.first().copied())
}

/// Where the selection is on the canvas, in points, when it is in the part no panel covers. A
/// long pipe is often seen in part (F18-20: the middle of CL-307 lay off the view of its
/// finding): the ring of its finding, its middle, else its point nearest to where the camera
/// looks.
pub fn on_canvas(s: &State) -> Option<[f32; 2]> {
    let code = s.sel.as_deref()?;
    let p = &s.project;
    let clear = crate::view_room::clear_area(s.viewport);
    let shown = |at: P3| {
        crate::validacion::on_screen(p, &s.cam, at)
            .filter(|xy| crate::view_room::is_clear(*xy, clear))
    };
    let ringed = s
        .validacion
        .marker
        .as_ref()
        .filter(|_| {
            s.validacion
                .chosen
                .and_then(|i| s.validacion.informe.as_ref()?.hallazgos.get(i))
                .is_some_and(|h| h.objetos.iter().any(|o| o == code))
        })
        .map(|m| m.at);
    let looked_at = || {
        let target = P2::new(s.cam.target[0] + p.origin.x, s.cam.target[1] + p.origin.y);
        nearest_on(&p.link_by_code(code)?.path, target)
    };
    ringed
        .and_then(shown)
        .or_else(|| selection_point(p, code).and_then(shown))
        .or_else(|| looked_at().and_then(shown))
}

/// The halo and the ring around the selection, laid over the view like the finding's ring. With
/// the halo off only the ring is drawn, and the warm light, which hangs over the halo, goes with
/// it (D-4 (a)).
pub fn glow(s: &State) -> Vec<El> {
    let Some([x, y]) = on_canvas(s) else {
        return Vec::new();
    };
    let c = tone(s).ui_colour(&crate::look::now());
    let halo = el()
        .key(LAMP_KEY)
        .absolute(x - HALO_PX * 0.5, y - HALO_PX * 0.5)
        .size(HALO_PX, HALO_PX)
        .radius(HALO_PX * 0.5)
        .radial_gradient(
            [0.5, 0.5],
            HALO_PX * 0.5,
            [
                (0.0, c.alpha(0.22)),
                (0.18, c.alpha(0.22)),
                (0.5, c.alpha(0.10)),
                (1.0, c.alpha(0.0)),
            ],
        );
    let ring = el()
        .key("anillo-seleccion")
        .absolute(x - RING_PX * 0.5, y - RING_PX * 0.5)
        .size(RING_PX, RING_PX)
        .radius(RING_PX * 0.5)
        .border(2.0, c)
        .box_shadow(Shadow {
            blur: 16.0,
            spread: 1.0,
            color: c.alpha(0.8),
            ..Shadow::default()
        });
    if s.halo { vec![halo, ring] } else { vec![ring] }
}

/// The warm light over the halo, in device pixels, when the halo is on screen.
pub fn lamp(rt: &rune::Runtime<State>, scale: f32) -> Option<Lamp> {
    // `presented` still finds a halo that is leaving (exiting elements count): ask the switch.
    if !rt.state.halo {
        return None;
    }
    let (r, _) = rt.presented(LAMP_KEY)?;
    Some(Lamp {
        at: [(r[0] + r[2] * 0.5) * scale, (r[1] + r[3] * 0.5) * scale],
        tone: tone(&rt.state),
    })
}

#[cfg(test)]
mod tests;
