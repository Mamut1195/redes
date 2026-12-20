//! The library elements of the nodes (F25-05, D132; docs/28 §8): an element the import did not
//! find, a connection without its pipe or a pipe without its connection, and a parameter of the
//! element that contradicts what the node declares. Each is shown, never corrected (D117).

use crate::base::ReglasValidacion;
use crate::families::Value;
use crate::library_placement::{ElementPlacement, PlacedBy, element_placement, pinned_element_of};
use crate::model::{Node, Project};
use crate::piece_inputs::fallback_drawing_notes;
use crate::pinned_element::NodeElement;

use super::threshold_source::ThresholdSources;
use super::{Cx, Hallazgo, Severidad};

pub(super) const NOT_IN_LIBRARY: &str = "elemento_sin_biblioteca";
pub(super) const CONNECTION: &str = "elemento_conexion";
pub(super) const PARAMETER: &str = "elemento_parametro";
/// The rule of a pinned element whose support stands off its mouths on the axis (D149).
pub(super) const SUPPORT: &str = "elemento_apoyo";
/// The key of its threshold in the rules (D-1 (a) of Vista de cerca).
pub const SUPPORT_TOLERANCE: &str = "elemento_apoyo_tolerancia_m";

/// Parameters of an element and the node attribute that declares the same datum in the same
/// unit under another name. Only these and equal names are compared: a `pn` in bar and a
/// `presion_nominal` in m.c.a. are not the same datum.
const SAME_DATUM: &[(&str, &str)] = &[("dn_mm", "diametro_nominal")];

fn finding(rule: &str, n: &Node, message: String) -> Hallazgo {
    Hallazgo {
        regla: rule.into(),
        severidad: Severidad::Aviso,
        objetos: vec![n.code.clone()],
        medido: None,
        umbral: None,
        unidad: String::new(),
        mensaje: message,
        falta: None,
        ubicacion: Some([n.pos.x, n.pos.y]),
        abscisa: None,
        threshold_source: String::new(),
    }
}

fn with_element(p: &Project) -> impl Iterator<Item = (&Node, &NodeElement)> {
    p.nodes
        .iter()
        .filter(|n| !n.deleted)
        .filter_map(|n| Some((n, n.elemento.as_ref()?)))
}

/// A node whose element was not found is drawn with its fallback piece.
pub(super) fn not_in_library(p: &Project, cx: &mut Cx) {
    for (n, e) in with_element(p) {
        if pinned_element_of(p, n).is_some() {
            cx.cumple(NOT_IN_LIBRARY);
            continue;
        }
        let why = e
            .missing
            .as_deref()
            .unwrap_or("no está fijado en el proyecto");
        let message = format!(
            "{}: el elemento «{}» {why}; se dibuja la pieza de respaldo y la lista de materiales pone «sin dato»",
            n.code, e.asked
        );
        cx.incumple(NOT_IN_LIBRARY, finding(NOT_IN_LIBRARY, n, message));
    }
}

/// Every connection of a pinned element meets a pipe and every pipe a connection of its DN.
pub(super) fn connections(p: &Project, cx: &mut Cx) {
    for (n, _) in with_element(p) {
        let (Some((reference, _)), Some(at)) = (pinned_element_of(p, n), element_placement(p, n))
        else {
            continue;
        };
        if at.free_connections.is_empty() && at.unmet_links.is_empty() {
            cx.cumple(CONNECTION);
            continue;
        }
        let mut parts = Vec::new();
        if !at.free_connections.is_empty() {
            parts.push(format!(
                "conexiones sin tramo: {}",
                at.free_connections.join(", ")
            ));
        }
        if !at.unmet_links.is_empty() {
            parts.push(format!(
                "tramos sin conexión libre de su DN y su rumbo: {}",
                at.unmet_links.join(", ")
            ));
        }
        let message = format!(
            "{}: «{reference}» {} (se dibuja igual)",
            n.code,
            parts.join("; ")
        );
        let mut h = finding(CONNECTION, n, message);
        h.objetos.extend(at.unmet_links.iter().cloned());
        cx.incumple(CONNECTION, h);
    }
}

