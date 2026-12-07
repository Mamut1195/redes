use std::sync::Arc;

use super::*;
use crate::terrain::lod::TerrainPyramid;
use crate::terrain::{ClipRing, SurfacePoint, TinInput, VerticalDatum};

/// Every line of `t` at `interval`, from its root (a small terrain is one leaf).
fn lines_of(t: &Terrain, interval: f64) -> Vec<(i64, Vec<[f64; 2]>)> {
    t.ensure_pyramid();
    let set = ContourSet::new(t, interval).unwrap();
    let root = t.pyramid().unwrap().root().unwrap();
    let tile = set.tile(t, root).unwrap();
    tile.lines
        .iter()
        .map(|l| (l.level, tile.line_points(l).collect()))
        .collect()
}

fn grid(nx: usize, ny: usize, step: f64, z: impl Fn(f64, f64) -> f64) -> Vec<SurfacePoint> {
    (0..=ny)
        .flat_map(|j| (0..=nx).map(move |i| (i as f64 * step, j as f64 * step)))
        .map(|(x, y)| SurfacePoint::new(x, y, z(x, y)))
        .collect()
}

/// A plane rising 1 m every 10 m east: one straight line per level, where the plane says, from
/// the south edge to the north edge.
#[test]
fn a_plane_gives_one_straight_line_per_level() {
    let t = Terrain::build("plano", grid(40, 20, 5.0, |x, _| 100.0 + 0.1 * x));
    let lines = lines_of(&t, 1.0);
    let mut levels: Vec<i64> = lines.iter().map(|l| l.0).collect();
    levels.sort_unstable();
    levels.dedup();
    assert_eq!(levels, (101..=120).collect::<Vec<_>>(), "levels");
    for (level, points) in &lines {
        assert!(
            points.windows(2).all(|w| w[0] != w[1]),
            "level {level} repeats a point: a crossing on a vertex is one point"
        );
        let x = (*level as f64 - 100.0) * 10.0;
        for p in points {
            assert!((p[0] - x).abs() < 1e-5, "level {level} at {p:?}");
        }
        if *level < 120 {
            let (lo, hi) = points
                .iter()
                .fold((f64::MAX, f64::MIN), |(a, b), p| (a.min(p[1]), b.max(p[1])));
            assert!(
                lo.abs() < 1e-5 && (hi - 100.0).abs() < 1e-5,
                "{level}: {lo}..{hi}"
            );
        }
    }
    let inner: Vec<_> = lines.iter().filter(|l| l.0 < 120).collect();
    assert_eq!(inner.len(), 19, "one polyline per level: {}", lines.len());
}

/// A cone 0.5 m down per metre out, its vertices on rings between the levels: each level is one
/// closed ring at the radius the cone says, within the sag of the chords.
#[test]
fn a_cone_gives_one_closed_ring_per_level() {
    let sides = 64;
    let mut points = vec![SurfacePoint::new(0.0, 0.0, 100.0)];
    for k in 0..20 {
        let r = 1.0 + 2.0 * k as f64;
        for s in 0..sides {
            let a = std::f64::consts::TAU * s as f64 / sides as f64;
            points.push(SurfacePoint::new(r * a.cos(), r * a.sin(), 100.0 - 0.5 * r));
        }
    }
    let t = Terrain::build("cono", points);
    let lines = lines_of(&t, 1.0);
    let mut levels: Vec<i64> = lines.iter().map(|l| l.0).collect();
    levels.sort_unstable();
    assert_eq!(levels, (81..=99).collect::<Vec<_>>(), "one line per level");
    let sag = 1.0 - (std::f64::consts::PI / sides as f64).cos();
    for (level, ring) in &lines {
        let radius = 2.0 * (100.0 - *level as f64);
        assert_eq!(ring.first(), ring.last(), "level {level} closes");
        assert!(ring.len() > sides, "level {level}: {} points", ring.len());
        for p in ring {
            let r = p[0].hypot(p[1]);
            assert!(
                r <= radius + 1e-5 && r >= radius * (1.0 - sag) - 1e-5,
                "level {level}: r {r} vs {radius}"
            );
        }
    }
}

