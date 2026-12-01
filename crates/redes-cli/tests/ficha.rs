//! Contract of `redes ficha` (F20-09) with the real binary: the sheet path and status of a family
//! and subtype, «sin ficha» when none covers it, and `ok:false` ⇔ exit code ≠ 0 on bad input.

use std::path::{Path, PathBuf};
use std::process::Command;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn sheets() -> String {
    repo()
        .join("docs/familias/fichas")
        .to_string_lossy()
        .into_owned()
}

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("stdout is not an envelope ({e}): {stdout:?}"));
    (out.status.code().unwrap_or(-1), envelope)
}

fn assert_contract(code: i32, envelope: &serde_json::Value) {
    assert_eq!(envelope["command"], "ficha");
    assert_eq!(envelope["ok"] == true, code == 0, "{envelope}");
}

#[test]
fn a_manhole_gets_its_sheet_and_status() {
    let (code, env) = run(
        &[
            "ficha",
            "saneamiento.pozo",
            "inspeccion",
            "--fichas",
            &sheets(),
        ],
        &repo(),
    );
    assert_contract(code, &env);
    assert_eq!(code, 0);
    let data = &env["data"];
    assert_eq!(data["ficha"]["archivo"], "saneamiento.pozo.inspeccion.md");
    assert_eq!(data["estado"], "aprobada por el usuario");
    assert!(Path::new(data["ficha"]["ruta"].as_str().unwrap()).is_file());
    let of_family = data["fichas_de_la_familia"].as_array().unwrap();
    assert!(
        of_family
            .iter()
            .any(|f| f["archivo"] == "saneamiento.pozo.caida.md")
    );
}

#[test]
fn the_sheets_are_found_from_the_repository_without_the_option() {
    let (code, env) = run(&["ficha", "saneamiento.reactor", "uasb"], &repo());
    assert_contract(code, &env);
    assert_eq!(env["data"]["ficha"]["archivo"], "saneamiento.reactor.md");
    assert_eq!(env["data"]["estado"], "aprobada por el consejo");
}

#[test]
fn a_subtype_no_sheet_covers_says_sin_ficha() {
    let (_, schema) = run(&["esquema", "--familia", "agua.medidor"], &repo());
    let subtype = schema["data"]["familias"][0]["subtipos"][0]["clave"]
        .as_str()
        .expect("agua.medidor has subtypes")
        .to_string();
    let (code, env) = run(
        &["ficha", "agua.medidor", &subtype, "--fichas", &sheets()],
        &repo(),
    );
    assert_contract(code, &env);
    assert_eq!(code, 0);
    assert_eq!(env["data"]["estado"], "sin ficha");
    assert!(env["data"]["ficha"].is_null());
}

#[test]
fn an_unknown_family_or_subtype_fails_as_an_argument() {
    for args in [
        vec!["ficha", "no.existe"],
        vec!["ficha", "saneamiento.pozo", "no_existe"],
    ] {
        let (code, env) = run(&args, &repo());
        assert_contract(code, &env);
        assert_eq!(code, 2, "{env}");
        assert_eq!(env["error"]["code"], "E_ARG_INVALID");
    }
}

#[test]
fn a_folder_without_the_index_fails_as_not_found() {
    let empty = std::env::temp_dir().join(format!("redes-ficha-{}", std::process::id()));
    std::fs::create_dir_all(&empty).unwrap();
    let (code, env) = run(
        &[
            "ficha",
            "saneamiento.pozo",
            "inspeccion",
            "--fichas",
            &empty.to_string_lossy(),
        ],
        &repo(),
    );
    assert_contract(code, &env);
    assert_ne!(code, 0);
    assert_eq!(env["error"]["code"], "E_IO_NOT_FOUND");
}
