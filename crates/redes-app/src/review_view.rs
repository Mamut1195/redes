//! The review view (F18-22, D69): where the camera stands to review the selected object. **Foco**
//! (button or `F`) and `--seleccion` put it there; a click on the canvas only selects and leaves
//! the camera where the user had it.
//!
//! - a node (manhole, fitting, plant unit): close isometric view of its whole piece, its footprint
//!   included, with the pipes that reach it for a few metres and the ground around;
//! - a link: from behind its first end and off its axis, so the whole run goes away from the
//!   camera with both end nodes in view and the near end close enough for the tube to read as a
//!   tube, not a line.
//!
//! The distance is the smallest that keeps every point of the shot inside the canvas, measured
//! with the same projector the view draws with: it is always finite.

use redes_core::api::escena::{Camera, drawn_axis_local, pieza_con_detalle};
use redes_core::api::{self, Link};

use super::State;

const NODE_AZIMUTH_DEG: f32 = -55.0;
const NODE_ELEVATION_DEG: f32 = 30.0;
/// How far off its axis a link may be seen from, on either side: along it the far end hides
/// behind the near one, square to it a long run is a line.
const LINK_OFF_AXIS_DEG: [f64; 4] = [12.0, 24.0, 36.0, 48.0];
/// The elevations a link may be seen from, over the run's descent.
const LINK_ELEVATIONS_DEG: [f32; 3] = [20.0, 30.0, 40.0];
/// Where along the run (share of its plan length) the camera may look: the near end, or further
/// on so a long run is seen from above rather than along the ground.
const LINK_TARGET_SHARES: [f64; 3] = [0.0, 0.2, 0.4];
/// The camera keeps 2°–88° (`Camera::orbit`).
const MIN_LINK_ELEVATION_DEG: f32 = 10.0;
const MAX_LINK_ELEVATION_DEG: f32 = 70.0;
/// The eye stays this far over the highest rim near the target, so the ground does not hide it.
const EYE_CLEARANCE_M: f64 = 1.5;
/// A link drawn as a line still picks its view by a tube this thick.
const MIN_LEGIBLE_BORE_M: f64 = 0.1;
const GROUND_REACH_M: f64 = 15.0;
/// How much of an end node a link's view holds around the joint, in plan.
const END_NODE_REACH_M: f64 = 4.0;
/// The pipes shown at a node: this far beyond its plan radius, so a 1.2 m manhole and a 9 m unit
/// both show the first metres of what reaches them without the pipes shrinking the unit.
const PIPE_REACH_BEYOND_PIECE_M: f64 = 4.0;
/// Room left between the shot and each edge of the canvas, as a fraction of its side.
const CANVAS_MARGIN: f32 = 0.08;
const MIN_DISTANCE_M: f64 = 1.0;
const MAX_DISTANCE_M: f64 = 100_000.0;
/// Halvings of the distance search, on a log scale: far below a pixel at any distance.
const FIT_STEPS: usize = 48;

/// What the review view of one object frames, in the local frame (origin already subtracted).
/// Every combination of target, azimuth and elevation is a candidate view; the one that shows
/// `legible` biggest wins (without it, the closest one), the first on a tie.
pub(crate) struct ReviewShot {
    pub(crate) points: Vec<[f64; 3]>,
    /// Where the camera may look; empty: the middle of the points.
    pub(crate) targets: Vec<[f64; 3]>,
    pub(crate) azimuths_deg: Vec<f32>,
    pub(crate) elevations_deg: Vec<f32>,
    /// Pairs of points whose projected span says how readable the object is: a pipe's axis and
    /// the same point one bore higher, so the winner is the view where the tube is thickest.
    pub(crate) legible: Vec<([f64; 3], [f64; 3])>,
}

