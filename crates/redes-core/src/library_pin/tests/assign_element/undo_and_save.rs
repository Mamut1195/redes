//! Undoing and saving `asignar_elemento` (F25-06, ticket 03): undo gives the whole project back,
//! trees included, and a save takes out the copies no tree cites any more, never those the rescue
//! or another project of the folder cites, and only once the `.redes` is written.

use std::cell::Cell;
use std::io;
use std::sync::Arc;

use super::*;
use crate::pinned_element::{COPY_FOLDER_DIGITS, PINNED_ELEMENTS_DIR, copy_folder};
use crate::project_io::{
    load_from, rescue_path, revision_on_disk, save_if_unchanged, save_if_unchanged_keeping, save_in,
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

    // B1 (round 2): a save takes out only what its `.redes` stopped citing; this one stopped
    // citing @1.0 two saves ago, while the rescue still cited it.
    storage.remove(&rescue_path(project_path())).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        holds(&storage, &copies_of(&old)),
        "without the rescue it stays: this save did not stop citing it"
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

/// B2 (r1-adv-4): a copy that cannot be taken out once the `.redes` is written does not turn the
/// save into an error: the save is done and says which copy stayed, by its folder beside the
/// project, never by an absolute path.
#[test]
fn fia_b2_a_copy_that_cannot_be_removed_leaves_the_save_done_and_names_it() {
    let (mut p, storage, old) = faulty_with_two_valves_saved();
    both_to_1_1(&mut p);
    storage.refuse_removal.set(true);
    let base = revision_on_disk(&storage, project_path()).unwrap().unwrap();
    let saved = save_if_unchanged(&storage, &p, project_path(), base).unwrap();
    assert_eq!(
        revision_on_disk(&storage, project_path()).unwrap(),
        Some(p.revision),
        "the .redes was written"
    );
    assert!(holds(&storage.inner, &copies_of(&old)));
    let [left] = saved.copies_not_removed.as_slice() else {
        panic!("one copy stayed: {saved:?}");
    };
    assert_eq!(left.copy, copy_folder(&old));
    assert!(left.why.contains("en uso"), "{left:?}");
    let notice = saved.notice().unwrap();
    assert!(
        notice.contains("se guardó") && notice.contains(&copy_folder(&old)),
        "{notice}"
    );
    assert!(save_in(&storage, &p, project_path()).is_ok(), "save_in too");
}

/// Every file of `storage` with its bytes.
fn all_files(storage: &MemoryStorage) -> Vec<(PathBuf, Vec<u8>)> {
    storage
        .paths()
        .into_iter()
        .map(|path| {
            let bytes = storage.get(&path).unwrap();
            (path, bytes)
        })
        .collect()
}

/// B1 (r1-adv-1): the app, a session with history on [`PROJECT`], chooses `@1.1` and saves; a CLI
/// order on `a.redes` of the same folder leaves `@1.0` and its save takes the copy of `@1.0` out,
/// since no `.redes` cites it any more; the app undoes and saves. The tree undone has no bytes to
/// write the copy again, so the save is refused before it writes anything, and the `.redes` on
/// disk still opens with every copy.
#[test]
fn b1_undoing_after_another_project_took_the_copy_out_refuses_the_save_before_writing() {
    let storage = MemoryStorage::new();
    let neighbour = Path::new("obra/a.redes");
    save_in(&storage, &valves_at_10(&["VL-111"]), project_path()).unwrap();
    save_in(&storage, &valves_at_10(&["VL-111"]), neighbour).unwrap();
    let opened = load_from(&storage, project_path()).unwrap();
    let old = fingerprint(&opened, VALVE);
    let mut session = Sesion::con_historial(Arc::new(opened), History::default());
    session
        .aplicar_con_bibliotecas(by_code(VALVE_11, &["VL-111"]), &two_versions(), &roots())
        .unwrap();
    save_from_session(&storage, &session);

    let mut cli = load_from(&storage, neighbour).unwrap();
    assign(&mut cli, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let base = revision_on_disk(&storage, neighbour).unwrap().unwrap();
    save_if_unchanged(&storage, &cli, neighbour, base).unwrap();
    assert!(
        !holds(&storage, &copies_of(&old)),
        "a.redes stopped citing @1.0 and no .redes cites it"
    );

    assert!(session.deshacer());
    let before = all_files(&storage);
    let base = revision_on_disk(&storage, project_path()).unwrap().unwrap();
    let kept = session.copias_del_historial();
    let err = save_if_unchanged_keeping(&storage, session.proyecto(), project_path(), base, &kept)
        .unwrap_err();
    assert_eq!(err.code(), ErrorCode::ProjectCopyDamaged, "{err}");
    let message = err.to_string();
    assert!(
        message.contains(&copy_folder(&old)) && message.contains("no se escribió nada"),
        "{message}"
    );
    assert_eq!(all_files(&storage), before, "nothing written nor removed");
    let on_disk = load_from(&storage, project_path()).unwrap();
    assert_eq!(
        pinned_reference(&on_disk, "VL-111").as_deref(),
        Some(VALVE_11)
    );
    assert_eq!(on_disk.elementos[VALVE_11].copies.damaged, None);
}

/// The folder of copies beside [`PROJECT`], as its saves hold it.
fn copies_dir() -> &'static Path {
    Path::new("obra/biblioteca/elementos")
}

/// A memory storage that notes every copy, `.redes` or removal written while the folder of copies
/// is not held.
#[derive(Default)]
struct Probe {
    inner: MemoryStorage,
    unheld: std::cell::RefCell<Vec<String>>,
}

impl Probe {
    fn note_if_unheld(&self, what: String) {
        if self.inner.lock_project(copies_dir()).is_ok() {
            self.unheld.borrow_mut().push(what);
        }
    }
}

impl Storage for Probe {
    fn open(&self, path: &Path) -> io::Result<Box<dyn StoredFile>> {
        self.inner.open(path)
    }

    fn write_with(&self, path: &Path, write: &mut WriteFn<'_>) -> io::Result<()> {
        if path.starts_with(copies_dir()) || path.extension().is_some_and(|e| e == "redes") {
            self.note_if_unheld(format!("escribe {}", path.display()));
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
        self.note_if_unheld(format!("borra {}", dir.display()));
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

/// B1 (r1-adv-2): two saves of the folder never interleave writing copies and taking them out:
/// each save writes its copies, its `.redes` and takes out the copies it stopped citing while it
/// holds the folder of copies, the same hold the rescue takes to write its copies.
#[test]
fn b1_copies_are_written_and_taken_out_only_while_the_folder_of_copies_is_held() {
    let storage = Probe::default();
    let mut p = valves_at_10(&["VL-111", "VL-112"]);
    save_in(&storage, &p, project_path()).unwrap();
    let old = fingerprint(&p, VALVE);
    both_to_1_1(&mut p);
    crate::rescue::write_rescue_in(&storage, &p, Path::new("obra/otro.redes"), 1).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        !holds(&storage.inner, &copies_of(&old)),
        "the save took @1.0 out"
    );
    // A project that pins nothing any more still takes its copies out under the hold.
    let new = fingerprint(&p, VALVE_11);
    p.elementos.clear();
    for node in &mut p.nodes {
        node.elemento = None;
    }
    crate::project_io::save_in(&storage, &p, Path::new("obra/otro.redes")).unwrap();
    crate::rescue::remove_rescue_in(&storage, Path::new("obra/otro.redes")).unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(
        !holds(&storage.inner, &copies_of(&new)),
        "the save took @1.1 out"
    );
    assert_eq!(storage.unheld.borrow().as_slice(), &[] as &[String]);
}

/// B1: a project or a rescue of the folder that cannot be read could cite any copy, so the save
/// that stops citing one leaves it.
#[test]
fn b1_an_unreadable_neighbour_keeps_the_copy_this_save_stopped_citing() {
    for neighbour in ["obra/otro.redes", "obra/otro.redes.rescate"] {
        let (mut p, storage, old, _) = two_valves_saved();
        storage
            .write(Path::new(neighbour), b"{ \"schema\": \"redes.rescate/1\", ")
            .unwrap();
        both_to_1_1(&mut p);
        save_in(&storage, &p, project_path()).unwrap();
        assert!(holds(&storage, &copies_of(&old)), "{neighbour}");
    }
}

/// B1 (r1-adv-2): a save or a rescue that cannot take the folder of copies writes nothing.
#[test]
fn b1_a_save_or_a_rescue_that_cannot_hold_the_folder_of_copies_writes_nothing() {
    let (mut p, storage, _, _) = two_valves_saved();
    both_to_1_1(&mut p);
    let before = all_files(&storage);
    let held = storage.lock_project(copies_dir()).unwrap();
    let err = save_in(&storage, &p, project_path()).unwrap_err();
    assert_eq!(err.code(), ErrorCode::IoLocked, "{err}");
    let err = crate::rescue::write_rescue_in(&storage, &p, project_path(), 1).unwrap_err();
    assert_eq!(err.code(), ErrorCode::IoLocked, "{err}");
    assert_eq!(all_files(&storage), before);
    drop(held);
    save_in(&storage, &p, project_path()).unwrap();
}

/// B1 (r1-adv-2) on the disk: two projects of one folder, each changing its valve and saving over
/// and over at once, never leave a `.redes` citing a copy that is not beside it.
#[test]
fn b1_two_projects_of_one_folder_saved_at_once_never_cite_a_missing_copy() {
    use crate::storage::DiskStorage;
    let dir = crate::scratch::scratch_dir("b1-dos-guardados");
    let names = ["a.redes", "b.redes"];
    for name in names {
        save_in(&DiskStorage, &valves_at_10(&["VL-111"]), &dir.join(name)).unwrap();
    }
    std::thread::scope(|s| {
        for name in names {
            let path = dir.join(name);
            s.spawn(move || {
                let sources = two_versions();
                for i in 0..20 {
                    let held = crate::project_io::hold(&DiskStorage, &path).unwrap();
                    let mut p = load_from(&DiskStorage, &path).unwrap();
                    let to = if i % 2 == 0 { VALVE_11 } else { VALVE };
                    assign(&mut p, &sources, by_code(to, &["VL-111"])).unwrap();
                    crate::project_io::save_held(&DiskStorage, &held, &p, None).unwrap();
                    drop(held);
                    let saved = load_from(&DiskStorage, &path).unwrap();
                    for tree in saved.elementos.values() {
                        assert_eq!(tree.copies.damaged, None, "{name}, vuelta {i}");
                    }
                }
            });
        }
    });
    for name in names {
        let saved = load_from(&DiskStorage, &dir.join(name)).unwrap();
        assert!(saved.elementos.values().all(|t| t.copies.damaged.is_none()));
    }
    let _ = DiskStorage.remove_folder(&dir);
}

/// B1 (r1-adv-3): a project or a rescue of the folder whose name has capitals (`b.REDES`) cites
/// its copies as any other: a save that stops citing one leaves it.
#[test]
fn b1_a_neighbour_or_rescue_named_in_capitals_keeps_the_copies_it_cites() {
    for neighbour in ["obra/b.REDES", "obra/c.Redes.RESCATE"] {
        let (mut p, storage, old, _) = two_valves_saved();
        let written = Path::new("obra/c.redes.rescate");
        crate::rescue::write_rescue_in(&storage, &p, Path::new("obra/c.redes"), p.revision)
            .unwrap();
        let bytes = if neighbour.ends_with(".REDES") {
            storage.get(project_path()).unwrap()
        } else {
            storage.get(written).unwrap()
        };
        storage.remove(written).unwrap();
        storage.write(Path::new(neighbour), &bytes).unwrap();
        both_to_1_1(&mut p);
        save_in(&storage, &p, project_path()).unwrap();
        assert!(holds(&storage, &copies_of(&old)), "{neighbour} cites @1.0");
    }
}

/// B1: a copy folder named in capitals is the copy of its fingerprint (Windows does not tell them
/// apart): kept while a neighbour cites it, taken out once this save stops citing it.
#[test]
fn b1_a_copy_folder_in_capitals_is_the_copy_of_its_fingerprint() {
    for cited_beside in [true, false] {
        let (mut p, storage, old, _) = two_valves_saved();
        if cited_beside {
            save_in(&storage, &p, Path::new("obra/otro.redes")).unwrap();
        }
        let lower = copies_of(&old);
        let upper = Path::new("obra")
            .join(PINNED_ELEMENTS_DIR)
            .join(old[..COPY_FOLDER_DIGITS].to_uppercase());
        for path in storage.paths() {
            if let Ok(rest) = path.strip_prefix(&lower) {
                let bytes = storage.get(&path).unwrap();
                storage.remove(&path).unwrap();
                storage.write(&upper.join(rest), &bytes).unwrap();
            }
        }
        both_to_1_1(&mut p);
        save_in(&storage, &p, project_path()).unwrap();
        assert_eq!(holds(&storage, &upper), cited_beside, "{}", upper.display());
    }
}

/// B1: a save takes out only the copies its `.redes` on disk cited and it no longer cites: a copy
/// folder this project never cited stays, though nothing on disk cites it (a window's history
/// may).
#[test]
fn b1_a_save_takes_out_only_the_copies_it_stopped_citing() {
    let (p, storage, _, _) = two_valves_saved();
    let stranger = Path::new("obra/biblioteca/elementos/0123456789abcdef/elemento.json");
    storage.write(stranger, b"{}").unwrap();
    save_in(&storage, &p, project_path()).unwrap();
    assert!(storage.get(stranger).is_some());
}
