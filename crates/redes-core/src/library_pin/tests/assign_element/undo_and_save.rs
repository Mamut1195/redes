//! Undoing and saving `asignar_elemento` (F25-06, ticket 03): undo gives the whole project back,
//! trees included, and a save takes out the copies no tree cites any more, never those the rescue
//! or another project of the folder cites, and only once the `.redes` is written.

use std::cell::Cell;
use std::io;
use std::sync::Arc;

use super::*;
use crate::pinned_element::copy_folder;
use crate::project_io::{
    load_from, rescue_path, revision_on_disk, save_if_unchanged_keeping, save_in,
};
use crate::session::Sesion;
use crate::storage::{Storage, StorageLock, StoredFile, WriteFn};
use crate::undo::{Change, History};

const PROJECT: &str = "obra/proyecto.redes";

fn project_path() -> &'static Path {
    Path::new(PROJECT)
}

/// Every file a save into an empty storage writes, with its bytes.
fn saved(p: &Project) -> Vec<(PathBuf, Vec<u8>)> {
    let storage = MemoryStorage::new();
    save_in(&storage, p, project_path()).unwrap();
    storage
        .paths()
        .into_iter()
        .map(|path| {
            let bytes = storage.get(&path).unwrap();
            (path, bytes)
        })
        .collect()
}

/// The copy folder of `fingerprint` beside [`PROJECT`].
fn copies_of(fingerprint: &str) -> PathBuf {
    Path::new("obra").join(copy_folder(fingerprint))
}

fn holds(storage: &MemoryStorage, folder: &Path) -> bool {
    storage.paths().iter().any(|p| p.starts_with(folder))
}

fn fingerprint(p: &Project, reference: &str) -> String {
    p.elementos[reference].fingerprint().to_string()
}

/// The fingerprint of the bolt both versions of the valve are built with.
fn bolt_fingerprint(p: &Project) -> String {
    p.elementos[VALVE].tree[1].fingerprint.clone()
}

#[test]
fn ca02_undo_gives_the_whole_project_back_saves_the_same_redes_and_redo_brings_1_1_again() {
    let p = valves_at_10(&["VL-111"]);
    let before = snapshot(&p);
    let saved_before = saved(&p);
    let mut session = Sesion::con_historial(Arc::new(p), History::default());
    session
        .aplicar_con_bibliotecas(by_code(VALVE_11, &["VL-111"]), &two_versions(), &roots())
        .unwrap();
    let applied = snapshot(session.proyecto());

    assert!(session.deshacer());
    let back = session.proyecto();
    assert_eq!(pinned_reference(back, "VL-111").as_deref(), Some(VALVE));
    assert!(
        back.elementos.contains_key(VALVE),
        "the tree taken out is back"
    );
    assert!(
        !back.elementos.contains_key(VALVE_11),
        "the tree put is gone"
    );
    assert_eq!(
        snapshot(back),
        before,
        "the whole project: nodes, trees and journal"
    );
    assert_eq!(
        saved(back),
        saved_before,
        "the same .redes and copies, byte for byte"
    );

    assert!(session.rehacer());
    let again = session.proyecto();
    assert_eq!(snapshot(again), applied);
    assert_eq!(pinned_reference(again, "VL-111").as_deref(), Some(VALVE_11));
    assert!(matches!(
        &again.journal.last().unwrap().command,
        Comando::AsignarElemento { elemento, .. } if elemento == VALVE_11
    ));
}

#[test]
fn ca11_a_request_that_changes_nothing_leaves_no_step_to_undo() {
    let mut session =
        Sesion::con_historial(Arc::new(valves_at_10(&["VL-111"])), History::default());
    let effect = session
        .aplicar_con_bibliotecas(by_code(VALVE, &["VL-111"]), &two_versions(), &roots())
        .unwrap();
    assert_eq!(effect.aplicados, Some(0));
    assert_eq!(session.historial().unwrap().undo_steps(), 0);
    assert!(!session.deshacer());
}

