//! `salida_sobre_llegada` (RD-I6): at a sewer node, the outgoing gravity link must not start
//! above where an incoming one ends. Heights are compared in the reference both links declare
//! (invert with invert, crown with crown) and never converted (D27).

use crate::families::Category;
use crate::model::{COTA_SOLERA, HeightReference, Link, Project};

use super::{Cx, Severidad, categoria, es_gravedad, hallazgo, missing_invert, solera_vertice};

const RULE: &str = "salida_sobre_llegada";

/// The declared height of a gravity link at one end, with the reference it is in.
fn declared_end_height(l: &Link, at_start: bool) -> Result<(HeightReference, f64), &'static str> {
    let index = if at_start { 0 } else { l.path.len() - 1 };
    if l.heights_are_inverts() {
        return solera_vertice(l, index)
            .map(|z| (HeightReference::Solera, z))
            .ok_or_else(|| missing_invert(l));
    }
    match l.height_reference() {
        Some(HeightReference::Clave) if !l.falta(COTA_SOLERA) => {
            Ok((HeightReference::Clave, l.path[index].z))
        }
        _ => Err(missing_invert(l)),
    }
}

fn reference_word(r: HeightReference) -> &'static str {
    match r {
        HeightReference::Clave => "clave",
        _ => "solera",
    }
}

pub(super) fn outlet_above_inlet(p: &Project, cx: &mut Cx) {
    for n in p
        .nodes
        .iter()
        .filter(|n| !n.deleted && categoria(&n.family) == Some(Category::Saneamiento))
    {
        let gravity = |l: &&Link| !l.path.is_empty() && es_gravedad(l);
        let inlets: Vec<&Link> = p
            .tramos_de(n.id)
            .filter(|l| l.to == n.id)
            .filter(gravity)
            .collect();
        let outlets: Vec<&Link> = p
            .tramos_de(n.id)
            .filter(|l| l.from == n.id)
            .filter(gravity)
            .collect();
        for out in &outlets {
            for inlet in &inlets {
                let objects = vec![n.code.clone(), out.code.clone(), inlet.code.clone()];
                let (o, i) = match (
                    declared_end_height(out, true),
                    declared_end_height(inlet, false),
                ) {
                    (Ok(o), Ok(i)) => (o, i),
                    (Err(missing), _) => {
                        let what = format!("{missing} de salida de {}", out.code);
                        cx.no_evaluable(RULE, objects, &what, Some(n.pos));
                        continue;
                    }
                    (_, Err(missing)) => {
                        let what = format!("{missing} de llegada de {}", inlet.code);
                        cx.no_evaluable(RULE, objects, &what, Some(n.pos));
                        continue;
                    }
                };
                if o.0 != i.0 {
                    let what = format!(
                        "la misma referencia de Z: {} declara {} y {} declara {} (no se convierten, D27)",
                        out.code,
                        reference_word(o.0),
                        inlet.code,
                        reference_word(i.0)
                    );
                    cx.no_evaluable(RULE, objects, &what, Some(n.pos));
                    continue;
                }
                let rise = o.1 - i.1;
                if rise > 1e-9 {
                    let word = reference_word(o.0);
                    cx.incumple(
                        RULE,
                        hallazgo(
                            RULE,
                            Severidad::Grave,
                            objects,
                            rise,
                            0.0,
                            "m",
                            format!(
                                "{}: la {word} de salida de {} ({:.3}) queda {:.3} m por encima de la {word} de llegada de {} ({:.3})",
                                n.code, out.code, o.1, rise, inlet.code, i.1
                            ),
                            Some(n.pos),
                        ),
                    );
                } else {
                    cx.cumple(RULE);
                }
            }
        }
    }
}