/// Puts `cam` on the best view of `shot`, at true scale and at the closest distance that keeps
/// every point inside the canvas with the eye over the ground there. `false` if no point is
/// usable.
pub(crate) fn frame(cam: &mut Camera, shot: &ReviewShot) -> bool {
    let points = usable_points(&shot.points);
    let Some((lo, hi)) = bounds(&points) else {
        return false;
    };
    let mut targets: Vec<[f64; 3]> = shot
        .targets
        .iter()
        .copied()
        .filter(|t| t.iter().all(|v| v.is_finite()))
        .collect();
    if targets.is_empty() {
        targets.push([0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5));
    }
    let mut best: Option<(f64, Camera)> = None;
    for &target in &targets {
        let ground = local_top(&points, target);
        for &azimuth in &shot.azimuths_deg {
            for &elevation in &shot.elevations_deg {
                let mut view = cam.clone();
                view.target = target;
                view.azimuth = azimuth;
                view.elevation = elevation;
                view.z_scale = 1.0;
                view.distance = fitting_distance(&view, &points, eye_over(&view, ground));
                let score = legibility(&view, &shot.legible).unwrap_or(-view.distance);
                if best.as_ref().is_none_or(|(s, _)| score > *s) {
                    best = Some((score, view));
                }
            }
        }
    }
    let Some((_, view)) = best else {
        return false;
    };
    *cam = view;
    true
}

/// The highest point of the shot within [`GROUND_REACH_M`] of `target` in plan: the rims around
/// it, which stand at the ground.
fn local_top(points: &[[f64; 3]], target: [f64; 3]) -> f64 {
    points
        .iter()
        .filter(|q| (q[0] - target[0]).hypot(q[1] - target[1]) <= GROUND_REACH_M)
        .map(|q| q[2])
        .fold(target[2], f64::max)
}

/// The shortest distance that keeps the eye [`EYE_CLEARANCE_M`] over `ground`: from lower, the
/// terrain in front of the camera hid the object.
fn eye_over(view: &Camera, ground: f64) -> f64 {
    let rise = (f64::from(view.elevation)).to_radians().sin().max(0.05);
    ((ground + EYE_CLEARANCE_M - view.target[2]) / rise).max(MIN_DISTANCE_M)
}

/// The largest projected span of the `legible` pairs, in canvas points; `None` without pairs.
fn legibility(view: &Camera, legible: &[([f64; 3], [f64; 3])]) -> Option<f64> {
    let projector = view.proyector();
    legible
        .iter()
        .filter_map(|(a, b)| {
            let (a, b) = (projector.project(*a)?, projector.project(*b)?);
            Some(f64::from((a[0] - b[0]).hypot(a[1] - b[1])))
        })
        .reduce(f64::max)
}

/// The points with a plan position; a missing height (a link without inverts) takes the mean of
/// the known ones, so the shot still frames the object where it is drawn.
fn usable_points(points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    let placed: Vec<[f64; 3]> = points
        .iter()
        .copied()
        .filter(|q| q[0].is_finite() && q[1].is_finite())
        .collect();
    let heights: Vec<f64> = placed
        .iter()
        .map(|q| q[2])
        .filter(|z| z.is_finite())
        .collect();
    let fallback = if heights.is_empty() {
        0.0
    } else {
        heights.iter().sum::<f64>() / heights.len() as f64
    };
    placed
        .into_iter()
        .map(|[x, y, z]| [x, y, if z.is_finite() { z } else { fallback }])
        .collect()
}

fn bounds(points: &[[f64; 3]]) -> Option<([f64; 3], [f64; 3])> {
    let first = *points.first()?;
    Some(points.iter().fold((first, first), |(lo, hi), q| {
        (
            [0, 1, 2].map(|k| lo[k].min(q[k])),
            [0, 1, 2].map(|k| hi[k].max(q[k])),
        )
    }))
}

/// The smallest distance, from `closest` on, at which every point projects inside the canvas,
/// less its margin.
fn fitting_distance(cam: &Camera, points: &[[f64; 3]], closest: f64) -> f64 {
    let closest = closest.clamp(MIN_DISTANCE_M, MAX_DISTANCE_M);
    let mut probe = cam.clone();
    let mut fits = |distance: f64| {
        probe.distance = distance;
        all_inside(&probe, points)
    };
    if fits(closest) {
        return closest;
    }
    let (mut near, mut far) = (closest.ln(), MAX_DISTANCE_M.ln());
    for _ in 0..FIT_STEPS {
        let mid = (near + far) * 0.5;
        if fits(mid.exp()) {
            far = mid;
        } else {
            near = mid;
        }
    }
    far.exp()
}

fn all_inside(cam: &Camera, points: &[[f64; 3]]) -> bool {
    let projector = cam.proyector();
    let [w, h] = cam.viewport;
    let (mx, my) = (w * CANVAS_MARGIN, h * CANVAS_MARGIN);
    points.iter().all(|q| {
        projector
            .project(*q)
            .is_some_and(|s| (mx..=w - mx).contains(&s[0]) && (my..=h - my).contains(&s[1]))
    })
}

