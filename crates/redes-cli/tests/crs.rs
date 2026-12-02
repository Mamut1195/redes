//! CRS contract on the real binary (F21-10): `--crs` and `--transformacion` on import and export,
//! `E_CRS` with exit code 1 and its hint, and the supported list in `redes esquema`.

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
    let envelope =
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout}"));
    (out.status.code().unwrap_or(-1), envelope)
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-crs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// A WGS 84 / UTM 17S project with one manhole, and a PSAD56 plan with another one.
fn project_and_psad56_plan(d: &Path) -> (String, String) {
    let project = d.join("p.redes").display().to_string();
    let base = d.join("base.json");
    std::fs::write(
        &base,
        json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "x", "crs": "EPSG:32717" },
            "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 722100.0, "n": 9680000.0, "cota": 2500.0 }]
        })
        .to_string(),
    )
    .unwrap();
    let (code, _) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "x",
            "--crs",
            "EPSG:32717",
            "--salida",
            &project,
        ],
        d,
    );
    assert_eq!(code, 0);
    let (code, j) = run(
        &[
            "-p",
            &project,
            "importar",
            "plan",
            "--archivo",
            base.to_str().unwrap(),
        ],
        d,
    );
    assert_eq!(code, 0, "{j}");
    let plan = d.join("psad.json");
    std::fs::write(
        &plan,
        json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "x" },
            "objetos": [{ "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 722000.0, "n": 9680000.0, "cota": 2499.0 }]
        })
        .to_string(),
    )
    .unwrap();
    (project, plan.display().to_string())
}

#[test]
fn a_psad56_plan_without_its_transformation_is_e_crs_with_exit_1_and_a_hint() {
    let d = tempdir("sin");
    let (project, plan) = project_and_psad56_plan(&d);
    let (code, j) = run(
        &[
            "-p",
            &project,
            "importar",
            "plan",
            "--archivo",
            &plan,
            "--crs",
            "EPSG:24877",
        ],
        &d,
    );
    assert_eq!(code, 1, "{j}");
    assert_eq!(j["ok"], false);
    let diagnostic = &j["diagnostics"][0];
    assert_eq!(diagnostic["code"], "E_CRS");
    assert!(
        diagnostic["message"]
            .as_str()
            .unwrap()
            .contains("EPSG:3990")
    );
    assert!(
        diagnostic["hint"]
            .as_str()
            .unwrap()
            .contains("--transformacion")
    );
}

#[test]
fn a_psad56_plan_with_crs_and_transformation_on_the_command_line_is_reprojected() {
    let d = tempdir("con");
    let (project, plan) = project_and_psad56_plan(&d);
    let (code, j) = run(
        &[
            "-p",
            &project,
            "importar",
            "plan",
            "--archivo",
            &plan,
            "--crs",
            "EPSG:24877",
            "--transformacion",
            "EPSG:3990",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["crs"], "EPSG:32717");
    assert!(
        j["data"]["reproyeccion"]
            .as_str()
            .unwrap()
            .contains("EPSG:3990"),
        "{j}"
    );
    let (_, list) = run(&["-p", &project, "objeto", "lista"], &d);
    let p2 = list["data"]["items"]
        .as_array()
        .unwrap()
        .iter()
        .find(|i| i["codigo"] == "P2")
        .unwrap()
        .clone();
    assert!(
        (p2["e"].as_f64().unwrap() - 721_748.580).abs() < 0.002,
        "{p2}"
    );
    assert!(
        (p2["n"].as_f64().unwrap() - 9_679_634.982).abs() < 0.002,
        "{p2}"
    );
    let (_, info) = run(&["-p", &project, "proyecto", "info"], &d);
    let sources = info["data"]["fuentes"].to_string();
    assert!(
        sources.contains("EPSG:24877") && sources.contains("EPSG:3990"),
        "{sources}"
    );
}

#[test]
fn exports_take_crs_and_a_dxf_refuses_degrees() {
    let d = tempdir("exportar");
    let (project, _) = project_and_psad56_plan(&d);
    let geojson = d.join("red.geojson").display().to_string();
    let (code, j) = run(
        &[
            "-p",
            &project,
            "exportar",
            "geojson",
            "--salida",
            &geojson,
            "--crs",
            "EPSG:4326",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["crs"], "EPSG:4326");
    let fc: Value = serde_json::from_str(&std::fs::read_to_string(&geojson).unwrap()).unwrap();
    let lon = fc["features"][0]["geometry"]["coordinates"][0]
        .as_f64()
        .unwrap();
    assert!((-80.0..-78.0).contains(&lon), "{lon}");

    let dxf = d.join("red.dxf").display().to_string();
    let (code, j) = run(
        &[
            "-p",
            &project,
            "exportar",
            "dxf",
            "--salida",
            &dxf,
            "--crs",
            "EPSG:4326",
        ],
        &d,
    );
    assert_eq!(
        (code, j["diagnostics"][0]["code"].as_str()),
        (1, Some("E_CRS")),
        "{j}"
    );
    let (code, j) = run(
        &[
            "-p",
            &project,
            "exportar",
            "dxf",
            "--salida",
            &dxf,
            "--crs",
            "EPSG:24877",
            "--transformacion",
            "EPSG:3990",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert!(
        std::fs::read_to_string(&dxf)
            .unwrap()
            .contains("REDES|1|CRS|EPSG:24877")
    );
}

#[test]
fn a_new_project_without_crs_is_e_crs_and_writes_nothing() {
    let d = tempdir("sin-crs");
    let out = d.join("s.redes");
    for args in [
        vec!["proyecto", "nuevo", "--nombre", "s"],
        vec!["proyecto", "nuevo", "--nombre", "s", "--crs", " "],
    ] {
        let mut args = args;
        args.extend(["--salida", out.to_str().unwrap()]);
        let (code, j) = run(&args, &d);
        assert_eq!(code, 1, "{j}");
        assert_eq!(j["ok"], false);
        let diagnostic = &j["diagnostics"][0];
        assert_eq!(diagnostic["code"], "E_CRS", "{j}");
        assert!(diagnostic["message"].as_str().unwrap().contains("--crs"));
        let hint = diagnostic["hint"].as_str().unwrap();
        assert!(
            hint.contains("EPSG:31977") && hint.contains("TMQ") && hint.contains("redes esquema"),
            "{hint}"
        );
        assert!(!out.exists(), "no project is written without a CRS");
    }
}

#[test]
fn a_new_project_must_be_in_a_projected_crs_of_the_table() {
    let d = tempdir("nuevo");
    let out = d.join("g.redes").display().to_string();
    for crs in ["EPSG:4326", "EPSG:3857"] {
        let (code, j) = run(
            &[
                "proyecto", "nuevo", "--nombre", "g", "--crs", crs, "--salida", &out,
            ],
            &d,
        );
        assert_eq!(
            (code, j["diagnostics"][0]["code"].as_str()),
            (1, Some("E_CRS")),
            "{crs}: {j}"
        );
    }
    let (code, j) = run(
        &[
            "proyecto", "nuevo", "--nombre", "g", "--crs", "3116", "--salida", &out,
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["crs"], "EPSG:3116");
}

#[test]
fn the_schema_lists_the_supported_crs_and_transformations() {
    let d = tempdir("esquema");
    let (_, j) = run(&["esquema"], &d);
    let crs = &j["data"]["crs"];
    assert!(crs["admitidos"].as_str().unwrap().contains("24877"));
    assert!(crs["transformaciones"].to_string().contains("IGM Ecuador"));
    assert!(j["data"]["codigos_error"].to_string().contains("E_CRS"));
}
