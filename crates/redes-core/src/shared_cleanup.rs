//! Cleaning the shared library (F20-13c): it only grows, because every project leaves its pieces
//! there and a bake that dies leaves its temporaries and its lock behind.
//!
//! A survey lists what can go: piece files the manifest no longer lists, temporaries and the lock
//! of a process that is gone and, when projects are given, the pieces none of them draws. The
//! caller says which processes are alive (the core has no process table); a leftover of a live
//! one, or of one it cannot tell, is kept. A project's own cache is never touched: a project
//! keeps its copy of every piece it took (D17).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use crate::atomic_file::{FileLock, staged_writer};
use crate::bake::{CACHE_DIR, CacheFile, PIECE_EXTENSIONS};
use crate::biblioteca::{Biblioteca, Entrada};
use crate::error::RedesError;
use crate::storage::Storage;

const MANIFEST: &str = "biblioteca.json";

/// A file a process writes aside and renames or removes when it is done; `owner` is that process,
/// when the file says it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Leftover {
    pub path: PathBuf,
    pub owner: Option<u32>,
}

/// A piece of the manifest that none of the projects given draws, with its files.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnusedPiece {
    pub id: String,
    pub files: Vec<PathBuf>,
}

/// What a cleaning of the shared library would remove, and what it keeps because another process
/// may be working in it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedSurvey {
    /// Piece files in the cache that the manifest does not list.
    pub orphans: Vec<PathBuf>,
    /// Temporaries and the lock of a process that is gone.
    pub stale: Vec<Leftover>,
    /// Temporaries and the lock of a process still running, or whose owner cannot be read.
    pub in_use: Vec<Leftover>,
    /// With projects given, the pieces of the manifest none of them draws.
    pub unused: Vec<UnusedPiece>,
}

impl SharedSurvey {
    /// Another process is working in the library: only the leftovers of dead ones may go.
    pub fn busy(&self) -> bool {
        !self.in_use.is_empty()
    }
}

/// Surveys the shared library at `root`. `used` are the pieces the projects given draw (their
/// objects' `modelo`), `None` when no project was given; `alive` tells whether a process runs.
pub fn survey_shared(
    storage: &dyn Storage,
    root: &Path,
    used: Option<&BTreeSet<String>>,
    alive: &dyn Fn(u32) -> bool,
) -> Result<SharedSurvey, RedesError> {
    let manifest = Biblioteca::cargar_de(storage, &root.join(MANIFEST))?;
    let listed: BTreeSet<&str> = manifest.piezas.iter().filter_map(piece_key).collect();
    let mut survey = SharedSurvey::default();
    let mut leftovers = root_leftovers(storage, root)?;
    let cache = root.join(CACHE_DIR);
    for path in files_in(storage, &cache)? {
        match CacheFile::of(&file_name(&path)) {
            CacheFile::Piece(key) if !listed.contains(key) => survey.orphans.push(path.clone()),
            CacheFile::Staged(pid) => leftovers.push(Leftover {
                path: path.clone(),
                owner: Some(pid),
            }),
            CacheFile::Piece(_) | CacheFile::Other => {}
        }
    }
    for leftover in leftovers {
        if leftover.owner.is_some_and(|pid| !alive(pid)) {
            survey.stale.push(leftover);
        } else {
            survey.in_use.push(leftover);
        }
    }
    if let Some(used) = used {
        survey.unused = manifest
            .piezas
            .iter()
            .filter(|piece| !used.contains(&piece.id))
            .map(|piece| UnusedPiece {
                id: piece.id.clone(),
                files: piece_key(piece)
                    .map(|key| existing_piece_files(storage, &cache, key))
                    .unwrap_or_default(),
            })
            .collect();
    }
    Ok(survey)
}

