//! The index of a layer, `indice.json` (`redes.biblioteca.indice/1`; docs/28 §6.4): per element
//! its identity, level, Redes family, fingerprint and folder, loaded into maps by `(id, version)`
//! and by `(familia_redes, subtipo)`, so a search is logarithmic and opens no manifest.
//!
//! The index is trusted only while it names exactly the element folders the layer holds. One that
//! does not, or that cannot be read, warns `W_BIB_INDICE_DESACTUALIZADO` and the layer is walked
//! instead; a manifest whose fingerprint changed under a matching index is caught when it is used.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{
    Layer, LayerWarning, STALE_INDEX_WARNING, UNREADABLE_ELEMENT_WARNING, Version, VersionRequest,
};
use crate::base::Fingerprint;
use crate::error::{ErrorCode, RedesError};
use crate::library_element::{ElementCheck, MANIFEST_FILE, MAX_MANIFEST_BYTES, check_element};
use crate::library_ref::is_identity_part;
use crate::sources::Fuentes;
use crate::storage::Storage;

pub const INDEX_SCHEMA: &str = "redes.biblioteca.indice/1";
pub const INDEX_FILE: &str = "indice.json";
/// Five thousand elements take about a megabyte (docs/28 §6.4): far above, it is not an index.
const MAX_INDEX_BYTES: u64 = 64 << 20;
/// How many missing or foreign folders a stale index's warning names.
const NAMED_IN_WARNING: usize = 5;

/// One element as the index lists it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct IndexEntry {
    pub id: String,
    pub version: String,
    #[serde(rename = "nivel")]
    pub level: u8,
    #[serde(
        rename = "familia_redes",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub redes_family: Option<String>,
    #[serde(rename = "subtipo", default, skip_serializing_if = "Option::is_none")]
    pub subtype: Option<String>,
    /// BLAKE3 of the bytes of `elemento.json` (decision of F25-03: the bytes, not a canonical
    /// form, so any edit of a published version shows).
    #[serde(rename = "huella")]
    pub fingerprint: String,
    /// `<family>/<name>/<version>` inside the layer.
    #[serde(rename = "ruta")]
    pub path: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct IndexFile {
    schema: String,
    #[serde(rename = "elementos")]
    elements: Vec<IndexEntry>,
}

/// The few fields of a manifest the index keeps; the rest is the validator's.
#[derive(Deserialize)]
struct ManifestSummary {
    #[serde(rename = "nivel")]
    level: u8,
    #[serde(rename = "familia_redes", default)]
    redes_family: Option<String>,
    #[serde(rename = "subtipo", default)]
    subtype: Option<String>,
}

type Key = (String, Version);

/// One layer's elements, found by identity or by Redes family.
#[derive(Clone, Debug)]
pub struct LayerIndex {
    pub layer: Layer,
    pub root: PathBuf,
    /// Whether the layer's `indice.json` was used (else the layer was walked).
    pub from_index: bool,
    pub warnings: Vec<LayerWarning>,
    by_id: BTreeMap<Key, IndexEntry>,
    by_family: BTreeMap<(String, Option<String>), BTreeSet<Key>>,
}

impl LayerIndex {
    /// The elements of the layer at `root`, from its index if it matches the folders.
    pub fn load(
        sources: &dyn Fuentes,
        layer: Layer,
        root: &Path,
    ) -> Result<LayerIndex, RedesError> {
        let mut warnings = Vec::new();
        let (by_id, from_index) = layer_entries(sources, root, &mut warnings)?;
        let mut by_family: BTreeMap<_, BTreeSet<Key>> = BTreeMap::new();
        for (key, entry) in &by_id {
            if let Some(family) = &entry.redes_family {
                by_family
                    .entry((family.clone(), entry.subtype.clone()))
                    .or_default()
                    .insert(key.clone());
            }
        }
        Ok(LayerIndex {
            layer,
            root: root.to_path_buf(),
            from_index,
            warnings,
            by_id,
            by_family,
        })
    }

    /// Every element, by identity and version.
    pub fn entries(&self) -> impl Iterator<Item = &IndexEntry> {
        self.by_id.values()
    }

    /// The element `id` at the version asked: the exact one, or the highest minor of a major.
    pub fn find(&self, id: &str, version: VersionRequest) -> Option<&IndexEntry> {
        match version {
            VersionRequest::Exact(v) => self.by_id.get(&(id.to_string(), v)),
            VersionRequest::Major(major) => {
                let lowest = Version { major, minor: 0 };
                let highest = Version {
                    major,
                    minor: u32::MAX,
                };
                self.by_id
                    .range((id.to_string(), lowest)..=(id.to_string(), highest))
                    .next_back()
                    .map(|(_, entry)| entry)
            }
        }
    }

