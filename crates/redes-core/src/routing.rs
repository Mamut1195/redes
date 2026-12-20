//! Flexible or rigid routing (D22, F20-00d): whether the manufacturer's catalogue covers each
//! change of direction the delivery drew. A flexible system (`trazado: flexible`, e.g. PEAD)
//! bends with the catalogue's minimum bending radius and needs no elbow; a rigid one
//! (`trazado: rigido`, e.g. PVC) turns only with a catalogue elbow at a fitting or within the
//! deflection its joint admits. This only reads: `validar` reports what is not covered (D6).
//! Since F20-12 a turn is measured in space when the heights are data, so a change of slope (a
//! vertical bend) is judged like a turn in plan, and a straight piece (a valve) turns nothing.

use crate::catalogue::{
    BendRadius, FittingType, Gap, Measure, Pipe, Routing, catalogue_of_link, catalogue_of_node,
    fitting_entry, pipe_entry,
};
use crate::families::Value;
use crate::family_key::Family;
use crate::geom::{P2, P3};
use crate::model::{COTA_SOLERA, COTA_VERTICES, Link, Node, Project};
use crate::pieces::{Piece, piece};

/// Below this the pipe runs straight: a drawing kink, not a change of direction. It is the
/// tolerance the catalogue uses to match a drawn elbow angle (F20-00c), and the drawing caps with a
/// ball joint only the vertices that turn more ([`runs_straight`], VR-05).
pub(crate) const STRAIGHT_DEG: f64 = 0.5;

/// Rounding of an angle measured on UTM coordinates (~1e-9°): 47° drawn is 47° plus noise.
const ROUNDING_DEG: f64 = 1e-6;

/// Whether a pipe that deflects `angle_deg` runs straight on: [`STRAIGHT_DEG`] or less, with the
/// rounding of a measure on UTM coordinates (0.5° drawn measures 0.5° plus noise). The rule and
/// the ball joints of the drawing (VR-05) tell a turn with it.
pub(crate) fn runs_straight(angle_deg: f64) -> bool {
    angle_deg <= STRAIGHT_DEG + ROUNDING_DEG
}

/// A change of direction of the drawn pipes: inside a link's path, or at a piece joining two.
#[derive(Clone, Debug)]
pub struct Turn<'a> {
    pub at: P2,
    /// Deflection between the two legs (degrees, 0 = straight on): in space when the heights of
    /// both legs are data, else in plan view.
    pub angle_deg: f64,
    /// Deflection in plan view (degrees).
    pub plan_deg: f64,
    /// Change of slope (degrees), when the heights of both legs are data (F20-12).
    pub vertical_deg: Option<f64>,
    /// Radius of the arc through the vertex and the points at the shorter leg's length on both
    /// legs (m): exactly the radius of a curve drawn as a polyline of equal chords.
    pub drawn_radius_m: f64,
    pub links: Vec<&'a Link>,
    /// The fitting or straight piece (valve, union) the pipes turn at, if any.
    pub fitting: Option<&'a Node>,
}

impl Turn<'_> {
    /// Codes of what turns: the fitting first, if any, then the links.
    pub fn codes(&self) -> Vec<String> {
        self.fitting
            .map(|n| n.code.clone())
            .into_iter()
            .chain(self.links.iter().map(|l| l.code.clone()))
            .collect()
    }

    /// The plan and vertical parts of a turn that has both, for the message.
    pub fn parts_text(&self) -> String {
        match self.vertical_deg {
            Some(v) if v > STRAIGHT_DEG => {
                format!(" (en planta {:.1}°, vertical {v:.1}°)", self.plan_deg)
            }
            _ => String::new(),
        }
    }
}

/// What the catalogue says about a turn.
#[derive(Clone, Debug, PartialEq)]
pub enum Verdict {
    Covered,
    /// A catalogue elbow whose angle differs from the drawn one by no more than a joint's
    /// deflection (user's decision, 29/11): accepted, and said, but not a failure.
    CoveredByElbowAndJoint {
        elbow_deg: f64,
        leftover_deg: f64,
        deflection_deg: f64,
    },
    /// Not covered: the measured value, the catalogue's limit, their unit and why.
    Uncovered {
        measured: f64,
        limit: f64,
        unit: &'static str,
        why: String,
    },
    /// A value the rule needs is missing: the reason, never a guess.
    NotEvaluable(String),
}

