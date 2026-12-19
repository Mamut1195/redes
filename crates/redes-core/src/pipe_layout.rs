//! Baked pipe segments laid along their links (F17-04, docs/familias/F17-04-tuberia.md).
//!
//! A link is never baked whole: one commercial segment (bell, spigot and joint) is baked per DN,
//! wall, material and system, and repeated here along the drawn axis of every link that uses it.
//! Every segment but the last is the whole piece; the last one is cut where the link ends, drawn
//! with the barrel alone stretched to its length (the barrel is prismatic along the axis, so the
//! stretch is exact). Nothing here changes the design path: only where the drawing starts and ends.
//!
//! The drawn axis stops at the wall of the nodes it joins: at the anchor a baked piece declares
//! for this link (`entrada__<code>`/`salida__<code>`, docs/17 section F17-03), else at the edge of
//! the fallback piece.

use crate::error::RedesError;
use crate::redes_err;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::sync::Arc;

use crate::geom::P3;
use crate::glb::Vertice;
use crate::model::{ElementId, Link, Project};
pub use crate::port_frame::drawing_bore_m;

/// The part of a pipe piece the viewer may stretch along the axis.
pub const BARREL_PART: &str = "cuerpo";
/// Empties at both ends of the segment axis: their distance is the laying length.
pub const SEGMENT_START_ANCHOR: &str = "entrada";
pub const SEGMENT_END_ANCHOR: &str = "salida";

/// Gap the parametric pieces leave around a node for its pipes (their wall).
const FALLBACK_WALL_GAP_M: f64 = 0.15;
/// A trimmed end never takes more than this share of the first or last run of the path: a pipe
/// between two very close nodes still shows a stub.
const MAX_TRIM_SHARE: f64 = 0.45;
/// Colour of a triangle whose piece declares no material.
const UNPAINTED: [f32; 3] = [0.62, 0.60, 0.56];
/// Shorter remainders are not drawn: they would be a sliver inside the node wall.
const MIN_PIECE_M: f64 = 1e-3;

/// A baked pipe segment, ready to be laid along links.
#[derive(Clone)]
pub struct PipeSegment {
    /// The whole segment: barrel, bell and joint.
    pub full: Arc<Vec<Vertice>>,
    /// The barrel alone, from the spigot end (x = 0) to where the bell starts.
    pub barrel: Arc<Vec<Vertice>>,
    /// Distance between the spigot ends of two laid segments.
    pub laying_length_m: f64,
    /// Where the barrel ends along the axis.
    pub barrel_end_m: f64,
    /// Largest distance from the axis to the mesh (the bell), for culling.
    pub radius_m: f64,
    /// Extent of the whole segment along the axis (the bell reaches past the laying length).
    pub span_m: (f64, f64),
}

impl PipeSegment {
    /// Reads a segment baked by `tools/blender/build_pipe.py`.
    pub fn from_glb(bytes: &[u8]) -> Result<PipeSegment, RedesError> {
        let parts = crate::biblioteca::triangles_by_part(bytes)?;
        let anchors = crate::biblioteca::anclas_de_glb(bytes)?;
        let (Some(start), Some(end)) = (
            anchors.get(SEGMENT_START_ANCHOR),
            anchors.get(SEGMENT_END_ANCHOR),
        ) else {
            return Err(redes_err!(
                PipeNoAnchors,
                "el tramo de tubo no trae las anclas {SEGMENT_START_ANCHOR} y {SEGMENT_END_ANCHOR}"
            ));
        };
        let laying_length_m = (end[0] - start[0]) as f64;
        let barrel = parts.get(BARREL_PART).ok_or_else(|| {
            redes_err!(
                PipeNoBody,
                "el tramo de tubo no trae la parte {BARREL_PART}"
            )
        })?;
        let barrel_end_m = barrel
            .iter()
            .flat_map(|t| t.pos)
            .map(|q| q[0])
            .fold(f64::NEG_INFINITY, f64::max);
        if !(laying_length_m > 0.0 && barrel_end_m > 0.0) {
            return Err(redes_err!(
                PipeNoLength,
                "el tramo de tubo no tiene largo a lo largo de X"
            ));
        }
        let all: Vec<_> = parts.values().flatten().collect();
        let mut span = (f64::INFINITY, f64::NEG_INFINITY);
        let mut radius = 0.0f64;
        for q in all.iter().flat_map(|t| t.pos) {
            span = (span.0.min(q[0]), span.1.max(q[0]));
            radius = radius.max(q[1].hypot(q[2]));
        }
        Ok(PipeSegment {
            full: Arc::new(vertices(all.into_iter())),
            barrel: Arc::new(vertices(barrel.iter())),
            laying_length_m,
            barrel_end_m,
            radius_m: radius,
            span_m: span,
        })
    }
}

/// Vertices of glTF triangles with the normals the piece was baked with (F20-07e).
fn vertices<'a>(tris: impl Iterator<Item = &'a crate::biblioteca::TrianguloLeido>) -> Vec<Vertice> {
    let mut out = Vec::new();
    for t in tris {
        let pos = t.pos.map(|q| [q[0] as f32, q[1] as f32, q[2] as f32]);
        for (q, normal) in pos.into_iter().zip(t.corner_normals()) {
            out.push(Vertice {
                pos: q,
                normal,
                color: t.color.unwrap_or(UNPAINTED),
            });
        }
    }
    out
}

/// Anchors of the nodes drawn by a library piece, by node.
pub type NodeAnchors = HashMap<ElementId, BTreeMap<String, [f32; 3]>>;

