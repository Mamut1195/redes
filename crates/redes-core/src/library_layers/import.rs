//! Writing a layer is copying a validated element into it (P6, docs/28 §7): the element is checked
//! first and a refused one leaves the layer as it was; a published version is never touched (D140).
//! Two imports into one layer take turns on its index's lock (F20-13), so neither loses the other.

use std::path::{Path, PathBuf};

use super::index::{entry_folder, layer_entries, read_entry, write_index};
use super::{INDEX_FILE, LayerWarning, Version};
use crate::error::{ErrorCode, RedesError};
use crate::library_element::{ElementCheck, MANIFEST_FILE, check_element};
use crate::sources::Fuentes;
use crate::storage::Storage;

/// What importing an element did.
#[derive(Clone, Debug)]
pub struct Imported {
    pub check: ElementCheck,
    /// Its folder in the layer; `None` when the element was refused and nothing was written.
    pub destination: Option<PathBuf>,
    /// The files written, inside the element's folder (none if it was already there).
    pub copied: Vec<PathBuf>,
    /// The layer already had this version with the same files: nothing was written.
    pub already_there: bool,
    pub index: Option<PathBuf>,
    pub warnings: Vec<LayerWarning>,
}

/// Validates the element in `folder` and, if nothing refuses it, copies it into the layer at
/// `layer_root` and adds it to the layer's index. Reads through `sources` (the layer too) and
/// writes through `storage`.
pub fn import_element(
    sources: &dyn Fuentes,
    storage: &dyn Storage,
    folder: &Path,
    layer_root: &Path,
) -> Result<Imported, RedesError> {
    let check = check_element(sources, folder);
    let mut imported = Imported {
        check,
        destination: None,
        copied: Vec::new(),
        already_there: false,
        index: None,
        warnings: Vec::new(),
    };
    let Some(manifest) = imported
        .check
        .manifest
        .as_ref()
        .filter(|_| imported.check.errors.is_empty())
    else {
        return Ok(imported);
    };
    let version = Version::parse(&manifest.version).ok_or_else(|| {
        RedesError::new(
            ErrorCode::Internal,
            format!("versión «{}» validada y sin leer", manifest.version),
        )
    })?;
    let (id, destination) = (
        manifest.id.clone(),
        entry_folder(layer_root, &manifest.id, &manifest.version),
    );
    let files = element_files(sources, folder)?;

    let _turn = storage.lock(&layer_root.join(INDEX_FILE))?;
    if storage.exists(&destination.join(MANIFEST_FILE)) {
        same_published_version(sources, &files, &destination, &id, version)?;
        imported.already_there = true;
        imported.destination = Some(destination);
        return Ok(imported);
    }
    let (mut entries, _) = layer_entries(sources, layer_root, &mut imported.warnings)?;
    for (relative, bytes) in &files {
        let target = destination.join(relative);
        storage
            .write(&target, bytes)
            .map_err(|e| RedesError::io_at(&target, &e))?;
        imported.copied.push(relative.clone());
    }
    let entry = read_entry(sources, &destination.join(MANIFEST_FILE), &id, version)
        .map_err(|why| RedesError::new(ErrorCode::LibraryElementInvalid, why))?;
    entries.insert((id, version), entry);
    imported.index = Some(write_index(storage, layer_root, entries.values())?);
    imported.destination = Some(destination);
    Ok(imported)
}

/// The element's files inside its folder with their bytes, the manifest last: a copy cut short
/// leaves a folder without `elemento.json`, which no layer takes for an element.
fn element_files(
    sources: &dyn Fuentes,
    folder: &Path,
) -> Result<Vec<(PathBuf, Vec<u8>)>, RedesError> {
    let mut files = Vec::new();
    for file in sources.list_files(folder)? {
        let Ok(relative) = file.path.strip_prefix(folder) else {
            continue;
        };
        files.push((relative.to_path_buf(), sources.leer(&file.path)?));
    }
    files.sort_by_key(|(relative, _)| relative.as_path() == Path::new(MANIFEST_FILE));
    Ok(files)
}

/// The layer's copy of a published version has the same files: importing it again is not an
/// edit. Anything else would touch a published version (D140).
fn same_published_version(
    sources: &dyn Fuentes,
    files: &[(PathBuf, Vec<u8>)],
    destination: &Path,
    id: &str,
    version: Version,
) -> Result<(), RedesError> {
    let differs = files.iter().find(|(relative, bytes)| {
        sources
            .leer(&destination.join(relative))
            .ok()
            .is_none_or(|there| &there != bytes)
    });
    let Some((relative, _)) = differs else {
        return Ok(());
    };
    Err(RedesError::new(
        ErrorCode::LibraryVersionPublished,
        format!(
            "la capa ya tiene {id}@{version} y su «{}» es otro: una versión publicada no se toca; publique otra MAYOR.MENOR (D140)",
            relative.display()
        ),
    ))
}
