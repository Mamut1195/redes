//! RD-T10: the coordinate epoch is declared (`epoca` in the plan and the survey, `--epoca`),
//! kept in `fuentes[].epoca`, and a delivery in another epoch than the project's enters with
//! `W_EPOCA_DISTINTA`, with the real binary.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(
        envelope["ok"] == true,
        code == 0,
        "ok:false ⇔ exit ≠ 0: {envelope}"
    );
    (code, envelope)
}

fn codes(j: &Value) -> Vec<String> {
    j["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str().map(str::to_string))
        .collect()
}

fn new_project(dir: &Path) -> String {
    let path = dir.join("p.redes");
    let p = path.to_str().unwrap().to_string();
    let args = [
        "proyecto",
        "nuevo",
        "--nombre",
        "t",
        "--crs",
        "EPSG:32717",
        "--salida",
        &p,
    ];
    assert_eq!(run(&args, dir).0, 0);
    p
}

fn write_plan(dir: &Path, epoch: Option<f64>) -> PathBuf {
    let mut proyecto = json!({
        "nombre": "red", "crs": "EPSG:32717", "datum_vertical": "egm2008"
    });
    if let Some(e) = epoch {
        proyecto["epoca"] = json!(e);
    }
    let path = dir.join("plan.json");
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": proyecto,
        "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                      "e": 760010.0, "n": 9796010.0, "cota": 2498.0 }]
    });
    std::fs::write(&path, plan.to_string()).unwrap();
    path
}

fn write_survey(dir: &Path, name: &str, epoch: Option<f64>) -> PathBuf {
    let points: Vec<Value> = (0..9)
        .map(|k| {
            json!({
                "numero": (k + 1).to_string(), "e": 760_000.0 + (k % 3) as f64 * 10.0,
                "n": 9_796_000.0 + (k / 3) as f64 * 10.0, "z": 2500.0 + k as f64,
                "descripcion": "TN", "clase": "terreno"
            })
        })
        .collect();
    let mut survey = json!({
        "schema": "redes.topografia/1", "nombre": name, "crs": "EPSG:32717",
        "datum_vertical": "egm2008", "puntos": points
    });
    if let Some(e) = epoch {
        survey["epoca"] = json!(e);
    }
    let path = dir.join(format!("{name}.json"));
    std::fs::write(&path, survey.to_string()).unwrap();
    path
}

fn import(project: &str, what: &str, file: &Path, extra: &[&str], dir: &Path) -> (i32, Value) {
    let mut args = vec!["-p", project, "importar", what, "--archivo"];
    args.push(file.to_str().unwrap());
    args.extend_from_slice(extra);
    run(&args, dir)
}

fn saved_epochs(project: &str) -> Vec<Value> {
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap();
    doc["fuentes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|f| f["epoca"].clone())
        .collect()
}

#[test]
fn deliveries_in_two_epochs_warn() {
    let d = scratch_dir("dos");
    let p = new_project(&d);
    let (code, j) = import(&p, "plan", &write_plan(&d, Some(2016.43)), &[], &d);
    assert_eq!(code, 0, "{j}");
    assert!(codes(&j).is_empty(), "{j}");

    let same = write_survey(&d, "misma", Some(2016.43));
    let (code, j) = import(&p, "topografia", &same, &[], &d);
    assert_eq!(code, 0, "{j}");
    assert!(!codes(&j).contains(&"W_EPOCA_DISTINTA".to_string()), "{j}");

    let other = write_survey(&d, "otra", None);
    let (code, j) = import(&p, "topografia", &other, &["--epoca", "2021.5"], &d);
    assert_eq!(code, 0, "the delivery still enters: {j}");
    let warning = j["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == "W_EPOCA_DISTINTA")
        .unwrap_or_else(|| panic!("no W_EPOCA_DISTINTA: {j}"));
    let message = warning["message"].as_str().unwrap();
    assert!(
        message.contains("2021.5") && message.contains("2016.43"),
        "{message}"
    );
    assert!(
        warning["hint"].as_str().unwrap().contains("D38"),
        "{warning}"
    );
    assert_eq!(
        saved_epochs(&p),
        vec![json!(2016.43), json!(2016.43), json!(2021.5)]
    );

    let undeclared = write_survey(&d, "sin", None);
    let (code, j) = import(&p, "topografia", &undeclared, &[], &d);
    assert_eq!(code, 0, "{j}");
    assert!(!codes(&j).contains(&"W_EPOCA_DISTINTA".to_string()), "{j}");
    assert_eq!(saved_epochs(&p).last(), Some(&Value::Null));
}

#[test]
fn the_epoch_is_declared_once_and_is_a_decimal_year() {
    let d = scratch_dir("una");
    let p = new_project(&d);
    let plan = write_plan(&d, Some(2016.43));
    let (code, j) = import(&p, "plan", &plan, &["--epoca", "2020"], &d);
    assert_ne!(code, 0);
    assert_eq!(j["error"]["code"], "E_CRS", "{j}");
    let (code, j) = import(&p, "plan", &plan, &["--epoca", "2016.43"], &d);
    assert_eq!(code, 0, "the same epoch twice is one declaration: {j}");

    let typo = write_survey(&d, "errata", Some(20164.0));
    let (code, j) = import(&p, "topografia", &typo, &[], &d);
    assert_ne!(code, 0);
    assert_eq!(j["error"]["code"], "E_CRS", "{j}");
    assert!(
        j["error"]["message"]
            .as_str()
            .unwrap()
            .contains("año decimal")
    );

    let (_, schema) = run(&["esquema"], &d);
    assert!(schema.to_string().contains("W_EPOCA_DISTINTA"));
}

/// RD-T10b: the project's own DXF carries the epoch its deliveries agree on, so the round trip
/// keeps `fuentes[].epoca` without `--epoca`; with two epochs it carries none.
#[test]
fn the_round_trip_through_the_own_dxf_keeps_the_epoch() {
    let d = scratch_dir("dxf");
    let p = new_project(&d);
    let (code, j) = import(&p, "plan", &write_plan(&d, Some(2016.43)), &[], &d);
    assert_eq!(code, 0, "{j}");
    let dxf = d.join("ida.dxf");
    let dxf_arg = dxf.to_str().unwrap();
    let (code, j) = run(&["-p", &p, "exportar", "dxf", "--salida", dxf_arg], &d);
    assert_eq!(code, 0, "{j}");
    assert!(
        std::fs::read_to_string(&dxf)
            .unwrap()
            .contains("REDES|1|EPOCA|2016.43")
    );

    let back_dir = d.join("vuelta");
    std::fs::create_dir_all(&back_dir).unwrap();
    let back = new_project(&back_dir);
    let (code, j) = import(&back, "dxf", &dxf, &[], &d);
    assert_eq!(code, 0, "{j}");
    assert_eq!(saved_epochs(&back), vec![json!(2016.43)]);
    let (code, j) = import(&back, "dxf", &dxf, &["--epoca", "2020"], &d);
    assert_ne!(code, 0, "the file and the command line disagree: {j}");
    assert_eq!(j["error"]["code"], "E_CRS", "{j}");

    let other = write_survey(&d, "otra", Some(2021.5));
    assert_eq!(import(&p, "topografia", &other, &[], &d).0, 0);
    let (code, j) = run(&["-p", &p, "exportar", "dxf", "--salida", dxf_arg], &d);
    assert_eq!(code, 0, "{j}");
    assert!(
        !std::fs::read_to_string(&dxf)
            .unwrap()
            .contains("REDES|1|EPOCA|")
    );
}
