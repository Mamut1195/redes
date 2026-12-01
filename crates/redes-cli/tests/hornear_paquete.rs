//! `redes biblioteca hornear` outside the repo (F17-10, D23): the recipes are found by name in
//! `--recetas` or in `tools/blender/` next to the executable, and a baked piece already in the
//! cache is served without Blender. Runs the real binary, without Blender.

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake::{CACHE_DIR, LoadedRecipe, ParamSet};

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-paquete-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn run(exe: &Path, args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(exe)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env("REDES_BLENDER", NO_BLENDER)
        // F20-13: a test never reads or fills the shared library of the user.
        .env("REDES_BIBLIOTECA", dir.join("compartida"))
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    (out.status.code().unwrap_or(-1), v)
}

/// The pilot manhole: its parameters and the key the current recipe gives them.
fn pilot_manhole() -> (PathBuf, String) {
    let loaded = LoadedRecipe::load(&repo().join("tools/blender/build_manhole.receta.json"))
        .expect("the manhole recipe loads");
    let params = repo().join("tools/blender/piloto/piloto.json");
    let given: ParamSet = serde_json::from_str(&std::fs::read_to_string(&params).unwrap()).unwrap();
    (
        params,
        loaded.key(&loaded.recipe.params_from_given(&given).unwrap()),
    )
}

/// Puts the versioned pilot `.glb` and its breakdown in the cache folder `cache`.
fn cache_the_pilot(cache: &Path, key: &str) {
    std::fs::create_dir_all(cache).unwrap();
    for ext in ["glb", "despiece.json"] {
        std::fs::copy(
            repo().join(format!("tools/blender/piloto/{key}.{ext}")),
            cache.join(format!("{key}.{ext}")),
        )
        .expect("the pilot is versioned with its breakdown");
    }
}

/// A library folder whose cache already holds the pilot manhole, and the pilot's parameters.
fn library_with_the_pilot_manhole(dir: &Path) -> (PathBuf, PathBuf) {
    let (params, key) = pilot_manhole();
    let library = dir.join("biblioteca-demo");
    cache_the_pilot(&library.join(CACHE_DIR), &key);
    (library, params)
}

fn copy_recipes(to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(repo().join("tools/blender")).unwrap() {
        let path = entry.unwrap().path();
        if path.is_file() {
            std::fs::copy(&path, to.join(path.file_name().unwrap())).unwrap();
        }
    }
}

fn bake_args<'a>(recipe: &'a str, params: &'a str, library: &'a str) -> Vec<&'a str> {
    vec![
        "biblioteca",
        "hornear",
        "--receta",
        recipe,
        "--parametros",
        params,
        "--carpeta",
        library,
        "--sin-blend",
    ]
}

#[test]
fn a_recipe_is_found_by_name_in_the_recipes_folder() {
    let dir = tempdir("recetas");
    let (library, params) = library_with_the_pilot_manhole(&dir);
    let recipes = repo().join("tools/blender");
    let mut args = bake_args(
        "build_manhole",
        params.to_str().unwrap(),
        library.to_str().unwrap(),
    );
    args.extend(["--recetas", recipes.to_str().unwrap()]);
    let (code, v) = run(Path::new(env!("CARGO_BIN_EXE_redes")), &args, &dir);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["receta"], "build_manhole");
    assert_eq!(v["data"]["horneado"]["de_cache"], 1, "{v}");
    assert_eq!(v["data"]["horneado"]["horneadas"], 0, "{v}");
}

/// The portable package: `redes.exe` with `tools/blender/` and the baked demo library beside it,
/// run from a folder that is not the repo, with the path a skill writes and no Blender: the
/// packaged piece of the same key is served.
#[test]
fn the_packaged_binary_finds_its_recipes_and_bakes_from_the_cache_without_blender() {
    let dir = tempdir("paquete");
    let package = dir.join("redes-portable");
    copy_recipes(&package.join("tools/blender"));
    let exe = package.join("redes.exe");
    std::fs::copy(env!("CARGO_BIN_EXE_redes"), &exe).expect("copies the binary");
    let (params, key) = pilot_manhole();
    cache_the_pilot(&package.join("demo/biblioteca/horneado"), &key);
    let work = dir.join("trabajo");
    std::fs::create_dir_all(&work).unwrap();
    let library = work.join("biblioteca-proyecto");

    let args = bake_args(
        "tools/blender/build_manhole.receta.json",
        params.to_str().unwrap(),
        library.to_str().unwrap(),
    );
    let (code, v) = run(&exe, &args, &work);
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["data"]["horneado"]["de_cache"], 1, "{v}");
    assert!(v["data"]["horneado"]["blender"].is_null(), "{v}");
    assert!(
        library.join(CACHE_DIR).join(format!("{key}.glb")).is_file(),
        "the packaged piece is copied into the project's cache"
    );
    assert!(
        library
            .join(CACHE_DIR)
            .join(format!("{key}.despiece.json"))
            .is_file(),
        "and so is its breakdown (D24)"
    );

    let (code, v) = run(
        &exe,
        &bake_args(
            "no_such_recipe",
            params.to_str().unwrap(),
            library.to_str().unwrap(),
        ),
        &work,
    );
    assert_ne!(code, 0, "an unknown recipe is an error: {v}");
}
