//! `redes.catalogo/1` (D22, F20-00a): the demo catalogues validate, an incomplete one names the
//! field and the DN, incoherent numbers are rejected and never corrected, and the project keeps
//! one catalogue per network and material.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};

use redes_core::catalogue::{
    Assignment, BendRadius, Gap, Material, Measure, Network, catalogue_of_link, catalogue_of_node,
    flange_entry, import_catalogue, import_catalogue_text, parse_catalogue, pipe_entry,
};
use redes_core::model::Project;
use serde_json::{Value, json};

fn demo(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos")
        .join(name)
}

const PVC: &str = "pvc-plastigama-presion-ec.catalogo.json";
const PEAD: &str = "pead-pavco-ntp-iso-4427.catalogo.json";

fn demo_json(name: &str) -> Value {
    serde_json::from_str(&std::fs::read_to_string(demo(name)).unwrap()).unwrap()
}

fn error_of(v: &Value) -> String {
    parse_catalogue(&v.to_string())
        .expect_err("must be rejected")
        .to_string()
}

fn tempfile(name: &str, v: &Value) -> PathBuf {
    let d = scratch_dir("catalogo");
    let path = d.join(name);
    std::fs::write(&path, v.to_string()).unwrap();
    path
}

#[test]
fn both_demo_catalogues_validate_with_their_published_values() {
    let pvc = parse_catalogue(&demo_json(PVC).to_string()).unwrap();
    assert_eq!(pvc.material, Material::Pvc);
    let s10_110 = pvc
        .pipes
        .iter()
        .find(|p| p.dn == 110.0 && p.class.starts_with("S 10"))
        .unwrap();
    assert_eq!(s10_110.wall_mm, Measure::Value(5.3));
    assert_eq!(s10_110.inside_diameter_mm, Measure::Value(99.4));
    assert_eq!(
        s10_110.sdr,
        Measure::Gap(Gap::NotPublished),
        "the sheet gives S, not SDR"
    );
    assert!(pvc.fittings.iter().any(|f| f.angle_deg == Some(45.0)));

    let pead = parse_catalogue(&demo_json(PEAD).to_string()).unwrap();
    assert_eq!(pead.material, Material::Hdpe);
    let sdr17_110 = pead
        .pipes
        .iter()
        .find(|p| p.dn == 110.0 && p.sdr == Measure::Value(17.0))
        .unwrap();
    assert_eq!(sdr17_110.wall_mm, Measure::Value(6.6));
    assert_eq!(
        sdr17_110.min_bend_radius,
        BendRadius::TimesOutsideDiameter { times_od: 27.0 },
        "kept as the sheet publishes it, not multiplied out"
    );
    assert!(pead.fittings.is_empty());
}

#[test]
fn every_missing_pipe_field_is_named_with_its_dn() {
    for field in [
        "dn",
        "clase",
        "diametro_exterior_mm",
        "diametro_interior_mm",
        "espesor_mm",
        "sdr",
        "serie_s",
        "pn_bar",
        "longitud_m",
        "juntas",
        "deflexion_junta_grados",
        "radio_curvatura_min",
        "referencia",
    ] {
        let mut v = demo_json(PVC);
        let pipe = v["tubos"][9].as_object_mut().unwrap();
        assert_eq!(pipe["dn"], 110);
        pipe.remove(field);
        let err = error_of(&v);
        assert!(err.starts_with("E_CATALOGO_FALTA:"), "{field}: {err}");
        assert!(err.contains(&format!("falta `{field}`")), "{field}: {err}");
        assert!(err.contains("tubos[9]"), "{field}: {err}");
        if field != "dn" {
            assert!(err.contains("DN 110"), "{field}: {err}");
        }
    }
}

#[test]
fn null_or_empty_counts_as_missing_and_all_gaps_are_listed() {
    let mut v = demo_json(PEAD);
    v["tubos"][0]["espesor_mm"] = Value::Null;
    v["tubos"][3]["referencia"] = json!("  ");
    v["fuente"].as_object_mut().unwrap().remove("edicion");
    v.as_object_mut().unwrap().remove("norma");
    let err = error_of(&v);
    assert!(err.starts_with("E_CATALOGO_FALTA: 4 "), "{err}");
    for part in [
        "falta `norma`",
        "falta `fuente.edicion`",
        "tubos[0] (DN 63, PE 100 SDR 11 (S 5, PN 16)): falta `espesor_mm`",
        "tubos[3] (DN 90, PE 100 SDR 17 (S 8, PN 10)): falta `referencia`",
    ] {
        assert!(err.contains(part), "{part}: {err}");
    }
}

