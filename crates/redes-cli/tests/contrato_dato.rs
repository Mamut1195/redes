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

#[test]
fn ca_11_the_schema_describes_the_incomplete_dato_and_publishes_the_unreadable_stage_warning() {
    let dir = scratch_dir("contrato-dato-ca11");
    let (code, j) = run(&["esquema"], &dir);
    assert_eq!(code, 0, "{j}");
    let codes = j["data"]["codigos_error"].as_array().unwrap();
    let described = |code: &str| {
        codes
            .iter()
            .find(|c| c[0] == code)
            .unwrap_or_else(|| panic!("{code} is not in the catalogue"))
            .clone()
    };
    let field = described("E_FMT_CAMPO");
    let text = field[1].as_str().unwrap();
    assert!(
        text.contains("dato del plan sin unidad o sin fuente") && text.contains("D146"),
        "{text}"
    );
    assert_eq!(field[2], 7);
    let stage = described("W_IFC_ETAPA_ILEGIBLE");
    assert!(stage[1].as_str().unwrap().contains("etapa"), "{stage}");
    assert_eq!(stage[2], 0, "a warning does not change the exit code");
}

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";

fn recipes() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender")
        .display()
        .to_string()
}

/// `redes exportar ifc` with the given Blender, without this machine's `REDES_BLENDER` or
/// `REDES_RECETAS`.
fn export_ifc(project: &str, blender: &str, dry: bool, dir: &Path) -> (i32, Value) {
    let recipes = recipes();
    let mut args = vec!["-p", project];
    if dry {
        args.push("--dry-run");
    }
    args.extend([
        "exportar",
        "ifc",
        "--salida",
        "x.ifc",
        "--blender",
        blender,
        "--recetas",
        &recipes,
    ]);
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(&args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER")
        .env_remove("REDES_RECETAS")
        .output()
        .expect("runs the binary");
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not one envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(envelope["ok"] == false, code != 0, "{envelope}");
    (code, envelope)
}

/// The demo with a stage of 3.5 on its first node, a boolean stage on its second, the stage «2»
/// on its third, a blank one on its fourth and none elsewhere, saved in `dir`.
fn unreadable_stages_demo(dir: &Path) -> redes_core::model::Project {
    use redes_core::families::Value as Attr;
    let mut p = redes_core::demo::project().unwrap();
    p.nodes[0].attrs.insert("etapa".into(), Attr::Num(3.5));
    p.nodes[1].attrs.insert("etapa".into(), Attr::Bool(true));
    p.nodes[2]
        .attrs
        .insert("etapa".into(), Attr::Text("2".into()));
    p.nodes[3]
        .attrs
        .insert("etapa".into(), Attr::Text("  ".into()));
    redes_core::project_io::save(&p, &dir.join("demo.redes")).unwrap();
    p
}

/// The envelope says each object whose stage could not be read, with its code and the value
/// read, once per object, and lists them in the summary.
fn assert_unreadable_stages_warned(v: &Value, p: &redes_core::model::Project) {
    let (first, second) = (&p.nodes[0].code, &p.nodes[1].code);
    let warned: Vec<&Value> = v["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|d| d["code"] == "W_IFC_ETAPA_ILEGIBLE")
        .collect();
    assert_eq!(warned.len(), 2, "one warning per object: {v}");
    let says = |code: &str, value: &str| {
        warned.iter().any(|d| {
            let message = d["message"].as_str().unwrap_or_default();
            message.contains(code) && message.contains(value) && d["hint"].is_string()
        })
    };
    assert!(says(first, "3.5"), "{v}");
    assert!(says(second, "true"), "{v}");
    let mut expected = vec![
        serde_json::json!({ "clase": "nodo", "codigo": first, "valor": "3.5" }),
        serde_json::json!({ "clase": "nodo", "codigo": second, "valor": "true" }),
    ];
    expected.sort_by_key(|e| e["codigo"].as_str().unwrap().to_string());
    assert_eq!(
        v["data"]["resumen"]["etapa_ilegible"],
        Value::Array(expected),
        "{v}"
    );
}

#[test]
fn ca_09_a_dry_run_warns_each_unreadable_stage_and_leaves_it_out_of_every_group() {
    let dir = scratch_dir("contrato-dato-ca09");
    let staged = unreadable_stages_demo(&dir);
    let (code, v) = export_ifc("demo.redes", NO_BLENDER, true, &dir);
    assert_eq!(code, 0, "a warning, not an error: {v}");
    assert_unreadable_stages_warned(&v, &staged);
    let summary = &v["data"]["resumen"];
    assert_eq!(summary["etapas"], serde_json::json!({ "2": 1 }), "{v}");
    let objects = staged.nodes.len() + staged.links.len();
    assert_eq!(
        summary["sin_etapa"],
        objects - 1,
        "the unreadable, the blank and those without one are in no stage"
    );
    assert!(!dir.join("x.ifc").exists() && !dir.join("x.ifc.json").exists());
}

#[test]
#[ignore = "requiere Blender 5.1 con IfcOpenShell (Bonsai o $REDES_IFCOPENSHELL); sin ellos falla"]
fn ca_10_with_blender_the_unreadable_stages_are_exported_out_of_every_group() {
    let blender = std::env::var_os("REDES_BLENDER")
        .map(std::path::PathBuf::from)
        .into_iter()
        .chain(std::env::var_os("ProgramFiles").map(|p| {
            std::path::PathBuf::from(p).join("Blender Foundation/Blender 5.1/blender.exe")
        }))
        .find(|p| p.is_file())
        .expect("Blender 5.1 (set REDES_BLENDER)");
    let dir = scratch_dir("contrato-dato-ca10");
    let staged = unreadable_stages_demo(&dir);
    let (code, v) = export_ifc("demo.redes", &blender.display().to_string(), false, &dir);
    assert_eq!(
        code, 0,
        "IfcOpenShell must be importable to run this test: {v}"
    );
    assert_unreadable_stages_warned(&v, &staged);
    let back = &v["data"]["releido"];
    assert_eq!(back["n_errores_validacion"], 0, "{back}");
    assert_eq!(
        back["elementos"],
        staged.nodes.len() + staged.links.len() + 1,
        "every object is exported, the unreadable ones too, and the terrain"
    );
    assert_eq!(back["etapas"], serde_json::json!({ "2": 1 }), "{back}");
}

/// Every incomplete `dato` (`valor` with a blank or missing `unidad` or `fuente`) inside `v`,
/// as `<where>.<key>`.
fn incomplete_data(v: &Value, at: &str, out: &mut Vec<String>) {
    match v {
        Value::Object(map) => {
            if let Some(Value::Object(datos)) = map.get("datos") {
                for (key, d) in datos {
                    let blank = |field: &str| d[field].as_str().is_none_or(|s| s.trim().is_empty());
                    if blank("unidad") || blank("fuente") {
                        out.push(format!("{at}.datos.{key}"));
                    }
                }
            }
            for (key, child) in map {
                incomplete_data(child, &format!("{at}.{key}"), out);
            }
        }
        Value::Array(items) => {
            for (i, child) in items.iter().enumerate() {
                incomplete_data(child, &format!("{at}[{i}]"), out);
            }
        }
        _ => {}
    }
}

/// The JSON blocks of a markdown text that are plans or bring `datos`.
fn json_blocks_with_data(markdown: &str) -> Vec<Value> {
    markdown
        .split("```json")
        .skip(1)
        .filter_map(|rest| rest.split("```").next())
        .filter(|block| block.contains("redes.plan/1") || block.contains("\"datos\""))
        .map(|block| {
            serde_json::from_str(block)
                .unwrap_or_else(|e| panic!("a skill example does not parse ({e}): {block}"))
        })
        .collect()
}

#[test]
fn ca_12_no_example_of_the_ingest_skill_brings_an_incomplete_dato_and_its_plans_import() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let skill = root.join("skills/redes-ingesta");
    let reference = std::fs::read_to_string(skill.join("references/plan.md")).unwrap();
    for says in [
        "dato sin unidad o sin fuente (D146)",
        "E_FMT_CAMPO",
        "\"unidad\": \"-\"",
    ] {
        assert!(
            reference.contains(says),
            "the plan reference does not say {says:?}"
        );
    }
    let mut examples: Vec<(String, Value)> = Vec::new();
    let mut pending = vec![skill.clone()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else if path.extension().is_some_and(|e| e == "md") {
                let text = std::fs::read_to_string(&path).unwrap();
                let name = path.strip_prefix(&skill).unwrap().display().to_string();
                for block in json_blocks_with_data(&text) {
                    examples.push((name.clone(), block));
                }
            }
        }
    }
    // The worked examples the skill cites (SKILL.md, «Ejemplos trabajados»).
    for fixture in [
        "swmm_si_cms",
        "swmm_us_cfs",
        "epanet_si_lps",
        "epanet_us_gpm",
    ] {
        let path = root.join(format!(
            "crates/redes-core/tests/fixtures/{fixture}.plan.json"
        ));
        let plan: Value = serde_json::from_slice(&std::fs::read(&path).unwrap()).unwrap();
        examples.push((format!("{fixture}.plan.json"), plan));
    }
    assert!(
        examples.iter().any(|(_, v)| v["schema"] == "redes.plan/1"),
        "the skill shows at least one whole plan"
    );

    let mut faults = Vec::new();
    for (name, example) in &examples {
        incomplete_data(example, name, &mut faults);
    }
    assert!(
        faults.is_empty(),
        "examples with an incomplete dato: {faults:?}"
    );

    // The scan sees a seeded incomplete example.
    let seeded = json_blocks_with_data(
        "```json\n{ \"tipo\": \"nodo\", \"datos\": { \"caudal\": { \"valor\": 1.0, \"unidad\": \"L/s\", \"fuente\": \" \" } } }\n```",
    );
    let mut seeded_faults = Vec::new();
    incomplete_data(&seeded[0], "sembrado", &mut seeded_faults);
    assert_eq!(seeded_faults, ["sembrado.datos.caudal"]);

    // The whole plans import in a dry run.
    let dir = scratch_dir("contrato-dato-ca12");
    for (i, (name, example)) in examples.iter().enumerate() {
        if example["schema"] != "redes.plan/1" || !name.ends_with(".md") {
            continue;
        }
        let project = format!("p{i}.redes");
        let crs = example["proyecto"]["crs"].as_str().unwrap_or("EPSG:32717");
        let (code, j) = run(
            &[
                "proyecto", "nuevo", "--nombre", "R", "--crs", crs, "--salida", &project,
            ],
            &dir,
        );
        assert_eq!(code, 0, "{j}");
        let file = format!("plan{i}.json");
        std::fs::write(dir.join(&file), example.to_string()).unwrap();
        let (code, j) = run(
            &[
                "-p",
                &project,
                "--dry-run",
                "importar",
                "plan",
                "--archivo",
                &file,
            ],
            &dir,
        );
        assert_eq!(code, 0, "{name}: {j}");
    }
}