/// One leg of a turn: the point at the vertex and the next point away from it.
#[derive(Clone, Copy)]
struct Leg {
    vertex: P3,
    away: P3,
}

/// Every change of direction of the project's live pipes: at the vertices of a link and at a
/// fitting or straight piece with two pipes. A structure where pipes meet at any azimuth
/// (manhole, chamber, plant unit) turns them by design and is not judged ([`crate::pieces`]).
pub fn turns(p: &Project) -> Vec<Turn<'_>> {
    let mut out = Vec::new();
    for link in p.links.iter().filter(|l| !l.deleted) {
        let path = distinct_points(link);
        let heights = heights_are_data(link);
        for w in path.windows(3) {
            let (into, out_of) = (
                Leg {
                    vertex: w[1],
                    away: w[0],
                },
                Leg {
                    vertex: w[1],
                    away: w[2],
                },
            );
            if let Some(turn) = turn_at(into, out_of, heights, vec![link], None) {
                out.push(turn);
            }
        }
    }
    for node in p.nodes.iter().filter(|n| !n.deleted && is_judged_piece(n)) {
        out.extend(piece_turn(p, node));
    }
    out
}

/// The turn of the two pipes of a piece exactly two reach, if they do not run straight on there.
fn piece_turn<'a>(p: &'a Project, node: &'a Node) -> Option<Turn<'a>> {
    let links: Vec<&Link> = p.tramos_de(node.id).collect();
    let [a, b] = links.as_slice() else {
        return None;
    };
    let (leg_a, leg_b) = (leg_at(a, node)?, leg_at(b, node)?);
    let heights = heights_are_data(a) && heights_are_data(b);
    turn_at(leg_a, leg_b, heights, vec![*a, *b], Some(node))
}

/// A fitting, or a straight piece with ports (a valve): the pipes may only turn at it as the
/// catalogue allows.
fn is_judged_piece(n: &Node) -> bool {
    Family::Fitting.is(&n.family) || matches!(piece(n), Some(Piece::Ports { straight: true, .. }))
}

/// A valve whose recipe draws a straight body with two ports: it never turns the pipe (D150).
fn is_straight_valve(n: &Node) -> bool {
    Family::Valve.is(&n.family) && matches!(piece(n), Some(Piece::Ports { straight: true, .. }))
}

/// Two pipes turning at a straight valve where the catalogue cannot judge the turn (D150, D-1 (a)
/// of «Respaldo visual»): the valve is a straight piece and the design brings no elbow there.
/// `validar` reports it as a notice, the view marks the pipe that comes in from the side and the
/// valve's drawing notes say so; all three read it from here, so they never disagree.
#[derive(Clone, Debug)]
pub struct StraightPieceKink<'a> {
    pub turn: Turn<'a>,
    pub valve: &'a Node,
    /// The pipe that arrives and the one that leaves, as the design declares their ends.
    pub links: [&'a Link; 2],
    /// The pipes of the turn not along the drawn axis of the valve in plan: both when neither is,
    /// none when both are (a break of slope only, [`StraightPieceKink::is_slope_break`]).
    pub side_links: Vec<&'a Link>,
    /// What the catalogue lacked to tell whether a joint takes the turn.
    pub missing: String,
}

impl StraightPieceKink<'_> {
    /// Codes of the valve, the pipe that arrives and the one that leaves.
    pub fn codes(&self) -> Vec<String> {
        std::iter::once(self.valve.code.clone())
            .chain(self.links.iter().map(|l| l.code.clone()))
            .collect()
    }

    /// The codes of the pipes that come in from the side, as «TB-1» or «TB-1 y TB-2».
    pub fn side_text(&self) -> String {
        let codes: Vec<&str> = self.side_links.iter().map(|l| l.code.as_str()).collect();
        codes.join(" y ")
    }

    /// Both pipes run along the body of the valve in plan and only the slope breaks there: no
    /// pipe comes in from the side and the view marks none, but the valve still has its notice
    /// and its note (D150, ADV-T1-02 of «Respaldo visual»).
    pub fn is_slope_break(&self) -> bool {
        self.side_links.is_empty()
    }

    /// The codes of the two pipes, as «TB-1 y TB-2».
    pub fn links_text(&self) -> String {
        format!("{} y {}", self.links[0].code, self.links[1].code)
    }
}