#[test]
fn fittings_need_ports_insertion_and_an_elbow_its_angle() {
    let mut v = demo_json(PVC);
    v["accesorios"][0]
        .as_object_mut()
        .unwrap()
        .remove("angulo_grados");
    v["accesorios"][2]["bocas"][1]
        .as_object_mut()
        .unwrap()
        .remove("insercion_mm");
    let err = error_of(&v);
    assert!(err.starts_with("E_CATALOGO_FALTA: 2 "), "{err}");
    assert!(
        err.contains("accesorios[0] (codo DN 63×63): falta `angulo_grados`"),
        "{err}"
    );
    assert!(
        err.contains("accesorios[2] (tee DN 63×63×63): bocas[1]: falta `insercion_mm`"),
        "{err}"
    );
}

#[test]
fn a_whole_missing_list_is_missing_but_an_empty_fittings_list_is_declared() {
    let mut v = demo_json(PEAD);
    v.as_object_mut().unwrap().remove("accesorios");
    assert!(error_of(&v).contains("falta `accesorios`"));
    v["accesorios"] = json!([]);
    assert!(parse_catalogue(&v.to_string()).is_ok());
}

#[test]
fn incoherent_numbers_are_rejected_not_corrected() {
    let mut v = demo_json(PVC);
    v["tubos"][0]["diametro_interior_mm"] = json!(63.0);
    let err = error_of(&v);
    assert!(err.starts_with("E_CATALOGO_VALOR:"), "{err}");
    assert!(err.contains("no cabe en el exterior"), "{err}");

    let mut v = demo_json(PVC);
    v["tubos"][1]["espesor_mm"] = json!(31.5);
    assert!(error_of(&v).contains("espesor 31.5 mm no cabe"));

    let mut v = demo_json(PVC);
    v["tubos"][1]["pn_bar"] = json!(0);
    assert!(error_of(&v).contains("`pn_bar` = 0 no es positivo"));

    let mut v = demo_json(PVC);
    v["accesorios"][2]["bocas"].as_array_mut().unwrap().pop();
    let err = error_of(&v);
    assert!(err.contains("tiene 2 boca(s) y un tee tiene 3"), "{err}");
}

#[test]
fn values_outside_the_closed_lists_are_e_catalogo_valor() {
    let mut v = demo_json(PVC);
    v["material"] = json!("PVC-U");
    assert!(error_of(&v).starts_with("E_CATALOGO_VALOR:"));
    let mut v = demo_json(PVC);
    v["tubos"][0]["espesor_mm"] = json!("aprox. 2");
    assert!(error_of(&v).starts_with("E_CATALOGO_VALOR:"));
}

#[test]
fn a_repeated_dn_and_class_is_a_duplicate() {
    let mut v = demo_json(PEAD);
    let first = v["tubos"][0].clone();
    v["tubos"].as_array_mut().unwrap().push(first);
    let err = error_of(&v);
    assert!(err.starts_with("E_CATALOGO_DUPLICADO:"), "{err}");
    assert!(err.contains("DN 63"), "{err}");
}

#[test]
fn foreign_fields_and_other_versions_are_refused() {
    let mut v = demo_json(PVC);
    v["tubos"][0]["peso_kg_m"] = json!(0.5);
    assert!(error_of(&v).starts_with("E_FMT_CAMPO:"));
    let mut v = demo_json(PVC);
    v["schema"] = json!("redes.catalogo/2");
    assert!(error_of(&v).starts_with("E_FMT_VERSION:"));
    let mut v = demo_json(PVC);
    v["schema"] = json!("redes.plan/1");
    assert!(error_of(&v).starts_with("E_FMT_UNSUPPORTED:"));
}

#[test]
fn the_project_keeps_one_catalogue_per_network_and_material_with_its_source() {
    let mut p = Project::new("t", "EPSG:32717");
    let rep = import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &demo(PVC),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    assert!(!rep.reemplaza);
    assert_eq!(rep.tubos, 16);
    assert_eq!(rep.sin_dato["sdr"], 16, "declared gaps are reported");
    import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &demo(PEAD),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &demo(PVC),
        Network::Saneamiento,
        Assignment::Red,
    )
    .unwrap();
    assert_eq!(p.catalogos.len(), 3);
    assert_eq!(
        p.fuentes.iter().filter(|f| f.formato == "catalogo").count(),
        3
    );

    // F15-08: a catalogue already read goes in as text; `origin` only names it.
    let mut other = demo_json(PVC);
    other["fabricante"] = json!("Otro fabricante");
    let rep = import_catalogue_text(
        &mut p,
        &other.to_string(),
        Path::new("entrega/otro.json"),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    assert!(rep.reemplaza, "same network and material: replaced");
    assert!(
        p.fuentes.iter().any(|f| f.archivo == "otro.json"),
        "the source names the origin's file, not its folder (D86)"
    );
    assert_eq!(p.catalogos.len(), 3);
    let water_pvc = p
        .catalogos
        .iter()
        .find(|c| c.red == Network::Agua && c.material() == Material::Pvc)
        .unwrap();
    assert_eq!(water_pvc.catalogo.manufacturer, "Otro fabricante");

    let path = scratch_dir("catalogo").join("catalogo.redes");
    redes_core::project_io::save(&p, &path).unwrap();
    let back = redes_core::project_io::load(&path).unwrap();
    assert_eq!(back.catalogos, p.catalogos);
    let _ = std::fs::remove_file(path);
}

