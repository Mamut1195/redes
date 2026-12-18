//! The parametric fallback pieces draw what is declared and say what is not (RD-I3, RD-I5,
//! RD-I7, RD-I7b, RD-I7c, RD-M4, RD-M8, RD-M10, RD-M10b of the domain review of 03/12).

use std::collections::BTreeMap;

use redes_core::families::{Value, family};
use redes_core::geom::{P2, P3};
use redes_core::model::{
    COTA_SOLERA, COTA_TAPA, COTA_TERRENO, Dato, DeclaredHeightReference, ElementId, EstadoObjeto,
    HeightReference, Link, Node, Project,
};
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
        elemento: None,
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        deleted: false,
        sin_dato: Vec::new(),
    }
}

fn add(p: &mut Project, n: Node) -> ElementId {
    p.add_node(n).unwrap()
}

/// A water main from `from` to `to`, straight in plan, at height 100 with no reference.
fn main_pipe(p: &mut Project, code: &str, from: ElementId, to: ElementId, dn: u32) {
    pipe(p, code, from, to, dn, 100.0, None);
}

/// A water main at height `z` in the declared reference.
fn pipe(
    p: &mut Project,
    code: &str,
    from: ElementId,
    to: ElementId,
    dn: u32,
    z: f64,
    reference: Option<HeightReference>,
) {
    let (a, b) = (p.node(from).unwrap().pos, p.node(to).unwrap().pos);
    p.add_link(Link {
        id: ElementId::new(0, 0),
        family: "agua.tuberia".into(),
        ty: family("agua.tuberia").unwrap().types[0].key.to_string(),
        code: code.into(),
        from,
        to,
        path: vec![P3::new(a.x, a.y, z), P3::new(b.x, b.y, z)],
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
        height_reference: reference.map(|r| DeclaredHeightReference::new(r, "prueba")),
    })
    .unwrap();
}

fn at(x: f64, y: f64, mut n: Node) -> Node {
    n.pos = P2::new(x, y);
    n
}

/// An EPANET junction: only its axis height, so solera, tapa and terreno are «sin dato».
fn axis_only(mut n: Node, axis: f64) -> Node {
    n.z_terrain = axis;
    n.z_rim = axis;
    n.z_invert = axis;
    n.sin_dato = vec![COTA_TERRENO.into(), COTA_TAPA.into(), COTA_SOLERA.into()];
    n.datos.insert(
        "cota_eje".into(),
        Dato {
            valor: axis,
            unidad: "m".into(),
            fuente: "EPANET (prueba)".into(),
        },
    );
    n
}

fn height_centre(m: &Mesh) -> f32 {
    let (lo, hi) = m.bbox();
    (lo[2] + hi[2]) * 0.5
}