/// [`StraightPieceKink`] of a turn and what the catalogue said of it: only a turn at a straight
/// valve that the catalogue could not judge. A turn the catalogue judges (covered or not) is not
/// one, whatever it said (D-1 (a)).
pub fn straight_piece_kink<'a>(
    p: &Project,
    turn: &Turn<'a>,
    verdict: &Verdict,
) -> Option<StraightPieceKink<'a>> {
    let Verdict::NotEvaluable(missing) = verdict else {
        return None;
    };
    // A turn measured with a height that is not a number is no turn of D150 (FIA-08 of r0).
    if !turn.angle_deg.is_finite() {
        return None;
    }
    let valve = turn.fitting.filter(|n| is_straight_valve(n))?;
    let [a, b] = turn.links.as_slice() else {
        return None;
    };
    let links = in_flow_order(valve, a, b);
    Some(StraightPieceKink {
        turn: turn.clone(),
        valve,
        links,
        side_links: side_links(p, valve, links),
        missing: missing.clone(),
    })
}

/// Every [`StraightPieceKink`] of the project, in the order of its nodes. Reads only the valves,
/// so the scene can ask for it when it is built.
pub fn straight_piece_kinks(p: &Project) -> Vec<StraightPieceKink<'_>> {
    p.nodes
        .iter()
        .filter_map(|n| straight_piece_kink_at(p, n))
        .collect()
}

/// The amber the view tints a pipe that comes into a valve from the side with (VR-06): the app's
/// warning colour, `pending` of its dark theme (oklch 0.82 0.135 82), in linear light as the 3D
/// pass and Rune read colours.
pub const SIDE_PIPE_AMBER: [f32; 3] = [0.867, 0.496, 0.084];

/// A pipe that comes into a valve from the side ([`StraightPieceKink::side_links`]), with which of
/// its ends is at that valve.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SidePipeEnd {
    pub link: crate::model::ElementId,
    /// The valve is at the pipe's end (`to`), not at its start (`from`).
    pub at_its_end: bool,
}

/// Which straight stretches of a pipe's drawn axis carry the mark: the first, the last or both.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkedStretches {
    pub first: bool,
    pub last: bool,
}

impl MarkedStretches {
    /// The stretches of the drawn `axis` that carry the mark: the first and the last with a
    /// length, so a vertex repeated at the valve never leaves the amber on a stretch of 0 m that
    /// is not seen (ADV-T1-04). The GPU and the painter ask it alike.
    pub fn on_axis(self, axis: &[P3]) -> MarkedRuns {
        let has_length = |i: &usize| {
            let (a, b) = (axis[*i], axis[*i + 1]);
            (b.x - a.x).hypot(b.y - a.y).hypot(b.z - a.z) > MIN_MARKED_STRETCH_M
        };
        let runs = 0..axis.len().saturating_sub(1);
        MarkedRuns {
            first: self.first.then(|| runs.clone().find(has_length)).flatten(),
            last: self.last.then(|| runs.rev().find(has_length)).flatten(),
        }
    }
}

/// Below this length (m) a stretch of a drawn axis is a repeated vertex, not a stretch that is
/// seen: the tolerance [`distinct_points`] drops a repeated point with.
const MIN_MARKED_STRETCH_M: f64 = 1e-6;

/// Which stretches of one drawn axis carry the amber mark ([`MarkedStretches::on_axis`]).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MarkedRuns {
    first: Option<usize>,
    last: Option<usize>,
}

impl MarkedRuns {
    /// Whether the stretch `run` of the axis carries the mark.
    pub fn marks(self, run: usize) -> bool {
        self.first == Some(run) || self.last == Some(run)
    }
}

