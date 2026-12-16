//! Where a pinned library element sits on its node and which pipe meets which connection
//! (F25-05, D132; docs/28 §8.2). Drawing only: no vertex of the design moves (D46 P1).
//!
//! The element turns about Z so its connections face the pipes that reach the node: each pipe
//! meets the free connection of its DN closest to its direction, and among the turns that put a
//! connection on a pipe the one that meets most pipes, then the one that sends the water in at an
//! `entrada` and out at a `salida`, then the straightest wins. Its met connections go to the drawn
//! axis of their pipes; only with none met does its `apoyo` go to the node's invert (D149). The
//! pipes are drawn from the mouth of their connection (`<conexión>__<tramo>`, as
//! `pipe_layout::wall_offset` reads it).

use std::collections::BTreeMap;
use std::path::Path;

use crate::biblioteca::{ANCLA_SOLERA, Entrada};
use crate::model::{Link, Node, Project};
use crate::pinned_element::{PinnedConnection, PinnedElement};
use crate::port_frame::{drawing_bore_m, drawn_invert_at};

/// Extra of the piece that draws a pinned element: its full reference.
pub const ELEMENT_EXTRA: &str = "redes_elemento";
/// The id of the piece that draws a pinned element is this before its reference.
pub const ELEMENT_PIECE_PREFIX: &str = "elemento:";
/// A pipe meets a connection whose direction is closer than this to its own (degrees).
pub const MEETING_TOLERANCE_DEG: f64 = 45.0;
/// Below this a direction in plan has no azimuth (a vertical axis).
const NO_PLAN_DIRECTION: f64 = 1e-9;

/// The pinned element a node uses, with its full reference.
pub fn pinned_element_of<'a>(p: &'a Project, node: &Node) -> Option<(&'a str, &'a PinnedElement)> {
    let reference = node.elemento.as_ref()?.pinned.as_ref()?;
    p.elementos
        .get_key_value(reference)
        .map(|(k, e)| (k.as_str(), e))
}

/// The library piece a node is drawn with: its pinned element if that has a model whose copies
/// are sound, else the baked or user piece of `modelo`, else none (the fallback piece).
pub fn drawn_piece_id(p: &Project, node: &Node) -> Option<String> {
    match pinned_element_of(p, node) {
        Some((reference, pinned)) if pinned.drawn_model().is_some() => {
            Some(format!("{ELEMENT_PIECE_PREFIX}{reference}"))
        }
        _ => node.modelo.clone(),
    }
}

/// One piece per pinned element with a model, for the views to draw it as any library piece: its
/// file is the copy beside the project in `project_dir`, its anchors its connections and support.
pub fn element_pieces(p: &Project, project_dir: &Path) -> Vec<Entrada> {
    p.elementos
        .iter()
        .filter_map(|(reference, pinned)| {
            let model = pinned.drawn_model()?;
            Some(element_piece(reference, pinned, &project_dir.join(model)))
        })
        .collect()
}

/// What the opened project says of each damaged copy: which one and where (audit DAT-05).
pub fn damaged_copies(p: &Project) -> Vec<&str> {
    p.elementos
        .values()
        .filter_map(|pinned| pinned.copies.damaged.as_deref())
        .collect()
}

fn element_piece(reference: &str, pinned: &PinnedElement, file: &Path) -> Entrada {
    let mut anchors: BTreeMap<String, [f32; 3]> = pinned
        .connections
        .iter()
        .map(|c| (c.name.clone(), lowered(c.pos)))
        .collect();
    if let Some(support) = pinned.support {
        anchors.insert(ANCLA_SOLERA.to_string(), lowered(support));
    }
    Entrada {
        id: format!("{ELEMENT_PIECE_PREFIX}{reference}"),
        familia: pinned.redes_family.clone().unwrap_or_default(),
        subtipo: pinned.subtype.clone(),
        dn_mm: None,
        archivo: file.to_string_lossy().into_owned(),
        escala: 1.0,
        triangulos: 0,
        dimensiones_m: [0.0; 3],
        bytes: 0,
        volumen_m3: None,
        area_m2: None,
        cerrada: None,
        anclas: anchors,
        extras: BTreeMap::from([(ELEMENT_EXTRA.to_string(), reference.to_string())]),
        despiece: Vec::new(),
        sin_despiece: None,
        licencia: Some(pinned.licence.clone()),
        autor: Some(pinned.author.clone()),
    }
}

fn lowered(q: [f64; 3]) -> [f32; 3] {
    [q[0] as f32, q[1] as f32, q[2] as f32]
}

/// Whether a library piece draws a pinned element.
pub fn draws_element(piece: &Entrada) -> bool {
    piece.extras.contains_key(ELEMENT_EXTRA)
}

