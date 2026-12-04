//! A **synthetic** proposed surface for the chain demo (F21-07): a level platform for the water
//! treatment plant and an access road cut into the hillside up to the break chamber, each with
//! its side slopes running out to the existing ground. Deterministic, made up for the demo and
//! the captures: not a grading design and never presented as one (D4).

use crate::error::RedesError;
use crate::geom::P2;
use crate::model::{Fuente, Project};
use crate::redes_err;
use crate::terrain::{ClipRing, SurfacePoint, Terrain, TinInput};

/// Names the demo gives its two surfaces.
pub const EXISTING: &str = "existente";
pub const PROPOSED: &str = "proyectada";
/// What the proposed surface's source says it is.
pub const SOURCE: &str =
    "demo: superficie proyectada SINTÉTICA (plataforma y vía), no es un diseño";

/// The plant's platform, in UTM 17S, and the margin its slopes may take beyond it.
const PLATFORM: [f64; 4] = [756_995.0, 9_786_335.0, 757_125.0, 9_786_390.0];
/// The access road's axis from the platform's east edge to the break chamber, and its half width.
const ROAD_FROM: (f64, f64) = (757_125.0, 9_786_372.0);
const ROAD_TO: (f64, f64) = (757_390.0, 9_786_392.0);
const ROAD_HALF_WIDTH_M: f64 = 3.5;
/// Horizontal run per metre of height of the side slopes (1.5 : 1).
const SLOPE_RUN: f64 = 1.5;
/// How far around the works the surface reaches, so the slopes daylight inside it.
const MARGIN_M: f64 = 18.0;
const SPACING_M: f64 = 3.0;

