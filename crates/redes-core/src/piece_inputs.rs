//! What a parametric fallback piece is drawn with when it is not its own declared data, and the
//! notes that say so (RD-I3, RD-I5, RD-I7, RD-I7b, RD-I7c, RD-M4, RD-M8, RD-M10). The fallback of
//! `parts.rs` only draws: a size it takes from somewhere else (the pipes that reach it, a drawing
//! constant) is told in the inspector, and a size it cannot read is drawn as the flat «sin dato»
//! symbol (D4).

use std::f64::consts::{FRAC_PI_2, PI, TAU};

use crate::family_key::Family;
use crate::model::{FALLBACK_DRAWING_DIAMETER_M, Link, Node, Project};

/// Wall a manhole or a tank is drawn with when the design declares no `espesor_pared`: a drawing
/// constant, never shown as data (RD-I3).
pub const PRESENTATION_WALL_M: f64 = 0.12;

/// Height a plant is drawn with when it declares no `altura` (RD-M4).
pub const PRESENTATION_PLANT_HEIGHT_M: f64 = 4.0;

/// Height an elevated tank's bowl is drawn with when it declares no `altura_util` (RD-M10).
pub const PRESENTATION_BOWL_HEIGHT_M: f64 = 3.0;

/// The «sin dato» symbol of a fitting is this many times the largest drawn outer diameter of
/// its pipes (or its own DN): it marks the junction without hiding it (RD-I7c, D45).
pub const SYMBOL_PIPE_SCALE: f64 = 2.0;

/// The «sin dato» symbol of a fitting with neither its own DN nor pipes with a diameter.
pub const SYMBOL_WITHOUT_PIPES_M: f64 = 0.30;

/// Thickness of the flat «sin dato» symbol.
pub const SYMBOL_THICKNESS_M: f64 = 0.05;

/// Two drawn pipe axes closer than this at a node are the same axis.
const AXIS_AGREEMENT_M: f64 = 0.01;

/// Families whose fallback piece is sized by its DN: fittings, valves, cocks, hydrants, meters
/// and outfalls.
const DN_SIZED: &[Family] = &[
    Family::Fitting,
    Family::Valve,
    Family::Cock,
    Family::Hydrant,
    Family::Meter,
    Family::Outfall,
];

/// Families drawn from their declared clear plan, `largo` × `ancho` or `diametro_interior`
/// (RD-I5, RD-M10).
const PLAN_SIZED: &[Family] = &[
    Family::Chamber,
    Family::MeterBox,
    Family::InspectionBox,
    Family::GritTrap,
    Family::GreaseTrap,
];

/// The subtype of `saneamiento.camara` for a storm or detention tank (RD-I5).
pub const STORM_TANK: &str = "tanque_tormenta";

/// What the pipes that reach a node say about its piece (RD-I7, RD-I7b, RD-I7c): read from their
/// declared data and their drawn axes, never computed into the node's own.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub struct ConnectedPipes {
    /// DN (mm) every pipe reaching the node declares, when they all declare one and agree.
    pub agreed_dn_mm: Option<u32>,
    /// How far (whole degrees) the flow turns in plan between the two pipes of a node exactly
    /// two reach: 0 for a straight run (D45).
    pub deflection_deg: Option<u16>,
    /// How an in-line piece turns in plan toward its pipes.
    pub turn: Option<PlanTurn>,
    /// Height (mm) of the drawn axis where the pipes reach the node, when they agree.
    pub axis_mm: Option<i64>,
    /// Largest drawn outer diameter (mm) of the pipes that have a diameter.
    pub largest_outer_mm: Option<u32>,
}

/// A turn in plan: mirror across the piece's own X axis first, then rotate counter-clockwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct PlanTurn {
    /// Tenths of a degree, 0..3600.
    pub heading_decideg: u16,
    pub mirrored: bool,
}

impl PlanTurn {
    pub fn heading_rad(self) -> f64 {
        f64::from(self.heading_decideg).to_radians() / 10.0
    }
}