/// Feature `contrato-dato` (D146, change C3), end to end through the CLI: a plan whose `caudal`
/// has no source is refused naming the object and the key and the project does not change
/// (CA-01); corrected, it enters with each unit and source (CA-06); the GeoJSON gives the tank's
/// `diametro` with its unit (CA-07); the IFC dry run warns the stage it cannot read (CA-09).
#[test]
fn feature_contrato_dato_no_number_enters_or_leaves_without_its_unit() {
    let dir = scratch_dir("feature-contrato-dato");
    new_project(&dir);
    let tank = |caudal: &str| {
        plan(&[format!(
            r#"{{ "tipo": "nodo", "codigo": "TQ-1", "familia": "agua.tanque", "e": 758010.0,
  "n": 9797010.0, "cota": 2498.4, "cota_terreno": 2500.1,
  "attrs": {{ "diametro": 12000, "etapa": 3.5 }}, "datos": {{ "caudal": {caudal} }} }}"#
        )])
    };
    let before = std::fs::read(dir.join("p.redes")).unwrap();
    let (code, j) = import(
        &dir,
        "plan.json",
        &tank(r#"{ "valor": 12.5, "unidad": "L/s" }"#),
        false,
    );
    let message = refusal(code, &j);
    assert!(
        message.contains("nodo TQ-1: datos.caudal: falta «fuente»"),
        "{message}"
    );
    assert_eq!(std::fs::read(dir.join("p.redes")).unwrap(), before);

    let (code, j) = import(
        &dir,
        "plan.json",
        &tank(r#"{ "valor": 12.5, "unidad": "L/s", "fuente": "WaterGEMS (red.wtg)" }"#),
        false,
    );
    assert_eq!(code, 0, "{j}");
    let caudal = &saved(&dir)["nodes"][0]["datos"]["caudal"];
    assert_eq!(caudal["unidad"], "L/s");
    assert_eq!(caudal["fuente"], "WaterGEMS (red.wtg)");

    let (code, j) = run(
        &[
            "-p",
            "p.redes",
            "exportar",
            "geojson",
            "--salida",
            "red.geojson",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{j}");
    let geojson: Value =
        serde_json::from_slice(&std::fs::read(dir.join("red.geojson")).unwrap()).unwrap();
    assert_eq!(
        geojson["features"][0]["properties"]["diametro"],
        serde_json::json!({ "valor": 12000, "unidad": "mm" })
    );

    let (code, j) = run(
        &[
            "--dry-run",
            "-p",
            "p.redes",
            "exportar",
            "ifc",
            "--salida",
            "x.ifc",
            "--blender",
            "Z:/no-blender-here/blender.exe",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{j}");
    let warned = j["diagnostics"].as_array().unwrap().iter().any(|d| {
        d["code"] == "W_IFC_ETAPA_ILEGIBLE"
            && d["message"].as_str().unwrap_or_default().contains("TQ-1")
    });
    assert!(warned, "{j}");
    assert_eq!(
        j["data"]["resumen"]["etapa_ilegible"][0],
        serde_json::json!({ "clase": "nodo", "codigo": "TQ-1", "valor": "3.5" })
    );
}