/// What the viewer needs to draw baked pipes: the segment of each link that has one and the
/// anchors of the nodes, where the pipes start and end.
#[derive(Clone, Default)]
pub struct PipePieces {
    pub by_link: HashMap<ElementId, Arc<PipeSegment>>,
    pub node_anchors: NodeAnchors,
    /// Links of a flexible system, laid along their drawn path instead of by chords.
    pub along_path: HashSet<ElementId>,
}

impl PipePieces {
    /// The segment of a link and how its catalogue says it is laid (D22).
    pub fn insert(&mut self, p: &Project, link: &Link, segment: Arc<PipeSegment>) {
        if bends_with_path(p, link) {
            self.along_path.insert(link.id);
        }
        self.by_link.insert(link.id, segment);
    }

    /// The segments of a link along its drawn axis, as its system is laid.
    pub fn lay(&self, link: ElementId, axis: &[[f64; 3]], seg: &PipeSegment) -> Vec<LaidPiece> {
        if self.along_path.contains(&link) {
            lay_segments_along_path(axis, seg)
        } else {
            lay_segments(axis, seg)
        }
    }
}

/// Whether the catalogue assigned to a link is of a flexible system (`trazado: flexible`, D22):
/// the pipe bends with its drawn path. Without a catalogue nothing says so, and it is laid
/// in straight segments like a rigid pipe.
pub fn bends_with_path(p: &Project, link: &Link) -> bool {
    crate::catalogue::catalogue_of_link(p, link)
        .is_ok_and(|a| a.catalogo.routing == crate::catalogue::Routing::Flexible)
}

/// How a laid piece is drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PieceKind {
    /// The whole segment, with its bell.
    Full,
    /// The barrel alone, stretched: the cut segment at the end of a link, or a run of segments
    /// drawn plain from afar.
    Barrel,
}

/// One segment laid on a link, in local coordinates (origin subtracted, real elevations).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LaidPiece {
    pub start: [f64; 3],
    /// Unit vector along the axis.
    pub direction: [f64; 3],
    pub length_m: f64,
    /// Stretch along the axis: 1 for a whole segment on a straight run.
    pub scale_x: f64,
    pub kind: PieceKind,
}

impl LaidPiece {
    pub fn end(&self) -> [f64; 3] {
        [0, 1, 2].map(|k| self.start[k] + self.direction[k] * self.length_m)
    }

    /// Cosine and sine of the turn about Z that takes +X to the axis in plan.
    pub fn yaw(&self) -> [f64; 2] {
        let [dx, dy, _] = self.direction;
        let h = dx.hypot(dy);
        if h < 1e-12 {
            [1.0, 0.0]
        } else {
            [dx / h, dy / h]
        }
    }

    /// Cosine and sine of the tilt that lifts +X to the axis (positive uphill).
    pub fn pitch(&self) -> [f64; 2] {
        let [dx, dy, dz] = self.direction;
        [dx.hypot(dy), dz]
    }

    /// A vertex of the segment mesh in local coordinates: stretched along X, tilted, then
    /// turned, in `f64` (docs/15).
    pub fn place(&self, v: [f32; 3]) -> [f64; 3] {
        let (x, y, z) = (v[0] as f64 * self.scale_x, v[1] as f64, v[2] as f64);
        let [cp, sp] = self.pitch();
        let [cy, sy] = self.yaw();
        let (x1, z1) = (x * cp - z * sp, x * sp + z * cp);
        [
            self.start[0] + x1 * cy - y * sy,
            self.start[1] + x1 * sy + y * cy,
            self.start[2] + z1,
        ]
    }

    /// The part of the piece at least `near` in front of the camera, drawn as the barrel alone, or
    /// `None` if none of it is. `depth_start` and `depth_end` are the depths of its two ends: the
    /// painter drops a triangle with a corner behind the camera, so a commercial segment that runs
    /// past the camera would vanish whole instead of being cut where the view starts.
    pub fn in_front(
        &self,
        depth_start: f64,
        depth_end: f64,
        near: f64,
        seg: &PipeSegment,
    ) -> Option<LaidPiece> {
        if depth_start >= near && depth_end >= near {
            return Some(*self);
        }
        if depth_start < near && depth_end < near {
            return None;
        }
        let cut = (near - depth_start) / (depth_end - depth_start);
        let (from, to) = if depth_start < near {
            (cut, 1.0)
        } else {
            (0.0, cut)
        };
        let piece = LaidPiece {
            start: [0, 1, 2].map(|k| self.start[k] + self.direction[k] * self.length_m * from),
            length_m: self.length_m * (to - from),
            ..*self
        };
        Some(piece.as_barrel(seg))
    }

    /// The same span drawn as the barrel alone.
    pub fn as_barrel(&self, seg: &PipeSegment) -> LaidPiece {
        LaidPiece {
            scale_x: self.length_m / seg.barrel_end_m,
            kind: PieceKind::Barrel,
            ..*self
        }
    }
}

/// Segments along an axis (local coordinates): whole ones every laying length and the last one
/// cut at the end. A segment over a bend of the path follows its chord: a rigid pipe turns only
/// at its joints.
pub fn lay_segments(axis: &[[f64; 3]], seg: &PipeSegment) -> Vec<LaidPiece> {
    let walk = Walk::new(axis);
    commercial_spans(&walk, seg)
        .filter_map(|(s0, s1, last)| {
            let piece = straight_piece(walk.at(s0), walk.at(s1), (0.0, 0.0), seg)?;
            // The link ends at a node wall with a plain cut end, never with a bell.
            Some(if last { piece.as_barrel(seg) } else { piece })
        })
        .collect()
}