#[test]
fn a_rejected_catalogue_leaves_the_project_untouched() {
    let mut p = Project::new("t", "EPSG:32717");
    let mut v = demo_json(PVC);
    v["tubos"][0].as_object_mut().unwrap().remove("espesor_mm");
    let before = p.revision;
    assert!(
        import_catalogue(
            &mut p,
            &redes_core::sources::FuentesDisco,
            &tempfile("roto.json", &v),
            Network::Agua,
            Assignment::Red
        )
        .is_err()
    );
    assert!(p.catalogos.is_empty() && p.fuentes.is_empty());
    assert_eq!(p.revision, before);
}

// ---------------------------------------------------------------------------------------------
// F20-00e: a catalogue per zone and per link; the wall or the bore is mandatory.

#[test]
fn a_catalogue_with_neither_wall_nor_bore_fails_saying_what_is_missing() {
    let mut v = demo_json(PEAD);
    assert_eq!(v["tubos"][4]["dn"], 110);
    assert_eq!(v["tubos"][4]["diametro_interior_mm"], "no_publicado");
    v["tubos"][4]["espesor_mm"] = json!("no_publicado");
    let err = error_of(&v);
    assert!(err.starts_with("E_CATALOGO_FALTA:"), "{err}");
    assert!(err.contains("tubos[4] (DN 110"), "{err}");
    assert!(
        err.contains("`espesor_mm` y `diametro_interior_mm` declarados sin dato"),
        "{err}"
    );

    let mut only_bore = demo_json(PVC);
    only_bore["tubos"][0]["espesor_mm"] = json!("no_publicado");
    assert!(
        parse_catalogue(&only_bore.to_string()).is_ok(),
        "the bore alone is enough"
    );
}

const E0: f64 = 760_000.0;
const N0: f64 = 9_796_000.0;

/// Four fittings in a row joined by three water links: TB-01 and TB-03 of PVC, TB-02 of PEAD.
fn row_of_links(zones: Value) -> Project {
    let node = |code: &str, i: f64, material: &str| {
        json!({ "tipo": "nodo", "codigo": code, "familia": "comun.accesorio", "subtipo": "union",
                "e": E0 + 100.0 * i, "n": N0, "cota": 2500.0,
                "attrs": { "material": material, "diametro_nominal": 110.0 } })
    };
    let link = |code: &str, from: &str, to: &str, material: &str, class: &str| {
        json!({ "tipo": "arco", "codigo": code, "familia": "agua.tuberia", "desde": from,
                "hasta": to, "diametro_mm": 110,
                "attrs": { "material": material, "clase_tuberia": class } })
    };
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "fila", "crs": "EPSG:32717" },
        "objetos": [
            node("U1", 0.0, "PVC"), node("U2", 1.0, "PVC"), node("U3", 2.0, "PEAD"),
            node("U4", 3.0, "PVC"),
            link("TB-01", "U1", "U2", "PVC", PVC_CLASS),
            link("TB-02", "U2", "U3", "PEAD", PEAD_CLASS),
            link("TB-03", "U3", "U4", "PVC", PVC_CLASS),
        ],
        "zonas": zones,
    });
    let mut p = Project::new("fila", "EPSG:32717");
    let path = tempfile("plan.json", &plan);
    let rep =
        redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &path).unwrap();
    assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
    p
}

const PVC_CLASS: &str = "S 16 (0,80 MPa)";
const PEAD_CLASS: &str = "PE 100 SDR 11 (S 5, PN 16)";

/// The PVC demo catalogue under another manufacturer's name.
fn pvc_by(manufacturer: &str) -> PathBuf {
    let mut v = demo_json(PVC);
    v["fabricante"] = json!(manufacturer);
    tempfile("pvc.json", &v)
}

fn assign(p: &mut Project, file: &Path, assignment: Assignment) {
    import_catalogue(
        p,
        &redes_core::sources::FuentesDisco,
        file,
        Network::Agua,
        assignment,
    )
    .unwrap();
}

fn tramos(codes: &[&str]) -> Assignment {
    Assignment::Tramos {
        codigos: codes.iter().map(|c| c.to_string()).collect(),
    }
}

fn zona(name: &str) -> Assignment {
    Assignment::Zona { zona: name.into() }
}

fn first_word(s: &str) -> String {
    s.split_whitespace().next().unwrap_or_default().to_string()
}

/// Manufacturer (its first word) and level of the catalogue a link is drawn with.
fn catalogue_of(p: &Project, code: &str) -> (String, String) {
    let link = p.link_by_code(code).unwrap();
    let c = catalogue_of_link(p, link).unwrap();
    (first_word(&c.catalogo.manufacturer), c.asignacion.label())
}

