//! Every `.glb` versioned under `tools/blender/piloto/` is named after the key the current
//! recipes give to some parameter file next to it (F17-10). The key is recomputed without
//! Blender: a recipe, its script, a shared module or the driver that changed leaves an orphan
//! `.glb` here, and the package would ship a piece no recipe bakes any more.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use redes_core::bake::{LoadedRecipe, ParamSet};
use redes_core::catalogue::{self, AssignedCatalogue, Assignment, Network};
use redes_core::shared_library;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn files_with(dir: &Path, suffix: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            out.extend(files_with(&path, suffix));
        } else if path.to_string_lossy().ends_with(suffix) {
            out.push(path);
        }
    }
    out.sort();
    out
}

fn recipes() -> Vec<LoadedRecipe> {
    files_with(&repo().join("tools/blender"), ".receta.json")
        .into_iter()
        .filter(|p| p.parent() == Some(&repo().join("tools/blender")))
        .map(|p| LoadedRecipe::load(&p).unwrap_or_else(|e| panic!("{}: {e}", p.display())))
        .collect()
}

/// Keys every recipe gives to every parameter file of a folder that it accepts.
fn keys_in(dir: &Path, recipes: &[LoadedRecipe]) -> BTreeSet<String> {
    let mut keys = BTreeSet::new();
    for params in std::fs::read_dir(dir).unwrap().map(|e| e.unwrap().path()) {
        if params.extension().and_then(|e| e.to_str()) != Some("json") {
            continue;
        }
        let text = std::fs::read_to_string(&params).unwrap();
        if let Some(catalogue) = shared_pilot_catalogue(&text) {
            for r in recipes {
                for set in shared_library::catalogue_sets(r, &catalogue) {
                    keys.extend(set.params.ok().map(|s| r.key(&s)));
                }
            }
            continue;
        }
        let Ok(given) = serde_json::from_str::<ParamSet>(&text) else {
            continue;
        };
        for r in recipes {
            if let Ok(set) = r.recipe.params_from_given(&given) {
                keys.insert(r.key(&set));
            }
        }
    }
    keys
}

/// A pilot of the shared library (F20-13) names a catalogue of the repo instead of its data: its
/// pieces are the catalogue's rows, resolved like a project's.
fn shared_pilot_catalogue(text: &str) -> Option<AssignedCatalogue> {
    #[derive(serde::Deserialize)]
    struct SharedPilot {
        catalogo: String,
        red: String,
    }
    let pilot: SharedPilot = serde_json::from_str(text).ok()?;
    let catalogue_text = std::fs::read_to_string(repo().join(&pilot.catalogo)).unwrap();
    Some(AssignedCatalogue {
        red: Network::parse(&pilot.red).unwrap(),
        asignacion: Assignment::Red,
        archivo: pilot.catalogo,
        catalogo: catalogue::parse_catalogue(&catalogue_text).unwrap(),
    })
}

#[test]
fn every_versioned_piece_matches_the_key_of_its_recipe() {
    let recipes = recipes();
    assert!(recipes.len() >= 22, "{} recipes", recipes.len());
    let pieces = files_with(&repo().join("tools/blender/piloto"), ".glb");
    assert!(!pieces.is_empty());
    let mut orphans = Vec::new();
    for glb in &pieces {
        let key = glb.file_stem().unwrap().to_string_lossy().to_string();
        if !keys_in(glb.parent().unwrap(), &recipes).contains(&key) {
            orphans.push(
                glb.strip_prefix(repo())
                    .unwrap_or(glb)
                    .display()
                    .to_string(),
            );
        }
    }
    // Each versioned piece carries the breakdown its recipe wrote (D24); the package ships both.
    let without_breakdown: Vec<_> = pieces
        .iter()
        .filter(|glb| {
            !glb.with_extension("")
                .with_extension("despiece.json")
                .is_file()
        })
        .collect();
    assert!(
        without_breakdown.is_empty(),
        "versioned pieces without their .despiece.json: {without_breakdown:?}"
    );
    assert!(
        orphans.is_empty(),
        "no recipe bakes these versioned pieces any more (rebake the pilot and delete the old \
         .glb): {orphans:?}"
    );
}
