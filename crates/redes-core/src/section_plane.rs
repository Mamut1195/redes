//! The vertical section of the inspection modes (F10-02, F18-04): a vertical plane in the local
//! frame, through a point in plan and with a chosen orientation, that removes one side of the
//! scene.
//!
//! The plane is vertical, so the vertical exaggeration (which only scales the local `z`) never
//! moves it: a section with ×1 and with ×5 cuts the same pieces at the same plan positions (D66).

/// A run shorter than this in plan has no direction to cut along.
const MIN_RUN_M: f64 = 1e-6;
/// A point this close to the plane is on it, and stays: the sine and cosine of a trace leave
/// rounding of ~1e-16 per metre from the plane's point.
const ON_PLANE_M: f64 = 1e-9;

/// A vertical section plane in the local frame (metres from the project origin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SectionPlane {
    /// A point of the plane's trace in plan.
    pub point: [f64; 2],
    /// Direction of the trace in plan, degrees counterclockwise from local east, in (-180, 180].
    pub trace_deg: f64,
}

impl SectionPlane {
    /// The plane through `point` with its trace at `trace_deg`.
    pub fn new(point: [f64; 2], trace_deg: f64) -> SectionPlane {
        SectionPlane {
            point,
            trace_deg: normalized_deg(trace_deg),
        }
    }

    /// The plane across local east through `point`: trace south to north, the east side removed,
    /// as the section of F10-02 was.
    pub fn across_east(point: [f64; 2]) -> SectionPlane {
        SectionPlane::new(point, 90.0)
    }

    /// The plane along a run from `a` to `b` in plan (the axis of a link), through its middle;
    /// `None` when the run has no length in plan.
    pub fn along(a: [f64; 2], b: [f64; 2]) -> Option<SectionPlane> {
        let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
        if dx.hypot(dy) < MIN_RUN_M {
            return None;
        }
        Some(SectionPlane::new(
            [(a[0] + b[0]) * 0.5, (a[1] + b[1]) * 0.5],
            dy.atan2(dx).to_degrees(),
        ))
    }

    /// Unit normal in plan, toward the side the section removes: the trace turned clockwise.
    pub fn normal(&self) -> [f64; 2] {
        let (sin, cos) = self.trace_deg.to_radians().sin_cos();
        [sin, -cos]
    }

    /// Distance in plan from the plane to `p`, positive on the removed side.
    pub fn signed_distance(&self, p: [f64; 3]) -> f64 {
        let n = self.normal();
        (p[0] - self.point[0]) * n[0] + (p[1] - self.point[1]) * n[1]
    }

    /// Whether `p` stays drawn: on the plane or on the kept side.
    pub fn keeps(&self, p: [f64; 3]) -> bool {
        self.signed_distance(p) <= ON_PLANE_M
    }

    /// The same plane moved `d` metres along its normal (Shift + wheel).
    pub fn shifted(&self, d: f64) -> SectionPlane {
        let n = self.normal();
        SectionPlane::new(
            [self.point[0] + n[0] * d, self.point[1] + n[1] * d],
            self.trace_deg,
        )
    }

    /// The same plane turned `deg` counterclockwise about its point.
    pub fn turned(&self, deg: f64) -> SectionPlane {
        SectionPlane::new(self.point, self.trace_deg + deg)
    }

    /// The same plane with its removed side toward `eye` (plan, local), so the camera there looks
    /// at the cut face and not at the back of what is left.
    pub fn facing(&self, eye: [f64; 2]) -> SectionPlane {
        if self.signed_distance([eye[0], eye[1], 0.0]) < 0.0 {
            self.turned(180.0)
        } else {
            *self
        }
    }

    /// The camera azimuth (degrees, as [`crate::screen::Camera::azimuth`]) that looks straight at
    /// the cut face, from the removed side.
    pub fn facing_azimuth_deg(&self) -> f64 {
        normalized_deg(self.trace_deg - 90.0)
    }

    /// The pieces of a triangle that stay drawn and, if the plane crosses it, the cut edge.
    pub(crate) fn cut_triangle(&self, tri: [[f64; 3]; 3]) -> Cut {
        let d = tri.map(|p| self.signed_distance(p));
        let kept = d.iter().filter(|&&di| di <= ON_PLANE_M).count();
        if kept == 0 {
            return (TrianglePieces::none(), None);
        }
        if kept == 3 {
            return (TrianglePieces::one(tri), None);
        }
        let mut polygon = [[0.0f64; 3]; 4];
        let mut sides = 0usize;
        let mut edge: Option<([f64; 3], [f64; 3])> = None;
        for i in 0..3 {
            let j = (i + 1) % 3;
            let (a, b) = (tri[i], tri[j]);
            let (a_kept, b_kept) = (d[i] <= ON_PLANE_M, d[j] <= ON_PLANE_M);
            if a_kept {
                polygon[sides] = a;
                sides += 1;
            }
            if a_kept != b_kept {
                let t = (d[i] / (d[i] - d[j])).clamp(0.0, 1.0);
                let p = [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t);
                polygon[sides] = p;
                sides += 1;
                edge = Some(edge.map_or((p, p), |(first, _)| (first, p)));
            }
        }
        // One or two corners kept leave a polygon of three or four sides.
        let mut pieces = TrianglePieces::none();
        if sides >= 3 {
            pieces.tris[0] = [polygon[0], polygon[1], polygon[2]];
            pieces.n = 1;
            if sides == 4 {
                pieces.tris[1] = [polygon[0], polygon[2], polygon[3]];
                pieces.n = 2;
            }
        }
        (pieces, edge)
    }
}