/// Distance in plan from `q` to the segment `a`–`b`, and where along it (0..1) the nearest point is.
fn to_segment(q: P2, a: P2, b: P2) -> (f64, f64) {
    let (dx, dy) = (b.x - a.x, b.y - a.y);
    let t = (((q.x - a.x) * dx + (q.y - a.y) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
    let (px, py) = (a.x + dx * t, a.y + dy * t);
    (((q.x - px).powi(2) + (q.y - py).powi(2)).sqrt(), t)
}

fn to_platform(q: P2) -> f64 {
    let [x0, y0, x1, y1] = PLATFORM;
    let dx = (x0 - q.x).max(q.x - x1).max(0.0);
    let dy = (y0 - q.y).max(q.y - y1).max(0.0);
    (dx * dx + dy * dy).sqrt()
}

/// The slope from a formation level `level` at plan distance `d` towards the ground `ground`:
/// up in cut, down in fill, never past the ground.
fn sloped(level: f64, d: f64, ground: f64) -> f64 {
    let rise = d / SLOPE_RUN;
    if ground > level {
        (level + rise).min(ground)
    } else {
        (level - rise).max(ground)
    }
}

/// The plan outline of the works and their margin: the platform's rectangle and the road's band.
fn outline() -> Vec<P2> {
    let [x0, y0, x1, y1] = PLATFORM;
    let m = MARGIN_M;
    let w = ROAD_HALF_WIDTH_M + m;
    let (a, b) = (
        P2::new(ROAD_FROM.0, ROAD_FROM.1),
        P2::new(ROAD_TO.0, ROAD_TO.1),
    );
    let len = a.dist(b);
    let (ux, uy) = ((b.x - a.x) / len, (b.y - a.y) / len);
    let (nx, ny) = (-uy * w, ux * w);
    let east = x1 + m;
    // The band's sides where they meet the platform's east side, and its far corners.
    let side_at_east = |sign: f64| {
        let (sx, sy) = (a.x + sign * nx, a.y + sign * ny);
        P2::new(east, sy + (east - sx) * uy / ux)
    };
    let far = |sign: f64| P2::new(b.x + ux * m + sign * nx, b.y + uy * m + sign * ny);
    vec![
        P2::new(x0 - m, y0 - m),
        P2::new(east, y0 - m),
        side_at_east(-1.0),
        far(-1.0),
        far(1.0),
        side_at_east(1.0),
        P2::new(east, y1 + m),
        P2::new(x0 - m, y1 + m),
    ]
}

/// Whether `q` lies inside the polygon `ring` (even-odd rule).
fn inside(ring: &[P2], q: P2) -> bool {
    let mut odd = false;
    let mut j = ring.len() - 1;
    for i in 0..ring.len() {
        let (a, b) = (ring[i], ring[j]);
        if (a.y > q.y) != (b.y > q.y) && q.x < (b.x - a.x) * (q.y - a.y) / (b.y - a.y) + a.x {
            odd = !odd;
        }
        j = i;
    }
    odd
}

/// The synthetic proposed surface over `existing`: a platform at the ground's mean height over the
/// plant, rounded to the half metre, and the road graded evenly from it to the ground at the far
/// end, with their slopes.
pub fn proposed_surface(existing: &Terrain) -> Result<Terrain, RedesError> {
    let ground = |q: P2| {
        existing.z_at(q).ok_or_else(|| {
            redes_err!(
                TopoGeometry,
                "demo: ({}, {}) cae fuera del terreno de la demo",
                q.x,
                q.y
            )
        })
    };
    let [x0, y0, x1, y1] = PLATFORM;
    let corners = [
        (x0, y0),
        (x1, y0),
        (x0, y1),
        (x1, y1),
        ((x0 + x1) / 2.0, (y0 + y1) / 2.0),
    ];
    let mean = corners
        .iter()
        .map(|&(e, n)| ground(P2::new(e, n)))
        .sum::<Result<f64, RedesError>>()?
        / 5.0;
    let platform_level = (mean * 2.0).round() / 2.0;
    let (a, b) = (
        P2::new(ROAD_FROM.0, ROAD_FROM.1),
        P2::new(ROAD_TO.0, ROAD_TO.1),
    );
    let road_end_level = ground(b)?;
    let design = |q: P2| -> Result<f64, RedesError> {
        let g = ground(q)?;
        let on_platform = sloped(platform_level, to_platform(q), g);
        let (d, t) = to_segment(q, a, b);
        let road_level = platform_level + (road_end_level - platform_level) * t;
        let on_road = sloped(road_level, (d - ROAD_HALF_WIDTH_M).max(0.0), g);
        // The works that change the ground more win where platform and road meet.
        Ok(if (on_platform - g).abs() >= (on_road - g).abs() {
            on_platform
        } else {
            on_road
        })
    };

    let ring = outline();
    let mut points = ring
        .iter()
        .map(|&q| Ok(SurfacePoint::new(q.x, q.y, design(q)?)))
        .collect::<Result<Vec<SurfacePoint>, RedesError>>()?;
    let n = ring.len() as u32;
    let constraints = (0..n).map(|i| [i, (i + 1) % n]).collect();
    let (lo, hi) = ring.iter().fold(
        (P2::new(f64::MAX, f64::MAX), P2::new(f64::MIN, f64::MIN)),
        |(lo, hi), q| {
            (
                P2::new(lo.x.min(q.x), lo.y.min(q.y)),
                P2::new(hi.x.max(q.x), hi.y.max(q.y)),
            )
        },
    );
    let mut e = lo.x + SPACING_M / 2.0;
    while e < hi.x {
        let mut north = lo.y + SPACING_M / 2.0;
        while north < hi.y {
            let q = P2::new(e, north);
            if inside(&ring, q) && ring_clearance(&ring, q) > SPACING_M / 4.0 {
                points.push(SurfacePoint::new(e, north, design(q)?));
            }
            north += SPACING_M;
        }
        e += SPACING_M;
    }
    let input = TinInput {
        points,
        constraints,
        boundary: Some(ClipRing {
            vertices: ring,
            on_tin: true,
        }),
        holes: Vec::new(),
    };
    Terrain::triangulate(PROPOSED, existing.vertical_datum, input).map_err(|conflict| {
        redes_err!(
            TopoGeometry,
            "demo: la superficie sintética no se triangula: líneas que se cruzan {:?}",
            conflict.edges
        )
    })
}

/// Plan distance from `q` to the nearest side of `ring`.
fn ring_clearance(ring: &[P2], q: P2) -> f64 {
    (0..ring.len())
        .map(|i| to_segment(q, ring[i], ring[(i + 1) % ring.len()]).0)
        .fold(f64::MAX, f64::min)
}

/// Names the chain demo's terrain «existente» and adds the synthetic «proyectada» beside it; the
/// existing ground stays the reference (F21-07).
pub fn add_proposed_surface(p: &mut Project) -> Result<(), RedesError> {
    let Some(existing) = p.terrain.as_mut() else {
        return Ok(());
    };
    existing.name = EXISTING.into();
    let proposed = proposed_surface(existing)?;
    for f in p.fuentes.iter_mut().filter(|f| f.formato == "topografia") {
        f.superficie = Some(EXISTING.into());
    }
    p.fuentes.push(Fuente {
        app: SOURCE.into(),
        archivo: "demo_surface.rs".into(),
        formato: "topografia".into(),
        importado_en: "2026-12-03".into(),
        superficie: Some(PROPOSED.into()),
        ..Default::default()
    });
    p.put_surface(proposed);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chain_with_both() -> Project {
        let mut p = crate::demo_cadena::cadena().unwrap();
        add_proposed_surface(&mut p).unwrap();
        p
    }

    #[test]
    fn the_chain_gets_a_proposed_surface_beside_the_existing_reference() {
        let p = chain_with_both();
        assert_eq!(p.surface_names(), [EXISTING, PROPOSED]);
        assert_eq!(p.reference_surface_name(), Some(EXISTING));
        let proposed = p.surface(PROPOSED).unwrap();
        assert!(proposed.tris.len() > 1000, "{}", proposed.tris.len());
        assert!(proposed.survey.is_none());
    }

    /// The platform is level and differs from the ground; far from the works there is no surface.
    #[test]
    fn the_platform_is_level_and_the_surface_ends_around_the_works() {
        let p = chain_with_both();
        let proposed = p.surface(PROPOSED).unwrap();
        let existing = p.terrain.as_ref().unwrap();
        let [x0, y0, x1, y1] = PLATFORM;
        let a = proposed.z_at(P2::new(x0 + 5.0, y0 + 5.0)).unwrap();
        let b = proposed.z_at(P2::new(x1 - 5.0, y1 - 5.0)).unwrap();
        assert!((a - b).abs() < 1e-6, "{a} {b}");
        assert!(((a * 2.0).round() - a * 2.0).abs() < 1e-9, "{a}");
        let g = existing.z_at(P2::new(x0 + 5.0, y0 + 5.0)).unwrap();
        assert!((a - g).abs() > 0.1, "platform {a} ground {g}");
        assert_eq!(proposed.z_at(P2::new(756_500.0, 9_786_000.0)), None);
    }

    /// The road is graded evenly from the platform to the ground at its far end.
    #[test]
    fn the_road_reaches_the_ground_at_its_far_end() {
        let p = chain_with_both();
        let proposed = p.surface(PROPOSED).unwrap();
        let existing = p.terrain.as_ref().unwrap();
        let end = P2::new(ROAD_TO.0 - 1.0, ROAD_TO.1);
        let (d, e) = (proposed.z_at(end).unwrap(), existing.z_at(end).unwrap());
        assert!((d - e).abs() < 0.5, "road {d} ground {e}");
    }

    #[test]
    fn it_is_the_same_every_time() {
        let existing = crate::demo_cadena::cadena().unwrap().terrain.unwrap();
        let (a, b) = (
            proposed_surface(&existing).unwrap(),
            proposed_surface(&existing).unwrap(),
        );
        assert_eq!(a.points, b.points);
        assert_eq!(a.tris, b.tris);
    }
}