/// [`lay_segments`] for a flexible pipe (D22, F20-14): a segment over a bend of the path bends
/// with it, drawn as one barrel per run of the path, so the pipe follows the drawn alignment in
/// plan and in profile instead of cutting across. The weld bead of such a segment is not drawn.
pub fn lay_segments_along_path(axis: &[[f64; 3]], seg: &PipeSegment) -> Vec<LaidPiece> {
    let walk = Walk::new(axis);
    let mut out = Vec::new();
    for (s0, s1, last) in commercial_spans(&walk, seg) {
        let bends: Vec<usize> = (1..axis.len().saturating_sub(1))
            .filter(|&i| {
                walk.cumulative[i] > s0 + MIN_PIECE_M && walk.cumulative[i] < s1 - MIN_PIECE_M
            })
            .collect();
        if bends.is_empty() {
            let piece = straight_piece(walk.at(s0), walk.at(s1), (0.0, 0.0), seg);
            out.extend(piece.map(|p| if last { p.as_barrel(seg) } else { p }));
            continue;
        }
        let cuts: Vec<(f64, Option<usize>)> = std::iter::once((s0, None))
            .chain(bends.iter().map(|&i| (walk.cumulative[i], Some(i))))
            .chain(std::iter::once((s1, None)))
            .collect();
        for w in cuts.windows(2) {
            let overlap = |vertex: Option<usize>| {
                vertex.map_or(0.0, |i| corner_overlap(axis, i, seg.radius_m))
            };
            let reach = (overlap(w[0].1), overlap(w[1].1));
            let piece = straight_piece(walk.at(w[0].0), walk.at(w[1].0), reach, seg);
            out.extend(piece.map(|p| p.as_barrel(seg)));
        }
    }
    out
}

/// `(start, end, is the last)` of each commercial segment along the walk, in arc length.
fn commercial_spans<'w>(
    walk: &'w Walk,
    seg: &PipeSegment,
) -> impl Iterator<Item = (f64, f64, bool)> + 'w {
    let total = walk.length();
    let step = seg.laying_length_m;
    let count = if total < MIN_PIECE_M || step <= 0.0 {
        0
    } else {
        ((total / step) - 1e-9).ceil().max(1.0) as usize
    };
    (0..count).map(move |k| {
        let s0 = k as f64 * step;
        (s0, (s0 + step).min(total), k + 1 == count)
    })
}

/// A whole segment from `a` to `b`, reaching `reach.0` behind `a` and `reach.1` past `b` along
/// its own axis; `None` for a sliver.
fn straight_piece(
    a: [f64; 3],
    b: [f64; 3],
    reach: (f64, f64),
    seg: &PipeSegment,
) -> Option<LaidPiece> {
    let chord = [0, 1, 2].map(|i| b[i] - a[i]);
    let span = (chord[0] * chord[0] + chord[1] * chord[1] + chord[2] * chord[2]).sqrt();
    if span < MIN_PIECE_M {
        return None;
    }
    let direction = chord.map(|c| c / span);
    let length_m = span + reach.0 + reach.1;
    Some(LaidPiece {
        start: [0, 1, 2].map(|i| a[i] - direction[i] * reach.0),
        direction,
        length_m,
        scale_x: length_m / seg.laying_length_m,
        kind: PieceKind::Full,
    })
}

/// How far two straight barrels meeting at vertex `i` run past it so the outside of the corner
/// shows no notch: the radius times the tangent of half the turn (a quarter turn at most).
fn corner_overlap(axis: &[[f64; 3]], i: usize, radius_m: f64) -> f64 {
    let unit = |from: [f64; 3], to: [f64; 3]| {
        let d = [0, 1, 2].map(|k| to[k] - from[k]);
        let n = (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt().max(1e-12);
        d.map(|c| c / n)
    };
    let (u, v) = (unit(axis[i - 1], axis[i]), unit(axis[i], axis[i + 1]));
    let cos = (u[0] * v[0] + u[1] * v[1] + u[2] * v[2]).clamp(-1.0, 1.0);
    let tan_half = ((1.0 - cos) / (1.0 + cos).max(1e-12)).sqrt();
    radius_m * tan_half.min(1.0)
}

/// Consecutive pieces on one straight run, drawn as one stretched barrel each: the plain pipe a
/// distant link needs.
pub fn plain_runs(pieces: &[LaidPiece], seg: &PipeSegment) -> Vec<LaidPiece> {
    let mut out: Vec<LaidPiece> = Vec::new();
    for piece in pieces {
        if let Some(run) = out.last_mut() {
            let along = (0..3)
                .map(|k| run.direction[k] * piece.direction[k])
                .sum::<f64>();
            let joined = (0..3).all(|k| (run.end()[k] - piece.start[k]).abs() < 1e-6);
            if joined && along > 1.0 - 1e-9 {
                run.length_m += piece.length_m;
                *run = run.as_barrel(seg);
                continue;
            }
        }
        out.push(piece.as_barrel(seg));
    }
    out
}

/// Arc-length walk along a polyline.
struct Walk<'a> {
    points: &'a [[f64; 3]],
    cumulative: Vec<f64>,
}

