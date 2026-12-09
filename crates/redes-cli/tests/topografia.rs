//! `redes importar topografia` with the real binary (F17-11, F17-12): the PNEZD survey translated
//! per the skill validates, the old `importar terreno` is gone, and a datum mismatch fails with a
//! non-zero exit code.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

fn fixture(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../redes-core/tests/fixtures")
        .join(name)
}

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope = serde_json::from_str(&stdout).unwrap_or(serde_json::Value::Null);
    (code, envelope)
}

fn new_project(dir: &Path, crs: &str) -> String {
    let path = dir.join("p.redes");
    let p = path.to_str().unwrap().to_string();
    let (code, _) = run(
        &[
            "proyecto", "nuevo", "--nombre", "t", "--crs", crs, "--salida", &p,
        ],
        dir,
    );
    assert_eq!(code, 0);
    p
}

#[test]
fn the_translated_survey_validates_dry_and_then_imports() {
    let d = scratch_dir("ok");
    let p = new_project(&d, "EPSG:32717");
    let survey = fixture("topografia_quebrada.topografia.json");
    let survey = survey.to_str().unwrap();
    let before = std::fs::read_to_string(&p).unwrap();

    let (code, j) = run(
        &[
            "-p",
            &p,
            "--dry-run",
            "importar",
            "topografia",
            "--archivo",
            survey,
        ],
        &d,
    );
    assert_eq!((code, &j["ok"]), (0, &serde_json::json!(true)), "{j}");
    assert_eq!(j["data"]["topografia"]["puntos"], 137);
    assert_eq!(
        std::fs::read_to_string(&p).unwrap(),
        before,
        "dry run writes nothing"
    );

    let (code, j) = run(
        &["-p", &p, "importar", "topografia", "--archivo", survey],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    assert_eq!(info["data"]["terreno"]["puntos_levantamiento"], 137);
    assert_eq!(info["data"]["terreno"]["datum_vertical"], "no_declarado");
    assert_eq!(info["data"]["terreno"]["contorno"], true);
}

/// Every string of a JSON document, for a search through all of it.
fn strings(v: &serde_json::Value, out: &mut Vec<String>) {
    match v {
        serde_json::Value::String(s) => out.push(s.clone()),
        serde_json::Value::Array(a) => a.iter().for_each(|x| strings(x, out)),
        serde_json::Value::Object(o) => o.values().for_each(|x| strings(x, out)),
        _ => {}
    }
}

/// Imported by their absolute path, the plan and the survey leave only their file names in the
/// `.redes`: in `fuentes` and in the journal, never the user's folder (F21-03i, D86).
#[test]
fn an_import_by_absolute_path_keeps_only_the_file_name() {
    let d = scratch_dir("ruta-absoluta");
    let p = new_project(&d, "EPSG:32717");
    let plan = fixture("plan.json").canonicalize().unwrap();
    let survey = fixture("topografia_quebrada.topografia.json")
        .canonicalize()
        .unwrap();
    let folder = survey.parent().unwrap().to_string_lossy().into_owned();
    for (what, file) in [("plan", &plan), ("topografia", &survey)] {
        let (code, j) = run(
            &[
                "-p",
                &p,
                "importar",
                what,
                "--archivo",
                file.to_str().unwrap(),
            ],
            &d,
        );
        assert_eq!(code, 0, "{what}: {j}");
    }
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let mut all = Vec::new();
    strings(&saved, &mut all);
    let leaks: Vec<&String> = all
        .iter()
        .filter(|s| s.contains(&folder) || s.contains("fixtures"))
        .collect();
    assert!(
        leaks.is_empty(),
        "the delivery's folder stays out: {leaks:?}"
    );
    let names: Vec<&str> = saved["fuentes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["archivo"].as_str().unwrap())
        .collect();
    assert!(names.contains(&"plan.json"), "{names:?}");
    assert!(
        names.contains(&"topografia_quebrada.topografia.json"),
        "{names:?}"
    );
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    assert!(!info.to_string().contains("fixtures"), "{info}");
}

/// The old command read any text as E, N, Z and misplaced a PNEZD survey without a word.
#[test]
fn the_old_terrain_import_no_longer_exists() {
    let d = scratch_dir("viejo");
    let p = new_project(&d, "EPSG:32717");
    let pnezd = fixture("topografia_quebrada.pnezd.txt");
    let before = std::fs::read_to_string(&p).unwrap();
    let (code, _) = run(
        &[
            "-p",
            &p,
            "importar",
            "terreno",
            "--archivo",
            pnezd.to_str().unwrap(),
        ],
        &d,
    );
    assert_ne!(code, 0);
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            pnezd.to_str().unwrap(),
        ],
        &d,
    );
    assert_ne!(code, 0);
    assert_eq!(j["ok"], false);
    assert_eq!(j["error"]["code"], "E_FMT_PARSE");
    assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
}