/// A V valley whose crease is a breakline: traced on the TIN that keeps it, every point of every
/// line lies on the true surface. The same points without the breakline bridge the crease and
/// the lines leave the surface.
#[test]
fn the_lines_follow_the_breaklines() {
    let surface = |x: f64| 100.0 + 0.2 * (x - 50.0).abs();
    let mut points: Vec<SurfacePoint> = (0..=8)
        .flat_map(|j| (0..=14).map(move |i| (i as f64 * 7.0, j as f64 * 7.5)))
        .map(|(x, y)| SurfacePoint::new(x, y, surface(x)))
        .collect();
    points.extend((0..=8).map(|j| SurfacePoint::new(100.0, j as f64 * 7.5, surface(100.0))));
    let crease_start = points.len() as u32;
    points.extend([0.0, 60.0].map(|y| SurfacePoint::new(50.0, y, 100.0)));
    let constraints = vec![[crease_start, crease_start + 1]];
    let off = |lines: &[(i64, Vec<[f64; 2]>)]| {
        lines
            .iter()
            .flat_map(|(level, pts)| {
                pts.iter()
                    .map(move |p| (surface(p[0]) - *level as f64).abs())
            })
            .fold(0.0, f64::max)
    };
    let kept = Terrain::triangulate(
        "valle",
        VerticalDatum::Undeclared,
        TinInput {
            points: points.clone(),
            constraints,
            ..Default::default()
        },
    )
    .unwrap();
    let traced = lines_of(&kept, 1.0);
    assert!(traced.len() >= 18, "{} lines", traced.len());
    assert!(off(&traced) < 1e-5, "on the surface: {}", off(&traced));
    let bridged = lines_of(&Terrain::build("valle", points), 1.0);
    assert!(
        off(&bridged) > 0.05,
        "without the breakline: {}",
        off(&bridged)
    );
}

/// No line inside a hole or outside the boundary: there is no surface there.
#[test]
fn the_lines_stop_at_the_boundary_and_the_holes() {
    let ring = |pts: &[(f64, f64)]| ClipRing {
        vertices: pts.iter().map(|&(x, y)| P2::new(x, y)).collect(),
        on_tin: false,
    };
    let t = Terrain::triangulate(
        "recortado",
        VerticalDatum::Undeclared,
        TinInput {
            points: grid(50, 50, 2.0, |x, y| 100.0 + 0.1 * x + 0.05 * y),
            boundary: Some(ring(&[(0.0, 0.0), (100.0, 0.0), (0.0, 100.0)])),
            holes: vec![ring(&[
                (20.0, 20.0),
                (40.0, 20.0),
                (40.0, 40.0),
                (20.0, 40.0),
            ])],
            ..Default::default()
        },
    )
    .unwrap();
    let lines = lines_of(&t, 0.5);
    let points: Vec<[f64; 2]> = lines.iter().flat_map(|l| l.1.iter().copied()).collect();
    assert!(points.len() > 100);
    for p in &points {
        let in_hole =
            p[0] > 20.0 + 1e-6 && p[0] < 40.0 - 1e-6 && p[1] > 20.0 + 1e-6 && p[1] < 40.0 - 1e-6;
        assert!(!in_hole, "in the hole: {p:?}");
        assert!(p[0] + p[1] <= 100.0 + 1e-6, "outside the boundary: {p:?}");
    }
    let around_hole = |x: f64| {
        points
            .iter()
            .any(|p| p[1] > 25.0 && p[1] < 35.0 && (p[0] - x).abs() < 15.0)
    };
    assert!(
        around_hole(10.0) && around_hole(50.0),
        "lines on both sides of the hole"
    );
}