/// A box in the local frame: lowest and highest corner.
pub(crate) type Box3 = ([f64; 3], [f64; 3]);

fn corners((lo, hi): Box3) -> [[f64; 3]; 8] {
    let mut out = [[0.0; 3]; 8];
    for (i, c) in out.iter_mut().enumerate() {
        *c = [0, 1, 2].map(|k| if i >> k & 1 == 0 { lo[k] } else { hi[k] });
    }
    out
}

/// The samples of `axis` within `reach` of `centre` in plan, one every quarter of the reach.
fn axis_near(axis: &[[f64; 3]], centre: [f64; 2], reach: f64) -> Vec<[f64; 3]> {
    let within = |q: &[f64; 3]| (q[0] - centre[0]).hypot(q[1] - centre[1]) <= reach;
    let step = (reach / 4.0).max(0.05);
    let mut out: Vec<[f64; 3]> = axis.iter().copied().filter(within).collect();
    for w in axis.windows(2) {
        let length = (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
        let samples = (length / step).ceil().min(10_000.0) as usize;
        out.extend(
            (1..samples)
                .map(|i| {
                    let t = i as f64 / samples as f64;
                    [0, 1, 2].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t)
                })
                .filter(within),
        );
    }
    out
}

impl State {
    /// Puts the camera on the review view of `code` and opens the ground around it (the works
    /// window, F21-09) unless the user chose what it opens. `false` if the project has no such
    /// node or link.
    pub(crate) fn frame_for_review(&mut self, code: &str) -> bool {
        self.frame_for_review_from(code, None)
    }

    /// [`State::frame_for_review`] seen from other angles (azimuth, elevation in degrees), for a
    /// capture that wants another side of the object: the distance still fits it.
    pub(crate) fn frame_for_review_from(&mut self, code: &str, angles: Option<(f32, f32)>) -> bool {
        let Some(mut shot) = self.review_shot(code) else {
            return false;
        };
        if let Some((azimuth, elevation)) = angles {
            shot.azimuths_deg = vec![azimuth];
            shot.elevations_deg = vec![elevation];
        }
        self.cam.viewport = self.viewport;
        if !frame(&mut self.cam, &shot) {
            return false;
        }
        if self.works_visible == api::escena::WorksVisible::None {
            self.works_visible = api::escena::WorksVisible::AroundSelection;
        }
        self.fitted = true;
        true
    }

    pub(crate) fn review_shot(&mut self, code: &str) -> Option<ReviewShot> {
        if self.project.node_by_code(code).is_some() {
            return self.node_shot(code);
        }
        let link = self.project.link_by_code(code)?.clone();
        Some(self.link_shot(&link))
    }

    /// The object alone, without the context the shot adds: its piece box, or its pipe's axis.
    #[cfg(test)]
    pub(crate) fn object_points(&mut self, code: &str) -> Vec<[f64; 3]> {
        if self.project.node_by_code(code).is_some() {
            return self
                .node_box(code)
                .map(corners)
                .map(Vec::from)
                .unwrap_or_default();
        }
        match self.project.link_by_code(code) {
            Some(l) => drawn_axis_local(&self.project, l, &Default::default()),
            None => Vec::new(),
        }
    }

    fn node_shot(&mut self, code: &str) -> Option<ReviewShot> {
        let piece = self.node_box(code)?;
        let (lo, hi) = piece;
        let centre = [(lo[0] + hi[0]) * 0.5, (lo[1] + hi[1]) * 0.5];
        let radius = (hi[0] - lo[0]).hypot(hi[1] - lo[1]) * 0.5;
        let reach = radius + PIPE_REACH_BEYOND_PIECE_M;
        let mut points = Vec::from(corners(piece));
        let p = &self.project;
        if let Some(n) = p.node_by_code(code) {
            for l in p.tramos_de(n.id) {
                let axis = drawn_axis_local(p, l, &Default::default());
                points.extend(axis_near(&axis, centre, reach));
            }
        }
        Some(ReviewShot {
            points,
            targets: Vec::new(),
            azimuths_deg: vec![NODE_AZIMUTH_DEG],
            elevations_deg: vec![NODE_ELEVATION_DEG],
            legible: Vec::new(),
        })
    }