/// A parameter of the element the node also declares, with another value: a discrepancy shown,
/// never corrected (docs/28 §8.1, D117).
pub(super) fn parameters(p: &Project, cx: &mut Cx) {
    for (n, e) in with_element(p) {
        let clashes: Vec<String> = e
            .parameters
            .iter()
            .filter_map(|(name, value)| clash(n, name, value))
            .collect();
        if clashes.is_empty() {
            cx.cumple(PARAMETER);
            continue;
        }
        let message = format!(
            "{}: el elemento «{}» pide {}; no se corrige",
            n.code,
            e.asked,
            clashes.join("; ")
        );
        cx.incumple(PARAMETER, finding(PARAMETER, n, message));
    }
}

/// A pinned element whose support would sit it off the height its mouths on the drawn axis of its
/// pipes give, by more than the user's threshold: a discrepancy shown, never corrected (D149). A
/// node without support or without met pipes has no two heights and is not evaluated.
pub(super) fn support(p: &Project, rules: &ReglasValidacion, cx: &mut Cx) {
    for (n, _) in with_element(p) {
        let (Some((reference, _)), Some(at)) = (pinned_element_of(p, n), element_placement(p, n))
        else {
            continue;
        };
        if at.support_offset_m.is_none() {
            continue;
        }
        let Some(offset) = support_discrepancy_m(&at, rules) else {
            cx.cumple(SUPPORT);
            continue;
        };
        let message = format!(
            "{}: el apoyo de «{reference}» lo pondría {} que sus bocas en el eje dibujado de {}; se dibuja en el eje y no se corrige",
            n.code,
            offset_words(offset),
            pipes_of(&at)
        );
        let mut h = finding(SUPPORT, n, message);
        h.medido = Some(offset.abs());
        h.umbral = Some(rules.elemento_apoyo_tolerancia_m);
        h.unidad = "m".into();
        cx.incumple(SUPPORT, h);
    }
}

/// How the drawing note of the support's discrepancy starts.
pub const SUPPORT_DISCREPANCY_NOTE: &str = "discrepancia del apoyo";
/// Where the figure of the support's discrepancy comes from.
pub const SUPPORT_DISCREPANCY_SOURCE: &str = "colocación del elemento fijado: altura de su apoyo menos la de sus bocas en el eje dibujado (D149)";

/// The discrepancy of the support of the element pinned to `n` (m, negative when the support
/// would sit it lower), when it passes the user's threshold; `None` below it or without a pinned
/// element. It is reported, never corrected (D149).
pub fn support_discrepancy(p: &Project, n: &Node, rules: &ReglasValidacion) -> Option<f64> {
    pinned_element_of(p, n)?;
    support_discrepancy_m(&element_placement(p, n)?, rules)
}

/// The support's height minus the mouths' on the axis (m), when it passes the user's threshold:
/// the rule and the inspector judge with this one comparison.
fn support_discrepancy_m(at: &ElementPlacement, rules: &ReglasValidacion) -> Option<f64> {
    at.support_offset_m
        .filter(|offset| offset.abs() > rules.elemento_apoyo_tolerancia_m)
}

fn offset_words(offset: f64) -> String {
    let way = if offset < 0.0 {
        "más abajo"
    } else {
        "más arriba"
    };
    format!("{:.3} m {way}", offset.abs())
}

/// The pipes whose axis placed the element, as «TB-1, TB-2 y TB-3».
fn pipes_of(at: &ElementPlacement) -> String {
    match &at.placed_by {
        PlacedBy::PipeAxes(codes) => match codes.split_last() {
            Some((last, rest)) if !rest.is_empty() => format!("{} y {last}", rest.join(", ")),
            _ => codes.join(""),
        },
        PlacedBy::Support | PlacedBy::Invert => String::new(),
    }
}

