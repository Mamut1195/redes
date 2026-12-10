//! The official layer of the library is the 36 Blender recipes (F25-12, D128, D134, D141;
//! docs/28 §13): one element per recipe in `biblioteca-oficial/`, of level 0 or 1, CC-BY-4.0, with
//! the recipe as its source and a versioned pilot as its sample model.
//!
//! The element's source is a copy of `tools/blender` byte for byte, so a recipe baked from the
//! official layer gets the key it gets from `tools/blender`: the chain demo draws and counts the
//! same pieces. A recipe that changed without publishing a new version of its element fails here
//! (a published version is never touched: publish `1.1` with the new copy, D140).

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use redes_core::bake::LoadedRecipe;
use redes_core::library_element::check_element;
use redes_core::library_layers::{IndexState, Layer, LayerIndex, check_layer, layer_recipes};
use redes_core::sources::FuentesDisco;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn official() -> PathBuf {
    repo().join("biblioteca-oficial")
}

fn files_under(dir: &Path) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files_under(&path));
        } else {
            out.push(path);
        }
    }
    out.sort();
    out
}

/// The recipes of `tools/blender`, by name.
fn tool_recipes() -> BTreeMap<String, PathBuf> {
    std::fs::read_dir(repo().join("tools/blender"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter_map(|p| {
            let name = p.file_name()?.to_str()?.strip_suffix(".receta.json")?;
            Some((name.to_string(), p.clone()))
        })
        .collect()
}

fn official_recipes() -> BTreeMap<String, PathBuf> {
    let index = LayerIndex::load(&FuentesDisco, Layer::Official, &official()).unwrap();
    layer_recipes(&FuentesDisco, &index)
}

#[test]
fn every_recipe_is_one_official_element_baked_from_the_same_bytes() {
    let tools = tool_recipes();
    let published = official_recipes();
    assert_eq!(tools.len(), 36, "{:?}", tools.keys());
    assert_eq!(
        published.keys().collect::<Vec<_>>(),
        tools.keys().collect::<Vec<_>>()
    );
    for (name, contract) in &published {
        let from_layer = LoadedRecipe::load(contract).unwrap();
        let from_tools = LoadedRecipe::load(&tools[name]).unwrap();
        assert_eq!(
            from_layer.run_files(),
            from_tools.run_files(),
            "{name}: the official copy is not tools/blender's; publish a new version"
        );
        let source = contract.parent().unwrap();
        let copied: BTreeSet<String> = files_under(source)
            .iter()
            .map(|f| f.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let run: BTreeSet<String> = from_layer.run_files().into_iter().map(|(n, _)| n).collect();
        assert_eq!(copied, run, "{name}: fuente/ holds only what the bake runs");
    }
}

/// Every versioned pilot `.glb` with the recipe its breakdown says baked it.
fn pilots() -> Vec<(String, Vec<u8>)> {
    files_under(&repo().join("tools/blender/piloto"))
        .into_iter()
        .filter(|p| p.to_string_lossy().ends_with(".despiece.json"))
        .map(|breakdown| {
            let text = std::fs::read_to_string(&breakdown).unwrap();
            let doc: serde_json::Value = serde_json::from_str(&text).unwrap();
            let glb = breakdown.with_extension("").with_extension("glb");
            (
                doc["receta"].as_str().unwrap().to_string(),
                std::fs::read(glb).unwrap(),
            )
        })
        .collect()
}

#[test]
fn each_official_element_is_a_level_0_or_1_cc_by_piece_drawn_by_its_recipes_pilot() {
    let pilots = pilots();
    let tools = tool_recipes();
    for (name, contract) in official_recipes() {
        let folder = contract.parent().unwrap().parent().unwrap();
        let check = check_element(&FuentesDisco, folder);
        assert!(check.errors.is_empty(), "{name}: {:?}", check.errors);
        assert!(check.warnings.is_empty(), "{name}: {:?}", check.warnings);
        let manifest = check.manifest.unwrap();
        assert!(manifest.level <= 1, "{name}: level {}", manifest.level);
        assert_eq!(manifest.licence, "CC-BY-4.0", "{name}");
        let recipe = LoadedRecipe::load(&tools[&name]).unwrap().recipe;
        assert_eq!(
            manifest.redes_family.as_deref(),
            Some(recipe.family.as_str()),
            "{name}"
        );
        let model = std::fs::read(folder.join(manifest.model.unwrap())).unwrap();
        assert!(
            pilots.iter().any(|(r, glb)| *r == name && *glb == model),
            "{name}: modelo.glb is not a versioned pilot of this recipe"
        );
    }
}

#[test]
fn the_official_layer_has_its_index_up_to_date_and_nothing_out_of_place() {
    let check = check_layer(&FuentesDisco, &official()).unwrap();
    assert_eq!(check.elements.len(), 36);
    assert!(check.misplaced.is_empty(), "{:?}", check.misplaced);
    assert!(check.warnings.is_empty(), "{:?}", check.warnings);
    assert_eq!(
        check.index,
        IndexState::Current,
        "rewrite it with `redes biblioteca validar --capa biblioteca-oficial --indexar`"
    );
}