    fn link_shot(&mut self, link: &Link) -> ReviewShot {
        let p = &self.project;
        let axis = drawn_axis_local(p, link, &Default::default());
        let end_code = |id| {
            p.nodes
                .iter()
                .find(|n| n.id == id && !n.deleted)
                .map(|n| n.code.clone())
        };
        let (first, last) = (end_code(link.from), end_code(link.to));
        let bore = if link.drawn_as_line() {
            0.0
        } else {
            link.diametro_exterior_m()
        };
        let mut points: Vec<[f64; 3]> = axis
            .iter()
            .flat_map(|q| [*q, [q[0], q[1], q[2] + bore]])
            .collect();
        let first_box = first
            .and_then(|c| self.node_box(&c))
            .map(|b| near_the_joint(b, axis.first()));
        let last_box = last
            .and_then(|c| self.node_box(&c))
            .map(|b| near_the_joint(b, axis.last()));
        for b in [first_box, last_box].into_iter().flatten() {
            points.extend(corners(b));
        }
        let heading = run_heading(&points_or_axis(&axis, &points));
        let near_end = first_box.map(|(lo, hi)| [0, 1, 2].map(|k| (lo[k] + hi[k]) * 0.5));
        let targets = LINK_TARGET_SHARES
            .iter()
            .filter_map(|&share| {
                if share == 0.0 {
                    near_end.or_else(|| axis.first().copied())
                } else {
                    point_along(&axis, share)
                }
            })
            .collect();
        let legible = axis
            .iter()
            .map(|q| (*q, [q[0], q[1], q[2] + bore.max(MIN_LEGIBLE_BORE_M)]))
            .collect();
        ReviewShot {
            points,
            targets,
            azimuths_deg: off_axis_azimuths(heading),
            elevations_deg: link_elevations(&axis),
            legible,
        }
    }

    /// The box of what is drawn for a node, in the local frame: its baked model as placed, else
    /// its parametric piece, from the invert (or the piece's height under the rim) up to the rim.
    pub(crate) fn node_box(&mut self, code: &str) -> Option<Box3> {
        if let Some(b) = self.baked_box(code) {
            return Some(b);
        }
        let n = self.project.node_by_code(code)?.clone();
        let (lo, hi) = pieza_con_detalle(&self.project, &n, 1).bbox();
        let (x, y) = (
            n.pos.x - self.project.origin.x,
            n.pos.y - self.project.origin.y,
        );
        let r = if lo[0] <= hi[0] {
            f64::from(lo[0].abs().max(hi[0].abs())).hypot(f64::from(lo[1].abs().max(hi[1].abs())))
        } else {
            n.drawing_diameter_m() * 0.5
        };
        let height = if lo[2] <= hi[2] {
            f64::from(hi[2] - lo[2])
        } else {
            0.0
        };
        let levels: Vec<f64> = [n.z_rim, n.z_invert]
            .into_iter()
            .filter(|z| z.is_finite())
            .collect();
        let top = levels.iter().copied().fold(f64::NAN, f64::max);
        let bottom = levels
            .iter()
            .copied()
            .fold(f64::NAN, f64::min)
            .min(top - height);
        Some(([x - r, y - r, bottom], [x + r, y + r, top]))
    }

