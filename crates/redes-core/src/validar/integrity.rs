//! Network integrity (F20-12): what is drawn but does not join. Each rule informs and never
//! repairs (D6). The distance under which two drawn points are the same one is the project's
//! `tolerancia_posicion_m`; without it, the rules that need it say so once and are not run.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use super::{Cx, Hallazgo, Rejilla, Severidad, dist_segmentos, hallazgo, solera_en};
use crate::catalogue::{FittingType, material_key, network_of_link};
use crate::families::{Unit, Value, family};
use crate::geom::P2;
use crate::model::{Link, Node, Project};
use crate::pieces::{Piece, piece, sits_on_a_main};

/// The plan's declaration that a piece ends a line on purpose (F20-12): its free ports are meant.
pub const FREE_END: &str = "extremo_libre";

/// Name of the threshold in [`crate::base::ReglasValidacion`].
pub const TOLERANCE: &str = "tolerancia_posicion_m";

/// A rule that needs the tolerance, when the project does not give it: one finding for the rule.
pub(super) fn tolerance_missing(cx: &mut Cx, rule: &'static str) {
    cx.rule_not_evaluable(
        rule,
        &format!("umbral `{TOLERANCE}` en las reglas del proyecto"),
    );
}

fn finding(rule: &str, objects: Vec<String>, message: String, at: P2) -> Hallazgo {
    Hallazgo {
        regla: rule.into(),
        severidad: Severidad::Aviso,
        objetos: objects,
        medido: None,
        umbral: None,
        unidad: String::new(),
        mensaje: message,
        falta: None,
        ubicacion: Some([at.x, at.y]),
        abscisa: None,
        threshold_source: String::new(),
    }
}

/// A length attribute of a node in metres, by the unit its family declares (m or mm).
fn length_m(n: &Node, key: &str) -> Option<f64> {
    let v = n.num(key).filter(|v| v.is_finite() && *v > 0.0)?;
    match family(&n.family)?.attr(key)?.unit {
        Unit::M => Some(v),
        Unit::Mm => Some(v / 1000.0),
        _ => None,
    }
}

/// How far from its point a node's declared plan reaches: half its diameter, or half the
/// diagonal of its length and width (the pipe may meet any wall). 0 for a point piece.
fn reach_m(n: &Node) -> f64 {
    if let Some(d) = length_m(n, "diametro_interior") {
        return d * 0.5;
    }
    match (length_m(n, "largo"), length_m(n, "ancho")) {
        (Some(a), Some(b)) => a.hypot(b) * 0.5,
        _ => 0.0,
    }
}

/// The part of a node's plan that is surely solid: half its diameter, or half the shorter side
/// (the turn of a rectangle is not data). 0 for a point piece.
fn core_m(n: &Node) -> f64 {
    if let Some(d) = length_m(n, "diametro_interior") {
        return d * 0.5;
    }
    match (length_m(n, "largo"), length_m(n, "ancho")) {
        (Some(a), Some(b)) => a.min(b) * 0.5,
        _ => 0.0,
    }
}

fn live_links(p: &Project) -> impl Iterator<Item = &Link> {
    p.links.iter().filter(|l| !l.deleted && l.path.len() >= 2)
}

fn live_nodes(p: &Project) -> impl Iterator<Item = &Node> {
    p.nodes.iter().filter(|n| !n.deleted)
}

// --- extremo_suelto ------------------------------------------------------------------------------

/// A link end that does not reach the node it names: farther from it than its declared plan
/// plus the tolerance.
pub(super) fn loose_ends(p: &Project, tolerance: f64, cx: &mut Cx) {
    const R: &str = "extremo_suelto";
    for l in live_links(p) {
        let ends = [
            (l.path[0].p2(), l.from, "inicio"),
            (l.path[l.path.len() - 1].p2(), l.to, "fin"),
        ];
        for (end, id, which) in ends {
            let Some(node) = p.node(id).filter(|n| !n.deleted) else {
                continue;
            };
            let gap = end.dist(node.pos) - reach_m(node);
            if gap > tolerance {
                cx.incumple(
                    R,
                    hallazgo(
                        R,
                        Severidad::Aviso,
                        vec![l.code.clone(), node.code.clone()],
                        gap,
                        tolerance,
                        "m",
                        format!(
                            "{}: el {which} del tramo queda a {gap:.2} m de {} (tolerancia {tolerance:.2} m)",
                            l.code, node.code
                        ),
                        Some(end),
                    ),
                );
            } else {
                cx.cumple(R);
            }
        }
    }
}