#[test]
fn a_refused_request_in_the_session_leaves_the_project_and_the_history_as_they_were() {
    let p = valves_at_10(&["VL-111"]);
    let before = snapshot(&p);
    let mut session = Sesion::con_historial(Arc::new(p), History::default());
    let err = session
        .aplicar_con_bibliotecas(
            by_code("oficial/valvulas/compuerta-bridada@9.9", &["VL-111"]),
            &two_versions(),
            &roots(),
        )
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::LibraryReference, "{err}");
    assert_eq!(snapshot(session.proyecto()), before);
    assert_eq!(session.historial().unwrap().undo_steps(), 0);
}

#[test]
fn dat_the_undo_step_keeps_only_the_trees_that_changed_and_counts_them() {
    let mut p = valves_at_10(&["VL-111", "VL-112"]);
    let before = p.clone();
    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let change = Change::between(&before, &p);
    let put = &p.elementos[VALVE_11];
    let put_bytes = serde_json::to_vec(put).unwrap().len()
        + put.copies.pending.values().map(Vec::len).sum::<usize>();
    let whole: usize = snapshot(&p).len()
        + p.elementos
            .values()
            .flat_map(|t| t.copies.pending.values())
            .map(Vec::len)
            .sum::<usize>();
    assert!(
        change.estimated_bytes() >= put_bytes,
        "{} B do not count the tree put ({put_bytes} B)",
        change.estimated_bytes()
    );
    assert!(
        change.estimated_bytes() < whole,
        "{} B: the step keeps the whole project ({whole} B)",
        change.estimated_bytes()
    );
}

#[test]
fn ca13_the_saved_project_copied_elsewhere_opens_without_layers_with_its_copies_and_quantities() {
    let mut p = valves_at_10(&["VL-111"]);
    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let storage = MemoryStorage::new();
    save_in(&storage, &p, project_path()).unwrap();
    let elsewhere = MemoryStorage::new();
    for path in storage.paths() {
        let moved = Path::new("copia").join(path.strip_prefix("obra").unwrap());
        elsewhere
            .write(&moved, &storage.get(&path).unwrap())
            .unwrap();
    }

    let original = load_from(&storage, project_path()).unwrap();
    let copied = load_from(&elsewhere, Path::new("copia/proyecto.redes")).unwrap();
    assert_eq!(
        pinned_reference(&copied, "VL-111").as_deref(),
        Some(VALVE_11)
    );
    let tree = &copied.elementos[VALVE_11];
    assert_eq!(tree.copies.damaged, None, "every copy is the pinned one");
    assert!(tree.drawn_model().is_some(), "drawn with the copy of @1.1");
    assert_eq!(
        crate::breakdown::bill_csv(&crate::breakdown::project_bill(&copied, None)),
        crate::breakdown::bill_csv(&crate::breakdown::project_bill(&original, None))
    );
    assert_eq!(
        crate::deliverables::quantity_rows(&copied, crate::deliverables::ALL_QUANTITIES),
        crate::deliverables::quantity_rows(&original, crate::deliverables::ALL_QUANTITIES)
    );
}

/// Two valves on `@1.0` saved in [`PROJECT`], and the fingerprints of `@1.0` and of the bolt.
fn two_valves_saved() -> (Project, MemoryStorage, String, String) {
    let p = valves_at_10(&["VL-111", "VL-112"]);
    let storage = MemoryStorage::new();
    save_in(&storage, &p, project_path()).unwrap();
    let (old, bolt) = (fingerprint(&p, VALVE), bolt_fingerprint(&p));
    assert!(holds(&storage, &copies_of(&old)) && holds(&storage, &copies_of(&bolt)));
    (p, storage, old, bolt)
}

fn both_to_1_1(p: &mut Project) {
    assign(p, &two_versions(), by_code(VALVE_11, &["VL-111", "VL-112"])).unwrap();
}