#[test]
fn an_hdpe_link_inside_a_pvc_network_takes_its_hdpe_catalogue() {
    let mut p = row_of_links(json!([]));
    assign(&mut p, &demo(PVC), Assignment::Red);
    let tb02 = p.link_by_code("TB-02").unwrap();
    assert!(
        catalogue_of_link(&p, tb02)
            .unwrap_err()
            .contains("no tiene catálogo de agua para el material «PEAD»")
    );

    assign(&mut p, &demo(PEAD), tramos(&["tb-02"]));
    assert_eq!(catalogue_of(&p, "TB-02"), ("Pavco".into(), "tramo".into()));
    assert_eq!(
        catalogue_of(&p, "TB-01"),
        ("Plastigama".into(), "red y material".into())
    );
    let tb02 = p.link_by_code("TB-02").unwrap();
    let row = pipe_entry(catalogue_of_link(&p, tb02).unwrap(), 110, Some(PEAD_CLASS));
    assert!(row.unwrap().source_line().starts_with("catálogo Pavco"));

    let mut other = demo_json(PEAD);
    other["fabricante"] = json!("OtroPEAD");
    assign(
        &mut p,
        &tempfile("otro-pead.json", &other),
        tramos(&["TB-02"]),
    );
    assert_eq!(catalogue_of(&p, "TB-02").0, "OtroPEAD");
    assert_eq!(
        p.catalogos.len(),
        2,
        "the link left its first catalogue, which assigned nothing else"
    );

    let mut changed = p.clone();
    let i = changed
        .links
        .iter()
        .position(|l| l.code == "TB-02")
        .unwrap();
    changed.links[i].attrs.insert(
        "material".into(),
        redes_core::families::Value::Text("PVC".into()),
    );
    let why = catalogue_of_link(&changed, &changed.links[i]).unwrap_err();
    assert!(
        why.contains("no se corrige"),
        "reported, not overridden: {why}"
    );
}

#[test]
fn a_zone_assignment_changes_the_catalogue_of_its_links() {
    let around_tb01 = [
        [E0 - 10.0, N0 - 10.0],
        [E0 + 110.0, N0 - 10.0],
        [E0 + 110.0, N0 + 10.0],
        [E0 - 10.0, N0 + 10.0],
    ];
    let mut p = row_of_links(json!([
        { "nombre": "Alta", "codigos": ["TB-03"] },
        { "nombre": "Sector", "poligono": around_tb01 },
    ]));
    assert_eq!(p.zonas.len(), 2);
    assign(&mut p, &demo(PVC), Assignment::Red);
    assign(&mut p, &pvc_by("DeAlta"), zona("Alta"));
    assert_eq!(
        catalogue_of(&p, "TB-03"),
        ("DeAlta".into(), "zona «Alta»".into())
    );
    assert_eq!(catalogue_of(&p, "TB-01").0, "Plastigama");

    assign(&mut p, &pvc_by("DeSector"), zona("Sector"));
    assert_eq!(
        catalogue_of(&p, "TB-01"),
        ("DeSector".into(), "zona «Sector»".into()),
        "the polygon holds the whole link"
    );
    let tb02 = p.link_by_code("TB-02").unwrap();
    assert!(
        catalogue_of_link(&p, tb02).unwrap_err().contains("«PEAD»"),
        "a zone's PVC catalogue is not given to a PEAD link"
    );
}

#[test]
fn a_link_assignment_beats_its_zone_and_the_zone_beats_the_network() {
    let mut p = row_of_links(json!([
        { "nombre": "Alta", "codigos": ["TB-01", "TB-03", "U4"] },
    ]));
    assign(&mut p, &pvc_by("Red"), Assignment::Red);
    assign(&mut p, &pvc_by("Zona"), zona("Alta"));
    assign(&mut p, &pvc_by("Tramo"), tramos(&["TB-03"]));
    assert_eq!(catalogue_of(&p, "TB-03"), ("Tramo".into(), "tramo".into()));
    assert_eq!(
        catalogue_of(&p, "TB-01"),
        ("Zona".into(), "zona «Alta»".into())
    );
    let u4 = p.node_by_code("U4").unwrap();
    let fitting = catalogue_of_node(&p, u4).unwrap();
    assert_eq!(
        fitting.catalogo.manufacturer, "Zona",
        "fittings follow the same order"
    );
    let u1 = p.node_by_code("U1").unwrap();
    assert_eq!(
        catalogue_of_node(&p, u1).unwrap().catalogo.manufacturer,
        "Red"
    );
}

#[test]
fn a_link_in_two_zones_with_catalogues_is_not_settled_by_the_app() {
    let mut p = row_of_links(json!([
        { "nombre": "A", "codigos": ["TB-01"] },
        { "nombre": "B", "codigos": ["TB-01"] },
    ]));
    assign(&mut p, &pvc_by("De A"), zona("A"));
    assign(&mut p, &pvc_by("De B"), zona("B"));
    let tb01 = p.link_by_code("TB-01").unwrap();
    let why = catalogue_of_link(&p, tb01).unwrap_err();
    assert!(why.contains("varias zonas"), "{why}");
}

