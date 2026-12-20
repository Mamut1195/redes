//! What a parametric fallback piece is drawn with when it is not its own declared data, and the
//! notes that say so (RD-I3, RD-I5, RD-I7, RD-I7b, RD-I7c, RD-M4, RD-M8, RD-M10, RD-M10b). The fallback of
//! `parts.rs` only draws: a size it takes from somewhere else (the pipes that reach it, a drawing
//! constant) is told in the inspector, and a size it cannot read is drawn as the flat «sin dato»
//! symbol (D4).

use std::f64::consts::{FRAC_PI_2, PI, TAU};
use std::sync::LazyLock;

use crate::family_key::Family;
use crate::model::{ElementId, FALLBACK_DRAWING_DIAMETER_M, Link, Node, Project};

/// Wall a manhole or a tank is drawn with when the design declares no `espesor_pared`: a drawing
/// constant, never shown as data (RD-I3).
pub const PRESENTATION_WALL_M: f64 = 0.12;

/// Height a plant is drawn with when it declares no `altura` (RD-M4).
pub const PRESENTATION_PLANT_HEIGHT_M: f64 = 4.0;

/// Height an elevated tank's bowl is drawn with when it declares no `altura_util` (RD-M10).
pub const PRESENTATION_BOWL_HEIGHT_M: f64 = 3.0;

/// Roof slab of a tank that declares no `espesor_losa` (RD-M10b).
pub const PRESENTATION_ROOF_M: f64 = 0.12;

/// Step between the rungs of a ladder that declares neither its step nor its count (RD-M10b).
pub const PRESENTATION_LADDER_STEP_M: f64 = 0.30;

/// Width of a ladder that declares no `ancho` (RD-M10b).
pub const PRESENTATION_LADDER_WIDTH_M: f64 = 0.36;

/// Stretch of a receiving body drawn across its declared width: the registry gives it no length
/// (RD-M10b).
pub const PRESENTATION_STRETCH_M: f64 = 14.0;

/// Shaft of a benchmark: the registry has no section for it (RD-M10b).
pub const PRESENTATION_BENCHMARK_SHAFT_M: f64 = 0.12;

/// An outfall's headwall without its declared width is this many times its DN wide (RD-M10b).
pub const PRESENTATION_HEADWALL_WIDTH_DN: f64 = 3.0;

/// Height of an outfall's headwall without a declared `altura_muro` (RD-M10b).
pub const PRESENTATION_HEADWALL_HEIGHT_M: f64 = 1.5;

/// Thickness of an outfall's headwall without a declared `espesor_cabezal` (RD-M10b).
pub const PRESENTATION_HEADWALL_THICKNESS_M: f64 = 0.45;

/// Flange of a dismantling joint or a flange adapter that declares no `espesor_brida`: the same
/// drawing shape its recipe takes (RD-M9, D81).
pub const PRESENTATION_FLANGE_THICKNESS_M: f64 = 0.025;

/// Wall of a road culvert that declares no `espesor_pared`: the same drawing shape its recipe
/// takes (RD-M9, D81).
pub const PRESENTATION_CULVERT_WALL_M: f64 = 0.10;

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
    Family::TricklingFilter,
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
    /// How an in-line piece turns in plan toward its pipes; for a screen, how its channel turns
    /// along the flow (VR-07).
    pub turn: Option<PlanTurn>,
    /// Height (mm) of the drawn axis where the pipes reach the node, when they agree.
    pub axis_mm: Option<i64>,
    /// Largest drawn outer diameter (mm) of the pipes that have a diameter.
    pub largest_outer_mm: Option<u32>,
    /// Widest outer diameter (mm, rounded up) the pipes reaching the node are drawn with, as the
    /// painter and the static geometry draw them (`Link::diametro_exterior_m`): the legs of a
    /// fallback fitting cover it (VR-05).
    pub widest_drawn_pipe_mm: Option<u32>,
}

impl ConnectedPipes {
    /// [`ConnectedPipes::widest_drawn_pipe_mm`] in metres, as the fallback fitting is drawn around
    /// it: the piece, the trim of its pipes and its notes read the same body.
    pub fn widest_drawn_pipe_m(&self) -> Option<f32> {
        self.widest_drawn_pipe_mm.map(|mm| mm as f32 / 1000.0)
    }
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

/// The pipes reaching `n` and what they say. A screen only takes from them how its channel turns
/// (VR-07); empty for any other node whose piece is not DN-sized.
pub fn connected_pipes(p: &Project, n: &Node) -> ConnectedPipes {
    if Family::Screen.is(&n.family) {
        return ConnectedPipes {
            turn: screen_channel_turn(p, n),
            ..ConnectedPipes::default()
        };
    }
    if !is_dn_sized(&n.family) {
        return ConnectedPipes::default();
    }
    let legs = legs_of(p, n);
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
        widest_drawn_pipe_mm: legs
            .iter()
            .filter_map(|l| l.drawn_outer_m)
            .map(|d| (d * 1000.0).ceil() as u32)
            .max(),
    }
}

/// A bend's declared `angulo` beside how far its two pipes turn the flow in plan (RD-I7d), in
/// degrees, for `validar` to compare: the drawing keeps the declared one (D45 a).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BendAngles {
    pub declared_deg: f64,
    /// `None` unless exactly two pipes with a direction in plan reach the bend.
    pub between_pipes_deg: Option<f64>,
}

