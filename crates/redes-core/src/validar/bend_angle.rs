//! A bend's declared `angulo` against the turn of its two pipes in plan (RD-I7d, D83). The
//! drawing keeps the declared angle (D45 a); when the two do not agree within the user's
//! tolerance it is a discrepancy, reported and never corrected.

use crate::model::Project;
use crate::piece_inputs::bend_angles;

use super::{Cx, Severidad, hallazgo};

pub const BEND_ANGLE: &str = "angulo_codo";
/// The threshold key: it has no reference value, the user gives it (D83).
pub const BEND_ANGLE_TOLERANCE: &str = "codo_angulo_tolerancia_grados";

pub(super) fn bend_angle(p: &Project, tolerance: Option<f64>, cx: &mut Cx) {
    let Some(tolerance) = tolerance else {
        cx.rule_not_evaluable(
            BEND_ANGLE,
            &format!("umbral `{BEND_ANGLE_TOLERANCE}` en las reglas del proyecto"),
        );
        return;
    };
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let Some(angles) = bend_angles(p, n) else {
            continue;
        };
        let objects = vec![n.code.clone()];
        let Some(between) = angles.between_pipes_deg else {
            cx.no_evaluable(
                BEND_ANGLE,
                objects,
                "dos tramos con dirección en planta que lleguen al codo",
                Some(n.pos),
            );
            continue;
        };
        let off = angles.declared_deg - between;
        if off.abs() <= tolerance + 1e-9 {
            cx.cumple(BEND_ANGLE);
            continue;
        }
        let message = format!(
            "{}: el codo declara un ángulo de {:.1}° y sus dos tramos se desvían {between:.1}° en planta ({:.1}° de diferencia); se dibuja el declarado; tolerancia {tolerance:.1}°",
            n.code,
            angles.declared_deg,
            off.abs()
        );
        cx.incumple(
            BEND_ANGLE,
            hallazgo(
                BEND_ANGLE,
                Severidad::Aviso,
                objects,
                off,
                tolerance,
                "°",
                message,
                Some(n.pos),
            ),
        );
    }
}
