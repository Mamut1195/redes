//! Vista de cerca (VR-03, D151): the versioned chain demo is baked with every recipe, its pieces
//! beside it, and stays up to date with the recipes without Blender (D-3 (a)). Runs the real
//! binary, without Blender: a recipe that changed without baking the chain again needs Blender
//! and fails here. To bake it again: `scripts/hornear-cadena.ps1` (docs/04).

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake::LoadedRecipe;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const CHAIN: &str = "cadena-completa.redes";
const REBAKE: &str = "the versioned chain is not up to date with the recipes: run scripts/hornear-cadena.ps1 (Blender 5.1)";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The recipes in the order `scripts/hornear-cadena.ps1` bakes them (as `empaquetar.ps1`): the
/// manhole first, the pipe last.
fn recipes() -> Vec<String> {
    let mut middle: Vec<String> = std::fs::read_dir(repo().join("tools/blender"))
        .unwrap()
        .filter_map(|e| {
            let name = e.unwrap().file_name().to_string_lossy().into_owned();
            name.strip_suffix(".receta.json").map(str::to_string)
        })
        .filter(|n| n != "build_manhole" && n != "build_pipe")
        .collect();
    middle.sort();
    let mut all = vec!["build_manhole".to_string()];
    all.extend(middle);
    all.push("build_pipe".to_string());
    all
}

/// Copies the versioned chain with what it cites (terrain, lock, catalogues, manifest and baked
/// pieces) to a scratch folder; returns the copied `.redes`.
fn copy_the_chain(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let demo = repo().join("demo");
    for entry in std::fs::read_dir(&demo).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_file() && (file.starts_with("cadena-completa.") || file == "biblioteca.json") {
            std::fs::copy(&path, dir.join(&file)).unwrap();
        }
    }
    copy_tree(&demo.join("biblioteca"), &dir.join("biblioteca"));
    copy_tree(&demo.join("catalogos"), &dir.join("catalogos"));
    dir.join(CHAIN)
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).unwrap();
    for entry in entries {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// Every file under `dir` with its bytes, by its path relative to `dir`.
fn files_of(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(folder) = pending.pop() {
        for entry in std::fs::read_dir(&folder).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let rel = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                files.insert(rel, std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// `redes` on `project` without Blender, with the official layer of the repo and no shared
/// library of the user (F20-13).
fn redes(project: &Path, args: &[&str]) -> (i32, serde_json::Value) {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env("REDES_BLENDER", NO_BLENDER)
        .env("REDES_BIBLIOTECA", dir.join("compartida-ausente"))
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    (out.status.code().unwrap_or(-1), v)
}

fn bake(project: &Path, recipe: &str, dry: bool) -> (i32, serde_json::Value) {
    let mut args = vec![];
    if dry {
        args.push("--dry-run");
    }
    args.extend([
        "biblioteca",
        "hornear",
        "--receta",
        recipe,
        "--sin-blend",
        "--sin-compartida",
    ]);
    // `--dry-run` is a global flag: it goes before `-p` too, but clap takes it anywhere.
    redes(project, &args)
}

/// CA-13: every recipe bakes the versioned chain from its cache, without Blender, and the
/// `.redes`, its manifest and every piece stay byte for byte (D-3 (a)).
#[test]
fn ca13_the_versioned_chain_rebakes_from_its_cache_without_blender_byte_for_byte() {
    let project = copy_the_chain("vista-cerca-ca13");
    let dir = project.parent().unwrap().to_path_buf();
    let before = files_of(&dir);
    assert!(
        before
            .keys()
            .any(|f| f.starts_with("biblioteca/horneado/") && f.ends_with(".glb")),
        "the chain is versioned with its baked pieces: {REBAKE}"
    );
    for recipe in recipes() {
        let (code, v) = bake(&project, &recipe, false);
        assert_eq!(code, 0, "{recipe}: {REBAKE}\n{v}");
        assert_eq!(v["ok"], true, "{recipe}: {v}");
        assert_eq!(
            v["data"]["horneado"]["horneadas"], 0,
            "{recipe}: everything served from the cache: {v}"
        );
    }
    let after = files_of(&dir);
    let changed: Vec<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|f| before.get(*f) != after.get(*f))
        .collect();
    assert!(changed.is_empty(), "{REBAKE}: changed {changed:?}");
}

/// CA-14: the versioned chain opens (`ok:true`, exit 0); every link draws a baked piece with its
/// file beside the chain, and every node a recipe draws has its piece or is reported unbaked with
/// `W_PARAMETRO_FALTANTE` and what it lacks.
#[test]
fn ca14_the_versioned_chain_opens_with_every_piece_or_its_warning() {
    let project = copy_the_chain("vista-cerca-ca14");
    let dir = project.parent().unwrap().to_path_buf();
    let (code, v) = redes(&project, &["proyecto", "info"]);
    assert_eq!((code, &v["ok"]), (0, &serde_json::json!(true)), "{v}");

    let saved: serde_json::Value =
        serde_json::from_slice(&std::fs::read(&project).unwrap()).unwrap();
    let manifest: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("biblioteca.json")).expect(REBAKE)).unwrap();
    assert_eq!(saved["biblioteca"], "biblioteca.json", "{REBAKE}");
    let piece_file = |id: &str| -> Option<PathBuf> {
        let piece = manifest["piezas"]
            .as_array()?
            .iter()
            .find(|p| p["id"] == id)?;
        Some(dir.join(piece["archivo"].as_str()?))
    };
    let mut lacking_pieces = Vec::new();
    for link in saved["links"].as_array().unwrap() {
        let code = link["code"].as_str().unwrap();
        match link["modelo"].as_str() {
            Some(id) if piece_file(id).is_some_and(|f| f.is_file()) => {}
            other => lacking_pieces.push(format!("{code}: {other:?}")),
        }
    }
    assert!(
        lacking_pieces.is_empty(),
        "links without a baked piece: {lacking_pieces:?}"
    );

    let p = redes_core::project_io::load(&project).unwrap();
    for recipe in recipes() {
        let contract = repo().join(format!("tools/blender/{recipe}.receta.json"));
        let loaded = LoadedRecipe::load(&contract).unwrap();
        let (code, v) = bake(&project, &recipe, true);
        assert_eq!(code, 0, "{recipe}: {v}");
        let unbaked: Vec<&str> = v["data"]["sin_hornear"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|o| o["codigo"].as_str())
            .collect();
        let warned = |code: &str| {
            v["warnings"].as_array().unwrap().iter().any(|w| {
                w["code"] == "W_PARAMETRO_FALTANTE"
                    && w["message"]
                        .as_str()
                        .is_some_and(|m| m.starts_with(&format!("{code}: sin ")))
            })
        };
        for n in p
            .nodes
            .iter()
            .filter(|n| !n.deleted && loaded.recipe.applies_to(n))
        {
            match &n.modelo {
                Some(id) => assert!(
                    piece_file(id).is_some_and(|f| f.is_file()),
                    "{recipe}: {} draws {id}, which is not beside the chain",
                    n.code
                ),
                None => assert!(
                    unbaked.contains(&n.code.as_str()) && warned(&n.code),
                    "{recipe}: {} has no piece and no W_PARAMETRO_FALTANTE: {v}",
                    n.code
                ),
            }
        }
    }
}