/// Where the DN a piece is drawn with comes from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DnOrigin {
    Declared,
    ConnectedPipes,
}

/// Where the axis an in-line piece is centred on comes from (RD-I7c, D45).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AxisOrigin {
    /// The node's own `cota_eje`.
    Declared,
    /// The drawn axis of the pipes that reach it.
    ConnectedPipes,
    /// Half the drawing DN over the node's declared invert.
    AboveInvert,
}

pub fn is_dn_sized(family: &str) -> bool {
    Family::of(family).is_some_and(|f| DN_SIZED.contains(&f))
}

/// A fitting or valve that sits in the pipe: centred on its axis and turned along it (D45). A
/// hydrant stands on the ground, a meter in its box.
pub fn is_in_line(n: &Node) -> bool {
    match Family::of(&n.family) {
        Some(Family::Fitting | Family::Valve) => true,
        Some(Family::Cock) => n.ty != "hidrante",
        _ => false,
    }
}

pub fn is_plan_sized(n: &Node) -> bool {
    is_plan_sized_family(&n.family)
}

pub fn is_plan_sized_family(family: &str) -> bool {
    Family::of(family).is_some_and(|f| PLAN_SIZED.contains(&f))
}

fn is_bend(n: &Node) -> bool {
    Family::Fitting.is(&n.family) && n.ty == "codo"
}

fn positive(v: Option<f64>) -> Option<f64> {
    v.filter(|x| x.is_finite() && *x > 0.0)
}

/// An outfall declares the diameter of its pipe as `diametro`.
fn declared_dn(n: &Node) -> Option<u32> {
    positive(n.num("diametro_nominal"))
        .or_else(|| {
            Family::Outfall
                .is(&n.family)
                .then(|| positive(n.num("diametro")))
                .flatten()
        })
        .map(|d| d.round() as u32)
}

/// A bend's declared `angulo` is how far it turns the flow, as catalogues name it (D45).
fn declared_deflection_deg(n: &Node) -> Option<f64> {
    positive(n.num("angulo"))
}

fn declared_axis_m(n: &Node) -> Option<f64> {
    n.datos
        .get("cota_eje")
        .map(|d| d.valor)
        .filter(|z| z.is_finite())
}

/// The pipes reaching `n` and what they say. Empty for a node whose piece is not DN-sized.
pub fn connected_pipes(p: &Project, n: &Node) -> ConnectedPipes {
    if !is_dn_sized(&n.family) {
        return ConnectedPipes::default();
    }
    let legs: Vec<Leg> = p
        .links
        .iter()
        .filter(|l| !l.deleted && (l.from == n.id || l.to == n.id) && l.from != l.to)
        .map(|l| Leg::of(p, n, l))
        .collect();
    ConnectedPipes {
        agreed_dn_mm: agreed_dn(&legs),
        deflection_deg: deflection_deg(&legs),
        turn: is_in_line(n).then(|| plan_turn(n, &legs)).flatten(),
        axis_mm: agreed_axis_m(&legs).map(|z| (z * 1000.0).round() as i64),
        largest_outer_mm: legs
            .iter()
            .filter_map(|l| l.outer_m)
            .map(|d| (d * 1000.0).round() as u32)
            .max(),
    }
}

/// One pipe as seen from the node it reaches.
struct Leg {
    /// Plan direction from the node along the pipe.
    direction: Option<[f64; 2]>,
    dn: Option<u32>,
    /// Height of the drawn axis at the node, if the pipe has heights.
    axis_z: Option<f64>,
    outer_m: Option<f64>,
}

impl Leg {
    fn of(p: &Project, n: &Node, l: &Link) -> Leg {
        let at_start = l.from == n.id;
        let has_bore = l.dn().is_some() || positive(l.num("diametro_interior")).is_some();
        let bore = crate::pipe_layout::drawing_bore_m(p, l);
        Leg {
            direction: leg_direction(l, at_start),
            dn: l.dn(),
            axis_z: drawn_axis_at_end(l, at_start, bore),
            outer_m: has_bore.then(|| bore + 2.0 * l.espesor_pared_m()),
        }
    }
}