#[test]
fn an_assignment_that_does_not_fit_the_project_is_refused() {
    let mut p = row_of_links(json!([{ "nombre": "Alta", "codigos": ["TB-03"] }]));
    let refused = |p: &mut Project, file: &Path, a: Assignment| {
        let before = p.revision;
        let err = import_catalogue(
            p,
            &redes_core::sources::FuentesDisco,
            file,
            Network::Agua,
            a,
        )
        .unwrap_err();
        assert!(
            err.to_string().starts_with("E_CATALOGO_ASIGNACION:"),
            "{err}"
        );
        assert_eq!(p.revision, before, "nothing assigned");
        err
    };
    assert!(
        refused(&mut p, &demo(PVC), zona("Baja"))
            .to_string()
            .contains("zonas: Alta")
    );
    assert!(
        refused(&mut p, &demo(PVC), tramos(&["TB-02"]))
            .to_string()
            .contains("declara material «PEAD»")
    );
    assert!(
        refused(&mut p, &demo(PVC), tramos(&["TB-99"]))
            .to_string()
            .contains("TB-99 no existe")
    );
    let err = import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &demo(PVC),
        Network::Saneamiento,
        tramos(&["TB-01"]),
    )
    .unwrap_err();
    assert!(
        err.to_string().contains("no es de la red de saneamiento"),
        "{err}"
    );
    assert!(p.catalogos.is_empty());
}

/// The row-of-links plan with the given zones and extra object fields, written beside a copy of
/// the demo catalogues so that the plan can name them by a relative path.
fn plan_naming_catalogues(zones: Value, named: &[(&str, &str)]) -> PathBuf {
    let dir = scratch_dir("plan-catalogo");
    std::fs::create_dir_all(dir.join("cat")).unwrap();
    for name in [PVC, PEAD] {
        std::fs::copy(demo(name), dir.join("cat").join(name)).unwrap();
    }
    let mut objects = Vec::new();
    for (i, (code, material)) in [("U1", "PVC"), ("U2", "PVC"), ("U3", "PEAD"), ("U4", "PVC")]
        .iter()
        .enumerate()
    {
        objects.push(
            json!({ "tipo": "nodo", "codigo": code, "familia": "comun.accesorio",
            "subtipo": "union", "e": E0 + 100.0 * i as f64, "n": N0, "cota": 2500.0,
            "attrs": { "material": material, "diametro_nominal": 110.0 } }),
        );
    }
    for (code, from, to, material, class) in [
        ("TB-01", "U1", "U2", "PVC", PVC_CLASS),
        ("TB-02", "U2", "U3", "PEAD", PEAD_CLASS),
        ("TB-03", "U3", "U4", "PVC", PVC_CLASS),
    ] {
        objects.push(
            json!({ "tipo": "arco", "codigo": code, "familia": "agua.tuberia",
            "desde": from, "hasta": to, "diametro_mm": 110,
            "attrs": { "material": material, "clase_tuberia": class } }),
        );
    }
    for (code, file) in named {
        let o = objects.iter_mut().find(|o| o["codigo"] == *code).unwrap();
        o["catalogo"] = json!(file);
    }
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "fila", "crs": "EPSG:32717" },
        "objetos": objects,
        "zonas": zones,
    });
    let path = dir.join("plan.json");
    std::fs::write(&path, plan.to_string()).unwrap();
    path
}

#[test]
fn a_plan_naming_catalogues_gives_the_project_the_cli_would() {
    let pvc = format!("cat/{PVC}");
    let pead = format!("cat/{PEAD}");
    let zones = json!([
        { "nombre": "Alta", "codigos": ["TB-01", "TB-03"],
          "catalogos": [{ "archivo": pvc, "red": "agua" }] },
    ]);
    let plan = plan_naming_catalogues(zones.clone(), &[("TB-02", &pead), ("U3", &pead)]);
    let mut by_plan = Project::new("fila", "EPSG:32717");
    let rep =
        redes_core::ingest::import_plan(&mut by_plan, &redes_core::sources::FuentesDisco, &plan)
            .unwrap();
    assert_eq!(rep.catalogos, 2, "{:?}", rep.avisos);

    let bare = zones
        .as_array()
        .unwrap()
        .iter()
        .map(|z| json!({ "nombre": z["nombre"], "codigos": z["codigos"] }))
        .collect::<Vec<_>>();
    let plain = plan_naming_catalogues(json!(bare), &[]);
    // The codes go in the order the plan lists its objects (U3, a node, before TB-02).
    let mut by_cli = Project::new("fila", "EPSG:32717");
    redes_core::ingest::import_plan(&mut by_cli, &redes_core::sources::FuentesDisco, &plain)
        .unwrap();
    let dir = plan.parent().unwrap();
    import_catalogue(
        &mut by_cli,
        &redes_core::sources::FuentesDisco,
        &dir.join(&pvc),
        Network::Agua,
        zona("Alta"),
    )
    .unwrap();
    import_catalogue(
        &mut by_cli,
        &redes_core::sources::FuentesDisco,
        &dir.join(&pead),
        Network::Agua,
        tramos(&["U3", "TB-02"]),
    )
    .unwrap();

    assert_eq!(by_plan.catalogos, by_cli.catalogos);
    assert_eq!(by_plan.zonas, by_cli.zonas);
    assert_eq!(
        catalogue_of(&by_plan, "TB-02"),
        ("Pavco".into(), "tramo".into())
    );
    assert_eq!(
        catalogue_of(&by_plan, "TB-01"),
        ("Plastigama".into(), "zona «Alta»".into())
    );
}

