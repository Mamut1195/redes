//! F19-04: `redes exportar planta` through the real binary: the plan's layers, blocks and labels
//! as the DXF carries them, and the refusals.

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

fn demo(command: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("redes-planta-{command}-{}", std::process::id()));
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

/// The (group code, value) pairs of the ENTITIES section.
fn entity_pairs(dxf: &str) -> Vec<(String, String)> {
    let start = dxf.find("2\nENTITIES\n").expect("entities");
    let lines: Vec<&str> = dxf[start..].lines().collect();
    lines
        .chunks(2)
        .map(|c| (c[0].trim().to_string(), c[1].to_string()))
        .collect()
}

/// The value of group `code` of every entity of kind `kind`.
fn values_of(pairs: &[(String, String)], kind: &str, code: &str) -> Vec<String> {
    let mut current = String::new();
    let mut out = Vec::new();
    for (c, v) in pairs {
        if c == "0" {
            current = v.clone();
        } else if current == kind && c == code {
            out.push(v.clone());
        }
    }
    out
}

#[test]
fn the_plan_of_the_chain_has_its_layers_blocks_and_declared_labels() {
    let dir = demo("cadena");
    let (code, env) = on(
        &dir,
        &[
            "exportar",
            "planta",
            "--salida",
            "planta.dxf",
            "--curvas",
            "5",
        ],
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["ok"], true, "{env}");
    let data = &env["data"];
    let dxf = std::fs::read_to_string(dir.join("planta.dxf")).expect("written");
    assert!(dxf.starts_with("0\nSECTION\n2\nHEADER\n") && dxf.ends_with("0\nEOF\n"));

    let layers: Vec<String> = serde_json::from_value(data["capas"].clone()).expect("capas");
    for layer in &layers {
        assert!(
            dxf.contains(&format!("0\nLAYER\n2\n{layer}\n")),
            "{layer} in the table"
        );
    }
    assert!(
        layers
            .iter()
            .any(|l| l.starts_with("AP_") && l.contains("_DN"))
    );
    assert!(
        layers
            .iter()
            .any(|l| l.starts_with("SAN_") && l.ends_with("_PENDIENTE"))
    );
    assert!(layers.iter().any(|l| l == "CURVAS_MAESTRAS"));

    let blocks: Vec<String> = serde_json::from_value(data["bloques"].clone()).expect("bloques");
    for block in ["REDES_POZO", "REDES_VALVULA", "REDES_UNIDAD"] {
        assert!(blocks.iter().any(|b| b == block), "{block} in {blocks:?}");
        assert!(dxf.contains(&format!("0\nBLOCK\n8\n0\n2\n{block}\n")));
    }
    let pairs = entity_pairs(&dxf);
    let inserted = values_of(&pairs, "INSERT", "2");
    assert_eq!(inserted.len() as u64, data["simbolos"].as_u64().unwrap());
    assert!(inserted.iter().all(|b| blocks.contains(b)));

    let texts = values_of(&pairs, "TEXT", "1");
    assert_eq!(texts.len() as u64, data["rotulos"].as_u64().unwrap());
    assert!(
        values_of(&pairs, "TEXT", "7")
            .iter()
            .all(|s| s == "REDES_PLANTA")
    );
    assert!(dxf.contains("0\nSTYLE\n2\nREDES_PLANTA\n"));
    assert!(
        texts
            .iter()
            .any(|t| t.starts_with("TB-") && t.contains("DN")),
        "{texts:?}"
    );
    for z in ["30", "31"] {
        for kind in ["INSERT", "TEXT", "VERTEX", "POLYLINE"] {
            assert!(
                values_of(&pairs, kind, z).iter().all(|v| v == "0.0"),
                "{kind} off Z = 0"
            );
        }
    }
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_plan_never_writes_a_length_or_slope_nobody_declared() {
    let dir = demo("ciudad");
    let (code, env) = on(&dir, &["exportar", "planta", "--salida", "planta.dxf"]);
    assert_eq!(code, 0, "{env}");
    let dxf = std::fs::read_to_string(dir.join("planta.dxf")).expect("written");
    let texts = values_of(&entity_pairs(&dxf), "TEXT", "1");
    assert!(!texts.is_empty());
    assert!(
        texts.iter().all(|t| !t.contains("(soleras)")),
        "the plan does not derive a slope"
    );
    let crowded = env_number(&dir, "rotulos_apretados");
    let objects = env_number(&dir, "objetos");
    assert!(crowded * 20 <= objects, "{crowded} crowded of {objects}");
    let _ = std::fs::remove_dir_all(&dir);
}

fn env_number(dir: &Path, key: &str) -> u64 {
    let (code, env) = on(dir, &["exportar", "planta", "--salida", "otra.dxf"]);
    assert_eq!(code, 0, "{env}");
    env["data"][key].as_u64().expect(key)
}

#[test]
fn the_plan_keeps_the_scope_and_refuses_what_it_cannot_do() {
    let dir = demo("demo");
    let (code, env) = on(
        &dir,
        &[
            "exportar",
            "planta",
            "--salida",
            "a.dxf",
            "--solo-aprobados",
        ],
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["alcance"]["solo_aprobados"], true);
    let (code, env) = on(
        &dir,
        &["exportar", "planta", "--salida", "b.dxf", "--red", "gas"],
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false);
    assert_eq!(env["diagnostics"][0]["code"], "E_ARG_INVALID");
    let (code, env) = on(
        &dir,
        &["exportar", "planta", "--salida", "c.dxf", "--curvas", "0"],
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["diagnostics"][0]["code"], "E_ARG_INVALID");
    let (code, env) = on(
        &dir,
        &["--dry-run", "exportar", "planta", "--salida", "d.dxf"],
    );
    assert_eq!(code, 0, "{env}");
    assert!(!dir.join("d.dxf").exists(), "a dry run writes nothing");
    let _ = std::fs::remove_dir_all(&dir);
}
