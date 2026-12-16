//! The presentation command inside the channel (F15-14e, docs/25 §2.3): the pieces baked from a
//! recipe. It changes what is drawn, never the design: no vertex of a link moves (D46 P1), the
//! pipe is drawn entering the piece's port by the view alone. A piece picked by hand is a library
//! element pinned with `asignar_elemento` (F25-06, D136).

use std::path::Path;

use super::Efecto;
use crate::bake::{LoadedRecipe, ParamSet};
use crate::base::Comando;
use crate::error::RedesError;
use crate::model::Project;
use crate::redes_err;
use crate::sources::Fuentes;

/// Whether `comando` changes the presentation of the project.
pub(super) fn is_presentation(comando: &Comando) -> bool {
    matches!(comando, Comando::AsignarPiezasHorneadas { .. })
}

/// Applies a presentation command and journals it once; a refusal leaves `p` as it was, because
/// everything is checked before the first object changes.
pub(super) fn apply(
    p: &mut Project,
    comando: Comando,
    fuentes: &dyn Fuentes,
) -> Result<Efecto, RedesError> {
    match comando {
        Comando::AsignarPiezasHorneadas { receta, biblioteca } => {
            // The project records the library it names; one it would refuse to open with is never
            // recorded (audit SEG-02).
            crate::storage::confined("biblioteca", &biblioteca)?;
            let loaded = LoadedRecipe::load_with(Path::new(&receta), &|path| fuentes.leer(path))?;
            let baked = point_at_baked_pieces(p, &loaded);
            p.biblioteca = Some(biblioteca.clone());
            p.commit(Comando::AsignarPiezasHorneadas { receta, biblioteca });
            Ok(Efecto {
                aplicados: Some(baked),
                ..Efecto::default()
            })
        }
        other => Err(redes_err!(
            Internal,
            "el comando `{}` no es de presentación",
            other.op()
        )),
    }
}

/// Points every object the recipe draws at the piece its parameters bake to (D16). An object
/// that lacks data keeps its model, unless that model is a stale piece of this recipe: it would
/// show a shape the data no longer supports. Returns how many objects have a baked piece.
fn point_at_baked_pieces(p: &mut Project, loaded: &LoadedRecipe) -> usize {
    let piece_for = |params, current: &Option<String>| baked_piece(loaded, params, current);
    let nodes: Vec<(usize, bool, Option<String>)> = p
        .nodes
        .iter()
        .enumerate()
        .filter(|(_, n)| loaded.recipe.applies_to(n))
        .map(|(i, n)| {
            let params = loaded.recipe.params_for_node(p, n);
            (i, params.is_ok(), piece_for(params, &n.modelo))
        })
        .collect();
    let links: Vec<(usize, bool, Option<String>)> = p
        .links
        .iter()
        .enumerate()
        .filter(|(_, l)| loaded.recipe.applies_to_link(l))
        .map(|(i, l)| {
            let params = loaded.recipe.params_for_link(p, l);
            (i, params.is_ok(), piece_for(params, &l.modelo))
        })
        .collect();
    let baked = nodes.iter().chain(&links).filter(|(_, ok, _)| *ok).count();
    for (i, _, modelo) in nodes {
        p.nodes[i].modelo = modelo;
    }
    for (i, _, modelo) in links {
        p.links[i].modelo = modelo;
    }
    baked
}