impl<'a> Walk<'a> {
    fn new(points: &'a [[f64; 3]]) -> Walk<'a> {
        let mut cumulative = vec![0.0];
        for w in points.windows(2) {
            let d = (0..3)
                .map(|k| (w[1][k] - w[0][k]).powi(2))
                .sum::<f64>()
                .sqrt();
            cumulative.push(cumulative.last().copied().unwrap_or(0.0) + d);
        }
        Walk { points, cumulative }
    }

    fn length(&self) -> f64 {
        if self.points.len() < 2 {
            0.0
        } else {
            *self.cumulative.last().unwrap_or(&0.0)
        }
    }

    fn at(&self, s: f64) -> [f64; 3] {
        let i = self
            .cumulative
            .partition_point(|c| *c <= s)
            .clamp(1, self.points.len() - 1);
        let (s0, s1) = (self.cumulative[i - 1], self.cumulative[i]);
        let t = if s1 > s0 { (s - s0) / (s1 - s0) } else { 0.0 };
        let (a, b) = (self.points[i - 1], self.points[i]);
        [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t.clamp(0.0, 1.0))
    }
}

/// Plan distance from the node to where the link is drawn from: its anchor on a baked piece (the
/// outer face of a manhole wall, the mouth of a fitting's port), else the edge of the fallback
/// piece.
pub fn wall_offset(p: &Project, link: &Link, node: ElementId, anchors: &NodeAnchors) -> f64 {
    let by_name = anchors.get(&node);
    let named_after_link = by_name.and_then(|by_name| {
        by_name.iter().find_map(|(name, a)| {
            name.rsplit_once("__")
                .is_some_and(|(_, code)| code == link.code)
                .then(|| plan_distance(a))
        })
    });
    named_after_link
        .or_else(|| by_name.and_then(|by_name| port_anchor_offset(p, link, node, by_name)))
        .or_else(|| by_name.and_then(|by_name| kind_anchor_offset(link, node, by_name)))
        .unwrap_or_else(|| {
            p.node(node)
                .map(|n| fallback_wall_offset(p, n, link))
                .unwrap_or(0.4)
        })
}

/// A piece the user modelled names its pipe anchors by kind, not by pipe (F6-08). The kinds are
/// the node's, as the port frame names them: a pipe leaving the node is drawn from its outlet
/// (`salida`), one arriving into its inlet (`entrada`), and from the other kind if the piece
/// declares only one. Only where the drawing starts: the link keeps its design vertices (D46 P1),
/// so the `.redes`, the DXF and the quantities are untouched.
fn kind_anchor_offset(
    link: &Link,
    node: ElementId,
    by_name: &BTreeMap<String, [f32; 3]>,
) -> Option<f64> {
    let (first, second) = if link.from == node {
        ("salida", "entrada")
    } else {
        ("entrada", "salida")
    };
    let of_kind = |kind: &str| {
        by_name
            .iter()
            .find(|(name, _)| !name.contains("__") && name.to_lowercase().contains(kind))
            .map(|(_, a)| plan_distance(a))
    };
    of_kind(first).or_else(|| of_kind(second))
}

fn plan_distance(a: &[f32; 3]) -> f64 {
    (a[0] as f64).hypot(a[1] as f64)
}

/// A fitting baked in its ports' frame names its anchors by port, not by pipe, so equal fittings
/// share a piece (docs/familias/F17-05); the frame says which port is this link's.
fn port_anchor_offset(
    p: &Project,
    link: &Link,
    node: ElementId,
    by_name: &BTreeMap<String, [f32; 3]>,
) -> Option<f64> {
    let frame = crate::port_frame::node_port_frame(p, p.node(node)?).ok()?;
    let port = frame.ports.iter().find(|q| q.link == link.code)?;
    by_name.get(&port.name).map(plan_distance)
}

/// Without a baked piece the pipe stops at the edge of a chamber's fallback piece, and at the mouth
/// of its leg of a fitting's when it runs along one (VR-05). A valve, a cock or a hydrant has no
/// wall: the pipe runs to its centre and the piece covers the joint (RD-M10b: the cock too), as it
/// does into a fitting drawn as the «sin dato» symbol or along none of its legs, or so steeply that
/// its end would leave the leg (see [`rises_off_its_leg`]). A screen's pipe stops at the outer face
/// of its channel (VR-07): half the channel's length along it, a wall from the side; without a
/// channel (its recipe gives no length, B3 of r1), at its edge as before VR-07.
fn fallback_wall_offset(p: &Project, n: &crate::model::Node, link: &Link) -> f64 {
    use crate::family_key::Family;
    use crate::piece_inputs::{
        connected_pipes, fallback_fitting_mouth_m, pipe_direction_at, screen_channel_mouth_m,
    };
    let chamber_edge = || n.drawing_diameter_m() * 0.5 + FALLBACK_WALL_GAP_M;
    match Family::of(&n.family) {
        Some(Family::Screen) => {
            screen_channel_mouth_m(n, connected_pipes(p, n), pipe_direction_at(link, n.id))
                .unwrap_or_else(chamber_edge)
        }
        Some(Family::Fitting) => {
            let toward = pipe_direction_at(link, n.id);
            fallback_fitting_mouth_m(n, connected_pipes(p, n), toward)
                .filter(|&mouth| !rises_off_its_leg(link, n.id, mouth))
                .unwrap_or(0.0)
        }
        Some(Family::Valve | Family::Cock | Family::Hydrant) => 0.0,
        _ => chamber_edge(),
    }
}

/// Whether `link`, trimmed at the mouth `mouth_m` (plan) of its fitting's leg, would rise or fall
/// there more than its outer diameter (VR-05, ADV2-01 and ADV2-02): its end would then be off the
/// leg, which is level and at least as thick as the pipe (`parts::FITTING_BODY_OVER_PIPE`), by more
/// than its radius. A riser that leans a little in plan (0.45 m up a DN 110 bend's riser) and a
/// pipe at 100 % (0.24 m over a DN 110 union's mouth) run to the centre instead, as a riser
/// straight up does; a DN 110 at 30 % (0.07 m) still stops at the mouth.
fn rises_off_its_leg(link: &Link, node: ElementId, mouth_m: f64) -> bool {
    let path = &link.path;
    let (end, next) = if link.from == node {
        (path.first(), path.get(1))
    } else {
        (
            path.last(),
            path.len().checked_sub(2).and_then(|i| path.get(i)),
        )
    };
    let (Some(&end), Some(&next)) = (end, next) else {
        return false;
    };
    (trimmed_end(end, next, mouth_m).z - end.z).abs() > link.diametro_exterior_m()
}

/// The axis of a link as drawn (UTM, real elevations): the declared path moved from its reference
/// to the axis (D27) and trimmed at the wall of both nodes. Written into `out` so a caller can
/// reuse one buffer for every link.
pub fn drawn_axis(p: &Project, link: &Link, anchors: &NodeAnchors, out: &mut Vec<P3>) {
    let rise = match link.height_reference() {
        Some(crate::model::HeightReference::Eje) | None => 0.0,
        Some(_) => link.axis_rise_m(drawing_bore_m(p, link)),
    };
    out.clear();
    out.extend(link.path.iter().map(|q| P3::new(q.x, q.y, q.z + rise)));
    trim_ends(
        out,
        wall_offset(p, link, link.from, anchors),
        wall_offset(p, link, link.to, anchors),
    );
}

/// [`drawn_axis`] in local coordinates: the origin subtracted in `f64` (docs/15).
pub fn drawn_axis_local(p: &Project, link: &Link, anchors: &NodeAnchors) -> Vec<[f64; 3]> {
    let mut axis = Vec::with_capacity(link.path.len());
    drawn_axis(p, link, anchors, &mut axis);
    axis.iter()
        .map(|q| [q.x - p.origin.x, q.y - p.origin.y, q.z])
        .collect()
}

/// The inner vertices of a drawn axis (indices into `axis`) that a ball joint caps (VR-05): where
/// the pipe turns, in space, more than 0.5° (`routing::STRAIGHT_DEG`, the same «runs straight» as
/// `cambio_direccion`). Without it the two straight pipes leave a mitre open there. Drawing only:
/// the callers leave out the links laid with a baked segment, whose pieces draw the bend.
/// A repeated vertex counts once, as for the rule (ADV-04-02): its joint goes on the first copy.
pub fn ball_joint_vertices(axis: &[P3]) -> impl Iterator<Item = usize> + use<> {
    let leg = |from: P3, to: P3| [to.x - from.x, to.y - from.y, to.z - from.z];
    let mut distinct: Vec<usize> = Vec::with_capacity(axis.len());
    for (i, q) in axis.iter().enumerate() {
        let repeated = distinct.last().is_some_and(|&last| {
            let d = leg(axis[last], *q);
            (d[0] * d[0] + d[1] * d[1] + d[2] * d[2]).sqrt() <= SAME_POINT_M
        });
        if !repeated {
            distinct.push(i);
        }
    }
    let joints: Vec<usize> = distinct
        .windows(3)
        .filter_map(|w| {
            let [a, b, c] = [w[0], w[1], w[2]].map(|i| axis[i]);
            let turn_deg = crate::routing::angle_between(leg(a, b), leg(b, c));
            (!crate::routing::runs_straight(turn_deg)).then_some(w[1])
        })
        .collect();
    joints.into_iter()
}

/// Two vertices of an axis closer than this are one (the tolerance of the rule's repeated points).
const SAME_POINT_M: f64 = 1e-6;

/// Moves the first and last vertex of a polyline inwards by a plan distance, so the pipe is born
/// and dies at the node wall instead of crossing the node.
pub fn trim_ends(pts: &mut [P3], r0: f64, r1: f64) {
    if pts.len() < 2 {
        return;
    }
    let n = pts.len();
    pts[0] = trimmed_end(pts[0], pts[1], r0);
    pts[n - 1] = trimmed_end(pts[n - 1], pts[n - 2], r1);
}

/// `end` moved toward `next` by a plan distance `r`, never past [`MAX_TRIM_SHARE`] of the run.
fn trimmed_end(end: P3, next: P3, r: f64) -> P3 {
    let d = end.p2().dist(next.p2()).max(1e-6);
    let t = (r / d).min(MAX_TRIM_SHARE);
    P3::new(
        end.x + (next.x - end.x) * t,
        end.y + (next.y - end.y) * t,
        end.z + (next.z - end.z) * t,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An axis in UTM coordinates that leaves each inner vertex turned by the next angle: in plan
    /// (degrees to the left) or, for a `true`, up in a vertical plane.
    fn axis_turning(turns: &[(f64, bool)]) -> Vec<P3> {
        let mut at = P3::new(712_345.678, 9_876_543.21, 2_510.0);
        let (mut heading, mut slope) = (0.0f64, 0.0f64);
        let mut axis = vec![at];
        let step = |at: &mut P3, heading: f64, slope: f64| {
            let (h, s) = (heading.to_radians(), slope.to_radians());
            *at = P3::new(
                at.x + 8.0 * s.cos() * h.cos(),
                at.y + 8.0 * s.cos() * h.sin(),
                at.z + 8.0 * s.sin(),
            );
        };
        step(&mut at, heading, slope);
        axis.push(at);
        for (deg, vertical) in turns {
            if *vertical {
                slope += deg;
            } else {
                heading += deg;
            }
            step(&mut at, heading, slope);
            axis.push(at);
        }
        axis
    }

    /// CA-07: a ball joint goes on the inner vertices that turn more than 0.5° (the «runs straight»
    /// of `cambio_direccion`), in plan or in a vertical plane, and on no other: not at 0.5°, not
    /// on a straight one, never on the ends.
    #[test]
    fn a_ball_joint_caps_only_the_vertices_that_turn_more_than_straight_on() {
        let axis = axis_turning(&[
            (0.5, false),
            (0.51, false),
            (0.0, false),
            (30.0, false),
            (-0.5, true),
            (2.0, true),
            (0.49, true),
        ]);
        let joints: Vec<usize> = ball_joint_vertices(&axis).collect();
        assert_eq!(joints, vec![2, 4, 6]);
        assert_eq!(crate::routing::STRAIGHT_DEG, 0.5);
        assert_eq!(ball_joint_vertices(&axis[..2]).count(), 0);
        assert_eq!(ball_joint_vertices(&[]).count(), 0);
    }

    /// ADV-04-02: a repeated vertex is one vertex, as for `cambio_direccion`: `[a, b, b, c]` turning
    /// 45° at `b` gets one ball joint, on the first `b`, and never two spheres on one point.
    #[test]
    fn a_repeated_vertex_gets_one_ball_joint() {
        let axis = axis_turning(&[(45.0, false)]);
        let (a, b, c) = (axis[0], axis[1], axis[2]);
        assert_eq!(ball_joint_vertices(&[a, b, c]).collect::<Vec<_>>(), vec![1]);
        assert_eq!(
            ball_joint_vertices(&[a, b, b, c]).collect::<Vec<_>>(),
            vec![1]
        );
        assert_eq!(
            ball_joint_vertices(&[a, b, b, b, c]).collect::<Vec<_>>(),
            vec![1]
        );
        let straight = axis_turning(&[(0.0, false)]);
        let (d, e, f) = (straight[0], straight[1], straight[2]);
        assert_eq!(ball_joint_vertices(&[d, e, e, f]).count(), 0);
        assert_eq!(
            ball_joint_vertices(&[a, a, b, c, c]).collect::<Vec<_>>(),
            vec![2]
        );
    }

    /// F20-07e: a baked pipe keeps the smooth normals of its round barrel.
    #[test]
    fn a_segment_keeps_the_normals_it_was_baked_with() {
        let normals = [[0.0, 0.6, 0.8], [0.0, -0.6, 0.8], [0.0, 0.0, 1.0]];
        let tri = crate::biblioteca::TrianguloLeido {
            pos: [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]],
            color: None,
            normals: Some(normals),
        };
        let got: Vec<[f32; 3]> = vertices([tri].iter()).iter().map(|v| v.normal).collect();
        assert_eq!(got, normals.map(|n| n.map(|c| c as f32)));
    }

    fn segment(laying: f64, barrel_end: f64) -> PipeSegment {
        PipeSegment {
            full: Arc::new(Vec::new()),
            barrel: Arc::new(Vec::new()),
            laying_length_m: laying,
            barrel_end_m: barrel_end,
            radius_m: 0.12,
            span_m: (0.0, laying + 0.1),
        }
    }

    #[test]
    fn whole_segments_then_one_cut_barrel() {
        let seg = segment(6.0, 5.8);
        let pieces = lay_segments(&[[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]], &seg);
        assert_eq!(pieces.len(), 4, "6 + 6 + 6 + 2");
        assert!(pieces[..3].iter().all(|p| p.kind == PieceKind::Full));
        assert!(pieces[..3].iter().all(|p| (p.scale_x - 1.0).abs() < 1e-12));
        let last = pieces[3];
        assert_eq!(last.kind, PieceKind::Barrel);
        assert!((last.length_m - 2.0).abs() < 1e-9);
        assert!(
            (last.scale_x - 2.0 / 5.8).abs() < 1e-12,
            "the barrel reaches the end"
        );
        assert!((last.end()[0] - 20.0).abs() < 1e-9);
        assert!((pieces[1].start[0] - 6.0).abs() < 1e-12);
    }

    #[test]
    fn an_exact_multiple_still_ends_plain() {
        let seg = segment(6.0, 5.8);
        let pieces = lay_segments(&[[0.0, 0.0, 0.0], [12.0, 0.0, 0.0]], &seg);
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces[0].kind, PieceKind::Full);
        assert_eq!(
            pieces[1].kind,
            PieceKind::Barrel,
            "no bell at the node wall"
        );
        let short = lay_segments(&[[0.0, 0.0, 0.0], [1.0, 0.0, 0.0]], &seg);
        assert_eq!(short.len(), 1);
        assert_eq!(short[0].kind, PieceKind::Barrel);
    }

