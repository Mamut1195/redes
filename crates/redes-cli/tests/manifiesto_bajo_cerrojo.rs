//! The manifest of a project's library under its lock, from the core (D147, change C4, audit
//! ARQ-03): two `biblioteca importar` at once keep both pieces; the pieces of a bake are recorded
//! before the save and the stale ones pruned only after a good save, never one the `.redes` on disk
//! cites; and the CLI no longer reads, changes or writes a manifest itself.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

use redes_core::bake::{self, LoadedRecipe};
use redes_core::gltf::Vertice;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";

fn redes(args: &[&str], dir: &Path) -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_redes"));
    command
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER")
        // F20-13: a test never reads or fills the shared library of the user.
        .env("REDES_BIBLIOTECA", dir.join("compartida"));
    command
}

fn envelope_of(out: &Output) -> (i32, serde_json::Value) {
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        code != 0,
        "ok:false ⇔ exit ≠ 0: {v}"
    );
    (code, v)
}

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    envelope_of(&redes(args, dir).output().expect("runs the binary"))
}

/// A closed box `w` m wide, as a `.glb`.
fn box_glb(w: f32) -> Vec<u8> {
    let v = [
        [-w, 0.0, -w],
        [w, 0.0, -w],
        [w, 0.0, w],
        [-w, 0.0, w],
        [-w, 2.0, -w],
        [w, 2.0, -w],
        [w, 2.0, w],
        [-w, 2.0, w],
    ];
    let faces = [
        [0, 1, 2],
        [0, 2, 3],
        [4, 6, 5],
        [4, 7, 6],
        [0, 4, 5],
        [0, 5, 1],
        [1, 5, 6],
        [1, 6, 2],
        [2, 6, 7],
        [2, 7, 3],
        [3, 7, 4],
        [3, 4, 0],
    ];
    let verts = faces
        .iter()
        .flatten()
        .map(|i| Vertice {
            pos: v[*i],
            normal: [0.0, 0.0, 1.0],
            color: [0.6, 0.6, 0.6],
        })
        .collect();
    redes_core::gltf::glb_desde_vertices(&BTreeMap::from([("modelo".to_string(), verts)]))
        .expect("fits in a .glb")
}

/// CA-11: two `redes biblioteca importar` of different pieces at once on one project: the manifest
/// has both pieces and their `.glb` are there and read. Five rounds, so a lost piece cannot hide
/// behind a lucky order.
#[test]
fn ca11_two_imports_at_once_keep_both_pieces() {
    let d = scratch_dir("ca11");
    for round in 0..5 {
        let pieces: Vec<(String, PathBuf)> = (0..2)
            .map(|i| {
                let id = format!("pieza-{round}-{i}");
                let glb = d.join(format!("{id}.glb"));
                std::fs::write(&glb, box_glb(0.5 + i as f32)).unwrap();
                (id, glb)
            })
            .collect();
        let children: Vec<_> = pieces
            .iter()
            .map(|(id, glb)| {
                redes(
                    &[
                        "biblioteca",
                        "importar",
                        "--glb",
                        glb.to_str().unwrap(),
                        "--familia",
                        "agua.valvula",
                        "--nombre",
                        id,
                        "--carpeta",
                        d.to_str().unwrap(),
                    ],
                    &d,
                )
                .stdout(Stdio::piped())
                .spawn()
                .unwrap()
            })
            .collect();
        for child in children {
            let (code, v) = envelope_of(&child.wait_with_output().unwrap());
            assert_eq!(code, 0, "{v}");
        }
        let manifest =
            redes_core::biblioteca::Biblioteca::cargar(&d.join("biblioteca.json")).unwrap();
        for (id, _) in &pieces {
            let entry = manifest
                .piezas
                .iter()
                .find(|e| &e.id == id)
                .unwrap_or_else(|| panic!("round {round}: {id} lost from the manifest"));
            let glb = std::fs::read(d.join(&entry.archivo)).unwrap();
            assert!(redes_core::biblioteca::leer_glb(&glb).is_ok(), "{id}");
        }
    }
}

