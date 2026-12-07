//! The declared heights against the reference surface (F18-07, D62): a node's ground (or cover)
//! level that stands off the TIN by more than the user's tolerance, and the objects with no TIN
//! under them. Both are reported, never corrected: the declared height stays as the plan gave it.

use crate::geom::P2;
use crate::model::{Link, Node, Project};
use crate::terrain::Terrain;

use super::{COVER_SAMPLE_STEP_M, Cx, Hallazgo, Severidad, hallazgo};

pub const COVER_VS_GROUND: &str = "tapa_terreno";
pub const OFF_THE_GROUND: &str = "fuera_terreno";
/// The threshold key: it has no reference value, the user gives it (D62).
pub const GROUND_TOLERANCE: &str = "tapa_terreno_tolerancia_m";
/// What a project without a reference surface lacks for both rules.
pub const NO_REFERENCE_SURFACE: &str = "superficie de referencia (TIN) en el proyecto";

/// The finite height of the reference TIN at `at`, if there is triangle there.
fn ground_at(t: &Terrain, at: P2) -> Option<f64> {
    t.z_at(at).filter(|z| z.is_finite())
}

/// The ground level a node declares, with its name: its ground (rasante) first, else its cover.
/// The ground goes first because a cover may stand above it by design (a tank's roof, D62).
fn declared_top(n: &Node) -> Option<(f64, &'static str)> {
    n.cota_terreno()
        .map(|z| (z, "terreno"))
        .or_else(|| n.cota_tapa().map(|z| (z, "tapa")))
        .filter(|(z, _)| z.is_finite())
}

pub(super) fn cover_vs_ground(p: &Project, tolerance: Option<f64>, cx: &mut Cx) {
    let Some(t) = p.terrain.as_ref() else {
        cx.rule_not_evaluable(COVER_VS_GROUND, NO_REFERENCE_SURFACE);
        return;
    };
    let Some(tolerance) = tolerance else {
        cx.rule_not_evaluable(
            COVER_VS_GROUND,
            &format!("umbral `{GROUND_TOLERANCE}` en las reglas del proyecto"),
        );
        return;
    };
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let objects = vec![n.code.clone()];
        let Some((declared, which)) = declared_top(n) else {
            cx.no_evaluable(
                COVER_VS_GROUND,
                objects,
                "cota_tapa y cota_terreno",
                Some(n.pos),
            );
            continue;
        };
        let Some(ground) = ground_at(t, n.pos) else {
            cx.no_evaluable(
                COVER_VS_GROUND,
                objects,
                "superficie de referencia bajo el nodo (ver fuera_terreno)",
                Some(n.pos),
            );
            continue;
        };
        let off = declared - ground;
        if off.abs() > tolerance + 1e-9 {
            let side = if off < 0.0 { "bajo" } else { "sobre" };
            let message = format!(
                "{}: {which} {declared:.2} m está {:.2} m {side} la superficie de referencia «{}» ({ground:.2} m); tolerancia {tolerance:.2} m",
                n.code,
                off.abs(),
                t.name
            );
            cx.incumple(
                COVER_VS_GROUND,
                hallazgo(
                    COVER_VS_GROUND,
                    Severidad::Aviso,
                    objects,
                    off,
                    tolerance,
                    "m",
                    message,
                    Some(n.pos),
                ),
            );
        } else {
            cx.cumple(COVER_VS_GROUND);
        }
    }
}

pub(super) fn off_the_ground(p: &Project, cx: &mut Cx) {
    let Some(t) = p.terrain.as_ref() else {
        cx.rule_not_evaluable(OFF_THE_GROUND, NO_REFERENCE_SURFACE);
        return;
    };
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        if ground_at(t, n.pos).is_some() {
            cx.cumple(OFF_THE_GROUND);
        } else {
            let message = format!(
                "{}: sin superficie de referencia «{}» debajo del nodo",
                n.code, t.name
            );
            cx.incumple(
                OFF_THE_GROUND,
                outside(vec![n.code.clone()], message, n.pos, None),
            );
        }
    }
    for l in p.links.iter().filter(|l| !l.deleted && !l.path.is_empty()) {
        let samples = plan_samples(l);
        let off: Vec<&(f64, P2)> = samples
            .iter()
            .filter(|(_, at)| ground_at(t, *at).is_none())
            .collect();
        let Some(&&(chainage, at)) = off.first() else {
            cx.cumple(OFF_THE_GROUND);
            continue;
        };
        let message = format!(
            "{}: {} de {} puntos del trazado (vértices y cada {COVER_SAMPLE_STEP_M:.0} m) sin superficie de referencia «{}» debajo, el primero en la abscisa {chainage:.2} m",
            l.code,
            off.len(),
            samples.len(),
            t.name
        );
        cx.incumple(
            OFF_THE_GROUND,
            outside(vec![l.code.clone()], message, at, Some(chainage)),
        );
    }
}

/// An object with no TIN under it: nothing is measured, there is no ground to measure against.
fn outside(objects: Vec<String>, message: String, at: P2, chainage: Option<f64>) -> Hallazgo {
    Hallazgo {
        regla: OFF_THE_GROUND.into(),
        severidad: Severidad::Aviso,
        objetos: objects,
        medido: None,
        umbral: None,
        unidad: String::new(),
        mensaje: message,
        falta: None,
        ubicacion: Some([at.x, at.y]),
        abscisa: chainage,
        threshold_source: String::new(),
    }
}

/// `(chainage, point)` in plan at every vertex of the link and every [`COVER_SAMPLE_STEP_M`]
/// between them, as the cover rule reads it.
fn plan_samples(l: &Link) -> Vec<(f64, P2)> {
    let mut samples = Vec::new();
    let mut start = 0.0;
    for w in l.path.windows(2) {
        let (a, b) = (w[0].p2(), w[1].p2());
        samples.push((start, a));
        let length = a.dist(b);
        let end = start + length;
        let mut k = (start / COVER_SAMPLE_STEP_M).floor() + 1.0;
        while length > 0.0 && k * COVER_SAMPLE_STEP_M < end - 1e-9 {
            let chainage = k * COVER_SAMPLE_STEP_M;
            samples.push((chainage, a.lerp(b, (chainage - start) / length)));
            k += 1.0;
        }
        start = end;
    }
    if let Some(last) = l.path.last() {
        samples.push((start, last.p2()));
    }
    samples
}