    /// The elements that go in a node of `family` and `subtype`, by identity and version.
    pub fn by_family(&self, family: &str, subtype: Option<&str>) -> Vec<&IndexEntry> {
        self.by_family
            .get(&(family.to_string(), subtype.map(str::to_string)))
            .into_iter()
            .flatten()
            .filter_map(|key| self.by_id.get(key))
            .collect()
    }

    /// The folder of `entry`, from its identity (never from what an index wrote).
    pub fn folder_of(&self, entry: &IndexEntry) -> PathBuf {
        entry_folder(&self.root, &entry.id, &entry.version)
    }

    /// Reads the manifest of `entry` to check the index's fingerprint: a manifest edited under a
    /// matching index warns and `entry` takes the fingerprint read.
    pub(super) fn verify(
        &self,
        sources: &dyn Fuentes,
        entry: &mut IndexEntry,
    ) -> Option<LayerWarning> {
        if !self.from_index {
            return None;
        }
        let manifest = self.folder_of(entry).join(MANIFEST_FILE);
        let actual = read_up_to(sources, &manifest, MAX_MANIFEST_BYTES)
            .map(|bytes| Fingerprint::of(&bytes).blake3)
            .unwrap_or_default();
        if actual == entry.fingerprint {
            return None;
        }
        entry.fingerprint = actual;
        Some(stale_warning(
            &self.root,
            &format!(
                "la huella de {}@{} no es la que anota",
                entry.id, entry.version
            ),
        ))
    }
}

/// `<root>/<family>/<name>/<version>`.
pub(super) fn entry_folder(root: &Path, id: &str, version: &str) -> PathBuf {
    let mut folder = root.to_path_buf();
    folder.extend(id.split('/'));
    folder.push(version);
    folder
}

/// The layer's elements by key: from its index when it names exactly the element folders there,
/// else walking them (and the second answer is `false`).
pub(super) fn layer_entries(
    sources: &dyn Fuentes,
    root: &Path,
    warnings: &mut Vec<LayerWarning>,
) -> Result<(BTreeMap<Key, IndexEntry>, bool), RedesError> {
    let folders = element_folders(sources, root)?;
    if let Some(indexed) = matching_index(sources, root, &folders, warnings) {
        return Ok((indexed, true));
    }
    Ok((scan(sources, root, &folders, warnings), false))
}

/// The element folders of a layer by key: each `<family>/<name>/<MAJOR.MINOR>/elemento.json`
/// under `root`. A layer whose folder is not there yet holds none.
fn element_folders(sources: &dyn Fuentes, root: &Path) -> Result<BTreeSet<Key>, RedesError> {
    let files = match sources.list_files(root) {
        Ok(files) => files,
        Err(e) if e.code() == ErrorCode::IoNotFound => return Ok(BTreeSet::new()),
        Err(e) => return Err(e),
    };
    Ok(files
        .iter()
        .filter_map(|file| element_key(file.path.strip_prefix(root).ok()?))
        .collect())
}

/// The key of a manifest at `relative` inside a layer, if it sits where an element's does.
fn element_key(relative: &Path) -> Option<Key> {
    let parts: Vec<&str> = relative.iter().map(|p| p.to_str()).collect::<Option<_>>()?;
    let [family, name, version, MANIFEST_FILE] = parts.as_slice() else {
        return None;
    };
    if !is_identity_part(family) || !is_identity_part(name) {
        return None;
    }
    Some((format!("{family}/{name}"), Version::parse(version)?))
}

/// The index of the layer, if it can be read and names exactly `folders`; else it warns why.
fn matching_index(
    sources: &dyn Fuentes,
    root: &Path,
    folders: &BTreeSet<Key>,
    warnings: &mut Vec<LayerWarning>,
) -> Option<BTreeMap<Key, IndexEntry>> {
    let path = root.join(INDEX_FILE);
    if !sources.existe(&path) {
        return None;
    }
    let indexed = match read_index(sources, &path) {
        Ok(indexed) => indexed,
        Err(why) => {
            warnings.push(stale_warning(root, &why));
            return None;
        }
    };
    let named: BTreeSet<Key> = indexed.keys().cloned().collect();
    if &named == folders {
        return Some(indexed);
    }
    warnings.push(stale_warning(root, &listing_difference(&named, folders)));
    None
}

/// A layer's fingerprints as its `indice.json` writes them down, read alone: no manifest is opened
/// and the layer is not walked, so comparing a project's pins costs one file and one look per
/// element whatever the layer's size (F25-06).
#[derive(Clone, Debug)]
pub struct IndexedFingerprints {
    root: PathBuf,
    by_key: BTreeMap<Key, String>,
}

