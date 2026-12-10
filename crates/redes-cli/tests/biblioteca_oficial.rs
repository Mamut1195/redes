//! The official layer and the paths that lead into the layers, on the real binary (F25-12).
//!
//! `biblioteca validar --capa biblioteca-oficial --estricto` passes without a single warning (the
//! CI runs it), and `--estricto` turns a warning into `E_BIB_ESTRICTO`. `biblioteca hornear` takes
//! a recipe named by its name from the official layer, with the key `tools/blender` gives it. A
//! loose `.glb` imported with `--capa` becomes an element of that layer. Every test names its own
//! layers: none reads or writes the user's real profile.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn official() -> PathBuf {
    repo().join("biblioteca-oficial")
}

/// The binary in `dir` with the official layer of the repo and the other two under `dir`.
fn redes(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .env("REDES_BIBLIOTECA_OFICIAL", official())
        .env("REDES_BIBLIOTECA", dir.join("empresa"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario"))
        .env_remove("APPDATA")
        .env_remove("REDES_RECETAS")
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope =
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout}"));
    (out.status.code().unwrap_or(-1), envelope)
}

fn codes(env: &Value) -> Vec<&str> {
    env["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str())
        .collect()
}

#[test]
fn the_official_layer_is_valid_without_a_single_warning() {
    let dir = scratch_dir("oficial-estricta");
    let layer = official();
    let (code, env) = redes(
        &[
            "biblioteca",
            "validar",
            "--capa",
            layer.to_str().unwrap(),
            "--estricto",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{env}");
    assert!(codes(&env).is_empty(), "{env}");
    let elements = env["data"]["elementos"].as_array().unwrap();
    assert_eq!(elements.len(), 36);
    assert!(elements.iter().all(|e| e["estado"] == "valido"), "{env}");
    assert_eq!(env["data"]["indice"], "al_dia");
}

/// A copy of the official elbow under `dir/capa`, with the citation of its sheet blanked: an
/// element that enters with a warning (`W_DESPIECE_INVALIDO`).
fn elbow_with_a_warning(dir: &Path) -> PathBuf {
    let from = official().join("accesorios/codo/1.0");
    let to = dir.join("capa/accesorios/codo/1.0");
    std::fs::create_dir_all(&to).unwrap();
    std::fs::copy(from.join("modelo.glb"), to.join("modelo.glb")).unwrap();
    let text = std::fs::read_to_string(from.join("elemento.json")).unwrap();
    let mut manifest: Value = serde_json::from_str(&text).unwrap();
    manifest["ficha"]["fuente"]["cita"] = Value::from("");
    manifest
        .as_object_mut()
        .unwrap()
        .get_mut("origen")
        .unwrap()
        .as_object_mut()
        .unwrap()
        .remove("fuente");
    std::fs::write(
        to.join("elemento.json"),
        serde_json::to_string_pretty(&manifest).unwrap(),
    )
    .unwrap();
    to
}

#[test]
fn strict_turns_a_warning_into_a_failure_and_indexes_nothing() {
    let dir = scratch_dir("oficial-aviso");
    let element = elbow_with_a_warning(&dir);
    let folder = element.to_str().unwrap();
    let (code, env) = redes(&["biblioteca", "validar", "--elemento", folder], &dir);
    assert_eq!(code, 0, "{env}");
    assert_eq!(codes(&env), ["W_DESPIECE_INVALIDO"]);

    let (code, env) = redes(
        &["biblioteca", "validar", "--elemento", folder, "--estricto"],
        &dir,
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["ok"], false);
    assert_eq!(env["error"]["code"], "E_BIB_ESTRICTO", "{env}");

    let layer = dir.join("capa");
    let (code, env) = redes(
        &[
            "biblioteca",
            "validar",
            "--capa",
            layer.to_str().unwrap(),
            "--estricto",
            "--indexar",
        ],
        &dir,
    );
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["error"]["code"], "E_BIB_ESTRICTO", "{env}");
    assert!(!layer.join("indice.json").exists());
}

/// `hornear --receta <given> --parametros codo.json --dry-run` in `dir`: the recipe it loaded and
/// the key of the set.
fn dry_elbow_bake(dir: &Path, given: &str) -> (String, String) {
    let params = repo().join("tools/blender/piloto/fittings/codo.json");
    let (code, env) = redes(
        &[
            "--dry-run",
            "biblioteca",
            "hornear",
            "--receta",
            given,
            "--parametros",
            params.to_str().unwrap(),
            "--carpeta",
            dir.to_str().unwrap(),
            "--sin-compartida",
        ],
        dir,
    );
    assert_eq!(code, 0, "{env}");
    (
        env["data"]["contrato"].as_str().unwrap().replace('\\', "/"),
        env["data"]["juegos"][0]["clave"]
            .as_str()
            .unwrap()
            .to_string(),
    )
}

#[test]
fn a_recipe_named_by_its_name_comes_from_the_official_layer_with_the_same_key() {
    let dir = scratch_dir("oficial-hornear");
    let (contract, key) = dry_elbow_bake(&dir, "build_elbow");
    assert!(
        contract.ends_with("biblioteca-oficial/accesorios/codo/1.0/fuente/build_elbow.receta.json"),
        "{contract}"
    );
    let tools = repo().join("tools/blender/build_elbow.receta.json");
    let (_, tools_key) = dry_elbow_bake(&dir, tools.to_str().unwrap());
    assert_eq!(key, tools_key);
    assert!(
        !official()
            .join("accesorios/codo/1.0/fuente/__pycache__")
            .exists(),
        "nothing is ever run in the official layer"
    );
}

/// The user's piece of F20-15 (its `.glb` and its breakdown) copied into `dir`.
fn loose_piece(dir: &Path) -> PathBuf {
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/pieza_propia");
    for file in [
        "valvula_compuerta_ejemplo.glb",
        "valvula_compuerta_ejemplo.despiece.json",
    ] {
        std::fs::copy(fixtures.join(file), dir.join(file)).unwrap();
    }
    dir.join("valvula_compuerta_ejemplo.glb")
}

#[test]
fn a_loose_glb_imported_into_a_layer_becomes_an_element_of_it() {
    let dir = scratch_dir("oficial-suelto");
    let glb = loose_piece(&dir);
    let import = |extra: &[&str]| {
        let mut args = vec![
            "biblioteca",
            "importar",
            "--glb",
            glb.to_str().unwrap(),
            "--familia",
            "agua.valvula",
            "--subtipo",
            "compuerta",
            "--capa",
            "usuario",
        ];
        args.extend_from_slice(extra);
        redes(&args, &dir)
    };
    let (code, env) = import(&[]);
    assert_ne!(code, 0, "{env}");
    assert_eq!(env["error"]["code"], "E_ARG_MISSING", "{env}");

    let (code, env) = import(&["--licencia", "CC-BY-4.0", "--autor", "Prueba F25-12"]);
    assert_eq!(code, 0, "{env}");
    assert_eq!(
        env["data"]["referencia"], "usuario/agua-valvula/valvula-compuerta-ejemplo@1.0",
        "{env}"
    );
    let element = dir.join("usuario/agua-valvula/valvula-compuerta-ejemplo/1.0");
    assert!(element.join("modelo.glb").is_file());
    assert_eq!(
        std::fs::read(element.join("modelo.glb")).unwrap(),
        std::fs::read(&glb).unwrap(),
        "the model as modelled, not normalised"
    );
    let (code, env) = redes(
        &[
            "biblioteca",
            "validar",
            "--elemento",
            element.to_str().unwrap(),
        ],
        &dir,
    );
    assert_eq!(code, 0, "{env}");
    assert_eq!(env["data"]["despiece"]["estado"], "valido", "{env}");
    let manifest: Value =
        serde_json::from_slice(&std::fs::read(element.join("elemento.json")).unwrap()).unwrap();
    assert_eq!(manifest["licencia"], "CC-BY-4.0");
    assert_eq!(manifest["nivel"], 1);
    assert_eq!(manifest["triangulos"], env["data"]["triangulos"]["medidos"]);
    let staged: Vec<_> = std::fs::read_dir(&dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.contains(".elemento-"))
        .collect();
    assert!(staged.is_empty(), "left behind: {staged:?}");
    assert!(
        !dir.join("biblioteca.json").exists(),
        "a piece imported into a layer is not written in the project's library"
    );
}