/// [`BendAngles`] of a bend that declares its `angulo`; `None` for any other node.
pub fn bend_angles(p: &Project, n: &Node) -> Option<BendAngles> {
    if !is_bend(n) {
        return None;
    }
    Some(BendAngles {
        declared_deg: declared_deflection_deg(n)?,
        between_pipes_deg: deflection(&legs_of(p, n)),
    })
}

/// Read through the project's node → links index, so every pipe end that asks for its fitting's
/// mouth costs the node's degree, not a walk of every link (VR-05).
fn legs_of(p: &Project, n: &Node) -> Vec<Leg> {
    p.tramos_de(n.id)
        .filter(|l| l.from != l.to)
        .map(|l| Leg::of(p, n, l))
        .collect()
}

/// One pipe as seen from the node it reaches.
struct Leg {
    /// Plan direction from the node along the pipe.
    direction: Option<[f64; 2]>,
    dn: Option<u32>,
    /// Height of the drawn axis at the node, if the pipe has heights.
    axis_z: Option<f64>,
    outer_m: Option<f64>,
    drawn_outer_m: Option<f64>,
}

impl Leg {
    fn of(p: &Project, n: &Node, l: &Link) -> Leg {
        let at_start = l.from == n.id;
        let has_bore = l.dn().is_some() || positive(l.num("diametro_interior")).is_some();
        let bore = crate::port_frame::drawing_bore_m(p, l);
        Leg {
            direction: leg_direction(l, at_start),
            dn: l.dn(),
            axis_z: drawn_axis_at_end(l, at_start, bore),
            outer_m: has_bore.then(|| bore + 2.0 * l.espesor_pared_m()),
            drawn_outer_m: Some(l.diametro_exterior_m()).filter(|d| d.is_finite() && *d > 0.0),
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

fn deflection(legs: &[Leg]) -> Option<f64> {
    let [a, b] = legs else {
        return None;
    };
    let (u, v) = (a.direction?, b.direction?);
    let between = dot(u, v).clamp(-1.0, 1.0).acos().to_degrees();
    Some(180.0 - between)
}

fn deflection_deg(legs: &[Leg]) -> Option<u16> {
    deflection(legs).map(|d| d.round() as u16)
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
    Some(heading_turn(heading, mirrored))
}

/// A heading in plan (radians, counter-clockwise from +X) as the tenths of a degree a piece turns.
fn heading_turn(heading: f64, mirrored: bool) -> PlanTurn {
    let decideg = (heading.rem_euclid(TAU).to_degrees() * 10.0).round() as u32 % 3600;
    PlanTurn {
        heading_decideg: decideg as u16,
        mirrored,
    }
}

/// How the channel of a fallback screen turns in plan (VR-07): its +X, where the recipe leans its
/// bars (downstream), runs along the flow of the first pipe by code that leaves the screen, toward
/// the next unit of the plant; without one, along the flow of the first that reaches it. A pipe
/// that comes from the side enters through a wall, as in the baked piece. `None` without a pipe
/// with a direction in plan at the screen.
fn screen_channel_turn(p: &Project, n: &Node) -> Option<PlanTurn> {
    let mut links: Vec<&Link> = p.tramos_de(n.id).filter(|l| l.from != l.to).collect();
    links.sort_by(|a, b| a.code.cmp(&b.code));
    let flow_out = |l: &&Link| {
        (l.from == n.id)
            .then(|| pipe_direction_at(l, n.id))
            .flatten()
    };
    let flow_in = |l: &&Link| {
        (l.to == n.id)
            .then(|| pipe_direction_at(l, n.id))
            .flatten()
            .map(|d| [-d[0], -d[1]])
    };
    let downstream = links
        .iter()
        .find_map(flow_out)
        .or_else(|| links.iter().find_map(flow_in))?;
    Some(heading_turn(downstream[1].atan2(downstream[0]), false))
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

/// The plan direction a valve's fallback body is drawn along: [`plan_turn`] turns the piece's own
/// Y axis onto its first pipe (D45). `None` when no pipe gives it a direction.
pub fn valve_axis_in_plan(pipes: ConnectedPipes) -> Option<[f64; 2]> {
    let (s, c) = (pipes.turn?.heading_rad() + FRAC_PI_2).sin_cos();
    Some([c, s])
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

/// How far in plan a pipe may run off a leg of a fallback fitting and still be drawn from its mouth
/// (VR-05). Trimmed at the mouth, its axis ends `leg × sin(off)` from the leg's axis; the thinnest
/// leg for its length (DN 20 and below: radius 0.011 m across 0.12 m) keeps that end inside even
/// across the flats of its eight sides up to asin(0.0847) = 4.86°. A pipe farther off runs to the
/// centre, inside the body, as it did before the mouths: trimmed in its own direction it would
/// stop short of the body (0.099 m from a 45° bend whose pipes turn 90°).
pub const MOUTH_ALIGNMENT_DEG: f64 = 4.0;

/// From the node to the mouth of the leg of its fallback piece a pipe reaching it in plan along
/// `toward` is drawn from (VR-05): `None` where its piece has no mouths (a cap, a flanged
/// fitting), it is drawn as the «sin dato» symbol (the same cases [`crate::view`] draws so), the
/// pipe has no direction in plan where it reaches the node (its first run is vertical), or no leg
/// points along the pipe within [`MOUTH_ALIGNMENT_DEG`] (a bend whose declared angle differs from
/// its pipes', D45).
pub fn fallback_fitting_mouth_m(
    n: &Node,
    pipes: ConnectedPipes,
    toward: Option<[f64; 2]>,
) -> Option<f64> {
    if !Family::Fitting.is(&n.family) || is_flanged_fitting(n) || missing_bend_angle(n, pipes) {
        return None;
    }
    axis_lift_mm(n, pipes)?;
    let (dn, _) = drawing_dn(n, pipes)?;
    let toward = toward?;
    let branches = bend_branches_angle_deg(n, pipes).unwrap_or_default();
    let along_a_leg = crate::parts::fitting_leg_directions(&n.ty, branches)
        .into_iter()
        .map(|leg| turned_in_plan(leg, pipes.turn))
        .any(|leg| dot(leg, toward) >= MOUTH_ALIGNMENT_DEG.to_radians().cos());
    along_a_leg
        .then(|| {
            crate::parts::fitting_leg_m(
                &n.ty,
                dn,
                branches as f32,
                declared_bend_radius_m(n),
                pipes.widest_drawn_pipe_m(),
            )
            .map(f64::from)
        })
        .flatten()
}

/// A bend's declared `radio_curvatura` (m), as declared: [`crate::parts::bend_layout`] says
/// whether it can be drawn.
pub fn declared_bend_radius_m(n: &Node) -> Option<f64> {
    is_bend(n).then(|| n.num("radio_curvatura")).flatten()
}

/// A direction in the piece's frame turned as [`crate::view`] turns the piece: mirrored across its
/// X axis first, then rotated counter-clockwise.
fn turned_in_plan(d: [f64; 2], turn: Option<PlanTurn>) -> [f64; 2] {
    let Some(turn) = turn else {
        return d;
    };
    let [x, y] = if turn.mirrored { [d[0], -d[1]] } else { d };
    let (s, c) = turn.heading_rad().sin_cos();
    [x * c - y * s, x * s + y * c]
}

/// A direction in plan taken back into the frame of a piece turned by `turn`: the inverse of
/// [`turned_in_plan`].
fn into_piece_frame(d: [f64; 2], turn: Option<PlanTurn>) -> [f64; 2] {
    let Some(turn) = turn else {
        return d;
    };
    let (s, c) = turn.heading_rad().sin_cos();
    let [x, y] = [d[0] * c + d[1] * s, d[1] * c - d[0] * s];
    if turn.mirrored { [x, -y] } else { [x, y] }
}

/// Plan direction from `node` along the link where it reaches it; `None` when its first run there
/// has no length in plan.
pub fn pipe_direction_at(l: &Link, node: ElementId) -> Option<[f64; 2]> {
    leg_direction(l, l.from == node)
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

/// Thickness of a tank's roof slab: declared `espesor_losa`, or [`PRESENTATION_ROOF_M`].
pub fn roof_thickness_m(n: &Node) -> f64 {
    positive(n.num("espesor_losa")).unwrap_or(PRESENTATION_ROOF_M)
}

/// A tank draws its outside ladder only when the design declares its material, as the chambers
/// draw their rungs (council of 01/12 on F20-05, Q3).
pub fn tank_has_ladder(n: &Node) -> bool {
    n.attrs
        .get("material_escalera")
        .and_then(|v| v.as_str())
        .is_some_and(|m| !m.trim().is_empty())
}

/// Declared diameter (m) of an elevated tank's shaft; without it the bowl stands on four legs of
/// drawing.
pub fn tank_shaft_diameter_m(n: &Node) -> Option<f64> {
    millimetres(n, "diametro_fuste")
}

fn millimetres(n: &Node, key: &str) -> Option<f64> {
    positive(n.num(key)).map(|mm| mm / 1000.0)
}

/// Declared `largo` × `ancho` × `altura` of a thrust block (m), RD-M10b.
pub fn thrust_block_m(n: &Node) -> Option<(f64, f64, f64)> {
    let (length, width) = plant_footprint_m(n)?;
    Some((length, width, positive(n.num("altura"))?))
}

/// Declared height of a benchmark over its base (m).
pub fn benchmark_height_m(n: &Node) -> Option<f64> {
    positive(n.num("altura"))
}

/// Declared side of a benchmark's plate (m); without it no plate is drawn.
pub fn benchmark_plate_m(n: &Node) -> Option<f64> {
    millimetres(n, "lado_placa")
}

/// The declared size of a cover (RD-M10b).
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum CoverShape {
    Round { diameter_m: f64 },
    Rectangle { length_m: f64, width_m: f64 },
}

/// `diametro_tapa` or `diametro` (mm, the clear opening), else `lado`, `lado_mayor` ×
/// `lado_menor` (mm) or `largo` × `ancho` (m); `None` draws the «sin dato» symbol.
pub fn cover_shape(n: &Node) -> Option<CoverShape> {
    if let Some(diameter_m) = millimetres(n, "diametro_tapa").or_else(|| millimetres(n, "diametro"))
    {
        return Some(CoverShape::Round { diameter_m });
    }
    let (length_m, width_m) = millimetres(n, "lado")
        .map(|side| (side, side))
        .or_else(|| Some((millimetres(n, "lado_mayor")?, millimetres(n, "lado_menor")?)))
        .or_else(|| plant_footprint_m(n))?;
    Some(CoverShape::Rectangle { length_m, width_m })
}

/// Declared height of a ladder: `altura`, or its `longitud`.
pub fn ladder_height_m(n: &Node) -> Option<f64> {
    positive(n.num("altura")).or_else(|| positive(n.num("longitud")))
}

/// Declared step between rungs: `paso`, `separacion_vertical`, or its height over the declared
/// `numero_peldanos`.
pub fn ladder_step_m(n: &Node) -> Option<f64> {
    positive(n.num("paso"))
        .or_else(|| positive(n.num("separacion_vertical")))
        .or_else(|| Some(ladder_height_m(n)? / positive(n.num("numero_peldanos"))?))
}

pub fn ladder_width_m(n: &Node) -> Option<f64> {
    positive(n.num("ancho"))
}

/// Declared width of a receiving body (m).
pub fn receiving_body_width_m(n: &Node) -> Option<f64> {
    positive(n.num("ancho"))
}

/// The declared length of a crossing: `longitud_cruce`, or the span of an aerial one.
pub fn crossing_length_m(n: &Node) -> Option<f64> {
    positive(n.num("longitud_cruce")).or_else(|| positive(n.num("luz_apoyo")))
}

/// Declared diameter of a crossing's sleeve (m); without it the crossing is drawn as a line.
pub fn crossing_sleeve_m(n: &Node) -> Option<f64> {
    millimetres(n, "diametro_camisa")
}

/// Declared plan and `altura` of a catchment: `largo` × `ancho`, else its `diametro` (mm).
pub fn catchment(n: &Node) -> Option<(TankPlan, f64)> {
    let plan = match plant_footprint_m(n) {
        Some((length_m, width_m)) => TankPlan::Rectangle { length_m, width_m },
        None => TankPlan::Circle {
            inner_diameter_m: millimetres(n, "diametro")?,
        },
    };
    Some((plan, positive(n.num("altura"))?))
}

/// Declared `largo_util` × `ancho` of a storm inlet (m).
pub fn storm_inlet_plan_m(n: &Node) -> Option<(f64, f64)> {
    Some((positive(n.num("largo_util"))?, positive(n.num("ancho"))?))
}

/// Declared number of bars of a storm inlet's grate; without it the grate is a plain plate.
pub fn storm_inlet_bars(n: &Node) -> Option<u32> {
    positive(n.num("numero_barras")).map(|b| b.round() as u32)
}

/// An outfall's headwall: declared or of presentation, each measure on its own (RD-M10b).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Headwall {
    pub width_m: f64,
    pub height_m: f64,
    pub thickness_m: f64,
}

pub fn outfall_headwall(n: &Node, dn_mm: u32) -> Headwall {
    Headwall {
        width_m: positive(n.num("ancho_cabezal"))
            .unwrap_or(PRESENTATION_HEADWALL_WIDTH_DN * f64::from(dn_mm) / 1000.0),
        height_m: positive(n.num("altura_muro")).unwrap_or(PRESENTATION_HEADWALL_HEIGHT_M),
        thickness_m: positive(n.num("espesor_cabezal"))
            .unwrap_or(PRESENTATION_HEADWALL_THICKNESS_M),
    }
}

/// Declared `longitud_zampeado` and `espesor_zampeado` of an outfall's apron; without them no
/// apron is drawn.
pub fn outfall_apron_m(n: &Node) -> Option<(f64, f64)> {
    Some((
        positive(n.num("longitud_zampeado"))?,
        positive(n.num("espesor_zampeado"))?,
    ))
}

/// A dismantling joint or a flange adapter (RD-M9): its declared face-to-face length and flange
/// diameter; the adapter has its only flange at the reference port.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FlangedFitting {
    pub length_m: f64,
    pub flange_diameter_m: f64,
    pub flange_thickness_m: f64,
    pub one_flange: bool,
}

pub fn is_flanged_fitting(n: &Node) -> bool {
    Family::Fitting.is(&n.family) && crate::pieces::FLANGED_IN_LINE.contains(&n.ty.as_str())
}

/// `None` when it is not one or does not declare its length and flange: the «sin dato» symbol.
pub fn flanged_fitting(n: &Node) -> Option<FlangedFitting> {
    if !is_flanged_fitting(n) {
        return None;
    }
    Some(FlangedFitting {
        length_m: positive(n.num("longitud_cara_a_cara"))?,
        flange_diameter_m: millimetres(n, "diametro_brida")?,
        flange_thickness_m: millimetres(n, "espesor_brida")
            .unwrap_or(PRESENTATION_FLANGE_THICKNESS_M),
        one_flange: n.ty == "adaptador_brida_espiga",
    })
}

/// A road culvert under a crossing (RD-M9): its barrel along its declared axis and its
/// headwalls when the design declares them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Culvert {
    pub length_m: f64,
    pub outer_diameter_m: f64,
    /// Counter-clockwise from the east, from the declared `azimut_eje` (clockwise from the north).
    pub heading_rad: Option<f64>,
    pub headwall: Option<Headwall>,
}

pub fn is_road_culvert(n: &Node) -> bool {
    Family::Crossing.is(&n.family) && n.ty == "alcantarilla_vial"
}

/// `None` when it is not one or does not declare its length and bore: the «sin dato» symbol.
pub fn road_culvert(n: &Node) -> Option<Culvert> {
    if !is_road_culvert(n) {
        return None;
    }
    let wall = positive(n.num("espesor_pared")).unwrap_or(PRESENTATION_CULVERT_WALL_M);
    Some(Culvert {
        length_m: positive(n.num("longitud_cruce"))?,
        outer_diameter_m: millimetres(n, "diametro_alcantarilla")? + 2.0 * wall,
        heading_rad: n
            .num("azimut_eje")
            .filter(|a| a.is_finite())
            .map(|a| (90.0 - a).to_radians()),
        headwall: culvert_headwall(n),
    })
}

fn culvert_headwall(n: &Node) -> Option<Headwall> {
    Some(Headwall {
        width_m: positive(n.num("ancho_cabezal"))?,
        height_m: positive(n.num("altura_cabezal"))?,
        thickness_m: positive(n.num("espesor_cabezal"))?,
    })
}

fn push_flange_notes(n: &Node, notes: &mut Vec<String>) {
    match flanged_fitting(n) {
        None => notes.push(format!(
            "sin longitud cara a cara y diámetro de brida declarados: {SYMBOL}"
        )),
        Some(_) if millimetres(n, "espesor_brida").is_none() => notes.push(format!(
            "brida de {:.0} mm de presentación: sin espesor de brida declarado",
            PRESENTATION_FLANGE_THICKNESS_M * 1000.0
        )),
        Some(_) => {}
    }
}

fn push_culvert_notes(n: &Node, notes: &mut Vec<String>) {
    let Some(culvert) = road_culvert(n) else {
        notes.push(format!(
            "sin longitud del cruce y diámetro de la alcantarilla declarados: {SYMBOL}"
        ));
        return;
    };
    if positive(n.num("espesor_pared")).is_none() {
        notes.push(format!(
            "pared de {} de presentación: sin espesor de pared declarado",
            metres(PRESENTATION_CULVERT_WALL_M)
        ));
    }
    if culvert.heading_rad.is_none() {
        notes.push("eje dibujado hacia el este: sin azimut del eje declarado".to_string());
    }
    if culvert.headwall.is_none() {
        notes.push("sin cabezales: no declara su ancho, altura y espesor".to_string());
    }
}

/// The recipe that bakes `comun.reja`, compiled into the core: the channel of the fallback screen is
/// as long as the recipe's shape [`SCREEN_CHANNEL_SHAPE`] (VR-07, D-2 (a)), one figure written in
/// one place, and no drawing opens a file for it (io-por-puertos). The fallback and the baked piece
/// end the collectors at the same faces.
const SCREEN_RECIPE: &str = include_str!("../../../tools/blender/build_plant_screen.receta.json");

/// The parameter of the screen's recipe the channel's length is.
pub const SCREEN_CHANNEL_SHAPE: &str = "channel_length_m";

/// The embedded recipe is checked by `the_screen_channel_is_as_long_as_both_copies_of_its_recipe`;
/// a recipe that does not give the length leaves it `None`, never a length by default (B3 of r1).
static SCREEN_CHANNEL_LENGTH_M: LazyLock<Option<f64>> =
    LazyLock::new(|| recipe_unsourced_shape_m(SCREEN_RECIPE, SCREEN_CHANNEL_SHAPE));

/// Length (m) of the channel a fallback screen is drawn in: the recipe's shape, «forma de la
/// receta, sin fuente» (D-2 (a)); the design does not declare it. `None` if the recipe does not
/// give it: the screen is then drawn without a channel, as before VR-07.
pub fn screen_channel_length_m() -> Option<f64> {
    *SCREEN_CHANNEL_LENGTH_M
}

/// A shape of a recipe in metres that no source gives (`desde: forma`, `sin_fuente`), read from the
/// recipe's text; `None` if `key` is not one.
pub fn recipe_unsourced_shape_m(recipe: &str, key: &str) -> Option<f64> {
    let recipe: serde_json::Value = serde_json::from_str(recipe).ok()?;
    let shape = recipe.get("parametros")?.get(key)?;
    let unsourced_metres = shape.get("desde")?.as_str()? == "forma"
        && shape.get("unidad")?.as_str()? == "m"
        && shape.get("sin_fuente")?.as_bool()?;
    shape
        .get("valor")?
        .as_f64()
        .filter(|v| unsourced_metres && v.is_finite() && *v > 0.0)
}

/// Clear width of a fallback screen without a drawable `ancho`: the proportion it had before VR-07.
pub const PRESENTATION_SCREEN_WIDTH_M: f64 = 1.2;

/// Height of a fallback screen without a drawable `altura`, as before VR-07.
pub const PRESENTATION_SCREEN_HEIGHT_M: f64 = 1.4;

/// Inclination of the bars of a fallback screen without a drawable `inclinacion`: upright, as
/// they were drawn before VR-07.
pub const PRESENTATION_SCREEN_INCLINATION_DEG: f64 = 90.0;

/// Bars of a fallback screen without a drawable `numero_barras`, as before VR-07.
pub const PRESENTATION_SCREEN_BARS: usize = 8;

/// Depth of the frame of a fallback screen across its bars: a drawing proportion, as before VR-07.
pub const SCREEN_FRAME_M: f64 = 0.08;

/// The largest measure the fallback pieces of the chain draw (m), as `parts_cadena` keeps them.
const MAX_DRAWN_M: f64 = 400.0;

/// The most bars a fallback screen draws, as before VR-07.
const MAX_SCREEN_BARS: f64 = 40.0;

/// A measure a fallback piece is drawn with, and whether it is the design's: one the design does
/// not give, or gives so it cannot be drawn (not finite, out of range), is a drawing proportion,
/// said in the notes (D20, D22); no attribute is filled in.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DrawnMeasure {
    pub value: f64,
    pub declared: bool,
}

/// What the fallback screen is drawn with (VR-07): a stretch of channel, floor slab and two walls,
/// with its frame and bars across the flow, leaning `inclinacion` over the horizontal downstream,
/// as the recipe leans them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenChannel {
    /// Clear width between the walls, `ancho` (m).
    pub width_m: DrawnMeasure,
    /// Height of the frame and of the walls over the floor, `altura` (m).
    pub height_m: DrawnMeasure,
    /// The walls and the floor slab, `espesor_pared` (m).
    pub wall_m: DrawnMeasure,
    /// The bars over the horizontal, `inclinacion` (°): one whose bars would not fit in the
    /// channel's length is drawn upright.
    pub inclination_deg: DrawnMeasure,
    /// `numero_barras`.
    pub bars: usize,
    pub bars_declared: bool,
    /// [`screen_channel_length_m`]: `None` draws no channel.
    pub length_m: Option<f64>,
}

impl ScreenChannel {
    /// How far (m) the bars reach along the channel from their foot to their head.
    pub fn bar_run_m(&self) -> f64 {
        let leaning = self.inclination_deg.value.to_radians();
        self.height_m.value * leaning.cos() / leaning.sin()
    }

