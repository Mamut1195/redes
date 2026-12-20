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
use redes_core::piece_inputs::{connected_pipes, fallback_drawing_notes};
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

/// The mouth of each leg of a bend is centred on one of `directions` (degrees, counter-clockwise
/// from east) within `tolerance_deg`: the centre of the vertices where the mesh reaches farthest
/// along that direction. A curved bend's legs are its short sockets (VR-05, CA-21), so their rims
/// lie farther off their direction than a long straight leg's.
fn mouths_point_along(m: &Mesh, directions: &[f32], tolerance_deg: f32) {
    for d in directions {
        let (s, c) = d.to_radians().sin_cos();
        let along = |v: &[f32; 3]| v[0] * c + v[1] * s;
        let reach = m
            .tris
            .iter()
            .flat_map(|t| t.p)
            .map(|v| along(&v))
            .fold(f32::MIN, f32::max);
        let mouth: Vec<[f32; 3]> = m
            .tris
            .iter()
            .flat_map(|t| t.p)
            .filter(|v| reach - along(v) < 1e-4)
            .collect();
        let centre = [0, 1].map(|k| mouth.iter().map(|v| v[k]).sum::<f32>() / mouth.len() as f32);
        let heading = centre[1].atan2(centre[0]).to_degrees();
        let off = (heading - d).rem_euclid(360.0);
        assert!(
            off.min(360.0 - off) < tolerance_deg && reach > 0.05,
            "the mouth toward {d}° is centred at {heading:.2}°, {reach:.3} m out"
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
    mouths_point_along(&mesh_of(&p, "C1"), &[180.0, 45.0], 0.5);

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
    mouths_point_along(&mesh_of(&p, "C2"), &[180.0, -45.0], 0.5);
}

/// A bend at (`x`, `y`) of DN 110 turning the flow `deflection_deg`, its first pipe coming from
/// `heading_deg` + 180° and its second leaving toward the side `turn` (+1 left, −1 right).
fn bend_between_pipes(
    p: &mut Project,
    code: &str,
    (x, y): (f64, f64),
    heading_deg: f64,
    deflection_deg: f64,
    turn: f64,
    attrs: &[(&str, f64)],
) {
    let mut all = vec![("diametro_nominal", 110.0), ("angulo", deflection_deg)];
    all.extend_from_slice(attrs);
    let bend = add(
        p,
        at(x, y, node("comun.accesorio", "codo", code, 0.0, &all)),
    );
    let (h_in, h_out) = (
        heading_deg.to_radians(),
        (heading_deg + turn * deflection_deg).to_radians(),
    );
    let from = add(
        p,
        at(
            x - 10.0 * h_in.cos(),
            y - 10.0 * h_in.sin(),
            node("agua.valvula", "compuerta", &format!("{code}-A"), 0.0, &[]),
        ),
    );
    let to = add(
        p,
        at(
            x + 10.0 * h_out.cos(),
            y + 10.0 * h_out.sin(),
            node("agua.valvula", "compuerta", &format!("{code}-B"), 0.0, &[]),
        ),
    );
    main_pipe(p, &format!("{code}-1"), from, bend, 110);
    main_pipe(p, &format!("{code}-2"), bend, to, 110);
}

/// CA-21 (FIA): a bend drawn with a radius that is not its declared one says so in its drawing
/// notes: none declared or one that is not a positive number draws one DN, and so does one smaller
/// than the drawn outer radius of the bend (an impossible piece, decisión de Jonnathan del 18/12).
/// Without one, its 1 DN says it has no manufacturer's specification (CA-21, B2 of r1); the drawn
/// body is a drawing proportion and is never given as a figure (B1 of r1), the declared radius is.
/// A declared one that draws, however long its arms (5 m), says nothing of it.
#[test]
fn a_bend_says_the_radius_it_is_drawn_with_when_it_is_not_its_own() {
    let mut p = Project::new("codo", "EPSG:32717");
    type Case<'a> = (&'a str, &'a [(&'a str, f64)], Option<&'a str>);
    let cases: [Case; 7] = [
        (
            "C1",
            &[],
            Some(
                "radio de curvatura de dibujo 0.11 m (1 DN): sin especificación de fabricante, \
                 sin radio de curvatura declarado",
            ),
        ),
        (
            "C2",
            &[("radio_curvatura", 0.0)],
            Some(
                "radio de curvatura de dibujo 0.11 m (1 DN): el declarado no es un número positivo",
            ),
        ),
        (
            "C3",
            &[("radio_curvatura", -0.3)],
            Some(
                "radio de curvatura de dibujo 0.11 m (1 DN): el declarado no es un número positivo",
            ),
        ),
        (
            "C4",
            &[("radio_curvatura", f64::NAN)],
            Some(
                "radio de curvatura de dibujo 0.11 m (1 DN): el declarado no es un número positivo",
            ),
        ),
        ("C5", &[("radio_curvatura", 5.0)], None),
        ("C6", &[("radio_curvatura", 0.2)], None),
        (
            "C7",
            &[("radio_curvatura", 0.03)],
            Some(
                "radio de curvatura de dibujo 0.11 m (1 DN): radio declarado imposible, el \
                 declarado (0.03 m) es menor que el cuerpo dibujado del codo",
            ),
        ),
    ];
    for (i, (code, attrs, _)) in cases.iter().enumerate() {
        bend_between_pipes(&mut p, code, (0.0, 40.0 * i as f64), 0.0, 90.0, 1.0, attrs);
    }
    for (code, _, expected) in cases {
        let about_the_radius: Vec<String> = notes_of(&p, code)
            .into_iter()
            .filter(|n| n.contains("radio de curvatura"))
            .collect();
        assert_eq!(
            about_the_radius,
            expected.map(String::from).into_iter().collect::<Vec<_>>(),
            "{code}"
        );
    }
}