fn recipe_path() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/build_manhole.receta.json")
}

fn manhole(code: &str, e: f64, wall: f64) -> String {
    format!(
        r#"{{ "tipo": "nodo", "codigo": "{code}", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
  "e": {e}, "n": 9797000.0, "cota": 2490.0, "cota_tapa": 2492.5, "cota_terreno": 2492.5,
  "diametro": 1.2, "attrs": {{ "espesor_pared": {wall}, "material": "hormigon" }} }}"#
    )
}

/// Two manholes with walls `wall` m thick.
fn project_with_manholes(dir: &Path, wall: f64) -> PathBuf {
    let objects = [
        manhole("PZ-1", 758000.0, wall),
        manhole("PZ-2", 758030.0, wall),
    ];
    let plan = format!(
        r#"{{ "schema": "redes.plan/1", "proyecto": {{ "nombre": "H", "crs": "EPSG:32717" }},
  "objetos": [{}] }}"#,
        objects.join(",")
    );
    std::fs::write(dir.join("plan.json"), plan).unwrap();
    let project = dir.join("h.redes");
    let p = project.to_str().unwrap();
    let (code, v) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "H",
            "--crs",
            "EPSG:32717",
            "--salida",
            p,
        ],
        dir,
    );
    assert_eq!(code, 0, "{v}");
    let (code, v) = run(
        &["-p", p, "importar", "plan", "--archivo", "plan.json"],
        dir,
    );
    assert_eq!(code, 0, "{v}");
    project
}

/// A breakdown that follows the manhole contract: what `build_manhole.py` writes (D24).
fn manhole_breakdown() -> String {
    let loaded = LoadedRecipe::load(&recipe_path()).unwrap();
    let rings_reason = loaded.recipe.breakdown["anillos"].reason.clone();
    let row = |name: &str, quantity: serde_json::Value, unit: &str| {
        serde_json::json!({
            "componente": name, "descripcion": name, "cantidad": quantity, "unidad": unit,
            "material": "hormigon", "dn_mm": null, "clase": null, "fuente": "receta",
            "motivo": if quantity.is_null() { serde_json::json!(rings_reason) } else { serde_json::Value::Null },
        })
    };
    serde_json::json!({
        "schema": "redes.despiece/1",
        "receta": "build_manhole",
        "componentes": [
            row("losa_fondo", serde_json::json!(0.45), "m3"),
            row("cuerpo", serde_json::json!(1.08), "m3"),
            row("losa_superior", serde_json::json!(0.28), "m3"),
            row("marco", serde_json::json!(1), "u"),
            row("tapa", serde_json::json!(1), "u"),
            row("anillos", serde_json::Value::Null, "u"),
        ],
    })
    .to_string()
}

/// Puts in the cache of `dir` the piece the project's manholes bake to (both are equal).
fn cache_the_manholes(dir: &Path, project: &Path) {
    let loaded = LoadedRecipe::load(&recipe_path()).unwrap();
    let p = redes_core::project_io::load(project).unwrap();
    let keys: Vec<String> = p
        .nodes
        .iter()
        .filter(|n| loaded.recipe.applies_to(n))
        .filter_map(|n| loaded.recipe.params_for_node(&p, n).ok())
        .map(|set| loaded.key(&set))
        .collect();
    assert_eq!(keys.len(), 2);
    let cached = bake::cached_glb(dir, &keys[0]);
    std::fs::create_dir_all(cached.parent().unwrap()).unwrap();
    std::fs::write(&cached, box_glb(1.0)).unwrap();
    std::fs::write(bake::cached_breakdown(dir, &keys[0]), manhole_breakdown()).unwrap();
}

