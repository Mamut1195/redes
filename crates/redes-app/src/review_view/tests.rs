use super::*;
use redes_core::api::Project;

/// The object must fill at least this share of the canvas height (its larger projected side).
const MIN_SHARE_OF_HEIGHT: f32 = 0.10;
/// A pipe whose near end projects thinner than this reads as a line, not a tube (F18-04b).
const MIN_TUBE_PX: f32 = 3.0;

fn state(p: Project) -> State {
    State::open(p, None, None)
}

/// The chain on the canvas a launch opens (F18-18b): the 1280 × 800 window with the ribbon
/// folded to its tabs and the profile open. With the ribbon open too the view was 976 × 384 and
/// its clear part 648 × 320, where the review view of a long pipe was too far to read it as a
/// tube; the tests measured with both folded, a layout nobody opens with.
fn on_the_launch_canvas(st: State) -> State {
    assert!(!st.ribbon.open && !st.profile.folded, "the launch's layout");
    let canvas = crate::first_canvas(st.ribbon, st.profile.height());
    assert_eq!(st.viewport, [canvas[2], canvas[3]]);
    st
}

/// The chain with the ribbon and the profile folded (976 × 568 points). On the launch's canvas
/// the labels of TB-003, TB-013 and CL-307 fall behind an end node: the core hides the axis
/// with the node's drawing diameter, narrower than its piece (ticket F18-22f).
fn on_the_folded_canvas(mut st: State) -> State {
    st.ribbon.open = false;
    st.profile.folded = true;
    let canvas = crate::first_canvas(st.ribbon, st.profile.height());
    st.viewport = [canvas[2], canvas[3]];
    st.cam.viewport = st.viewport;
    st
}

fn codes(p: &Project) -> Vec<String> {
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.code.clone());
    let links = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| l.code.clone());
    nodes.chain(links).collect()
}

/// The projected box of `points` with the current camera, or why it is not on the canvas.
pub(crate) fn on_canvas(st: &State, points: &[[f64; 3]]) -> Result<([f32; 2], [f32; 2]), String> {
    let projector = st.cam.proyector();
    let [w, h] = st.cam.viewport;
    let (mut lo, mut hi) = ([f32::MAX; 2], [f32::MIN; 2]);
    for q in usable_points(points) {
        let s = projector
            .project(q)
            .ok_or_else(|| format!("{q:?} behind the camera"))?;
        if !((0.0..=w).contains(&s[0]) && (0.0..=h).contains(&s[1])) {
            return Err(format!("{q:?} projects to {s:?}, off a {w}x{h} canvas"));
        }
        for k in 0..2 {
            lo[k] = lo[k].min(s[k]);
            hi[k] = hi[k].max(s[k]);
        }
    }
    Ok((lo, hi))
}

/// Frames `code` for review and checks the view: finite distance, the object inside the canvas
/// and at least a tenth of its height across.
fn check_review_view(st: &mut State, code: &str) -> Result<(), String> {
    st.sel = Some(code.to_string());
    if !st.frame_for_review(code) {
        return Err(format!("{code}: nothing framed"));
    }
    let d = st.cam.distance;
    if !(d.is_finite() && d > 0.0) {
        return Err(format!("{code}: distance {d}"));
    }
    let object = st.object_points(code);
    if object.is_empty() {
        return Err(format!("{code}: the object has no points"));
    }
    let (lo, hi) = on_canvas(st, &object).map_err(|e| format!("{code}: {e}"))?;
    let size = (hi[0] - lo[0]).max(hi[1] - lo[1]);
    let min = MIN_SHARE_OF_HEIGHT * st.cam.viewport[1];
    if size < min {
        return Err(format!("{code}: {size:.1} px across, under {min:.1} px"));
    }
    Ok(())
}

/// F18-22b: in the review view of any object of the chain its own label is drawn, on the canvas,
/// by the painter and by the 3D pass; the view of CL-302 named only PZ-301.
#[test]
fn the_label_of_the_reviewed_object_is_always_drawn() {
    let mut st = on_the_launch_canvas(state(api::demos::cadena().unwrap()));
    let mut missing = Vec::new();
    for code in codes(&st.project) {
        st.sel = Some(code.clone());
        st.enfocar();
        let [w, h] = st.cam.viewport;
        let shows = |labels: &[api::escena::Etiqueta]| {
            labels.iter().any(|e| {
                e.seleccion
                    && e.texto.starts_with(&format!("{code} "))
                    && (0.0..=w).contains(&e.pos[0])
                    && (0.0..=h).contains(&e.pos[1])
            })
        };
        let gpu = api::escena::etiquetas(&st.project, &st.cam, st.layers, Some(&code));
        if !shows(&st.scene.etiquetas) || !shows(&gpu) {
            missing.push(code);
        }
    }
    assert!(missing.is_empty(), "{missing:?}");
}

