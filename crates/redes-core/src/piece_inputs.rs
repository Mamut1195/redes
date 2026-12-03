//! What a parametric fallback piece is drawn with when it is not its own declared data, and the
//! notes that say so (RD-I3, RD-I5, RD-I7, RD-M4, RD-M8). The fallback of `parts.rs` only draws:
//! a size it takes from somewhere else (the pipes that reach it, a drawing constant) is told in the
//! inspector, and a size it cannot read is drawn as the flat «sin dato» symbol (D4).

use crate::model::{FALLBACK_DRAWING_DIAMETER_M, Link, Node, Project};

/// Wall a manhole or a tank is drawn with when the design declares no `espesor_pared`: a drawing
/// constant, never shown as data (RD-I3).
pub const PRESENTATION_WALL_M: f64 = 0.12;

/// Height a plant is drawn with when it declares no `altura` (RD-M4).
pub const PRESENTATION_PLANT_HEIGHT_M: f64 = 4.0;

/// Families whose fallback piece is sized by its DN: fittings, valves, cocks, hydrants, meters
/// and outfalls.
const DN_SIZED: &[&str] = &[
    "comun.accesorio",
    "agua.valvula",
    "agua.llave",
    "agua.hidrante",
    "agua.medidor",
    "saneamiento.descarga",
];

/// The subtype of `saneamiento.camara` for a storm or detention tank (RD-I5).
pub const STORM_TANK: &str = "tanque_tormenta";

/// What the pipes that reach a node say about its piece (RD-I7): read from their declared data,
/// never computed into the node's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ConnectedPipes {
    /// DN (mm) every pipe reaching the node declares, when they all declare one and agree.
    pub agreed_dn_mm: Option<u32>,
    /// Angle (whole degrees) between the two pipes leaving the node in plan, when exactly two
    /// reach it.
    pub legs_angle_deg: Option<u16>,
}

/// Where the DN a piece is drawn with comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnOrigin {
    Declared,
    ConnectedPipes,
}

pub fn is_dn_sized(family: &str) -> bool {
    DN_SIZED.contains(&family)
}

fn is_bend(n: &Node) -> bool {
    n.family == "comun.accesorio" && n.ty == "codo"
}

fn positive(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite() && *x > 0.0)
}

fn declared_dn(n: &Node) -> Option<u32> {
    positive(n.num("diametro_nominal")).map(|d| d.round() as u32)
}

fn declared_angle_deg(n: &Node) -> Option<f64> {
    positive(n.num("angulo"))
}

/// Only a DN-sized node short of its own DN, or a bend short of its angle, reads its pipes.
fn reads_connected_pipes(n: &Node) -> bool {
    is_dn_sized(&n.family)
        && (declared_dn(n).is_none() || (is_bend(n) && declared_angle_deg(n).is_none()))
}

/// The pipes reaching `n` and what they agree on. Empty for a node that does not need them.
pub fn connected_pipes(p: &Project, n: &Node) -> ConnectedPipes {
    if !reads_connected_pipes(n) {
        return ConnectedPipes::default();
    }
    let links: Vec<&Link> = p
        .links
        .iter()
        .filter(|l| !l.deleted && (l.from == n.id || l.to == n.id) && l.from != l.to)
        .collect();
    ConnectedPipes {
        agreed_dn_mm: agreed_dn(&links),
        legs_angle_deg: legs_angle_deg(n, &links),
    }
}

fn agreed_dn(links: &[&Link]) -> Option<u32> {
    let first = links.first()?.dn()?;
    links.iter().all(|l| l.dn() == Some(first)).then_some(first)
}

/// Plan direction from the node along the link, toward its next vertex.
fn leg_direction(n: &Node, l: &Link) -> Option<[f64; 2]> {
    let (a, b) = if l.from == n.id {
        (l.path.first()?, l.path.get(1)?)
    } else {
        let last = l.path.len().checked_sub(1)?;
        (l.path.get(last)?, l.path.get(last.checked_sub(1)?)?)
    };
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    (len > 1e-6).then(|| [dx / len, dy / len])
}

fn legs_angle_deg(n: &Node, links: &[&Link]) -> Option<u16> {
    let [a, b] = links else {
        return None;
    };
    let (u, v) = (leg_direction(n, a)?, leg_direction(n, b)?);
    let cos = (u[0] * v[0] + u[1] * v[1]).clamp(-1.0, 1.0);
    Some(cos.acos().to_degrees().round() as u16)
}

/// The DN the piece is drawn with and where it comes from; `None` draws the «sin dato» symbol.
/// A valve on a main (air, purge) takes its outlet's DN, so the main's is not its own.
pub fn drawing_dn(n: &Node, pipes: ConnectedPipes) -> Option<(u32, DnOrigin)> {
    if let Some(dn) = declared_dn(n) {
        return Some((dn, DnOrigin::Declared));
    }
    if crate::pieces::sits_on_a_main(n) {
        return None;
    }
    pipes.agreed_dn_mm.map(|dn| (dn, DnOrigin::ConnectedPipes))
}

/// The angle between a bend's legs: the declared one, else the one its two pipes make.
pub fn bend_angle_deg(n: &Node, pipes: ConnectedPipes) -> Option<f64> {
    declared_angle_deg(n).or(pipes.legs_angle_deg.map(f64::from))
}

/// A bend needs its angle; any other piece draws without one.
pub fn missing_bend_angle(n: &Node, pipes: ConnectedPipes) -> bool {
    is_bend(n) && bend_angle_deg(n, pipes).is_none()
}

/// Declared wall thickness (m).
pub fn declared_wall_m(n: &Node) -> Option<f64> {
    positive(n.num("espesor_pared"))
}