// --- puerto_libre --------------------------------------------------------------------------------

/// How many pipes and device links reach a node.
fn connections(p: &Project, n: &Node) -> usize {
    let pipes = p.tramos_de(n.id).count();
    let devices: usize = p
        .enlaces
        .iter()
        .map(|e| {
            if e.dispositivo == n.id {
                usize::from(e.desde.is_some()) + usize::from(e.hasta.is_some())
            } else {
                usize::from(e.desde == Some(n.id)) + usize::from(e.hasta == Some(n.id))
            }
        })
        .sum();
    pipes + devices
}

fn declares_free_end(n: &Node) -> bool {
    matches!(n.get(FREE_END), Some(Value::Bool(true)))
}

/// A valve, fitting or hydrant with fewer pipes than ports, unless the plan declares that it ends
/// a line (`extremo_libre`).
pub(super) fn free_ports(p: &Project, cx: &mut Cx) {
    const R: &str = "puerto_libre";
    for n in live_nodes(p) {
        let Some(Piece::Ports { count, .. }) = piece(n) else {
            continue;
        };
        let joined = connections(p, n);
        if joined >= count || declares_free_end(n) {
            cx.cumple(R);
            continue;
        }
        cx.incumple(
            R,
            finding(
                R,
                vec![n.code.clone()],
                format!(
                    "{}: {joined} de {count} bocas conectadas; puerto libre sin `{FREE_END}` declarado en el plan",
                    n.code
                ),
                n.pos,
            ),
        );
    }
}

// --- union_incompatible --------------------------------------------------------------------------

fn text(v: Option<&Value>) -> Option<&str> {
    match v {
        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.as_str()),
        _ => None,
    }
}

/// A pipe and the port of the piece it reaches with different DN, class or material. A reducer
/// joins two DN and an adapter two materials or classes, so those differences are theirs. The
/// `material` of a valve or hydrant is its body's (ductile iron on a PVC line is usual): it meets
/// the pipe by a flange or an adapter the plan does not describe, so only its DN is compared.
pub(super) fn joint_mismatch(p: &Project, cx: &mut Cx) {
    const R: &str = "union_incompatible";
    for n in live_nodes(p) {
        let Some(Piece::Ports { fitting, .. }) = piece(n) else {
            continue;
        };
        let dn_not_compared = fitting == Some(FittingType::Reduccion) || sits_on_a_main(n);
        let material_not_compared = fitting.is_none() || fitting == Some(FittingType::Adaptador);
        let port_dns: Vec<f64> = ["diametro_nominal", "dn_ramal", "dn_salida"]
            .iter()
            .filter_map(|k| n.num(k))
            .collect();
        let (material, class) = (text(n.get("material")), text(n.get("clase_tuberia")));
        for l in p.tramos_de(n.id) {
            let mut compared = false;
            let mut differences = Vec::new();
            if let (Some(dn), false, false) = (l.dn(), port_dns.is_empty(), dn_not_compared) {
                compared = true;
                if !port_dns.iter().any(|d| (d - f64::from(dn)).abs() < 0.5) {
                    differences.push(format!("DN {dn} frente a {}", join_numbers(&port_dns)));
                }
            }
            if let (Some(a), Some(b), false) =
                (text(l.get("material")), material, material_not_compared)
            {
                compared = true;
                if material_key(a) != material_key(b) {
                    differences.push(format!("material «{a}» frente a «{b}»"));
                }
            }
            if let (Some(a), Some(b), false) =
                (text(l.get("clase_tuberia")), class, material_not_compared)
            {
                compared = true;
                if a.trim().to_lowercase() != b.trim().to_lowercase() {
                    differences.push(format!("clase «{a}» frente a «{b}»"));
                }
            }
            let objects = vec![l.code.clone(), n.code.clone()];
            if !differences.is_empty() {
                cx.incumple(
                    R,
                    finding(
                        R,
                        objects,
                        format!(
                            "{} llega a {} con {} sin reducción ni adaptador",
                            l.code,
                            n.code,
                            differences.join(", ")
                        ),
                        n.pos,
                    ),
                );
            } else if compared {
                cx.cumple(R);
            } else {
                cx.no_evaluable(
                    R,
                    objects,
                    "DN, material o clase declarados a la vez en el tramo y en la pieza",
                    Some(n.pos),
                );
            }
        }
    }
}

