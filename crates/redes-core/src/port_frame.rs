//! Where the pipes meet a fitting, as drawn: the bore a solid is placed with, the invert at each
//! end and the frame of the fitting's ports. The pipe layout and the baking of a piece both read
//! it, so it lives below them (F15-15b). Drawing only: no datum is made.

use crate::model::{Link, Node, Project};

/// Name of a port of a bent piece: its place in the frame, not the way the water runs.
pub const NEUTRAL_PORT: &str = "boca";

/// How the ports of a piece are named and which one is the reference.
///
/// By flow, the reference is the inlet of the run and the ports say whether the water comes in or
/// goes out (`entrada__1`, `salida__2`): a check valve or a reducer needs it. A bent piece on a line
/// (an elbow, a tee) is a catalogue piece that looks the same whichever way the water runs
/// (F20-13): its ports are named by their place (`boca__1`…) and the reference is the end of the
/// run that turns it to the left, so a left and a right 45° elbow are one piece turned. The angle
/// is never changed: a 45° and a 90° elbow stay two pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PortFrameRule {
    #[default]
    ByFlow,
    HandFree,
}

/// The bore a solid is placed with: the declared inner diameter, else the one of the link's row
/// in its catalogue (D22), else the DN, the closest geometry there is. Drawing only.
pub fn drawing_bore_m(p: &Project, link: &Link) -> f64 {
    link.num("diametro_interior")
        .filter(|d| *d > 0.0)
        .or_else(|| crate::catalogue::catalogue_inside_diameter_mm(p, link))
        .map_or_else(|| link.diametro_interior_m(), |d| d / 1000.0)
}

/// A fitting's ports in its own frame: the reference port points to -X (azimuth 180°), so the
/// run goes along +X. Turning the piece by `rotation_deg` puts every port on its pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct PortFrame {
    /// World azimuth the frame is turned by (degrees, counter-clockwise from +X).
    pub rotation_deg: f64,
    /// Invert of the reference pipe at the object (m).
    pub reference_invert_m: f64,
    /// The reference port first, then the others by azimuth.
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// `entrada__<n>` for a pipe that ends at the fitting, `salida__<n>` for one that starts there;
    /// it names the anchor. The number is the port's place in the frame, not the pipe's code, so
    /// the piece is shared.
    pub name: String,
    pub link: String,
    /// Direction to the pipe in the frame (degrees), unrounded.
    pub azimuth_deg: f64,
    pub dn_mm: Option<u32>,
}

struct PipeEnd<'a> {
    link: &'a Link,
    incoming: bool,
    azimuth_deg: f64,
    invert_m: f64,
}

/// The invert a fitting is sat on at one end of a pipe: the declared invert, or the declared axis or
/// crown moved by the drawing bore, as the pipe solid is placed (D27). Drawing only: no datum.
pub(crate) fn drawn_invert_at(
    p: &Project,
    l: &Link,
    starts_here: bool,
) -> Result<f64, &'static str> {
    let declared = if starts_here {
        l.cota_solera_inicio
    } else {
        l.cota_solera_fin
    };
    let height = declared
        .or_else(|| {
            l.cotas_trazado()
                .map(|(a, b)| if starts_here { a } else { b })
        })
        .filter(|z| z.is_finite())
        .ok_or("el tramo no trae cota en este extremo")?;
    match l.height_reference() {
        Some(crate::model::HeightReference::Solera) => Ok(height),
        None => Err("el tramo no declara la referencia de sus cotas (D27)"),
        Some(_) if l.drawn_as_line() => Err("el tramo no trae diámetro con que dibujarlo"),
        Some(_) => {
            let bore = drawing_bore_m(p, l);
            Ok(height + l.axis_rise_m(bore) - bore * 0.5)
        }
    }
}

/// The ports of a fitting from the pipes that reach it, or why they cannot be placed. Nothing
/// is guessed: each pipe needs its drawn direction and its invert at the fitting.
pub fn node_port_frame(p: &Project, node: &Node) -> Result<PortFrame, String> {
    port_frame(p, node, PortFrameRule::default())
}