/// The marks of the view on the pipes that come into a valve from the side (VR-06, D150, D154):
/// the straight stretch of each one next to its valve is tinted [`SIDE_PIPE_AMBER`]. They come
/// from [`straight_piece_kinks`], the function of the `cambio_direccion` notice, so the view marks
/// exactly the pipes of those notices without anyone pressing «Validar». Worked out once when a
/// scene or a drawing is built, never per frame or per pipe.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SidePipeMarks {
    ends: Vec<SidePipeEnd>,
}

impl SidePipeMarks {
    /// The marks of the side pipes `shown` lets through: a pipe whose layer is off, that the
    /// review filter takes out or that is drawn some other way carries none.
    pub fn of(p: &Project, shown: impl Fn(&Link) -> bool) -> SidePipeMarks {
        let mut ends = Vec::new();
        for kink in straight_piece_kinks(p) {
            for &l in &kink.side_links {
                if shown(l) {
                    ends.push(SidePipeEnd {
                        link: l.id,
                        at_its_end: l.to == kink.valve.id,
                    });
                }
            }
        }
        SidePipeMarks { ends }
    }

    pub fn ends(&self) -> &[SidePipeEnd] {
        &self.ends
    }

    pub fn is_empty(&self) -> bool {
        self.ends.is_empty()
    }

    /// The stretches of `link` that carry the mark.
    pub fn stretches_of(&self, link: crate::model::ElementId) -> MarkedStretches {
        let mut marked = MarkedStretches::default();
        for end in self.ends.iter().filter(|e| e.link == link) {
            if end.at_its_end {
                marked.last = true;
            } else {
                marked.first = true;
            }
        }
        marked
    }
}

/// The [`StraightPieceKink`] at the node `n`, if it is one: what its drawing notes say.
pub fn straight_piece_kink_at<'a>(p: &'a Project, n: &'a Node) -> Option<StraightPieceKink<'a>> {
    if n.deleted || !is_straight_valve(n) {
        return None;
    }
    let turn = piece_turn(p, n)?;
    straight_piece_kink(p, &turn, &judge(p, &turn))
}

/// The pipe whose declared end is the valve first; as they are when both or neither end there.
fn in_flow_order<'a>(valve: &Node, a: &'a Link, b: &'a Link) -> [&'a Link; 2] {
    if a.to != valve.id && b.to == valve.id {
        [b, a]
    } else {
        [a, b]
    }
}

/// The pipes that do not reach the valve along the axis its body is drawn on (D45: along its
/// first pipe): both when neither lies along it, none when both do (ADV-T1-02). Each pipe is read
/// by the leg the turn is measured with ([`leg_at`]), so a vertex repeated at the valve is dropped
/// as the turn drops it (obs. 1 of r1).
fn side_links<'a>(p: &Project, valve: &Node, links: [&'a Link; 2]) -> Vec<&'a Link> {
    use crate::piece_inputs::{connected_pipes, valve_axis_in_plan};
    let axis = valve_axis_in_plan(connected_pipes(p, valve));
    let along_the_axis = |l: &Link| match (axis, leg_at(l, valve)) {
        (Some(axis), Some(leg)) => {
            let d = [leg.away.x - leg.vertex.x, leg.away.y - leg.vertex.y, 0.0];
            let off = angle_between([axis[0], axis[1], 0.0], d);
            runs_straight(off.min(180.0 - off))
        }
        _ => false,
    };
    links.into_iter().filter(|l| !along_the_axis(l)).collect()
}

/// Heights of the path are the delivery's, not interpolated for drawing (F12-03, F12-15).
fn heights_are_data(link: &Link) -> bool {
    !link.falta(COTA_SOLERA) && !link.falta(COTA_VERTICES)
}

/// The path without points repeated in plan (a leg without plan length has no direction).
fn distinct_points(link: &Link) -> Vec<P3> {
    let mut out: Vec<P3> = Vec::new();
    for q in &link.path {
        if out.last().is_none_or(|last| last.p2().dist(q.p2()) > 1e-6) {
            out.push(*q);
        }
    }
    out
}