/// The wall a manhole or a tank is drawn with: declared, or [`PRESENTATION_WALL_M`].
pub fn drawing_wall_m(n: &Node) -> f64 {
    declared_wall_m(n).unwrap_or(PRESENTATION_WALL_M)
}

/// A pumping well's declared size: `diametro_interior` (m) or its family's `diametro` (mm), which
/// is drawn as the clear diameter too (RD-M8).
fn declared_well_diameter_m(n: &Node) -> Option<f64> {
    n.inner_diameter_m().or_else(|| {
        (n.family == "saneamiento.bombeo")
            .then(|| positive(n.num("diametro")).map(|mm| mm / 1000.0))
            .flatten()
    })
}

/// Clear diameter a manhole or pumping well is drawn with: declared, or the drawing constant.
pub fn manhole_inner_diameter_m(n: &Node) -> f64 {
    declared_well_diameter_m(n).unwrap_or(FALLBACK_DRAWING_DIAMETER_M)
}

/// Outer diameter of the drawn manhole: the clear one plus a wall on each side (RD-I3).
pub fn manhole_outer_diameter_m(n: &Node) -> f64 {
    manhole_inner_diameter_m(n) + 2.0 * drawing_wall_m(n)
}

/// Declared plan of a plant (`largo` × `ancho`, m), RD-M4: never sized from its flow.
pub fn plant_footprint_m(n: &Node) -> Option<(f64, f64)> {
    Some((positive(n.num("largo"))?, positive(n.num("ancho"))?))
}

/// Height a plant is drawn with: declared `altura`, or [`PRESENTATION_PLANT_HEIGHT_M`].
pub fn plant_height_m(n: &Node) -> f64 {
    positive(n.num("altura")).unwrap_or(PRESENTATION_PLANT_HEIGHT_M)
}

/// The declared plan of a storm tank (RD-I5).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TankPlan {
    Rectangle { length_m: f64, width_m: f64 },
    Circle { inner_diameter_m: f64 },
}

/// `largo` × `ancho`, else `diametro_interior`; `None` without either.
pub fn storm_tank_plan(n: &Node) -> Option<TankPlan> {
    if let (Some(length_m), Some(width_m)) = (positive(n.num("largo")), positive(n.num("ancho"))) {
        return Some(TankPlan::Rectangle { length_m, width_m });
    }
    n.inner_diameter_m()
        .map(|inner_diameter_m| TankPlan::Circle { inner_diameter_m })
}

pub fn is_storm_tank(n: &Node) -> bool {
    n.family == "saneamiento.camara" && n.ty == STORM_TANK
}

fn metres(v: f64) -> String {
    format!("{v:.2} m")
}

/// What the fallback piece of `n` draws that is not its own declared data, in the user's words.
/// Empty for a node drawn with a baked piece, and for one whose fallback uses only its data.
pub fn fallback_drawing_notes(p: &Project, n: &Node) -> Vec<String> {
    if n.modelo.is_some() {
        return Vec::new();
    }
    if n.sin_altura() {
        return vec!["sin altura con datos: símbolo plano «sin dato»".to_string()];
    }
    let mut notes = Vec::new();
    match n.family.as_str() {
        "saneamiento.pozo" | "saneamiento.bombeo" => {
            if declared_well_diameter_m(n).is_none() {
                notes.push(format!(
                    "diámetro de dibujo {}: sin diámetro interior declarado",
                    metres(FALLBACK_DRAWING_DIAMETER_M)
                ));
            } else if n.inner_diameter_m().is_none() {
                notes.push("«diametro» declarado, dibujado como diámetro interior".to_string());
            }
            push_wall_note(n, &mut notes);
        }
        "agua.planta" => match plant_footprint_m(n) {
            None => notes.push("sin largo y ancho declarados: símbolo plano «sin dato»".into()),
            Some(_) if positive(n.num("altura")).is_none() => notes.push(format!(
                "altura de dibujo {}: sin altura declarada",
                metres(PRESENTATION_PLANT_HEIGHT_M)
            )),
            Some(_) => {}
        },
        "saneamiento.camara" if is_storm_tank(n) => match storm_tank_plan(n) {
            None => notes.push(
                "sin largo y ancho ni diámetro interior declarados: símbolo plano «sin dato»"
                    .into(),
            ),
            Some(_) => push_wall_note(n, &mut notes),
        },
        family if is_dn_sized(family) => push_dn_notes(p, n, &mut notes),
        _ => {}
    }
    notes
}

fn push_wall_note(n: &Node, notes: &mut Vec<String>) {
    if declared_wall_m(n).is_none() {
        notes.push(format!(
            "pared de {} de presentación: sin espesor de pared declarado",
            metres(PRESENTATION_WALL_M)
        ));
    }
}

fn push_dn_notes(p: &Project, n: &Node, notes: &mut Vec<String>) {
    let pipes = connected_pipes(p, n);
    match drawing_dn(n, pipes) {
        Some((dn, DnOrigin::ConnectedPipes)) => {
            notes.push(format!("DN {dn} de los tramos conectados"));
        }
        Some((_, DnOrigin::Declared)) => {}
        None if crate::pieces::sits_on_a_main(n) => notes.push(
            "sin DN propio (el de la tubería principal no es el suyo): símbolo plano «sin dato»"
                .into(),
        ),
        None => notes.push(
            "sin DN propio ni común a los tramos conectados: símbolo plano «sin dato»".into(),
        ),
    }
    if is_bend(n) && declared_angle_deg(n).is_none() {
        match pipes.legs_angle_deg {
            Some(a) => notes.push(format!("ángulo de {a}° entre los tramos conectados")),
            None => notes.push(
                "sin ángulo propio ni dos tramos conectados que lo den: símbolo plano «sin dato»"
                    .into(),
            ),
        }
    }
}
