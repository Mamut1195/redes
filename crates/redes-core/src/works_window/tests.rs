use std::collections::HashMap;

use super::*;
use crate::model::{Node, Project};
use crate::view::{Camera, Layers, Opciones, build_opts};
use crate::works_footprints::{footprints, parametric_extent};

fn demo() -> Project {
    crate::demo::project().unwrap()
}

/// A node with a piece and two pipes that reach it.
fn junction(p: &Project) -> &Node {
    p.nodes
        .iter()
        .filter(|n| !n.deleted && parametric_extent(p, n).is_some())
        .find(|n| {
            p.links
                .iter()
                .filter(|l| !l.deleted && (l.from == n.id || l.to == n.id))
                .count()
                >= 2
        })
        .expect("the demo has a junction")
}

fn local(p: &Project, n: &Node) -> [f64; 2] {
    [n.pos.x - p.origin.x, n.pos.y - p.origin.y]
}

#[test]
fn a_node_footprint_is_its_piece_grown_by_the_margin() {
    let p = demo();
    let n = junction(&p);
    let shown = Layers::default();
    let fps = footprints(
        &p,
        shown,
        WorksVisible::AroundSelection,
        Some(&n.code),
        1.5,
        &HashMap::new(),
    );
    let extent = parametric_extent(&p, n).unwrap();
    let f = fps[0];
    let at = local(&p, n);
    let mid = [
        (extent.lo[0] + extent.hi[0]) * 0.5,
        (extent.lo[1] + extent.hi[1]) * 0.5,
    ];
    assert!((f.centre[0] - (at[0] + mid[0])).abs() < 1e-9);
    assert!((f.centre[1] - (at[1] + mid[1])).abs() < 1e-9);
    assert!((f.half_length - ((extent.hi[0] - extent.lo[0]) * 0.5 + 1.5)).abs() < 1e-9);
    assert!((f.half_width - ((extent.hi[1] - extent.lo[1]) * 0.5 + 1.5)).abs() < 1e-9);
    assert!(f.contains([at[0] + extent.hi[0] + 1.4, at[1] + mid[1]]));
    assert!(!f.contains([at[0] + extent.hi[0] + 1.6, at[1] + mid[1]]));
    let layers_off = Layers {
        agua: false,
        alcantarillado: false,
        comunes: false,
        ..Layers::default()
    };
    let hidden = footprints(
        &p,
        layers_off,
        WorksVisible::AroundSelection,
        Some(&n.code),
        1.5,
        &HashMap::new(),
    );
    assert!(hidden.is_empty(), "nothing of a layer that is off");
}

#[test]
fn a_baked_piece_gives_its_box_turned_with_it() {
    let p = demo();
    let n = junction(&p);
    let extents = HashMap::from([(
        n.id,
        PieceExtent {
            lo: [0.0, 0.0],
            hi: [4.0, 2.0],
            rotation_deg: 90.0,
        },
    )]);
    let fps = footprints(
        &p,
        Layers::default(),
        WorksVisible::AroundSelection,
        Some(&n.code),
        0.5,
        &extents,
    );
    let f = fps[0];
    let at = local(&p, n);
    // The box's middle (2, 1) turned a quarter: (-1, 2) from the node; its long side runs north.
    assert!((f.centre[0] - (at[0] - 1.0)).abs() < 1e-9);
    assert!((f.centre[1] - (at[1] + 2.0)).abs() < 1e-9);
    assert!(f.contains([at[0] - 1.0, at[1] + 2.0 + 2.4]));
    assert!(!f.contains([at[0] - 1.0, at[1] + 2.0 + 2.6]));
    assert!(f.contains([at[0] - 1.0 + 1.4, at[1] + 2.0]));
    assert!(!f.contains([at[0] - 1.0 + 1.6, at[1] + 2.0]));
}