/// The link's leg at the node: its end there and the first point away from it.
fn leg_at(link: &Link, node: &Node) -> Option<Leg> {
    let path = distinct_points(link);
    let ordered: Vec<P3> = if link.from == node.id {
        path
    } else {
        path.into_iter().rev().collect()
    };
    let vertex = *ordered.first()?;
    let away = *ordered.iter().find(|q| q.p2().dist(node.pos) > 1e-6)?;
    Some(Leg { vertex, away })
}

/// The turn between a leg coming in (from `into.away` to its vertex) and one going out, if the
/// pipe does not run straight on.
fn turn_at<'a>(
    into: Leg,
    out_of: Leg,
    heights: bool,
    links: Vec<&'a Link>,
    fitting: Option<&'a Node>,
) -> Option<Turn<'a>> {
    let a = [
        into.vertex.x - into.away.x,
        into.vertex.y - into.away.y,
        into.vertex.z - into.away.z,
    ];
    let b = [
        out_of.away.x - out_of.vertex.x,
        out_of.away.y - out_of.vertex.y,
        out_of.away.z - out_of.vertex.z,
    ];
    let plan_deg = angle_between([a[0], a[1], 0.0], [b[0], b[1], 0.0]);
    let (angle_deg, vertical_deg, legs) = if heights {
        let slope = |v: [f64; 3]| v[2].atan2(v[0].hypot(v[1])).to_degrees();
        (
            angle_between(a, b),
            Some((slope(b) - slope(a)).abs()),
            (norm(a), norm(b)),
        )
    } else {
        (plan_deg, None, (a[0].hypot(a[1]), b[0].hypot(b[1])))
    };
    if runs_straight(angle_deg) {
        return None;
    }
    let shorter_leg = legs.0.min(legs.1);
    let drawn_radius_m = shorter_leg / (2.0 * (angle_deg.to_radians() * 0.5).sin());
    Some(Turn {
        at: into.vertex.p2(),
        angle_deg,
        plan_deg,
        vertical_deg,
        drawn_radius_m,
        links,
        fitting,
    })
}

