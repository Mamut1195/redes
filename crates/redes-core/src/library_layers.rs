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
//! ([`index`]); writing a layer is copying a validated element into it ([`import`]). An element
//! made by a Blender recipe publishes it ([`recipes`]): `biblioteca hornear` takes the official
//! layer's (F25-12).

mod import;
mod index;
mod recipes;

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use crate::sources::Fuentes;

pub use crate::library_ref::{ElementRef, Layer, Version, VersionRequest};

pub use import::{Imported, import_element};
pub(crate) use index::read_up_to;
pub use index::{
    INDEX_FILE, INDEX_SCHEMA, IndexEntry, IndexState, IndexedFingerprints, LayerCheck, LayerIndex,
    check_layer, write_index,
};
pub use recipes::{RECIPE_CONTRACT_SUFFIX, layer_recipes};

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

/// What the caller read from its environment to find the layers: the variables of each layer,
/// `%APPDATA%`, the program's folder and whether the official layer is turned off (D142).
#[derive(Clone, Debug, Default)]
pub struct RootsFromEnvironment {
    /// [`USER_LIBRARY_ENV`].
    pub user: Option<OsString>,
    pub appdata: Option<OsString>,
    /// `REDES_BIBLIOTECA`, the shared library whose `elementos/` is the company's layer.
    pub shared: Option<OsString>,
    /// [`OFFICIAL_LIBRARY_ENV`].
    pub official: Option<OsString>,
    pub program_dir: Option<PathBuf>,
    /// `--sin-oficial` or the app's preference, never the project.
    pub without_official: bool,
}

/// The layers' folders from what the caller read, the same for the CLI and the app; the core reads
/// no environment (F15-08).
pub fn library_roots(env: RootsFromEnvironment) -> LibraryRoots {
    let roots = LibraryRoots {
        official: official_library_root(env.official, env.program_dir.as_deref()),
        company: company_library_root(env.shared),
        user: user_library_root(env.user, env.appdata),
    };
    if env.without_official {
        roots.without_official()
    } else {
        roots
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
