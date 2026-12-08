//! F19-05: `redes exportar perfiles` through the real binary: the profiles' layers, texts and
//! table as the DXF carries them, the table equal to `redes perfil --json`, and the refusals.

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

/// A demo project in a folder of its own: `tag` keeps the tests of this binary apart.
fn demo(command: &str, tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "redes-perfiles-{command}-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let (code, env) = run(&["proyecto", command, "--salida", "p.redes"], &dir);
    assert_eq!(code, 0, "{env}");
    dir
}

fn on(dir: &Path, args: &[&str]) -> (i32, Value) {
    let all: Vec<&str> = ["-p", "p.redes"].iter().chain(args).copied().collect();
    run(&all, dir)
}

/// The (layer, value) of group `code` of every entity of kind `kind`.
fn values_of(dxf: &str, kind: &str, code: &str) -> Vec<(String, String)> {
    let start = dxf.find("2\nENTITIES\n").expect("entities");
    let lines: Vec<&str> = dxf[start..].lines().collect();
    let (mut current, mut layer) = (String::new(), String::new());
    let mut out = Vec::new();
    for pair in lines.chunks(2) {
        let (c, v) = (pair[0].trim(), pair[1]);
        match c {
            "0" => current = v.to_string(),
            "8" => layer = v.to_string(),
            _ if current == kind && c == code => out.push((layer.clone(), v.to_string())),
            _ => {}
        }
    }
    out
}

#[test]
fn the_profile_of_the_chain_has_its_layers_texts_and_the_heights_of_redes_perfil() {
    let dir = demo("cadena", "capas");
    let (code, env) = on(
        &dir,
        &[
            "exportar",
            "perfiles",
            "--colector",
            "CL-305",
            "--salida",
            "perfiles.dxf",
        ],
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["ok"], true, "{env}");
    let data = &env["data"];
    let dxf = std::fs::read_to_string(dir.join("perfiles.dxf")).expect("written");
    assert!(dxf.starts_with("0\nSECTION\n2\nHEADER\n") && dxf.ends_with("0\nEOF\n"));
    let layers: Vec<String> = serde_json::from_value(data["capas"].clone()).expect("capas");
    for layer in [
        "PERFIL_TERRENO",
        "PERFIL_RETICULA",
        "PERFIL_GUITARRA",
        "PERFIL_TITULO",
        "SAN_PERFIL_TUBO",
        "SAN_PERFIL_POZO",
    ] {
        assert!(layers.iter().any(|l| l == layer), "{layer} in {layers:?}");
        assert!(dxf.contains(&format!("0\nLAYER\n2\n{layer}\n")));
    }
    let styles = values_of(&dxf, "TEXT", "7");
    assert_eq!(styles.len() as u64, data["rotulos"].as_u64().unwrap());
    assert!(styles.iter().all(|(_, s)| s == "REDES_PERFIL"));
    assert!(dxf.contains("0\nSTYLE\n2\nREDES_PERFIL\n"));
    assert_eq!(data["escalas"]["exageracion"], 10.0);

    let profile = &data["perfiles"][0];
    let links: Vec<String> = serde_json::from_value(profile["tramos"].clone()).expect("tramos");
    assert!(links.iter().any(|l| l == "CL-305"));
    let (code, perfil) = on(
        &dir,
        &["perfil", "--tramos", &links.join(","), "--paso", "5"],
    );
    assert_eq!(code, 0, "{perfil}");
    let texts: Vec<String> = values_of(&dxf, "TEXT", "1")
        .into_iter()
        .filter(|(layer, _)| layer == "PERFIL_GUITARRA")
        .map(|(_, t)| t)
        .collect();
    for pozo in perfil["data"]["perfil"]["pozos"].as_array().expect("pozos") {
        for key in ["terreno", "tapa", "solera", "profundidad"] {
            let Some(z) = pozo[key].as_f64() else {
                continue;
            };
            let written = format!("{z:.3}");
            assert!(texts.contains(&written), "{key} {written} in the table");
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn every_collector_of_the_city_goes_side_by_side() {
    let dir = demo("ciudad", "todos");
    let (code, env) = on(
        &dir,
        &[
            "exportar",
            "perfiles",
            "--todos",
            "--red",
            "saneamiento",
            "--salida",
            "perfiles.dxf",
        ],
    );
    assert_eq!(code, 0, "{env}");
    let profiles = env["data"]["perfiles"].as_array().expect("perfiles");
    assert!(profiles.len() > 1, "{env}");
    let origins: Vec<f64> = profiles
        .iter()
        .map(|d| d["origen_x"].as_f64().unwrap())
        .collect();
    assert!(origins.windows(2).all(|w| w[1] > w[0]));
    assert_eq!(env["data"]["alcance"]["red"], "saneamiento");
    let layers = env["data"]["capas"].to_string();
    assert!(!layers.contains("AP_PERFIL"), "{layers}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_profiles_refuse_what_they_cannot_draw() {
    let dir = demo("cadena", "negativas");
    let refused = |args: &[&str], expected: &str| {
        let all: Vec<&str> = ["exportar", "perfiles", "--salida", "x.dxf"]
            .iter()
            .chain(args)
            .copied()
            .collect();
        let (code, env) = on(&dir, &all);
        assert_ne!(code, 0, "{env}");
        assert_eq!(env["ok"], false, "{env}");
        assert_eq!(env["diagnostics"][0]["code"], expected, "{env}");
    };
    refused(&["--colector", "NO-EXISTE"], "E_STATE_NOT_FOUND");
    refused(&[], "E_ARG_MISSING");
    refused(&["--colector", "CL-305", "--todos"], "E_ARG_INVALID");
    refused(
        &["--colector", "CL-305", "--solo-aprobados"],
        "E_ARG_INVALID",
    );
    refused(&["--todos", "--red", "gas"], "E_ARG_INVALID");
    refused(&["--todos", "--escala-v", "0"], "E_ARG_INVALID");
    refused(&["--todos", "--solo-aprobados"], "E_ARG_INVALID");
    assert!(!dir.join("x.dxf").exists());

    let (code, env) = on(
        &dir,
        &[
            "--dry-run",
            "exportar",
            "perfiles",
            "--todos",
            "--salida",
            "d.dxf",
        ],
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["dry_run"], true);
    assert!(
        env["data"]["colectores"]
            .as_array()
            .is_some_and(|c| !c.is_empty())
    );
    assert!(!dir.join("d.dxf").exists(), "a dry run writes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}