fn bake(project: &Path, dir: &Path) -> (i32, serde_json::Value) {
    let recipe = recipe_path();
    run(
        &[
            "-p",
            project.to_str().unwrap(),
            "biblioteca",
            "hornear",
            "--receta",
            recipe.to_str().unwrap(),
            "--blender",
            NO_BLENDER,
            "--sin-blend",
        ],
        dir,
    )
}

fn manifest_ids(dir: &Path) -> Vec<String> {
    redes_core::biblioteca::Biblioteca::cargar(&dir.join("biblioteca.json"))
        .unwrap()
        .piezas
        .into_iter()
        .map(|e| e.id)
        .collect()
}

/// The walls of the project's manholes, changed in its `.redes` (another piece to bake).
fn set_walls(project: &Path, wall: f64) {
    let mut saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap();
    for node in saved["nodes"].as_array_mut().unwrap() {
        node["attrs"]["espesor_pared"] = serde_json::json!(wall);
    }
    std::fs::write(project, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
}

fn set_read_only(path: &Path, read_only: bool) {
    let mut permissions = std::fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(read_only);
    std::fs::set_permissions(path, permissions).unwrap();
}

/// CA-12: a bake from the cache (no Blender) whose save of the `.redes` fails keeps in the manifest
/// every piece the `.redes` on disk cites; with a good save, the prune removes the recipe's old
/// pieces that nothing cites.
#[test]
fn ca12_a_failed_save_after_a_bake_keeps_the_pieces_the_redes_cites() {
    let d = scratch_dir("ca12");
    let project = project_with_manholes(&d, 0.15);
    cache_the_manholes(&d, &project);
    let (code, v) = bake(&project, &d);
    assert_eq!(code, 0, "{v}");
    let first = manifest_ids(&d);
    assert_eq!(first.len(), 1, "one piece for the two equal manholes");
    let first = first[0].clone();

    set_walls(&project, 0.20);
    cache_the_manholes(&d, &project);
    let cited = std::fs::read(&project).unwrap();
    set_read_only(&project, true);
    let (code, v) = bake(&project, &d);
    set_read_only(&project, false);
    assert_ne!(code, 0, "the save was to fail: {v}");
    assert_eq!(std::fs::read(&project).unwrap(), cited, "nothing saved");
    let ids = manifest_ids(&d);
    assert!(
        ids.contains(&first),
        "the piece the .redes on disk cites was pruned: {ids:?}"
    );
    assert_eq!(
        ids.len(),
        2,
        "the new piece is recorded before the save: {ids:?}"
    );
    let second = ids.into_iter().find(|id| *id != first).unwrap();

    let (code, v) = bake(&project, &d);
    assert_eq!(code, 0, "{v}");
    assert_eq!(
        manifest_ids(&d),
        vec![second],
        "the old piece nothing cites is pruned after a good save"
    );
}

/// CA-13: no source of the CLI reads, changes or writes a manifest of a library: it calls the
/// core's `api::biblioteca` functions. The guard is proven on a planted violation.
#[test]
fn ca13_the_cli_never_writes_a_manifest() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut found = Vec::new();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            found.extend(
                manifest_writes(&text)
                    .into_iter()
                    .map(|line| format!("{}:{line}", path.display())),
            );
        }
    }
    assert!(found.is_empty(), "the CLI writes a manifest: {found:?}");
    let planted = "let mut bib = Biblioteca::cargar(&p)?;\nbib.insertar(e);\nbib.guardar(&p)?;";
    assert_eq!(
        manifest_writes(planted),
        vec![2, 3],
        "the guard sees a planted write"
    );
}

/// The lines (from 1) of `text` that change or write a library manifest.
fn manifest_writes(text: &str) -> Vec<usize> {
    const WRITES: &[&str] = &[
        "update_under_lock",
        ".insertar(",
        ".retain(|e| !e.id",
        ".guardar(&",
        "guardar_en(",
    ];
    text.lines()
        .enumerate()
        .filter(|(_, line)| WRITES.iter().any(|w| line.contains(w)))
        .map(|(n, _)| n + 1)
        .collect()
}