    #[test]
    fn a_sloped_piece_is_tilted_and_turned_onto_its_axis() {
        let seg = segment(6.0, 5.8);
        let axis = [[10.0, 20.0, 2500.0], [10.0, 40.0, 2499.0]];
        let pieces = lay_segments(&axis, &seg);
        let p = pieces[0];
        let end = p.place([6.0, 0.0, 0.0]);
        let want = [
            10.0,
            20.0 + 6.0 * p.pitch()[0],
            2500.0 - 6.0 * (1.0 / 20.0f64.hypot(1.0)),
        ];
        for k in 0..3 {
            assert!((end[k] - want[k]).abs() < 1e-9, "{end:?} vs {want:?}");
        }
        // The section stays square to the axis: +Z of the piece leans back as the pipe goes down.
        let up = p.place([0.0, 0.0, 1.0]);
        let along = (0..3)
            .map(|k| (up[k] - p.start[k]) * p.direction[k])
            .sum::<f64>();
        assert!(along.abs() < 1e-12);
        // +Y of the piece is horizontal, to the left of the axis (west for a pipe going north).
        let left = p.place([0.0, 1.0, 0.0]);
        assert!((left[0] - 9.0).abs() < 1e-12 && (left[2] - 2500.0).abs() < 1e-12);
    }