#[test]
fn a_catalogue_the_plan_cannot_use_fails_the_plan_and_imports_nothing() {
    let cases = [
        (
            json!([{ "nombre": "Alta", "codigos": ["TB-01"],
                     "catalogos": [{ "archivo": "cat/no-existe.json", "red": "agua" }] }]),
            Vec::new(),
            "E_IO_NOT_FOUND",
        ),
        (
            json!([]),
            vec![("TB-02", format!("cat/{PVC}"))],
            "E_CATALOGO_ASIGNACION",
        ),
        (
            json!([{ "nombre": "Alta", "codigos": ["TB-01"],
                     "catalogos": [{ "archivo": "plan.json", "red": "agua" }] }]),
            Vec::new(),
            "E_FMT_UNSUPPORTED",
        ),
    ];
    for (zones, named, code) in cases {
        let named: Vec<(&str, &str)> = named.iter().map(|(c, f)| (*c, f.as_str())).collect();
        let plan = plan_naming_catalogues(zones, &named);
        let mut p = Project::new("fila", "EPSG:32717");
        let before = serde_json::to_value(&p).unwrap();
        let err =
            redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &plan)
                .unwrap_err();
        assert!(err.to_string().starts_with(code), "{code}: {err}");
        assert_eq!(
            serde_json::to_value(&p).unwrap(),
            before,
            "nothing imported: {err}"
        );
    }
}

#[test]
fn zones_travel_in_the_dxf_and_come_back_the_same() {
    let around_tb01 = [
        [E0 - 10.0, N0 - 10.0],
        [E0 + 110.0, N0 - 10.0],
        [E0 + 110.0, N0 + 10.5],
        [E0 - 10.0, N0 + 10.0],
    ];
    let p = row_of_links(json!([
        { "nombre": "Alta | «norte»", "codigos": ["TB-03", "U4"] },
        { "nombre": "Sector", "poligono": around_tb01 },
    ]));
    let dxf = scratch_dir("zonas").join("zonas.dxf");
    redes_core::export::export_dxf(&p, &dxf).unwrap();
    let mut back = Project::new("vuelta", "EPSG:32717");
    let rep = redes_core::ingest::import_dxf(&mut back, &redes_core::sources::FuentesDisco, &dxf)
        .unwrap();
    assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
    assert_eq!(back.zonas, p.zonas);
}

fn findings(p: &Project, rule: &str) -> Vec<redes_core::validar::Hallazgo> {
    let only = [rule];
    redes_core::validar::validar(p, &Default::default(), Some(&only)).hallazgos
}

#[test]
fn validar_reports_a_link_in_two_zones_with_catalogues_of_one_material() {
    let mut p = row_of_links(json!([
        { "nombre": "A", "codigos": ["TB-01", "TB-03"] },
        { "nombre": "B", "codigos": ["TB-01"] },
    ]));
    assign(&mut p, &pvc_by("De A"), zona("A"));
    assert!(findings(&p, "zona_catalogo_doble").is_empty());
    assign(&mut p, &pvc_by("De B"), zona("B"));
    let found = findings(&p, "zona_catalogo_doble");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].objetos, ["TB-01"]);
    assert!(
        found[0].mensaje.contains("«A» y «B»"),
        "{}",
        found[0].mensaje
    );
    let [e, n] = found[0].ubicacion.expect("navigable");
    assert!((e - (E0 + 50.0)).abs() < 1e-6 && (n - N0).abs() < 1e-6);
}

#[test]
fn validar_reports_a_link_that_crosses_the_edge_of_a_polygon_zone() {
    let up_to_middle_of_tb02 = [
        [E0 - 10.0, N0 - 10.0],
        [E0 + 150.0, N0 - 10.0],
        [E0 + 150.0, N0 + 10.0],
        [E0 - 10.0, N0 + 10.0],
    ];
    let p = row_of_links(json!([{ "nombre": "Sector", "poligono": up_to_middle_of_tb02 }]));
    let found = findings(&p, "zona_borde");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].objetos, ["TB-02"]);
    assert_eq!(found[0].ubicacion, Some([E0 + 150.0, N0]));
    assert!(found[0].mensaje.contains("«Sector»"));
    let tb02 = p.link_by_code("TB-02").unwrap();
    let member = redes_core::zone::Member::of_link(tb02);
    assert!(
        !p.zonas[0].contains(&member),
        "membership is still the whole path"
    );
}