/// Traced once and kept: a tile asked twice is the same, its parent is its children simplified,
/// another interval is another set.
#[test]
fn the_tiles_are_traced_once_and_kept() {
    let t = Terrain::build(
        "colina",
        grid(60, 60, 2.0, |x, y| {
            100.0 + 8.0 * ((x * 0.05).sin() + (y * 0.07).cos())
        }),
    );
    assert!(t.attach_pyramid(TerrainPyramid::build_with_leaf_size(&t, 512)));
    let pyramid = t.pyramid().unwrap();
    let root = pyramid.root().unwrap();
    let set = ContourSet::new(&t, 1.0).unwrap();
    assert!(set.ready(root).is_none());
    assert_eq!(set.memory_bytes(), 0);
    let first = set.tile(&t, root).unwrap();
    let again = set.tile(&t, root).unwrap();
    assert!(Arc::ptr_eq(&first, &again), "kept, not traced again");
    let leaves: Vec<u32> = (0..pyramid.nodes().len() as u32)
        .filter(|n| pyramid.nodes()[*n as usize].is_leaf())
        .collect();
    assert!(leaves.len() >= 4, "{} leaves", leaves.len());
    assert!(
        leaves.iter().all(|l| set.ready(*l).is_some()),
        "the leaves under it"
    );
    let full: usize = leaves
        .iter()
        .map(|l| set.ready(*l).unwrap().points.len())
        .sum();
    assert!(
        first.points.len() < full,
        "{} vs {full}",
        first.points.len()
    );
    let longest = |tile: &TileContours| tile.lines.iter().map(|l| l.len).max().unwrap_or(0);
    let longest_leaf = leaves
        .iter()
        .map(|l| longest(&set.ready(*l).unwrap()))
        .max()
        .unwrap();
    assert!(longest(&first) < longest_leaf, "far lines are simplified");
    assert!(set.memory_bytes() > 0);
    let full_lines = set.full_lines(&t);
    assert_eq!(
        full_lines.iter().map(|l| l.1.len()).sum::<usize>(),
        full,
        "export reads the leaves"
    );
    assert!(set.fits(&t, 1.0) && !set.fits(&t, 2.0));
    let other = Terrain::build("otra", grid(4, 4, 1.0, |x, _| x));
    other.ensure_pyramid();
    assert!(!set.fits(&other, 1.0));
    assert!(set.tile(&other, 0).is_none(), "another surface");
}

#[test]
fn douglas_peucker_keeps_the_ends_and_the_corners() {
    let line = [[0.0, 0.0], [1.0, 0.01], [2.0, 0.0], [3.0, 2.5], [4.0, 4.0]];
    assert_eq!(
        simplify(&line, 0.4),
        vec![[0.0, 0.0], [2.0, 0.0], [4.0, 4.0]]
    );
    assert_eq!(simplify(&line, 0.001), line.to_vec());
    assert_eq!(simplify(&line[..2], 10.0), line[..2].to_vec());
}

#[test]
fn index_lines_and_their_labels() {
    let s = ContourSettings {
        interval_m: 0.5,
        index_every: 5,
        ..ContourSettings::default()
    };
    assert!(s.is_index(0) && s.is_index(-5) && s.is_index(10));
    assert!(!s.is_index(3) && !s.is_index(-3));
    assert_eq!(s.label(205), "102.5");
    assert_eq!(s.label(200), "100.0");
    let whole = ContourSettings {
        interval_m: 2.0,
        ..ContourSettings::default()
    };
    assert_eq!(whole.label(55), "110");
    let odd = ContourSettings {
        interval_m: f64::NAN,
        index_every: 0,
        ..ContourSettings::default()
    }
    .sanitised();
    assert_eq!((odd.interval_m, odd.index_every), (1.0, 1));
    assert_eq!(
        ContourSettings {
            interval_m: 0.001,
            ..ContourSettings::default()
        }
        .sanitised()
        .interval_m,
        MIN_INTERVAL_M
    );
}

#[test]
fn far_tiles_show_only_the_index_lines() {
    assert!(shows_intermediate(100.0, 1000.0, 1.0));
    assert!(!shows_intermediate(5000.0, 1000.0, 1.0));
    assert!(shows_intermediate(5000.0, 1000.0, 10.0));
}