fn join_numbers(v: &[f64]) -> String {
    v.iter()
        .map(|d| format!("{d}"))
        .collect::<Vec<_>>()
        .join(" o ")
}

// --- duplicado -----------------------------------------------------------------------------------

/// Two live objects with one code, or two of one family at one place (nodes within the
/// tolerance; links whose vertices all are, either way round).
pub(super) fn duplicates(p: &Project, tolerance: Option<f64>, cx: &mut Cx) {
    const R: &str = "duplicado";
    let mut by_code: BTreeMap<&str, Vec<P2>> = BTreeMap::new();
    for n in live_nodes(p) {
        by_code.entry(&n.code).or_default().push(n.pos);
    }
    for l in live_links(p) {
        by_code.entry(&l.code).or_default().push(l.path[0].p2());
    }
    for (code, places) in &by_code {
        if places.len() > 1 {
            cx.incumple(
                R,
                finding(
                    R,
                    vec![code.to_string()],
                    format!("{code}: {} objetos con el mismo código", places.len()),
                    places[0],
                ),
            );
        } else {
            cx.cumple(R);
        }
    }
    let Some(tolerance) = tolerance else {
        tolerance_missing(cx, R);
        return;
    };
    let cell = tolerance.max(1e-3) * 2.0;
    let key = |q: P2| ((q.x / cell).floor() as i64, (q.y / cell).floor() as i64);
    let mut grid: HashMap<(&str, i64, i64), Vec<&Node>> = HashMap::new();
    for n in live_nodes(p) {
        let (x, y) = key(n.pos);
        grid.entry((n.family.as_str(), x, y)).or_default().push(n);
    }
    let mut seen = BTreeSet::new();
    for n in live_nodes(p) {
        let (x, y) = key(n.pos);
        for (dx, dy) in (-1..=1).flat_map(|dx| (-1..=1).map(move |dy| (dx, dy))) {
            for m in grid
                .get(&(n.family.as_str(), x + dx, y + dy))
                .into_iter()
                .flatten()
            {
                if m.code <= n.code || m.pos.dist(n.pos) > tolerance {
                    continue;
                }
                if seen.insert((n.code.clone(), m.code.clone())) {
                    cx.incumple(R, same_place(&n.code, &m.code, &n.family, n.pos));
                }
            }
        }
    }
    let links: Vec<&Link> = live_links(p).collect();
    for (i, a) in links.iter().enumerate() {
        for b in &links[i + 1..] {
            if a.family == b.family && same_path(a, b, tolerance) {
                cx.incumple(R, same_place(&a.code, &b.code, &a.family, a.path[0].p2()));
            }
        }
    }
}

fn same_place(a: &str, b: &str, family: &str, at: P2) -> Hallazgo {
    finding(
        "duplicado",
        vec![a.to_string(), b.to_string()],
        format!("{a} y {b}: dos objetos de la familia {family} en el mismo sitio"),
        at,
    )
}

fn same_path(a: &Link, b: &Link, tolerance: f64) -> bool {
    a.path.len() == b.path.len()
        && (a
            .path
            .iter()
            .zip(&b.path)
            .all(|(q, r)| q.p2().dist(r.p2()) <= tolerance)
            || a.path
                .iter()
                .zip(b.path.iter().rev())
                .all(|(q, r)| q.p2().dist(r.p2()) <= tolerance))
}

// --- piezas_solapadas ----------------------------------------------------------------------------

/// Whether a pipe or a device link joins the two nodes: then they meet at their connection.
fn joined(p: &Project, a: &Node, b: &Node) -> bool {
    let pair = |x, y| (x == a.id && y == b.id) || (x == b.id && y == a.id);
    p.links.iter().any(|l| !l.deleted && pair(l.from, l.to))
        || p.enlaces.iter().any(|e| {
            [e.desde, e.hasta]
                .into_iter()
                .flatten()
                .any(|o| pair(e.dispositivo, o))
        })
}

