//! The survey quality report with the real binary (F21-04): `importar topografia` and
//! `reimportar` add a `calidad` block and `W_TOPO_*` warnings with coordinates, `ok` stays true
//! and the exit code 0, and the thresholds are the user's.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

const E0: f64 = 760_000.0;
const N0: f64 = 9_796_000.0;

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-calidad-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (code, envelope)
}

fn new_project(dir: &Path) -> String {
    let p = dir.join("p.redes").to_str().unwrap().to_string();
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "t",
            "--crs",
            "EPSG:32717",
            "--salida",
            &p,
        ],
        dir,
    );
    assert_eq!(code, 0, "{j}");
    p
}

fn ground(x: f64, y: f64) -> f64 {
    2400.0 + 0.05 * x + 0.02 * y
}

/// A point every 10 m over 200 m, but for an 80 m square in the middle nobody walked into.
fn grid(gap: bool) -> Vec<(String, f64, f64, f64)> {
    let mut points = Vec::new();
    for j in 0..=20 {
        for i in 0..=20 {
            let (x, y) = (f64::from(i) * 10.0, f64::from(j) * 10.0);
            if gap && x > 60.0 && x < 140.0 && y > 60.0 && y < 140.0 {
                continue;
            }
            points.push((format!("{}", points.len() + 1), x, y, ground(x, y)));
        }
    }
    points
}

fn write_survey(dir: &Path, name: &str, points: &[(String, f64, f64, f64)]) -> String {
    let path = dir.join(name);
    let puntos: Vec<Value> = points
        .iter()
        .map(|(num, x, y, z)| {
            json!({"numero": num, "e": E0 + x, "n": N0 + y, "z": z,
                   "descripcion": "TN", "clase": "terreno"})
        })
        .collect();
    let survey = json!({
        "schema": "redes.topografia/1", "nombre": name, "crs": "EPSG:32717",
        "datum_vertical": "egm2008", "puntos": puntos
    });
    std::fs::write(&path, survey.to_string()).unwrap();
    path.to_str().unwrap().to_string()
}

fn warning<'a>(j: &'a Value, code: &str) -> Option<&'a Value> {
    j["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == code)
}

#[test]
fn a_sparse_survey_imports_with_long_triangle_warnings_in_the_gap() {
    let d = tempdir("escasa");
    let p = new_project(&d);
    let survey = write_survey(&d, "escasa.json", &grid(true));
    let (code, j) = run(
        &["-p", &p, "importar", "topografia", "--archivo", &survey],
        &d,
    );
    assert_eq!((code, &j["ok"]), (0, &json!(true)), "{j}");
    assert_eq!(j["meta"]["exit_code"], 0);
    let calidad = &j["data"]["calidad"];
    assert_eq!(calidad["parametros"]["lado_max_m"], 50.0);
    assert!(
        calidad["triangulos_largos"]["total"].as_u64().unwrap() > 0,
        "{calidad}"
    );
    assert!(
        calidad["densidad"]["puntos_por_ha_mediana"]
            .as_f64()
            .is_some()
    );

    let w = warning(&j, "W_TOPO_TRIANGULOS_LARGOS").expect("a long-triangle warning");
    assert_eq!(w["severity"], "warning");
    assert!(w["message"].as_str().unwrap().contains("50 m"), "{w}");
    let places = w["details"]["ubicaciones"].as_array().unwrap();
    assert!(!places.is_empty());
    for place in places {
        let (x, y) = (
            place["e"].as_f64().unwrap() - E0,
            place["n"].as_f64().unwrap() - N0,
        );
        assert!(
            (60.0..=140.0).contains(&x) && (60.0..=140.0).contains(&y),
            "({x}, {y}) is in the gap"
        );
        assert!(place["valor"].as_f64().unwrap() > 50.0);
    }
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    assert_eq!(info["data"]["terreno"]["puntos_levantamiento"], 441 - 49);

    // The user's threshold: at 200 m there is no sparse zone.
    let (code, j) = run(
        &[
            "-p",
            &p,
            "--dry-run",
            "importar",
            "topografia",
            "--archivo",
            &survey,
            "--lado-max",
            "200",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["calidad"]["parametros"]["lado_max_m"], 200.0);
    assert!(warning(&j, "W_TOPO_TRIANGULOS_LARGOS").is_none(), "{j}");
}

#[test]
fn duplicates_and_a_spike_are_warned_with_coordinates_and_numbers() {
    let d = tempdir("espiga");
    let p = new_project(&d);
    let mut points = grid(false);
    points.push(("dup".into(), 30.0, 30.0, ground(30.0, 30.0)));
    let spike = points
        .iter()
        .position(|q| q.1 == 100.0 && q.2 == 100.0)
        .unwrap();
    points[spike].3 += 3.0;
    let spike_number = points[spike].0.clone();
    let survey = write_survey(&d, "espiga.json", &points);
    let (code, j) = run(
        &["-p", &p, "importar", "topografia", "--archivo", &survey],
        &d,
    );
    assert_eq!((code, &j["ok"]), (0, &json!(true)), "{j}");

    let dup = warning(&j, "W_TOPO_DUPLICADOS").expect("a duplicate warning");
    let place = &dup["details"]["ubicaciones"][0];
    assert_eq!(place["e"], E0 + 30.0);
    assert_eq!(place["n"], N0 + 30.0);
    assert!(place["puntos"].to_string().contains("dup"), "{place}");

    let s = warning(&j, "W_TOPO_ESPIGAS").expect("a spike warning");
    let place = &s["details"]["ubicaciones"][0];
    assert_eq!(place["e"], E0 + 100.0);
    assert_eq!(place["n"], N0 + 100.0);
    assert_eq!(place["puntos"], json!([spike_number]));
    assert!(place["valor"].as_f64().unwrap() > 2.0);
    assert!(
        s["message"]
            .as_str()
            .unwrap()
            .contains(&format!("{:.3}", E0 + 100.0))
    );
    assert!(s["hint"].as_str().unwrap().contains("no corrige"), "{s}");

    // A higher spike threshold lets it pass.
    let (_, j) = run(
        &[
            "-p",
            &p,
            "--dry-run",
            "importar",
            "topografia",
            "--archivo",
            &survey,
            "--espiga",
            "5",
        ],
        &d,
    );
    assert!(warning(&j, "W_TOPO_ESPIGAS").is_none(), "{j}");
}

#[test]
fn a_threshold_that_is_not_a_length_is_refused() {
    let d = tempdir("umbral");
    let p = new_project(&d);
    let survey = write_survey(&d, "s.json", &grid(false));
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            &survey,
            "--lado-max",
            "0",
        ],
        &d,
    );
    assert_eq!(code, 2, "{j}");
    assert_eq!(j["ok"], false);
    assert_eq!(j["error"]["code"], "E_ARG_INVALID");
}