/// Every vertex farther than `beyond_m` from the centre in plan lies within `tolerance_deg` of
/// one of `directions` (degrees, counter-clockwise from east), and each direction has one.
fn legs_point_along(m: &Mesh, beyond_m: f32, directions: &[f32], tolerance_deg: f32) {
    let far: Vec<f32> = m
        .tris
        .iter()
        .flat_map(|t| t.p)
        .filter(|v| v[0].hypot(v[1]) > beyond_m)
        .map(|v| v[1].atan2(v[0]).to_degrees())
        .collect();
    let off = |a: f32, b: f32| {
        let d = (a - b).rem_euclid(360.0);
        d.min(360.0 - d)
    };
    for a in &far {
        assert!(
            directions.iter().any(|d| off(*a, *d) < tolerance_deg),
            "a leg points at {a:.0}°, not at any of {directions:?}"
        );
    }
    for d in directions {
        assert!(
            far.iter().any(|a| off(*a, *d) < tolerance_deg),
            "no leg points at {d}°"
        );
    }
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
    assert!(
        notes.contains(&"DN 63 de los tramos conectados".to_string()),
        "{notes:?}"
    );

    // A bend whose pipes meet at 60°: the flow turns 120°.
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
        notes.contains(&"desviación de 120° entre los tramos conectados".to_string()),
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

/// F20-07b step 4: a trickling filter without its baked piece is drawn from its declared plan,
/// rectangular too (its recipe draws only a round one), and is «sin dato» without one, never a cylinder of a
/// drawing diameter.
#[test]
fn a_trickling_filter_without_its_piece_is_drawn_from_its_declared_plan() {
    let mut p = Project::new("filtro", "EPSG:32717");
    let family = "saneamiento.filtro_percolador";
    let wall = ("espesor_pared", 0.25);
    add(
        &mut p,
        node(
            family,
            "tasa_alta",
            "FP1",
            0.0,
            &[("largo", 12.0), ("ancho", 8.0), wall],
        ),
    );
    let (l, w) = plan_size(&mesh_of(&p, "FP1"));
    assert!(
        (l - 12.5).abs() < 1e-3 && (w - 8.5).abs() < 1e-3,
        "{l} × {w}"
    );
    add(
        &mut p,
        node(
            family,
            "tasa_baja",
            "FP2",
            40.0,
            &[("diametro_interior", 6.0), wall],
        ),
    );
    let (l, _) = plan_size(&mesh_of(&p, "FP2"));
    assert!((l - 6.5).abs() < 1e-2, "{l}");
    add(&mut p, node(family, "tasa_alta", "FP3", 80.0, &[]));
    assert!(is_flat_symbol(&mesh_of(&p, "FP3")));
    let n = p.node_by_code("FP3").unwrap();
    let notes = fallback_drawing_notes(&p, n);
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

/// RD-I7b (D45): a catalogue «codo de 45°» turns the flow 45°, so its branches meet at 135°, and
/// they lie along its pipes in plan.
#[test]
fn a_45_degree_bend_has_its_branches_at_135_degrees_along_its_pipes() {
    let mut p = Project::new("codo", "EPSG:32717");
    let west = add(&mut p, node("agua.valvula", "compuerta", "V1", -10.0, &[]));
    let bend = add(
        &mut p,
        node(
            "comun.accesorio",
            "codo",
            "C1",
            0.0,
            &[("diametro_nominal", 110.0), ("angulo", 45.0)],
        ),
    );
    let north_east = add(
        &mut p,
        at(7.0, 7.0, node("agua.valvula", "compuerta", "V2", 0.0, &[])),
    );
    main_pipe(&mut p, "L1", west, bend, 110);
    main_pipe(&mut p, "L2", bend, north_east, 110);
    legs_point_along(&mesh_of(&p, "C1"), 0.2, &[180.0, 45.0], 20.0);

    // Turning right instead, the bend is mirrored.
    let right = add(
        &mut p,
        at(
            0.0,
            -20.0,
            node(
                "comun.accesorio",
                "codo",
                "C2",
                0.0,
                &[("diametro_nominal", 110.0), ("angulo", 45.0)],
            ),
        ),
    );
    let west_2 = add(
        &mut p,
        at(
            -10.0,
            -20.0,
            node("agua.valvula", "compuerta", "V3", 0.0, &[]),
        ),
    );
    let south_east = add(
        &mut p,
        at(
            7.0,
            -27.0,
            node("agua.valvula", "compuerta", "V4", 0.0, &[]),
        ),
    );
    main_pipe(&mut p, "L3", west_2, right, 110);
    main_pipe(&mut p, "L4", right, south_east, 110);
    legs_point_along(&mesh_of(&p, "C2"), 0.2, &[180.0, -45.0], 20.0);
}

/// RD-I7b: a tee runs along the two pipes in line and branches toward the third.
#[test]
fn a_tee_turns_its_run_and_branch_toward_its_pipes() {
    // A skewed branch, so no two pairs of pipes are equally far from opposite.
    for (branch_x, branch_y, branch_deg) in [(10.0, 5.0, 0.0), (-10.0, -5.0, 180.0)] {
        let mut p = Project::new("tee", "EPSG:32717");
        let tee = add(
            &mut p,
            node(
                "comun.accesorio",
                "tee",
                "T1",
                0.0,
                &[("diametro_nominal", 110.0)],
            ),
        );
        for (code, x, y) in [
            ("VN", 0.0, 10.0),
            ("VS", 0.0, -10.0),
            ("VB", branch_x, branch_y),
        ] {
            let v = add(
                &mut p,
                at(x, y, node("agua.valvula", "compuerta", code, 0.0, &[])),
            );
            main_pipe(&mut p, &format!("L{code}"), tee, v, 110);
        }
        legs_point_along(&mesh_of(&p, "T1"), 0.2, &[90.0, -90.0, branch_deg], 20.0);
    }
}

/// RD-I7c: an EPANET fitting with only its axis height is a piece centred on it, not a disc.
#[test]
fn a_fitting_with_only_its_axis_height_is_centred_on_it() {
    let mut p = Project::new("eje", "EPSG:32717");
    let a = add(
        &mut p,
        axis_only(node("comun.accesorio", "union", "NA", -10.0, &[]), 2480.0),
    );
    let n = add(
        &mut p,
        axis_only(node("comun.accesorio", "tee", "N2", 0.0, &[]), 2480.0),
    );
    let b = add(
        &mut p,
        axis_only(node("comun.accesorio", "union", "NB", 10.0, &[]), 2480.0),
    );
    pipe(&mut p, "L1", a, n, 90, 2480.0, Some(HeightReference::Eje));
    pipe(&mut p, "L2", n, b, 90, 2480.0, Some(HeightReference::Eje));
    let m = mesh_of(&p, "N2");
    assert!(!is_flat_symbol(&m), "a DN 90 tee on its axis, not a disc");
    assert!(
        height_centre(&m).abs() < 1e-3,
        "centre {}",
        height_centre(&m)
    );
    let notes = fallback_drawing_notes(&p, p.node_by_code("N2").unwrap());
    assert_eq!(notes, vec!["DN 90 de los tramos conectados".to_string()]);
}

/// RD-I7c: a fitting declared by its invert sits on the axis its pipes are drawn on; without
/// pipes, half its DN over the invert (D27).
#[test]
fn a_fitting_with_an_invert_is_centred_on_the_pipe_axis() {
    let mut p = Project::new("solera", "EPSG:32717");
    let a = add(&mut p, node("agua.valvula", "compuerta", "V1", -10.0, &[]));
    let u = add(&mut p, node("comun.accesorio", "union", "U1", 0.0, &[]));
    pipe(&mut p, "L1", a, u, 90, 100.0, Some(HeightReference::Solera));
    let m = mesh_of(&p, "U1");
    assert!(
        (height_centre(&m) - 0.045).abs() < 1e-3,
        "centre {}",
        height_centre(&m)
    );
    let notes = fallback_drawing_notes(&p, p.node_by_code("U1").unwrap());
    assert!(
        notes.contains(&"centrado en el eje dibujado de los tramos conectados".to_string()),
        "{notes:?}"
    );

    add(
        &mut p,
        node(
            "comun.accesorio",
            "union",
            "U2",
            50.0,
            &[("diametro_nominal", 160.0)],
        ),
    );
    assert!((height_centre(&mesh_of(&p, "U2")) - 0.08).abs() < 1e-3);
    let notes = fallback_drawing_notes(&p, p.node_by_code("U2").unwrap());
    assert_eq!(
        notes,
        vec!["eje a medio DN sobre la solera declarada".to_string()]
    );
}

/// RD-I7c: the «sin dato» symbol of a fitting is at the scale of its pipes, not a 1.20 m disc.
#[test]
fn the_sin_dato_symbol_of_a_fitting_is_at_the_scale_of_its_pipes() {
    let mut p = Project::new("simbolo", "EPSG:32717");
    let tee = add(&mut p, node("comun.accesorio", "tee", "T1", 0.0, &[]));
    for (code, x, dn) in [("V1", -10.0, 110), ("V2", 10.0, 90)] {
        let v = add(&mut p, node("agua.valvula", "compuerta", code, x, &[]));
        main_pipe(&mut p, &format!("L{code}"), tee, v, dn);
    }
    let m = mesh_of(&p, "T1");
    assert!(is_flat_symbol(&m));
    // Twice the drawn outer diameter of the DN 110: 0.110 m bore + 2 × 0.008 m wall.
    let (size, _) = plan_size(&m);
    assert!((size - 0.252).abs() < 2e-3, "symbol of {size} m");

    add(&mut p, node("agua.valvula", "compuerta", "V9", 50.0, &[]));
    let (size, _) = plan_size(&mesh_of(&p, "V9"));
    assert!(
        (size - 0.30).abs() < 2e-3,
        "symbol without pipes of {size} m"
    );
}

/// RD-M10: a water tank is its declared diameter, whatever its volume; without one, «sin dato».
#[test]
fn a_water_tank_is_its_declared_diameter_not_one_from_its_volume() {
    let mut p = Project::new("tanque", "EPSG:32717");
    for (code, volume) in [("TQ1", 50.0), ("TQ2", 900.0)] {
        add(
            &mut p,
            node(
                "agua.tanque",
                "apoyado_cilindrico",
                code,
                0.0,
                &[
                    ("volumen_util", volume),
                    ("diametro_interior", 8.0),
                    ("espesor_pared", 0.25),
                    ("espesor_losa", 0.3),
                ],
            ),
        );
    }
    let (a, b) = (mesh_of(&p, "TQ1"), mesh_of(&p, "TQ2"));
    assert_eq!(a.bbox(), b.bbox());
    // Outer radius away from its ladder: 4 m clear plus the 0.25 m wall.
    let radius = a
        .tris
        .iter()
        .flat_map(|t| t.p)
        .filter(|v| v[1].abs() > 0.5)
        .map(|v| v[0].hypot(v[1]))
        .fold(0.0f32, f32::max);
    assert!((radius - 4.25).abs() < 1e-3, "tank of radius {radius} m");
    assert!(
        fallback_drawing_notes(&p, p.node_by_code("TQ1").unwrap()).is_empty(),
        "all of it is data"
    );

    add(
        &mut p,
        node(
            "agua.tanque",
            "apoyado_cilindrico",
            "TQ3",
            0.0,
            &[("volumen_util", 600.0)],
        ),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "TQ3")));
    let notes = fallback_drawing_notes(&p, p.node_by_code("TQ3").unwrap());
    assert!(notes[0].contains("símbolo plano"), "{notes:?}");

    // An elevated tank stands on its declared shaft, not on a clamped one.
    add(
        &mut p,
        node(
            "agua.tanque",
            "elevado",
            "TE1",
            0.0,
            &[
                ("diametro", 6000.0),
                ("altura_fuste", 24.0),
                ("altura_util", 4.0),
            ],
        ),
    );
    let (lo, hi) = mesh_of(&p, "TE1").bbox();
    assert!(hi[2] - lo[2] > 28.0, "shaft and bowl: {lo:?} {hi:?}");
    add(
        &mut p,
        node(
            "agua.tanque",
            "elevado",
            "TE2",
            0.0,
            &[("diametro", 6000.0)],
        ),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "TE2")));
}