fn norm(v: [f64; 3]) -> f64 {
    (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt()
}

/// The angle between two directions (degrees, 0 = the same way).
pub(crate) fn angle_between(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dot = a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let cross = [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ];
    norm(cross).atan2(dot).to_degrees()
}

/// Whether the catalogue covers the turn: a catalogue elbow of the fitting at the drawn angle,
/// else every pipe in the turn by its own row (flexible: radius; rigid: joint deflection), else
/// the nearest catalogue elbow with the rest taken by a joint.
pub fn judge(p: &Project, turn: &Turn) -> Verdict {
    let elbow = turn.fitting.map(|n| elbow_covers(p, n, turn.angle_deg));
    if let Some(Ok(())) = elbow {
        return Verdict::Covered;
    }
    let no_elbow = match &elbow {
        Some(Err(why)) => Some(why.clone()),
        _ => None,
    };
    let by_pipes = judge_by_pipes(p, turn, elbow);
    if by_pipes == Verdict::Covered {
        return by_pipes;
    }
    match turn
        .fitting
        .and_then(|n| nearest_elbow_deg(p, n, turn.angle_deg))
    {
        Some(elbow_deg) => match elbow_with_joint(p, turn, elbow_deg) {
            Verdict::Uncovered {
                measured,
                limit,
                unit,
                why,
            } => Verdict::Uncovered {
                measured,
                limit,
                unit,
                why: no_elbow.map_or(why.clone(), |no| format!("{no}; {why}")),
            },
            other => other,
        },
        None => by_pipes,
    }
}

fn judge_by_pipes(p: &Project, turn: &Turn, elbow: Option<Result<(), String>>) -> Verdict {
    let mut not_evaluable = Vec::new();
    for link in &turn.links {
        match pipe_allows(p, link, turn) {
            Ok(Verdict::Uncovered {
                measured,
                limit,
                unit,
                mut why,
            }) => {
                if let Some(Err(no_elbow)) = &elbow {
                    why.push_str(&format!("; {no_elbow}"));
                }
                return Verdict::Uncovered {
                    measured,
                    limit,
                    unit,
                    why,
                };
            }
            Ok(_) => {}
            Err(reason) => not_evaluable.push(format!("{}: {reason}", link.code)),
        }
    }
    if not_evaluable.is_empty() {
        return Verdict::Covered;
    }
    if let Some(Err(no_elbow)) = elbow {
        not_evaluable.push(no_elbow);
    }
    Verdict::NotEvaluable(not_evaluable.join("; "))
}

/// The elbow recipe draws the angle to whole degrees (`paso_angulo_deg` 1 in
/// `build_elbow.receta.json`); the catalogue row is matched as the baked piece is (F20-00c).
fn elbow_covers(p: &Project, node: &Node, angle_deg: f64) -> Result<(), String> {
    if node.ty != FittingType::Codo.key() {
        return Err(format!("{} no es un codo", node.code));
    }
    let assigned = catalogue_of_node(p, node).map_err(|why| format!("{}: {why}", node.code))?;
    let dns = p
        .tramos_de(node.id)
        .map(Link::dn)
        .collect::<Option<Vec<u32>>>()
        .ok_or_else(|| format!("{}: algún tramo no declara su DN", node.code))?;
    fitting_entry(
        assigned,
        FittingType::Codo.key(),
        &dns,
        Some(angle_deg.round()),
    )
    .map(|_| ())
}

/// The angle of the catalogue elbow of the fitting's DNs closest to the drawn angle.
fn nearest_elbow_deg(p: &Project, node: &Node, angle_deg: f64) -> Option<f64> {
    if node.ty != FittingType::Codo.key() {
        return None;
    }
    let assigned = catalogue_of_node(p, node).ok()?;
    let mut wanted = p
        .tramos_de(node.id)
        .map(|l| l.dn().map(f64::from))
        .collect::<Option<Vec<f64>>>()?;
    wanted.sort_by(f64::total_cmp);
    assigned
        .catalogo
        .fittings
        .iter()
        .filter(|f| f.kind == FittingType::Codo)
        .filter(|f| {
            let mut dns: Vec<f64> = f.ports.iter().map(|q| q.dn).collect();
            dns.sort_by(f64::total_cmp);
            dns == wanted
        })
        .filter_map(|f| f.angle_deg)
        .min_by(|a, b| (a - angle_deg).abs().total_cmp(&(b - angle_deg).abs()))
}

/// The drawn angle against the nearest catalogue elbow: the difference is taken by one joint, so
/// it is covered when it fits in the largest deflection the turn's pipes publish.
fn elbow_with_joint(p: &Project, turn: &Turn, elbow_deg: f64) -> Verdict {
    let leftover_deg = (turn.angle_deg - elbow_deg).abs();
    let mut largest: Option<f64> = None;
    let mut unpublished = Vec::new();
    for link in &turn.links {
        match pipe_row(p, link).and_then(|(_, row)| {
            joint_deflection(row.joint_deflection_deg)
                .map_err(|gap| format!("deflexión de junta {} en el catálogo", gap_text(gap, true)))
        }) {
            Ok(d) => largest = Some(largest.map_or(d, |l: f64| l.max(d))),
            Err(why) => unpublished.push(format!("{}: {why}", link.code)),
        }
    }
    let elbow_text = format!("codo de {}° del catálogo", fmt_deg(elbow_deg));
    match largest {
        Some(deflection_deg) if leftover_deg <= deflection_deg + ROUNDING_DEG => {
            Verdict::CoveredByElbowAndJoint {
                elbow_deg,
                leftover_deg,
                deflection_deg,
            }
        }
        _ if !unpublished.is_empty() => Verdict::NotEvaluable(format!(
            "deflexión de junta para los {leftover_deg:.1}° que separan el giro del {elbow_text} ({})",
            unpublished.join("; ")
        )),
        Some(deflection_deg) => Verdict::Uncovered {
            measured: leftover_deg,
            limit: deflection_deg,
            unit: "°",
            why: format!(
                "con el {elbow_text} quedan {leftover_deg:.1}° y la junta admite {}°",
                fmt_deg(deflection_deg)
            ),
        },
        None => Verdict::NotEvaluable(format!("{elbow_text}: el giro no tiene tramos")),
    }
}

fn fmt_deg(v: f64) -> String {
    let s = format!("{v:.1}");
    s.strip_suffix(".0").map(str::to_string).unwrap_or(s)
}

/// The link's catalogue and its pipe row (DN and class), or why there is none.
fn pipe_row<'a>(
    p: &'a Project,
    link: &Link,
) -> Result<(&'a crate::catalogue::AssignedCatalogue, &'a Pipe), String> {
    let assigned = catalogue_of_link(p, link).map_err(|why| format!("sin catálogo ({why})"))?;
    let dn = link.dn().ok_or("el tramo no declara su DN")?;
    let class = match link.get("clase_tuberia") {
        Some(Value::Text(t)) => Some(t.as_str()),
        _ => None,
    };
    let entry = pipe_entry(assigned, dn, class)?;
    Ok((assigned, entry.row))
}