/// The piece an object draws after baking: the one its parameters bake to, else its model,
/// unless that is a stale piece of this recipe.
fn baked_piece(
    loaded: &LoadedRecipe,
    params: Result<ParamSet, Vec<String>>,
    current: &Option<String>,
) -> Option<String> {
    let stale_prefix = format!("{}-", loaded.id_prefix());
    match params {
        Ok(set) => Some(loaded.piece_id(&loaded.key(&set))),
        Err(_)
            if current
                .as_deref()
                .is_some_and(|m| m.starts_with(&stale_prefix)) =>
        {
            None
        }
        Err(_) => current.clone(),
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::families::Value;
    use crate::session::{Sesion, aplicar_con};
    use crate::sources::FuentesDisco;
    use crate::undo::History;

    const LIBRARY: &str = "biblioteca.json";

    /// The manhole recipe's contract, read from the disk as the CLI reads it.
    fn contract() -> std::path::PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender/build_manhole.receta.json")
    }

    fn bake() -> Comando {
        Comando::AsignarPiezasHorneadas {
            receta: contract().to_string_lossy().into_owned(),
            biblioteca: LIBRARY.into(),
        }
    }

    #[test]
    fn baked_pieces_go_to_the_objects_the_recipe_draws_and_stale_ones_leave() {
        let contract = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/blender/build_manhole.receta.json");
        let loaded = LoadedRecipe::load(&contract).unwrap();
        let mut p = crate::demo::project().unwrap();
        let drawn: Vec<String> = p
            .nodes
            .iter()
            .filter(|n| loaded.recipe.applies_to(n))
            .map(|n| n.code.clone())
            .collect();
        assert!(drawn.len() >= 3, "{drawn:?}");
        {
            let n = p.node_by_code_mut(&drawn[0]).unwrap();
            n.attrs.insert("diametro_interior".into(), Value::Num(1.2));
            n.attrs.insert("espesor_pared".into(), Value::Num(0.15));
            n.attrs
                .insert("material".into(), Value::Text("hormigon".into()));
            n.sin_dato.clear();
        }
        let stale = format!("{}-000000000000", loaded.id_prefix());
        p.node_by_code_mut(&drawn[1]).unwrap().modelo = Some(stale);
        p.node_by_code_mut(&drawn[2]).unwrap().modelo = Some("pozo-propio".into());
        let mut baked = 0;
        let expected: Vec<Option<String>> = drawn
            .iter()
            .map(|c| {
                let n = p.node_by_code(c).unwrap();
                match loaded.recipe.params_for_node(&p, n) {
                    Ok(set) => {
                        baked += 1;
                        Some(loaded.piece_id(&loaded.key(&set)))
                    }
                    Err(_) if n.modelo.as_deref() == Some("pozo-propio") => n.modelo.clone(),
                    Err(_) => None,
                }
            })
            .collect();
        assert!(expected[0].is_some(), "the completed manhole bakes");
        let comando = Comando::AsignarPiezasHorneadas {
            receta: contract.to_string_lossy().into_owned(),
            biblioteca: LIBRARY.into(),
        };
        let efecto = aplicar_con(&mut p, comando.clone(), &FuentesDisco).unwrap();
        let got: Vec<Option<String>> = drawn
            .iter()
            .map(|c| p.node_by_code(c).unwrap().modelo.clone())
            .collect();
        assert_eq!(got, expected);
        assert_eq!(got[1], None, "a stale piece of this recipe leaves");
        assert_eq!(
            got[2].as_deref(),
            Some("pozo-propio"),
            "another model stays"
        );
        assert_eq!(efecto.aplicados, Some(baked));
        assert_eq!(p.biblioteca.as_deref(), Some(LIBRARY));
        assert_eq!(p.journal.last().unwrap().command, comando);
    }

    /// Undoing a bake in the app's session gives the project back exactly, the library it did
    /// not name yet included; redoing names it again.
    #[test]
    fn baking_in_a_session_is_undone_exactly() {
        let p = crate::demo::project().unwrap();
        assert_eq!(p.biblioteca, None);
        let original = serde_json::to_string(&p).unwrap();
        let mut s = Sesion::con_historial(Arc::new(p), History::default());
        s.aplicar_con(bake(), &FuentesDisco).unwrap();
        assert_eq!(s.proyecto().biblioteca.as_deref(), Some(LIBRARY));
        assert!(s.deshacer());
        assert_eq!(serde_json::to_string(s.proyecto()).unwrap(), original);
        assert!(s.rehacer());
        assert_eq!(s.proyecto().biblioteca.as_deref(), Some(LIBRARY));
        assert_eq!(s.proyecto().journal.last().unwrap().command, bake());
    }
}
