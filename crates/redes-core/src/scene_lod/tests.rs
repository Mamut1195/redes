use super::*;

fn vertex(p: [f32; 3]) -> Vertice {
    Vertice {
        pos: p,
        normal: [0.0, 0.0, 1.0],
        color: [0.5, 0.6, 0.7],
    }
}

/// A sphere-like mesh: `rings × sectors` quads, each two triangles.
fn sphere(rings: usize, sectors: usize) -> Vec<Vertice> {
    let at = |r: usize, s: usize| -> [f32; 3] {
        let theta = r as f32 / rings as f32 * std::f32::consts::PI;
        let phi = s as f32 / sectors as f32 * std::f32::consts::TAU;
        [
            theta.sin() * phi.cos(),
            theta.sin() * phi.sin(),
            1.0 + theta.cos(),
        ]
    };
    let mut out = Vec::new();
    for r in 0..rings {
        for s in 0..sectors {
            let (a, b, c, d) = (at(r, s), at(r + 1, s), at(r + 1, s + 1), at(r, s + 1));
            out.extend([a, b, c, a, c, d].map(vertex));
        }
    }
    out
}

#[test]
fn the_level_follows_the_size_on_screen() {
    let d = SceneDetail::REFERENCE;
    assert_eq!(wanted_level(20.0, &d, None), LOD_FULL);
    assert_eq!(wanted_level(FULL_DETAIL_PX, &d, None), LOD_FULL);
    assert_eq!(wanted_level(5.0, &d, None), LOD_SIMPLE);
    assert_eq!(wanted_level(1.0, &d, None), LOD_BOX);
}

/// A coarser detail (the controller lowered it) needs a larger object for the same level.
#[test]
fn a_coarser_detail_raises_the_thresholds() {
    let reference = SceneDetail::of_level(1_000_000, 1.5);
    assert_eq!(reference.threshold_scale, 1.0);
    let coarse = SceneDetail::of_level(100_000, 4.0);
    let fine = SceneDetail::of_level(2_000_000, 1.0);
    assert_eq!(wanted_level(20.0, &reference, None), LOD_FULL);
    assert_eq!(wanted_level(20.0, &coarse, None), LOD_SIMPLE);
    assert_eq!(wanted_level(10.0, &fine, None), LOD_FULL);
    assert_eq!(wanted_level(10.0, &reference, None), LOD_SIMPLE);
}

/// Around a threshold the level holds: it rises 20 % above it and drops 20 % below.
#[test]
fn hysteresis_keeps_the_level_near_a_threshold() {
    let d = SceneDetail::REFERENCE;
    let just_above = FULL_DETAIL_PX * 1.05;
    let just_below = FULL_DETAIL_PX * 0.95;
    assert_eq!(wanted_level(just_above, &d, Some(LOD_SIMPLE)), LOD_SIMPLE);
    assert_eq!(wanted_level(just_below, &d, Some(LOD_FULL)), LOD_FULL);
    assert_eq!(
        wanted_level(FULL_DETAIL_PX * 1.25, &d, Some(LOD_SIMPLE)),
        LOD_FULL
    );
    assert_eq!(
        wanted_level(FULL_DETAIL_PX * 0.75, &d, Some(LOD_FULL)),
        LOD_SIMPLE
    );
    // A jump crosses several levels at once.
    assert_eq!(wanted_level(100.0, &d, Some(LOD_BOX)), LOD_FULL);
    assert_eq!(wanted_level(0.1, &d, Some(LOD_FULL)), LOD_BOX);
    // An object oscillating ±10 % around the threshold never changes level.
    let mut lod = wanted_level(FULL_DETAIL_PX * 1.1, &d, None);
    for i in 0..100 {
        let r = FULL_DETAIL_PX * if i % 2 == 0 { 0.9 } else { 1.1 };
        let next = wanted_level(r, &d, Some(lod));
        assert_eq!(next, lod, "frame {i}");
        lod = next;
    }
}

