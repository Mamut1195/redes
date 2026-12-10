//! The layers of the library, their versions and their index (F25-03, D130, D140, D142;
//! docs/28 §6).
//!
//! A layer is a folder of elements `<family>/<name>/<MAJOR.MINOR>/`: the official one ships with
//! Redes, the company's is shared and the user's lives in their profile. The core never looks for
//! them: whoever calls gives their folders in [`LibraryRoots`] (F15-08), and a layer turned off is
//! simply left out. A reference without a layer is found in the closest layer that has it (user →
//! company → official) and the farther ones it hides are named (`W_ELEMENTO_SOMBREADO`).
//!
//! Each layer may keep an `indice.json` so finding an element opens no manifest until it is used
//! ([`index`]); writing a layer is copying a validated element into it ([`import`]).

mod import;
mod index;

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};

use crate::sources::Fuentes;

pub use import::{Imported, import_element};
pub use index::{
    INDEX_FILE, INDEX_SCHEMA, IndexEntry, IndexState, LayerCheck, LayerIndex, check_layer,
    write_index,
};

pub const SHADOWED_WARNING: &str = "W_ELEMENTO_SOMBREADO";
pub const STALE_INDEX_WARNING: &str = "W_BIB_INDICE_DESACTUALIZADO";
pub const UNREADABLE_ELEMENT_WARNING: &str = "W_BIB_ELEMENTO_ILEGIBLE";

/// The warnings of the layers, as `redes esquema` publishes them.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[
    (
        SHADOWED_WARNING,
        "biblioteca: la misma referencia está en más de una capa encendida; gana la más cercana (usuario → empresa → oficial) y el aviso nombra las capas que tapa (D130)",
        0,
    ),
    (
        STALE_INDEX_WARNING,
        "biblioteca: el indice.json de una capa no cuadra con sus carpetas (falta, sobra o cambió la huella de un manifiesto) o no se puede leer; Redes recorre la capa, más lento e igual de correcto. Rehágalo con `biblioteca validar --capa <raíz> --indexar`",
        0,
    ),
    (
        UNREADABLE_ELEMENT_WARNING,
        "biblioteca: el elemento.json de un elemento de la capa no se puede leer al recorrerla; se deja fuera (`biblioteca validar --capa` dice por qué)",
        0,
    ),
];

/// Variable that names the user's layer instead of the default one (D142).
pub const USER_LIBRARY_ENV: &str = "REDES_BIBLIOTECA_USUARIO";
/// Variable that names the official layer instead of the one beside the program: the repo keeps it
/// in `biblioteca-oficial/`, where no program sits (decision of F25-03).
pub const OFFICIAL_LIBRARY_ENV: &str = "REDES_BIBLIOTECA_OFICIAL";
/// The official layer beside `redes.exe` in the package (D23).
pub const OFFICIAL_PACKAGE_DIR: &str = "biblioteca";
/// The company's elements inside the shared library of F20-13 (its baked pieces stay beside).
pub const COMPANY_ELEMENTS_DIR: &str = "elementos";

/// The three layers, closest first: in a conflict the closest wins (D130).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Layer {
    User,
    Company,
    Official,
}

impl Layer {
    pub const BY_CLOSENESS: [Layer; 3] = [Layer::User, Layer::Company, Layer::Official];

    /// The layer's name in references and in the CLI.
    pub fn name(self) -> &'static str {
        match self {
            Layer::User => "usuario",
            Layer::Company => "empresa",
            Layer::Official => "oficial",
        }
    }

    pub fn from_name(name: &str) -> Option<Layer> {
        Layer::BY_CLOSENESS.into_iter().find(|l| l.name() == name)
    }
}

/// The folders of the layers that take part; `None` is a layer without a folder or turned off.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct LibraryRoots {
    pub official: Option<PathBuf>,
    pub company: Option<PathBuf>,
    pub user: Option<PathBuf>,
}

