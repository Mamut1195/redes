//! «Respaldo visual», ticket 07 (VR-07, D-2 (a)): the fallback screen is drawn in its stretch of
//! channel, as long as the recipe's channel, with its frame and bars across the flow and leaning
//! downstream; its collectors end at the outer faces of the channel instead of at the wall of a
//! manhole; what the design does not give is drawn with the proportion of before and said in the
//! notes, and no attribute is filled in. The chain is the one `redes proyecto cadena` writes,
//! without baking.

use std::f64::consts::TAU;
use std::path::{Path, PathBuf};

use redes_core::api::{Project, demos};
use redes_core::families::Value;
use redes_core::model::Node;
use redes_core::piece_inputs::{
    PRESENTATION_SCREEN_BARS, PRESENTATION_SCREEN_HEIGHT_M, PRESENTATION_SCREEN_INCLINATION_DEG,
    PRESENTATION_SCREEN_WIDTH_M, PRESENTATION_WALL_M, SCREEN_CHANNEL_SHAPE, SCREEN_FRAME_M,
    connected_pipes, fallback_drawing_notes, pipe_direction_at, recipe_unsourced_shape_m,
    screen_channel, screen_channel_length_m, screen_channel_with, screen_drawing_notes,
};
use redes_core::pipe_layout::drawn_axis_local;
use redes_core::recipe_params::ORIGIN_RECIPE_UNSOURCED;
use redes_core::view::pieza_con_detalle;

const SCREEN: &str = "RJ-002";
/// Its inlet from the town's trunk sewer: it reaches the screen from the side, about 115° off the
/// plant's line of units.
const INLET: &str = "CL-307";
/// Its outlet to the grit chamber, along the plant's line of units.
const OUTLET: &str = "CL-308";

fn unbaked_chain() -> Project {
    demos::cadena().expect("the chain builds")
}

/// The length of the channel the compiled recipe gives.
fn channel_length_m() -> f64 {
    screen_channel_length_m().expect("the compiled recipe gives the channel's length")
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn screen_mut(p: &mut Project) -> &mut Node {
    p.node_by_code_mut(SCREEN).expect("the screen")
}

/// How the screen's channel turns in plan: its +X runs downstream.
fn channel_heading_rad(p: &Project) -> f64 {
    let n = p.node_by_code(SCREEN).expect("the screen");
    connected_pipes(p, n)
        .turn
        .expect("the channel turns along its pipes")
        .heading_rad()
}

/// A local point (the origin subtracted) in the channel's frame, from the screen: along it
/// (downstream positive) and across it.
fn in_channel(p: &Project, q: [f64; 3]) -> [f64; 2] {
    let n = p.node_by_code(SCREEN).expect("the screen");
    let (dx, dy) = (q[0] - (n.pos.x - p.origin.x), q[1] - (n.pos.y - p.origin.y));
    let (s, c) = channel_heading_rad(p).sin_cos();
    [dx * c + dy * s, dy * c - dx * s]
}

fn plan_reach(p: &Project, q: [f64; 3]) -> f64 {
    let n = p.node_by_code(SCREEN).expect("the screen");
    (q[0] - (n.pos.x - p.origin.x)).hypot(q[1] - (n.pos.y - p.origin.y))
}

fn all_finite(mesh: &redes_core::parts::Mesh) -> bool {
    mesh.tris
        .iter()
        .flat_map(|t| t.p)
        .flatten()
        .all(f32::is_finite)
}

/// Plan distance from its piece's origin to the anchor `name` of the baked screen of the demo's
/// library (`demo/biblioteca.json`, the recipe's `rect_exit`).
fn baked_anchor_reach(name: &str) -> f64 {
    fn find<'a>(v: &'a serde_json::Value, name: &str) -> Option<&'a serde_json::Value> {
        match v {
            serde_json::Value::Object(map) => map
                .get("anclas")
                .and_then(|anchors| anchors.get(name))
                .or_else(|| map.values().find_map(|x| find(x, name))),
            serde_json::Value::Array(items) => items.iter().find_map(|x| find(x, name)),
            _ => None,
        }
    }
    let text = std::fs::read_to_string(repo().join("demo/biblioteca.json")).expect("the library");
    let library: serde_json::Value = serde_json::from_str(&text).expect("its JSON");
    let at = find(&library, name).unwrap_or_else(|| panic!("the baked anchor {name}"));
    let coordinate = |i: usize| at[i].as_f64().expect("a coordinate");
    coordinate(0).hypot(coordinate(1))
}