fn leg_direction(l: &Link, at_start: bool) -> Option<[f64; 2]> {
    let (a, b) = if at_start {
        (l.path.first()?, l.path.get(1)?)
    } else {
        let last = l.path.len().checked_sub(1)?;
        (l.path.get(last)?, l.path.get(last.checked_sub(1)?)?)
    };
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let len = dx.hypot(dy);
    (len > 1e-6).then(|| [dx / len, dy / len])
}

/// The pipe's axis where it is drawn at that end: the declared height moved from its reference
/// to the axis, as `pipe_layout::drawn_axis` places the solid (D27).
fn drawn_axis_at_end(l: &Link, at_start: bool, bore_m: f64) -> Option<f64> {
    if l.drawing() == crate::model::PipeDrawing::WithoutHeights {
        return None;
    }
    let end = if at_start {
        l.path.first()?
    } else {
        l.path.last()?
    };
    Some(end.z + l.axis_rise_m(bore_m)).filter(|z| z.is_finite())
}

fn agreed_dn(legs: &[Leg]) -> Option<u32> {
    let first = legs.first()?.dn?;
    legs.iter().all(|l| l.dn == Some(first)).then_some(first)
}

fn agreed_axis_m(legs: &[Leg]) -> Option<f64> {
    let mut axes = legs.iter().filter_map(|l| l.axis_z);
    let first = axes.next()?;
    axes.all(|z| (z - first).abs() <= AXIS_AGREEMENT_M)
        .then_some(first)
}

fn dot(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[0] + u[1] * v[1]
}

fn cross(u: [f64; 2], v: [f64; 2]) -> f64 {
    u[0] * v[1] - u[1] * v[0]
}

fn deflection_deg(legs: &[Leg]) -> Option<u16> {
    let [a, b] = legs else {
        return None;
    };
    let (u, v) = (a.direction?, b.direction?);
    let between = dot(u, v).clamp(-1.0, 1.0).acos().to_degrees();
    Some((180.0 - between).round() as u16)
}

/// How the piece of `parts.rs` turns so its legs lie along its pipes: a bend's first leg on its
/// first pipe and its second toward the other; a tee's run on the two pipes most nearly in line
/// and its branch toward the third; a reducer's small end toward the smaller pipe; a cap
/// continuing its pipe; a valve's body along its first pipe.
fn plan_turn(n: &Node, legs: &[Leg]) -> Option<PlanTurn> {
    let dirs: Vec<([f64; 2], Option<u32>)> = legs
        .iter()
        .filter_map(|l| l.direction.map(|d| (d, l.dn)))
        .collect();
    let first = dirs.first()?.0;
    let angle = |d: [f64; 2]| d[1].atan2(d[0]);
    let fitting = Family::Fitting.is(&n.family);
    let (heading, mirrored) = match n.ty.as_str() {
        "codo" | "tee" if fitting => {
            let (run, other) = run_and_branch(first, &dirs);
            (angle(run), other.is_some_and(|o| cross(run, o) < 0.0))
        }
        "reduccion" if fitting => (angle(smaller_leg(&dirs).unwrap_or(first)), false),
        "cruz" | "union" if fitting => (angle(first), false),
        _ if fitting => (angle(first) + PI, false),
        _ => (angle(first) - FRAC_PI_2, false),
    };
    let decideg = (heading.rem_euclid(TAU).to_degrees() * 10.0).round() as u32 % 3600;
    Some(PlanTurn {
        heading_decideg: decideg as u16,
        mirrored,
    })
}

/// The leg the piece runs along and the one it turns toward: with three pipes, the run is the
/// pair most nearly opposite and the branch the third; otherwise the first and the second.
fn run_and_branch(
    first: [f64; 2],
    dirs: &[([f64; 2], Option<u32>)],
) -> ([f64; 2], Option<[f64; 2]>) {
    if let [a, b, c] = dirs {
        let pairs = [(a.0, b.0, c.0), (a.0, c.0, b.0), (b.0, c.0, a.0)];
        if let Some((run, _, branch)) = pairs
            .into_iter()
            .min_by(|x, y| dot(x.0, x.1).total_cmp(&dot(y.0, y.1)))
        {
            return (run, Some(branch));
        }
    }
    (first, dirs.get(1).map(|d| d.0))
}