/// An angle in degrees brought to (-180, 180].
fn normalized_deg(deg: f64) -> f64 {
    let r = deg.rem_euclid(360.0);
    if r > 180.0 { r - 360.0 } else { r }
}

/// What is left of a triangle once cut (none, one or two triangles), on the stack (F14-04).
#[derive(Clone, Copy, Debug)]
pub(crate) struct TrianglePieces {
    tris: [[[f64; 3]; 3]; 2],
    n: usize,
}

impl TrianglePieces {
    pub(crate) fn none() -> TrianglePieces {
        TrianglePieces {
            tris: [[[0.0; 3]; 3]; 2],
            n: 0,
        }
    }

    pub(crate) fn one(t: [[f64; 3]; 3]) -> TrianglePieces {
        TrianglePieces {
            tris: [t, [[0.0; 3]; 3]],
            n: 1,
        }
    }

    pub(crate) fn iter(&self) -> std::slice::Iter<'_, [[f64; 3]; 3]> {
        self.tris[..self.n].iter()
    }

    #[cfg(test)]
    pub(crate) fn len(&self) -> usize {
        self.n
    }

    #[cfg(test)]
    pub(crate) fn is_empty(&self) -> bool {
        self.n == 0
    }
}

/// The pieces of a cut triangle and, if the plane crosses it, the cut edge.
pub(crate) type Cut = (TrianglePieces, Option<([f64; 3], [f64; 3])>);

