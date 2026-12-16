//! The copies of pinned elements a save takes out (F25-06, CA-12): the folders of
//! `biblioteca/elementos/` that the `.redes` on disk cited and the project saved no longer cites,
//! once the `.redes` is written. A save from a session with history also keeps those its undo and
//! redo steps cite (DAT-01): undoing puts back a tree whose copy may have no bytes left to write
//! but the ones beside the project.
//!
//! The folder of copies is the project folder's, not the `.redes`'s (B1): another project beside
//! it, or the rescue file of any (D148), may cite a copy this one no longer uses, so those stay;
//! one of them that cannot be read could cite any copy, and then none goes. A copy this project
//! never cited is not its to take out: a window over another project may hold it in its history.
//! Saves and rescues hold the folder of copies from writing copies to taking them out
//! ([`hold_copies`]), so no save takes out a copy another one has written and not cited yet.
//! Names are compared without case: Windows does not tell `b.REDES` from `b.redes`, nor a folder
//! `5FC0…` from `5fc0…`.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{CopyNotRemoved, EXT, RESCUE_SCHEMA};
use crate::error::RedesError;
use crate::model::Project;
use crate::pinned_element::{COPY_FOLDER_DIGITS, PINNED_ELEMENTS_DIR, UndoCopies, copy_folder};
use crate::storage::{Storage, StorageLock, folder_of};

/// The folder of copies beside the `.redes` at `path`.
fn copies_beside(path: &Path) -> PathBuf {
    folder_of(path).join(PINNED_ELEMENTS_DIR)
}

/// Holds the folder of copies beside the `.redes` at `path` against the saves and rescues of the
/// other projects of the folder (B1), with the `.redes`'s own kind of lock (D147): needed when `p`
/// pins elements, whose copies the save writes, or the folder has copies a save may take out.
/// `None` when neither.
pub(super) fn hold_copies(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
) -> Result<Option<StorageLock>, RedesError> {
    let copies = copies_beside(path);
    let has_copies = storage.folders(&copies).is_ok_and(|f| !f.is_empty());
    if p.elementos.is_empty() && !has_copies {
        return Ok(None);
    }
    storage.lock_project(&copies).map(Some)
}

/// The copy folders the `.redes` at `path` cites now and `p` and `kept` no longer cite: what a save
/// of `p` may take out once its `.redes` is written. Read before writing it, with the folder of
/// copies held.
pub(super) struct StoppedCiting {
    folders: Vec<PathBuf>,
}

impl StoppedCiting {
    pub(super) fn before_saving(
        storage: &dyn Storage,
        p: &Project,
        path: &Path,
        kept: &UndoCopies,
    ) -> StoppedCiting {
        let none = StoppedCiting {
            folders: Vec::new(),
        };
        let Ok(folders) = storage.folders(&copies_beside(path)) else {
            return none;
        };
        let cited = short_names(
            p.elementos
                .values()
                .flat_map(|t| &t.tree)
                .map(|e| e.fingerprint.as_str())
                .chain(kept.fingerprints()),
        );
        let uncited: Vec<PathBuf> = folders
            .into_iter()
            .filter(|f| copy_name(f).is_some_and(|name| !cited.contains(&name)))
            .collect();
        if uncited.is_empty() {
            return none;
        }
        let Some(cited_before) = project_trees(storage, path).map(|t| cited_by(&t)) else {
            return none;
        };
        StoppedCiting {
            folders: uncited
                .into_iter()
                .filter(|f| copy_name(f).is_some_and(|name| cited_before.contains(&name)))
                .collect(),
        }
    }

    /// Takes out, once the `.redes` at `path` is written, the folders no other `.redes` or rescue
    /// of the folder cites. One that cannot be removed stays and is named: the save is done.
    pub(super) fn remove(self, storage: &dyn Storage, path: &Path) -> Vec<CopyNotRemoved> {
        if self.folders.is_empty() {
            return Vec::new();
        }
        let Some(cited_beside) = cited_beside(storage, path) else {
            return Vec::new();
        };
        let mut not_removed = Vec::new();
        for folder in self.folders {
            let Some(name) = copy_name(&folder) else {
                continue;
            };
            if cited_beside.contains(&name) {
                continue;
            }
            if let Err(e) = storage.remove_folder(&folder) {
                not_removed.push(CopyNotRemoved {
                    copy: copy_folder(&name),
                    why: e.to_string(),
                });
            }
        }
        not_removed
    }
}

/// The name of a folder in lower case: a copy's is the first [`COPY_FOLDER_DIGITS`] hex digits of
/// its fingerprint. Only a name the `.redes` cited is ever taken out, so a folder that is no copy
/// never is.
fn copy_name(folder: &Path) -> Option<String> {
    Some(folder.file_name()?.to_str()?.to_ascii_lowercase())
}

fn short_names<'a>(fingerprints: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    fingerprints
        .map(|f| {
            f.chars()
                .take(COPY_FOLDER_DIGITS)
                .collect::<String>()
                .to_ascii_lowercase()
        })
        .collect()
}

fn cited_by(trees: &BTreeMap<String, CitedTree>) -> BTreeSet<String> {
    short_names(
        trees
            .values()
            .flat_map(|t| &t.arbol)
            .map(|e| e.huella.as_str()),
    )
}

/// The copies the other projects of the folder and every rescue file in it cite, whatever the
/// case of their names; `None` if one of them cannot be read. Only `path` itself, by its exact
/// name, is left out: it cites what the save just wrote.
fn cited_beside(storage: &dyn Storage, path: &Path) -> Option<BTreeSet<String>> {
    let rescue_ext = format!(".{EXT}.rescate");
    let project_ext = format!(".{EXT}");
    let mut cited = BTreeSet::new();
    for entry in storage.entries(folder_of(path)).ok()? {
        let Some(name) = entry.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let lower = name.to_ascii_lowercase();
        let trees = if lower.ends_with(&rescue_ext) {
            rescue_trees(storage, &entry)?
        } else if lower.ends_with(&project_ext) && entry.file_name() != path.file_name() {
            project_trees(storage, &entry)?
        } else {
            continue;
        };
        cited.extend(cited_by(&trees));
    }
    Some(cited)
}

/// A pinned tree as far as its copies go.
#[derive(Deserialize)]
struct CitedTree {
    arbol: Vec<CitedElement>,
}

#[derive(Deserialize)]
struct CitedElement {
    huella: String,
}

#[derive(Deserialize)]
struct CitedProject {
    #[serde(default)]
    elementos: BTreeMap<String, CitedTree>,
}

/// The trees a `.redes` cites; the rest of it is skipped, never built.
fn project_trees(storage: &dyn Storage, path: &Path) -> Option<BTreeMap<String, CitedTree>> {
    let text = storage.read_to_string(path).ok()?;
    serde_json::from_str::<CitedProject>(&text)
        .ok()
        .map(|p| p.elementos)
}

fn rescue_trees(storage: &dyn Storage, path: &Path) -> Option<BTreeMap<String, CitedTree>> {
    #[derive(Deserialize)]
    struct Rescue {
        schema: String,
        proyecto: CitedProject,
    }
    let text = storage.read_to_string(path).ok()?;
    match serde_json::from_str::<Rescue>(&text) {
        Ok(rescue) if rescue.schema == RESCUE_SCHEMA => Some(rescue.proyecto.elementos),
        _ => None,
    }
}