    /// From the screen to where a pipe reaching it in plan along `toward` is drawn from (VR-07):
    /// the outer face of its channel the pipe crosses, as the recipe places its anchors
    /// (`rect_exit`). Half the channel's length for a pipe along the channel, the outer face of a
    /// wall for one that comes from the side; 0 for a pipe with no direction in plan there.
    /// `None` without a channel (B3 of r1): the pipe is trimmed as before VR-07.
    pub fn mouth_m(&self, pipes: ConnectedPipes, toward: Option<[f64; 2]>) -> Option<f64> {
        let length_m = self.length_m?;
        let Some(toward) = toward else {
            return Some(0.0);
        };
        let [along, across] = into_piece_frame(toward, pipes.turn);
        let reach = |half: f64, component: f64| {
            if component.abs() > 1e-9 {
                half / component.abs()
            } else {
                f64::INFINITY
            }
        };
        Some(
            reach(length_m * 0.5, along)
                .min(reach(self.width_m.value * 0.5 + self.wall_m.value, across)),
        )
    }
}

/// [`ScreenChannel`] of a screen: what it declares where it can be drawn, else the proportion.
pub fn screen_channel(n: &Node) -> ScreenChannel {
    screen_channel_with(n, screen_channel_length_m())
}

/// [`screen_channel`] with the channel's length `length_m` as a recipe gives it.
pub fn screen_channel_with(n: &Node, length_m: Option<f64>) -> ScreenChannel {
    let measure = |key: &str, presentation: f64| match n
        .num(key)
        .filter(|v| v.is_finite() && *v > 0.0 && *v <= MAX_DRAWN_M)
    {
        Some(value) => DrawnMeasure {
            value,
            declared: true,
        },
        None => DrawnMeasure {
            value: presentation,
            declared: false,
        },
    };
    let height_m = measure("altura", PRESENTATION_SCREEN_HEIGHT_M);
    // Without a channel, nothing bounds the bars along the flow.
    let fits = |deg: f64| {
        let leaning = deg.to_radians();
        length_m.is_none_or(|l| height_m.value * leaning.cos() / leaning.sin() + SCREEN_FRAME_M < l)
    };
    let inclination_deg = match n
        .num("inclinacion")
        .filter(|d| d.is_finite() && *d > 0.0 && *d <= 90.0 && fits(*d))
    {
        Some(value) => DrawnMeasure {
            value,
            declared: true,
        },
        None => DrawnMeasure {
            value: PRESENTATION_SCREEN_INCLINATION_DEG,
            declared: false,
        },
    };
    let declared_bars = n
        .num("numero_barras")
        .filter(|b| b.is_finite() && *b >= 2.0 && *b <= MAX_SCREEN_BARS);
    ScreenChannel {
        width_m: measure("ancho", PRESENTATION_SCREEN_WIDTH_M),
        height_m,
        wall_m: measure("espesor_pared", PRESENTATION_WALL_M),
        inclination_deg,
        bars: declared_bars.map_or(PRESENTATION_SCREEN_BARS, |b| b as usize),
        bars_declared: declared_bars.is_some(),
        length_m,
    }
}

/// [`ScreenChannel::mouth_m`] of the fallback screen `n`.
pub fn screen_channel_mouth_m(
    n: &Node,
    pipes: ConnectedPipes,
    toward: Option<[f64; 2]>,
) -> Option<f64> {
    screen_channel(n).mouth_m(pipes, toward)
}

/// The fallback screen in its channel (VR-07, D-2 (a)): the channel's length and where it comes
/// from, each measure drawn with a proportion because the design does not give it or gives it so
/// it cannot be drawn (D20, D22), and each inlet whose water does not cross the bars.
fn push_screen_notes(p: &Project, n: &Node, notes: &mut Vec<String>) {
    notes.extend(screen_drawing_notes(p, n, &screen_channel(n)));
}

/// The drawing notes of the fallback screen `n` drawn as `screen` ([`push_screen_notes`]).
pub fn screen_drawing_notes(p: &Project, n: &Node, screen: &ScreenChannel) -> Vec<String> {
    let mut notes = Vec::new();
    notes.push(match screen.length_m {
        Some(length_m) => format!(
            "canal de {} de largo: {}",
            metres(length_m),
            crate::recipe_params::ORIGIN_RECIPE_UNSOURCED
        ),
        None => "canal de — de largo: la receta de la reja no lo da; la reja se dibuja sin \
                 canal, como antes"
            .to_string(),
    });
    let why = |key: &str, missing: &str| {
        if n.num(key).is_some() {
            "el valor declarado no se puede dibujar".to_string()
        } else {
            missing.to_string()
        }
    };
    if !screen.width_m.declared {
        notes.push(format!(
            "ancho de {}, proporción de dibujo: {}",
            metres(screen.width_m.value),
            why("ancho", "sin ancho declarado")
        ));
    }
    if !screen.height_m.declared {
        notes.push(format!(
            "altura de {}, proporción de dibujo: {}",
            metres(screen.height_m.value),
            why("altura", "sin altura declarada")
        ));
    }
    if !screen.wall_m.declared {
        notes.push(format!(
            "muros y losa de {}, proporción de dibujo: {}",
            metres(screen.wall_m.value),
            why("espesor_pared", "sin espesor de pared declarado")
        ));
    }
    if !screen.inclination_deg.declared {
        let too_long = screen.length_m.filter(|_| {
            n.num("inclinacion")
                .is_some_and(|d| d.is_finite() && d > 0.0 && d <= 90.0)
        });
        let reason = if let Some(length_m) = too_long {
            format!(
                "con la inclinación declarada las barras no caben en el canal de {}",
                metres(length_m)
            )
        } else {
            why("inclinacion", "sin inclinación declarada")
        };
        notes.push(format!(
            "barras a {:.0}°, proporción de dibujo: {reason}",
            screen.inclination_deg.value
        ));
    }
    if !screen.bars_declared {
        notes.push(format!(
            "{} barras, proporción de dibujo: {}",
            screen.bars,
            why("numero_barras", "sin número de barras declarado")
        ));
    }
    for code in inlets_downstream_of_the_bars(p, n, screen) {
        notes.push(format!(
            "el colector {code} entra aguas abajo de la reja: el agua que trae no cruza las \
             barras; el dibujo sigue al diseño y no se corrige"
        ));
    }
    notes
}

/// The collectors that flow into a fallback screen and reach its channel downstream of the frame
/// and bars, by the axis where they cross the channel's outer face (ADV-T1-06, decision of
/// Jonnathan of 19/12): what enters there leaves without crossing the screen. It is said in the
/// notes, never corrected: the channel still runs along the outlet and each collector still ends
/// on the face it crosses (CA-15, CA-16). By code; none without a channel.
fn inlets_downstream_of_the_bars<'p>(
    p: &'p Project,
    n: &Node,
    screen: &ScreenChannel,
) -> Vec<&'p str> {
    let pipes = connected_pipes(p, n);
    let bars_downstream_edge_m = screen.bar_run_m() * 0.5 + SCREEN_FRAME_M * 0.5;
    let mut codes: Vec<&str> = p
        .tramos_de(n.id)
        .filter(|l| l.to == n.id && l.from != n.id)
        .filter(|l| {
            pipe_direction_at(l, n.id).is_some_and(|toward| {
                let [along, _] = into_piece_frame(toward, pipes.turn);
                screen
                    .mouth_m(pipes, Some(toward))
                    .is_some_and(|mouth| along * mouth > bars_downstream_edge_m)
            })
        })
        .map(|l| l.code.as_str())
        .collect();
    codes.sort_unstable();
    codes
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
        Some(Family::Screen) => push_screen_notes(p, n, &mut notes),
        _ if is_plan_sized(n) => match declared_plan(n) {
            None => notes.push(format!(
                "sin largo y ancho ni diámetro interior declarados: {SYMBOL}"
            )),
            Some(_) => push_wall_note(n, &mut notes),
        },
        Some(Family::Outfall) => {
            push_dn_notes(n, connected_pipes(p, n), &mut notes);
            push_outfall_notes(n, &mut notes);
        }
        _ if is_dn_sized(&n.family) => push_dn_notes(n, connected_pipes(p, n), &mut notes),
        Some(family) => push_support_notes(n, family, &mut notes),
        None => {}
    }
    notes
}

