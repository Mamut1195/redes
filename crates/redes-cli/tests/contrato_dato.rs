//! The `dato` contract (D146, change C3) with the real binary: a plan `dato` without a unit or
//! without a source is refused whole with `E_FMT_CAMPO`, naming every object and key, and the
//! project on disk does not change.

mod comun;
use comun::scratch_dir;

use serde_json::Value;
use std::path::Path;
use std::process::Command;

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let envelope: Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not one envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        envelope["ok"] == false,
        code != 0,
        "ok:false ⇔ exit ≠ 0: {envelope}"
    );
    (code, envelope)
}

fn node(code: &str, e: f64, datos: &str) -> String {
    format!(
        r#"{{ "tipo": "nodo", "codigo": "{code}", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "e": {e}, "n": 9797010.0, "cota": 2498.4, "cota_terreno": 2500.1, "datos": {{ {datos} }} }}"#
    )
}

fn link(code: &str, datos: &str) -> String {
    format!(
        r#"{{ "tipo": "arco", "codigo": "{code}", "familia": "saneamiento.tuberia",
  "subtipo": "colector_sanitario", "desde": "PZ-1", "hasta": "PZ-2", "diametro_mm": 200,
  "cota_solera_inicio": 2498.4, "cota_solera_fin": 2497.9, "datos": {{ {datos} }} }}"#
    )
}

fn plan(objects: &[String]) -> String {
    format!(
        r#"{{ "schema": "redes.plan/1", "proyecto": {{ "nombre": "R", "crs": "EPSG:32717" }},
  "objetos": [{}] }}"#,
        objects.join(",")
    )
}

const COMPLETE: &str = r#""caudal": { "valor": 12.5, "unidad": "L/s", "fuente": "SewerGEMS" }"#;

/// A plan whose two wells and pipe bring complete data, with `pz1` as the first well's data.
fn plan_with(pz1: &str, cl1: &str) -> String {
    plan(&[
        node("PZ-1", 758010.0, pz1),
        node("PZ-2", 758040.0, COMPLETE),
        link("CL-1", cl1),
    ])
}

fn new_project(dir: &Path) {
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "R",
            "--crs",
            "EPSG:32717",
            "--salida",
            "p.redes",
        ],
        dir,
    );
    assert_eq!(code, 0, "{j}");
}

fn import(dir: &Path, file: &str, contents: &str, dry: bool) -> (i32, Value) {
    std::fs::write(dir.join(file), contents).unwrap();
    let mut args = vec!["-p", "p.redes"];
    if dry {
        args.push("--dry-run");
    }
    args.extend(["importar", "plan", "--archivo", file]);
    run(&args, dir)
}

fn saved(dir: &Path) -> Value {
    serde_json::from_slice(&std::fs::read(dir.join("p.redes")).unwrap()).unwrap()
}

/// The refusal's code, exit and message, after checking the envelope is the one of D146.
fn refusal(code: i32, j: &Value) -> String {
    assert_eq!(code, 7, "{j}");
    assert_eq!(j["ok"], false, "{j}");
    let error = &j["diagnostics"][0];
    assert_eq!(error["code"], "E_FMT_CAMPO", "{j}");
    error["message"].as_str().unwrap_or_default().to_string()
}

#[test]
fn ca_01_a_node_dato_without_source_refuses_the_plan_and_leaves_the_project_as_it_was() {
    let dir = scratch_dir("contrato-dato-ca01");
    new_project(&dir);
    let before = std::fs::read(dir.join("p.redes")).unwrap();
    let without_source = r#""caudal": { "valor": 12.5, "unidad": "L/s" }"#;
    let (code, j) = import(
        &dir,
        "plan.json",
        &plan_with(without_source, COMPLETE),
        false,
    );
    let message = refusal(code, &j);
    assert!(
        message.contains("nodo PZ-1: datos.caudal: falta «fuente»"),
        "{message}"
    );
    assert!(!message.contains("«unidad»"), "{message}");
    assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), before);
}