fn smaller_leg(dirs: &[([f64; 2], Option<u32>)]) -> Option<[f64; 2]> {
    let [(da, Some(a)), (db, Some(b))] = dirs else {
        return None;
    };
    match a.cmp(b) {
        std::cmp::Ordering::Less => Some(*da),
        std::cmp::Ordering::Greater => Some(*db),
        std::cmp::Ordering::Equal => None,
    }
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

/// How far a bend turns the flow: the declared `angulo`, else the deflection of its two pipes.
pub fn bend_deflection_deg(n: &Node, pipes: ConnectedPipes) -> Option<f64> {
    declared_deflection_deg(n).or(pipes.deflection_deg.map(f64::from))
}

/// The angle between a bend's two legs, which is what the piece draws: 135° for a 45° bend.
pub fn bend_branches_angle_deg(n: &Node, pipes: ConnectedPipes) -> Option<f64> {
    bend_deflection_deg(n, pipes).map(|d| 180.0 - d)
}

/// A bend needs its angle; any other piece draws without one.
pub fn missing_bend_angle(n: &Node, pipes: ConnectedPipes) -> bool {
    is_bend(n) && bend_deflection_deg(n, pipes).is_none()
}

/// The height an in-line piece is centred on (RD-I7c, D45): its declared `cota_eje`, else the
/// drawn axis its pipes agree on, else half its drawing DN over its declared invert, as a pipe
/// solid is placed (D27). `None` for any other piece, and for one with none of these.
pub fn in_line_axis_m(n: &Node, pipes: ConnectedPipes) -> Option<(f64, AxisOrigin)> {
    if !is_in_line(n) {
        return None;
    }
    if let Some(z) = declared_axis_m(n) {
        return Some((z, AxisOrigin::Declared));
    }
    if let Some(mm) = pipes.axis_mm {
        return Some((mm as f64 / 1000.0, AxisOrigin::ConnectedPipes));
    }
    let invert = n.cota_solera()?;
    let (dn, _) = drawing_dn(n, pipes)?;
    Some((invert + f64::from(dn) / 2000.0, AxisOrigin::AboveInvert))
}

/// [`in_line_axis_m`] over the node's local origin (its stored invert), in whole mm: the piece
/// is built that far up, and the mesh cache keys on it.
pub fn axis_lift_mm(n: &Node, pipes: ConnectedPipes) -> Option<i64> {
    in_line_axis_m(n, pipes).map(|(z, _)| ((z - n.z_invert) * 1000.0).round() as i64)
}

/// Diameter of the flat «sin dato» symbol: a DN-sized piece's own DN or its pipes' largest drawn
/// outer diameter, times [`SYMBOL_PIPE_SCALE`], else [`SYMBOL_WITHOUT_PIPES_M`]; any other piece
/// keeps its declared clear diameter or its drawing one (RD-I7c).
pub fn symbol_diameter_m(n: &Node, pipes: ConnectedPipes) -> f64 {
    if !is_dn_sized(&n.family) {
        return declared_clear_diameter_m(n).unwrap_or_else(|| n.drawing_diameter_m());
    }
    declared_dn(n)
        .or(pipes.largest_outer_mm)
        .map_or(SYMBOL_WITHOUT_PIPES_M, |mm| {
            SYMBOL_PIPE_SCALE * f64::from(mm) / 1000.0
        })
}

/// Declared wall thickness (m).
pub fn declared_wall_m(n: &Node) -> Option<f64> {
    positive(n.num("espesor_pared"))
}

/// The wall a manhole or a tank is drawn with: declared, or [`PRESENTATION_WALL_M`].
pub fn drawing_wall_m(n: &Node) -> f64 {
    declared_wall_m(n).unwrap_or(PRESENTATION_WALL_M)
}

/// A pumping well's or a ground tank's declared size: `diametro_interior` (m) or its family's
/// `diametro` (mm), which is drawn as the clear diameter too (RD-M8, RD-M10).
fn declared_clear_diameter_m(n: &Node) -> Option<f64> {
    n.inner_diameter_m().or_else(|| {
        matches!(
            Family::of(&n.family),
            Some(Family::SewerPumping | Family::WaterTank)
        )
        .then(|| positive(n.num("diametro")).map(|mm| mm / 1000.0))
        .flatten()
    })
}

/// Clear diameter a manhole or pumping well is drawn with: declared, or the drawing constant.
pub fn manhole_inner_diameter_m(n: &Node) -> f64 {
    declared_clear_diameter_m(n).unwrap_or(FALLBACK_DRAWING_DIAMETER_M)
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

/// The declared clear plan of a chamber, box or storm tank (RD-I5, RD-M10).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum TankPlan {
    Rectangle { length_m: f64, width_m: f64 },
    Circle { inner_diameter_m: f64 },
}

/// `largo` × `ancho`, else `diametro_interior`; `None` without either.
pub fn declared_plan(n: &Node) -> Option<TankPlan> {
    if let (Some(length_m), Some(width_m)) = (positive(n.num("largo")), positive(n.num("ancho"))) {
        return Some(TankPlan::Rectangle { length_m, width_m });
    }
    n.inner_diameter_m()
        .map(|inner_diameter_m| TankPlan::Circle { inner_diameter_m })
}

pub fn is_storm_tank(n: &Node) -> bool {
    Family::Chamber.is(&n.family) && n.ty == STORM_TANK
}

fn is_elevated_tank(n: &Node) -> bool {
    Family::WaterTank.is(&n.family) && n.ty.contains("elevado")
}

/// How a water tank is drawn (RD-M10): never sized from its volume.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum WaterTank {
    /// On the ground: its clear diameter, else its clear plan.
    Round {
        inner_diameter_m: f64,
    },
    Rectangular {
        length_m: f64,
        width_m: f64,
    },
    /// On a shaft: the bowl's `diametro`, the shaft's `altura_fuste` and the bowl's height.
    Elevated {
        bowl_diameter_m: f64,
        shaft_height_m: f64,
        bowl_height_m: f64,
    },
}

