//! The presentation commands inside the channel (F15-14e, docs/25 §2.3): a library model for some
//! objects and the pieces baked from a recipe. They change what is drawn and the data the model
//! measures, never the design: no vertex of a link moves (D46 P1), the pipe is drawn entering the
//! model's port by the view alone.

use std::path::Path;

use super::Efecto;
use crate::bake::{LoadedRecipe, ParamSet};
use crate::base::Comando;
use crate::biblioteca::{Biblioteca, Entrada, aplicar_a};
use crate::error::RedesError;
use crate::model::Project;
use crate::redes_err;
use crate::sources::Fuentes;

/// Whether `comando` changes the presentation of the project.
pub(super) fn is_presentation(comando: &Comando) -> bool {
    matches!(
        comando,
        Comando::AsignarModelo { .. } | Comando::AsignarPiezasHorneadas { .. }
    )
}

/// Applies a presentation command and journals it once; a refusal leaves `p` as it was, because
/// everything is checked before the first object changes.
pub(super) fn apply(
    p: &mut Project,
    comando: Comando,
    fuentes: &dyn Fuentes,
) -> Result<Efecto, RedesError> {
    // The project records the library it names; one it would refuse to open with is never
    // recorded (audit SEG-02).
    if let Comando::AsignarModelo { biblioteca, .. }
    | Comando::AsignarPiezasHorneadas { biblioteca, .. } = &comando
    {
        crate::storage::confined("biblioteca", biblioteca)?;
    }
    match comando {
        Comando::AsignarModelo {
            modelo,
            codigos,
            familia,
            subtipo,
            biblioteca,
        } => {
            let library = read_library(fuentes, &biblioteca)?;
            let modelo =
                modelo.ok_or_else(|| redes_err!(ArgInvalid, "falta el modelo que se asigna"))?;
            let piece = library
                .piezas
                .iter()
                .find(|x| x.id == modelo)
                .ok_or_else(|| {
                    redes_err!(StateNotFound, "la pieza {modelo} no está en el manifiesto")
                })?;
            let targets = Targets::of(&codigos, familia.as_deref(), subtipo.as_deref())?;
            let codes = targets.codes(p, piece)?;
            let mut kept = Vec::new();
            for code in &codes {
                if let Some(n) = p.node_by_code_mut(code) {
                    kept.extend(aplicar_a(n, piece));
                }
            }
            p.biblioteca = Some(biblioteca.clone());
            let by_code = matches!(targets, Targets::Codes(_));
            p.commit(Comando::AsignarModelo {
                modelo: Some(modelo),
                codigos: if by_code { codes.clone() } else { Vec::new() },
                familia,
                subtipo,
                biblioteca,
            });
            Ok(Efecto {
                aplicados: Some(codes.len()),
                codigos: if by_code { codes } else { Vec::new() },
                conservados_por_otra_fuente: kept,
                ..Efecto::default()
            })
        }
        Comando::AsignarPiezasHorneadas { receta, biblioteca } => {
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

/// The manifest a project names, read through the port: the caller roots a relative path at the
/// project's folder, where the project records it.
fn read_library(fuentes: &dyn Fuentes, ruta: &str) -> Result<Biblioteca, RedesError> {
    Biblioteca::from_text(&fuentes.leer_texto(Path::new(ruta))?)
}

/// The objects a model is assigned to: by code (the inspector's picker, `--codigo`) or by family
/// and subtype (`biblioteca aplicar --familia`), never both.
enum Targets<'a> {
    Codes(&'a [String]),
    Family(&'a str, Option<&'a str>),
}

impl<'a> Targets<'a> {
    fn of(
        codigos: &'a [String],
        familia: Option<&'a str>,
        subtipo: Option<&'a str>,
    ) -> Result<Targets<'a>, RedesError> {
        match (codigos.is_empty(), familia) {
            (false, None) if subtipo.is_none() => Ok(Targets::Codes(codigos)),
            (true, Some(familia)) => Ok(Targets::Family(familia, subtipo)),
            (true, None) => Err(redes_err!(
                ArgInvalid,
                "falta a qué objetos se asigna el modelo: sus códigos o su familia"
            )),
            _ => Err(redes_err!(
                ArgInvalid,
                "el modelo se asigna por códigos o por familia y subtipo, no por los dos"
            )),
        }
    }

    /// The canonical codes of the live objects the piece goes to; a piece of another family is
    /// refused, as is a code that names no object.
    fn codes(&self, p: &Project, piece: &Entrada) -> Result<Vec<String>, RedesError> {
        match *self {
            Targets::Codes(codes) => codes
                .iter()
                .map(|typed| {
                    let n = p.node_by_code(typed).ok_or_else(|| not_a_node(p, typed))?;
                    if n.family != piece.familia {
                        return Err(redes_err!(
                            ArgInvalid,
                            "la pieza {} es de {} y {} es {}",
                            piece.id,
                            piece.familia,
                            n.code,
                            n.family
                        ));
                    }
                    Ok(n.code.clone())
                })
                .collect(),
            Targets::Family(familia, subtipo) => {
                if piece.familia != familia {
                    return Err(redes_err!(
                        ArgInvalid,
                        "la pieza {} es de {} y se aplica a {familia}",
                        piece.id,
                        piece.familia
                    ));
                }
                Ok(p.nodes
                    .iter()
                    .filter(|n| !n.deleted && n.family == familia)
                    .filter(|n| subtipo.is_none_or(|s| n.ty == s))
                    .map(|n| n.code.clone())
                    .collect())
            }
        }
    }
}

/// Why a code takes no library model: a link draws the piece its recipe bakes, never one picked
/// by hand (D64); any other code names no object.
fn not_a_node(p: &Project, typed: &str) -> RedesError {
    match p.link_by_code(typed) {
        Some(l) => redes_err!(
            ArgInvalid,
            "{} es un tramo: `biblioteca aplicar` asigna modelos a nodos; un tramo se dibuja con la pieza que hornea su receta (`biblioteca hornear`)",
            l.code
        ),
        None => redes_err!(StateNotFound, "no existe el objeto {typed}"),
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
    use crate::error::ErrorCode;
    use crate::families::Value;
    use crate::session::{Sesion, aplicar_con};
    use crate::sources::{FuentesDisco, FuentesEnCarpeta, FuentesMemoria};
    use crate::undo::History;

    const LIBRARY: &str = "biblioteca.json";
    const MANIFEST: &str = r#"{"schema":"redes.biblioteca.proyecto/1","piezas":[
        {"id":"pozo-tipo","familia":"saneamiento.pozo","archivo":"pozo.glb","escala":1.0,
         "triangulos":12,"dimensiones_m":[1.2,1.2,2.0],"bytes":640,"volumen_m3":2.0,
         "area_m2":9.0,"anclas":{"entrada":[0.6,0.0,-1.5],"salida":[-0.6,0.0,-1.5]}},
        {"id":"valvula-tipo","familia":"agua.valvula","archivo":"v.glb","escala":1.0,
         "triangulos":12,"dimensiones_m":[0.3,0.3,0.3],"bytes":640}]}"#;

    fn library() -> FuentesMemoria {
        FuentesMemoria::new().con(LIBRARY, MANIFEST)
    }

    fn manholes(p: &Project) -> Vec<String> {
        p.nodes
            .iter()
            .filter(|n| !n.deleted && n.family == "saneamiento.pozo")
            .map(|n| n.code.clone())
            .collect()
    }

    fn assign_piece(
        modelo: Option<&str>,
        codigos: Vec<String>,
        familia: Option<&str>,
        subtipo: Option<&str>,
    ) -> Comando {
        Comando::AsignarModelo {
            modelo: modelo.map(str::to_string),
            codigos,
            familia: familia.map(str::to_string),
            subtipo: subtipo.map(str::to_string),
            biblioteca: LIBRARY.into(),
        }
    }

    fn assign(codigos: Vec<String>, familia: Option<&str>, subtipo: Option<&str>) -> Comando {
        assign_piece(Some("pozo-tipo"), codigos, familia, subtipo)
    }

    fn paths(p: &Project) -> Vec<Vec<crate::geom::P3>> {
        p.links.iter().map(|l| l.path.clone()).collect()
    }

    #[test]
    fn a_model_by_code_writes_its_data_journals_the_canonical_code_and_moves_no_vertex() {
        let mut p = crate::demo::project().unwrap();
        let code = manholes(&p)[1].clone();
        let before = paths(&p);
        let typed = vec![code.to_lowercase()];
        let efecto = aplicar_con(&mut p, assign(typed, None, None), &library()).unwrap();
        let n = p.node_by_code(&code).unwrap();
        assert_eq!(n.modelo.as_deref(), Some("pozo-tipo"));
        assert_eq!(n.datos["volumen_m3"].fuente, "modelo:pozo-tipo");
        assert_eq!(paths(&p), before, "anchors are drawn, not saved (D46 P1)");
        assert_eq!(p.biblioteca.as_deref(), Some(LIBRARY));
        assert_eq!(efecto.codigos, vec![code.clone()]);
        assert_eq!(efecto.aplicados, Some(1));
        assert_eq!(efecto.revision, p.revision);
        assert_eq!(p.journal.len(), 1);
        assert_eq!(p.journal[0].command, assign(vec![code], None, None));
    }

    #[test]
    fn a_model_by_family_keeps_what_another_source_wrote() {
        let mut p = crate::demo::project().unwrap();
        let all = manholes(&p);
        let first = all[0].clone();
        p.node_by_code_mut(&first).unwrap().datos.insert(
            "volumen_m3".into(),
            crate::model::Dato {
                valor: 99.0,
                unidad: "m3".into(),
                fuente: "Civil 3D".into(),
            },
        );
        let comando = assign(Vec::new(), Some("saneamiento.pozo"), None);
        let efecto = aplicar_con(&mut p, comando.clone(), &library()).unwrap();
        assert_eq!(efecto.aplicados, Some(all.len()));
        assert!(efecto.codigos.is_empty(), "a family is journalled as such");
        assert_eq!(
            efecto.conservados_por_otra_fuente,
            vec![format!("{first}:volumen_m3")]
        );
        assert_eq!(
            p.node_by_code(&first).unwrap().datos["volumen_m3"].valor,
            99.0
        );
        assert!(
            all.iter()
                .all(|c| p.node_by_code(c).unwrap().modelo.as_deref() == Some("pozo-tipo"))
        );
        assert_eq!(p.journal.last().unwrap().command, comando);

        let mut q = crate::demo::project().unwrap();
        let none = assign(Vec::new(), Some("saneamiento.pozo"), Some("no-existe"));
        assert_eq!(
            aplicar_con(&mut q, none, &library()).unwrap().aplicados,
            Some(0)
        );
        assert!(q.nodes.iter().all(|n| n.modelo.is_none()));
    }

    #[test]
    fn a_refused_assignment_leaves_the_project_as_it_was() {
        let p = crate::demo::project().unwrap();
        let code = manholes(&p)[0].clone();
        let other = p
            .nodes
            .iter()
            .find(|n| n.family != "saneamiento.pozo")
            .unwrap()
            .code
            .clone();
        let one = || vec![code.clone()];
        let broken = FuentesMemoria::new().con(LIBRARY, "{no es json");
        let cases: Vec<(Comando, ErrorCode, FuentesMemoria)> = vec![
            (
                assign(vec![other], None, None),
                ErrorCode::ArgInvalid,
                library(),
            ),
            (
                assign(Vec::new(), Some("agua.valvula"), None),
                ErrorCode::ArgInvalid,
                library(),
            ),
            (
                assign(vec!["NO-EXISTE".into()], None, None),
                ErrorCode::StateNotFound,
                library(),
            ),
            (
                assign(one(), Some("saneamiento.pozo"), None),
                ErrorCode::ArgInvalid,
                library(),
            ),
            (
                assign(one(), None, Some("inspeccion")),
                ErrorCode::ArgInvalid,
                library(),
            ),
            (
                assign(Vec::new(), None, None),
                ErrorCode::ArgInvalid,
                library(),
            ),
            (
                assign_piece(Some("no-esta"), one(), None, None),
                ErrorCode::StateNotFound,
                library(),
            ),
            (
                assign_piece(None, one(), None, None),
                ErrorCode::ArgInvalid,
                library(),
            ),
            (assign(one(), None, None), ErrorCode::FormatParse, broken),
            (
                assign(one(), None, None),
                ErrorCode::IoNotFound,
                FuentesMemoria::new(),
            ),
        ];
        let original = serde_json::to_string(&p).unwrap();
        for (comando, expected, fuentes) in cases {
            let mut q = p.clone();
            let e = aplicar_con(&mut q, comando.clone(), &fuentes).unwrap_err();
            assert_eq!(e.code(), expected, "{comando:?}: {e}");
            assert_eq!(serde_json::to_string(&q).unwrap(), original, "{comando:?}");
        }
    }

    #[test]
    fn a_link_code_is_told_apart_from_a_code_that_names_nothing() {
        let p = crate::demo::project().unwrap();
        let link = p.links[0].code.clone();
        let mut q = p.clone();
        let e =
            aplicar_con(&mut q, assign(vec![link.clone()], None, None), &library()).unwrap_err();
        assert_eq!(e.code(), ErrorCode::ArgInvalid, "{e}");
        assert!(
            e.to_string().contains(&format!("{link} es un tramo")),
            "{e}"
        );
        let e = aplicar_con(
            &mut q,
            assign(vec!["NO-EXISTE".into()], None, None),
            &library(),
        )
        .unwrap_err();
        assert_eq!(e.code(), ErrorCode::StateNotFound, "{e}");
        assert!(
            e.to_string().contains("no existe el objeto NO-EXISTE"),
            "{e}"
        );
    }

    #[test]
    fn assigning_a_model_in_a_session_is_undone_exactly() {
        let p = crate::demo::project().unwrap();
        let original = serde_json::to_string(&p).unwrap();
        let code = manholes(&p)[2].clone();
        let mut s = Sesion::con_historial(Arc::new(p), History::default());
        s.aplicar_con(assign(vec![code.clone()], None, None), &library())
            .unwrap();
        assert!(s.proyecto().node_by_code(&code).unwrap().modelo.is_some());
        assert!(s.deshacer());
        assert_eq!(serde_json::to_string(s.proyecto()).unwrap(), original);
        assert!(s.rehacer());
        assert_eq!(s.proyecto().biblioteca.as_deref(), Some(LIBRARY));
    }

    #[test]
    fn the_library_a_project_names_is_read_from_the_project_folder() {
        let mut p = crate::demo::project().unwrap();
        let code = manholes(&p)[0].clone();
        let disk = FuentesMemoria::new().con(Path::new("obra").join(LIBRARY), MANIFEST);
        let rooted = FuentesEnCarpeta::new(&disk, "obra");
        aplicar_con(&mut p, assign(vec![code], None, None), &rooted).unwrap();
        assert_eq!(p.biblioteca.as_deref(), Some(LIBRARY));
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
}
