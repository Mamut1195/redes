//! The manifest of a project's library (`biblioteca.json`) changed by the commands that publish
//! pieces in it (D147, audit ARQ-03): importing a `.glb`, recording the pieces a bake left in the
//! cache and pruning the stale pieces of a recipe. Each one re-reads, changes and writes the
//! manifest under its lock and atomically ([`Biblioteca::update_under_lock_in`]), so two commands
//! at once keep each other's pieces; the CLI only dispatches.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use crate::bake::{LoadedRecipe, ParamSet, baked_entry, cached_breakdown, cached_glb};
use crate::biblioteca::{self, Biblioteca, Component, Entrada, Normalizacion};
use crate::error::RedesError;
use crate::model::Project;
use crate::redes_err;
use crate::storage::Storage;

/// The manifest of the library in `folder`.
pub const MANIFEST: &str = "biblioteca.json";

/// A `.glb` to import into a project's library and what its entry says.
#[derive(Clone, Debug, Default)]
pub struct PieceRequest {
    /// The piece's id (already a slug): its file is `biblioteca/<id>.glb`.
    pub id: String,
    pub family: String,
    pub subtype: Option<String>,
    pub dn_mm: Option<u32>,
    pub scale: f64,
    pub licence: Option<String>,
    pub author: Option<String>,
    /// The breakdown the user gave beside the `.glb`, if any.
    pub breakdown: Vec<Component>,
    /// Why there is none, if there is none.
    pub no_breakdown: Option<String>,
}

/// What an import wrote.
#[derive(Clone, Debug)]
pub struct ImportedPiece {
    pub entry: Entrada,
    /// The normalised `.glb`, beside the manifest.
    pub file: PathBuf,
    pub manifest: PathBuf,
    /// What normalising changed (the centre and base it had before).
    pub normalised: Normalizacion,
}

fn round(v: f64, digits: i32) -> f64 {
    let f = 10f64.powi(digits);
    (v * f).round() / f
}

/// Imports `glb` into the library in `folder`: normalised (centred, on `z = 0`, scaled), written
/// atomically as `biblioteca/<id>.glb`, and its entry added to the manifest under its lock (or put
/// in place of the one with its id).
pub fn import_piece(
    storage: &dyn Storage,
    folder: &Path,
    glb: &[u8],
    piece: PieceRequest,
) -> Result<ImportedPiece, RedesError> {
    let color = biblioteca::color_sugerido(&piece.family);
    let (normalised_glb, info) = biblioteca::normalizar_glb(glb, piece.scale, color)
        .map_err(|e| redes_err!(GlbInvalid, "{e}"))?;
    let dims = info.bbox.dimensiones();
    let measured = biblioteca::cantidades_glb(&normalised_glb).ok();
    // From the source: the normalised `.glb` is one mesh and keeps neither extras nor empties.
    let extras = biblioteca::leer_glb(glb)
        .map(|m| m.extras)
        .unwrap_or_default();
    let anclas =
        biblioteca::anclas_normalizadas(biblioteca::anclas_de_glb(glb).unwrap_or_default(), &info);
    let relative = format!("biblioteca/{}.glb", piece.id);
    let entry = Entrada {
        id: piece.id,
        familia: piece.family,
        subtipo: piece.subtype,
        dn_mm: piece.dn_mm,
        archivo: relative.clone(),
        escala: info.escala,
        triangulos: info.triangulos,
        dimensiones_m: [round(dims[0], 3), round(dims[1], 3), round(dims[2], 3)],
        bytes: normalised_glb.len(),
        volumen_m3: measured.as_ref().map(|c| round(c.volumen_m3.abs(), 4)),
        area_m2: measured.as_ref().map(|c| round(c.area_m2, 3)),
        cerrada: measured.as_ref().map(|c| c.cerrada()),
        extras,
        anclas,
        despiece: piece.breakdown,
        sin_despiece: piece.no_breakdown,
        licencia: piece.licence,
        autor: piece.author,
    };
    let file = folder.join(&relative);
    storage
        .write(&file, &normalised_glb)
        .map_err(|e| RedesError::io_at(&file, &e))?;
    let manifest = folder.join(MANIFEST);
    let added = entry.clone();
    Biblioteca::update_under_lock_in(storage, &manifest, |m| m.insertar(added))?;
    Ok(ImportedPiece {
        entry,
        file,
        manifest,
        normalised: info,
    })
}

/// Adds the pieces a bake left in the cache of `folder` for these parameter sets to its manifest,
/// under its lock: each entry is measured first, then merged into the manifest as it is on disk.
/// It never removes a piece (see [`prune_stale_pieces`]). For a project's library and the shared
/// one alike.
pub fn record_baked_pieces(
    storage: &dyn Storage,
    folder: &Path,
    recipe: &LoadedRecipe,
    sets: &BTreeMap<String, ParamSet>,
) -> Result<(), RedesError> {
    let read = |path: PathBuf| {
        storage
            .read(&path)
            .map_err(|e| RedesError::io_at(&path, &e))
    };
    let mut entries = Vec::with_capacity(sets.len());
    for (key, set) in sets {
        let glb = read(cached_glb(folder, key))?;
        let breakdown = read(cached_breakdown(folder, key))?;
        entries.push(baked_entry(recipe, key, set, &glb, &breakdown)?);
    }
    Biblioteca::update_under_lock_in(storage, &folder.join(MANIFEST), |manifest| {
        for entry in entries {
            manifest.insertar(entry);
        }
    })
}