impl IndexedFingerprints {
    /// The index of the layer at `root`; `None` when there is none or it cannot be read.
    pub fn read(sources: &dyn Fuentes, root: &Path) -> Option<IndexedFingerprints> {
        let indexed = read_index(sources, &root.join(INDEX_FILE)).ok()?;
        Some(IndexedFingerprints {
            root: root.to_path_buf(),
            by_key: indexed
                .into_iter()
                .map(|(key, entry)| (key, entry.fingerprint))
                .collect(),
        })
    }

    /// The fingerprint the index writes down for `id` at `version`, while the layer still holds
    /// that element's manifest (looked for, not read): an index that names a folder no longer there
    /// tells nothing about it.
    pub fn of(&self, sources: &dyn Fuentes, id: &str, version: Version) -> Option<&str> {
        let fingerprint = self.by_key.get(&(id.to_string(), version))?;
        let manifest = entry_folder(&self.root, id, &version.to_string()).join(MANIFEST_FILE);
        sources.existe(&manifest).then_some(fingerprint.as_str())
    }
}

/// The entries of the index at `path` by key, or why they cannot be trusted.
fn read_index(sources: &dyn Fuentes, path: &Path) -> Result<BTreeMap<Key, IndexEntry>, String> {
    let bytes = read_up_to(sources, path, MAX_INDEX_BYTES).map_err(|e| e.message())?;
    let file: IndexFile = serde_json::from_slice(&bytes).map_err(|e| format!("ilegible: {e}"))?;
    if file.schema != INDEX_SCHEMA {
        return Err(format!("{} no es {INDEX_SCHEMA}", file.schema));
    }
    let mut entries = BTreeMap::new();
    for entry in file.elements {
        let key = Version::parse(&entry.version).map(|v| (entry.id.clone(), v));
        let expected = format!("{}/{}", entry.id, entry.version);
        match key {
            Some(key) if entry.path == expected => {
                entries.insert(key, entry);
            }
            _ => {
                return Err(format!(
                    "la entrada {}@{} no es la de una carpeta <familia>/<nombre>/<MAYOR.MENOR> (ruta «{}»)",
                    entry.id, entry.version, entry.path
                ));
            }
        }
    }
    Ok(entries)
}

fn listing_difference(indexed: &BTreeSet<Key>, folders: &BTreeSet<Key>) -> String {
    let named = |keys: Vec<&Key>| {
        keys.iter()
            .take(NAMED_IN_WARNING)
            .map(|(id, v)| format!("{id}@{v}"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let missing: Vec<&Key> = folders.difference(indexed).collect();
    let foreign: Vec<&Key> = indexed.difference(folders).collect();
    let mut parts = Vec::new();
    if !missing.is_empty() {
        parts.push(format!("no anota {} ({})", missing.len(), named(missing)));
    }
    if !foreign.is_empty() {
        parts.push(format!(
            "anota {} que no están ({})",
            foreign.len(),
            named(foreign)
        ));
    }
    parts.join("; ")
}

fn stale_warning(root: &Path, why: &str) -> LayerWarning {
    LayerWarning {
        code: STALE_INDEX_WARNING,
        message: format!(
            "{}: {why}; se recorre la capa (igual de correcto, más lento). Rehágalo con `redes biblioteca validar --capa {} --indexar`",
            root.join(INDEX_FILE).display(),
            root.display()
        ),
    }
}

/// Every element of `folders` read from its manifest; one that cannot be read is left out.
fn scan(
    sources: &dyn Fuentes,
    root: &Path,
    folders: &BTreeSet<Key>,
    warnings: &mut Vec<LayerWarning>,
) -> BTreeMap<Key, IndexEntry> {
    let mut entries = BTreeMap::new();
    for (id, version) in folders {
        let manifest = entry_folder(root, id, &version.to_string()).join(MANIFEST_FILE);
        match read_entry(sources, &manifest, id, *version) {
            Ok(entry) => {
                entries.insert((id.clone(), *version), entry);
            }
            Err(why) => warnings.push(LayerWarning {
                code: UNREADABLE_ELEMENT_WARNING,
                message: format!("{}: {why}; se deja fuera", manifest.display()),
            }),
        }
    }
    entries
}

/// The index entry of the element whose manifest is at `manifest`.
pub(super) fn read_entry(
    sources: &dyn Fuentes,
    manifest: &Path,
    id: &str,
    version: Version,
) -> Result<IndexEntry, String> {
    let bytes = read_up_to(sources, manifest, MAX_MANIFEST_BYTES).map_err(|e| e.message())?;
    let text = std::str::from_utf8(&bytes).map_err(|_| "no es texto UTF-8".to_string())?;
    let summary: ManifestSummary = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("JSON ilegible: {e}"))?;
    Ok(IndexEntry {
        id: id.to_string(),
        version: version.to_string(),
        level: summary.level,
        redes_family: summary.redes_family,
        subtype: summary.subtype,
        fingerprint: Fingerprint::of(&bytes).blake3,
        path: format!("{id}/{version}"),
    })
}

/// The bytes of `path` up to `cap`; past it, `E_BIB_ELEMENTO_GRANDE` without reading it whole.
pub(crate) fn read_up_to(
    sources: &dyn Fuentes,
    path: &Path,
    cap: u64,
) -> Result<Vec<u8>, RedesError> {
    let mut bytes = Vec::new();
    sources
        .abrir(path)?
        .take(cap.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(|e| RedesError::io_at(path, &e))?;
    if bytes.len() as u64 > cap {
        return Err(RedesError::new(
            ErrorCode::LibraryElementTooLarge,
            format!("{} pasa de {} MB: no se lee", path.display(), cap >> 20),
        ));
    }
    Ok(bytes)
}

/// Writes the index of the layer at `root` with `entries`, in order: the same layer always
/// gives the same bytes.
pub fn write_index<'a>(
    storage: &dyn Storage,
    root: &Path,
    entries: impl IntoIterator<Item = &'a IndexEntry>,
) -> Result<PathBuf, RedesError> {
    let mut elements: Vec<IndexEntry> = entries.into_iter().cloned().collect();
    elements.sort_by(|a, b| {
        let key = |e: &IndexEntry| (e.id.clone(), Version::parse(&e.version));
        key(a).cmp(&key(b))
    });
    let file = IndexFile {
        schema: INDEX_SCHEMA.to_string(),
        elements,
    };
    let mut text = serde_json::to_string_pretty(&file)
        .map_err(|e| RedesError::new(ErrorCode::Internal, format!("índice: {e}")))?;
    text.push('\n');
    let path = root.join(INDEX_FILE);
    storage
        .write(&path, text.as_bytes())
        .map_err(|e| RedesError::io_at(&path, &e))?;
    Ok(path)
}

/// Whether a layer's index says what its folders hold.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndexState {
    Missing,
    Current,
    Stale,
}

impl IndexState {
    pub fn name(self) -> &'static str {
        match self {
            IndexState::Missing => "ausente",
            IndexState::Current => "al_dia",
            IndexState::Stale => "desactualizado",
        }
    }
}

