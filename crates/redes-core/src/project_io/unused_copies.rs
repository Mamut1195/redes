//! The copies of pinned elements a save takes out (F25-06, CA-12): the folders of
//! `biblioteca/elementos/` that no tree of the project cites, once the `.redes` is written. A save
//! from a session with history also keeps those its undo and redo steps cite (DAT-01): undoing
//! puts back a tree whose copy may have no bytes left to write but the ones beside the project.
//!
//! The folder of copies is the project folder's, not the `.redes`'s: another project beside it,
//! or the rescue file of either (D148), may cite a copy this one no longer uses, so those stay.
//! One of them that cannot be read could cite any copy, and then none goes.

use std::collections::{BTreeMap, BTreeSet};
use std::io;
use std::path::{Path, PathBuf};

use serde::Deserialize;

use super::{EXT, RESCUE_SCHEMA};
use crate::error::RedesError;
use crate::model::Project;
use crate::pinned_element::{COPY_FOLDER_DIGITS, PINNED_ELEMENTS_DIR, UndoCopies};
use crate::storage::{Storage, folder_of};

/// Removes the copy folders beside `path` that neither `p`, `kept` nor anything beside it cites. A
/// folder that cannot be removed is an error that says the `.redes` was saved: the next save tries
/// again.
pub(super) fn remove_unused_copies(
    storage: &dyn Storage,
    p: &Project,
    path: &Path,
    kept: &UndoCopies,
) -> Result<(), RedesError> {
    let copies = folder_of(path).join(PINNED_ELEMENTS_DIR);
    let folders = match storage.folders(&copies) {
        Ok(folders) => folders,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(()),
        Err(e) => return Err(RedesError::io_at(&copies, &e)),
    };
    let cited = short_names(
        p.elementos
            .values()
            .flat_map(|t| &t.tree)
            .map(|e| e.fingerprint.as_str())
            .chain(kept.fingerprints()),
    );
    let unused: Vec<PathBuf> = folders
        .into_iter()
        .filter(|f| copy_name(f).is_some_and(|name| !cited.contains(name)))
        .collect();
    if unused.is_empty() {
        return Ok(());
    }
    let Some(cited_beside) = cited_beside(storage, path) else {
        return Ok(());
    };
    for folder in unused {
        if copy_name(&folder).is_some_and(|name| cited_beside.contains(name)) {
            continue;
        }
        storage
            .remove_folder(&folder)
            .map_err(|e| RedesError::io_at(&folder, &not_removed(&e)))?;
    }
    Ok(())
}

fn not_removed(e: &io::Error) -> io::Error {
    io::Error::new(
        e.kind(),
        format!(
            "el .redes se guardó, pero no se pudo borrar esta copia de un elemento que ya no usa \
             ({e}); se vuelve a intentar al guardar otra vez"
        ),
    )
}

/// The name of a copy folder: the first [`COPY_FOLDER_DIGITS`] hex digits of a fingerprint.
fn copy_name(folder: &Path) -> Option<&str> {
    let name = folder.file_name()?.to_str()?;
    (name.len() == COPY_FOLDER_DIGITS && name.bytes().all(|b| b.is_ascii_hexdigit()))
        .then_some(name)
}

fn short_names<'a>(fingerprints: impl Iterator<Item = &'a str>) -> BTreeSet<String> {
    fingerprints
        .map(|f| f.chars().take(COPY_FOLDER_DIGITS).collect())
        .collect()
}

/// The copies the other projects of the folder and every rescue file in it cite; `None` if one
/// of them cannot be read.
fn cited_beside(storage: &dyn Storage, path: &Path) -> Option<BTreeSet<String>> {
    let rescue_ext = format!(".{EXT}.rescate");
    let project_ext = format!(".{EXT}");
    let mut cited = BTreeSet::new();
    for entry in storage.entries(folder_of(path)).ok()? {
        let Some(name) = entry.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        let trees = if name.ends_with(&rescue_ext) {
            rescue_trees(storage, &entry)?
        } else if name.ends_with(&project_ext) && entry.file_name() != path.file_name() {
            project_trees(storage, &entry)?
        } else {
            continue;
        };
        cited.extend(short_names(
            trees
                .values()
                .flat_map(|t| &t.arbol)
                .map(|e| e.huella.as_str()),
        ));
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
