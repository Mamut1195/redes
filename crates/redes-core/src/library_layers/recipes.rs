//! The Blender recipes a layer publishes (F25-12, D128; docs/28 §13): an element whose
//! `origen.fuente` is a recipe contract `fuente/X.receta.json` offers the recipe `X` to
//! `biblioteca hornear`. Only the official layer's are baked without asking (D138): the caller
//! picks the layer.

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};

use serde_json::Value;

use super::index::{LayerIndex, read_up_to};
use crate::library_element::{MANIFEST_FILE, MAX_MANIFEST_BYTES, SOURCE_FOLDER};
use crate::sources::Fuentes;

/// How a recipe contract is named (`build_elbow.receta.json`).
pub const RECIPE_CONTRACT_SUFFIX: &str = ".receta.json";

/// The recipe contracts the elements of `index` publish, by recipe name (`build_elbow`). Of each
/// element only its highest version counts. A manifest that cannot be read, or whose source is
/// not a contract right in its `fuente/`, publishes nothing.
pub fn layer_recipes(sources: &dyn Fuentes, index: &LayerIndex) -> BTreeMap<String, PathBuf> {
    // Entries come by identity and version: the last of each identity is its highest.
    let mut highest = BTreeMap::new();
    for entry in index.entries() {
        highest.insert(entry.id.as_str(), entry);
    }
    let mut recipes = BTreeMap::new();
    for entry in highest.into_values() {
        let folder = index.folder_of(entry);
        if let Some(source) = recipe_source(sources, &folder.join(MANIFEST_FILE)) {
            let name = recipe_name(&source);
            recipes.insert(name, folder.join(source));
        }
    }
    recipes
}

/// The `origen.fuente` of a manifest when it is `fuente/<X>.receta.json`.
fn recipe_source(sources: &dyn Fuentes, manifest: &Path) -> Option<PathBuf> {
    let bytes = read_up_to(sources, manifest, MAX_MANIFEST_BYTES).ok()?;
    let text = String::from_utf8(bytes).ok()?;
    let raw: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).ok()?;
    let source = raw.get("origen")?.get("fuente")?.as_str()?;
    is_recipe_contract(source).then(|| PathBuf::from(source))
}

/// `fuente/<X>.receta.json`, nothing more: no other folder, no way out of the element.
fn is_recipe_contract(source: &str) -> bool {
    let parts: Vec<Component> = Path::new(source).components().collect();
    let [Component::Normal(folder), Component::Normal(file)] = parts.as_slice() else {
        return false;
    };
    folder.to_str() == Some(SOURCE_FOLDER)
        && file.to_str().is_some_and(|f| {
            f.strip_suffix(RECIPE_CONTRACT_SUFFIX)
                .is_some_and(|stem| !stem.is_empty() && !stem.contains(['\\', ':']))
        })
}

fn recipe_name(source: &Path) -> String {
    let file = source
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    file.trim_end_matches(RECIPE_CONTRACT_SUFFIX).to_string()
}