/// RD-M10: a chamber keeps its declared plan and its whole height, not one clamped to 4 m.
#[test]
fn a_chamber_is_its_declared_plan_and_height() {
    let mut p = Project::new("camara", "EPSG:32717");
    let mut deep = node(
        "saneamiento.camara",
        "reunion",
        "CM1",
        0.0,
        &[("diametro_interior", 1.5), ("espesor_pared", 0.2)],
    );
    deep.z_invert = 97.0;
    add(&mut p, deep);
    let m = mesh_of(&p, "CM1");
    let (size, _) = plan_size(&m);
    assert!((size - 1.9).abs() < 0.02, "chamber of {size} m");
    let (_, hi) = m.bbox();
    assert!(hi[2] > 6.0, "a 6 m deep chamber reaches {}", hi[2]);
    add(
        &mut p,
        node("saneamiento.camara", "reunion", "CM2", 0.0, &[]),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "CM2")));
}

/// RD-M10: an outfall is drawn with its declared DN, not with a DN 250 at least.
#[test]
fn an_outfall_is_its_declared_dn() {
    let mut p = Project::new("descarga", "EPSG:32717");
    add(
        &mut p,
        node(
            "saneamiento.descarga",
            "emisario_muro",
            "DS1",
            0.0,
            &[("diametro", 160.0)],
        ),
    );
    // RD-M10b: its headwall is 3 DN wide, of presentation, and it says so; no wingwalls.
    let (width, _) = plan_size(&mesh_of(&p, "DS1"));
    assert!((width - 3.0 * 0.160).abs() < 1e-3, "{width}");
    let notes = fallback_drawing_notes(&p, p.node_by_code("DS1").unwrap());
    assert_eq!(notes.len(), 3, "{notes:?}");
    assert!(
        notes.iter().all(|n| n.contains("presentación")),
        "{notes:?}"
    );
}

