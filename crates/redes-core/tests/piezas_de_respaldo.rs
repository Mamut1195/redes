//! The parametric fallback pieces draw what is declared and say what is not (RD-I3, RD-I5,
//! RD-I7, RD-M4, RD-M8 of the domain review of 03/12).

use std::collections::BTreeMap;

use redes_core::families::{Value, family};
use redes_core::geom::{P2, P3};
use redes_core::model::{ElementId, EstadoObjeto, Link, Node, Project};
use redes_core::parts::Mesh;
use redes_core::piece_inputs::fallback_drawing_notes;
use redes_core::view::pieza_con_detalle;

fn node(family: &str, ty: &str, code: &str, x: f64, attrs: &[(&str, f64)]) -> Node {
    Node {
        id: ElementId::new(0, 0),
        family: family.into(),
        ty: ty.into(),
        code: code.into(),
        pos: P2::new(x, 0.0),
        z_terrain: 103.0,
        z_rim: 103.0,
        z_invert: 100.0,
        attrs: attrs
            .iter()
            .map(|(k, v)| (k.to_string(), Value::Num(*v)))
            .collect(),
        datos: BTreeMap::new(),
        modelo: None,
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        deleted: false,
        sin_dato: Vec::new(),
    }
}

fn add(p: &mut Project, n: Node) -> ElementId {
    p.add_node(n).unwrap()
}

/// A water main from `from` to `to`, straight to `to` or through `via` in plan.
fn main_pipe(p: &mut Project, code: &str, from: ElementId, to: ElementId, dn: u32) {
    let (a, b) = (p.node(from).unwrap().pos, p.node(to).unwrap().pos);
    p.add_link(Link {
        id: ElementId::new(0, 0),
        family: "agua.tuberia".into(),
        ty: family("agua.tuberia").unwrap().types[0].key.to_string(),
        code: code.into(),
        from,
        to,
        path: vec![P3::new(a.x, a.y, 100.0), P3::new(b.x, b.y, 100.0)],
        d_mm: dn,
        attrs: BTreeMap::new(),
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        deleted: false,
        cota_solera_inicio: None,
        cota_solera_fin: None,
        sin_dato: Vec::new(),
        modelo: None,
        height_reference: None,
    })
    .unwrap();
}

fn plan_size(m: &Mesh) -> (f32, f32) {
    let (lo, hi) = m.bbox();
    (hi[0] - lo[0], hi[1] - lo[1])
}

fn mesh_of(p: &Project, code: &str) -> Mesh {
    pieza_con_detalle(p, p.node_by_code(code).unwrap(), 2)
}

fn is_flat_symbol(m: &Mesh) -> bool {
    let (lo, hi) = m.bbox();
    hi[2] - lo[2] < 0.06
}

/// Radii of the faces that cross the height `at_m`: in a 3 m manhole, only the shaft's walls.
fn shaft_radii(m: &Mesh, at_m: f32) -> (f32, f32) {
    let radii: Vec<f32> = m
        .tris
        .iter()
        .filter(|t| {
            let zs = t.p.map(|v| v[2]);
            zs.iter().copied().fold(f32::MAX, f32::min) < at_m
                && zs.iter().copied().fold(f32::MIN, f32::max) > at_m
        })
        .flat_map(|t| t.p)
        .map(|v| v[0].hypot(v[1]))
        .collect();
    (
        radii.iter().copied().fold(f32::MAX, f32::min),
        radii.iter().copied().fold(f32::MIN, f32::max),
    )
}

/// RD-I3: a manhole of DI 1.20 m with a 0.15 m wall is 1.20 m clear inside and 1.50 m outside.
#[test]
fn a_manhole_is_its_declared_inner_diameter_inside_with_its_wall_outside() {
    let mut p = Project::new("pozo", "EPSG:32717");
    add(
        &mut p,
        node(
            "saneamiento.pozo",
            "inspeccion",
            "P1",
            0.0,
            &[("diametro_interior", 1.2), ("espesor_pared", 0.15)],
        ),
    );
    let (inside, outside) = shaft_radii(
        &pieza_con_detalle(&p, p.node_by_code("P1").unwrap(), 1),
        1.3,
    );
    assert!((inside - 0.60).abs() < 1e-3, "clear radius {inside}");
    assert!((outside - 0.75).abs() < 1e-3, "outer radius {outside}");
    assert!(fallback_drawing_notes(&p, p.node_by_code("P1").unwrap()).is_empty());
}

/// RD-I3: without a declared wall it is drawn with a presentation wall, and the inspector says so.
#[test]
fn a_manhole_without_wall_says_its_wall_is_presentation() {
    let mut p = Project::new("pozo", "EPSG:32717");
    add(
        &mut p,
        node(
            "saneamiento.pozo",
            "inspeccion",
            "P1",
            0.0,
            &[("diametro_interior", 1.0)],
        ),
    );
    let (inside, _) = shaft_radii(
        &pieza_con_detalle(&p, p.node_by_code("P1").unwrap(), 1),
        1.3,
    );
    assert!((inside - 0.50).abs() < 1e-3, "clear radius {inside}");
    let notes = fallback_drawing_notes(&p, p.node_by_code("P1").unwrap());
    assert!(
        notes.iter().any(|n| n.contains("de presentación")),
        "{notes:?}"
    );
}