#[test]
fn a_trench_follows_the_pipe_as_wide_as_it_plus_the_margin() {
    let p = demo();
    let l = p
        .links
        .iter()
        .find(|l| !l.deleted && !l.drawn_as_line() && l.path.len() >= 2)
        .unwrap();
    let fps = footprints(
        &p,
        Layers::default(),
        WorksVisible::AroundSelection,
        Some(&l.code),
        0.8,
        &HashMap::new(),
    );
    let half = l.diametro_exterior_m() * 0.5 + 0.8;
    for w in l.path.windows(2) {
        let a = [w[0].x - p.origin.x, w[0].y - p.origin.y];
        let b = [w[1].x - p.origin.x, w[1].y - p.origin.y];
        let len = (b[0] - a[0]).hypot(b[1] - a[1]);
        let (ux, uy) = ((b[0] - a[0]) / len, (b[1] - a[1]) / len);
        for t in [0.1, 0.5, 0.9] {
            let m = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let side = |d: f64| [m[0] - uy * d, m[1] + ux * d];
            assert!(fps.iter().any(|f| f.contains(side(half - 0.01))));
            assert!(fps.iter().any(|f| f.contains(side(-(half - 0.01)))));
            assert!(
                !fps.iter().any(|f| f.contains(side(half + 0.01))),
                "too wide"
            );
        }
    }
}

#[test]
fn the_scope_says_which_works() {
    let p = demo();
    let none = |scope, sel| footprints(&p, Layers::default(), scope, sel, 1.0, &HashMap::new());
    assert!(none(WorksVisible::None, None).is_empty());
    assert!(none(WorksVisible::AroundSelection, None).is_empty());
    assert!(none(WorksVisible::AroundSelection, Some("NO-EXISTE")).is_empty());
    let n = junction(&p);
    let around = none(WorksVisible::AroundSelection, Some(&n.code));
    let pipes: usize = p
        .links
        .iter()
        .filter(|l| !l.deleted && (l.from == n.id || l.to == n.id))
        .map(|l| l.path.len() - 1)
        .sum();
    assert_eq!(around.len(), 1 + pipes, "the node and its pipes");
    let all = none(WorksVisible::All, None);
    assert!(all.len() > around.len());
    assert_eq!(
        WorksVisible::from_name("todas"),
        Some(WorksVisible::All),
        "names"
    );
    assert_eq!(
        WorksVisible::from_name("selección"),
        Some(WorksVisible::AroundSelection)
    );
    assert_eq!(WorksVisible::from_name("x"), None);
}

#[test]
fn the_mask_agrees_with_the_footprints() {
    let p = demo();
    let fps = footprints(
        &p,
        Layers::default(),
        WorksVisible::All,
        None,
        1.0,
        &HashMap::new(),
    );
    let mask = WorksMask::build(&fps, 4096).unwrap();
    let cell = mask.cell_m;
    let mut inside = 0;
    let mut checked = 0;
    for j in 0..400 {
        for i in 0..400 {
            let q = [
                mask.min[0] + (f64::from(mask.width) * cell) * (f64::from(i) + 0.37) / 400.0,
                mask.min[1] + (f64::from(mask.height) * cell) * (f64::from(j) + 0.61) / 400.0,
            ];
            // Within a cell of an edge the answer may go either way.
            let near_edge = fps.iter().any(|f| {
                let grown = Footprint {
                    half_length: f.half_length + cell * 1.5,
                    half_width: f.half_width + cell * 1.5,
                    ..*f
                };
                let shrunk = Footprint {
                    half_length: f.half_length - cell * 1.5,
                    half_width: f.half_width - cell * 1.5,
                    ..*f
                };
                grown.contains(q) && !shrunk.contains(q)
            });
            if near_edge {
                continue;
            }
            let expected = fps.iter().any(|f| f.contains(q));
            assert_eq!(mask.contains(q), expected, "at {q:?}");
            checked += 1;
            inside += usize::from(expected);
        }
    }
    assert!(inside > 100 && checked > inside, "{inside} of {checked}");
}