/// RD-M10b: an outfall's headwall and apron are their declared measures, with nothing to say.
#[test]
fn an_outfall_is_its_declared_headwall_and_apron() {
    let mut p = Project::new("descarga", "EPSG:32717");
    add(
        &mut p,
        node(
            "saneamiento.descarga",
            "emisario_muro",
            "DS2",
            0.0,
            &[
                ("diametro", 300.0),
                ("ancho_cabezal", 1.4),
                ("altura_muro", 2.0),
                ("espesor_cabezal", 0.3),
                ("longitud_zampeado", 1.8),
                ("espesor_zampeado", 0.25),
            ],
        ),
    );
    let (lo, hi) = mesh_of(&p, "DS2").bbox();
    assert!((hi[0] - lo[0] - 1.4).abs() < 1e-3, "{lo:?} {hi:?}");
    assert!(
        (hi[1] - lo[1] - 2.1).abs() < 1e-3,
        "wall and apron: {lo:?} {hi:?}"
    );
    assert!((hi[2] - 2.0).abs() < 1e-3 && (lo[2] + 0.25).abs() < 1e-3);
    assert!(fallback_drawing_notes(&p, p.node_by_code("DS2").unwrap()).is_empty());
}

fn size(m: &Mesh) -> [f32; 3] {
    let (lo, hi) = m.bbox();
    [0, 1, 2].map(|k| hi[k] - lo[k])
}

fn close(a: [f32; 3], b: [f32; 3]) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 2e-3)
}

fn notes_of(p: &Project, code: &str) -> Vec<String> {
    fallback_drawing_notes(p, p.node_by_code(code).unwrap())
}

/// RD-M10b: a thrust block is its declared box, not 0.8 × 0.8 × 0.6; without it, «sin dato».
#[test]
fn a_thrust_block_is_its_declared_box() {
    let mut p = Project::new("dado", "EPSG:32717");
    let attrs = [("largo", 1.2), ("ancho", 0.9), ("altura", 0.7)];
    add(
        &mut p,
        node("agua.dado_anclaje", "codo", "DA1", 0.0, &attrs),
    );
    assert!(close(size(&mesh_of(&p, "DA1")), [1.2, 0.9, 0.7]));
    assert!(notes_of(&p, "DA1").is_empty());
    add(
        &mut p,
        node("agua.dado_anclaje", "codo", "DA2", 0.0, &[("largo", 1.2)]),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "DA2")));
    assert!(notes_of(&p, "DA2")[0].contains("símbolo plano"));
}

/// RD-M10b: a benchmark stands its declared height, not 0.9 m, and says its shaft is of
/// presentation; without a height, «sin dato».
#[test]
fn a_benchmark_stands_its_declared_height() {
    let mut p = Project::new("hito", "EPSG:32717");
    add(
        &mut p,
        node("comun.hito", "bm", "HT1", 0.0, &[("altura", 1.3)]),
    );
    let [_, _, height] = size(&mesh_of(&p, "HT1"));
    assert!((height - 1.3).abs() < 1e-3, "{height}");
    assert!(notes_of(&p, "HT1")[0].contains("fuste"));
    add(&mut p, node("comun.hito", "bm", "HT2", 0.0, &[]));
    assert!(is_flat_symbol(&mesh_of(&p, "HT2")));
}

/// RD-M10b: a cover is its declared opening, round or square, not 600 mm; without one, «sin dato».
#[test]
fn a_cover_is_its_declared_opening() {
    let mut p = Project::new("tapa", "EPSG:32717");
    let tapa =
        |code: &str, attrs: &[(&str, f64)]| node("comun.tapa", "ciega_circular", code, 0.0, attrs);
    add(&mut p, tapa("TP1", &[("diametro_tapa", 900.0)]));
    add(&mut p, tapa("TP2", &[("lado", 700.0)]));
    add(&mut p, tapa("TP3", &[]));
    let [l, w, _] = size(&mesh_of(&p, "TP1"));
    assert!(
        (l - 0.9).abs() < 1e-3 && (w - 0.9).abs() < 2e-2,
        "{l} × {w}"
    );
    assert!(close(size(&mesh_of(&p, "TP2")), [0.7, 0.7, 0.05]));
    let [l, _, _] = size(&mesh_of(&p, "TP3"));
    assert!((l - 1.2).abs() < 1e-3, "the «sin dato» symbol: {l}");
    assert!(notes_of(&p, "TP3")[0].contains("símbolo plano"));
    assert!(notes_of(&p, "TP1").is_empty());
}

/// Heights of the rungs: the faces that span the ladder across its axis.
fn rungs(m: &Mesh) -> usize {
    let mut heights: Vec<i32> = m
        .tris
        .iter()
        .filter(|t| {
            let xs = t.p.map(|v| v[0]);
            xs.iter().copied().fold(f32::MAX, f32::min) < -0.1
                && xs.iter().copied().fold(f32::MIN, f32::max) > 0.1
        })
        .map(|t| (t.p[0][2] * 100.0).round() as i32)
        .collect();
    heights.sort_unstable();
    heights.dedup_by(|a, b| (*a - *b).abs() <= 5);
    heights.len()
}

