//! The rescue file in memory (C5, D148): round trip, the orthophoto left in memory, the files it
//! cites surviving a save of the `.redes`, no identity added and damaged files refused.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::*;
use crate::base::Comando;
use crate::error::ErrorCode;
use crate::project_io::{load_from, save_in};
use crate::storage::MemoryStorage;

const PROJECT: &str = "carpeta-del-revisor/la-esperanza.redes";

fn project_path() -> &'static Path {
    Path::new(PROJECT)
}

fn observe(p: &mut Project, i: usize) {
    let code = p.nodes[i].code.clone();
    crate::session::aplicar(
        p,
        Comando::Observar {
            codigo: code,
            texto: "Tapa rota".into(),
            ubicacion: None,
        },
    )
    .unwrap();
}

/// Every file of `storage` with its bytes.
fn files(storage: &MemoryStorage) -> BTreeMap<PathBuf, Vec<u8>> {
    storage
        .paths()
        .into_iter()
        .map(|p| {
            let bytes = storage.get(&p).unwrap();
            (p, bytes)
        })
        .collect()
}

/// A `.redes` saved and opened, as the window has it.
fn opened(storage: &MemoryStorage, p: &Project) -> Project {
    save_in(storage, p, project_path()).unwrap();
    load_from(storage, project_path()).unwrap()
}

#[test]
fn the_rescue_is_named_after_the_whole_redes_file_name() {
    assert_eq!(
        rescue_path(project_path()),
        PathBuf::from("carpeta-del-revisor/la-esperanza.redes.rescate")
    );
    assert_eq!(
        rescue_path(Path::new("p.redes")),
        PathBuf::from("p.redes.rescate")
    );
}

/// CA-01 (core): the rescue reads back with its base and the remark; the `.redes` and every file
/// beside it are unchanged and nothing was removed.
#[test]
fn a_rescue_reads_back_and_touches_no_other_file() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &crate::demo_cadena::cadena().unwrap());
    let base = p.revision;
    let before = files(&storage);
    observe(&mut p, 0);
    write_rescue_in(&storage, &p, project_path(), base).unwrap();
    let after = files(&storage);
    for (path, bytes) in &before {
        assert!(after.get(path) == Some(bytes), "{} changed", path.display());
    }
    assert_eq!(
        after
            .keys()
            .filter(|k| !before.contains_key(*k))
            .collect::<Vec<_>>(),
        [&rescue_path(project_path())]
    );
    let back = read_rescue_from(&storage, project_path()).unwrap().unwrap();
    assert_eq!(back.revision_base, base);
    assert_eq!(back.project.revision, p.revision);
    assert_eq!(back.changes(), p.revision - base);
    let code = &p.nodes[0].code;
    assert_eq!(
        back.project.node_by_code(code).unwrap().observaciones.len(),
        1
    );
    assert!(
        back.project
            .terrain
            .as_ref()
            .is_some_and(|t| !t.tris.is_empty())
    );
    remove_rescue_in(&storage, project_path()).unwrap();
    assert!(
        read_rescue_from(&storage, project_path())
            .unwrap()
            .is_none()
    );
    remove_rescue_in(&storage, project_path()).unwrap();
}

fn with_pending_orthophoto(p: &mut Project) {
    let mut png = Vec::new();
    image::RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]))
        .write_to(&mut std::io::Cursor::new(&mut png), image::ImageFormat::Png)
        .unwrap();
    let fuentes = crate::sources::FuentesMemoria::new()
        .con("foto.png", png)
        .con("foto.pgw", "1\n0\n0\n-1\n500000.5\n9800000.5\n");
    let request = crate::orthophoto::OrthoRequest {
        image: PathBuf::from("foto.png"),
        world: None,
        crs: crate::base::SourceCrs {
            crs: Some("EPSG:32717".into()),
            ..Default::default()
        },
        note: None,
    };
    crate::orthophoto::import_orthophoto(p, &fuentes, &request).unwrap();
    assert!(p.ortofoto.as_ref().unwrap().pending.is_some());
}