impl LibraryRoots {
    pub fn root(&self, layer: Layer) -> Option<&Path> {
        match layer {
            Layer::User => self.user.as_deref(),
            Layer::Company => self.company.as_deref(),
            Layer::Official => self.official.as_deref(),
        }
    }

    /// The official layer turned off (`--sin-oficial` or the app's preference, never the
    /// project: D142).
    pub fn without_official(self) -> LibraryRoots {
        LibraryRoots {
            official: None,
            ..self
        }
    }

    /// The layers that take part, closest first.
    pub fn enabled(&self) -> Vec<(Layer, &Path)> {
        Layer::BY_CLOSENESS
            .into_iter()
            .filter_map(|layer| Some((layer, self.root(layer)?)))
            .collect()
    }
}

fn named(value: Option<OsString>) -> Option<PathBuf> {
    value.filter(|v| !v.is_empty()).map(PathBuf::from)
}

/// The user's layer: what [`USER_LIBRARY_ENV`] names, else `%APPDATA%\Redes\biblioteca` (D142).
/// The caller reads both variables (F15-08).
pub fn user_library_root(
    named_root: Option<OsString>,
    appdata: Option<OsString>,
) -> Option<PathBuf> {
    named(named_root).or_else(|| Some(named(appdata)?.join("Redes").join("biblioteca")))
}

/// The company's layer: the `elementos/` of the shared library `REDES_BIBLIOTECA` names (F20-13).
pub fn company_library_root(shared_root: Option<OsString>) -> Option<PathBuf> {
    Some(named(shared_root)?.join(COMPANY_ELEMENTS_DIR))
}

/// The official layer: what [`OFFICIAL_LIBRARY_ENV`] names, else `biblioteca/` beside the program.
pub fn official_library_root(
    named_root: Option<OsString>,
    program_dir: Option<&Path>,
) -> Option<PathBuf> {
    named(named_root).or_else(|| Some(program_dir?.join(OFFICIAL_PACKAGE_DIR)))
}

/// `MAJOR.MINOR` (D140): numbers without leading zeros, compared as numbers (`1.10` > `1.9`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u32,
    pub minor: u32,
}

impl Version {
    pub fn parse(text: &str) -> Option<Version> {
        let (major, minor) = text.split_once('.')?;
        Some(Version {
            major: version_number(major)?,
            minor: version_number(minor)?,
        })
    }
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}", self.major, self.minor)
    }
}

fn version_number(text: &str) -> Option<u32> {
    let digits = !text.is_empty() && text.bytes().all(|b| b.is_ascii_digit());
    let leading_zero = text.len() > 1 && text.starts_with('0');
    if !digits || leading_zero {
        return None;
    }
    text.parse().ok()
}

/// The version a reference asks for: exact (`@1.0`, the plan and the project) or the highest minor
/// of a major (`@1`, only a component inside a manifest; docs/28 §6.2).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VersionRequest {
    Exact(Version),
    Major(u32),
}

impl fmt::Display for VersionRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            VersionRequest::Exact(v) => write!(f, "{v}"),
            VersionRequest::Major(major) => write!(f, "{major}"),
        }
    }
}

/// `[<layer>/]<family>/<name>@<version>`: with a layer it is looked for only there.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ElementRef {
    pub layer: Option<Layer>,
    pub id: String,
    pub version: VersionRequest,
}

impl ElementRef {
    /// `None` when `text` is not a reference (its errors with the field are F25-04's).
    pub fn parse(text: &str) -> Option<ElementRef> {
        let (path, version) = text.split_once('@')?;
        let version = match Version::parse(version) {
            Some(exact) => VersionRequest::Exact(exact),
            None => VersionRequest::Major(version_number(version)?),
        };
        let parts: Vec<&str> = path.split('/').collect();
        let (layer, family, name) = match parts.as_slice() {
            [family, name] => (None, *family, *name),
            [layer, family, name] => (Some(Layer::from_name(layer)?), *family, *name),
            _ => return None,
        };
        let identity = crate::library_element::is_identity_part;
        if !identity(family) || !identity(name) {
            return None;
        }
        Some(ElementRef {
            layer,
            id: format!("{family}/{name}"),
            version,
        })
    }
}