#[test]
fn the_mask_keeps_its_side_and_is_empty_without_works() {
    assert_eq!(WorksMask::build(&[], 4096), None);
    let huge = Footprint {
        centre: [0.0, 0.0],
        axis: [1.0, 0.0],
        half_length: 5_000.0,
        half_width: 10.0,
    };
    let mask = WorksMask::build(&[huge], 64).unwrap();
    assert!(mask.width <= 64 && mask.height <= 64);
    assert!(mask.contains([0.0, 0.0]));
    assert!(mask.contains([4_800.0, 0.0]));
    assert!(!mask.contains([0.0, 400.0]));
    let small = WorksMask::build(
        &[Footprint {
            half_length: 2.0,
            ..huge
        }],
        4096,
    )
    .unwrap();
    assert!((small.cell_m - TARGET_CELL_M).abs() < 1e-12);
    assert!(small.contains([1.9, 9.9]) && !small.contains([2.3, 0.0]));
}

fn camera_over(p: &Project) -> Camera {
    let mut cam = Camera {
        viewport: [900.0, 700.0],
        ..Camera::default()
    };
    cam.fit(p);
    cam
}

fn terrain_only() -> Layers {
    Layers {
        terreno: true,
        alcantarillado: false,
        comunes: false,
        agua: false,
        nodos: false,
        edificios: false,
        filter: Default::default(),
    }
}

/// F21-09d: a terrain triangle crossed by a trench is cut along the trench, not dropped whole.
/// The pieces cover the triangle once; those inside lie in a footprint, the rest outside all.
#[test]
fn the_painter_cuts_a_triangle_along_the_trench() {
    let trench = Footprint {
        centre: [15.0, 10.0],
        axis: [0.6, 0.8],
        half_length: 40.0,
        half_width: 1.2,
    };
    let chamber = Footprint {
        centre: [20.0, 4.0],
        axis: [1.0, 0.0],
        half_length: 2.0,
        half_width: 2.0,
    };
    let mask = WorksMask::build(&[trench, chamber], 4096).unwrap();
    let tri = [[0.0, 0.0, 100.0], [30.0, 0.0, 103.0], [10.0, 25.0, 98.0]];
    let split = mask.split_polygon(&tri);
    let area = |pieces: &[Vec<[f64; 3]>]| pieces.iter().map(|p| plan_area(p)).sum::<f64>();
    let whole = plan_area(&tri);
    assert!(
        (area(&split.outside) + area(&split.inside) - whole).abs() < 1e-6 * whole,
        "the pieces cover it once"
    );
    assert!(area(&split.inside) > 10.0 && area(&split.outside) > 0.8 * whole);
    let centroid = |p: &Vec<[f64; 3]>| {
        let n = p.len() as f64;
        [
            p.iter().map(|q| q[0]).sum::<f64>() / n,
            p.iter().map(|q| q[1]).sum::<f64>() / n,
        ]
    };
    for piece in &split.inside {
        let c = centroid(piece);
        assert!(trench.contains(c) || chamber.contains(c), "inside: {c:?}");
    }
    for piece in &split.outside {
        let c = centroid(piece);
        assert!(
            !trench.contains(c) && !chamber.contains(c),
            "outside: {c:?}"
        );
        for q in piece {
            // Each piece stays on the triangle's plane.
            let z = 100.0 + 0.1 * q[0] - 0.12 * q[1];
            assert!((q[2] - z).abs() < 1e-9, "{q:?} off the plane");
        }
    }
    let far = [
        [500.0, 500.0, 1.0],
        [510.0, 500.0, 1.0],
        [500.0, 510.0, 1.0],
    ];
    let untouched = mask.split_polygon(&far);
    assert_eq!(untouched.outside, vec![far.to_vec()]);
    assert!(untouched.inside.is_empty());
}