/// CA-08 (core): an orthophoto imported and not saved goes beside the `.redes` under its usual
/// name with the rescue, and the rescue opens with it.
#[test]
fn an_orthophoto_left_in_memory_travels_with_the_rescue() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &Project::new("orto", "EPSG:32717"));
    let base = p.revision;
    with_pending_orthophoto(&mut p);
    write_rescue_in(&storage, &p, project_path(), base).unwrap();
    let hash = p.ortofoto.as_ref().unwrap().data.blake3.clone();
    let beside = crate::ortho_file::path_beside(project_path(), &hash);
    assert!(storage.exists(&beside), "{}", beside.display());
    let back = read_rescue_from(&storage, project_path()).unwrap().unwrap();
    let photo = back.project.ortofoto.as_ref().unwrap();
    assert!(
        photo.store.is_some() && photo.problem.is_none(),
        "{:?}",
        photo.problem
    );
    assert_eq!(
        photo.data.file,
        crate::ortho_file::file_name(project_path(), &hash)
    );
}

fn terrain_files(storage: &MemoryStorage) -> Vec<PathBuf> {
    storage
        .paths()
        .into_iter()
        .filter(|q| q.to_string_lossy().ends_with(".redes-terreno"))
        .collect()
}

/// CA-08: while a rescue cites a terrain, saving the `.redes` with another surface keeps that
/// terrain file; once the rescue goes, the next save prunes as before.
#[test]
fn a_save_keeps_the_terrain_a_live_rescue_cites() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &crate::demo_cadena::cadena().unwrap());
    write_rescue_in(&storage, &p, project_path(), p.revision).unwrap();
    let cited = terrain_files(&storage);
    assert_eq!(cited.len(), 1);
    p.terrain.as_mut().unwrap().points[0].z += 1.0;
    save_in(&storage, &p, project_path()).unwrap();
    let now = terrain_files(&storage);
    assert_eq!(now.len(), 2, "{now:?}");
    assert!(now.contains(&cited[0]), "the rescued terrain went");
    let back = read_rescue_from(&storage, project_path()).unwrap().unwrap();
    assert!(back.project.terrain.is_some());

    remove_rescue_in(&storage, project_path()).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert_eq!(
        terrain_files(&storage).len(),
        1,
        "without a rescue the old terrain goes"
    );
}

/// CA-08: a rescue that does not read could cite any file: the save removes none.
#[test]
fn a_save_beside_an_unreadable_rescue_removes_nothing() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &crate::demo_cadena::cadena().unwrap());
    storage
        .write(
            &rescue_path(project_path()),
            b"{\"schema\": \"redes.rescate/1\", \"proy",
        )
        .unwrap();
    p.terrain.as_mut().unwrap().points[0].z += 1.0;
    save_in(&storage, &p, project_path()).unwrap();
    assert_eq!(terrain_files(&storage).len(), 2);
}

/// CA-08: a rescue citing another orthophoto keeps it through a save that drops the photo.
#[test]
fn a_save_keeps_the_orthophoto_a_live_rescue_cites() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &Project::new("orto", "EPSG:32717"));
    with_pending_orthophoto(&mut p);
    write_rescue_in(&storage, &p, project_path(), p.revision).unwrap();
    let hash = p.ortofoto.as_ref().unwrap().data.blake3.clone();
    let beside = crate::ortho_file::path_beside(project_path(), &hash);
    p.ortofoto = None;
    save_in(&storage, &p, project_path()).unwrap();
    assert!(storage.exists(&beside), "the rescued photo went");
    remove_rescue_in(&storage, project_path()).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(!storage.exists(&beside), "without a rescue the photo goes");
}

/// CA-14: the rescue holds its schema, its base and the project exactly as the `.redes` would
/// be written, and nothing else: no user, machine or path.
#[test]
fn a_rescue_adds_no_identity_to_the_project() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &crate::demo::project().unwrap());
    let base = p.revision;
    observe(&mut p, 1);
    write_rescue_in(&storage, &p, project_path(), base).unwrap();
    let text = String::from_utf8(storage.get(&rescue_path(project_path())).unwrap()).unwrap();
    let rescue: serde_json::Value = serde_json::from_str(&text).unwrap();
    let mut keys: Vec<&String> = rescue.as_object().unwrap().keys().collect();
    keys.sort();
    assert_eq!(keys, ["proyecto", "revision_base", "schema"]);
    assert_eq!(rescue["schema"], "redes.rescate/1");
    assert_eq!(rescue["revision_base"], base);
    let saved = MemoryStorage::new();
    save_in(&saved, &p, project_path()).unwrap();
    let redes: serde_json::Value =
        serde_json::from_slice(&saved.get(project_path()).unwrap()).unwrap();
    assert!(
        rescue["proyecto"] == redes,
        "the rescue's project is not the .redes'"
    );
    assert!(
        !text.contains("carpeta-del-revisor"),
        "the rescue names its folder"
    );
    assert!(!text.contains("usuario"), "{text}");
}