#[test]
fn ca_02_a_link_dato_without_unit_empty_or_blank_is_refused_naming_link_key_and_unit() {
    let dir = scratch_dir("contrato-dato-ca02");
    new_project(&dir);
    let before = std::fs::read(dir.join("p.redes")).unwrap();
    for unit in [
        String::new(),
        r#""unidad": "","#.to_string(),
        r#""unidad": "   ","#.to_string(),
    ] {
        let cl1 = format!(r#""pendiente": {{ "valor": 0.5, {unit} "fuente": "SewerGEMS" }}"#);
        let (code, j) = import(&dir, "plan.json", &plan_with(COMPLETE, &cl1), false);
        let message = refusal(code, &j);
        assert!(
            message.contains("tramo CL-1: datos.pendiente: falta «unidad»"),
            "{unit}: {message}"
        );
        assert!(!message.contains("«fuente»"), "{unit}: {message}");
        assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), before);
    }
}

#[test]
fn ca_03_every_incomplete_dato_is_listed_and_no_object_of_the_plan_enters() {
    let dir = scratch_dir("contrato-dato-ca03");
    new_project(&dir);
    let before = std::fs::read(dir.join("p.redes")).unwrap();
    let pz1 = r#""caudal": { "valor": 12.5 }, "profundidad": { "valor": 1.7, "unidad": "m", "fuente": " " }"#;
    let cl1 = r#""pendiente": { "valor": 0.5, "fuente": "SewerGEMS" }"#;
    let (code, j) = import(&dir, "plan.json", &plan_with(pz1, cl1), false);
    let message = refusal(code, &j);
    for expected in [
        "nodo PZ-1: datos.caudal: falta «unidad» y «fuente»",
        "nodo PZ-1: datos.profundidad: falta «fuente»",
        "tramo CL-1: datos.pendiente: falta «unidad»",
    ] {
        assert!(message.contains(expected), "{expected}: {message}");
    }
    assert!(!message.contains("PZ-2"), "PZ-2 is complete: {message}");
    assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), before);
    assert_eq!(saved(&dir)["nodes"].as_array().map(Vec::len), Some(0));
}

#[test]
fn ca_04_reimporting_a_plan_with_an_incomplete_dato_keeps_design_revision_and_journal() {
    let dir = scratch_dir("contrato-dato-ca04");
    new_project(&dir);
    let (code, j) = import(&dir, "v1.json", &plan_with(COMPLETE, COMPLETE), false);
    assert_eq!(code, 0, "{j}");
    let (code, j) = run(
        &["-p", "p.redes", "objeto", "aprobar", "--codigo", "CL-1"],
        &dir,
    );
    assert_eq!(code, 0, "{j}");
    let before = std::fs::read(dir.join("p.redes")).unwrap();
    let revision = saved(&dir)["revision"].clone();
    let journal = saved(&dir)["journal"].clone();
    std::fs::write(
        dir.join("v2.json"),
        plan_with(
            r#""caudal": { "valor": 13.0, "fuente": "SewerGEMS" }"#,
            COMPLETE,
        ),
    )
    .unwrap();
    let (code, j) = run(
        &[
            "-p",
            "p.redes",
            "importar",
            "reimportar",
            "--archivo",
            "v2.json",
        ],
        &dir,
    );
    let message = refusal(code, &j);
    assert!(
        message.contains("nodo PZ-1: datos.caudal: falta «unidad»"),
        "{message}"
    );
    assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), before);
    assert_eq!(saved(&dir)["revision"], revision);
    assert_eq!(saved(&dir)["journal"], journal);
}