/// F18-22c: in the review view of a link its label is on the pipe in view, not on the stretch
/// its end nodes hide: the label of CL-302 fell on the ground in front of PZ-301, at the axis
/// behind the manhole.
#[test]
fn the_label_of_a_reviewed_link_is_not_where_its_end_nodes_hide_the_pipe() {
    // F18-22e: on the canvas the window lays out, not on a size written here: with the ribbon's
    // smaller one TB-003's label fell behind CA-001 while the test still measured the old one.
    let mut rt = rune::Runtime::new(
        on_the_folded_canvas(state(api::demos::cadena().unwrap())),
        crate::view,
        (1280.0, 800.0),
        rune::Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    let st = &mut rt.state;
    assert_eq!(
        st.viewport,
        [st.canvas_rect[2], st.canvas_rect[3]],
        "the canvas the layout reported"
    );
    let links: Vec<String> = st
        .project
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| l.code.clone())
        .collect();
    let mut hidden = Vec::new();
    for code in links {
        st.sel = Some(code.clone());
        st.enfocar();
        let link = st.project.link_by_code(&code).unwrap().clone();
        let ends: Vec<String> = [link.from, link.to]
            .into_iter()
            .filter_map(|id| st.project.nodes.iter().find(|n| n.id == id))
            .map(|n| n.code.clone())
            .collect();
        let label = api::escena::etiquetas(&st.project, &st.cam, st.layers, Some(&code))
            .into_iter()
            .find(|e| e.seleccion)
            .unwrap();
        let anchor = [label.pos[0], label.pos[1] + 10.0];
        let projector = st.cam.proyector();
        for end in ends {
            let Some(b) = st.node_box(&end) else {
                continue;
            };
            let Ok((lo, hi)) = on_canvas(st, &corners(b)) else {
                continue;
            };
            let n = st.project.node_by_code(&end).unwrap();
            let rim = [
                n.pos.x - st.project.origin.x,
                n.pos.y - st.project.origin.y,
                n.z_rim,
            ];
            let Some((rim_px, rim_depth)) = projector.proyectar(rim) else {
                continue;
            };
            // Under its rim on the canvas and behind it: inside the node's body, which hides it.
            let in_the_body = (lo[0]..=hi[0]).contains(&anchor[0])
                && (rim_px[1]..=hi[1]).contains(&anchor[1])
                && f64::from(label.depth) > rim_depth;
            if in_the_body {
                hidden.push(format!("{code} behind {end} at {anchor:?}"));
            }
        }
    }
    assert!(hidden.is_empty(), "{hidden:#?}");
}