#[test]
fn the_plan_declares_zones_by_codes_or_polygon_and_never_both() {
    let plan = |zones: Value| {
        let v = json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "z", "crs": "EPSG:32717" },
            "objetos": [],
            "zonas": zones,
        });
        let mut p = Project::new("z", "EPSG:32717");
        let path = tempfile("zonas.json", &v);
        redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &path)
            .map(|rep| (p, rep))
    };
    let both = plan(
        json!([{ "nombre": "X", "codigos": ["A"], "poligono": [[E0, N0], [E0 + 1.0, N0], [E0, N0 + 1.0]] }]),
    );
    assert!(both.unwrap_err().to_string().starts_with("E_ZONA:"));
    let twice =
        plan(json!([{ "nombre": "X", "codigos": ["A"] }, { "nombre": "X", "codigos": ["B"] }]));
    assert!(twice.unwrap_err().to_string().contains("dos veces"));
    let foreign = plan(json!([{ "nombre": "X", "tramos": ["A"] }]));
    assert!(foreign.unwrap_err().to_string().starts_with("E_FMT_CAMPO:"));
    let degrees =
        plan(json!([{ "nombre": "X", "poligono": [[-78.6, -1.9], [-78.5, -1.9], [-78.5, -1.8]] }]));
    assert!(degrees.unwrap_err().to_string().starts_with("E_CRS:"));

    let (p, rep) = plan(json!([{ "nombre": "X", "codigos": ["NADA"] }])).unwrap();
    assert_eq!(p.zonas.len(), 1);
    assert!(
        rep.avisos.iter().any(|a| a.contains("NADA no existe")),
        "{:?}",
        rep.avisos
    );
}

/// A flange standard the user brings as a catalogue of its own (D116). Test data: the figures are
/// the ones the SolidCraft pilot used (skills/redes-modelado/references/solidcraft.md), not a
/// table of the app.
fn flange_standard() -> Value {
    let sourced = |valor: f64, unidad: &str, referencia: &str| json!({ "valor": valor, "unidad": unidad, "referencia": referencia });
    json!({
        "schema": "redes.catalogo/1",
        "fabricante": "Norma de bridas del usuario (dato de prueba)",
        "linea": "Taladrado PN 10 (dato de prueba)",
        "norma": "EN 1092-1",
        "material": "pvc",
        "trazado": "rigido",
        "unidad_dn": "mm",
        "fuente": { "documento": "dato de prueba: piloto SolidCraft (F24-30)", "edicion": "09/12" },
        "tubos": [],
        "accesorios": [],
        "bridas": [{
            "dn": 150,
            "taladrado": "EN 1092-1 PN 10",
            "referencia": "dato de prueba, brida DN 150 del piloto",
            "numero_pernos": sourced(8.0, "u", "dato de prueba: 8×M20 del piloto"),
            "diametro_pernos": { "valor": 20, "unidad": "mm", "referencia": "dato de prueba: M20 del piloto", "material": "acero" },
            "largo_pernos": sourced(80.0, "mm", "dato de prueba: BOM del piloto, M20x80"),
            "circulo_pernos": sourced(240.0, "mm", "dato de prueba: círculo del piloto"),
            "diametro_agujeros": sourced(22.0, "mm", "dato de prueba: agujeros del piloto"),
            "diametro_brida": sourced(285.0, "mm", "dato de prueba: brida del piloto"),
        }],
    })
}