/// The pieces of RD-M10b: their main size declared or the «sin dato» symbol, and each measure of
/// presentation said.
fn push_support_notes(n: &Node, family: Family, notes: &mut Vec<String>) {
    let missing = |what: &str| format!("sin {what} declarados: {SYMBOL}");
    match family {
        Family::ThrustBlock if thrust_block_m(n).is_none() => {
            notes.push(missing("largo, ancho y altura"));
        }
        Family::Benchmark => match benchmark_height_m(n) {
            None => notes.push(format!("sin altura declarada: {SYMBOL}")),
            Some(_) => notes.push(format!(
                "fuste de {} de presentación: el hito no declara su sección",
                metres(PRESENTATION_BENCHMARK_SHAFT_M)
            )),
        },
        Family::Cover if cover_shape(n).is_none() => {
            notes.push(missing("diámetro ni lados"));
        }
        Family::Ladder => push_ladder_notes(n, notes),
        Family::ReceivingBody => match receiving_body_width_m(n) {
            None => notes.push(format!("sin ancho declarado: {SYMBOL}")),
            Some(_) => notes.push(format!(
                "tramo de {} de presentación: el cuerpo receptor no declara largo",
                metres(PRESENTATION_STRETCH_M)
            )),
        },
        Family::Crossing if is_road_culvert(n) => push_culvert_notes(n, notes),
        Family::Crossing => match crossing_length_m(n) {
            None => notes.push(format!("sin longitud del cruce declarada: {SYMBOL}")),
            Some(_) if crossing_sleeve_m(n).is_none() => {
                notes.push("sin diámetro de camisa declarado: dibujado como línea".to_string());
            }
            Some(_) => {}
        },
        Family::Catchment => match catchment(n) {
            None => notes.push(missing("largo y ancho o diámetro, y altura,")),
            Some(_) => push_wall_note(n, notes),
        },
        Family::StormInlet if storm_inlet_plan_m(n).is_none() => {
            notes.push(missing("largo útil y ancho"));
        }
        _ => {}
    }
}

