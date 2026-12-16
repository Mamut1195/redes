//! What a project keeps of the library elements its nodes use (F25-05, D130, D132; docs/28 §6.3,
//! §8): the element a plan node asks for, and the tree the import pinned for it with its layer, its
//! exact version, its fingerprint and the copy of its files beside the project.
//!
//! These are the project's own data, so `model` stores them and they live below it: the pinned
//! connections and support are here, so `validar` and the placement read them without opening a
//! library, and a project opens on another machine with no library at all.

use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;
use std::sync::Arc;

use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Where the copies of the pinned elements go, relative to the project's folder.
pub const PINNED_ELEMENTS_DIR: &str = "biblioteca/elementos";
/// Hex digits of the fingerprint that name an element's copy folder: short, so a path stays far
/// from Windows' 260 characters (docs/28 §16).
pub const COPY_FOLDER_DIGITS: usize = 16;

/// The element a node uses, as the plan asked for it and as the import pinned it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct NodeElement {
    /// The reference as the plan wrote it (`[capa/]familia/nombre@MAYOR.MENOR`).
    #[serde(rename = "pedida")]
    pub asked: String,
    /// The full reference with layer and exact version the import pinned: the key of
    /// `Project::elementos`. `None`: not found, and the node is drawn with its fallback piece.
    #[serde(
        rename = "referencia",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub pinned: Option<String>,
    #[serde(
        rename = "parametros",
        default,
        skip_serializing_if = "BTreeMap::is_empty"
    )]
    pub parameters: BTreeMap<String, Value>,
    /// Where the plan took the element from (the part of the source program).
    #[serde(rename = "fuente", default)]
    pub source: String,
    /// Why it was not pinned, when it was not.
    #[serde(rename = "motivo", default, skip_serializing_if = "Option::is_none")]
    pub missing: Option<String>,
}

/// A pinned element: what drawing, `validar` and the inspector read of it, and every element of
/// its resolved tree with the files the project copied.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinnedElement {
    #[serde(rename = "nombre")]
    pub name: String,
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
    #[serde(rename = "licencia")]
    pub licence: String,
    #[serde(rename = "autor")]
    pub author: String,
    /// The copied model, relative to the project's folder; `None` for an element without mesh.
    #[serde(rename = "modelo", default, skip_serializing_if = "Option::is_none")]
    pub model: Option<String>,
    #[serde(rename = "ficha")]
    pub sheet: PinnedSheet,
    #[serde(rename = "conexiones", default, skip_serializing_if = "Vec::is_empty")]
    pub connections: Vec<PinnedConnection>,
    /// The point that goes to the node's invert, in the element's frame.
    #[serde(rename = "apoyo", default, skip_serializing_if = "Option::is_none")]
    pub support: Option<[f64; 3]>,
    /// Every element of the resolved tree, the pinned one first, then in the manifests' order.
    #[serde(rename = "arbol")]
    pub tree: Vec<PinnedTreeElement>,
    #[serde(skip)]
    pub copies: ElementCopies,
}

impl PinnedElement {
    /// The fingerprint of the pinned element's own manifest.
    pub fn fingerprint(&self) -> &str {
        self.tree.first().map_or("", |e| e.fingerprint.as_str())
    }

    /// The copied model the views draw: none while one of its copies is damaged.
    pub fn drawn_model(&self) -> Option<&str> {
        self.model
            .as_deref()
            .filter(|_| self.copies.damaged.is_none())
    }
}

/// The element's sheet as the inspector and the bill say it.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct PinnedSheet {
    pub material: String,
    pub unidad_conteo: String,
    pub se_cuenta: bool,
    /// `<tipo>: <cita>`, or `None` when the sheet gives no source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub fuente: Option<String>,
    /// The rows of the element's own breakdown, when it passes `validar`: what the bill counts for
    /// each node that uses it, with their sources (F25-06, D-2 (a)). The levels below it are F25-07.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub despiece: Vec<PinnedRow>,
    /// Why the element is drawn and not counted: it brings no breakdown, or its breakdown does
    /// not pass `validar` (`W_DESPIECE_*`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sin_despiece: Option<String>,
}