/// How a pinned element sits on its node.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementPlacement {
    /// Turn about Z, degrees counter-clockwise from the element's frame.
    pub rotation_deg: f64,
    /// Height the element's origin goes to (m).
    pub base_m: f64,
    /// The anchors the pipes are drawn from, in the element's frame: `<conexión>__<tramo>` for
    /// each pipe met at a connection, and `solera` for the support.
    pub anchors: BTreeMap<String, [f32; 3]>,
    /// `(connection, link)` of every pipe met.
    pub met: Vec<(String, String)>,
    /// Connections no pipe meets.
    pub free_connections: Vec<String>,
    /// Pipes that reach the node and meet no free connection of their DN.
    pub unmet_links: Vec<String>,
    /// What gave [`ElementPlacement::base_m`].
    pub placed_by: PlacedBy,
    /// Height the support would give the origin minus the one its mouths on the pipes give (m):
    /// only with a support and met pipes, told and never applied (D149).
    pub support_offset_m: Option<f64>,
}

/// What a pinned element's height comes from (D149).
#[derive(Clone, Debug, PartialEq)]
pub enum PlacedBy {
    /// Its met connections on the drawn axis of these pipes, by code (on average).
    PipeAxes(Vec<String>),
    /// No pipe met: its support on the node's invert.
    Support,
    /// No pipe met and no support: its origin on the node's invert.
    Invert,
}

/// The height of an element's origin and what gave it.
struct BaseHeight {
    base_m: f64,
    placed_by: PlacedBy,
    support_offset_m: Option<f64>,
}

/// A pipe as it reaches a node: its direction away from the node, its DN and its flow.
struct PipeAt<'a> {
    link: &'a Link,
    azimuth_deg: f64,
    dn_mm: Option<u32>,
    incoming: bool,
}

/// A connection as the matching reads it.
struct Mouth<'a> {
    connection: &'a PinnedConnection,
    azimuth_deg: Option<f64>,
}

/// How well a turn meets the pipes: fewer unmet pipes, then fewer met against their flow, then
/// the smaller total angle.
#[derive(Clone, Debug)]
struct Meeting {
    rotation_deg: f64,
    pairs: Vec<(usize, usize)>,
    unmet: usize,
    against_flow: usize,
    total_error_deg: f64,
}

impl Meeting {
    fn better_than(&self, other: &Meeting) -> bool {
        (self.unmet, self.against_flow)
            .cmp(&(other.unmet, other.against_flow))
            .then(self.total_error_deg.total_cmp(&other.total_error_deg))
            .is_lt()
    }
}

/// Where the pinned element of `node` sits, or `None` when the node uses no pinned element.
pub fn element_placement(p: &Project, node: &Node) -> Option<ElementPlacement> {
    let (_, pinned) = pinned_element_of(p, node)?;
    let pipes = pipes_at(p, node);
    let mouths: Vec<Mouth> = pinned.connections.iter().map(mouth).collect();
    let fallback_turn = node.num("giro").filter(|g| g.is_finite()).unwrap_or(0.0);
    let meeting = best_meeting(&pipes, &mouths, fallback_turn);
    let met: Vec<(String, String)> = meeting
        .pairs
        .iter()
        .map(|&(l, c)| {
            (
                mouths[c].connection.name.clone(),
                pipes[l].link.code.clone(),
            )
        })
        .collect();
    let mut anchors: BTreeMap<String, [f32; 3]> = meeting
        .pairs
        .iter()
        .map(|&(l, c)| {
            let connection = mouths[c].connection;
            let name = format!("{}__{}", connection.name, pipes[l].link.code);
            (name, lowered(connection.pos))
        })
        .collect();
    if let Some(support) = pinned.support {
        anchors.insert(ANCLA_SOLERA.to_string(), lowered(support));
    }
    let base = base_height(p, node, pinned, &pipes, &mouths, &meeting.pairs);
    Some(ElementPlacement {
        rotation_deg: meeting.rotation_deg,
        base_m: base.base_m,
        placed_by: base.placed_by,
        support_offset_m: base.support_offset_m,
        anchors,
        free_connections: (0..mouths.len())
            .filter(|c| !meeting.pairs.iter().any(|&(_, m)| m == *c))
            .map(|c| mouths[c].connection.name.clone())
            .collect(),
        unmet_links: (0..pipes.len())
            .filter(|l| !meeting.pairs.iter().any(|&(m, _)| m == *l))
            .map(|l| pipes[l].link.code.clone())
            .collect(),
        met,
    })
}

/// The pipes that reach `node`, by code, each with its direction away from the node.
fn pipes_at<'a>(p: &'a Project, node: &Node) -> Vec<PipeAt<'a>> {
    let mut links: Vec<&Link> = p
        .tramos_de(node.id)
        .filter(|l| !l.deleted && l.from != l.to)
        .collect();
    links.sort_by(|a, b| a.code.cmp(&b.code));
    links
        .into_iter()
        .filter_map(|link| {
            let incoming = link.to == node.id;
            let mut path: Vec<_> = link.path.iter().map(|q| q.p2()).collect();
            if incoming {
                path.reverse();
            }
            let start = *path.first()?;
            let ahead = path.iter().find(|q| q.dist(start) > NO_PLAN_DIRECTION)?;
            Some(PipeAt {
                link,
                azimuth_deg: (ahead.y - start.y).atan2(ahead.x - start.x).to_degrees(),
                dn_mm: link.dn(),
                incoming,
            })
        })
        .collect()
}