/// The GPU gets the index segments first, with the origin subtracted and the lift added.
#[test]
fn gpu_segments_put_the_index_lines_first() {
    let tile = TileContours::from_lines(
        [1000.0, 2000.0],
        vec![
            (
                3,
                vec![[1000.0, 2000.0], [1010.0, 2000.0], [1020.0, 2000.0]],
            ),
            (5, vec![[1000.0, 2010.0], [1010.0, 2010.0]]),
        ],
    );
    let s = ContourSettings::default();
    let (bytes, index, intermediate) = gpu_segments(&tile, &s, P2::new(1000.0, 2000.0), 0.25);
    assert_eq!((index, intermediate), (1, 2));
    assert_eq!(bytes.len(), 3 * SEGMENT_BYTES);
    let float = |i: usize| f32::from_le_bytes(bytes[i * 4..i * 4 + 4].try_into().unwrap());
    assert_eq!([float(0), float(1), float(2)], [0.0, 10.0, 5.25]);
    assert_eq!(float(6), 1.0);
    assert_eq!(float(7 + 2), 3.25);
    assert_eq!(float(7 + 6), 0.0);
}

/// The painter draws the lines of a slope and labels its index lines with their elevation, on
/// screen and apart from each other.
#[test]
fn the_painter_draws_and_labels_the_contours() {
    let mut p = crate::model::Project::new("ladera", "EPSG:32717");
    let t = Terrain::build(
        "ladera",
        grid(40, 40, 5.0, |x, y| 100.0 + 0.2 * x + 0.05 * y),
    );
    t.ensure_pyramid();
    p.terrain = Some(t);
    let mut cam = Camera {
        viewport: [900.0, 700.0],
        ..Camera::default()
    };
    cam.fit(&p);
    let t = p.terrain.as_ref().unwrap();
    let overlay = ContourOverlay {
        set: Arc::new(ContourSet::new(t, 1.0).unwrap()),
        settings: ContourSettings {
            shown: true,
            ..ContourSettings::default()
        },
        trace_now: true,
    };
    let o = p.origin;
    let (zr, k) = (cam.target[2], cam.z_scale);
    let to_local = move |q: P3| [q.x - o.x, q.y - o.y, (q.z - zr) * k + zr];
    let drawn = painter_lines(&overlay, t, &cam, o, &cam.proyector(), &to_local, None);
    assert!(drawn.prims.len() > 40, "{} segments", drawn.prims.len());
    assert!(!drawn.labels.is_empty(), "index lines are labelled");
    for (i, a) in drawn.labels.iter().enumerate() {
        let z: f64 = a.texto.parse().unwrap();
        assert_eq!(z % 5.0, 0.0, "an index elevation: {}", a.texto);
        assert!(a.pos[0] > 0.0 && a.pos[0] < 900.0 && a.pos[1] > 0.0 && a.pos[1] < 700.0);
        for b in &drawn.labels[i + 1..] {
            assert!(
                (a.pos[0] - b.pos[0]).abs() > LABEL_BOX_PX[0]
                    || (a.pos[1] - b.pos[1]).abs() > LABEL_BOX_PX[1],
                "labels overlap"
            );
        }
    }
}

/// The settings travel in the `.redes` only when they differ from the defaults.
#[test]
fn the_settings_are_optional_in_the_project() {
    use crate::terrain_look::TerrainLook;
    let plain = serde_json::to_string(&TerrainLook::default()).unwrap();
    assert!(!plain.contains("curvas"), "{plain}");
    let back: TerrainLook = serde_json::from_str(&plain).unwrap();
    assert_eq!(back.contours, ContourSettings::default());
    let on = TerrainLook {
        contours: ContourSettings {
            shown: true,
            interval_m: 2.0,
            ..ContourSettings::default()
        },
        ..TerrainLook::default()
    };
    let text = serde_json::to_string(&on).unwrap();
    assert!(
        text.contains("\"curvas\"") && text.contains("\"intervalo_m\":2.0"),
        "{text}"
    );
    assert_eq!(serde_json::from_str::<TerrainLook>(&text).unwrap(), on);
}