#[test]
fn a_datum_mismatch_fails_with_e_datum_and_exit_code_1() {
    let d = scratch_dir("datum");
    let p = new_project(&d, "EPSG:32717");
    let plan = d.join("plan.json");
    std::fs::write(
        &plan,
        serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "red", "crs": "EPSG:32717", "datum_vertical": "elipsoidal" },
            "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                          "e": 760010.0, "n": 9796010.0, "cota": 2498.0 }]
        })
        .to_string(),
    )
    .unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "plan",
            "--archivo",
            plan.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let survey = fixture("topografia_civil3d.topografia.json");
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            survey.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 1, "{j}");
    assert_eq!(j["error"]["code"], "E_DATUM");
    assert!(j["error"]["hint"].as_str().unwrap().contains("datum"));
}

#[test]
fn a_northern_hemisphere_project_takes_its_survey() {
    let d = scratch_dir("norte");
    let p = new_project(&d, "EPSG:32618");
    let survey = d.join("norte.json");
    let points: Vec<serde_json::Value> = (0..9)
        .map(|k| {
            serde_json::json!({
                "numero": (k + 1).to_string(), "e": 600_000.0 + (k % 3) as f64 * 10.0,
                "n": 480_000.0 + (k / 3) as f64 * 10.0, "z": 300.0 + k as f64,
                "descripcion": "TN", "clase": "terreno"
            })
        })
        .collect();
    std::fs::write(
        &survey,
        serde_json::json!({
            "schema": "redes.topografia/1", "nombre": "norte", "crs": "EPSG:32618",
            "datum_vertical": "egm2008", "puntos": points
        })
        .to_string(),
    )
    .unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            survey.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    assert_eq!(info["data"]["crs"], "EPSG:32618");
    assert_eq!(info["data"]["terreno"]["datum_vertical"], "egm2008");
}

#[test]
fn the_schema_lists_the_survey_error_codes() {
    let d = scratch_dir("esquema");
    let (_, j) = run(&["esquema"], &d);
    let codes = j.to_string();
    for code in [
        "E_DATUM",
        "E_TOPO_PUNTO",
        "E_TOPO_COINCIDENTES",
        "E_TOPO_REFERENCIA",
        "E_TOPO_GEOMETRIA",
        "E_TOPO_MALLA",
        "E_TOPO_VACIA",
    ] {
        assert!(codes.contains(code), "missing {code}");
    }
}

fn write_survey(
    dir: &Path,
    name: &str,
    crs: &str,
    datum: &str,
    points: &[(f64, f64, f64)],
) -> String {
    let puntos: Vec<serde_json::Value> = points
        .iter()
        .enumerate()
        .map(|(k, &(e, n, z))| {
            serde_json::json!({
                "numero": (k + 1).to_string(), "e": e, "n": n, "z": z,
                "descripcion": "TN", "clase": "terreno"
            })
        })
        .collect();
    let path = dir.join(format!("{name}.topografia.json"));
    std::fs::write(
        &path,
        serde_json::json!({
            "schema": "redes.topografia/1", "nombre": name, "crs": crs,
            "datum_vertical": datum, "puntos": puntos
        })
        .to_string(),
    )
    .unwrap();
    path.to_str().unwrap().to_string()
}