/// RD-M10b: a ladder is its declared height, step and width, not 3 m with rungs every 0.30 m;
/// what it does not declare is of presentation and said.
#[test]
fn a_ladder_is_its_declared_height_step_and_width() {
    let mut p = Project::new("escalera", "EPSG:32717");
    let attrs = [("altura", 4.0), ("paso", 0.25), ("ancho", 0.5)];
    add(
        &mut p,
        node("comun.escalera", "peldano", "ES1", 0.0, &attrs),
    );
    let m = mesh_of(&p, "ES1");
    let [width, _, height] = size(&m);
    // The top rung sits at 4 m: its bar stands out of the rails by its radius.
    assert!(
        (height - 4.0).abs() < 0.02 && (width - 0.544).abs() < 1e-2,
        "{width} {height}"
    );
    assert_eq!(rungs(&m), 16, "one rung every 0.25 m up to 4 m");
    assert!(notes_of(&p, "ES1").is_empty());

    add(
        &mut p,
        node(
            "comun.escalera",
            "gato",
            "ES2",
            0.0,
            &[("longitud", 3.0), ("numero_peldanos", 6.0)],
        ),
    );
    assert_eq!(rungs(&mesh_of(&p, "ES2")), 6, "its declared rungs");
    let notes = notes_of(&p, "ES2");
    assert_eq!(
        notes.len(),
        1,
        "only the width is of presentation: {notes:?}"
    );
    assert!(notes[0].contains("ancho"));

    add(&mut p, node("comun.escalera", "peldano", "ES3", 0.0, &[]));
    assert!(is_flat_symbol(&mesh_of(&p, "ES3")));
}

/// RD-M10b: a receiving body is its declared width, not 8 m, over a stretch it says is of
/// presentation; without a width, «sin dato».
#[test]
fn a_receiving_body_is_its_declared_width() {
    let mut p = Project::new("receptor", "EPSG:32717");
    add(
        &mut p,
        node(
            "comun.cuerpo_receptor",
            "rio",
            "RC1",
            0.0,
            &[("ancho", 20.0)],
        ),
    );
    let [length, width, _] = size(&mesh_of(&p, "RC1"));
    assert!((width - 20.0).abs() < 1e-3 && (length - 14.0).abs() < 1e-3);
    assert!(notes_of(&p, "RC1")[0].contains("presentación"));
    add(
        &mut p,
        node("comun.cuerpo_receptor", "mar", "RC2", 0.0, &[]),
    );
    let [length, _, _] = size(&mesh_of(&p, "RC2"));
    assert!(
        (length - 1.2).abs() < 1e-3,
        "the «sin dato» symbol: {length}"
    );
}

/// RD-M10b: a crossing is its declared length and sleeve, not 8 m with a DN 300; without a sleeve
/// it is a line, said; without a length, «sin dato».
#[test]
fn a_crossing_is_its_declared_length_and_sleeve() {
    let mut p = Project::new("cruce", "EPSG:32717");
    let attrs = [("longitud_cruce", 12.0), ("diametro_camisa", 400.0)];
    add(&mut p, node("comun.cruce", "hinca", "CR1", 0.0, &attrs));
    let [length, width, height] = size(&mesh_of(&p, "CR1"));
    assert!((length - 12.0).abs() < 1e-3, "{length}");
    assert!((0.38..=0.401).contains(&width) && (0.38..=0.401).contains(&height));
    assert!(notes_of(&p, "CR1").is_empty());
    add(
        &mut p,
        node("comun.cruce", "via", "CR2", 0.0, &[("longitud_cruce", 9.0)]),
    );
    let [length, width, _] = size(&mesh_of(&p, "CR2"));
    assert!(
        (length - 9.0).abs() < 1e-3 && width < 0.051,
        "a line: {width}"
    );
    assert!(notes_of(&p, "CR2")[0].contains("línea"));
    add(&mut p, node("comun.cruce", "via", "CR3", 0.0, &[]));
    assert!(is_flat_symbol(&mesh_of(&p, "CR3")));
}

/// RD-M10b: a catchment is its declared plan and height, not a 2.2 × 1.6 × 1.4 box.
#[test]
fn a_catchment_is_its_declared_plan_and_height() {
    let mut p = Project::new("captacion", "EPSG:32717");
    let attrs = [
        ("largo", 3.0),
        ("ancho", 2.0),
        ("altura", 1.8),
        ("espesor_pared", 0.2),
    ];
    add(
        &mut p,
        node("agua.captacion", "manantial_ladera", "CP1", 0.0, &attrs),
    );
    let [l, w, _] = size(&mesh_of(&p, "CP1"));
    assert!(
        (l - 3.4).abs() < 1e-3 && (w - 2.4).abs() < 1e-3,
        "{l} × {w}"
    );
    let (_, hi) = mesh_of(&p, "CP1").bbox();
    assert!(
        (hi[2] - 2.04).abs() < 1e-3,
        "its height, roof slab and hatch: {hi:?}"
    );
    assert!(notes_of(&p, "CP1").is_empty());
    add(
        &mut p,
        node(
            "agua.captacion",
            "manantial_ladera",
            "CP2",
            0.0,
            &[("largo", 3.0)],
        ),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "CP2")));
}