/// Removes from the manifest of `folder`, under its lock, the pieces of `recipe` that `saved`, the
/// project as it is now on disk, does not draw. Called only after the `.redes` was saved (or had
/// nothing to save): a piece the `.redes` on disk cites is never removed. Answers how many went.
pub fn prune_stale_pieces(
    storage: &dyn Storage,
    folder: &Path,
    recipe: &LoadedRecipe,
    saved: &Project,
) -> Result<usize, RedesError> {
    let stale_prefix = format!("{}-", recipe.id_prefix());
    let in_use: BTreeSet<&str> = saved
        .nodes
        .iter()
        .filter_map(|n| n.modelo.as_deref())
        .chain(saved.links.iter().filter_map(|l| l.modelo.as_deref()))
        .collect();
    let mut removed = 0;
    Biblioteca::update_under_lock_in(storage, &folder.join(MANIFEST), |manifest| {
        let before = manifest.piezas.len();
        manifest
            .piezas
            .retain(|e| !e.id.starts_with(&stale_prefix) || in_use.contains(e.id.as_str()));
        removed = before - manifest.piezas.len();
    })?;
    Ok(removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::gltf::{Vertice, glb_desde_vertices};
    use crate::storage::MemoryStorage;

    /// A closed box `w` m wide.
    fn box_glb(w: f32) -> Vec<u8> {
        let v = [
            [-w, 0.0, -w],
            [w, 0.0, -w],
            [w, 0.0, w],
            [-w, 0.0, w],
            [-w, 2.0, -w],
            [w, 2.0, -w],
            [w, 2.0, w],
            [-w, 2.0, w],
        ];
        let faces = [
            [0, 1, 2],
            [0, 2, 3],
            [4, 6, 5],
            [4, 7, 6],
            [0, 4, 5],
            [0, 5, 1],
            [1, 5, 6],
            [1, 6, 2],
            [2, 6, 7],
            [2, 7, 3],
            [3, 7, 4],
            [3, 4, 0],
        ];
        let verts = faces
            .iter()
            .flatten()
            .map(|i| Vertice {
                pos: v[*i],
                normal: [0.0, 0.0, 1.0],
                color: [0.6, 0.6, 0.6],
            })
            .collect();
        glb_desde_vertices(&BTreeMap::from([("modelo".to_string(), verts)])).unwrap()
    }

    fn piece(id: &str) -> PieceRequest {
        PieceRequest {
            id: id.to_string(),
            family: "saneamiento.pozo".to_string(),
            subtype: Some("inspeccion".to_string()),
            scale: 1.0,
            ..PieceRequest::default()
        }
    }

    fn ids(storage: &MemoryStorage, folder: &Path) -> Vec<String> {
        Biblioteca::cargar_de(storage, &folder.join(MANIFEST))
            .unwrap()
            .piezas
            .into_iter()
            .map(|e| e.id)
            .collect()
    }

    #[test]
    fn two_imports_keep_both_pieces_and_write_each_glb() {
        let storage = MemoryStorage::new();
        let folder = Path::new("proyecto");
        let first = import_piece(&storage, folder, &box_glb(0.5), piece("a")).unwrap();
        import_piece(&storage, folder, &box_glb(1.0), piece("b")).unwrap();
        assert_eq!(ids(&storage, folder), ["a", "b"]);
        assert_eq!(first.file, folder.join("biblioteca/a.glb"));
        for id in ["a", "b"] {
            let glb = storage
                .read(&folder.join(format!("biblioteca/{id}.glb")))
                .unwrap();
            assert!(biblioteca::leer_glb(&glb).is_ok(), "{id}");
        }
        assert_eq!(first.entry.dimensiones_m, [1.0, 2.0, 1.0], "glTF is Y-up");
    }

    #[test]
    fn a_glb_that_is_not_one_is_refused_and_writes_nothing() {
        let storage = MemoryStorage::new();
        let folder = Path::new("proyecto");
        let e = import_piece(&storage, folder, b"no es glb", piece("a")).unwrap_err();
        assert_eq!(e.code(), crate::error::ErrorCode::GlbInvalid);
        assert!(storage.read(&folder.join("biblioteca/a.glb")).is_err());
        assert!(storage.read(&folder.join(MANIFEST)).is_err());
    }

    fn manhole_recipe() -> LoadedRecipe {
        LoadedRecipe::load(
            &Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../tools/blender/build_manhole.receta.json"),
        )
        .unwrap()
    }

    /// The prune removes the recipe's pieces the saved project does not draw, and keeps the one
    /// it cites and every piece of another recipe.
    #[test]
    fn the_prune_keeps_what_the_saved_project_cites_and_other_recipes() {
        let recipe = manhole_recipe();
        let prefix = recipe.id_prefix();
        let storage = MemoryStorage::new();
        let folder = Path::new("proyecto");
        let cited = format!("{prefix}-cited");
        let stale = format!("{prefix}-stale");
        for id in [cited.as_str(), stale.as_str(), "agua.valvula-otra"] {
            import_piece(&storage, folder, &box_glb(0.5), piece(id)).unwrap();
        }
        let mut saved = crate::demo::project().unwrap();
        saved.nodes[0].modelo = Some(cited.clone());
        let removed = prune_stale_pieces(&storage, folder, &recipe, &saved).unwrap();
        assert_eq!(removed, 1);
        assert_eq!(ids(&storage, folder), ["agua.valvula-otra", cited.as_str()]);
    }
}