/// Removes what `survey` found: the leftovers of dead processes always; the orphan pieces and the
/// unused ones only when no other process is working in the library, since a bake copies a piece
/// in before it lists it. The unused pieces leave the manifest under its lock first. Returns the
/// files removed.
pub fn clean_shared(
    storage: &dyn Storage,
    root: &Path,
    survey: &SharedSurvey,
) -> Result<Vec<PathBuf>, RedesError> {
    let mut removed = Vec::new();
    for leftover in &survey.stale {
        if still_owned_by(storage, leftover) {
            remove(storage, &leftover.path, &mut removed)?;
        }
    }
    if survey.busy() {
        return Ok(removed);
    }
    if !survey.unused.is_empty() {
        let ids: BTreeSet<&str> = survey.unused.iter().map(|u| u.id.as_str()).collect();
        Biblioteca::update_under_lock_in(storage, &root.join(MANIFEST), |manifest| {
            manifest
                .piezas
                .retain(|piece| !ids.contains(piece.id.as_str()));
        })?;
    }
    let unused_files = survey.unused.iter().flat_map(|u| &u.files);
    for path in survey.orphans.iter().chain(unused_files) {
        remove(storage, path, &mut removed)?;
    }
    Ok(removed)
}

/// The lock and the manifest temporaries next to the manifest.
fn root_leftovers(storage: &dyn Storage, root: &Path) -> Result<Vec<Leftover>, RedesError> {
    let lock = FileLock::path_for(&root.join(MANIFEST));
    let mut leftovers = Vec::new();
    for path in files_in(storage, root)? {
        let owner = if path == lock {
            lock_owner(storage, &path)
        } else {
            match staged_writer(MANIFEST, &file_name(&path)) {
                Some(pid) => Some(pid),
                None => continue,
            }
        };
        leftovers.push(Leftover { path, owner });
    }
    Ok(leftovers)
}

/// The process a lock file names; `None` while it is being written or if it names none.
fn lock_owner(storage: &dyn Storage, lock: &Path) -> Option<u32> {
    FileLock::owner_of(&storage.read_to_string(lock).ok()?)
}

/// A lock may have been released and taken again since the survey: it goes only if the same dead
/// process still holds it.
fn still_owned_by(storage: &dyn Storage, leftover: &Leftover) -> bool {
    match CacheFile::of(&file_name(&leftover.path)) {
        CacheFile::Staged(_) => true,
        _ if staged_writer(MANIFEST, &file_name(&leftover.path)).is_some() => true,
        _ => lock_owner(storage, &leftover.path) == leftover.owner,
    }
}