/// What validating a whole layer found (`biblioteca validar --capa`).
#[derive(Clone, Debug)]
pub struct LayerCheck {
    pub root: PathBuf,
    /// Each element folder, inside the layer, with what validating it found.
    pub elements: Vec<(PathBuf, ElementCheck)>,
    /// Manifests that do not sit at `<family>/<name>/<MAJOR.MINOR>/elemento.json`.
    pub misplaced: Vec<PathBuf>,
    /// The index the layer's elements give, read from their manifests.
    pub entries: Vec<IndexEntry>,
    pub index: IndexState,
    pub warnings: Vec<LayerWarning>,
}

impl LayerCheck {
    /// Whether some element keeps the layer from being indexed.
    pub fn has_errors(&self) -> bool {
        !self.misplaced.is_empty() || self.elements.iter().any(|(_, c)| !c.errors.is_empty())
    }
}

/// Validates every element of the layer at `root` and compares its index with what the elements
/// say, reading through `sources` and writing nothing.
pub fn check_layer(sources: &dyn Fuentes, root: &Path) -> Result<LayerCheck, RedesError> {
    let files = sources.list_files(root)?;
    let mut elements = Vec::new();
    let mut misplaced = Vec::new();
    let mut folders = BTreeSet::new();
    for file in &files {
        let Ok(relative) = file.path.strip_prefix(root) else {
            continue;
        };
        if relative.file_name().is_none_or(|n| n != MANIFEST_FILE) {
            continue;
        }
        match element_key(relative) {
            Some(key) => {
                let folder = file.path.parent().unwrap_or(root);
                elements.push((
                    relative.parent().unwrap_or(relative).to_path_buf(),
                    check_element(sources, folder),
                ));
                folders.insert(key);
            }
            None => misplaced.push(relative.to_path_buf()),
        }
    }
    let mut warnings = Vec::new();
    let entries: Vec<IndexEntry> = scan(sources, root, &folders, &mut warnings)
        .into_values()
        .collect();
    let index = index_state(sources, root, &entries);
    Ok(LayerCheck {
        root: root.to_path_buf(),
        elements,
        misplaced,
        entries,
        index,
        warnings,
    })
}

fn index_state(sources: &dyn Fuentes, root: &Path, entries: &[IndexEntry]) -> IndexState {
    let path = root.join(INDEX_FILE);
    if !sources.existe(&path) {
        return IndexState::Missing;
    }
    match read_index(sources, &path) {
        Ok(indexed) if indexed.values().eq(entries.iter()) => IndexState::Current,
        _ => IndexState::Stale,
    }
}