#[test]
fn the_pivot_weighs_four_times_and_far_things_once() {
    assert_eq!(focus_boost(0.0, 100.0), FOCUS_WEIGHT);
    assert!((focus_boost(100.0, 100.0) - 2.5).abs() < 1e-12);
    assert!(focus_boost(10_000.0, 100.0) < 1.001);
    assert!(focus_boost(10.0, 100.0) > focus_boost(50.0, 100.0));
    let f = Focus {
        point: [10.0, 0.0, 0.0],
        eye_distance: 100.0,
    };
    assert_eq!(f.boost_at([10.0, 0.0, 0.0]), FOCUS_WEIGHT);
}

fn candidate(wanted: Lod, priority: f64) -> Candidate {
    Candidate {
        wanted,
        priority,
        triangles: [12, 200, 600],
    }
}

#[test]
fn within_the_budget_every_object_gets_its_level() {
    let c = [candidate(LOD_FULL, 1.0), candidate(LOD_SIMPLE, 2.0)];
    assert_eq!(fit_to_budget(&c, 800), vec![LOD_FULL, LOD_SIMPLE]);
}

/// Over the budget the full level goes to what is looked at; the rest wait at a lower level,
/// never below the box.
#[test]
fn over_the_budget_the_focus_gets_the_detail_first() {
    let c = [
        candidate(LOD_FULL, 1.0),
        candidate(LOD_FULL, 4.0),
        candidate(LOD_FULL, 2.0),
    ];
    // Boxes 36, one full (+588) and one simple (+188) fit 812.
    assert_eq!(fit_to_budget(&c, 812), vec![LOD_BOX, LOD_FULL, LOD_SIMPLE]);
    // Not even the boxes fit: they are drawn all the same.
    assert_eq!(fit_to_budget(&c, 10), vec![LOD_BOX; 3]);
    // Equal priorities: the first object first, every time.
    let tie = [candidate(LOD_FULL, 1.0), candidate(LOD_FULL, 1.0)];
    assert_eq!(fit_to_budget(&tie, 800), vec![LOD_FULL, LOD_SIMPLE]);
}

/// The simple level of a heavy model is a third of it or less, keeps its box and colours, and is
/// the same every time.
#[test]
fn a_heavy_model_gets_a_lighter_deterministic_level() {
    let full = sphere(48, 64);
    let reduced = reduced_model(&full);
    assert!(!reduced.is_empty());
    assert_eq!(reduced.len() % 3, 0);
    assert!(
        reduced.len() * 3 <= full.len(),
        "{} of {} vertices",
        reduced.len(),
        full.len()
    );
    assert_eq!(reduced_model(&full), reduced, "deterministic");
    let extent = |m: &[Vertice], k: usize| {
        let (lo, hi) = m.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.pos[k]), hi.max(v.pos[k]))
        });
        hi - lo
    };
    for k in 0..3 {
        assert!(
            (extent(&full, k) - extent(&reduced, k)).abs() < 0.2,
            "axis {k}: {} vs {}",
            extent(&full, k),
            extent(&reduced, k)
        );
    }
    assert!(reduced.iter().all(|v| v.color == [0.5, 0.6, 0.7]));
}

#[test]
fn a_small_model_keeps_its_mesh() {
    let small = sphere(4, 6);
    assert!(small.len() / 3 <= SMALL_MODEL_TRIANGLES);
    assert_eq!(reduced_model(&small), small);
}

/// Both faces of a thin wall (opposite windings) survive; a repeated face does not.
#[test]
fn opposite_faces_survive_and_repeats_do_not() {
    let mut mesh = sphere(48, 64);
    let a = [0.0, 0.0, 10.0];
    let b = [1.0, 0.0, 10.0];
    let c = [0.0, 1.0, 10.0];
    mesh.extend([a, b, c, a, b, c, a, c, b].map(vertex));
    let reduced = reduced_model(&mesh);
    let lifted: Vec<_> = reduced
        .chunks_exact(3)
        .filter(|t| t.iter().all(|v| v.pos[2] > 5.0))
        .collect();
    assert_eq!(lifted.len(), 2, "one per winding");
}