/// F21-09b: the painter draws the ground over the works translucent by default and leaves it out
/// for a hole; outside the window the two draw the same opaque ground.
#[test]
fn the_painter_draws_the_window_translucent_or_as_a_hole() {
    use crate::view::Prim;
    let p = demo();
    let cam = camera_over(&p);
    let fps = footprints(
        &p,
        Layers::default(),
        WorksVisible::All,
        None,
        1.0,
        &HashMap::new(),
    );
    let mask = std::sync::Arc::new(WorksMask::build(&fps, 4096).unwrap());
    let scene = |window: Option<WorksStyle>| {
        build_opts(
            &p,
            p.terrain.as_ref(),
            &cam,
            terrain_only(),
            None,
            &Opciones {
                works_window: window.map(|_| std::sync::Arc::clone(&mask)),
                works_style: window.unwrap_or_default(),
                ..Opciones::default()
            },
        )
    };
    let alphas = |s: &crate::view::Scene| {
        let (mut opaque, mut faint) = (0, 0);
        for prim in &s.prims {
            if let Prim::Poly { fill, .. } = prim {
                if fill[3] == 1.0 {
                    opaque += 1;
                } else if (fill[3] - TRANSLUCENT_ALPHA).abs() < 1e-6 {
                    faint += 1;
                }
            }
        }
        (opaque, faint)
    };
    let whole = alphas(&scene(None));
    let translucent = alphas(&scene(Some(WorksStyle::default())));
    let hole = alphas(&scene(Some(WorksStyle::Hole)));
    assert_eq!(WorksStyle::default(), WorksStyle::Translucent);
    assert_eq!(whole.1, 0);
    assert!(translucent.1 > 0, "the ground over the works, faint");
    assert_eq!(hole.1, 0, "a hole draws none of it");
    assert_eq!(translucent.0, hole.0, "the same ground outside");
    assert!(hole.0 >= whole.0, "cut, not dropped: {hole:?} vs {whole:?}");
    assert_eq!(
        WorksStyle::from_name("translúcido"),
        Some(WorksStyle::Translucent)
    );
    assert_eq!(WorksStyle::from_name("hueco"), Some(WorksStyle::Hole));
    assert_eq!(WorksStyle::from_name("x"), None);
}

/// F21-09c: the window's edge is the footprint's outline, read between the cells: a slanted
/// edge has no steps of a cell.
#[test]
fn the_window_edge_follows_the_outline_between_cells() {
    let slanted = Footprint {
        centre: [0.0, 0.0],
        axis: [0.8, 0.6],
        half_length: 30.0,
        half_width: 6.0,
    };
    let mask = WorksMask::build(&[slanted], 64).unwrap();
    assert!(mask.cell_m > 0.5, "coarse cells: {}", mask.cell_m);
    let mut worst: f64 = 0.0;
    for k in 0..400 {
        let along = -25.0 + 50.0 * k as f64 / 400.0;
        let on_edge = [along * 0.8 - 6.0 * 0.6, along * 0.6 + 6.0 * 0.8];
        worst = worst.max(mask.distance_m(on_edge).abs());
    }
    assert!(
        worst < 0.15 * mask.cell_m,
        "edge off by {worst} m with {} m cells",
        mask.cell_m
    );
}

/// D4, D21: the window is presentation. The terrain's heights, the profile and the project are
/// the same after the footprints, the mask and a scene with them.
#[test]
fn the_window_never_changes_heights_or_the_profile() {
    let p = demo();
    let before = serde_json::to_string(&p).unwrap();
    let t = p.terrain.as_ref().unwrap();
    let probes: Vec<crate::geom::P2> = p.nodes.iter().map(|n| n.pos).collect();
    let heights: Vec<Option<f64>> = probes.iter().map(|q| t.z_at(*q)).collect();
    let codes: Vec<String> = p
        .links
        .iter()
        .filter(|l| !l.deleted && l.family.starts_with("saneamiento"))
        .take(3)
        .map(|l| l.code.clone())
        .collect();
    let profile = format!("{:?}", crate::perfil::desde_tramos(&p, &codes, 2.0));

    let fps = footprints(
        &p,
        Layers::default(),
        WorksVisible::All,
        None,
        3.0,
        &HashMap::new(),
    );
    let mask = WorksMask::build(&fps, 4096).map(std::sync::Arc::new);
    let _ = build_opts(
        &p,
        p.terrain.as_ref(),
        &camera_over(&p),
        Layers::default(),
        None,
        &Opciones {
            works_window: mask,
            ..Opciones::default()
        },
    );

    let t = p.terrain.as_ref().unwrap();
    assert_eq!(
        probes.iter().map(|q| t.z_at(*q)).collect::<Vec<_>>(),
        heights
    );
    assert_eq!(
        format!("{:?}", crate::perfil::desde_tramos(&p, &codes, 2.0)),
        profile
    );
    assert_eq!(serde_json::to_string(&p).unwrap(), before);
}