fn push_ladder_notes(n: &Node, notes: &mut Vec<String>) {
    if ladder_height_m(n).is_none() {
        notes.push(format!("sin altura ni longitud declaradas: {SYMBOL}"));
        return;
    }
    if ladder_step_m(n).is_none() {
        notes.push(format!(
            "peldaños cada {} de presentación: sin paso ni número de peldaños declarados",
            metres(PRESENTATION_LADDER_STEP_M)
        ));
    }
    if ladder_width_m(n).is_none() {
        notes.push(format!(
            "ancho de {} de presentación: sin ancho declarado",
            metres(PRESENTATION_LADDER_WIDTH_M)
        ));
    }
}

fn push_outfall_notes(n: &Node, notes: &mut Vec<String>) {
    if positive(n.num("ancho_cabezal")).is_none() {
        notes.push(format!(
            "muro de cabeza de {} DN de ancho de presentación: sin ancho de cabezal declarado",
            PRESENTATION_HEADWALL_WIDTH_DN
        ));
    }
    if positive(n.num("altura_muro")).is_none() {
        notes.push(format!(
            "muro de cabeza de {} de alto de presentación: sin altura de muro declarada",
            metres(PRESENTATION_HEADWALL_HEIGHT_M)
        ));
    }
    if positive(n.num("espesor_cabezal")).is_none() {
        notes.push(format!(
            "muro de cabeza de {} de espesor de presentación: sin espesor de cabezal declarado",
            metres(PRESENTATION_HEADWALL_THICKNESS_M)
        ));
    }
}