/// D-2 (a): the channel is as long as the recipe's shape, compiled into the core from the tools'
/// copy of the recipe; the official library's copy says the same, so the baked piece and the
/// fallback end the collectors at the same faces. Only an unsourced shape in metres reads as one.
#[test]
fn the_screen_channel_is_as_long_as_both_copies_of_its_recipe() {
    let length = channel_length_m();
    assert!(length > 0.0, "the compiled recipe gives it: {length}");
    let tools = "tools/blender/build_plant_screen.receta.json";
    let official =
        "biblioteca-oficial/plantas/reja-obra-civil/1.0/fuente/build_plant_screen.receta.json";
    for copy in [tools, official] {
        let text =
            std::fs::read_to_string(repo().join(copy)).unwrap_or_else(|e| panic!("{copy}: {e}"));
        assert_eq!(
            recipe_unsourced_shape_m(&text, SCREEN_CHANNEL_SHAPE),
            Some(length),
            "{copy}"
        );
    }
    let text = std::fs::read_to_string(repo().join(tools)).expect("the recipe");
    assert_eq!(
        recipe_unsourced_shape_m(&text, "width_m"),
        None,
        "an attribute"
    );
    assert_eq!(
        recipe_unsourced_shape_m(&text, "bar_depth_m"),
        None,
        "an optional attribute"
    );
    assert_eq!(
        recipe_unsourced_shape_m("no es JSON", SCREEN_CHANNEL_SHAPE),
        None
    );
}

/// The tools' copy of the screen's recipe without the channel's length.
fn recipe_without_the_channel_length() -> String {
    let path = repo().join("tools/blender/build_plant_screen.receta.json");
    let mut recipe: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).expect("the recipe")).expect("JSON");
    let removed = recipe["parametros"]
        .as_object_mut()
        .expect("its parameters")
        .remove(SCREEN_CHANNEL_SHAPE);
    assert!(removed.is_some(), "the recipe gave it");
    recipe.to_string()
}

/// B3 of r1 (STANDARDS: no value by default, «—» with its reason): a recipe that does not give the
/// channel's length draws no channel of 0 m. The screen is drawn as before VR-07, its frame and
/// bars without a channel, its collectors are not trimmed at a channel, no note gives a length,
/// and one says «—» and why. What the screen declares is still drawn as its data.
#[test]
fn a_recipe_without_the_channel_length_draws_no_channel_and_says_why() {
    let length =
        recipe_unsourced_shape_m(&recipe_without_the_channel_length(), SCREEN_CHANNEL_SHAPE);
    assert_eq!(length, None, "the recipe does not give it");

    let p = unbaked_chain();
    let n = p.node_by_code(SCREEN).expect("the screen");
    let drawn = screen_channel_with(n, length);
    assert_eq!(drawn.length_m, None, "no length by default");
    for measure in [
        drawn.width_m,
        drawn.height_m,
        drawn.wall_m,
        drawn.inclination_deg,
    ] {
        assert!(measure.declared, "{drawn:?}");
    }
    let pipes = connected_pipes(&p, n);
    for code in [INLET, OUTLET] {
        let toward = pipe_direction_at(p.link_by_code(code).expect(code), n.id);
        assert_eq!(
            drawn.mouth_m(pipes, toward),
            None,
            "{code}: no channel face"
        );
    }

    let notes = screen_drawing_notes(&p, n, &drawn);
    assert!(notes.contains(&NO_CHANNEL_NOTE.to_string()), "{notes:?}");
    assert!(
        !notes.iter().any(|note| note.contains("0.00 m")),
        "no channel of 0 m: {notes:?}"
    );
    assert!(
        !notes.iter().any(|note| note.contains("aguas abajo")),
        "no channel for a collector to reach downstream of the bars: {notes:?}"
    );
}

/// What the notes of a screen whose recipe does not give its channel's length say (B3 of r1).
const NO_CHANNEL_NOTE: &str = "canal de — de largo: la receta de la reja no lo da; la reja se \
     dibuja sin canal, como antes";