    /// The box of the node's baked model as it is placed: turned and set on its base.
    fn baked_box(&mut self, code: &str) -> Option<Box3> {
        let n = self.project.node_by_code(code)?.clone();
        let id = n.modelo.clone()?;
        let (folder, bib) = self.bib.clone()?;
        let piece = bib.piezas.iter().find(|x| x.id == id)?.clone();
        let mesh = self.modelos.malla(&folder, &piece)?;
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in mesh.iter() {
            for k in 0..3 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        if lo[0] > hi[0] {
            return None;
        }
        let at = api::biblioteca::model_placement(&self.project, &n, &piece);
        let (sin, cos) = at.rotation_deg.to_radians().sin_cos();
        let (x, y) = (
            n.pos.x - self.project.origin.x,
            n.pos.y - self.project.origin.y,
        );
        let plan: Vec<[f64; 3]> = [
            (lo[0], lo[1]),
            (lo[0], hi[1]),
            (hi[0], lo[1]),
            (hi[0], hi[1]),
        ]
        .into_iter()
        .flat_map(|(a, b)| {
            let (a, b) = (f64::from(a), f64::from(b));
            let (e, n) = (x + a * cos - b * sin, y + a * sin + b * cos);
            [
                [e, n, at.base_m + f64::from(lo[2])],
                [e, n, at.base_m + f64::from(hi[2])],
            ]
        })
        .collect();
        bounds(&plan)
    }
}

/// The part of an end node's box within [`END_NODE_REACH_M`] of the pipe's joint, in plan: a
/// manhole whole, but only the inlet of a 60 m pond, which would push the camera so far back
/// that the pipe became a line.
fn near_the_joint((lo, hi): Box3, joint: Option<&[f64; 3]>) -> Box3 {
    let Some(j) = joint.filter(|j| j[0].is_finite() && j[1].is_finite()) else {
        return (lo, hi);
    };
    let clip = |k: usize| {
        let (a, b) = (
            lo[k].max(j[k] - END_NODE_REACH_M),
            hi[k].min(j[k] + END_NODE_REACH_M),
        );
        if a <= b { (a, b) } else { (j[k], j[k]) }
    };
    let ((x0, x1), (y0, y1)) = (clip(0), clip(1));
    ([x0, y0, lo[2]], [x1, y1, hi[2]])
}

/// The azimuths behind the first end of a run heading `heading` (degrees), off its axis by each of
/// [`LINK_OFF_AXIS_DEG`] on either side.
fn off_axis_azimuths(heading: f64) -> Vec<f32> {
    LINK_OFF_AXIS_DEG
        .iter()
        .flat_map(|off| [heading + 180.0 - off, heading + 180.0 + off])
        .map(|a| a as f32)
        .collect()
}

/// The elevations a link may be seen from: each of [`LINK_ELEVATIONS_DEG`] over the run's descent
/// from its first end to its last, so the far end of a run that drops (or climbs) stays as close
/// to the middle of the canvas as the far end of a flat one.
fn link_elevations(axis: &[[f64; 3]]) -> Vec<f32> {
    let descent = run_descent_deg(axis);
    LINK_ELEVATIONS_DEG
        .iter()
        .map(|e| (e + descent).clamp(MIN_LINK_ELEVATION_DEG, MAX_LINK_ELEVATION_DEG))
        .collect()
}

/// The point `share` of the way along the axis, by plan length.
fn point_along(axis: &[[f64; 3]], share: f64) -> Option<[f64; 3]> {
    let plan = |w: &[[f64; 3]]| (w[1][0] - w[0][0]).hypot(w[1][1] - w[0][1]);
    let total: f64 = axis.windows(2).map(plan).sum();
    let mut left = total * share;
    for w in axis.windows(2) {
        let length = plan(w);
        if left <= length && length > 1e-9 {
            let t = left / length;
            return Some([0, 1, 2].map(|k| w[0][k] + (w[1][k] - w[0][k]) * t));
        }
        left -= length;
    }
    axis.last().copied()
}

fn run_descent_deg(axis: &[[f64; 3]]) -> f32 {
    match (axis.first(), axis.last()) {
        (Some(a), Some(b)) => {
            let plan = (b[0] - a[0]).hypot(b[1] - a[1]);
            let drop = a[2] - b[2];
            if plan > 1e-9 && drop.is_finite() {
                drop.atan2(plan).to_degrees() as f32
            } else {
                0.0
            }
        }
        _ => 0.0,
    }
}

/// The run's axis when it has one, else whatever the shot holds (the end nodes).
fn points_or_axis(axis: &[[f64; 3]], points: &[[f64; 3]]) -> Vec<[f64; 3]> {
    if axis.len() >= 2 {
        axis.to_vec()
    } else {
        points.to_vec()
    }
}

/// Plan heading (degrees, counter-clockwise from east) from the first point to the last.
fn run_heading(points: &[[f64; 3]]) -> f64 {
    match (points.first(), points.last()) {
        (Some(a), Some(b)) if (b[0] - a[0]).hypot(b[1] - a[1]) > 1e-9 => {
            (b[1] - a[1]).atan2(b[0] - a[0]).to_degrees()
        }
        _ => 0.0,
    }
}

#[cfg(test)]
pub(crate) mod tests;