fn push_roof_note(n: &Node, notes: &mut Vec<String>) {
    if positive(n.num("espesor_losa")).is_none() {
        notes.push(format!(
            "losa de cubierta de {} de presentación: sin espesor de losa declarado",
            metres(PRESENTATION_ROOF_M)
        ));
    }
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
            if tank_shaft_diameter_m(n).is_none() {
                notes.push(
                    "fuste de cuatro columnas de presentación: sin diámetro de fuste declarado"
                        .to_string(),
                );
            }
            push_roof_note(n, notes);
        }
        Some(WaterTank::Round { .. }) => {
            if n.inner_diameter_m().is_none() && positive(n.num("diametro")).is_some() {
                notes.push("«diametro» declarado, dibujado como diámetro interior".to_string());
            }
            push_wall_note(n, notes);
            push_roof_note(n, notes);
        }
        Some(WaterTank::Rectangular { .. }) => push_wall_note(n, notes),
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
    if is_flanged_fitting(n) {
        push_flange_notes(n, &mut notes);
    }
    push_bend_radius_note(n, pipes, &mut notes);
    notes
}

/// A bend drawn curved (VR-05, CA-21) with a radius that is not its declared `radio_curvatura`.
fn push_bend_radius_note(n: &Node, pipes: ConnectedPipes, notes: &mut Vec<String>) {
    use crate::parts::{
        BEND_MAX_ARM_DN, BEND_RADIUS_DN, BendRadius, bend_layout, fitting_body_radius_m,
    };
    if !is_bend(n) || missing_bend_angle(n, pipes) || is_flanged_fitting(n) {
        return;
    }
    let Some((dn, _)) = drawing_dn(n, pipes) else {
        return;
    };
    let branches = bend_branches_angle_deg(n, pipes).unwrap_or_default() as f32;
    let declared = declared_bend_radius_m(n);
    let body = fitting_body_radius_m(dn, pipes.widest_drawn_pipe_m());
    let layout = bend_layout(dn, branches, declared, body);
    let drawn = metres(f64::from(layout.radius_m));
    // Near a U-turn the proportion itself is tightened, as the elbow recipe does.
    let proportion_dn = f64::from(dn).max(20.0) / 1000.0 * f64::from(BEND_RADIUS_DN);
    let proportion = if (f64::from(layout.radius_m) - proportion_dn).abs() < 1e-6 {
        format!("{BEND_RADIUS_DN} DN")
    } else {
        format!("{BEND_RADIUS_DN} DN, apretado a brazos de {BEND_MAX_ARM_DN} DN")
    };
    match (layout.radius, declared) {
        (BendRadius::Declared, _) => {}
        (BendRadius::Proportion, None) => notes.push(format!(
            "radio de curvatura de dibujo {drawn} ({proportion}): {}, sin radio de curvatura \
             declarado",
            crate::catalogue::NO_MANUFACTURER_SPEC
        )),
        (BendRadius::Proportion, Some(_)) => notes.push(format!(
            "radio de curvatura de dibujo {drawn} ({proportion}): el declarado no es un número \
             positivo"
        )),
        (BendRadius::Impossible, declared) => {
            let declared = declared.unwrap_or_default();
            // The body is a drawing proportion: never shown as a figure (D22); the declared is data.
            let why = if declared < f64::from(body) {
                format!(
                    "el declarado ({}) es menor que el cuerpo dibujado del codo",
                    metres(declared)
                )
            } else if f64::from(branches).to_radians().cos() >= 1.0 {
                "un codo que vuelve sobre sí mismo (180°) no tiene arco tangente a sus dos patas"
                    .to_string()
            } else {
                format!("el declarado ({}) no cabe en el dibujo", metres(declared))
            };
            notes.push(format!(
                "radio de curvatura de dibujo {drawn} ({proportion}): radio declarado imposible, \
                 {why}"
            ));
        }
    }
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