/// CA-21 (FIA): a bend of 45°, 90° or 135°, with and without `radio_curvatura`, turning left or
/// right (drawn in mirror) and laid in any heading, draws its pipes to its curved mouths: each is
/// trimmed where the shared function (`parts::fitting_leg_m`) puts its leg's mouth, and touches
/// the body there.
#[test]
fn a_bend_of_any_angle_draws_its_pipes_to_its_curved_mouths() {
    let mut p = Project::new("codo", "EPSG:32717");
    let mut codes = Vec::new();
    let mut i = 0;
    for deflection in [45.0, 90.0, 135.0] {
        for radius in [None, Some(0.25)] {
            for (turn, heading) in [(1.0, 0.0), (-1.0, 0.0), (1.0, 117.0), (-1.0, -63.0)] {
                let code = format!("C{i}");
                let attrs: Vec<(&str, f64)> =
                    radius.map(|r| ("radio_curvatura", r)).into_iter().collect();
                bend_between_pipes(
                    &mut p,
                    &code,
                    (0.0, 40.0 * i as f64),
                    heading,
                    deflection,
                    turn,
                    &attrs,
                );
                let mouth = redes_core::parts::fitting_leg_m(
                    "codo",
                    110,
                    (180.0 - deflection) as f32,
                    radius,
                    connected_pipes(&p, p.node_by_code(&code).unwrap()).widest_drawn_pipe_m(),
                )
                .unwrap();
                for pipe in [format!("{code}-1"), format!("{code}-2")] {
                    let trim = offset_into(&p, &pipe, &code);
                    assert!(
                        (trim - f64::from(mouth)).abs() < 1e-6,
                        "{code} ({deflection}°, {radius:?}, turn {turn}, heading {heading}): \
                         {pipe} trimmed {trim:.4} m, its mouth {mouth:.4} m"
                    );
                }
                codes.push(code);
                i += 1;
            }
        }
    }
    let codes: Vec<&str> = codes.iter().map(String::as_str).collect();
    every_pipe_touches_its_fitting(&p, &codes);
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
    // Both reasons a cap has no mouth, each on its own: no leg to run along, no leg length.
    assert!(redes_core::parts::fitting_leg_directions("tapon", 180.0).is_empty());
    assert_eq!(
        redes_core::parts::fitting_leg_m("tapon", 110, 180.0, None, None),
        None
    );
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

/// Distance from `q` to the triangle `t` (closest point on a triangle, Ericson §5.1.5).
fn distance_to_triangle(q: [f64; 3], t: [[f64; 3]; 3]) -> f64 {
    let [a, b, c] = t;
    let (ab, ac, ap) = (sub3(b, a), sub3(c, a), sub3(q, a));
    let (d1, d2) = (dot3(ab, ap), dot3(ac, ap));
    let at = |p: [f64; 3]| dot3(sub3(q, p), sub3(q, p)).sqrt();
    let lerp =
        |p: [f64; 3], d: [f64; 3], s: f64| [p[0] + d[0] * s, p[1] + d[1] * s, p[2] + d[2] * s];
    if d1 <= 0.0 && d2 <= 0.0 {
        return at(a);
    }
    let bp = sub3(q, b);
    let (d3, d4) = (dot3(ab, bp), dot3(ac, bp));
    if d3 >= 0.0 && d4 <= d3 {
        return at(b);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        return at(lerp(a, ab, d1 / (d1 - d3)));
    }
    let cp = sub3(q, c);
    let (d5, d6) = (dot3(ab, cp), dot3(ac, cp));
    if d6 >= 0.0 && d5 <= d6 {
        return at(c);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        return at(lerp(a, ac, d2 / (d2 - d6)));
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && (d4 - d3) >= 0.0 && (d5 - d6) >= 0.0 {
        return at(lerp(b, sub3(c, b), (d4 - d3) / ((d4 - d3) + (d5 - d6))));
    }
    let denom = 1.0 / (va + vb + vc);
    let (v, w) = (vb * denom, vc * denom);
    at(lerp(lerp(a, ab, v), ac, w))
}

/// The solid angle the triangle `t` subtends at `q`, signed by its winding (Van Oosterom and
/// Strackee).
fn solid_angle(q: [f64; 3], t: [[f64; 3]; 3]) -> f64 {
    let [a, b, c] = t.map(|v| sub3(v, q));
    let [la, lb, lc] = [a, b, c].map(|v| dot3(v, v).sqrt());
    let turn = dot3(a, cross3(b, c));
    let base = la * lb * lc + dot3(a, b) * lc + dot3(a, c) * lb + dot3(b, c) * la;
    2.0 * turn.atan2(base)
}

/// Distance from `q` (the piece's frame) to the body of `m`: 0 inside it, else to its nearest
/// triangle. Inside is where its closed surface winds round `q` (the generalized winding number),
/// so a curved body (the torus of a bend) measures as well as the convex legs of a tee.
fn distance_to_body(m: &Mesh, q: [f64; 3]) -> f64 {
    let tris: Vec<[[f64; 3]; 3]> = m
        .tris
        .iter()
        .map(|t| t.p.map(|v| v.map(f64::from)))
        .collect();
    let winding =
        tris.iter().map(|t| solid_angle(q, *t)).sum::<f64>() / (4.0 * std::f64::consts::PI);
    if winding.abs() > 0.5 {
        return 0.0;
    }
    tris.iter()
        .map(|t| distance_to_triangle(q, *t))
        .fold(f64::MAX, f64::min)
}

/// Where the drawn axis of `link` ends at `node`, in the frame of the node's piece (its plan
/// position and its stored invert).
fn pipe_end_in_piece(p: &Project, link: &str, node: &str) -> [f64; 3] {
    let l = p.links.iter().find(|l| l.code == link).unwrap().clone();
    let n = p.node_by_code(node).unwrap();
    let mut axis = Vec::new();
    redes_core::pipe_layout::drawn_axis(p, &l, &Default::default(), &mut axis);
    let end = if l.from == n.id {
        axis[0]
    } else {
        *axis.last().unwrap()
    };
    [end.x - n.pos.x, end.y - n.pos.y, end.z - n.z_invert]
}

/// How far the drawn axis of `link` ends from the body of the fitting `code`, and the pipe's outer
/// radius.
fn pipe_gap(p: &Project, link: &str, code: &str) -> (f64, f64) {
    let l = p.links.iter().find(|l| l.code == link).unwrap();
    let end = pipe_end_in_piece(p, link, code);
    (
        distance_to_body(&mesh_of(p, code), end),
        l.diametro_exterior_m() * 0.5,
    )
}

/// Every pipe end that reaches a fitting of `fittings` touches its body: its axis ends no farther
/// from it than the pipe's outer radius, so no gap shows between them.
fn every_pipe_touches_its_fitting(p: &Project, fittings: &[&str]) {
    for code in fittings {
        let n = p.node_by_code(code).unwrap();
        let body = mesh_of(p, code);
        assert!(!body.part_breaks.is_empty(), "{code}: a body of parts");
        for l in p.tramos_de(n.id) {
            let (gap, radius) = pipe_gap(p, &l.code, code);
            assert!(
                gap <= radius,
                "{} ends {gap:.4} m from the body of {code}, more than its radius {radius:.4} m",
                l.code
            );
        }
    }
}

/// VR-05 (D45, H1 del adversario): a bend draws its declared angle even when its pipes turn
/// another one. A pipe along a leg stops at its mouth, as in a bend whose pipes agree with it; one
/// along no leg (more than `MOUTH_ALIGNMENT_DEG` off) runs to the centre, inside the body, as it did
/// before the mouths: trimmed at a mouth it does not point to it would stop short of the body
/// (0.099 m off a 45° bend whose pipes turn 90°, 0.049 m off a tee whose branch leaves at 60°).
/// Every pipe end of the test touches its body. Replaces `a_bend_whose_pipes_turn_another_angle_
/// still_trims_them_at_its_mouth`, of this same ticket, which asked the 90° pipe to stop at a
/// mouth it does not point to.
#[test]
fn a_pipe_along_no_leg_of_its_fitting_runs_into_its_body() {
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
    assert_eq!(offset_into(&p, "L4", "C2"), mouth);
    assert_eq!(
        offset_into(&p, "L1", "C1"),
        mouth,
        "along the bend's first leg"
    );
    assert_eq!(offset_into(&p, "L2", "C1"), 0.0, "45° off its second leg");

    // A tee whose branch leaves at 60° from its run, and a cross whose legs cross at 80°.
    let dn = [("diametro_nominal", 110.0)];
    let fitting_at = |p: &mut Project, ty: &str, code: &str, x: f64| {
        add(p, at(x, 0.0, node("comun.accesorio", ty, code, 0.0, &dn)))
    };
    let valve_at = |p: &mut Project, code: &str, x: f64, y: f64| {
        add(
            p,
            at(x, y, node("agua.valvula", "compuerta", code, 0.0, &[])),
        )
    };
    let tee = fitting_at(&mut p, "tee", "T1", 40.0);
    let (w, e) = (
        valve_at(&mut p, "V5", 30.0, 0.0),
        valve_at(&mut p, "V6", 50.0, 0.0),
    );
    let (c60, s60) = 60f64.to_radians().sin_cos();
    let branch = valve_at(&mut p, "V7", 40.0 + 10.0 * s60, 10.0 * c60);
    main_pipe(&mut p, "L5", w, tee, 110);
    main_pipe(&mut p, "L6", tee, e, 110);
    main_pipe(&mut p, "L7", tee, branch, 110);
    let tee_leg = offset_into(&p, "L5", "T1");
    assert!(tee_leg > 0.1);
    assert_eq!(offset_into(&p, "L6", "T1"), tee_leg);
    assert_eq!(offset_into(&p, "L7", "T1"), 0.0, "30° off the branch leg");

    let cross = fitting_at(&mut p, "cruz", "X1", 80.0);
    let (s80, c80) = 80f64.to_radians().sin_cos();
    let ends = [
        valve_at(&mut p, "V8", 70.0, 0.0),
        valve_at(&mut p, "V9", 90.0, 0.0),
        valve_at(&mut p, "V10", 80.0 + 10.0 * c80, 10.0 * s80),
        valve_at(&mut p, "V11", 80.0 - 10.0 * c80, -10.0 * s80),
    ];
    for (i, end) in ends.into_iter().enumerate() {
        main_pipe(&mut p, &format!("LX{i}"), cross, end, 110);
    }
    every_pipe_touches_its_fitting(&p, &["C1", "C2", "T1", "X1"]);
}

/// FIA (ADV-09-01, D83, decisión de Jonnathan del 18/12): a DN 110 bend that declares 135° while its
/// pipes turn 90° is drawn as declared, the same piece as a twin whose pipes turn its 135°; the
/// pipe along its first leg stops at its mouth, and the one along no leg reaches the declared
/// vertex, outside the curved body: the gap shows (0.107 m from the body, more than the pipe's
/// radius) and nothing is moved to close it. `validar` marks the angle (`angulo_codo`).
#[test]
fn a_pipe_along_no_leg_of_a_curved_bend_reaches_its_vertex_and_the_gap_shows() {
    let mut p = Project::new("codo", "EPSG:32717");
    let declared = [("diametro_nominal", 110.0), ("angulo", 135.0)];
    let bend = add(
        &mut p,
        at(
            0.0,
            0.0,
            node("comun.accesorio", "codo", "C1", 0.0, &declared),
        ),
    );
    let twin = add(
        &mut p,
        at(
            0.0,
            -40.0,
            node("comun.accesorio", "codo", "C2", 0.0, &declared),
        ),
    );
    let (s135, c135) = 135f64.to_radians().sin_cos();
    let mut valve = |code: &str, x: f64, y: f64| {
        add(
            &mut p,
            at(x, y, node("agua.valvula", "compuerta", code, 0.0, &[])),
        )
    };
    let (v1, v2, v3, v4) = (
        valve("V1", -10.0, 0.0),
        valve("V2", 0.0, 10.0),
        valve("V3", -10.0, -40.0),
        valve("V4", 10.0 * c135, -40.0 + 10.0 * s135),
    );
    main_pipe(&mut p, "L1", v1, bend, 110);
    main_pipe(&mut p, "L2", bend, v2, 110);
    main_pipe(&mut p, "L3", v3, twin, 110);
    main_pipe(&mut p, "L4", twin, v4, 110);

    let corners = |m: &Mesh| m.tris.iter().map(|t| t.p).collect::<Vec<_>>();
    assert_eq!(
        corners(&mesh_of(&p, "C1")),
        corners(&mesh_of(&p, "C2")),
        "the bend is its declared piece, whatever its pipes turn"
    );
    let mouth = offset_into(&p, "L3", "C2");
    assert!(mouth > 0.1, "a DN 110 bend's leg is {mouth} m");
    assert_eq!(offset_into(&p, "L4", "C2"), mouth);
    assert_eq!(offset_into(&p, "L1", "C1"), mouth, "along its first leg");
    assert_eq!(offset_into(&p, "L2", "C1"), 0.0, "45° off its second leg");

    let (gap, radius) = pipe_gap(&p, "L2", "C1");
    assert!(
        gap > radius && (gap - 0.107).abs() < 0.005,
        "L2 ends {gap:.4} m from the bend (its radius {radius:.4} m)"
    );
    every_pipe_touches_its_fitting(&p, &["C2"]);
    for (link, code) in [("L1", "C1"), ("L3", "C2"), ("L4", "C2")] {
        let (gap, radius) = pipe_gap(&p, link, code);
        assert!(gap <= radius, "{link} ends {gap:.4} m from {code}");
    }
}

/// VR-05: a pipe runs along a leg of its fitting within `MOUTH_ALIGNMENT_DEG` (4°): 3° off a
/// union it stops at the mouth, 5° off it runs to the centre.
#[test]
fn a_pipe_a_few_degrees_off_a_leg_stops_at_its_mouth() {
    let mut p = Project::new("union", "EPSG:32717");
    let dn = [("diametro_nominal", 110.0)];
    for (i, off_deg) in [3.0f64, 5.0].into_iter().enumerate() {
        let y = i as f64 * 20.0;
        let union = add(
            &mut p,
            at(
                0.0,
                y,
                node("comun.accesorio", "union", &format!("U{i}"), 0.0, &dn),
            ),
        );
        let west = add(
            &mut p,
            at(
                -10.0,
                y,
                node("agua.valvula", "compuerta", &format!("W{i}"), 0.0, &[]),
            ),
        );
        let (s, c) = off_deg.to_radians().sin_cos();
        let east = add(
            &mut p,
            at(
                10.0 * c,
                y + 10.0 * s,
                node("agua.valvula", "compuerta", &format!("E{i}"), 0.0, &[]),
            ),
        );
        main_pipe(&mut p, &format!("A{i}"), west, union, 110);
        main_pipe(&mut p, &format!("B{i}"), union, east, 110);
    }
    let mouth = offset_into(&p, "A0", "U0");
    assert!(mouth > 0.1);
    assert_eq!(offset_into(&p, "B0", "U0"), mouth, "3° off: at the mouth");
    assert_eq!(offset_into(&p, "A1", "U1"), mouth);
    assert_eq!(offset_into(&p, "B1", "U1"), 0.0, "5° off: at the centre");
    every_pipe_touches_its_fitting(&p, &["U0", "U1"]);
}

/// VR-05: a fitting with its DN but no axis to sit on (no `cota_eje`, no invert and pipes that
/// disagree on their height there) is drawn as the «sin dato» symbol, so its pipes, even along its
/// legs, run to its centre and not to a mouth it does not draw.
#[test]
fn a_fitting_without_an_axis_keeps_its_pipes_at_its_centre() {
    let mut p = Project::new("sin eje", "EPSG:32717");
    let mut union = node(
        "comun.accesorio",
        "union",
        "U1",
        0.0,
        &[("diametro_nominal", 110.0)],
    );
    union.sin_dato = vec![COTA_SOLERA.into()];
    let union = add(&mut p, union);
    let west = add(&mut p, node("agua.valvula", "compuerta", "V1", -10.0, &[]));
    let east = add(&mut p, node("agua.valvula", "compuerta", "V2", 10.0, &[]));
    pipe(&mut p, "L1", west, union, 110, 100.0, None);
    pipe(&mut p, "L2", union, east, 110, 101.0, None);
    assert!(is_flat_symbol(&mesh_of(&p, "U1")), "the «sin dato» symbol");
    assert_eq!(offset_into(&p, "L1", "U1"), 0.0);
    assert_eq!(offset_into(&p, "L2", "U1"), 0.0);
}

/// VR-05 (H2 del adversario): a pipe whose first run rises straight up from a bend has no direction
/// in plan there, so it starts at the bend's centre and not 0.45 of the way up its riser.
#[test]
fn a_pipe_rising_straight_from_a_bend_starts_at_its_centre() {
    let mut p = Project::new("codo", "EPSG:32717");
    let dn = [("diametro_nominal", 110.0), ("angulo", 90.0)];
    let bend = add(
        &mut p,
        at(500.0, 0.0, node("comun.accesorio", "codo", "C1", 0.0, &dn)),
    );
    let west = add(
        &mut p,
        at(
            490.0,
            0.0,
            node("agua.valvula", "compuerta", "V1", 0.0, &[]),
        ),
    );
    let east = add(
        &mut p,
        at(
            505.0,
            0.0,
            node("agua.valvula", "compuerta", "V2", 0.0, &[]),
        ),
    );
    main_pipe(&mut p, "L1", west, bend, 110);
    main_pipe(&mut p, "L2", bend, east, 110);
    let riser = p.links.iter_mut().find(|l| l.code == "L2").unwrap();
    riser.path = vec![
        P3::new(500.0, 0.0, 100.0),
        P3::new(500.0, 0.0, 101.0),
        P3::new(505.0, 0.0, 101.0),
    ];
    assert_eq!(offset_into(&p, "L2", "C1"), 0.0);
    // The rise over the trim would also keep it at the centre (ADV2-01); the fitting itself gives
    // no mouth to a pipe without a direction in plan.
    let c1 = p.node_by_code("C1").unwrap();
    let riser = p.links.iter().find(|l| l.code == "L2").unwrap();
    let toward = redes_core::piece_inputs::pipe_direction_at(riser, c1.id);
    let pipes = redes_core::piece_inputs::connected_pipes(&p, c1);
    assert_eq!(
        redes_core::piece_inputs::fallback_fitting_mouth_m(c1, pipes, toward),
        None
    );
    let start = pipe_end_in_piece(&p, "L2", "C1");
    assert!(start[2].abs() < 1e-9, "the riser starts {} m up", start[2]);
    every_pipe_touches_its_fitting(&p, &["C1"]);
}

/// VR-05 (ADV2-01 del adversario): a riser that leans a little in plan points along a leg of the
/// bend, but trimmed at its mouth it would start 0.45 m up its riser, 0.38 m off the body. It rises
/// more over the trim than its outer diameter, so it starts at the bend's centre, as a riser
/// straight up does (H2).
#[test]
fn a_pipe_rising_almost_straight_from_a_bend_starts_at_its_centre() {
    for (i, lean_m) in [1e-4, 1e-2].into_iter().enumerate() {
        let mut p = Project::new("codo", "EPSG:32717");
        let dn = [("diametro_nominal", 110.0), ("angulo", 90.0)];
        let bend = add(
            &mut p,
            at(500.0, 0.0, node("comun.accesorio", "codo", "C1", 0.0, &dn)),
        );
        let west = add(
            &mut p,
            at(
                490.0,
                0.0,
                node("agua.valvula", "compuerta", "V1", 0.0, &[]),
            ),
        );
        let north = add(
            &mut p,
            at(
                500.0,
                5.0,
                node("agua.valvula", "compuerta", "V2", 0.0, &[]),
            ),
        );
        main_pipe(&mut p, "L1", west, bend, 110);
        main_pipe(&mut p, "L2", bend, north, 110);
        let riser = p.links.iter_mut().find(|l| l.code == "L2").unwrap();
        riser.path = vec![
            P3::new(500.0, 0.0, 100.0),
            P3::new(500.0, lean_m, 101.0),
            P3::new(500.0, 5.0, 101.0),
        ];
        assert!(
            offset_into(&p, "L1", "C1") > 0.1,
            "case {i}: L1 at its mouth"
        );
        assert_eq!(
            offset_into(&p, "L2", "C1"),
            0.0,
            "case {i}: leaning {lean_m} m"
        );
        every_pipe_touches_its_fitting(&p, &["C1"]);
    }
}

/// VR-05 (ADV2-02 del adversario): a pipe along a leg of a union is trimmed at its mouth while it
/// rises over the trim no more than its outer diameter, so its end still touches the leg; a
/// steeper one runs to the centre. DN 110 at 30 % and 50 % and DN 20 at 25 % stop at the mouth
/// (DN 20 at 30 % rises exactly its diameter, 0.036 m, so it is left out); DN 110 at 100 % and
/// DN 20 at 60 % would stop 0.17 m and 0.05 m off the body, and run to the centre.
#[test]
fn a_steep_pipe_along_a_leg_runs_to_the_centre_and_a_gentle_one_stops_at_the_mouth() {
    let cases = [
        (110u32, 0.3, true),
        (110, 0.5, true),
        (110, 1.0, false),
        (20, 0.25, true),
        (20, 0.6, false),
    ];
    let mut p = Project::new("pendiente", "EPSG:32717");
    let mut unions = Vec::new();
    for (i, (dn, slope, at_mouth)) in cases.into_iter().enumerate() {
        let y = i as f64 * 20.0;
        let code = format!("U{i}");
        let union = add(
            &mut p,
            at(
                0.0,
                y,
                node(
                    "comun.accesorio",
                    "union",
                    &code,
                    0.0,
                    &[("diametro_nominal", f64::from(dn))],
                ),
            ),
        );
        let west = add(
            &mut p,
            at(
                -10.0,
                y,
                node("agua.valvula", "compuerta", &format!("W{i}"), 0.0, &[]),
            ),
        );
        let east = add(
            &mut p,
            at(
                10.0,
                y,
                node("agua.valvula", "compuerta", &format!("E{i}"), 0.0, &[]),
            ),
        );
        main_pipe(&mut p, &format!("A{i}"), west, union, dn);
        main_pipe(&mut p, &format!("B{i}"), union, east, dn);
        let steep = p
            .links
            .iter_mut()
            .find(|l| l.code == format!("B{i}"))
            .unwrap();
        steep.path[1].z += slope * 10.0;
        let mouth = offset_into(&p, &format!("A{i}"), &code);
        assert!(mouth > 0.1, "{code}: the level pipe at the mouth");
        let expected = if at_mouth { mouth } else { 0.0 };
        assert_eq!(
            offset_into(&p, &format!("B{i}"), &code),
            expected,
            "DN {dn} at {slope}"
        );
        unions.push(code);
    }
    let unions: Vec<&str> = unions.iter().map(String::as_str).collect();
    every_pipe_touches_its_fitting(&p, &unions);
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