impl fmt::Display for ElementRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if let Some(layer) = self.layer {
            write!(f, "{}/", layer.name())?;
        }
        write!(f, "{}@{}", self.id, self.version)
    }
}

/// Something about a layer that does not stop it from being used.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LayerWarning {
    pub code: &'static str,
    pub message: String,
}

/// The layers that take part, each with its index, closest first.
#[derive(Clone, Debug)]
pub struct Library {
    layers: Vec<LayerIndex>,
}

/// The element a reference found and where.
#[derive(Clone, Debug, PartialEq)]
pub struct Resolved {
    pub layer: Layer,
    pub entry: IndexEntry,
    pub folder: PathBuf,
    /// The farther layers that also have it and that it hides.
    pub shadows: Vec<Layer>,
}

/// What resolving a reference found, with what to warn about.
#[derive(Clone, Debug, Default)]
pub struct Resolution {
    pub found: Option<Resolved>,
    pub warnings: Vec<LayerWarning>,
}

impl Library {
    /// Indexes every layer `roots` gives. A layer whose folder does not exist yet is empty.
    pub fn load(
        sources: &dyn Fuentes,
        roots: &LibraryRoots,
    ) -> Result<Library, crate::error::RedesError> {
        let layers = roots
            .enabled()
            .into_iter()
            .map(|(layer, root)| LayerIndex::load(sources, layer, root))
            .collect::<Result<_, _>>()?;
        Ok(Library { layers })
    }

    pub fn layers(&self) -> &[LayerIndex] {
        &self.layers
    }

    /// What loading the layers warned about (an index that did not match, a manifest unread).
    pub fn warnings(&self) -> Vec<LayerWarning> {
        self.layers
            .iter()
            .flat_map(|l| l.warnings.iter().cloned())
            .collect()
    }

    /// The closest layer nearer than `layer` that has `id` at `version`, which hides it there.
    pub fn shadowed_by(&self, layer: Layer, id: &str, version: Version) -> Option<Layer> {
        self.layers
            .iter()
            .filter(|l| l.layer < layer)
            .find(|l| l.find(id, VersionRequest::Exact(version)).is_some())
            .map(|l| l.layer)
    }

    /// Finds `reference`: in its layer if it names one, else in the closest that has it. Its
    /// manifest is read to check it is the one the index says.
    pub fn resolve(&self, sources: &dyn Fuentes, reference: &ElementRef) -> Resolution {
        let candidates: Vec<(&LayerIndex, &IndexEntry)> = self
            .layers
            .iter()
            .filter(|l| reference.layer.is_none_or(|asked| asked == l.layer))
            .filter_map(|l| Some((l, l.find(&reference.id, reference.version)?)))
            .collect();
        let Some(((winner, entry), farther)) = candidates.split_first() else {
            return Resolution::default();
        };
        let shadows: Vec<Layer> = farther.iter().map(|(l, _)| l.layer).collect();
        let mut warnings = Vec::new();
        if !shadows.is_empty() {
            warnings.push(shadow_warning(reference, winner.layer, &shadows));
        }
        let mut entry = (*entry).clone();
        warnings.extend(winner.verify(sources, &mut entry));
        Resolution {
            found: Some(Resolved {
                layer: winner.layer,
                folder: winner.folder_of(&entry),
                entry,
                shadows,
            }),
            warnings,
        }
    }
}

fn shadow_warning(reference: &ElementRef, winner: Layer, shadows: &[Layer]) -> LayerWarning {
    let hidden: Vec<&str> = shadows.iter().map(|l| l.name()).collect();
    LayerWarning {
        code: SHADOWED_WARNING,
        message: format!(
            "«{reference}» está en {} y en {}: gana {} por ser la más cercana; el proyecto fija la capa que ganó",
            winner.name(),
            hidden.join(" y "),
            winner.name()
        ),
    }
}

#[cfg(test)]
mod tests;
