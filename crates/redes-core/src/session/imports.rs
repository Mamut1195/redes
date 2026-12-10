//! The import commands inside the channel (F15-14d, docs/25 §2.4 a): each one reads its files
//! through the [`Fuentes`] port, changes the project all or nothing and is journalled once with
//! the fingerprint of the file it read (D46 P4).

use std::path::{Path, PathBuf};

use serde::Serialize;

use super::Efecto;
use crate::base::{Comando, SourceCrs, delivery_file_name};
use crate::catalogue::{Assignment, CatalogueReport, Network};
use crate::diff;
use crate::error::RedesError;
use crate::ingest::{self, ImportReport};
use crate::library_layers::{Library, LibraryRoots};
use crate::library_pin::{ELEMENT_NOT_FOUND_WARNING, pin_asked_elements};
use crate::model::Project;
use crate::orthophoto::{self, OrthoReport, OrthoRequest};
use crate::redes_err;
use crate::reimportar;
use crate::sources::{Fuentes, Huellas};
use crate::surfaces::SurfaceImport;
use crate::survey::{self, SurveyReport};

/// What an import read and did, in full, for the CLI's envelope; the [`Efecto`] keeps only its
/// counters.
#[derive(Clone, Debug)]
pub enum InformeImportacion {
    Plan(ImportReport),
    Dxf(ImportReport),
    Topografia(Box<SurveyReport>),
    Catalogo(CatalogueReport),
    Ortofoto(Box<OrthoReport>),
    Reimportar(Box<reimportar::Informe>),
}