#[test]
fn ca12_a_save_takes_out_the_copies_of_1_0_once_no_node_uses_it_and_keeps_the_shared_bolt() {
    let (mut p, storage, old, bolt) = two_valves_saved();
    let notes = Path::new("obra/biblioteca/elementos/notas/leeme.txt");
    let loose = Path::new("obra/biblioteca/elementos/leeme.txt");
    storage.write(notes, b"notas").unwrap();
    storage.write(loose, b"suelto").unwrap();

    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(holds(&storage, &copies_of(&old)), "VL-112 still uses @1.0");

    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-112"])).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        !holds(&storage, &copies_of(&old)),
        "nobody uses @1.0 any more"
    );
    assert!(holds(&storage, &copies_of(&fingerprint(&p, VALVE_11))));
    assert!(
        holds(&storage, &copies_of(&bolt)),
        "the bolt of @1.1 shares the folder"
    );
    assert!(
        storage.get(notes).is_some() && storage.get(loose).is_some(),
        "not copies"
    );
    let opened = load_from(&storage, project_path()).unwrap();
    assert_eq!(opened.elementos[VALVE_11].copies.damaged, None);
}

#[test]
fn ca12_a_copy_the_rescue_cites_stays_and_an_unreadable_rescue_keeps_every_copy() {
    let (mut p, storage, old, _) = two_valves_saved();
    crate::rescue::write_rescue_in(&storage, &p, project_path(), p.revision).unwrap();
    both_to_1_1(&mut p);
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        holds(&storage, &copies_of(&old)),
        "the rescue cites @1.0 (D148)"
    );

    storage
        .write(
            &rescue_path(project_path()),
            b"{ \"schema\": \"redes.rescate/1\", ",
        )
        .unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        holds(&storage, &copies_of(&old)),
        "an unreadable rescue could cite any copy"
    );

    storage.remove(&rescue_path(project_path())).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        !holds(&storage, &copies_of(&old)),
        "without the rescue it goes"
    );
}

#[test]
fn ca12_a_copy_another_project_of_the_folder_cites_stays() {
    let (mut p, storage, old, _) = two_valves_saved();
    save_in(&storage, &p, Path::new("obra/otro.redes")).unwrap();
    both_to_1_1(&mut p);
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        holds(&storage, &copies_of(&old)),
        "obra/otro.redes uses @1.0"
    );
    let other = load_from(&storage, Path::new("obra/otro.redes")).unwrap();
    assert_eq!(other.elementos[VALVE].copies.damaged, None);

    storage
        .write(Path::new("obra/otro.redes"), b"no es un proyecto")
        .unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        holds(&storage, &copies_of(&old)),
        "a project that cannot be read could cite any copy"
    );
}

/// The app's save: over the revision on disk, keeping the copies the session's history cites.
fn save_from_session(storage: &MemoryStorage, session: &Sesion) {
    let opened = revision_on_disk(storage, project_path()).unwrap().unwrap();
    let kept = session.copias_del_historial();
    save_if_unchanged_keeping(storage, session.proyecto(), project_path(), opened, &kept).unwrap();
}

/// Hallazgo DAT-01 (CA-02, CA-12): `@1.0` opened from its copy beside the project, `@1.1` chosen
/// and saved, then `Ctrl Z` and saved again: the copy of `@1.0` is still there and the `.redes`
/// opens drawing with it; `Ctrl Y` and saved: the copy of `@1.1` too.
#[test]
fn dat01_a_save_between_choosing_and_undoing_keeps_the_copies_the_history_cites() {
    let storage = MemoryStorage::new();
    save_in(&storage, &valves_at_10(&["VL-111"]), project_path()).unwrap();
    let opened = load_from(&storage, project_path()).unwrap();
    let old = fingerprint(&opened, VALVE);
    let mut session = Sesion::con_historial(Arc::new(opened), History::default());
    session
        .aplicar_con_bibliotecas(by_code(VALVE_11, &["VL-111"]), &two_versions(), &roots())
        .unwrap();
    let new = fingerprint(session.proyecto(), VALVE_11);
    save_from_session(&storage, &session);
    assert!(
        holds(&storage, &copies_of(&old)),
        "Ctrl Z brings @1.0 back: its copy stays"
    );

    assert!(session.deshacer());
    save_from_session(&storage, &session);
    let undone = load_from(&storage, project_path()).unwrap();
    assert_eq!(pinned_reference(&undone, "VL-111").as_deref(), Some(VALVE));
    assert_eq!(undone.elementos[VALVE].copies.damaged, None);
    assert!(
        undone.elementos[VALVE].drawn_model().is_some(),
        "drawn with @1.0"
    );
    assert!(holds(&storage, &copies_of(&new)), "Ctrl Y brings @1.1 back");

    assert!(session.rehacer());
    save_from_session(&storage, &session);
    let redone = load_from(&storage, project_path()).unwrap();
    assert_eq!(
        pinned_reference(&redone, "VL-111").as_deref(),
        Some(VALVE_11)
    );
    assert_eq!(redone.elementos[VALVE_11].copies.damaged, None);
    assert!(holds(&storage, &copies_of(&new)));
}