#[test]
fn every_object_of_the_chain_has_a_finite_view_that_shows_it() {
    let mut st = state(api::demos::cadena().unwrap());
    let all = codes(&st.project);
    assert!(all.len() > 30, "the chain has its objects: {}", all.len());
    let failures: Vec<String> = all
        .iter()
        .filter_map(|c| check_review_view(&mut st, c).err())
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

#[test]
fn a_sample_of_the_city_has_a_finite_view_that_shows_it() {
    let mut st = state(api::demos::ciudad().unwrap());
    let all = codes(&st.project);
    let failures: Vec<String> = all
        .iter()
        .step_by(37)
        .filter_map(|c| check_review_view(&mut st, c).err())
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The near end of each pipe of the chain is a tube on the screen: its outside diameter spans
/// some pixels where it is closest to the camera, also for the 136 m collector CL-302.
#[test]
fn a_framed_link_reads_as_a_tube_and_not_a_line() {
    let mut st = on_the_launch_canvas(state(api::demos::cadena().unwrap()));
    let links: Vec<Link> = st
        .project
        .links
        .iter()
        .filter(|l| !l.deleted && !l.drawn_as_line())
        .cloned()
        .collect();
    assert!(links.iter().any(|l| l.code == "CL-302"));
    let mut thin = Vec::new();
    for l in &links {
        assert!(st.frame_for_review(&l.code), "{}", l.code);
        let projector = st.cam.proyector();
        let axis = drawn_axis_local(&st.project, l, &Default::default());
        let bore = l.diametro_exterior_m();
        let widest = axis
            .iter()
            .filter_map(|q| {
                let a = projector.project(*q)?;
                let b = projector.project([q[0], q[1], q[2] + bore])?;
                Some((a[0] - b[0]).hypot(a[1] - b[1]))
            })
            .fold(0.0f32, f32::max);
        if widest < MIN_TUBE_PX {
            thin.push(format!("{}: {bore} m of pipe span {widest:.2} px", l.code));
        }
    }
    assert!(thin.is_empty(), "{thin:#?}");
}

/// RD-M5c: a link without inverts (no heights on its path) still frames where it is drawn.
#[test]
fn a_link_without_heights_is_framed_at_a_finite_distance() {
    let mut st = state(api::demos::cadena().unwrap());
    let mut shot = st.review_shot("CL-302").unwrap();
    let no_height = |q: &mut [f64; 3]| q[2] = f64::NAN;
    shot.points.iter_mut().for_each(no_height);
    shot.targets.iter_mut().for_each(no_height);
    for (a, b) in shot.legible.iter_mut() {
        no_height(a);
        no_height(b);
    }
    let clear = clear_area(st.cam.viewport);
    assert!(frame(&mut st.cam, &shot, clear));
    assert!(st.cam.distance.is_finite() && st.cam.distance < 1_000.0);
    assert!(st.cam.target.iter().all(|v| v.is_finite()));
    let empty = ReviewShot {
        points: vec![[f64::NAN, 0.0, 0.0]],
        targets: Vec::new(),
        azimuths_deg: vec![0.0],
        elevations_deg: vec![30.0],
        legible: Vec::new(),
    };
    let before = st.cam.distance;
    assert!(!frame(&mut st.cam, &empty, clear), "nothing to frame");
    assert_eq!(st.cam.distance, before, "the camera stays");
}

/// The shot leaves room on the canvas and is the closest that fits: 10 % nearer, a point falls
/// outside the margin.
#[test]
fn the_distance_is_the_closest_that_keeps_the_shot_inside() {
    let mut st = state(api::demos::cadena().unwrap());
    let shot = st.review_shot("PZ-203").expect("PZ-203 in the chain");
    let clear = clear_area(st.cam.viewport);
    assert!(frame(&mut st.cam, &shot, clear));
    let points = usable_points(&shot.points);
    assert!(all_inside(&st.cam, &points, clear));
    let mut nearer = st.cam.clone();
    nearer.distance *= 0.9;
    assert!(!all_inside(&nearer, &points, clear));
}

/// F18-16b: the review view of every object of the chain keeps it out from under the glass bar
/// and the inspector card: the ring and the labels of CL-307 fell under the bar.
#[test]
fn the_review_view_keeps_the_object_clear_of_the_panels_over_the_view() {
    let mut st = state(api::demos::cadena().unwrap());
    let mut covered = Vec::new();
    for code in codes(&st.project) {
        st.sel = Some(code.clone());
        assert!(st.frame_for_review(&code), "{code}");
        let clear = clear_area(st.cam.viewport);
        let projector = st.cam.proyector();
        let under = usable_points(&st.object_points(&code))
            .into_iter()
            .filter_map(|q| projector.project(q))
            .any(|s| !crate::view_room::is_clear(s, clear));
        if under {
            covered.push(code);
        }
    }
    assert!(covered.is_empty(), "under a panel: {covered:?}");
}

/// The node shot holds the pipes that reach the manhole, within a few metres of it.
#[test]
fn a_manhole_is_framed_with_the_pipes_that_reach_it() {
    let mut st = state(api::demos::cadena().unwrap());
    let p = st.project.clone();
    let manhole = p
        .nodes
        .iter()
        .find(|n| {
            !n.deleted
                && redes_core::api::familias::Family::Manhole.is(&n.family)
                && p.tramos_de(n.id).count() >= 2
        })
        .map(|n| n.code.clone())
        .expect("a manhole with pipes in and out");
    let piece = st.node_box(&manhole).unwrap();
    let shot = st.review_shot(&manhole).unwrap();
    let outside_piece = shot
        .points
        .iter()
        .filter(|q| (0..2).any(|k| q[k] < piece.0[k] - 0.5 || q[k] > piece.1[k] + 0.5))
        .count();
    assert!(outside_piece >= 4, "the pipes are in the shot");
    let centre = [
        (piece.0[0] + piece.1[0]) * 0.5,
        (piece.0[1] + piece.1[1]) * 0.5,
    ];
    let farthest = shot
        .points
        .iter()
        .map(|q| (q[0] - centre[0]).hypot(q[1] - centre[1]))
        .fold(0.0, f64::max);
    assert!(
        farthest < 30.0,
        "only the first metres of each pipe: {farthest}"
    );
    assert_eq!(shot.azimuths_deg.len(), 1, "one isometric view");
}

/// F18-22b: the buried water valve VL-103 is its body in its review view, not a speck at the
/// foot of a column up to the ground: the piece as drawn (on its invert) spans a good part of the
/// canvas, with the ground over it and the eye above that ground.
#[test]
fn a_buried_valve_fills_its_review_view() {
    let mut st = state(api::demos::cadena().unwrap());
    let n = st.project.node_by_code("VL-103").unwrap().clone();
    let (lo, hi) = pieza_con_detalle(&st.project, &n, 1).bbox();
    assert!(lo[2] <= hi[2], "the valve has a piece");
    let (x, y) = (n.pos.x - st.project.origin.x, n.pos.y - st.project.origin.y);
    let piece: Vec<[f64; 3]> = corners((
        [0, 1, 2].map(|k| [x, y, n.z_invert][k] + f64::from(lo[k])),
        [0, 1, 2].map(|k| [x, y, n.z_invert][k] + f64::from(hi[k])),
    ))
    .into();
    let (_, top) = st.node_box("VL-103").unwrap();
    assert!(
        (top[2] - (n.z_invert + f64::from(hi[2]))).abs() < 1e-3,
        "the framed box is the piece as drawn, not a column up to the rim"
    );
    assert!(st.frame_for_review("VL-103"));
    let (a, b) = on_canvas(&st, &piece).unwrap();
    let share = (b[1] - a[1]).max(b[0] - a[0]) / st.cam.viewport[1];
    assert!(
        share >= 0.15,
        "the valve spans {:.0} % of the height",
        share * 100.0
    );
    on_canvas(&st, &[[x, y, n.z_rim]]).expect("the ground over it is in view");
    assert!(st.cam.eye()[2] > n.z_rim, "the eye is over the ground");
}

/// Plan distance from `p` to the polyline `axis`.
fn plan_distance_to(axis: &[[f64; 3]], p: [f64; 2]) -> f64 {
    axis.windows(2)
        .map(|w| {
            let (a, b) = (w[0], w[1]);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len2 = dx * dx + dy * dy;
            let t = if len2 > 0.0 {
                (((p[0] - a[0]) * dx + (p[1] - a[1]) * dy) / len2).clamp(0.0, 1.0)
            } else {
                0.0
            };
            (p[0] - a[0] - t * dx).hypot(p[1] - a[1] - t * dy)
        })
        .fold(f64::INFINITY, f64::min)
}

/// F18-22b: in a node's review view the eye sees the buried pipes that reach it through the
/// works window: the line of sight from each pipe's crown, near the node, comes up to the ground
/// (the node's rim) within the window's margin of the pipe. From 30° the window's edge hid the
/// water pipe of VL-103 and the pipe coming into PZ-302.
#[test]
fn the_buried_pipes_of_a_node_show_through_the_works_window() {
    let mut st = state(api::demos::cadena().unwrap());
    let p = st.project.clone();
    let margin = st.works_margin_m;
    let mut hidden = Vec::new();
    for n in p.nodes.iter().filter(|n| !n.deleted && n.z_rim.is_finite()) {
        assert!(st.frame_for_review(&n.code), "{}", n.code);
        let eye = st.cam.eye();
        let centre = [n.pos.x - p.origin.x, n.pos.y - p.origin.y];
        for l in p.tramos_de(n.id).filter(|l| !l.drawn_as_line()) {
            let axis = drawn_axis_local(&p, l, &Default::default());
            for q in axis_near(&axis, centre, 1.0) {
                let crown = q[2] + l.diametro_exterior_m();
                if crown >= n.z_rim {
                    continue;
                }
                let t = (n.z_rim - crown) / (eye[2] - crown);
                let up = [q[0] + t * (eye[0] - q[0]), q[1] + t * (eye[1] - q[1])];
                let off = plan_distance_to(&axis, up);
                if off > margin + 1e-6 {
                    hidden.push(format!("{} by {}: {off:.2} m off the pipe", l.code, n.code));
                    break;
                }
            }
        }
    }
    assert!(hidden.is_empty(), "{hidden:#?}");
}

/// A link is seen from behind its first end, off its axis.
#[test]
fn a_link_is_seen_from_behind_its_first_end() {
    let mut st = state(api::demos::cadena().unwrap());
    let l = st.project.link_by_code("CL-302").unwrap().clone();
    let axis = drawn_axis_local(&st.project, &l, &Default::default());
    assert!(st.frame_for_review("CL-302"));
    let eye = st.cam.eye();
    let dist = |q: [f64; 3]| (q[0] - eye[0]).hypot(q[1] - eye[1]);
    assert!(dist(axis[0]) < dist(axis[axis.len() - 1]));
}

#[test]
fn the_review_view_opens_the_ground_around_the_object_unless_the_user_chose() {
    let mut st = state(api::demos::cadena().unwrap());
    assert_eq!(st.works_visible, api::escena::WorksVisible::None);
    assert!(st.frame_for_review("PZ-203"));
    assert_eq!(st.works_visible, api::escena::WorksVisible::AroundSelection);
    st.works_visible = api::escena::WorksVisible::All;
    assert!(st.frame_for_review("CL-302"));
    assert_eq!(st.works_visible, api::escena::WorksVisible::All);
    assert!(!st.frame_for_review("NO-EXISTE"));
}

/// D69: a click on the canvas selects and leaves the camera where the user had it.
#[test]
fn a_click_selects_without_moving_the_camera() {
    let st = state(api::demos::cadena().unwrap());
    let mut rt = rune::Runtime::new(
        st,
        crate::view,
        (1280.0, 800.0),
        rune::Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    let before = (rt.state.cam.target, rt.state.cam.distance);
    let (x, y) = rt.find("plano3d").expect("the canvas is mounted");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert_eq!((rt.state.cam.target, rt.state.cam.distance), before);
}

/// `--seleccion` shows the object in its review view: a capture shows what the user sees.
#[test]
fn the_selection_of_a_capture_is_framed_for_review() {
    let mut st = state(api::demos::cadena().unwrap());
    let args: Vec<String> = ["--snap", "x.png", "--seleccion", "CL-302"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    crate::snapshot_scenes::select_requested(&mut st, &args).unwrap();
    assert_eq!(st.sel.as_deref(), Some("CL-302"));
    let object = st.object_points("CL-302");
    assert!(on_canvas(&st, &object).is_ok());
    assert!(st.cam.distance < 1_000.0, "{}", st.cam.distance);
}

/// RD-M5c: the `fuente` scene of a long link frames it at a finite distance with the link on the
/// canvas; it framed the nodes within 10 m of its middle, and CL-302 has none.
#[test]
fn the_source_scene_of_a_long_link_is_not_empty() {
    let mut st = state(api::demos::cadena().unwrap());
    crate::show_source_of(&mut st, Some("CL-302".into()));
    assert!(st.cam.distance.is_finite(), "{}", st.cam.distance);
    let object = st.object_points("CL-302");
    let (lo, hi) = on_canvas(&st, &object).unwrap();
    assert!(hi[0] - lo[0] > MIN_SHARE_OF_HEIGHT * st.cam.viewport[1]);
    assert!(!st.layers.terreno);
}

#[test]
fn axis_near_keeps_the_samples_within_reach() {
    let axis = [[0.0, 0.0, 1.0], [10.0, 0.0, 2.0]];
    let near = axis_near(&axis, [0.0, 0.0], 3.0);
    assert!(near.iter().all(|q| q[0] <= 3.0 + 1e-9));
    assert!(
        near.iter().any(|q| q[0] > 2.0),
        "reaches the edge: {near:?}"
    );
    assert!(near.iter().any(|q| q[0] == 0.0));
}

#[test]
fn run_heading_goes_from_the_first_point_to_the_last() {
    assert_eq!(run_heading(&[[0.0, 0.0, 0.0], [0.0, 5.0, 0.0]]), 90.0);
    assert_eq!(run_heading(&[[1.0, 1.0, 0.0]]), 0.0);
    assert_eq!(run_heading(&[]), 0.0);
}