/// RD-M8: a 1.2 m pumping well is drawn 1.2 m, not 1.8 m.
#[test]
fn a_pumping_well_is_drawn_at_its_declared_size() {
    let mut p = Project::new("bombeo", "EPSG:32717");
    add(
        &mut p,
        node(
            "saneamiento.bombeo",
            "camara_humeda",
            "EB1",
            0.0,
            &[("diametro_interior", 1.2), ("espesor_pared", 0.2)],
        ),
    );
    let (inside, outside) = shaft_radii(
        &pieza_con_detalle(&p, p.node_by_code("EB1").unwrap(), 1),
        1.3,
    );
    assert!((inside - 0.60).abs() < 1e-3, "clear radius {inside}");
    assert!((outside - 0.80).abs() < 1e-3, "outer radius {outside}");
}

/// RD-M4: the plant's shape does not change with its flow; without a plan it is «sin dato».
#[test]
fn the_plant_shape_does_not_follow_its_flow() {
    let mut p = Project::new("planta", "EPSG:32717");
    for (code, flow) in [("PT1", 5.0), ("PT2", 400.0)] {
        add(
            &mut p,
            node(
                "agua.planta",
                "ptap_convencional",
                code,
                0.0,
                &[("caudal_diseno", flow), ("largo", 40.0), ("ancho", 25.0)],
            ),
        );
    }
    let (a, b) = (mesh_of(&p, "PT1"), mesh_of(&p, "PT2"));
    assert_eq!(a.bbox(), b.bbox());
    let (l, w) = plan_size(&a);
    assert!(
        (l - 40.0).abs() < 1e-3 && (w - 25.0).abs() < 1e-3,
        "{l} × {w}"
    );
    add(
        &mut p,
        node(
            "agua.planta",
            "ptap_convencional",
            "PT3",
            0.0,
            &[("caudal_diseno", 400.0)],
        ),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "PT3")));
}

/// RD-I7: a fitting without DN is never a DN 200: it takes the DN its pipes agree on, and the
/// bend takes the angle they make.
#[test]
fn a_fitting_without_dn_takes_the_dn_its_pipes_agree_on() {
    let mut p = Project::new("accesorio", "EPSG:32717");
    let a = add(&mut p, node("agua.valvula", "compuerta", "V1", -10.0, &[]));
    let tee = add(&mut p, node("comun.accesorio", "tee", "T1", 0.0, &[]));
    let b = add(&mut p, node("agua.valvula", "compuerta", "V2", 10.0, &[]));
    main_pipe(&mut p, "L1", a, tee, 63);
    main_pipe(&mut p, "L2", tee, b, 63);
    let (length, _) = plan_size(&mesh_of(&p, "T1"));
    assert!(length < 0.4, "a DN 63 tee is {length} m long");
    let notes = fallback_drawing_notes(&p, p.node_by_code("T1").unwrap());
    assert_eq!(notes, vec!["DN 63 de los tramos conectados".to_string()]);

    // A bend whose pipes meet at 120°.
    let bend = add(&mut p, node("comun.accesorio", "codo", "C1", 30.0, &[]));
    let c = add(&mut p, node("agua.valvula", "compuerta", "V3", 20.0, &[]));
    let mut d_node = node("agua.valvula", "compuerta", "V4", 30.0, &[]);
    let rad = 120f64.to_radians();
    d_node.pos = P2::new(30.0 + 10.0 * rad.cos(), 10.0 * rad.sin());
    let d = add(&mut p, d_node);
    main_pipe(&mut p, "L3", c, bend, 63);
    main_pipe(&mut p, "L4", bend, d, 63);
    let notes = fallback_drawing_notes(&p, p.node_by_code("C1").unwrap());
    assert!(
        notes.contains(&"ángulo de 60° entre los tramos conectados".to_string()),
        "{notes:?}"
    );
    assert!(!is_flat_symbol(&mesh_of(&p, "C1")));
}

/// RD-I7: pipes that disagree on the DN, or none at all, leave the flat «sin dato» symbol.
#[test]
fn a_fitting_whose_pipes_disagree_is_the_sin_dato_symbol() {
    let mut p = Project::new("accesorio", "EPSG:32717");
    let a = add(&mut p, node("agua.valvula", "compuerta", "V1", -10.0, &[]));
    let red = add(&mut p, node("comun.accesorio", "reduccion", "R1", 0.0, &[]));
    let b = add(&mut p, node("agua.valvula", "compuerta", "V2", 10.0, &[]));
    main_pipe(&mut p, "L1", a, red, 90);
    main_pipe(&mut p, "L2", red, b, 63);
    assert!(is_flat_symbol(&mesh_of(&p, "R1")));
    add(&mut p, node("agua.valvula", "compuerta", "V9", 50.0, &[]));
    assert!(
        is_flat_symbol(&mesh_of(&p, "V9")),
        "a valve with no DN and no pipes"
    );
    let notes = fallback_drawing_notes(&p, p.node_by_code("V9").unwrap());
    assert!(notes[0].contains("símbolo plano"), "{notes:?}");
}

/// RD-I5: the storm tank is drawn from its declared plan, and is «sin dato» without one.
#[test]
fn the_storm_tank_is_drawn_from_its_declared_plan() {
    let mut p = Project::new("tanque", "EPSG:32717");
    add(
        &mut p,
        node(
            "saneamiento.camara",
            "tanque_tormenta",
            "TT1",
            0.0,
            &[("largo", 24.0), ("ancho", 10.0), ("espesor_pared", 0.3)],
        ),
    );
    let (l, w) = plan_size(&mesh_of(&p, "TT1"));
    assert!(
        (l - 24.6).abs() < 1e-3 && (w - 10.6).abs() < 1e-3,
        "{l} × {w}"
    );
    add(
        &mut p,
        node("saneamiento.camara", "tanque_tormenta", "TT2", 50.0, &[]),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "TT2")));
}