/// The pieces of `tri` an optional section leaves: all of it without one.
pub(crate) fn cut_or_whole(section: Option<&SectionPlane>, tri: [[f64; 3]; 3]) -> Cut {
    match section {
        Some(s) => s.cut_triangle(tri),
        None => (TrianglePieces::one(tri), None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn close(a: f64, b: f64) -> bool {
        (a - b).abs() < 1e-9
    }

    #[test]
    fn across_east_removes_the_east_side_like_the_old_cut() {
        let s = SectionPlane::across_east([1.0, 7.0]);
        assert_eq!(s.normal().map(|v| (v * 1e9).round() / 1e9), [1.0, 0.0]);
        assert!(s.keeps([0.5, -40.0, 3.0]));
        assert!(s.keeps([1.0, 0.0, 0.0]), "a point on the plane stays");
        assert!(!s.keeps([1.5, 0.0, 0.0]));
    }

    #[test]
    fn a_triangle_across_the_plane_splits_in_two_with_the_edge_on_the_plane() {
        let s = SectionPlane::across_east([1.0, 0.0]);
        let tri = [[0.0, 0.0, 0.0], [4.0, 0.0, 0.0], [0.0, 2.0, 4.0]];
        let (pieces, edge) = s.cut_triangle(tri);
        assert_eq!(pieces.len(), 2);
        for v in pieces.iter().flatten() {
            assert!(
                s.signed_distance(*v) <= 1e-9,
                "nothing left past the plane: {v:?}"
            );
        }
        let (a, b) = edge.unwrap();
        assert!(close(s.signed_distance(a), 0.0) && close(s.signed_distance(b), 0.0));
        // The edge runs from (1, 0, 0) on the bottom side to (1, 1.5, 3) on the slanted one: a
        // quarter and three quarters along them, not halfway.
        let mut ends = [a, b];
        ends.sort_by(|p, q| p[1].total_cmp(&q[1]));
        assert!(close(ends[0][1], 0.0) && close(ends[0][2], 0.0), "{ends:?}");
        assert!(close(ends[1][1], 1.5) && close(ends[1][2], 3.0), "{ends:?}");
    }

    #[test]
    fn one_corner_kept_leaves_one_triangle() {
        let s = SectionPlane::across_east([1.0, 0.0]);
        let (pieces, edge) = s.cut_triangle([[0.0, 0.0, 0.0], [2.0, 0.0, 0.0], [2.0, 2.0, 0.0]]);
        assert_eq!(pieces.len(), 1);
        assert!(edge.is_some());
    }

    #[test]
    fn what_lies_wholly_past_the_plane_goes_and_what_lies_before_stays_whole() {
        let s = SectionPlane::across_east([1.0, 0.0]);
        let past = [[2.0, 0.0, 0.0], [3.0, 0.0, 0.0], [2.0, 1.0, 0.0]];
        let (pieces, edge) = s.cut_triangle(past);
        assert!(pieces.is_empty() && edge.is_none());
        let before = [[0.0, 0.0, 0.0], [0.5, 0.0, 0.0], [0.0, 1.0, 0.0]];
        let (pieces, edge) = s.cut_triangle(before);
        assert_eq!(pieces.len(), 1);
        assert!(edge.is_none());
        assert_eq!(pieces.iter().next().copied(), Some(before));
    }

    /// Along a run the trace follows it and the plane holds both of its ends (F18-04).
    #[test]
    fn along_a_run_the_plane_holds_its_axis() {
        let (a, b) = ([10.0, 20.0], [40.0, 60.0]);
        let s = SectionPlane::along(a, b).unwrap();
        assert!(close(s.trace_deg, 40f64.atan2(30.0).to_degrees()));
        assert!(close(s.signed_distance([a[0], a[1], 5.0]), 0.0));
        assert!(close(s.signed_distance([b[0], b[1], -5.0]), 0.0));
        assert_eq!(s.point, [25.0, 40.0]);
        // The normal is perpendicular to the run and of unit length.
        let n = s.normal();
        assert!(close(n[0] * 30.0 + n[1] * 40.0, 0.0));
        assert!(close(n[0].hypot(n[1]), 1.0));
        // A point beside the run on the clockwise side is removed, on the other side kept.
        assert!(!s.keeps([25.0 + 0.8, 40.0 - 0.6, 0.0]));
        assert!(s.keeps([25.0 - 0.8, 40.0 + 0.6, 0.0]));
        assert!(
            SectionPlane::along(a, a).is_none(),
            "a run without length has no direction"
        );
    }

    #[test]
    fn a_chosen_orientation_turns_the_plane_about_its_point() {
        let s = SectionPlane::across_east([0.0, 0.0]).turned(-90.0);
        assert!(close(s.trace_deg, 0.0), "trace east-west");
        assert!(close(s.normal()[0], 0.0) && close(s.normal()[1], -1.0));
        assert!(s.keeps([3.0, 1.0, 0.0]), "the north side stays");
        assert!(!s.keeps([3.0, -1.0, 0.0]), "the south side goes");
        assert!(
            close(s.turned(270.0).trace_deg, -90.0),
            "angles stay in (-180, 180]"
        );
        assert!(close(SectionPlane::new([0.0, 0.0], 540.0).trace_deg, 180.0));
    }

    #[test]
    fn shifting_moves_the_plane_along_its_normal() {
        let s = SectionPlane::new([0.0, 0.0], 30.0);
        let moved = s.shifted(2.5);
        assert!(close(moved.trace_deg, 30.0));
        assert!(close(
            s.signed_distance([moved.point[0], moved.point[1], 0.0]),
            2.5
        ));
        let east = SectionPlane::across_east([4.0, 1.0]).shifted(0.15);
        assert!(close(east.point[0], 4.15) && close(east.point[1], 1.0));
    }

    #[test]
    fn facing_puts_the_removed_side_toward_the_eye() {
        let s = SectionPlane::across_east([0.0, 0.0]);
        let west_eye = [-50.0, 3.0];
        let f = s.facing(west_eye);
        assert!(f.signed_distance([west_eye[0], west_eye[1], 0.0]) > 0.0);
        assert!(close(f.trace_deg, -90.0));
        assert_eq!(
            s.facing([50.0, 0.0]),
            s,
            "already facing an eye to the east"
        );
    }

    /// A camera at the facing azimuth sits on the removed side, straight across the trace.
    #[test]
    fn the_facing_azimuth_looks_straight_at_the_cut_face() {
        for trace in [0.0, 37.0, 90.0, 180.0, -120.0] {
            let s = SectionPlane::new([5.0, -2.0], trace);
            let az = s.facing_azimuth_deg().to_radians();
            let n = s.normal();
            assert!(
                close(az.cos(), n[0]) && close(az.sin(), n[1]),
                "trace {trace}"
            );
        }
    }

    /// The plane is vertical: scaling `z` (the vertical exaggeration) never changes which side a
    /// point is on, and the cut edge of an exaggerated triangle is the exaggerated cut edge.
    #[test]
    fn the_vertical_exaggeration_does_not_move_the_cut() {
        let s = SectionPlane::new([1.0, 1.0], 63.0);
        let tri = [[0.0, 0.0, 2500.0], [3.0, 0.5, 2501.0], [0.5, 3.0, 2499.0]];
        let zr = 2500.0;
        let exaggerate = |k: f64| tri.map(|p| [p[0], p[1], (p[2] - zr) * k + zr]);
        let (_, e1) = s.cut_triangle(exaggerate(1.0));
        let (_, e5) = s.cut_triangle(exaggerate(5.0));
        let ((a1, b1), (a5, b5)) = (e1.unwrap(), e5.unwrap());
        for (p1, p5) in [(a1, a5), (b1, b5)] {
            assert!(
                close(p1[0], p5[0]) && close(p1[1], p5[1]),
                "same plan position"
            );
            assert!(close((p1[2] - zr) * 5.0 + zr, p5[2]), "z only exaggerated");
        }
    }
}
