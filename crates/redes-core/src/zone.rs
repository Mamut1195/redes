//! Zones of a delivery (F20-00e): a named group of links and nodes the plan declares, by their
//! codes or by a polygon in plan view. A zone only says which objects belong together, so that a
//! manufacturer's catalogue can be assigned to it; the app never draws one up by itself.

use serde::{Deserialize, Serialize};

use crate::geom::P2;
use crate::model::{Link, Node};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    #[serde(rename = "nombre")]
    pub name: String,
    /// Codes of links and nodes (one code space, D11).
    #[serde(rename = "codigos", default, skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<String>,
    /// Ring `[E, N]` in plan view, UTM metres like the objects.
    #[serde(rename = "poligono", default, skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<[f64; 2]>,
}

/// What a zone is checked against: an object's code and its points in plan view.
#[derive(Clone, Debug)]
pub struct Member<'a> {
    pub code: &'a str,
    pub plan: Vec<P2>,
}

impl<'a> Member<'a> {
    /// A link belongs to a polygon only if its whole path lies inside: one that crosses the edge
    /// is not split nor given to either side.
    pub fn of_link(link: &'a Link) -> Member<'a> {
        Member {
            code: &link.code,
            plan: link.path.iter().map(|q| q.p2()).collect(),
        }
    }

    pub fn of_node(node: &'a Node) -> Member<'a> {
        Member {
            code: &node.code,
            plan: vec![node.pos],
        }
    }
}

/// The smallest ring a polygon can be.
const MIN_POLYGON_VERTICES: usize = 3;

impl Zone {
    pub fn contains(&self, member: &Member) -> bool {
        if !self.codes.is_empty() {
            return self
                .codes
                .iter()
                .any(|c| c.trim().eq_ignore_ascii_case(member.code.trim()));
        }
        !member.plan.is_empty() && member.plan.iter().all(|q| self.polygon_contains(*q))
    }

    /// Where a link first crosses the edge of a polygon zone with part of its path inside, or
    /// `None`. Such a link is not in the zone (membership is the whole path, F20-00f): `validar`
    /// reports it so the delivery says what was meant.
    pub fn edge_crossing(&self, member: &Member) -> Option<P2> {
        if !self.codes.is_empty() || self.polygon.len() < MIN_POLYGON_VERTICES {
            return None;
        }
        let mut crossing = None;
        let mut some_inside = false;
        let mut some_outside = false;
        for w in member.plan.windows(2) {
            let mut cuts: Vec<f64> = vec![0.0, 1.0];
            for (t, at) in self.edge_cuts(w[0], w[1]) {
                cuts.push(t);
                crossing.get_or_insert(at);
            }
            cuts.sort_by(f64::total_cmp);
            // Every piece between two cuts lies wholly on one side: its middle says which.
            for pair in cuts.windows(2).filter(|c| c[1] - c[0] > 1e-9) {
                if self.polygon_contains(w[0].lerp(w[1], (pair[0] + pair[1]) * 0.5)) {
                    some_inside = true;
                } else {
                    some_outside = true;
                }
            }
        }
        (some_inside && some_outside).then_some(crossing).flatten()
    }

    /// Parameters along `a → b` where it meets an edge of the ring, with the point.
    fn edge_cuts(&self, a: P2, b: P2) -> Vec<(f64, P2)> {
        let ring = &self.polygon;
        let (dx, dy) = (b.x - a.x, b.y - a.y);
        let mut out = Vec::new();
        for (i, c) in ring.iter().enumerate() {
            let d = ring[(i + 1) % ring.len()];
            let (ex, ey) = (d[0] - c[0], d[1] - c[1]);
            let den = dx * ey - dy * ex;
            if den.abs() < 1e-12 {
                continue;
            }
            let t = ((c[0] - a.x) * ey - (c[1] - a.y) * ex) / den;
            let u = ((c[0] - a.x) * dy - (c[1] - a.y) * dx) / den;
            if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
                out.push((t, a.lerp(b, t)));
            }
        }
        out
    }

    /// Even-odd rule over the declared ring.
    fn polygon_contains(&self, q: P2) -> bool {
        let ring = &self.polygon;
        let mut inside = false;
        for (i, a) in ring.iter().enumerate() {
            let b = ring[(i + 1) % ring.len()];
            if (a[1] > q.y) != (b[1] > q.y) {
                let x = a[0] + (q.y - a[1]) * (b[0] - a[0]) / (b[1] - a[1]);
                if q.x < x {
                    inside = !inside;
                }
            }
        }
        inside
    }

    /// Why the zone cannot be used as declared, or `None`. Codes are checked against the project
    /// later, when its objects exist.
    pub fn defect(&self) -> Option<String> {
        if self.name.trim().is_empty() {
            return Some("una zona sin `nombre`".into());
        }
        let name = &self.name;
        match (self.codes.is_empty(), self.polygon.is_empty()) {
            (true, true) => Some(format!(
                "la zona «{name}» no declara `codigos` ni `poligono`"
            )),
            (false, false) => Some(format!(
                "la zona «{name}» declara `codigos` y `poligono`: declare uno de los dos"
            )),
            (true, false) if self.polygon.len() < MIN_POLYGON_VERTICES => Some(format!(
                "el polígono de la zona «{name}» tiene {} vértice(s); hacen falta {MIN_POLYGON_VERTICES}",
                self.polygon.len()
            )),
            (true, false) if self.polygon.iter().flatten().any(|c| !c.is_finite()) => Some(
                format!("el polígono de la zona «{name}» tiene una coordenada no finita"),
            ),
            (false, true) if self.codes.iter().any(|c| c.trim().is_empty()) => {
                Some(format!("la zona «{name}» tiene un código vacío"))
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn square() -> Zone {
        Zone {
            name: "Sector".into(),
            codes: Vec::new(),
            polygon: vec![[0.0, 0.0], [10.0, 0.0], [10.0, 10.0], [0.0, 10.0]],
        }
    }

    fn member<'a>(code: &'a str, plan: &[(f64, f64)]) -> Member<'a> {
        Member {
            code,
            plan: plan.iter().map(|(x, y)| P2::new(*x, *y)).collect(),
        }
    }

    #[test]
    fn a_polygon_holds_what_lies_wholly_inside_it() {
        let z = square();
        assert!(z.contains(&member("A", &[(1.0, 1.0), (9.0, 9.0)])));
        assert!(
            !z.contains(&member("B", &[(5.0, 5.0), (15.0, 5.0)])),
            "a link across the edge is not in the zone"
        );
        assert!(!z.contains(&member("C", &[(-1.0, 5.0)])));
    }

    #[test]
    fn only_a_link_partly_inside_crosses_the_edge() {
        let z = square();
        let across = z.edge_crossing(&member("B", &[(5.0, 5.0), (15.0, 5.0)]));
        assert_eq!(across, Some(P2::new(10.0, 5.0)));
        let through = member("T", &[(-5.0, 5.0), (15.0, 5.0)]);
        assert!(z.edge_crossing(&through).is_some(), "in and out again");
        assert!(
            z.edge_crossing(&member("A", &[(1.0, 1.0), (9.0, 9.0)]))
                .is_none()
        );
        assert!(
            z.edge_crossing(&member("C", &[(-5.0, 5.0), (-1.0, 5.0)]))
                .is_none()
        );
        let along = member("D", &[(-5.0, 0.0), (-1.0, 0.0), (-1.0, 5.0)]);
        assert!(z.edge_crossing(&along).is_none(), "outside, never in");
    }

    #[test]
    fn codes_are_compared_without_case_and_win_over_geometry() {
        let z = Zone {
            name: "Barrio".into(),
            codes: vec!["tb-01".into()],
            polygon: Vec::new(),
        };
        assert!(z.contains(&member("TB-01", &[])));
        assert!(!z.contains(&member("TB-02", &[(0.0, 0.0)])));
    }

    #[test]
    fn a_zone_declares_codes_or_a_polygon_never_both_nor_neither() {
        assert!(square().defect().is_none());
        let mut both = square();
        both.codes = vec!["TB-01".into()];
        assert!(both.defect().unwrap().contains("uno de los dos"));
        let neither = Zone {
            name: "Vacía".into(),
            codes: Vec::new(),
            polygon: Vec::new(),
        };
        assert!(neither.defect().unwrap().contains("ni `poligono`"));
        let mut line = square();
        line.polygon.truncate(2);
        assert!(line.defect().unwrap().contains("2 vértice(s)"));
    }
}