/// RD-M10b: a storm inlet is its declared plan down to its declared invert, with its bars.
#[test]
fn a_storm_inlet_is_its_declared_plan_and_depth() {
    let mut p = Project::new("sumidero", "EPSG:32717");
    let attrs = [("largo_util", 1.0), ("ancho", 0.6), ("numero_barras", 5.0)];
    let mut inlet = node("saneamiento.sumidero", "calzada", "SM1", 0.0, &attrs);
    inlet.z_invert = 101.8;
    add(&mut p, inlet);
    let [l, w, _] = size(&mesh_of(&p, "SM1"));
    assert!(
        (l - 1.0).abs() < 1e-3 && (w - 0.6).abs() < 1e-3,
        "{l} × {w}"
    );
    let (lo, _) = mesh_of(&p, "SM1").bbox();
    assert!(
        lo[2].abs() < 1e-3,
        "down to its invert, 1.2 m under the rim"
    );
    add(
        &mut p,
        node("saneamiento.sumidero", "calzada", "SM2", 0.0, &[]),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "SM2")));
    assert!(notes_of(&p, "SM2")[0].contains("símbolo plano"));
}

/// RD-M10b: a tank's roof is its declared slab, and an elevated tank stands on its declared
/// shaft; each one of presentation is said.
#[test]
fn a_tank_roof_and_shaft_are_declared_or_said() {
    let mut p = Project::new("tanque", "EPSG:32717");
    let ground = [("diametro_interior", 8.0), ("espesor_pared", 0.25)];
    add(
        &mut p,
        node("agua.tanque", "apoyado_cilindrico", "TQ1", 0.0, &ground),
    );
    let (_, hi) = mesh_of(&p, "TQ1").bbox();
    assert!(
        (hi[2] - 3.12).abs() < 1e-3,
        "3 m and a presentation slab: {hi:?}"
    );
    assert!(notes_of(&p, "TQ1")[0].contains("losa de cubierta"));

    let elevated = [
        ("diametro", 6000.0),
        ("altura_fuste", 20.0),
        ("altura_util", 4.0),
        ("diametro_fuste", 2500.0),
        ("espesor_losa", 0.2),
    ];
    add(
        &mut p,
        node("agua.tanque", "elevado", "TE1", 0.0, &elevated),
    );
    let m = mesh_of(&p, "TE1");
    let (_, outside) = shaft_radii(&m, 10.0);
    assert!((outside - 1.25).abs() < 1e-3, "shaft of radius {outside}");
    assert!((m.bbox().1[2] - 24.2).abs() < 1e-3);
    assert!(notes_of(&p, "TE1").is_empty());
}

/// RD-M10b: a pipe runs to the centre of a cock in the line, as it does to a valve.
#[test]
fn a_pipe_runs_to_the_centre_of_a_cock() {
    let mut p = Project::new("llave", "EPSG:32717");
    let a = add(&mut p, node("agua.valvula", "compuerta", "V1", 0.0, &[]));
    let cock = add(&mut p, node("agua.llave", "banqueta", "LL1", 10.0, &[]));
    main_pipe(&mut p, "L1", a, cock, 110);
    let link = p.links.iter().find(|l| l.code == "L1").unwrap().clone();
    let offset = redes_core::pipe_layout::wall_offset(&p, &link, cock, &Default::default());
    assert_eq!(offset, 0.0);
}

fn offset_into(p: &Project, link: &str, node: &str) -> f64 {
    let l = p.links.iter().find(|l| l.code == link).unwrap().clone();
    let n = p.node_by_code(node).unwrap().id;
    redes_core::pipe_layout::wall_offset(p, &l, n, &Default::default())
}

/// VR-05 (FIA): a fitting with neither DN nor pipes is still the «sin dato» symbol, and a pipe
/// reaching one whose pipes disagree on the DN (the symbol too) runs to its centre, as before.
#[test]
fn a_fitting_drawn_as_the_sin_dato_symbol_keeps_its_pipes_at_its_centre() {
    let mut p = Project::new("sin dato", "EPSG:32717");
    add(&mut p, node("comun.accesorio", "tee", "T0", 50.0, &[]));
    assert!(
        is_flat_symbol(&mesh_of(&p, "T0")),
        "a tee without DN or pipes"
    );
    let a = add(&mut p, node("agua.valvula", "compuerta", "V1", -10.0, &[]));
    add(&mut p, node("comun.accesorio", "tee", "T1", 0.0, &[]));
    let b = add(&mut p, node("agua.valvula", "compuerta", "V2", 10.0, &[]));
    let tee = p.node_by_code("T1").unwrap().id;
    main_pipe(&mut p, "L1", a, tee, 90);
    main_pipe(&mut p, "L2", tee, b, 63);
    assert!(is_flat_symbol(&mesh_of(&p, "T1")));
    assert_eq!(offset_into(&p, "L1", "T1"), 0.0);
    assert_eq!(offset_into(&p, "L2", "T1"), 0.0);

    // A bend with its DN but no angle, nor two pipes to take one from: the symbol too. A cap has
    // no mouth: its pipe runs to its centre.
    let dn = [("diametro_nominal", 110.0)];
    let bend = add(&mut p, node("comun.accesorio", "codo", "C1", 30.0, &dn));
    let cap = add(&mut p, node("comun.accesorio", "tapon", "K1", 60.0, &dn));
    let c = add(&mut p, node("agua.valvula", "compuerta", "V3", 20.0, &[]));
    let k = add(&mut p, node("agua.valvula", "compuerta", "V4", 70.0, &[]));
    main_pipe(&mut p, "L3", c, bend, 110);
    main_pipe(&mut p, "L4", cap, k, 110);
    assert!(is_flat_symbol(&mesh_of(&p, "C1")));
    assert_eq!(offset_into(&p, "L3", "C1"), 0.0);
    assert!(!is_flat_symbol(&mesh_of(&p, "K1")));
    assert_eq!(offset_into(&p, "L4", "K1"), 0.0);
}