/// Two pieces of which one sits inside the other (their solid plans overlap by more than the
/// tolerance) and that no pipe joins: a valve inside a manhole, two chambers drawn on each other.
/// Two pieces of one family at one place are a `duplicado`.
pub(super) fn overlapping_pieces(p: &Project, tolerance: f64, cx: &mut Cx) {
    const R: &str = "piezas_solapadas";
    let nodes: Vec<&Node> = live_nodes(p).collect();
    let solid: Vec<f64> = nodes.iter().map(|n| core_m(n)).collect();
    for (i, a) in nodes.iter().enumerate() {
        if solid[i] <= 0.0 {
            continue;
        }
        let mut clear = true;
        for (j, b) in nodes.iter().enumerate() {
            if i == j || (solid[j] > 0.0 && j < i) {
                continue;
            }
            let overlap = solid[i] + solid[j] - a.pos.dist(b.pos);
            let same_object = a.family == b.family && a.pos.dist(b.pos) <= tolerance;
            if overlap <= tolerance || same_object || joined(p, a, b) {
                continue;
            }
            clear = false;
            cx.incumple(
                R,
                hallazgo(
                    R,
                    Severidad::Aviso,
                    vec![b.code.clone(), a.code.clone()],
                    overlap,
                    tolerance,
                    "m",
                    format!(
                        "{} está dentro de {} ({overlap:.2} m de solape en planta) y ningún tramo los une",
                        b.code, a.code
                    ),
                    Some(b.pos),
                ),
            );
        }
        if clear {
            cx.cumple(R);
        }
    }
}

// --- cruce_sin_nodo ------------------------------------------------------------------------------

/// Whether both links reach one node near the point: they cross where they join.
fn meet_at_a_node(p: &Project, a: &Link, b: &Link, at: P2, tolerance: f64) -> bool {
    [a.from, a.to]
        .into_iter()
        .filter(|id| *id == b.from || *id == b.to)
        .filter_map(|id| p.node(id))
        .any(|n| n.pos.dist(at) <= tolerance + reach_m(n))
}

/// Two links of one network whose plans cross away from a node they share. A crossing at
/// different heights may be meant; the message gives the inverts when both are data.
pub(super) fn crossings(p: &Project, tolerance: f64, cx: &mut Cx) {
    const R: &str = "cruce_sin_nodo";
    let links: Vec<&Link> = live_links(p).collect();
    let networks: Vec<_> = links.iter().map(|l| network_of_link(l).ok()).collect();
    let mut grid = Rejilla::new(tolerance);
    for (k, l) in links.iter().enumerate() {
        for (s, w) in l.path.windows(2).enumerate() {
            grid.insertar((k, s), w[0].p2(), w[1].p2());
        }
    }
    let mut reported = BTreeSet::new();
    for (k, a) in links.iter().enumerate() {
        let Some(network) = networks[k] else { continue };
        for (s, w) in a.path.windows(2).enumerate() {
            let (a0, a1) = (w[0].p2(), w[1].p2());
            for (j, t) in grid.candidatos(a0, a1) {
                if j <= k || networks[j] != Some(network) || reported.contains(&(k, j)) {
                    continue;
                }
                let b = links[j];
                let (b0, b1) = (b.path[t].p2(), b.path[t + 1].p2());
                let (d, ta, tb) = dist_segmentos(a0, a1, b0, b1);
                if d > 1e-9 {
                    continue;
                }
                let at = a0.lerp(a1, ta);
                if meet_at_a_node(p, a, b, at, tolerance) {
                    continue;
                }
                reported.insert((k, j));
                let heights = match (solera_en(a, s, ta), solera_en(b, t, tb)) {
                    (Some(za), Some(zb)) => format!(
                        " (soleras {za:.2} y {zb:.2} m, {:.2} m de diferencia)",
                        (za - zb).abs()
                    ),
                    _ => String::new(),
                };
                cx.incumple(
                    R,
                    finding(
                        R,
                        vec![a.code.clone(), b.code.clone()],
                        format!(
                            "{} y {} se cruzan en planta sin un nodo común{heights}",
                            a.code, b.code
                        ),
                        at,
                    ),
                );
            }
        }
    }
    for k in (0..links.len()).filter(|k| networks[*k].is_some()) {
        if !reported.iter().any(|(a, b)| *a == k || *b == k) {
            cx.cumple(R);
        }
    }
}