/// One pipe's own limit for the turn: `Ok(Covered | Uncovered)` or why it cannot be said.
fn pipe_allows(p: &Project, link: &Link, turn: &Turn) -> Result<Verdict, String> {
    let (assigned, row) = pipe_row(p, link)?;
    let catalogue = &assigned.catalogo;
    let system = format!(
        "{} {} ({})",
        catalogue.material.key(),
        catalogue.routing.label(),
        catalogue.manufacturer
    );
    Ok(match catalogue.routing {
        Routing::Flexible => {
            let (radius, published) = min_bend_radius(row.min_bend_radius, row.outside_diameter_mm)
                .map_err(|gap| {
                    format!(
                        "radio mínimo de curvatura {} en el catálogo",
                        gap_text(gap, false)
                    )
                })?;
            if turn.drawn_radius_m + 1e-9 >= radius {
                Verdict::Covered
            } else {
                Verdict::Uncovered {
                    measured: turn.drawn_radius_m,
                    limit: radius,
                    unit: "m",
                    why: format!(
                        "{system}: radio dibujado {:.2} m < radio mínimo de curvatura {:.2} m ({published})",
                        turn.drawn_radius_m, radius
                    ),
                }
            }
        }
        Routing::Rigid => {
            let deflection = joint_deflection(row.joint_deflection_deg).map_err(|gap| {
                format!("deflexión de junta {} en el catálogo", gap_text(gap, true))
            })?;
            if turn.angle_deg <= deflection + 1e-9 {
                Verdict::Covered
            } else {
                Verdict::Uncovered {
                    measured: turn.angle_deg,
                    limit: deflection,
                    unit: "°",
                    why: format!(
                        "{system}: giro de {:.1}° sin codo del catálogo y la junta admite {deflection}°",
                        turn.angle_deg
                    ),
                }
            }
        }
    })
}

/// The radius in metres and how the sheet publishes it.
fn min_bend_radius(r: BendRadius, outside_mm: f64) -> Result<(f64, String), Gap> {
    match r {
        BendRadius::Metres(m) => Ok((m, format!("{m} m publicados"))),
        BendRadius::TimesOutsideDiameter { times_od } => Ok((
            times_od * outside_mm / 1000.0,
            format!("{times_od} veces el diámetro exterior de {outside_mm} mm"),
        )),
        BendRadius::Gap(g) => Err(g),
    }
}

/// A joint the sheet says has no deflection (`no_aplica`, a fused or cemented joint) admits none;
/// one whose deflection is not published cannot be judged.
fn joint_deflection(d: Measure) -> Result<f64, Gap> {
    match d {
        Measure::Value(v) => Ok(v),
        Measure::Gap(Gap::NotApplicable) => Ok(0.0),
        Measure::Gap(g) => Err(g),
    }
}

/// The gap in words that agree with the value named: «deflexión … no publicada».
fn gap_text(g: Gap, feminine: bool) -> &'static str {
    match (g, feminine) {
        (Gap::NotPublished, true) => "no publicada",
        (Gap::NotPublished, false) => "no publicado",
        (Gap::NotApplicable, _) => "no aplica",
    }
}
