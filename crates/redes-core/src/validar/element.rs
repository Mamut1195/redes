//! The library elements of the nodes (F25-05, D132; docs/28 §8): an element the import did not
//! find, a connection without its pipe or a pipe without its connection, and a parameter of the
//! element that contradicts what the node declares. Each is shown, never corrected (D117).

use crate::families::Value;
use crate::library_placement::{element_placement, pinned_element_of};
use crate::model::{Node, Project};
use crate::pinned_element::NodeElement;

use super::{Cx, Hallazgo, Severidad};

pub(super) const NOT_IN_LIBRARY: &str = "elemento_sin_biblioteca";
pub(super) const CONNECTION: &str = "elemento_conexion";
pub(super) const PARAMETER: &str = "elemento_parametro";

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
