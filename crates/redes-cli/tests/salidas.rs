//! F18-08: the outputs that were missing, through the real binary: `--solo-aprobados` in the
//! GeoJSON, one network per DXF or GeoJSON (`--red`) and the terrain's TIN (`--terreno`).

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not an envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    (out.status.code().unwrap_or(-1), envelope)
}

fn demo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("redes-salidas-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (code, env) = run(&["proyecto", "demo", "--salida", "p.redes"], &dir);
    assert_eq!(code, 0, "{env}");
    dir
}

fn on_demo(dir: &Path, args: &[&str]) -> (i32, Value) {
    let all: Vec<&str> = ["-p", "p.redes"].iter().chain(args).copied().collect();
    run(&all, dir)
}

fn read_json(path: PathBuf) -> Value {
    serde_json::from_str(&std::fs::read_to_string(path).expect("written")).expect("JSON")
}

fn codes(geojson: &Value) -> Vec<String> {
    geojson["features"]
        .as_array()
        .expect("features")
        .iter()
        .filter_map(|f| f["properties"]["codigo"].as_str().map(str::to_string))
        .collect()
}

fn refused_with(code: i32, env: &Value, expected: &str) {
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false, "{env}");
    assert_eq!(env["diagnostics"][0]["code"], expected, "{env}");
}

#[test]
fn the_geojson_carries_only_the_approved_when_asked() {
    let dir = demo("aprobados");
    let (code, env) = on_demo(&dir, &["exportar", "geojson", "--salida", "todo.geojson"]);
    assert_eq!(code, 0, "{env}");
    let everything = read_json(dir.join("todo.geojson"));
    let all = codes(&everything);
    let in_state = |state: &str| -> Vec<String> {
        everything["features"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|f| f["properties"]["estado"] == state)
            .map(|f| f["properties"]["codigo"].as_str().unwrap().to_string())
            .collect()
    };
    let pending = in_state("pendiente");
    let newly = pending
        .first()
        .expect("the demo has pending objects")
        .clone();
    let (code, env) = on_demo(&dir, &["objeto", "aprobar", "--codigo", &newly]);
    assert_eq!(code, 0, "{env}");
    let mut approved = in_state("aprobado");
    approved.push(newly.clone());

    let (code, env) = on_demo(
        &dir,
        &[
            "exportar",
            "geojson",
            "--salida",
            "aprobados.geojson",
            "--solo-aprobados",
        ],
    );
    assert_eq!(code, 0, "{env}");
    assert!(approved.len() < all.len(), "the demo is not all approved");
    assert_eq!(env["data"]["features"], approved.len(), "{env}");
    assert_eq!(env["data"]["alcance"]["solo_aprobados"], true);
    assert_eq!(env["data"]["omitidos"], all.len() - approved.len(), "{env}");
    let mut written = codes(&read_json(dir.join("aprobados.geojson")));
    written.sort();
    approved.sort();
    assert_eq!(written, approved);
    assert!(written.contains(&newly));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn one_network_per_dxf_and_per_geojson() {
    let dir = demo("red");
    let dxf = |red: Option<&str>, out: &str| {
        let mut args = vec!["exportar", "dxf", "--salida", out];
        args.extend(red.iter().flat_map(|r| ["--red", *r]));
        let (code, env) = on_demo(&dir, &args);
        assert_eq!(code, 0, "{env}");
        let text = std::fs::read_to_string(dir.join(out)).expect("DXF written");
        (env["data"]["entidades"].as_u64().unwrap(), text, env)
    };
    let (all, _, _) = dxf(None, "todo.dxf");
    let (water, water_text, env) = dxf(Some("agua"), "agua.dxf");
    let (sewer, sewer_text, _) = dxf(Some("saneamiento"), "saneamiento.dxf");
    assert_eq!(env["data"]["alcance"]["red"], "agua");
    assert_eq!(env["data"]["omitidos"], all - water, "{env}");
    assert!(water > 0 && sewer > 0);
    assert_eq!(water + sewer, all, "the demo has no common objects");
    assert!(water_text.contains("ROT_AP_") && !water_text.contains("ROT_SAN_"));
    assert!(sewer_text.contains("ROT_SAN_") && !sewer_text.contains("ROT_AP_"));

    let (code, env) = on_demo(
        &dir,
        &[
            "exportar",
            "geojson",
            "--salida",
            "saneamiento.geojson",
            "--red",
            "saneamiento",
        ],
    );
    assert_eq!(code, 0, "{env}");
    let features = read_json(dir.join("saneamiento.geojson"));
    assert_eq!(codes(&features).len() as u64, sewer);
    assert!(features["features"].as_array().unwrap().iter().all(|f| {
        f["properties"]["familia"]
            .as_str()
            .unwrap()
            .starts_with("saneamiento.")
    }));

    for format in ["dxf", "geojson"] {
        let (code, env) = on_demo(
            &dir,
            &[
                "exportar",
                format,
                "--salida",
                "x.out",
                "--red",
                "electrica",
            ],
        );
        refused_with(code, &env, "E_ARG_INVALID");
    }
    assert!(
        !dir.join("x.out").exists(),
        "a refused export writes nothing"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_terrain_goes_out_as_its_triangles() {
    let dir = demo("terreno");
    let (code, env) = on_demo(&dir, &["exportar", "dxf", "--salida", "t.dxf", "--terreno"]);
    assert_eq!(code, 0, "{env}");
    let faces = env["data"]["terreno"]["caras"].as_u64().expect("caras");
    assert!(faces > 0, "{env}");
    assert_eq!(env["data"]["terreno"]["capa"], "TERRENO");
    let text = std::fs::read_to_string(dir.join("t.dxf")).unwrap();
    assert_eq!(
        text.matches("0\n3DFACE\n8\nTERRENO\n").count() as u64,
        faces
    );

    let (code, env) = on_demo(
        &dir,
        &["exportar", "geojson", "--salida", "t.geojson", "--terreno"],
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["terreno"]["triangulos"], faces, "{env}");
    let doc = read_json(dir.join("t.geojson"));
    let terrain = doc["features"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(terrain["properties"]["capa"], "terreno");
    assert_eq!(terrain["geometry"]["type"], "MultiPolygon");
    assert_eq!(
        terrain["geometry"]["coordinates"].as_array().unwrap().len() as u64,
        faces
    );

    let (code, env) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "S",
            "--crs",
            "EPSG:32717",
            "--salida",
            "s.redes",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{env}");
    for format in ["dxf", "geojson"] {
        let (code, env) = run(
            &[
                "-p",
                "s.redes",
                "exportar",
                format,
                "--salida",
                "s.out",
                "--terreno",
            ],
            &dir,
        );
        refused_with(code, &env, "E_ARG_INVALID");
    }
    let _ = std::fs::remove_dir_all(&dir);
}