    #[test]
    fn straight_runs_merge_and_a_bend_splits_them() {
        let seg = segment(6.0, 5.8);
        let axis = [[0.0, 0.0, 0.0], [12.0, 0.0, 0.0], [12.0, 12.0, 0.0]];
        let pieces = lay_segments(&axis, &seg);
        assert_eq!(pieces.len(), 4);
        let runs = plain_runs(&pieces, &seg);
        assert_eq!(runs.len(), 2, "{runs:?}");
        assert!((runs[0].length_m - 12.0).abs() < 1e-9);
        assert!(runs.iter().all(|r| r.kind == PieceKind::Barrel));
        assert!((runs[0].scale_x - 12.0 / 5.8).abs() < 1e-12);
    }

    #[test]
    fn a_piece_running_past_the_camera_is_cut_where_the_view_starts() {
        let seg = segment(6.0, 5.8);
        let piece = lay_segments(&[[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]], &seg)[0];
        assert_eq!(piece.in_front(3.0, 9.0, 0.5, &seg), Some(piece));
        // Depth -1 at the start and 5 at the end: the view starts a quarter of the way along.
        let cut = piece
            .in_front(-1.0, 5.0, 0.5, &seg)
            .expect("partly in view");
        assert!((cut.start[0] - 1.5).abs() < 1e-12, "{cut:?}");
        assert!((cut.end()[0] - 6.0).abs() < 1e-12, "{cut:?}");
        assert_eq!(
            cut.kind,
            PieceKind::Barrel,
            "the bell is cut off or left whole"
        );
        let tail = piece.in_front(5.0, -1.0, 0.5, &seg).unwrap();
        assert!((tail.start[0]).abs() < 1e-12 && (tail.end()[0] - 4.5).abs() < 1e-12);
        assert_eq!(piece.in_front(-2.0, 0.2, 0.5, &seg), None);
    }