/// A save without history (the CLI's) still takes out the copy no tree cites (CA-12).
#[test]
fn dat01_a_save_without_history_keeps_nothing_more() {
    let storage = MemoryStorage::new();
    save_in(&storage, &valves_at_10(&["VL-111"]), project_path()).unwrap();
    let mut p = load_from(&storage, project_path()).unwrap();
    let old = fingerprint(&p, VALVE);
    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let opened = revision_on_disk(&storage, project_path()).unwrap().unwrap();
    crate::project_io::save_if_unchanged(&storage, &p, project_path(), opened).unwrap();
    assert!(!holds(&storage, &copies_of(&old)));
}

/// A memory storage that can refuse to write the `.redes` or to remove a folder.
#[derive(Default)]
struct Faulty {
    inner: MemoryStorage,
    refuse_project: Cell<bool>,
    refuse_removal: Cell<bool>,
}

impl Storage for Faulty {
    fn open(&self, path: &Path) -> io::Result<Box<dyn StoredFile>> {
        self.inner.open(path)
    }

    fn write_with(&self, path: &Path, write: &mut WriteFn<'_>) -> io::Result<()> {
        if self.refuse_project.get() && path == project_path() {
            return Err(io::Error::other("disco lleno"));
        }
        self.inner.write_with(path, write)
    }

    fn entries(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        self.inner.entries(dir)
    }

    fn folders(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        self.inner.folders(dir)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.inner.remove(path)
    }

    fn remove_folder(&self, dir: &Path) -> io::Result<()> {
        if self.refuse_removal.get() {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "en uso"));
        }
        self.inner.remove_folder(dir)
    }

    fn exists(&self, path: &Path) -> bool {
        self.inner.exists(path)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.inner.is_file(path)
    }

    fn lock(&self, target: &Path) -> Result<StorageLock, RedesError> {
        self.inner.lock(target)
    }

    fn lock_project(&self, project: &Path) -> Result<StorageLock, RedesError> {
        self.inner.lock_project(project)
    }
}

fn faulty_with_two_valves_saved() -> (Project, Faulty, String) {
    let p = valves_at_10(&["VL-111", "VL-112"]);
    let storage = Faulty::default();
    save_in(&storage, &p, project_path()).unwrap();
    let old = fingerprint(&p, VALVE);
    (p, storage, old)
}

#[test]
fn fia_a_save_that_cannot_write_the_redes_removes_no_copy() {
    let (mut p, storage, old) = faulty_with_two_valves_saved();
    let revision = p.revision;
    both_to_1_1(&mut p);
    storage.refuse_project.set(true);
    let err = save_in(&storage, &p, project_path()).unwrap_err();
    assert!(err.message().contains("disco lleno"), "{err}");
    assert!(
        holds(&storage.inner, &copies_of(&old)),
        "the .redes on disk still cites @1.0"
    );
    assert_eq!(
        revision_on_disk(&storage, project_path()).unwrap(),
        Some(revision)
    );
    assert_eq!(
        load_from(&storage, project_path()).unwrap().elementos[VALVE]
            .copies
            .damaged,
        None
    );
}

#[test]
fn fia_a_copy_that_cannot_be_removed_is_an_error_once_the_redes_is_written() {
    let (mut p, storage, old) = faulty_with_two_valves_saved();
    both_to_1_1(&mut p);
    storage.refuse_removal.set(true);
    let err = save_in(&storage, &p, project_path()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::IoPermission, "{err}");
    assert!(
        err.to_string().contains("se guardó") && err.to_string().contains(&old[..16]),
        "says the project was saved and which copy stays: {err}"
    );
    assert_eq!(
        revision_on_disk(&storage, project_path()).unwrap(),
        Some(p.revision),
        "the .redes was written first"
    );
    assert!(holds(&storage.inner, &copies_of(&old)));
}