/// Why a pinned element without breakdown rows is not counted.
pub const NO_BREAKDOWN: &str = "el elemento no trae despiece: se dibuja y no se cuenta";

/// A row of a pinned element's own breakdown, as its manifest declares it, with the names a bill
/// row has in a project library (`componente`, `cantidad`…).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinnedRow {
    #[serde(rename = "componente")]
    pub name: String,
    #[serde(rename = "descripcion", default)]
    pub description: String,
    /// `None`: no datum gives it, and the bill shows `—` with [`PinnedRow::reason`].
    #[serde(rename = "cantidad", default)]
    pub quantity: Option<f64>,
    #[serde(rename = "unidad")]
    pub unit: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dn_mm: Option<u32>,
    #[serde(rename = "clase", default, skip_serializing_if = "Option::is_none")]
    pub class: Option<String>,
    #[serde(rename = "fuente", default, skip_serializing_if = "Option::is_none")]
    pub source: Option<String>,
    #[serde(rename = "motivo", default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
    /// The density the row declares, with its source (D26, D51).
    #[serde(rename = "densidad", default, skip_serializing_if = "Option::is_none")]
    pub density: Option<PinnedDensity>,
}

/// A density a breakdown row declares: value, unit and source, as a `Dato` keeps them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinnedDensity {
    pub valor: f64,
    pub unidad: String,
    pub fuente: String,
}

/// A connection of a pinned element, in its frame (metres, Z up).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinnedConnection {
    #[serde(rename = "nombre")]
    pub name: String,
    pub pos: [f64; 3],
    #[serde(rename = "eje")]
    pub axis: [f64; 3],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dn_mm: Option<u32>,
    #[serde(rename = "union")]
    pub joint: String,
}

/// One element of a pinned tree, with its exact version, its fingerprint and its copied files.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinnedTreeElement {
    #[serde(rename = "referencia")]
    pub reference: String,
    #[serde(rename = "nivel")]
    pub level: u8,
    /// BLAKE3 of the bytes of its `elemento.json`, as read.
    #[serde(rename = "huella")]
    pub fingerprint: String,
    #[serde(rename = "archivos")]
    pub files: Vec<PinnedFile>,
}

/// A copied file, relative to the project's folder.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PinnedFile {
    #[serde(rename = "ruta")]
    pub path: String,
    pub bytes: u64,
    pub blake3: String,
}

/// The bytes of a pinned element's files until the project is saved, and the folder of the
/// project it was opened from, so a save elsewhere copies them along. Never saved itself.
#[derive(Clone, Debug, Default)]
pub struct ElementCopies {
    /// By [`PinnedFile::path`].
    pub pending: Arc<BTreeMap<String, Vec<u8>>>,
    pub opened_beside: Option<PathBuf>,
    /// Which copy beside the opened project is not the pinned one, and where: the element is then
    /// drawn with its node's fallback piece, not with those bytes (audit DAT-05).
    pub damaged: Option<String>,
}

/// The copies are not the pin: two pins of the same tree are equal wherever their bytes are.
impl PartialEq for ElementCopies {
    fn eq(&self, _: &ElementCopies) -> bool {
        true
    }
}

/// The fingerprints of every element of the pinned trees a session's undo and redo steps can put
/// back (F25-06, DAT-01): a save from that session keeps their copies, because undoing or redoing
/// makes the project cite them again and the tree put back may carry no bytes to write them anew.
/// Empty for a save without history, as the CLI's.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct UndoCopies(BTreeSet<String>);

impl UndoCopies {
    pub(crate) fn of<'a>(trees: impl Iterator<Item = &'a PinnedElement>) -> UndoCopies {
        UndoCopies(
            trees
                .flat_map(|t| &t.tree)
                .map(|e| e.fingerprint.clone())
                .collect(),
        )
    }

    pub fn fingerprints(&self) -> impl Iterator<Item = &str> {
        self.0.iter().map(String::as_str)
    }
}

/// The folder an element's copy goes to, relative to the project's folder.
pub fn copy_folder(fingerprint: &str) -> String {
    let short: String = fingerprint.chars().take(COPY_FOLDER_DIGITS).collect();
    format!("{PINNED_ELEMENTS_DIR}/{short}")
}