    /// Distance from a point to the nearest run of a polyline.
    fn off_path(q: [f64; 3], path: &[[f64; 3]]) -> f64 {
        path.windows(2)
            .map(|w| {
                let d = [0, 1, 2].map(|k| w[1][k] - w[0][k]);
                let len2 = d.iter().map(|c| c * c).sum::<f64>();
                let t =
                    ((0..3).map(|k| (q[k] - w[0][k]) * d[k]).sum::<f64>() / len2).clamp(0.0, 1.0);
                (0..3)
                    .map(|k| (q[k] - (w[0][k] + d[k] * t)).powi(2))
                    .sum::<f64>()
                    .sqrt()
            })
            .fold(f64::INFINITY, f64::min)
    }

    #[test]
    fn a_flexible_pipe_bends_with_its_path_in_plan_and_in_profile() {
        let seg = segment(12.0, 11.9);
        // A quarter turn in plan at 3 m, then a 0.9 m drop in profile at 5 m.
        let axis = [
            [0.0, 0.0, 0.0],
            [3.0, 0.0, 0.0],
            [3.0, 2.0, 0.0],
            [3.0, 3.0, -0.9],
            [3.0, 8.0, -0.9],
        ];
        let chords = lay_segments(&axis, &seg);
        let worst = |pieces: &[LaidPiece]| {
            pieces
                .iter()
                .flat_map(|p| {
                    (0..=10).map(move |k| {
                        let t = p.length_m * k as f64 / 10.0;
                        [0, 1, 2].map(|i| p.start[i] + p.direction[i] * t)
                    })
                })
                .map(|q| off_path(q, &axis))
                .fold(0.0, f64::max)
        };
        assert!(worst(&chords) > 1.0, "a rigid pipe cuts across the bends");
        let bent = lay_segments_along_path(&axis, &seg);
        assert_eq!(bent.len(), 4, "one barrel per run of the path: {bent:?}");
        assert!(bent.iter().all(|p| p.kind == PieceKind::Barrel));
        let corner = seg.radius_m; // tan(45°) for the quarter turn
        assert!(
            worst(&bent) <= corner + 1e-9,
            "only the overlap at a corner leaves the path: {}",
            worst(&bent)
        );
        assert!((bent[0].end()[0] - (3.0 + corner)).abs() < 1e-9);
        assert!((bent[1].start[1] + corner).abs() < 1e-9);

        let straight = [[0.0, 0.0, 0.0], [20.0, 0.0, 0.0]];
        assert_eq!(
            lay_segments_along_path(&straight, &seg),
            lay_segments(&straight, &seg),
            "a straight run is laid the same, bells and all"
        );
    }