/// A connection's direction in plan: its axis, else the way to its mouth from the centre.
fn mouth(connection: &PinnedConnection) -> Mouth<'_> {
    let plan =
        |v: [f64; 3]| (v[0].hypot(v[1]) > NO_PLAN_DIRECTION).then(|| v[1].atan2(v[0]).to_degrees());
    Mouth {
        connection,
        azimuth_deg: plan(connection.axis).or_else(|| plan(connection.pos)),
    }
}

fn fits(pipe: &PipeAt, mouth: &Mouth) -> bool {
    match (pipe.dn_mm, mouth.connection.dn_mm) {
        (Some(a), Some(b)) => a == b,
        _ => true,
    }
}

/// The turn that meets the pipes best: one candidate per pipe and connection that fit; without
/// any, the node's own turn.
fn best_meeting(pipes: &[PipeAt], mouths: &[Mouth], fallback_turn: f64) -> Meeting {
    let mut candidates = Vec::new();
    for pipe in pipes {
        for m in mouths.iter().filter(|m| fits(pipe, m)) {
            if let Some(azimuth) = m.azimuth_deg {
                candidates.push(normalised(pipe.azimuth_deg - azimuth));
            }
        }
    }
    if candidates.is_empty() {
        candidates.push(normalised(fallback_turn));
    }
    let mut best: Option<Meeting> = None;
    for rotation in candidates {
        let meeting = meeting_at(pipes, mouths, rotation);
        if best.as_ref().is_none_or(|b| meeting.better_than(b)) {
            best = Some(meeting);
        }
    }
    best.unwrap_or_else(|| meeting_at(pipes, mouths, normalised(fallback_turn)))
}

/// Each pipe, by code, takes the free connection of its DN closest to it within the tolerance.
fn meeting_at(pipes: &[PipeAt], mouths: &[Mouth], rotation_deg: f64) -> Meeting {
    let mut taken = vec![false; mouths.len()];
    let mut meeting = Meeting {
        rotation_deg,
        pairs: Vec::new(),
        unmet: 0,
        against_flow: 0,
        total_error_deg: 0.0,
    };
    for (l, pipe) in pipes.iter().enumerate() {
        let closest = mouths
            .iter()
            .enumerate()
            .filter(|(c, m)| !taken[*c] && fits(pipe, m))
            .filter_map(|(c, m)| {
                let turned = m.azimuth_deg? + rotation_deg;
                Some((c, normalised(pipe.azimuth_deg - turned).abs()))
            })
            .filter(|(_, error)| *error < MEETING_TOLERANCE_DEG)
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((c, error)) = closest else {
            meeting.unmet += 1;
            continue;
        };
        taken[c] = true;
        meeting.pairs.push((l, c));
        meeting.total_error_deg += error;
        if against_flow(pipe, mouths[c].connection) {
            meeting.against_flow += 1;
        }
    }
    meeting
}

/// A pipe bringing water in at an outlet, or taking it out at an inlet.
fn against_flow(pipe: &PipeAt, connection: &PinnedConnection) -> bool {
    let name = connection.name.to_lowercase();
    if pipe.incoming {
        name.contains("salida")
    } else {
        name.contains("entrada")
    }
}

/// Angle in (-180, 180].
fn normalised(deg: f64) -> f64 {
    let d = deg.rem_euclid(360.0);
    if d > 180.0 { d - 360.0 } else { d }
}

/// The height of the element's origin (D149): its met connections on the drawn axis of their
/// pipes, on average; else its support on the node's invert; else the node's invert. With a
/// support and met pipes, the support's height is only told, as its difference.
fn base_height(
    p: &Project,
    node: &Node,
    pinned: &PinnedElement,
    pipes: &[PipeAt],
    mouths: &[Mouth],
    pairs: &[(usize, usize)],
) -> BaseHeight {
    let by_support = pinned.support.map(|support| node.z_invert - support[2]);
    let on_axes: Vec<(f64, &str)> = pairs
        .iter()
        .filter_map(|&(l, c)| {
            let link = pipes[l].link;
            let invert = drawn_invert_at(p, link, !pipes[l].incoming).ok()?;
            let axis = invert + drawing_bore_m(p, link) * 0.5;
            let origin = axis - mouths[c].connection.pos[2];
            origin.is_finite().then_some((origin, link.code.as_str()))
        })
        .collect();
    if on_axes.is_empty() {
        let (base_m, placed_by) = match by_support {
            Some(on_support) => (on_support, PlacedBy::Support),
            None => (node.z_invert, PlacedBy::Invert),
        };
        return BaseHeight {
            base_m,
            placed_by,
            support_offset_m: None,
        };
    }
    let base_m = on_axes.iter().map(|(h, _)| h).sum::<f64>() / on_axes.len() as f64;
    BaseHeight {
        base_m,
        placed_by: PlacedBy::PipeAxes(on_axes.iter().map(|(_, c)| c.to_string()).collect()),
        support_offset_m: by_support.map(|on_support| on_support - base_m),
    }
}

#[cfg(test)]
pub(crate) mod tests;