#[test]
fn a_reimported_plan_with_terrain_reports_its_quality() {
    let d = tempdir("reimportar");
    let p = new_project(&d);
    let plan = |terreno: Vec<Value>| {
        json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "red", "crs": "EPSG:32717" },
            "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                          "e": E0 + 20.0, "n": N0 + 20.0, "cota": 2398.0 }],
            "terreno": terreno
        })
        .to_string()
    };
    let first = d.join("plan.json");
    std::fs::write(&first, plan(Vec::new())).unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "plan",
            "--archivo",
            first.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let terreno: Vec<Value> = grid(true)
        .into_iter()
        .map(|(_, x, y, z)| json!([E0 + x, N0 + y, z]))
        .collect();
    let second = d.join("plan2.json");
    std::fs::write(&second, plan(terreno)).unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "reimportar",
            "--archivo",
            second.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!((code, &j["ok"]), (0, &json!(true)), "{j}");
    assert!(
        j["data"]["calidad"]["triangulos_largos"]["total"]
            .as_u64()
            .unwrap()
            > 0
    );
    assert!(warning(&j, "W_TOPO_TRIANGULOS_LARGOS").is_some(), "{j}");

    // Without terrain in the delivery there is nothing to report.
    let (_, j) = run(
        &[
            "-p",
            &p,
            "--dry-run",
            "importar",
            "reimportar",
            "--archivo",
            first.to_str().unwrap(),
        ],
        &d,
    );
    assert_eq!(j["data"]["calidad"], Value::Null, "{j}");
}

#[test]
fn the_schema_lists_the_quality_warnings() {
    let d = tempdir("esquema");
    let (_, j) = run(&["esquema"], &d);
    let codes = j["data"]["codigos_error"].to_string();
    for code in [
        "W_TOPO_DUPLICADOS",
        "W_TOPO_CASI_COINCIDENTES",
        "W_TOPO_TRIANGULOS_LARGOS",
        "W_TOPO_ESPIGAS",
        "W_TOPO_QUIEBRE_FUERA",
        "W_TOPO_ZONAS_SIN_PUNTOS",
        "W_TOPO_TERRAZAS",
    ] {
        assert!(codes.contains(code), "missing {code}");
    }
    let args = j["data"]["comandos"].to_string();
    for flag in [
        "lado-max",
        "espiga",
        "tolerancia-planta",
        "celda-densidad",
        "sin-terrazas",
    ] {
        assert!(args.contains(flag), "missing --{flag}");
    }
}