/// CA-15: the channel runs along the plant's line of units, the flow of CL-308 (± 1°), and the
/// view draws the piece turned so: it spans the channel's length along it and the outer faces of
/// its walls across it (1.6 m clear and walls of 0.20 m), and the heads of its frame and bars lean
/// downstream, as the recipe leans them.
#[test]
fn ca15_the_channel_of_the_fallback_screen_runs_along_its_outlet() {
    let p = unbaked_chain();
    let screen = p.node_by_code(SCREEN).expect("the screen");
    let outlet = p.link_by_code(OUTLET).expect("its outlet");
    assert_eq!(outlet.from, screen.id, "CL-308 leaves the screen");
    let (a, b) = (outlet.path[0], outlet.path[1]);
    let flow = (b.y - a.y).atan2(b.x - a.x);
    let off = (channel_heading_rad(&p) - flow).rem_euclid(TAU);
    let off_deg = off.min(TAU - off).to_degrees();
    assert!(off_deg <= 1.0, "the channel along CL-308: {off_deg}°");

    let mesh = pieza_con_detalle(&p, screen, 2);
    let (s, c) = channel_heading_rad(&p).sin_cos();
    let local = |q: [f32; 3]| {
        let (x, y) = (f64::from(q[0]), f64::from(q[1]));
        [x * c + y * s, y * c - x * s, f64::from(q[2])]
    };
    let (mut along, mut across) = (0.0f64, 0.0f64);
    for q in mesh.tris.iter().flat_map(|t| t.p).map(local) {
        along = along.max(q[0].abs());
        across = across.max(q[1].abs());
    }
    let half_length = channel_length_m() / 2.0;
    assert!((along - half_length).abs() < 1e-3, "along: {along}");
    assert!((across - 1.0).abs() < 1e-3, "across: {across}");
    let heads: Vec<[f64; 3]> = mesh
        .tris
        .iter()
        .flat_map(|t| t.p)
        .map(local)
        .filter(|q| q[2] > 1.0 && q[1].abs() < 0.75)
        .collect();
    assert!(!heads.is_empty(), "the heads of the frame and the bars");
    for q in heads {
        assert!(q[0] > 0.0, "a head upstream: {q:?}");
    }
}

/// CA-16 and D-2 (a): CL-308, along the channel, starts at its downstream end, half the channel's
/// length from the screen (± 1 mm); CL-307, which comes from the side, ends on the outer face of a
/// wall. Neither stops 0.75 m away, as at a manhole, and each ends where the baked screen has its
/// anchor.
#[test]
fn ca16_the_collectors_of_the_fallback_screen_end_at_its_channel_not_at_a_manhole_wall() {
    let p = unbaked_chain();
    let half_length = channel_length_m() / 2.0;
    let outlet = drawn_axis_local(
        &p,
        p.link_by_code(OUTLET).expect("its outlet"),
        &Default::default(),
    );
    let start = outlet[0];
    let reach = plan_reach(&p, start);
    assert!((reach - half_length).abs() <= 1e-3, "CL-308 from {reach} m");
    let [along, across] = in_channel(&p, start);
    assert!(
        (along - half_length).abs() <= 1e-3,
        "at the downstream end: {along}"
    );
    assert!(across.abs() <= 1e-3, "on the channel's axis: {across}");
    assert!((reach - baked_anchor_reach("salida__CL-308")).abs() <= 1e-3);

    let inlet = drawn_axis_local(
        &p,
        p.link_by_code(INLET).expect("its inlet"),
        &Default::default(),
    );
    let end = *inlet.last().expect("an axis");
    let [along, across] = in_channel(&p, end);
    let outer_half_width = 0.8 + 0.2;
    let face = (along.abs() / half_length).max(across.abs() / outer_half_width);
    assert!(
        (face - 1.0).abs() <= 1e-3,
        "on an outer face: {along}, {across}"
    );
    assert!(
        (across.abs() - outer_half_width).abs() <= 1e-3,
        "through a wall: {across}"
    );
    let reach = plan_reach(&p, end);
    assert!(
        (reach - baked_anchor_reach("entrada__CL-307")).abs() <= 1e-3,
        "{reach}"
    );
    for reach in [plan_reach(&p, start), reach] {
        assert!(
            (reach - 0.75).abs() > 0.1,
            "not at a manhole's wall: {reach}"
        );
    }
}

/// CA-17 (D20, D22): what the chain's screen declares is drawn as its data; its notes give the
/// channel's length with its origin (D-2 (a)) and the bars it does not count.
#[test]
fn ca17_the_notes_of_the_chain_screen_give_its_channel_and_what_is_drawing() {
    let p = unbaked_chain();
    let n = p.node_by_code(SCREEN).expect("the screen");
    let drawn = screen_channel(n);
    for measure in [
        drawn.width_m,
        drawn.height_m,
        drawn.wall_m,
        drawn.inclination_deg,
    ] {
        assert!(measure.declared, "{drawn:?}");
    }
    assert_eq!(
        fallback_drawing_notes(&p, n),
        vec![
            format!(
                "canal de {:.2} m de largo: {ORIGIN_RECIPE_UNSOURCED}",
                channel_length_m()
            ),
            format!(
                "{PRESENTATION_SCREEN_BARS} barras, proporción de dibujo: sin número de barras \
                 declarado"
            ),
            INLET_DOWNSTREAM_NOTE.to_string(),
        ]
    );
}