#[test]
fn the_users_flange_standard_gives_dn_150_pn_10_eight_bolts_with_their_reference() {
    let mut p = row_of_links(json!([]));
    let report = import_catalogue_text(
        &mut p,
        &flange_standard().to_string(),
        Path::new("bridas.catalogo.json"),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    assert_eq!(report.bridas, 1);
    assign(&mut p, &demo(PVC), Assignment::Red);
    assert_eq!(p.catalogos.len(), 2, "the standard sits beside the line");
    assert_eq!(
        catalogue_of(&p, "TB-01").0,
        "Plastigama",
        "a pipe is never looked up in the flange standard"
    );

    let standard = p
        .catalogos
        .iter()
        .find(|c| c.catalogo.is_flange_table())
        .unwrap();
    let entry = flange_entry(standard, 150, "en 1092-1 pn 10").unwrap();
    let bolts = entry.datum(entry.row.bolt_count.as_ref().unwrap());
    assert_eq!((bolts.valor, bolts.unidad.as_str()), (8.0, "u"));
    assert!(
        bolts.fuente.ends_with("dato de prueba: 8×M20 del piloto"),
        "{}",
        bolts.fuente
    );
    assert!(
        bolts
            .fuente
            .starts_with("catálogo Norma de bridas del usuario")
    );
    let diameter = entry.row.bolt_diameter.as_ref().unwrap();
    assert_eq!(
        (diameter.value, diameter.material.as_deref()),
        (20.0, Some("acero"))
    );
    assert_eq!(
        entry.datum(entry.row.bolt_length.as_ref().unwrap()).valor,
        80.0
    );
    assert!(flange_entry(standard, 150, "EN 1092-1 PN 16").is_err());

    let again = import_catalogue_text(
        &mut p,
        &flange_standard().to_string(),
        Path::new("bridas-2.catalogo.json"),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    assert!(again.reemplaza, "a new standard replaces the old standard");
    assert_eq!(p.catalogos.len(), 2, "and leaves the line alone");
}

/// The key broken, how it is broken and what the message says about it.
type BrokenDatum = (&'static str, fn(&mut Value), &'static str);

#[test]
fn a_joint_or_flange_datum_without_unit_or_reference_is_e_fmt_campo_naming_row_and_key() {
    let row = "bridas[0] (DN 150, EN 1092-1 PN 10)";
    let cases: [BrokenDatum; 5] = [
        (
            "numero_pernos",
            |v| {
                v["bridas"][0]["numero_pernos"]
                    .as_object_mut()
                    .unwrap()
                    .remove("unidad");
            },
            "sin `unidad`",
        ),
        (
            "circulo_pernos",
            |v| v["bridas"][0]["circulo_pernos"]["referencia"] = json!(" "),
            "sin `referencia`",
        ),
        (
            "diametro_pernos",
            |v| v["bridas"][0]["diametro_pernos"]["unidad"] = json!("in"),
            "en «in»: va en mm",
        ),
        (
            "largo_pernos",
            |v| v["bridas"][0]["largo_pernos"] = json!(80),
            "no es un objeto",
        ),
        (
            "empaque",
            |v| {
                v["bridas"][0]["empaque"] =
                    json!({ "valor": 3, "unidad": "mm", "referencia": "x", "norma": "y" })
            },
            "lleva `norma`",
        ),
    ];
    for (key, break_it, says) in cases {
        let mut v = flange_standard();
        break_it(&mut v);
        let err = error_of(&v);
        assert!(err.starts_with("E_FMT_CAMPO:"), "{key}: {err}");
        assert!(
            err.contains(&format!("{row}: `{key}` {says}")),
            "{key}: {err}"
        );
    }

    let mut pvc = demo_json(PVC);
    pvc["tubos"][9]["campana"] = json!({ "valor": 125.0, "referencia": "p. 3" });
    let err = error_of(&pvc);
    assert!(err.starts_with("E_FMT_CAMPO:"), "{err}");
    assert!(err.contains("tubos[9] (DN 110, "), "{err}");
    assert!(err.contains("`campana` sin `unidad`"), "{err}");
}

#[test]
fn joint_data_of_a_pipe_row_are_optional_and_kept_with_their_unit() {
    let plain = parse_catalogue(&demo_json(PVC).to_string()).unwrap();
    assert!(plain.pipes.iter().all(|p| p.socket_insertion.is_none()));
    assert!(plain.flanges.is_empty());

    let mut v = demo_json(PVC);
    v["tubos"][9]["insercion"] =
        json!({ "valor": 96, "unidad": "mm", "referencia": "dato de prueba" });
    v["tubos"][9]["anillo"] =
        json!({ "valor": 9.5, "unidad": "mm", "referencia": "dato de prueba", "material": "EPDM" });
    let c = parse_catalogue(&v.to_string()).unwrap();
    let row = &c.pipes[9];
    assert_eq!(row.socket_insertion.as_ref().unwrap().value, 96.0);
    assert_eq!(
        row.ring_section.as_ref().unwrap().material.as_deref(),
        Some("EPDM")
    );
    assert!(row.socket_outside_diameter.is_none());
}

#[test]
fn incoherent_or_repeated_flange_rows_are_refused() {
    let mut half_bolt = flange_standard();
    half_bolt["bridas"][0]["numero_pernos"]["valor"] = json!(8.5);
    let err = error_of(&half_bolt);
    assert!(err.starts_with("E_CATALOGO_VALOR:"), "{err}");
    assert!(
        err.contains("`numero_pernos.valor` = 8.5 no es un número entero"),
        "{err}"
    );

    let mut flat = flange_standard();
    flat["bridas"][0]["diametro_brida"]["valor"] = json!(0);
    let err = error_of(&flat);
    assert!(err.starts_with("E_CATALOGO_VALOR:"), "{err}");
    assert!(
        err.contains("`diametro_brida.valor` = 0 no es positivo"),
        "{err}"
    );

    let mut twice = flange_standard();
    let row = twice["bridas"][0].clone();
    twice["bridas"].as_array_mut().unwrap().push(row);
    assert!(error_of(&twice).starts_with("E_CATALOGO_DUPLICADO:"));

    let mut undrilled = flange_standard();
    undrilled["bridas"][0]
        .as_object_mut()
        .unwrap()
        .remove("taladrado");
    let err = error_of(&undrilled);
    assert!(err.starts_with("E_CATALOGO_FALTA:"), "{err}");
    assert!(
        err.contains("bridas[0] (DN 150): falta `taladrado`"),
        "{err}"
    );
}