/// VR-05 (FIA, D45): a bend draws its declared angle even when its pipes turn another one, and
/// each pipe still stops at the mouth of a leg: as far as in a bend whose pipes agree with it.
#[test]
fn a_bend_whose_pipes_turn_another_angle_still_trims_them_at_its_mouth() {
    let mut p = Project::new("codo", "EPSG:32717");
    let bend_at = |p: &mut Project, code: &str, y: f64| {
        add(
            p,
            at(
                0.0,
                y,
                node(
                    "comun.accesorio",
                    "codo",
                    code,
                    0.0,
                    &[("diametro_nominal", 110.0), ("angulo", 45.0)],
                ),
            ),
        )
    };
    // C1's pipes turn the flow 90°; C2's the 45° it declares.
    let c1 = bend_at(&mut p, "C1", 0.0);
    let c2 = bend_at(&mut p, "C2", -40.0);
    for (code, x, y) in [
        ("V1", -10.0, 0.0),
        ("V2", 0.0, 10.0),
        ("V3", -10.0, -40.0),
        ("V4", 7.0, -33.0),
    ] {
        add(
            &mut p,
            at(x, y, node("agua.valvula", "compuerta", code, 0.0, &[])),
        );
    }
    let id = |p: &Project, code: &str| p.node_by_code(code).unwrap().id;
    let (v1, v2, v3, v4) = (id(&p, "V1"), id(&p, "V2"), id(&p, "V3"), id(&p, "V4"));
    main_pipe(&mut p, "L1", v1, c1, 110);
    main_pipe(&mut p, "L2", c1, v2, 110);
    main_pipe(&mut p, "L3", v3, c2, 110);
    main_pipe(&mut p, "L4", c2, v4, 110);
    let mouth = offset_into(&p, "L3", "C2");
    assert!(mouth > 0.1, "a DN 110 bend's leg is {mouth} m");
    for link in ["L1", "L2"] {
        assert_eq!(offset_into(&p, link, "C1"), mouth, "{link}");
    }
    assert_eq!(offset_into(&p, "L4", "C2"), mouth);
}

/// VR-05 (FIA): a pipe between a fitting and a node very close to it is still trimmed only up to
/// the share of today, so a stub of it shows.
#[test]
fn a_pipe_to_a_very_close_node_keeps_a_stub_past_the_mouth() {
    let mut p = Project::new("cerca", "EPSG:32717");
    let tee = add(
        &mut p,
        node(
            "comun.accesorio",
            "union",
            "U1",
            0.0,
            &[("diametro_nominal", 160.0)],
        ),
    );
    let v = add(&mut p, node("agua.valvula", "compuerta", "V1", 0.3, &[]));
    main_pipe(&mut p, "L1", tee, v, 160);
    let link = p.links.iter().find(|l| l.code == "L1").unwrap().clone();
    let mut axis = Vec::new();
    redes_core::pipe_layout::drawn_axis(&p, &link, &Default::default(), &mut axis);
    let start = axis[0].p2().dist(P2::new(0.0, 0.0));
    assert!(
        (start - 0.45 * 0.3).abs() < 1e-9,
        "the pipe starts {start} m from the union"
    );
    assert!(axis[1].p2().dist(axis[0].p2()) > 0.1, "a stub shows");
}

/// RD-M10: a valve box, an inspection box, a sand trap and a grease trap are their declared plan,
/// not 0.9 m always; without one, «sin dato».
#[test]
fn a_box_is_its_declared_plan() {
    let mut p = Project::new("arqueta", "EPSG:32717");
    for (i, key) in [
        "agua.arqueta",
        "saneamiento.caja",
        "saneamiento.arenero",
        "saneamiento.trampa_grasa",
    ]
    .into_iter()
    .enumerate()
    {
        let ty = family(key).unwrap().types[0].key;
        let code = format!("A{i}");
        add(
            &mut p,
            node(
                key,
                ty,
                &code,
                i as f64 * 10.0,
                &[("largo", 1.2), ("ancho", 0.8), ("espesor_pared", 0.1)],
            ),
        );
        let (l, w) = plan_size(&mesh_of(&p, &code));
        assert!(
            (l - 1.4).abs() < 1e-3 && (w - 1.0).abs() < 1e-3,
            "{key}: {l} × {w}"
        );
        let bare = format!("B{i}");
        add(&mut p, node(key, ty, &bare, i as f64 * 10.0, &[]));
        assert!(is_flat_symbol(&mesh_of(&p, &bare)), "{key}");
    }
}

/// RD-M9 (D81): a dismantling joint is its declared face-to-face length with a flange of its
/// declared diameter at each end; the flange thickness it does not declare is said; without its
/// length or flange it is the «sin dato» symbol.
#[test]
fn a_dismantling_joint_is_its_declared_length_and_flanges() {
    let mut p = Project::new("junta", "EPSG:32717");
    let joint = [
        ("diametro_nominal", 200.0),
        ("longitud_cara_a_cara", 0.4),
        ("diametro_brida", 340.0),
    ];
    add(
        &mut p,
        node("comun.accesorio", "junta_desmontaje", "JD1", 0.0, &joint),
    );
    let m = mesh_of(&p, "JD1");
    let [length, width, _] = size(&m);
    assert!(
        (length - 0.4).abs() < 1e-3 && (width - 0.34).abs() < 1e-2,
        "{length} × {width}"
    );
    let (lo, hi) = m.bbox();
    let flange_at = |x: f32| {
        m.tris
            .iter()
            .flat_map(|t| t.p)
            .any(|v| (v[0] - x).abs() < 0.03 && v[1].abs() > 0.15)
    };
    assert!(flange_at(lo[0]) && flange_at(hi[0]), "a flange at each end");
    assert!(
        notes_of(&p, "JD1")
            .iter()
            .any(|n| n.contains("brida de 25 mm"))
    );
    add(
        &mut p,
        node(
            "comun.accesorio",
            "junta_desmontaje",
            "JD2",
            5.0,
            &[("diametro_nominal", 200.0)],
        ),
    );
    assert!(is_flat_symbol(&mesh_of(&p, "JD2")));
    assert!(
        notes_of(&p, "JD2")
            .iter()
            .any(|n| n.contains("sin longitud cara a cara"))
    );
}