/// What the inspector says of how a node is drawn: for a pinned element, where it sits and, past
/// the threshold [`support`] judges with, the discrepancy of its support; for any other node, what
/// its fallback piece draws that is not its own data. A straight valve where two pipes turn
/// without an elbow says, however it is drawn, which pipe comes in from the side (D150).
pub fn drawing_notes(p: &Project, n: &Node, rules: &ReglasValidacion) -> Vec<String> {
    let mut notes = piece_notes(p, n, rules);
    notes.extend(straight_piece_kink_note(p, n));
    notes
}

/// The pipe that comes in from the side of a straight valve at a turn without an elbow, or the
/// break of slope where none does (ADV-T1-02), from the same
/// [`crate::routing::straight_piece_kink_at`] `validar` reports and the view marks.
fn straight_piece_kink_note(p: &Project, n: &Node) -> Option<String> {
    let kink = crate::routing::straight_piece_kink_at(p, n)?;
    let what = match kink.side_links.as_slice() {
        [] => format!(
            "quiebre de pendiente entre los tramos {}, que van por el eje de la válvula",
            kink.links_text()
        ),
        [one] => format!("el tramo {} entra de costado", one.code),
        _ => format!("los tramos {} entran de costado", kink.side_text()),
    };
    Some(format!(
        "{what}: la válvula es recta y el diseño no trae codo (D150)"
    ))
}

fn piece_notes(p: &Project, n: &Node, rules: &ReglasValidacion) -> Vec<String> {
    let (Some((reference, _)), Some(at)) = (pinned_element_of(p, n), element_placement(p, n))
    else {
        return fallback_drawing_notes(p, n);
    };
    let mut notes = vec![match &at.placed_by {
        PlacedBy::PipeAxes(_) => format!(
            "«{reference}» con sus bocas en el eje dibujado de {}",
            pipes_of(&at)
        ),
        PlacedBy::Support => format!(
            "«{reference}» sobre su apoyo, en la solera del nodo (ningún tramo llega a sus bocas)"
        ),
        PlacedBy::Invert => format!(
            "«{reference}» con su origen en la solera del nodo (sin tramos en sus bocas ni apoyo)"
        ),
    }];
    if let Some(offset) = support_discrepancy_m(&at, rules) {
        let source = ThresholdSources::new(rules).of_key(SUPPORT_TOLERANCE);
        notes.push(format!(
            "{SUPPORT_DISCREPANCY_NOTE}: lo pondría {} que sus bocas en el eje (umbral {:.3} m, {source}); no se corrige",
            offset_words(offset),
            rules.elemento_apoyo_tolerancia_m
        ));
    }
    notes
}

/// `name = value` against the node's own datum of that name, if it declares one and it differs.
fn clash(n: &Node, name: &str, value: &serde_json::Value) -> Option<String> {
    let alias = SAME_DATUM
        .iter()
        .find(|(parameter, _)| *parameter == name)
        .map(|(_, attribute)| *attribute);
    let (key, declared) = std::iter::once(name)
        .chain(alias)
        .find_map(|key| Some((key, declared(n, key)?)))?;
    let same = match (&declared, value.as_f64()) {
        (Declared::Number(a), Some(b)) => (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0),
        (Declared::Text(a), _) => value.as_str().is_some_and(|b| a == b),
        _ => false,
    };
    (!same).then(|| format!("{name} = {value} y el nodo declara {key} = {declared}"))
}

enum Declared {
    Number(f64),
    Text(String),
}

impl std::fmt::Display for Declared {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Declared::Number(v) => write!(f, "{v}"),
            Declared::Text(t) => write!(f, "{t}"),
        }
    }
}

fn declared(n: &Node, key: &str) -> Option<Declared> {
    if let Some(d) = n.datos.get(key) {
        return Some(Declared::Number(d.valor));
    }
    match n.get(key)? {
        Value::Num(v) => Some(Declared::Number(*v)),
        Value::Int(v) => Some(Declared::Number(*v as f64)),
        Value::Text(t) => Some(Declared::Text(t.clone())),
        Value::Bool(b) => Some(Declared::Text(b.to_string())),
    }
}

#[cfg(test)]
mod tests;