fn read_error(content: &str) -> RedesError {
    let storage = MemoryStorage::new();
    save_in(&storage, &crate::demo::project().unwrap(), project_path()).unwrap();
    storage
        .write(&rescue_path(project_path()), content.as_bytes())
        .unwrap();
    read_rescue_from(&storage, project_path()).unwrap_err()
}

fn good_rescue_text() -> String {
    let storage = MemoryStorage::new();
    let p = opened(&storage, &crate::demo::project().unwrap());
    write_rescue_in(&storage, &p, project_path(), p.revision).unwrap();
    String::from_utf8(storage.get(&rescue_path(project_path())).unwrap()).unwrap()
}

/// SEG: a cut, foreign or damaged rescue is an error with an existing code, never a panic nor a
/// project half loaded.
#[test]
fn a_damaged_rescue_is_refused_with_its_code() {
    let good = good_rescue_text();
    let cut = &good[..good.len() / 2];
    assert_eq!(read_error(cut).code(), ErrorCode::FormatParse);
    assert_eq!(read_error("no es json").code(), ErrorCode::FormatParse);
    let other = good.replace("redes.rescate/1", "redes.rescate/2");
    let e = read_error(&other);
    assert_eq!(e.code(), ErrorCode::ProjectSchema, "{e}");
    assert!(e.to_string().contains("redes.rescate/2"), "{e}");
    let version = crate::base::SCHEMA_VERSION;
    let old = good.replace(
        &format!("redes.project/{version}"),
        &format!("redes.project/{}", version - 1),
    );
    assert_eq!(read_error(&old).code(), ErrorCode::ProjectSchema);
    // A project of another version that no longer reads as this one: its schema says why.
    let mut value: serde_json::Value = serde_json::from_str(&old).unwrap();
    value["proyecto"].as_object_mut().unwrap().remove("nodes");
    let e = read_error(&value.to_string());
    assert_eq!(e.code(), ErrorCode::ProjectSchema, "{e}");
    let mut value: serde_json::Value = serde_json::from_str(&good).unwrap();
    value["proyecto"]["nodes"][0]["z_rim"] = serde_json::Value::Null;
    assert_eq!(
        read_error(&value.to_string()).code(),
        ErrorCode::FormatParse
    );
    let huge = good.replacen(
        "\"revision_base\": ",
        "\"revision_base\": 1e999, \"x\": ",
        1,
    );
    assert_eq!(read_error(&huge).code(), ErrorCode::FormatParse);
    let mut value: serde_json::Value = serde_json::from_str(&good).unwrap();
    let first = value["proyecto"]["nodes"][0]["id"].clone();
    value["proyecto"]["nodes"][1]["id"] = first;
    assert_eq!(
        read_error(&value.to_string()).code(),
        ErrorCode::StateDuplicateId
    );
}

/// SEG: a rescue that is not a rescue but a project is refused by its schema.
#[test]
fn a_project_is_not_read_as_a_rescue() {
    let storage = MemoryStorage::new();
    save_in(&storage, &crate::demo::project().unwrap(), project_path()).unwrap();
    let redes = storage.get(project_path()).unwrap();
    storage.write(&rescue_path(project_path()), &redes).unwrap();
    let e = read_rescue_from(&storage, project_path()).unwrap_err();
    assert_eq!(e.code(), ErrorCode::ProjectSchema, "{e}");
}

/// CA-21 (Paridad CLI–app 09): a rescue is recoverable only over the revision it started from,
/// whatever it carries; the window and `proyecto rescate` ask this one rule.
#[test]
fn ca21_a_rescue_is_recoverable_only_from_the_revision_on_disk() {
    let storage = MemoryStorage::new();
    let mut p = opened(&storage, &crate::demo::project().unwrap());
    let base = p.revision;
    observe(&mut p, 0);
    write_rescue_in(&storage, &p, project_path(), base).unwrap();
    let rescue = read_rescue_from(&storage, project_path()).unwrap().unwrap();
    assert!(rescue.recoverable(base));
    assert!(!rescue.recoverable(base + 1));
    assert!(
        !rescue.recoverable(p.revision),
        "its own revision is not the one on disk"
    );
}