/// A 3 × 3 square of 17S points 10 m apart at height `z`, shifted by `dn` in northing.
fn square(z: f64, dn: f64) -> Vec<(f64, f64, f64)> {
    (0..9)
        .map(|k| {
            (
                760_000.0 + (k % 3) as f64 * 10.0,
                9_796_000.0 + dn + (k / 3) as f64 * 10.0,
                z + k as f64,
            )
        })
        .collect()
}

/// D29, RD-T2: a survey on the IGM levelling network imports and the project shows its datum.
#[test]
fn a_survey_on_the_igm_levelling_network_imports_and_shows() {
    let d = scratch_dir("igm");
    let p = new_project(&d, "EPSG:32717");
    let survey = write_survey(
        &d,
        "igm",
        "EPSG:32717",
        "nivelacion_igm",
        &square(2500.0, 0.0),
    );
    let (code, j) = run(
        &["-p", &p, "importar", "topografia", "--archivo", &survey],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["topografia"]["datum_vertical"], "nivelacion_igm");
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    assert_eq!(info["data"]["terreno"]["datum_vertical"], "nivelacion_igm");
}

/// RD-T3: an impossible height stops the import with its code and a non-zero exit.
#[test]
fn an_impossible_height_fails_with_e_topo_cota() {
    let d = scratch_dir("cota");
    let p = new_project(&d, "EPSG:32717");
    let mut points = square(2500.0, 0.0);
    points[4].2 = 1e6;
    let survey = write_survey(&d, "cota", "EPSG:32717", "egm2008", &points);
    let before = std::fs::read_to_string(&p).unwrap();
    let (code, j) = run(
        &["-p", &p, "importar", "topografia", "--archivo", &survey],
        &d,
    );
    assert_eq!((code, &j["ok"]), (3, &serde_json::json!(false)), "{j}");
    assert_eq!(j["error"]["code"], "E_TOPO_COTA");
    assert!(
        j["error"]["hint"].as_str().unwrap().contains("sin_dato"),
        "{j}"
    );
    assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
}

/// RD-T4: 17N numbers declared as 17S are refused, in the survey and in the plan.
#[test]
fn coordinates_of_another_zone_fail_with_e_crs_fuera_de_area() {
    let d = scratch_dir("area");
    let p = new_project(&d, "EPSG:32717");
    let survey = write_survey(
        &d,
        "norte",
        "EPSG:32717",
        "egm2008",
        &square(300.0, -9_700_000.0),
    );
    let (code, j) = run(
        &["-p", &p, "importar", "topografia", "--archivo", &survey],
        &d,
    );
    assert_eq!((code, &j["ok"]), (1, &serde_json::json!(false)), "{j}");
    assert_eq!(j["error"]["code"], "E_CRS_FUERA_DE_AREA");
    assert!(
        j["error"]["hint"].as_str().unwrap().contains("hemisferio"),
        "{j}"
    );

    let plan = d.join("plan.json");
    std::fs::write(
        &plan,
        serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "red", "crs": "EPSG:32717" },
            "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                          "e": 760010.0, "n": 96010.0, "cota": 300.0 }]
        })
        .to_string(),
    )
    .unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "plan",
            "--archivo",
            plan.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 1, "{j}");
    assert_eq!(j["error"]["code"], "E_CRS_FUERA_DE_AREA");
}

#[test]
fn the_schema_lists_the_new_codes_and_the_vertical_datums() {
    let d = scratch_dir("esquema-rd");
    let (_, j) = run(&["esquema"], &d);
    let codes: Vec<&str> = j["data"]["codigos_error"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|c| c[0].as_str())
        .collect();
    for code in ["E_TOPO_COTA", "E_CRS_FUERA_DE_AREA", "W_DATUM_SUPERFICIES"] {
        assert!(codes.contains(&code), "missing {code}: {codes:?}");
    }
    let datums: Vec<&str> = j["data"]["datums_verticales"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|d| d["clave"].as_str())
        .collect();
    assert_eq!(
        datums,
        [
            "egm2008",
            "egm96",
            "elipsoidal",
            "nivelacion_igm",
            "no_declarado"
        ]
    );
}