/// What an import brought into the project: counts only, never a measured number (D4).
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize)]
pub struct Importados {
    #[serde(skip_serializing_if = "is_zero")]
    pub nodos: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub arcos: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub puntos_terreno: usize,
    /// Objects of the delivery that did not go in, each with its reason in the report.
    #[serde(skip_serializing_if = "is_zero")]
    pub descartados: usize,
    /// Reimport: objects new in the delivery, gone from it, and changed.
    #[serde(skip_serializing_if = "is_zero")]
    pub altas: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub bajas: usize,
    #[serde(skip_serializing_if = "is_zero")]
    pub cambiados: usize,
    /// Reimport: approved objects back to pending because their design changed.
    #[serde(skip_serializing_if = "is_zero")]
    pub reiniciados: usize,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

/// Whether `comando` reads a delivery.
pub(super) fn is_import(comando: &Comando) -> bool {
    matches!(
        comando,
        Comando::ImportarPlan { .. }
            | Comando::ImportarDxf { .. }
            | Comando::ImportarTopografia { .. }
            | Comando::ImportarCatalogo { .. }
            | Comando::ImportarOrtofoto { .. }
            | Comando::Reimportar { .. }
    )
}

/// Applies an import command and journals it with the fingerprint of its file. Every import is
/// all or nothing, and the fingerprint is taken as the file is first opened, so a refusal leaves
/// `p` as it was.
pub(super) fn importar(
    p: &mut Project,
    mut comando: Comando,
    fuentes: &dyn Fuentes,
    roots: Option<&LibraryRoots>,
) -> Result<Efecto, RedesError> {
    let huellas = Huellas::new(fuentes);
    let mut informe = read_into(p, &comando, &huellas)?;
    if let InformeImportacion::Plan(rep) = &mut informe {
        pin_plan_elements(p, fuentes, roots, rep);
    }
    if let Some(archivo) = comando.imported_file_mut() {
        archivo.fingerprint = huellas.of(Path::new(&archivo.path));
        *archivo = archivo.named_only();
    }
    if let Comando::ImportarOrtofoto {
        world: Some(world), ..
    } = &mut comando
    {
        *world = delivery_file_name(world);
    }
    let archivo = comando.imported_file_mut().map(|a| a.clone());
    p.commit(comando);
    Ok(Efecto {
        importacion: Some(counts(&informe)),
        archivo,
        informe: Some(informe),
        ..Efecto::default()
    })
}

/// The library elements the plan's nodes ask for, looked for in the layers and pinned (F25-05):
/// one not found only warns, and its node keeps the fallback piece. Nothing here refuses the
/// import, which has already changed the project.
fn pin_plan_elements(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    roots: Option<&LibraryRoots>,
    rep: &mut ImportReport,
) {
    let asks = p.nodes.iter().any(|n| {
        n.elemento
            .as_ref()
            .is_some_and(|e| e.pinned.is_none() && e.missing.is_none())
    });
    if !asks {
        return;
    }
    let library = match roots.map(|r| Library::load(fuentes, r)) {
        Some(Ok(library)) => Some(library),
        Some(Err(e)) => {
            rep.element_warnings.push((
                ELEMENT_NOT_FOUND_WARNING,
                format!(
                    "las capas de la biblioteca no se pueden leer: {}",
                    e.message()
                ),
            ));
            None
        }
        None => None,
    };
    let pinned = pin_asked_elements(p, fuentes, library.as_ref());
    rep.elementos_fijados = pinned.pinned;
    rep.elementos_no_encontrados = pinned.missing;
    let layer_warnings = library.iter().flat_map(Library::warnings);
    rep.element_warnings.extend(
        layer_warnings
            .chain(pinned.warnings)
            .map(|w| (w.code, w.message)),
    );
}

fn read_into(
    p: &mut Project,
    comando: &Comando,
    fuentes: &dyn Fuentes,
) -> Result<InformeImportacion, RedesError> {
    Ok(match comando {
        Comando::ImportarPlan {
            archivo,
            crs,
            sin_terrazas,
        } => InformeImportacion::Plan(ingest::import_plan_flipping(
            p,
            fuentes,
            Path::new(&archivo.path),
            crs,
            *sin_terrazas,
        )?),
        Comando::ImportarDxf { archivo, crs } => InformeImportacion::Dxf(ingest::import_dxf_from(
            p,
            fuentes,
            Path::new(&archivo.path),
            crs,
        )?),
        Comando::ImportarTopografia {
            archivo,
            superficie,
            agregar,
            sin_terrazas,
            crs,
            nube,
            calidad,
        } => {
            let asked = SurfaceImport {
                name: superficie.clone(),
                add: *agregar,
                flip_terraces: *sin_terrazas,
            };
            let calidad = calidad.checked()?;
            InformeImportacion::Topografia(Box::new(survey::import_terrain(
                p,
                fuentes,
                Path::new(&archivo.path),
                crs,
                &calidad,
                &asked,
                nube,
            )?))
        }
        Comando::ImportarCatalogo {
            archivo,
            red,
            zona,
            tramos,
        } => {
            let network = Network::parse(red).ok_or_else(|| {
                redes_err!(
                    ArgInvalid,
                    "--red `{red}`: se espera `agua` o `saneamiento`"
                )
            })?;
            InformeImportacion::Catalogo(crate::catalogue::import_catalogue(
                p,
                fuentes,
                Path::new(&archivo.path),
                network,
                assignment(zona, tramos)?,
            )?)
        }
        Comando::ImportarOrtofoto {
            archivo,
            world,
            crs,
            nota,
        } => {
            let req = OrthoRequest {
                image: PathBuf::from(&archivo.path),
                world: world.as_ref().map(PathBuf::from),
                crs: crs.clone(),
                note: nota.clone(),
            };
            InformeImportacion::Ortofoto(Box::new(orthophoto::import_orthophoto(p, fuentes, &req)?))
        }
        Comando::Reimportar {
            archivo,
            formato,
            aceptar_bajas,
            tolerancia_pos,
            tolerancia_cota,
            crs,
            sin_terrazas,
        } => InformeImportacion::Reimportar(Box::new(reimport(
            p,
            fuentes,
            Path::new(&archivo.path),
            *formato,
            Tolerances {
                position: *tolerancia_pos,
                height: *tolerancia_cota,
            },
            ReimportChoices {
                accept_removals: *aceptar_bajas,
                flip_terraces: *sin_terrazas,
            },
            crs,
        )?)),
        _ => {
            return Err(redes_err!(
                Internal,
                "`{}` no es una importación",
                comando.op()
            ));
        }
    })
}

/// Where a catalogue goes: a zone of the plan, some links, or the whole network.
fn assignment(zona: &Option<String>, tramos: &[String]) -> Result<Assignment, RedesError> {
    match (zona, tramos.is_empty()) {
        (Some(_), false) => Err(redes_err!(
            ArgInvalid,
            "un catálogo se asigna a una zona o a unos tramos, no a los dos"
        )),
        (Some(zona), true) => Ok(Assignment::Zona { zona: zona.clone() }),
        (None, false) => Ok(Assignment::Tramos {
            codigos: tramos.to_vec(),
        }),
        (None, true) => Ok(Assignment::Red),
    }
}

/// The user's tolerances of a reimport, in metres.
struct Tolerances {
    position: f64,
    height: f64,
}

/// What the user chose for a reimport: losing the review of removed objects, and flipping the
/// false terraces of the terrain the delivery brings (F21-08c).
struct ReimportChoices {
    accept_removals: bool,
    flip_terraces: bool,
}

fn reimport(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    format: reimportar::Formato,
    tolerances: Tolerances,
    choices: ReimportChoices,
    crs: &SourceCrs,
) -> Result<reimportar::Informe, RedesError> {
    for (flag, v) in [
        ("--tolerancia-pos", tolerances.position),
        ("tolerancia_cota", tolerances.height),
    ] {
        if !(v.is_finite() && v >= 0.0) {
            return Err(redes_err!(ArgInvalid, "{flag} debe ser un numero >= 0"));
        }
    }
    let options = diff::Opciones {
        tolerancia_pos: tolerances.position,
        tolerancia_cota: tolerances.height,
        ..diff::Opciones::default()
    };
    let prepared = reimportar::preparar(
        p,
        fuentes,
        path,
        format,
        &options,
        crs,
        choices.flip_terraces,
    )?;
    if let Some(e) = prepared.informe.bloqueo(choices.accept_removals) {
        return Err(e);
    }
    Ok(prepared.aplicar(p))
}

fn counts(informe: &InformeImportacion) -> Importados {
    let delivered = |r: &ImportReport| Importados {
        nodos: r.nodos,
        arcos: r.arcos,
        puntos_terreno: r.puntos_terreno,
        descartados: r.descartados.len(),
        ..Importados::default()
    };
    match informe {
        InformeImportacion::Plan(r) | InformeImportacion::Dxf(r) => delivered(r),
        InformeImportacion::Topografia(r) => Importados {
            puntos_terreno: r.puntos,
            ..Importados::default()
        },
        InformeImportacion::Catalogo(_) | InformeImportacion::Ortofoto(_) => Importados::default(),
        InformeImportacion::Reimportar(i) => Importados {
            altas: i.altas.len(),
            bajas: i.bajas.len(),
            cambiados: i.cambiados.len(),
            reiniciados: i.reiniciados.len(),
            ..delivered(&i.importacion)
        },
    }
}