/// [`node_port_frame`] as a recipe or a baked piece frames it (F20-13): with neutral port names
/// and, for a bent piece, the reference that turns it to the left.
pub fn port_frame(p: &Project, node: &Node, rule: PortFrameRule) -> Result<PortFrame, String> {
    let mut links: Vec<&Link> = p.tramos_de(node.id).collect();
    if links.is_empty() {
        return Err("sin tramos conectados".into());
    }
    links.sort_by(|a, b| a.code.cmp(&b.code));
    let ends = links
        .into_iter()
        .map(|l| pipe_end(p, l, node).map_err(|why| format!("{}: {why}", l.code)))
        .collect::<Result<Vec<_>, _>>()?;
    let by_flow = reference_end(&ends);
    let hand_free = rule == PortFrameRule::HandFree;
    let reference = if hand_free {
        hand_free_reference(&ends, by_flow)
    } else {
        by_flow
    };
    Ok(frame_from(&ends, reference, hand_free))
}

fn frame_from(ends: &[PipeEnd], reference: usize, neutral_names: bool) -> PortFrame {
    let reference = &ends[reference];
    let rotation = normalise_degrees(reference.azimuth_deg - 180.0);
    let mut others: Vec<(f64, &PipeEnd)> = ends
        .iter()
        .filter(|e| !std::ptr::eq(*e, reference))
        .map(|e| (normalise_degrees(e.azimuth_deg - rotation), e))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ordered = std::iter::once((180.0, reference)).chain(others);
    let ports = ordered
        .enumerate()
        .map(|(i, (azimuth_deg, e))| Port {
            name: port_name(neutral_names, e.incoming, i + 1),
            link: e.link.code.clone(),
            azimuth_deg,
            dn_mm: e.link.dn(),
        })
        .collect();
    PortFrame {
        rotation_deg: rotation,
        reference_invert_m: reference.invert_m,
        ports,
    }
}

pub(crate) fn port_name(neutral: bool, incoming: bool, place: usize) -> String {
    let kind = match (neutral, incoming) {
        (true, _) => NEUTRAL_PORT,
        (false, true) => "entrada",
        (false, false) => "salida",
    };
    format!("{kind}__{place}")
}

/// The port the frame starts from: one of the straightest pair of pipes (the run of a tee), the
/// incoming one if only one of the pair comes in, else the first by code.
fn reference_end(ends: &[PipeEnd]) -> usize {
    match straightest_pair(ends) {
        Some((i, j)) if !ends[i].incoming && ends[j].incoming => j,
        Some((i, _)) => i,
        None => 0,
    }
}

fn straightest_pair(ends: &[PipeEnd]) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..ends.len() {
        for j in i + 1..ends.len() {
            let spread = normalise_degrees(ends[i].azimuth_deg - ends[j].azimuth_deg).abs();
            if best.is_none_or(|(s, _, _)| spread > s + 1e-9) {
                best = Some((spread, i, j));
            }
        }
    }
    best.map(|(_, i, j)| (i, j))
}

/// Of the two ends of the run, the one from which the other ports lie furthest to the left
/// (counter-clockwise): a right turn seen from its other end is a left turn, so both hands of a
/// bend are one piece turned about Z. The DN of each port takes part, so a port of another DN keeps
/// its side. Equal both ways (a straight run), the reference by flow stays.
fn hand_free_reference(ends: &[PipeEnd], by_flow: usize) -> usize {
    let Some((i, j)) = straightest_pair(ends) else {
        return by_flow;
    };
    let layout = |reference: usize| -> Vec<(i64, u32)> {
        frame_from(ends, reference, true)
            .ports
            .iter()
            .skip(1)
            .map(|q| ((q.azimuth_deg * 1e6).round() as i64, q.dn_mm.unwrap_or(0)))
            .collect()
    };
    match layout(i).cmp(&layout(j)) {
        std::cmp::Ordering::Greater => i,
        std::cmp::Ordering::Less => j,
        std::cmp::Ordering::Equal => by_flow,
    }
}

fn pipe_end<'a>(p: &Project, l: &'a Link, node: &Node) -> Result<PipeEnd<'a>, String> {
    let starts_here = l.from == node.id;
    let invert = drawn_invert_at(p, l, starts_here)?;
    let mut path = l.path.iter();
    let neighbour = if starts_here {
        path.find(|q| q.p2().dist(node.pos) > 1e-6)
    } else {
        path.rev().find(|q| q.p2().dist(node.pos) > 1e-6)
    }
    .ok_or("el trazado del tramo no sale del objeto")?;
    Ok(PipeEnd {
        link: l,
        incoming: !starts_here,
        azimuth_deg: (neighbour.y - node.pos.y)
            .atan2(neighbour.x - node.pos.x)
            .to_degrees(),
        invert_m: invert,
    })
}

pub(crate) fn normalise_degrees(a: f64) -> f64 {
    let wrapped = a.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}
