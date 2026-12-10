//! F20-13c: `redes biblioteca limpiar --compartida`, with the real binary. The shared library
//! only grows; the cleaning lists, and with `--borrar` removes, what nobody needs any more and
//! never a project's own cache.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake::{CACHE_DIR, bake_jobs_file, cached_glb, staged_piece};
use redes_core::geom::P2;
use redes_core::model::{ElementId, EstadoObjeto, Node, Project};
use redes_core::shared_library::SHARED_LIBRARY_ENV;

fn run(args: &[&str], dir: &Path, shared: Option<&Path>) -> (i32, serde_json::Value) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command.args(args).current_dir(dir);
    match shared {
        Some(root) => command.env(SHARED_LIBRARY_ENV, root),
        None => command.env_remove(SHARED_LIBRARY_ENV),
    };
    let out = command.output().expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        code != 0,
        "ok:false iff exit != 0: {v}"
    );
    (code, v)
}

/// The id of a process that has ended.
fn dead_pid() -> u32 {
    let mut child = Command::new("cmd").args(["/C", "exit"]).spawn().unwrap();
    let pid = child.id();
    child.wait().unwrap();
    pid
}

fn entry(id: &str, key: &str) -> serde_json::Value {
    serde_json::json!({
        "id": id,
        "familia": "comun.accesorio",
        "subtipo": "codo",
        "archivo": format!("{CACHE_DIR}/{key}.glb"),
        "escala": 1.0,
        "triangulos": 12,
        "dimensiones_m": [0.1, 0.1, 0.1],
        "bytes": 3,
    })
}

/// A shared library listing `codo-a` and `codo-b`, with the files of `huerfana` it no longer
/// lists and the leftovers of a bake that died.
fn shared_library(root: &Path, dead: u32) -> Vec<PathBuf> {
    let manifest = serde_json::json!({
        "schema": "redes.biblioteca.proyecto/1",
        "piezas": [entry("codo-a", "aaaa"), entry("codo-b", "bbbb")],
    });
    std::fs::create_dir_all(root.join(CACHE_DIR)).unwrap();
    std::fs::write(root.join("biblioteca.json"), manifest.to_string()).unwrap();
    for key in ["aaaa", "bbbb", "huerfana"] {
        std::fs::write(cached_glb(root, key), b"glb").unwrap();
    }
    let cache = root.join(CACHE_DIR);
    let leftovers = vec![
        staged_piece(&cache, "cccc", "glb", dead),
        bake_jobs_file(&cache, dead),
        root.join(format!("biblioteca.json.{dead}.0.tmp")),
        root.join("biblioteca.json.lock"),
    ];
    for path in &leftovers {
        std::fs::write(path, dead.to_string()).unwrap();
    }
    leftovers
}

/// A project whose elbow is drawn with `codo-a`, with that piece in its own cache.
fn project_drawing_codo_a(dir: &Path) -> PathBuf {
    let mut p = Project::new("usa-a", "EPSG:32717");
    p.add_node(Node {
        id: ElementId::new(0, 0),
        family: "comun.accesorio".into(),
        ty: "codo".into(),
        code: "CD-1".into(),
        pos: P2::new(720_000.0, 9_700_000.0),
        z_terrain: 2_701.0,
        z_rim: 2_701.0,
        z_invert: 2_700.0,
        attrs: BTreeMap::new(),
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        modelo: Some("codo-a".into()),
        elemento: None,
        deleted: false,
        sin_dato: Vec::new(),
    })
    .unwrap();
    let path = dir.join("usa-a.redes");
    redes_core::api::guardar(&p, &path).unwrap();
    std::fs::create_dir_all(dir.join(CACHE_DIR)).unwrap();
    for key in ["aaaa", "bbbb", "huerfana"] {
        std::fs::write(cached_glb(dir, key), b"glb").unwrap();
    }
    path
}

fn names(v: &serde_json::Value) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|x| {
            x["archivo"]
                .as_str()
                .unwrap_or_else(|| x.as_str().unwrap())
                .to_string()
        })
        .collect()
}