fn remove(
    storage: &dyn Storage,
    path: &Path,
    removed: &mut Vec<PathBuf>,
) -> Result<(), RedesError> {
    match storage.remove(path) {
        Ok(()) => {
            removed.push(path.to_path_buf());
            Ok(())
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(RedesError::io_at(path, &e)),
    }
}

/// The key of a baked piece: the name of its `.glb` in the cache.
fn piece_key(piece: &Entrada) -> Option<&str> {
    let name = piece.archivo.rsplit(['/', '\\']).next()?;
    match CacheFile::of(name) {
        CacheFile::Piece(key) => Some(key),
        _ => None,
    }
}

fn existing_piece_files(storage: &dyn Storage, cache: &Path, key: &str) -> Vec<PathBuf> {
    PIECE_EXTENSIONS
        .iter()
        .map(|ext| cache.join(format!("{key}.{ext}")))
        .filter(|path| storage.is_file(path))
        .collect()
}

/// The files of folder `dir`, none if it does not exist.
fn files_in(storage: &dyn Storage, dir: &Path) -> Result<Vec<PathBuf>, RedesError> {
    let entries = match storage.entries(dir) {
        Ok(entries) => entries,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Vec::new(),
        Err(e) => return Err(RedesError::io_at(dir, &e)),
    };
    let mut files: Vec<PathBuf> = entries
        .into_iter()
        .filter(|path| storage.is_file(path))
        .collect();
    files.sort();
    Ok(files)
}

fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::bake::{bake_jobs_file, cached_blend, cached_breakdown, cached_glb, staged_piece};
    use crate::storage::MemoryStorage;

    const DEAD: u32 = 111;
    const LIVE: u32 = 222;

    fn alive(pid: u32) -> bool {
        pid == LIVE
    }

    fn entry(id: &str, key: &str) -> Entrada {
        Entrada {
            id: id.into(),
            familia: "comun.accesorio".into(),
            subtipo: Some("codo".into()),
            dn_mm: Some(110),
            archivo: crate::bake::cached_glb_relative(key),
            escala: 1.0,
            triangulos: 10,
            dimensiones_m: [0.1, 0.1, 0.1],
            bytes: 100,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            extras: Default::default(),
            anclas: Default::default(),
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        }
    }

    /// A library listing pieces `kept` and `unused`, with the files of `orphan` that it no longer
    /// lists.
    fn library() -> (MemoryStorage, PathBuf) {
        let root = PathBuf::from("compartida");
        let storage = MemoryStorage::new();
        let manifest = Biblioteca {
            schema: "redes.biblioteca.proyecto/1".into(),
            piezas: vec![entry("codo-kept", "kept"), entry("codo-unused", "unused")],
        };
        manifest.guardar_en(&storage, &root.join(MANIFEST)).unwrap();
        for key in ["kept", "unused", "orphan"] {
            storage.write(&cached_glb(&root, key), b"glb").unwrap();
            storage.write(&cached_breakdown(&root, key), b"{}").unwrap();
        }
        storage
            .write(&cached_blend(&root, "orphan"), b"blend")
            .unwrap();
        (storage, root)
    }

    fn cache(root: &Path) -> PathBuf {
        root.join(CACHE_DIR)
    }

    #[test]
    fn a_survey_finds_orphan_pieces_and_dead_leftovers_and_keeps_live_ones() {
        let (storage, root) = library();
        let dead_glb = staged_piece(&cache(&root), "kept", "glb", DEAD);
        let live_glb = staged_piece(&cache(&root), "new", "glb", LIVE);
        let dead_jobs = bake_jobs_file(&cache(&root), DEAD);
        let lock = FileLock::path_for(&root.join(MANIFEST));
        let dead_manifest = root.join(format!("{MANIFEST}.{DEAD}.0.tmp"));
        for path in [&dead_glb, &live_glb, &dead_jobs, &dead_manifest] {
            storage.write(path, b"x").unwrap();
        }
        storage.write(&lock, DEAD.to_string().as_bytes()).unwrap();
        storage
            .write(&cache(&root).join("leeme.txt"), b"mine")
            .unwrap();

        let survey = survey_shared(&storage, &root, None, &alive).unwrap();
        assert_eq!(
            survey.orphans,
            vec![
                cached_blend(&root, "orphan"),
                cached_breakdown(&root, "orphan"),
                cached_glb(&root, "orphan"),
            ]
        );
        let mut stale: Vec<&Path> = survey.stale.iter().map(|l| l.path.as_path()).collect();
        stale.sort();
        let mut expected = vec![
            lock.as_path(),
            dead_manifest.as_path(),
            dead_glb.as_path(),
            dead_jobs.as_path(),
        ];
        expected.sort();
        assert_eq!(stale, expected);
        assert_eq!(
            survey.in_use,
            vec![Leftover {
                path: live_glb,
                owner: Some(LIVE)
            }]
        );
        assert!(survey.unused.is_empty(), "no project given");
    }

    #[test]
    fn a_lock_whose_owner_cannot_be_read_is_kept() {
        let (storage, root) = library();
        let lock = FileLock::path_for(&root.join(MANIFEST));
        storage.write(&lock, b"").unwrap();
        let survey = survey_shared(&storage, &root, None, &alive).unwrap();
        assert_eq!(
            survey.in_use,
            vec![Leftover {
                path: lock,
                owner: None
            }]
        );
        assert!(survey.busy());
    }

    #[test]
    fn cleaning_leaves_only_what_the_manifest_lists_and_the_projects_draw() {
        let (storage, root) = library();
        let dead_glb = staged_piece(&cache(&root), "kept", "glb", DEAD);
        storage.write(&dead_glb, b"x").unwrap();
        let used = BTreeSet::from(["codo-kept".to_string()]);
        let survey = survey_shared(&storage, &root, Some(&used), &alive).unwrap();
        assert_eq!(survey.unused.len(), 1);
        assert_eq!(survey.unused[0].id, "codo-unused");

        let removed = clean_shared(&storage, &root, &survey).unwrap();
        assert_eq!(removed.len(), 1 + 3 + 2, "{removed:?}");
        let mut left = files_in(&storage, &cache(&root)).unwrap();
        left.sort();
        assert_eq!(
            left,
            vec![cached_breakdown(&root, "kept"), cached_glb(&root, "kept")]
        );
        let manifest = Biblioteca::cargar_de(&storage, &root.join(MANIFEST)).unwrap();
        let ids: Vec<&str> = manifest.piezas.iter().map(|p| p.id.as_str()).collect();
        assert_eq!(ids, ["codo-kept"]);
    }

    /// A bake copies a piece into the cache before it lists it: while another process works in
    /// the library, a cleaning removes only the leftovers of dead ones.
    #[test]
    fn with_another_process_at_work_only_dead_leftovers_go() {
        let (storage, root) = library();
        let dead_glb = staged_piece(&cache(&root), "kept", "glb", DEAD);
        let live_glb = staged_piece(&cache(&root), "new", "glb", LIVE);
        storage.write(&dead_glb, b"x").unwrap();
        storage.write(&live_glb, b"x").unwrap();
        let used = BTreeSet::new();
        let survey = survey_shared(&storage, &root, Some(&used), &alive).unwrap();
        assert!(survey.busy());

        let removed = clean_shared(&storage, &root, &survey).unwrap();
        assert_eq!(removed, vec![dead_glb]);
        assert!(storage.is_file(&cached_glb(&root, "orphan")));
        assert!(storage.is_file(&live_glb));
        let manifest = Biblioteca::cargar_de(&storage, &root.join(MANIFEST)).unwrap();
        assert_eq!(manifest.piezas.len(), 2);
    }

    /// Between the survey and the cleaning the dead owner's lock was released and another process
    /// took it: that lock is not removed.
    #[test]
    fn a_lock_taken_again_since_the_survey_is_not_removed() {
        let (storage, root) = library();
        let lock = FileLock::path_for(&root.join(MANIFEST));
        storage.write(&lock, DEAD.to_string().as_bytes()).unwrap();
        let survey = survey_shared(&storage, &root, None, &alive).unwrap();
        storage.write(&lock, LIVE.to_string().as_bytes()).unwrap();
        clean_shared(&storage, &root, &survey).unwrap();
        assert!(storage.is_file(&lock));
    }

    #[test]
    fn a_cache_name_says_whose_file_it_is() {
        let cache = Path::new("c");
        let name = |p: PathBuf| file_name(&p);
        assert_eq!(
            CacheFile::of(&name(cached_glb(Path::new(""), "k"))),
            CacheFile::Piece("k")
        );
        assert_eq!(
            CacheFile::of(&name(cached_breakdown(Path::new(""), "k"))),
            CacheFile::Piece("k")
        );
        for ext in PIECE_EXTENSIONS {
            assert_eq!(
                CacheFile::of(&name(staged_piece(cache, "k", ext, 7))),
                CacheFile::Staged(7)
            );
        }
        assert_eq!(
            CacheFile::of(&name(bake_jobs_file(cache, 9))),
            CacheFile::Staged(9)
        );
        for other in ["k.png", "k.x.glb", "lote-x.json", ".glb", "k.tmp.x.glb"] {
            assert_eq!(CacheFile::of(other), CacheFile::Other, "{other}");
        }
    }
}
