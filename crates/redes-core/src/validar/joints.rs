//! The joint rules (F24-25b): a flanged joint whose faces differ (D117) and a piece whose bolting,
//! gasket or ring has no source (D112 c). They read the same count the bill does.

use std::collections::{BTreeMap, BTreeSet};

use super::{Cx, Hallazgo, Severidad};
use crate::geom::P2;
use crate::joint_breakdown::{JointCount, JointKind, project_joints};
use crate::model::Project;

const MISMATCH: &str = "brida_discrepante";
const UNSPECIFIED: &str = "pieza_sin_especificacion";

pub(super) fn joint_rules(p: &Project, active: &dyn Fn(&str) -> bool, cx: &mut Cx) {
    let (mismatch, unspecified) = (active(MISMATCH), active(UNSPECIFIED));
    if !mismatch && !unspecified {
        return;
    }
    let joints = project_joints(p);
    if mismatch {
        flange_mismatches(p, &joints, cx);
    }
    if unspecified {
        unspecified_pieces(p, &joints, cx);
    }
}

/// One finding per flanged joint whose two faces declare a different DN or drilling.
fn flange_mismatches(p: &Project, joints: &[JointCount], cx: &mut Cx) {
    for j in joints.iter().filter(|j| j.kind == JointKind::Flanged) {
        let Some(link) = &j.link else {
            continue;
        };
        let Some(why) = &j.mismatch else {
            cx.cumple(MISMATCH);
            continue;
        };
        cx.incumple(
            MISMATCH,
            finding(
                MISMATCH,
                Severidad::Aviso,
                vec![j.node.clone(), link.clone()],
                format!(
                    "{}: {why}; se marca, no se corrige, y la lista de materiales dice «—» para la unión (D117)",
                    j.id
                ),
                None,
                position(p, &j.node),
            ),
        );
    }
}

/// One informative finding per piece with a joint line that is `—` or a spec no source gives,
/// naming what is missing (D112 c).
fn unspecified_pieces(p: &Project, joints: &[JointCount], cx: &mut Cx) {
    let mut by_piece: BTreeMap<&str, Vec<&JointCount>> = BTreeMap::new();
    for j in joints {
        by_piece.entry(j.node.as_str()).or_default().push(j);
    }
    for (piece, joints) in by_piece {
        let missing: BTreeSet<&str> = joints
            .iter()
            .flat_map(|j| j.missing.iter().map(String::as_str))
            .collect();
        if missing.is_empty() {
            cx.cumple(UNSPECIFIED);
            continue;
        }
        let blank: BTreeSet<&str> = joints
            .iter()
            .flat_map(|j| &j.rows)
            .filter(|r| r.quantity.is_none())
            .map(|r| r.name.as_str())
            .collect();
        let falta = missing.into_iter().collect::<Vec<_>>().join(", ");
        let lines = if blank.is_empty() {
            "contadas con fuente, sin especificación completa".to_string()
        } else {
            format!(
                "{} «—» en la lista de materiales",
                blank.into_iter().collect::<Vec<_>>().join(", ")
            )
        };
        cx.inform(
            UNSPECIFIED,
            finding(
                UNSPECIFIED,
                Severidad::Informativo,
                vec![piece.to_string()],
                format!(
                    "{piece}: tornillería, empaque o anillo de sus uniones ({}): {lines}; falta {falta}",
                    joints.len()
                ),
                Some(falta),
                position(p, piece),
            ),
        );
    }
}

fn position(p: &Project, code: &str) -> Option<P2> {
    p.node_by_code(code).map(|n| n.pos)
}

fn finding(
    rule: &str,
    severity: Severidad,
    objects: Vec<String>,
    message: String,
    missing: Option<String>,
    at: Option<P2>,
) -> Hallazgo {
    Hallazgo {
        regla: rule.into(),
        severidad: severity,
        objetos: objects,
        medido: None,
        umbral: None,
        unidad: String::new(),
        mensaje: message,
        falta: missing,
        ubicacion: at.map(|q| [q.x, q.y]),
        abscisa: None,
        threshold_source: String::new(),
    }
}