#[test]
fn ca_05_the_dry_run_gives_the_same_error_as_the_real_import() {
    let dir = scratch_dir("contrato-dato-ca05");
    new_project(&dir);
    let incomplete = plan_with(r#""caudal": { "valor": 12.5, "unidad": "L/s" }"#, COMPLETE);
    let (dry_code, dry) = import(&dir, "plan.json", &incomplete, true);
    let (real_code, real) = import(&dir, "plan.json", &incomplete, false);
    assert_eq!(refusal(dry_code, &dry), refusal(real_code, &real));
    assert_eq!(dry["diagnostics"], real["diagnostics"]);
}

#[test]
fn ca_06_a_plan_with_complete_data_enters_and_keeps_each_unit_and_source_exactly() {
    let dir = scratch_dir("contrato-dato-ca06");
    new_project(&dir);
    let pz1 = r#""caudal": { "valor": 12.5, "unidad": "L/s", "fuente": "SewerGEMS (red.stsw)" },
  "coeficiente": { "valor": 0.013, "unidad": "-", "fuente": "Civil 3D" }"#;
    let (code, j) = import(&dir, "plan.json", &plan_with(pz1, COMPLETE), false);
    assert_eq!(code, 0, "{j}");
    let project = saved(&dir);
    let pz = project["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|n| n["code"] == "PZ-1")
        .unwrap()
        .clone();
    assert_eq!(pz["datos"]["caudal"]["unidad"], "L/s", "{pz}");
    assert_eq!(pz["datos"]["caudal"]["fuente"], "SewerGEMS (red.stsw)");
    assert_eq!(pz["datos"]["coeficiente"]["unidad"], "-");
    assert_eq!(pz["datos"]["coeficiente"]["fuente"], "Civil 3D");
}

/// A plan with a tank and a filter whose family schemas declare `diametro` in mm and in m, and a
/// chamber with a number without unit, a text and a boolean.
fn structures_plan() -> String {
    let structure = |code: &str, family: &str, e: f64, attrs: &str| {
        format!(
            r#"{{ "tipo": "nodo", "codigo": "{code}", "familia": "{family}", "e": {e}, "n": 9797010.0,
  "cota": 2498.4, "cota_terreno": 2500.1, "attrs": {{ {attrs} }} }}"#
        )
    };
    plan(&[
        structure("TQ-1", "agua.tanque", 758010.0, r#""diametro": 12000"#),
        structure(
            "FL-1",
            "agua.filtro",
            758040.0,
            r#""diametro": 3, "tasa_filtracion": 120.5"#,
        ),
        structure(
            "AQ-1",
            "agua.arqueta",
            758070.0,
            r#""numero_valvulas": 2, "material": "Hormigón", "llave_muestreo": true"#,
        ),
    ])
}

/// The properties of each feature of the exported GeoJSON, by object code.
fn exported_properties(dir: &Path) -> std::collections::BTreeMap<String, Value> {
    new_project(dir);
    let (code, j) = import(dir, "plan.json", &structures_plan(), false);
    assert_eq!(code, 0, "{j}");
    let (code, j) = run(
        &[
            "-p",
            "p.redes",
            "exportar",
            "geojson",
            "--salida",
            "red.geojson",
        ],
        dir,
    );
    assert_eq!(code, 0, "{j}");
    let geojson: Value =
        serde_json::from_slice(&std::fs::read(dir.join("red.geojson")).unwrap()).unwrap();
    geojson["features"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| {
            let props = f["properties"].clone();
            (props["codigo"].as_str().unwrap().to_string(), props)
        })
        .collect()
}

#[test]
fn ca_07_a_numeric_attribute_goes_out_as_a_number_with_the_unit_of_its_family_schema() {
    let dir = scratch_dir("contrato-dato-ca07");
    let props = exported_properties(&dir);
    assert_eq!(
        props["TQ-1"]["diametro"],
        serde_json::json!({ "valor": 12000, "unidad": "mm" }),
        "{}",
        props["TQ-1"]
    );
    assert_eq!(
        props["FL-1"]["diametro"],
        serde_json::json!({ "valor": 3, "unidad": "m" }),
        "{}",
        props["FL-1"]
    );
    assert!(props["TQ-1"]["diametro"]["valor"].is_number());
}

#[test]
fn ca_08_a_number_without_unit_goes_out_as_a_number_and_text_and_boolean_as_before() {
    let dir = scratch_dir("contrato-dato-ca08");
    let props = exported_properties(&dir);
    let chamber = &props["AQ-1"];
    assert_eq!(
        chamber["numero_valvulas"],
        serde_json::json!(2),
        "{chamber}"
    );
    assert!(
        chamber["numero_valvulas"].is_u64(),
        "an integer stays integer"
    );
    assert_eq!(props["FL-1"]["tasa_filtracion"], serde_json::json!(120.5));
    assert!(
        props["FL-1"]["tasa_filtracion"].is_f64(),
        "a decimal stays decimal"
    );
    assert_eq!(chamber["material"], "Hormigón");
    assert_eq!(chamber["llave_muestreo"], "true");
}