/// The declared size of a water tank; `None` draws the «sin dato» symbol.
pub fn water_tank(n: &Node) -> Option<WaterTank> {
    if is_elevated_tank(n) {
        return Some(WaterTank::Elevated {
            bowl_diameter_m: positive(n.num("diametro"))? / 1000.0,
            shaft_height_m: positive(n.num("altura_fuste"))?,
            bowl_height_m: positive(n.num("altura_util")).unwrap_or(PRESENTATION_BOWL_HEIGHT_M),
        });
    }
    if let Some(inner_diameter_m) = declared_clear_diameter_m(n) {
        return Some(WaterTank::Round { inner_diameter_m });
    }
    let (length_m, width_m) = plant_footprint_m(n)?;
    Some(WaterTank::Rectangular { length_m, width_m })
}

fn metres(v: f64) -> String {
    format!("{v:.2} m")
}

const SYMBOL: &str = "símbolo plano «sin dato»";

/// What the fallback piece of `n` draws that is not its own declared data, in the user's words.
/// Empty for a node drawn with a baked piece, and for one whose fallback uses only its data.
pub fn fallback_drawing_notes(p: &Project, n: &Node) -> Vec<String> {
    if n.modelo.is_some() {
        return Vec::new();
    }
    if is_in_line(n) {
        return in_line_notes(n, connected_pipes(p, n));
    }
    if n.sin_altura() {
        return vec![format!("sin altura con datos: {SYMBOL}")];
    }
    let mut notes = Vec::new();
    match Family::of(&n.family) {
        Some(Family::Manhole | Family::SewerPumping) => {
            if declared_clear_diameter_m(n).is_none() {
                notes.push(format!(
                    "diámetro de dibujo {}: sin diámetro interior declarado",
                    metres(FALLBACK_DRAWING_DIAMETER_M)
                ));
            } else if n.inner_diameter_m().is_none() {
                notes.push("«diametro» declarado, dibujado como diámetro interior".to_string());
            }
            push_wall_note(n, &mut notes);
        }
        Some(Family::TreatmentPlant) => match plant_footprint_m(n) {
            None => notes.push(format!("sin largo y ancho declarados: {SYMBOL}")),
            Some(_) if positive(n.num("altura")).is_none() => notes.push(format!(
                "altura de dibujo {}: sin altura declarada",
                metres(PRESENTATION_PLANT_HEIGHT_M)
            )),
            Some(_) => {}
        },
        Some(Family::WaterTank) => push_water_tank_notes(n, &mut notes),
        _ if is_plan_sized(n) => match declared_plan(n) {
            None => notes.push(format!(
                "sin largo y ancho ni diámetro interior declarados: {SYMBOL}"
            )),
            Some(_) => push_wall_note(n, &mut notes),
        },
        _ if is_dn_sized(&n.family) => push_dn_notes(n, connected_pipes(p, n), &mut notes),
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

fn push_water_tank_notes(n: &Node, notes: &mut Vec<String>) {
    match water_tank(n) {
        None if is_elevated_tank(n) => notes.push(format!(
            "sin diámetro de la cuba o altura del fuste declarados: {SYMBOL}"
        )),
        None => notes.push(format!(
            "sin diámetro ni largo y ancho declarados: {SYMBOL}"
        )),
        Some(WaterTank::Elevated { .. }) => {
            if positive(n.num("altura_util")).is_none() {
                notes.push(format!(
                    "cuba de {} de alto de dibujo: sin altura útil declarada",
                    metres(PRESENTATION_BOWL_HEIGHT_M)
                ));
            }
        }
        Some(_) => {
            if n.inner_diameter_m().is_none() && positive(n.num("diametro")).is_some() {
                notes.push("«diametro» declarado, dibujado como diámetro interior".to_string());
            }
            push_wall_note(n, notes);
        }
    }
}

fn in_line_notes(n: &Node, pipes: ConnectedPipes) -> Vec<String> {
    let mut notes = Vec::new();
    match in_line_axis_m(n, pipes) {
        None => {
            notes.push(format!(
                "sin cota del eje, ni tramos con cotas, ni solera declarada: {SYMBOL}"
            ));
            return notes;
        }
        Some((_, AxisOrigin::ConnectedPipes)) => {
            notes.push("centrado en el eje dibujado de los tramos conectados".to_string());
        }
        Some((_, AxisOrigin::AboveInvert)) => {
            notes.push("eje a medio DN sobre la solera declarada".to_string());
        }
        Some((_, AxisOrigin::Declared)) => {}
    }
    push_dn_notes(n, pipes, &mut notes);
    notes
}

fn push_dn_notes(n: &Node, pipes: ConnectedPipes, notes: &mut Vec<String>) {
    match drawing_dn(n, pipes) {
        Some((dn, DnOrigin::ConnectedPipes)) => {
            notes.push(format!("DN {dn} de los tramos conectados"));
        }
        Some((_, DnOrigin::Declared)) => {}
        None if crate::pieces::sits_on_a_main(n) => notes.push(format!(
            "sin DN propio (el de la tubería principal no es el suyo): {SYMBOL}"
        )),
        None => notes.push(format!(
            "sin DN propio ni común a los tramos conectados: {SYMBOL}"
        )),
    }
    if is_bend(n) && declared_deflection_deg(n).is_none() {
        match pipes.deflection_deg {
            Some(a) => notes.push(format!("desviación de {a}° entre los tramos conectados")),
            None => notes.push(format!(
                "sin ángulo propio ni dos tramos conectados que lo den: {SYMBOL}"
            )),
        }
    }
}