/// What the notes of RJ-002 say of CL-307 (ADV-T1-06, decision of Jonnathan of 19/12).
const INLET_DOWNSTREAM_NOTE: &str = "el colector CL-307 entra aguas abajo de la reja: el agua que \
     trae no cruza las barras; el dibujo sigue al diseño y no se corrige";

/// ADV-T1-06 (CA-17): CL-307 reaches the channel of RJ-002 through its south wall, wholly
/// downstream of the frame and bars, so the screen's notes say so; the drawing is not changed:
/// CL-307 still ends on the face it crosses (CA-16). CL-308 leaves the screen and is not named.
#[test]
fn ca17_rj002_says_its_inlet_cl307_reaches_the_channel_downstream_of_the_bars() {
    let p = unbaked_chain();
    let n = p.node_by_code(SCREEN).expect("the screen");
    let notes = fallback_drawing_notes(&p, n);
    let about_collectors: Vec<&String> = notes
        .iter()
        .filter(|note| note.contains("aguas abajo"))
        .collect();
    assert_eq!(about_collectors, [INLET_DOWNSTREAM_NOTE], "{notes:?}");

    let channel = screen_channel(n);
    let inlet = drawn_axis_local(
        &p,
        p.link_by_code(INLET).expect("its inlet"),
        &Default::default(),
    );
    let [along, _] = in_channel(&p, *inlet.last().expect("an axis"));
    let bars_downstream_edge = channel.bar_run_m() / 2.0 + SCREEN_FRAME_M / 2.0;
    assert!(
        along > bars_downstream_edge,
        "CL-307 still reaches the wall downstream of the bars: {along} m"
    );
}

/// ADV-T1-06: an inlet that reaches the channel upstream of the bars (CL-307 moved to come along
/// the channel's axis from upstream) gives no such note.
#[test]
fn ca17_an_inlet_upstream_of_the_bars_gives_no_note() {
    let mut p = unbaked_chain();
    let (s, c) = channel_heading_rad(&p).sin_cos();
    let screen = p.node_by_code(SCREEN).expect("the screen").pos;
    let inlet = p
        .links
        .iter_mut()
        .find(|l| l.code == INLET)
        .expect("its inlet");
    let end = *inlet.path.last().expect("an axis");
    let first = inlet.path[0];
    let upstream = redes_core::geom::P3::new(screen.x - 20.0 * c, screen.y - 20.0 * s, end.z);
    inlet.path = vec![first, upstream, end];
    let n = p.node_by_code(SCREEN).expect("the screen");
    let notes = fallback_drawing_notes(&p, n);
    assert!(
        !notes.iter().any(|note| note.contains("aguas abajo")),
        "{notes:?}"
    );
}

/// CA-17: a screen without `inclinacion`, `espesor_pared` or `ancho` is drawn with the proportion
/// of before (bars upright, walls of presentation, 1.2 m wide), nothing is filled in on the node,
/// and its notes say which measure is drawing and not data.
#[test]
fn ca17_a_screen_without_inclination_wall_or_width_is_drawn_with_the_proportion_and_says_so() {
    let mut p = unbaked_chain();
    let screen = screen_mut(&mut p);
    for key in ["inclinacion", "espesor_pared", "ancho"] {
        assert!(screen.attrs.remove(key).is_some(), "{key}");
    }
    let attrs = screen.attrs.clone();
    let n = p.node_by_code(SCREEN).expect("the screen");
    let drawn = screen_channel(n);
    assert_eq!(drawn.width_m.value, PRESENTATION_SCREEN_WIDTH_M);
    assert_eq!(drawn.wall_m.value, PRESENTATION_WALL_M);
    assert_eq!(
        drawn.inclination_deg.value,
        PRESENTATION_SCREEN_INCLINATION_DEG
    );
    assert!(!drawn.width_m.declared && !drawn.wall_m.declared && !drawn.inclination_deg.declared);
    assert!(drawn.height_m.declared, "its height is still the design's");
    let mesh = pieza_con_detalle(&p, n, 2);
    assert!(!mesh.is_empty() && all_finite(&mesh));
    let notes = fallback_drawing_notes(&p, n);
    for expected in [
        format!(
            "canal de {:.2} m de largo: {ORIGIN_RECIPE_UNSOURCED}",
            channel_length_m()
        ),
        format!(
            "ancho de {PRESENTATION_SCREEN_WIDTH_M:.2} m, proporción de dibujo: sin ancho declarado"
        ),
        format!(
            "muros y losa de {PRESENTATION_WALL_M:.2} m, proporción de dibujo: sin espesor de \
             pared declarado"
        ),
        format!(
            "barras a {PRESENTATION_SCREEN_INCLINATION_DEG:.0}°, proporción de dibujo: sin \
             inclinación declarada"
        ),
    ] {
        assert!(notes.contains(&expected), "{expected}: {notes:?}");
    }
    assert!(
        !notes.iter().any(|note| note.starts_with("altura")),
        "{notes:?}"
    );
    assert_eq!(n.attrs, attrs, "no attribute is filled in");
}

