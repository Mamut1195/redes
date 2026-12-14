//! Golden of `redes esquema` with the real binary (docs/fabrica/determinismo.md, «Contrato roto»):
//! the commands and their arguments, the `E_*`/`W_*` codes, `COMMAND_SPECS`, the families, the
//! CRS and the formats, as an agent reads them. A change to the contract shows here as a diff
//! that the reviewer reads and Jonnathan sees at gate 3.
//!
//! What changes without the contract changing is redacted: the versions (`meta.cli_version`,
//! `meta.engine_version`, `data.motor`), the run's duration and the host. The `REDES_*`
//! variables are removed so clap's `[env: …]` shows no value of this machine, and the paths of
//! this machine (home, temporary folder, the repository) are replaced if any text carries one.
//!
//! The first run creates `tests/snapshots/golden_esquema__esquema.snap`
//! (`cargo insta test --accept -p redes-cli --test golden_esquema`, or `INSTA_UPDATE=always`);
//! the CI runs with `INSTA_UPDATE=no`.

use std::process::Command;

use serde_json::Value;

fn esquema() -> Value {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command.arg("esquema");
    for (key, _) in std::env::vars_os() {
        if key.to_string_lossy().starts_with("REDES_") {
            command.env_remove(key);
        }
    }
    let out = command.output().expect("runs the binary");
    assert_eq!(out.status.code(), Some(0), "esquema exits with 0");
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "esquema prints an envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    })
}

/// The folders of this machine that a text could name, longest first, with what replaces them.
fn machine_paths() -> Vec<(String, &'static str)> {
    let mut paths: Vec<(String, &'static str)> = [
        (Some(env!("CARGO_MANIFEST_DIR").to_string()), "[crate]"),
        (std::env::var("TEMP").ok(), "[temp]"),
        (std::env::var("TMP").ok(), "[temp]"),
        (std::env::var("TMPDIR").ok(), "[temp]"),
        (std::env::var("APPDATA").ok(), "[appdata]"),
        (std::env::var("USERPROFILE").ok(), "[home]"),
        (std::env::var("HOME").ok(), "[home]"),
    ]
    .into_iter()
    .filter_map(|(path, mark)| path.filter(|p| p.len() > 3).map(|p| (p, mark)))
    .flat_map(|(path, mark)| {
        let slashed = path.replace('\\', "/");
        [(path, mark), (slashed, mark)]
    })
    .collect();
    paths.sort_by_key(|(path, _)| std::cmp::Reverse(path.len()));
    paths
}

fn scrub(value: &mut Value, paths: &[(String, &'static str)]) {
    match value {
        Value::String(text) => {
            for (path, mark) in paths {
                if text.contains(path.as_str()) {
                    *text = text.replace(path.as_str(), mark);
                }
            }
        }
        Value::Array(items) => items.iter_mut().for_each(|v| scrub(v, paths)),
        Value::Object(fields) => fields.values_mut().for_each(|v| scrub(v, paths)),
        _ => {}
    }
}

#[test]
fn esquema_completo() {
    let mut schema = esquema();
    assert_eq!(schema["ok"], true, "{schema}");
    scrub(&mut schema, &machine_paths());
    insta::assert_json_snapshot!("esquema", schema, {
        ".meta.cli_version" => "[version]",
        ".meta.engine_version" => "[version]",
        ".meta.duration_ms" => "[ms]",
        ".meta.host" => "[host]",
        ".data.motor" => "[version]"
    });
}