    #[test]
    fn the_axis_stops_at_the_anchor_of_a_baked_node() {
        let p = crate::demo_cadena::cadena().unwrap();
        let l = p.link_by_code("CL-303").expect("sewer pipe");
        let mut anchors = NodeAnchors::new();
        let mut plain = Vec::new();
        drawn_axis(&p, l, &anchors, &mut plain);
        anchors.insert(
            l.from,
            BTreeMap::from([(format!("salida__{}", l.code), [0.9f32, 0.0, 0.25])]),
        );
        let mut trimmed = Vec::new();
        drawn_axis(&p, l, &anchors, &mut trimmed);
        // Trimmed from the path end, which the source puts at the node.
        let from = l.path[0].p2();
        // UTM magnitudes leave ~1e-10 m of rounding.
        assert!((trimmed[0].p2().dist(from) - 0.9).abs() < 1e-6);
        assert!(
            (plain[0].p2().dist(from) - wall_offset(&p, l, l.from, &NodeAnchors::new())).abs()
                < 1e-6
        );
        assert_eq!(trimmed.last(), plain.last(), "the other end keeps its rule");
        let share = 0.9 / l.path[0].p2().dist(l.path[1].p2());
        let on_axis =
            l.path[0].z + (l.path[1].z - l.path[0].z) * share + l.diametro_interior_m() / 2.0;
        assert!(
            (on_axis - trimmed[0].z).abs() < 1e-6,
            "on the axis, not on the invert"
        );
    }

    #[test]
    fn pipes_run_into_unbaked_fittings_but_stop_at_chamber_walls() {
        let p = crate::demo_cadena::cadena().unwrap();
        let into = |code: &str| {
            let n = p.node_by_code(code).unwrap();
            let l = p.tramos_de(n.id).next().unwrap();
            wall_offset(&p, l, n.id, &NodeAnchors::new())
        };
        assert_eq!(into("VL-101"), 0.0, "the valve covers the pipe end");
        assert!(into("PZ-302") > 0.6, "a manhole wall stops it");
    }

    #[test]
    fn a_pipe_ends_at_the_mouth_of_its_port_on_a_baked_fitting() {
        let p = crate::demo_cadena::cadena().unwrap();
        let valve = p.node_by_code("VL-102").unwrap();
        let frame = crate::port_frame::node_port_frame(&p, valve).unwrap();
        let anchors = NodeAnchors::from([(
            valve.id,
            BTreeMap::from([
                (frame.ports[0].name.clone(), [-0.13f32, 0.0, 0.075]),
                (frame.ports[1].name.clone(), [0.31f32, 0.0, 0.075]),
            ]),
        )]);
        for (port, mouth) in frame.ports.iter().zip([0.13, 0.31]) {
            let l = p.link_by_code(&port.link).unwrap();
            let offset = wall_offset(&p, l, valve.id, &anchors);
            assert!((offset - mouth).abs() < 1e-6, "{}: {offset}", port.link);
        }
    }

    #[test]
    fn a_pipe_is_drawn_from_the_anchor_of_its_kind_on_a_user_piece() {
        let p = crate::demo_cadena::cadena().unwrap();
        let l = p.link_by_code("CL-303").unwrap();
        let anchors_at = |node: ElementId, pairs: &[(&str, f32)]| {
            NodeAnchors::from([(
                node,
                pairs
                    .iter()
                    .map(|(name, x)| (name.to_string(), [*x, 0.0f32, -1.5]))
                    .collect::<BTreeMap<_, _>>(),
            )])
        };
        let anchors = |pairs: &[(&str, f32)]| anchors_at(l.from, pairs);
        // f32 anchors, rounded to the millimetre.
        let kinds = |node: ElementId, pairs: &[(&str, f32)]| {
            kind_anchor_offset(l, node, &anchors_at(node, pairs)[&node])
                .map(|d| (d * 1000.0).round() as i64)
        };
        let both = [("Entrada", 0.6), ("salida", -0.9), ("solera", 0.0)];
        assert_eq!(kinds(l.from, &both), Some(900), "leaving: the outlet");
        assert_eq!(kinds(l.to, &both), Some(600), "arriving: the inlet");
        assert_eq!(
            kinds(l.from, &[("entrada", 0.7)]),
            Some(700),
            "the only kind"
        );
        assert_eq!(kinds(l.from, &[("solera", 0.7)]), None);
        let only_inlet = anchors(&[("entrada", -0.7)]);
        assert!(
            (wall_offset(&p, l, l.from, &only_inlet) - 0.7).abs() < 1e-6,
            "drawn from the only kind declared"
        );
        let plain = wall_offset(&p, l, l.from, &NodeAnchors::new());
        let other_pipe = anchors(&[("entrada__CL-999", 3.0)]);
        assert_eq!(wall_offset(&p, l, l.from, &other_pipe), plain);
    }

    #[test]
    fn another_links_anchor_does_not_trim() {
        let p = crate::demo_cadena::cadena().unwrap();
        let l = p.link_by_code("CL-303").unwrap();
        let anchors = NodeAnchors::from([(
            l.from,
            BTreeMap::from([("salida__CL-999".to_string(), [3.0f32, 0.0, 0.0])]),
        )]);
        assert_eq!(
            wall_offset(&p, l, l.from, &anchors),
            wall_offset(&p, l, l.from, &NodeAnchors::new())
        );
    }
}