/// SEG, FIA: a measure the screen declares so it cannot be drawn (not finite, not positive, out of
/// range, bars that would not fit in the channel) is drawn with the proportion and said, without a
/// panic, a NaN in its piece or in its collectors, nor a change to the node.
#[test]
fn ca17_unreadable_measures_of_a_screen_are_drawn_with_the_proportion_without_panicking() {
    let unreadable = "proporción de dibujo: el valor declarado no se puede dibujar";
    let width = format!("ancho de {PRESENTATION_SCREEN_WIDTH_M:.2} m, {unreadable}");
    let height = format!("altura de {PRESENTATION_SCREEN_HEIGHT_M:.2} m, {unreadable}");
    let wall = format!("muros y losa de {PRESENTATION_WALL_M:.2} m, {unreadable}");
    let upright = format!("barras a {PRESENTATION_SCREEN_INCLINATION_DEG:.0}°, {unreadable}");
    let too_long = format!(
        "barras a {PRESENTATION_SCREEN_INCLINATION_DEG:.0}°, proporción de dibujo: con la \
         inclinación declarada las barras no caben en el canal de {:.2} m",
        channel_length_m()
    );
    let bars = format!("{PRESENTATION_SCREEN_BARS} barras, {unreadable}");
    let cases = [
        ("ancho", f64::NAN, &width),
        ("ancho", -1.6, &width),
        ("ancho", 1e300, &width),
        ("altura", f64::INFINITY, &height),
        ("espesor_pared", 0.0, &wall),
        ("espesor_pared", f64::NAN, &wall),
        ("inclinacion", 120.0, &upright),
        ("inclinacion", f64::NEG_INFINITY, &upright),
        ("inclinacion", 0.0, &upright),
        ("inclinacion", 10.0, &too_long),
        ("numero_barras", 1e9, &bars),
    ];
    let mut p = unbaked_chain();
    let original = screen_mut(&mut p).attrs.clone();
    for (key, value, expected) in cases {
        let screen = screen_mut(&mut p);
        screen.attrs = original.clone();
        screen.attrs.insert(key.to_string(), Value::Num(value));
        let before = format!("{:?}", screen.attrs);
        let n = p.node_by_code(SCREEN).expect("the screen");
        let mesh = pieza_con_detalle(&p, n, 2);
        assert!(!mesh.is_empty() && all_finite(&mesh), "{key} = {value}");
        let notes = fallback_drawing_notes(&p, n);
        assert!(notes.contains(expected), "{key} = {value}: {notes:?}");
        for code in [INLET, OUTLET] {
            let axis = drawn_axis_local(&p, p.link_by_code(code).expect(code), &Default::default());
            assert!(
                axis.iter().flatten().all(|v| v.is_finite()),
                "{code} with {key} = {value}"
            );
        }
        assert_eq!(format!("{:?}", n.attrs), before, "{key}: nothing filled in");
    }
}

/// FIA: a screen no pipe reaches draws its channel along its own X, unturned, and trims nothing.
#[test]
fn a_screen_without_pipes_draws_its_channel_unturned() {
    let mut p = unbaked_chain();
    for code in [INLET, OUTLET] {
        let id = p.link_by_code(code).expect(code).id;
        p.remove(id).expect("the pipe goes");
    }
    let n = p.node_by_code(SCREEN).expect("the screen");
    assert_eq!(connected_pipes(&p, n).turn, None);
    let mesh = pieza_con_detalle(&p, n, 2);
    assert!(!mesh.is_empty() && all_finite(&mesh));
    let (lo, hi) = mesh.bbox();
    let half_length = (channel_length_m() / 2.0) as f32;
    assert!((hi[0] - half_length).abs() < 1e-4 && (lo[0] + half_length).abs() < 1e-4);
    assert!((hi[1] - 1.0).abs() < 1e-4 && (lo[1] + 1.0).abs() < 1e-4);
}