#[test]
fn cleaning_leaves_what_the_manifest_lists_and_the_projects_draw() {
    let dir = scratch_dir("limpiar-compartida");
    let root = dir.join("compartida");
    let leftovers = shared_library(&root, dead_pid());
    let project = project_drawing_codo_a(&dir.join("proyecto"));
    let projects = project.display().to_string();

    let (code, listed) = run(
        &[
            "biblioteca",
            "limpiar",
            "--compartida",
            "--proyectos",
            &projects,
        ],
        &dir,
        Some(&root),
    );
    assert_eq!(code, 0, "{listed}");
    let data = &listed["data"];
    assert_eq!(names(&data["piezas_huerfanas"]).len(), 1, "{data}");
    assert_eq!(names(&data["temporales"]).len(), leftovers.len(), "{data}");
    assert_eq!(data["sin_uso"][0]["id"], "codo-b", "{data}");
    assert!(data["borrados"].as_array().unwrap().is_empty());
    assert!(
        cached_glb(&root, "huerfana").is_file(),
        "listing removes nothing"
    );

    let (code, cleaned) = run(
        &[
            "biblioteca",
            "limpiar",
            "--compartida",
            "--proyectos",
            &projects,
            "--borrar",
        ],
        &dir,
        Some(&root),
    );
    assert_eq!(code, 0, "{cleaned}");
    let mut left: Vec<String> = std::fs::read_dir(root.join(CACHE_DIR))
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    left.sort();
    assert_eq!(left, ["aaaa.glb"]);
    assert!(leftovers.iter().all(|p| !p.exists()), "{cleaned}");
    let manifest: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(root.join("biblioteca.json")).unwrap())
            .unwrap();
    assert_eq!(manifest["piezas"].as_array().unwrap().len(), 1);
    assert_eq!(manifest["piezas"][0]["id"], "codo-a");
    for key in ["aaaa", "bbbb", "huerfana"] {
        assert!(
            cached_glb(&dir.join("proyecto"), key).is_file(),
            "a project's own cache is never touched"
        );
    }
}

/// While another `redes` works in the library (here this test, whose process is alive), only
/// the leftovers of dead processes go: a bake copies a piece in before it lists it.
#[test]
fn with_another_redes_at_work_only_dead_leftovers_go_and_it_warns() {
    let dir = scratch_dir("limpiar-en-uso");
    let root = dir.join("compartida");
    let leftovers = shared_library(&root, dead_pid());
    let live = staged_piece(&root.join(CACHE_DIR), "dddd", "glb", std::process::id());
    std::fs::write(&live, b"x").unwrap();

    let (code, v) = run(
        &["biblioteca", "limpiar", "--compartida", "--borrar"],
        &dir,
        Some(&root),
    );
    assert_eq!(code, 0, "{v}");
    assert_eq!(v["warnings"][0]["code"], "W_COMPARTIDA_EN_USO", "{v}");
    assert!(live.is_file());
    assert!(cached_glb(&root, "huerfana").is_file());
    assert!(leftovers.iter().all(|p| !p.exists()), "{v}");
}

#[test]
fn dry_run_removes_nothing_and_without_a_shared_library_it_fails() {
    let dir = scratch_dir("limpiar-ensayo");
    let root = dir.join("compartida");
    let leftovers = shared_library(&root, dead_pid());
    let (code, v) = run(
        &[
            "--dry-run",
            "biblioteca",
            "limpiar",
            "--compartida",
            "--borrar",
        ],
        &dir,
        Some(&root),
    );
    assert_eq!(code, 0, "{v}");
    assert!(leftovers.iter().all(|p| p.exists()));
    assert!(cached_glb(&root, "huerfana").is_file());

    let (code, v) = run(&["biblioteca", "limpiar", "--compartida"], &dir, None);
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_BIBLIOTECA_COMPARTIDA", "{v}");
}
