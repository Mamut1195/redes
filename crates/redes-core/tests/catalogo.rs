//! `redes.catalogo/1` (D22, F20-00a): the demo catalogues validate, an incomplete one names the
//! field and the DN, incoherent numbers are rejected and never corrected, and the project keeps
//! one catalogue per network and material.

use std::path::{Path, PathBuf};

use redes_core::catalogue::{
    BendRadius, Gap, Material, Measure, Network, import_catalogue, parse_catalogue,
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
    parse_catalogue(&v.to_string()).expect_err("must be rejected")
}

fn tempfile(name: &str, v: &Value) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-catalogo-{}", std::process::id()));
    std::fs::create_dir_all(&d).unwrap();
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
    let rep = import_catalogue(&mut p, &demo(PVC), Network::Agua).unwrap();
    assert!(!rep.reemplaza);
    assert_eq!(rep.tubos, 16);
    assert_eq!(rep.sin_dato["sdr"], 16, "declared gaps are reported");
    import_catalogue(&mut p, &demo(PEAD), Network::Agua).unwrap();
    import_catalogue(&mut p, &demo(PVC), Network::Saneamiento).unwrap();
    assert_eq!(p.catalogos.len(), 3);
    assert_eq!(
        p.fuentes.iter().filter(|f| f.formato == "catalogo").count(),
        3
    );

    let mut other = demo_json(PVC);
    other["fabricante"] = json!("Otro fabricante");
    let rep = import_catalogue(&mut p, &tempfile("otro.json", &other), Network::Agua).unwrap();
    assert!(rep.reemplaza, "same network and material: replaced");
    assert_eq!(p.catalogos.len(), 3);
    let water_pvc = p
        .catalogos
        .iter()
        .find(|c| c.red == Network::Agua && c.material() == Material::Pvc)
        .unwrap();
    assert_eq!(water_pvc.catalogo.manufacturer, "Otro fabricante");

    let path = std::env::temp_dir().join(format!("redes-catalogo-{}.redes", std::process::id()));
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
    assert!(import_catalogue(&mut p, &tempfile("roto.json", &v), Network::Agua).is_err());
    assert!(p.catalogos.is_empty() && p.fuentes.is_empty());
    assert_eq!(p.revision, before);
}