/// RD-M9 (D81): a flange adapter has its only flange at the reference end, of its declared
/// thickness, which is then not said as presentation.
#[test]
fn a_flange_adapter_has_one_declared_flange() {
    let mut p = Project::new("adaptador", "EPSG:32717");
    let adapter = [
        ("diametro_nominal", 200.0),
        ("longitud_cara_a_cara", 0.3),
        ("diametro_brida", 340.0),
        ("espesor_brida", 22.0),
    ];
    add(
        &mut p,
        node(
            "comun.accesorio",
            "adaptador_brida_espiga",
            "AB1",
            0.0,
            &adapter,
        ),
    );
    let m = mesh_of(&p, "AB1");
    let [length, width, _] = size(&m);
    assert!(
        (length - 0.3).abs() < 1e-3 && (width - 0.34).abs() < 1e-2,
        "{length} × {width}"
    );
    let (lo, _) = m.bbox();
    let wide: Vec<f32> = m
        .tris
        .iter()
        .flat_map(|t| t.p)
        .filter(|v| v[1].abs() > 0.15)
        .map(|v| v[0] - lo[0])
        .collect();
    assert!(
        !wide.is_empty() && wide.iter().all(|x| *x < 0.023),
        "{wide:?}"
    );
    assert!(!notes_of(&p, "AB1").iter().any(|n| n.contains("brida")));
}

fn culvert(code: &str, x: f64, attrs: &[(&str, f64)]) -> Node {
    node("comun.cruce", "alcantarilla_vial", code, x, attrs)
}

/// RD-M9 (D81): a road culvert is its declared barrel (bore and wall) along its declared axis,
/// with its declared headwalls; what it does not declare is said or drawn as «sin dato».
#[test]
fn a_road_culvert_is_its_declared_barrel_axis_and_headwalls() {
    let mut p = Project::new("alcantarilla", "EPSG:32717");
    let barrel = [
        ("longitud_cruce", 12.0),
        ("diametro_alcantarilla", 900.0),
        ("espesor_pared", 0.1),
    ];
    let walls = [
        ("ancho_cabezal", 2.4),
        ("altura_cabezal", 1.5),
        ("espesor_cabezal", 0.3),
    ];
    let mut east = barrel.to_vec();
    east.push(("azimut_eje", 90.0));
    east.extend(walls);
    add(&mut p, culvert("AL1", 0.0, &east));
    let east_size = size(&mesh_of(&p, "AL1"));
    assert!(close(east_size, [12.6, 2.4, 1.5]), "{east_size:?}");
    assert!(notes_of(&p, "AL1").is_empty(), "{:?}", notes_of(&p, "AL1"));
    let mut north = barrel.to_vec();
    north.push(("azimut_eje", 0.0));
    add(&mut p, culvert("AL2", 50.0, &north));
    let [x, y, z] = size(&mesh_of(&p, "AL2"));
    assert!(
        (x - 1.1).abs() < 1e-2 && (y - 12.0).abs() < 1e-3 && (z - 1.1).abs() < 1e-2,
        "{x} {y} {z}"
    );
    assert!(
        notes_of(&p, "AL2")
            .iter()
            .any(|n| n.contains("sin cabezales"))
    );
    let bare_axis = [("longitud_cruce", 12.0), ("diametro_alcantarilla", 900.0)];
    add(&mut p, culvert("AL3", 100.0, &bare_axis));
    let notes = notes_of(&p, "AL3");
    assert!(
        notes
            .iter()
            .any(|n| n.contains("eje dibujado hacia el este")),
        "{notes:?}"
    );
    assert!(
        notes.iter().any(|n| n.contains("pared de 0.10 m")),
        "{notes:?}"
    );
    assert!((size(&mesh_of(&p, "AL3"))[0] - 12.0).abs() < 1e-3);
    add(&mut p, culvert("AL4", 150.0, &[("longitud_cruce", 12.0)]));
    assert!(is_flat_symbol(&mesh_of(&p, "AL4")));
}

/// RD-M9 (D81): the joint and the adapter are IFC connectors, the culvert a culvert segment.
#[test]
fn the_new_pieces_have_their_ifc_class() {
    use redes_core::ifc_scene::ifc_class;
    for subtype in ["junta_desmontaje", "adaptador_brida_espiga"] {
        let class = ifc_class("comun.accesorio", subtype);
        assert_eq!(
            (class.entidad, class.tipo_predefinido),
            ("IfcPipeFitting", "CONNECTOR")
        );
    }
    let class = ifc_class("comun.cruce", "alcantarilla_vial");
    assert_eq!(
        (class.entidad, class.tipo_predefinido),
        ("IfcPipeSegment", "CULVERT")
    );
    assert!(class.respaldo.is_none());
    assert!(
        ifc_class("comun.cruce", "via").respaldo.is_some(),
        "the other crossings stay proxies"
    );
}
