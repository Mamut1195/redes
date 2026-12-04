//! Typed errors (F15-06, RD-T4c): the real binary answers each error with the code and the exit
//! code `redes esquema` publishes for it, and a missing file and a denied one are told apart.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope = serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{e}: {stdout}"));
    (out.status.code().unwrap_or(-1), envelope)
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-errores-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temporary folder");
    d
}

fn catalogue(dir: &Path) -> BTreeMap<String, i64> {
    let (_, j) = run(&["esquema"], dir);
    j["data"]["codigos_error"]
        .as_array()
        .expect("codigos_error")
        .iter()
        .map(|row| {
            (
                row[0].as_str().expect("code").to_string(),
                row[2].as_i64().expect("exit code"),
            )
        })
        .collect()
}

fn new_project(dir: &Path) -> String {
    let path = dir.join("p.redes");
    let p = path.to_str().expect("utf-8 path").to_string();
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "x",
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

/// The code of the envelope's error and the exit code, checked against the catalogue.
fn assert_published(catalogue: &BTreeMap<String, i64>, exit: i32, j: &Value, expected: &str) {
    assert_eq!(j["ok"], false, "{j}");
    assert_eq!(j["error"]["code"], expected, "{j}");
    assert_eq!(j["meta"]["exit_code"], exit, "{j}");
    let published = catalogue
        .get(expected)
        .unwrap_or_else(|| panic!("{expected} is not in `redes esquema`"));
    assert_eq!(
        i64::from(exit),
        *published,
        "{expected}: binary vs catalogue"
    );
}

#[test]
fn each_error_exits_with_the_code_the_catalogue_publishes() {
    let d = tempdir("catalogo");
    let catalogue = catalogue(&d);
    for (code, exit) in &catalogue {
        assert_eq!(*exit != 0, code.starts_with("E_"), "{code}: {exit}");
    }

    let (exit, j) = run(&["proyecto", "info"], &d);
    assert_published(&catalogue, exit, &j, "E_PROJ_NOT_FOUND");

    let (exit, j) = run(&["proyecto", "nuevo", "--nombre", "x"], &d);
    assert_published(&catalogue, exit, &j, "E_CRS");

    let p = new_project(&d);
    let missing = d.join("no-existe.json");
    let (exit, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "plan",
            "--archivo",
            missing.to_str().expect("utf-8"),
        ],
        &d,
    );
    assert_published(&catalogue, exit, &j, "E_IO_NOT_FOUND");

    let (exit, j) = run(
        &["proyecto", "diff", "--a", &p, "--b", &p, "--solo", "otro"],
        &d,
    );
    assert_published(&catalogue, exit, &j, "E_ARG_INVALID");

    // RD-T4c: the catalogue said 7 for E_TOPO_PUNTO and the binary exited with 3.
    let survey = d.join("repetido.topografia.json");
    let point = |n: &str, e: f64| {
        json!({ "numero": n, "e": e, "n": 9_796_000.0, "z": 2500.0,
                "descripcion": "TN", "clase": "terreno" })
    };
    std::fs::write(
        &survey,
        json!({
            "schema": "redes.topografia/1", "nombre": "r", "crs": "EPSG:32717",
            "datum_vertical": "egm2008",
            "puntos": [point("1", 760_000.0), point("1", 760_010.0), point("2", 760_005.0)]
        })
        .to_string(),
    )
    .expect("writes the survey");
    let (exit, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            survey.to_str().expect("utf-8"),
        ],
        &d,
    );
    assert_published(&catalogue, exit, &j, "E_TOPO_PUNTO");
    assert_eq!(exit, 3);
}

/// Before F15-06 any failed read was E_IO_NOT_FOUND. On Windows, reading a folder as a project
/// is refused by the system with «Acceso denegado»: that is a permission, not a missing file.
#[test]
fn a_missing_project_and_a_denied_one_get_different_codes() {
    let d = tempdir("permiso");
    let catalogue = catalogue(&d);
    let missing = d.join("no-existe.redes");
    let (exit, j) = run(
        &["-p", missing.to_str().expect("utf-8"), "proyecto", "info"],
        &d,
    );
    assert_published(&catalogue, exit, &j, "E_IO_NOT_FOUND");

    let folder = d.join("carpeta.redes");
    std::fs::create_dir_all(&folder).expect("folder");
    let (exit, j) = run(
        &["-p", folder.to_str().expect("utf-8"), "proyecto", "info"],
        &d,
    );
    if cfg!(windows) {
        assert_published(&catalogue, exit, &j, "E_IO_PERMISSION");
    } else {
        assert_ne!(j["error"]["code"], "E_IO_NOT_FOUND", "{j}");
        assert_eq!(exit, 7, "{j}");
    }
}
