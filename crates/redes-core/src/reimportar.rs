//! Reimportar una entrega nueva sin perder la revisión (ING-10, F13-06, D9).
//!
//! El revisor recibe otra versión del diseño (un `redes.plan/1` nuevo o el DXF de ida y vuelta) y
//! la carga **encima** de su proyecto. El diseño se sustituye entero por el de la entrega (Redes
//! no edita el diseño: lo que manda es el archivo de origen); la revisión se traslada por
//! **código**, con el mismo emparejamiento que `proyecto diff` ([`crate::diff`]):
//!
//! - objeto sin cambios de diseño → conserva estado y observaciones;
//! - objeto con cambios de diseño → conserva sus observaciones; si estaba **aprobado** vuelve a
//!   **pendiente** (se aprobó otra cosa). Un observado sigue observado y un pendiente, pendiente;
//! - un cambio que solo toca la **procedencia** de un dato (`datos.X.fuente`, p. ej. porque el
//!   archivo de origen se llama distinto) se informa pero no reinicia la aprobación;
//! - el modelo de biblioteca y sus medidas siguen al objeto que la entrega conserva (F18-10);
//! - **alta** → entra pendiente;
//! - **baja** → desaparece del modelo; si tenía revisión (aprobado, observado u observaciones) no
//!   se pierde en silencio: el informe la trae completa y [`Informe::bloqueo`] exige aceptarla.
//!
//! [`preparar`] no toca el proyecto; [`Preparado::aplicar`] lo sustituye. El journal lo anota
//! `aplicar` con el comando `reimportar` y la huella de la entrega (F15-14d).

use crate::error::RedesError;
use crate::redes_err;
use std::collections::BTreeMap;
use std::path::Path;

use serde::Serialize;

use crate::base::Observacion;
use crate::diff::{self, Cambio, Clase, Presencia};
use crate::ingest::{self, ImportReport};
use crate::model::{Dato, EstadoObjeto, EstadoProyecto, Project};
use crate::sources::Fuentes;

/// Qué se reimporta: en `base`, porque `reimportar` lo lleva en su comando (F15-14d).
pub use crate::base::DeliveryFormat as Formato;

/// Objeto emparejado por código cuyo diseño cambió.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Cambiado {
    pub tipo: &'static str,
    pub codigo: String,
    pub familia: String,
    pub estado_antes: &'static str,
    pub estado_despues: &'static str,
    /// `conservada` o `reiniciada` (aprobado que vuelve a pendiente).
    pub revision: &'static str,
    /// Solo cambió la procedencia de algún dato: no reinicia la aprobación.
    pub solo_procedencia: bool,
    pub observaciones: usize,
    pub cambios: Vec<Cambio>,
}

/// Objeto que la entrega nueva ya no trae, con la revisión que tenía.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Baja {
    pub tipo: &'static str,
    pub codigo: String,
    pub familia: String,
    pub subtipo: String,
    pub estado: &'static str,
    pub observaciones: Vec<Observacion>,
}

impl Baja {
    /// ¿Se perdería algo de la revisión al darla de baja?
    pub fn con_revision(&self) -> bool {
        self.estado != EstadoObjeto::Pendiente.key() || !self.observaciones.is_empty()
    }
}

/// Informe de la reimportación.
#[derive(Clone, Debug, Serialize)]
pub struct Informe {
    pub formato: &'static str,
    /// Lo que dijo la ingesta de la entrega (descartes y avisos).
    pub importacion: ImportReport,
    pub altas: Vec<Presencia>,
    pub bajas: Vec<Baja>,
    pub cambiados: Vec<Cambiado>,
    /// Emparejados sin ningún cambio de diseño.
    pub sin_cambios: usize,
    /// Emparejados que conservan su estado tal cual.
    pub revision_conservada: usize,
    /// Códigos de los aprobados que vuelven a pendiente.
    pub reiniciados: Vec<String>,
    /// Observaciones trasladadas a la entrega nueva.
    pub observaciones_conservadas: usize,
    pub estado_proyecto_antes: &'static str,
    pub estado_proyecto_despues: &'static str,
}

impl Informe {
    pub fn bajas_con_revision(&self) -> impl Iterator<Item = &Baja> {
        self.bajas.iter().filter(|b| b.con_revision())
    }

    /// Por qué no se aplica: bajas con revisión sin `aceptar_bajas`.
    pub fn bloqueo(&self, aceptar_bajas: bool) -> Option<RedesError> {
        let codigos: Vec<&str> = self
            .bajas_con_revision()
            .map(|b| b.codigo.as_str())
            .collect();
        (!aceptar_bajas && !codigos.is_empty()).then(|| {
            redes_err!(StateRemovalsWithReview,
                "la entrega ya no trae {} objeto(s) con revisión ({}); su estado y sus observaciones se perderían",
                codigos.len(),
                codigos.join(", ")
            )
        })
    }

    /// ¿Cambió algo del diseño (altas, bajas o algún cambio que no sea solo de procedencia)?
    pub fn cambia_el_diseno(&self) -> bool {
        !self.altas.is_empty()
            || !self.bajas.is_empty()
            || self.cambiados.iter().any(|c| !c.solo_procedencia)
    }
}

/// Resultado de [`preparar`]: el proyecto como quedaría y el informe.
pub struct Preparado {
    pub proyecto: Project,
    pub informe: Informe,
}

impl Preparado {
    /// Sustituye el proyecto por la entrega con la revisión trasladada.
    pub fn aplicar(self, p: &mut Project) -> Informe {
        *p = self.proyecto;
        self.informe
    }
}

/// Importa la entrega en un proyecto aparte, la compara por código con `p` y traslada la
/// revisión. No modifica `p`.
pub fn preparar(
    p: &Project,
    fuentes: &dyn Fuentes,
    archivo: &Path,
    formato: Formato,
    tolerancias: &diff::Opciones,
    given: &ingest::SourceCrs,
    flip_terraces: bool,
) -> Result<Preparado, RedesError> {
    // La entrega entra en un proyecto vacío con el CRS y el terreno del actual: el terreno da la
    // cota de terreno que el plan no declara, igual que en la primera importación. A project with
    // content keeps its CRS: the delivery is reprojected to it (F21-10).
    let mut entrega = Project::new(&p.name, &p.crs);
    entrega.terrain = p.terrain.clone();
    entrega.vertical_datum = p.vertical_datum;
    let given = ingest::SourceCrs {
        keep_project_crs: !p.is_empty(),
        ..given.clone()
    };
    let importacion = match formato {
        Formato::Plan => {
            ingest::import_plan_flipping(&mut entrega, fuentes, archivo, &given, flip_terraces)?
        }
        Formato::Dxf => ingest::import_dxf_from(&mut entrega, fuentes, archivo, &given)?,
    };
    keep_library_presentation(p, &mut entrega);

    let op = diff::Opciones {
        solo: Some(Clase::Diseno),
        ..*tolerancias
    };
    // Un proyecto vacío adopta el CRS de la entrega (como en la primera importación).
    let base_crs;
    let base = if p.crs == entrega.crs {
        p
    } else {
        base_crs = Project {
            crs: entrega.crs.clone(),
            ..p.clone()
        };
        &base_crs
    };
    let d = diff::comparar(base, &entrega, &op)?;

    let mut reiniciados = Vec::new();
    let mut cambiados = Vec::new();
    let mut observaciones_conservadas = 0usize;
    let mut emparejados = 0usize;

    for n in entrega.nodes.iter_mut().filter(|n| !n.deleted) {
        let Some(viejo) = p.nodo_codigo_exacto(&n.code) else {
            continue;
        };
        emparejados += 1;
        let m = d
            .modificados
            .iter()
            .find(|m| m.tipo == "nodo" && m.codigo == n.code);
        let (estado, c) = trasladar(viejo.estado, &viejo.observaciones, m, &mut reiniciados);
        n.estado = estado;
        n.observaciones = viejo.observaciones.clone();
        observaciones_conservadas += n.observaciones.len();
        cambiados.extend(c);
    }
    for l in entrega.links.iter_mut().filter(|l| !l.deleted) {
        let Some(viejo) = p.tramo_codigo_exacto(&l.code) else {
            continue;
        };
        emparejados += 1;
        let m = d
            .modificados
            .iter()
            .find(|m| m.tipo == "tramo" && m.codigo == l.code);
        let (estado, c) = trasladar(viejo.estado, &viejo.observaciones, m, &mut reiniciados);
        l.estado = estado;
        l.observaciones = viejo.observaciones.clone();
        observaciones_conservadas += l.observaciones.len();
        cambiados.extend(c);
    }

    let bajas: Vec<Baja> = d
        .bajas
        .iter()
        .map(|b| {
            let (estado, obs) = if b.tipo == "nodo" {
                p.node_by_code(&b.codigo)
                    .map(|n| (n.estado, n.observaciones.clone()))
            } else {
                p.link_by_code(&b.codigo)
                    .map(|l| (l.estado, l.observaciones.clone()))
            }
            .unwrap_or((EstadoObjeto::Pendiente, Vec::new()));
            Baja {
                tipo: b.tipo,
                codigo: b.codigo.clone(),
                familia: b.familia.clone(),
                subtipo: b.subtipo.clone(),
                estado: estado.key(),
                observaciones: obs,
            }
        })
        .collect();

    // El proyecto resultante: todo lo del actual (journal, revisión, entorno, biblioteca, reglas,
    // origen) con el diseño de la entrega.
    let mut nuevo = p.clone();
    nuevo.nodes = entrega.nodes;
    nuevo.links = entrega.links;
    nuevo.enlaces = entrega.enlaces;
    nuevo.next_slot = entrega.next_slot;
    nuevo.terrain = None;
    if let Some(t) = entrega.terrain {
        nuevo.replace_reference(t);
    }
    nuevo.vertical_datum = entrega.vertical_datum;
    nuevo.name = entrega.name;
    nuevo.crs = entrega.crs;
    nuevo.fuentes.extend(entrega.fuentes);
    // Zones are part of the plan delivery; a Redes DXF carries none, so the project keeps its own.
    if formato == Formato::Plan {
        nuevo.zonas = entrega.zonas;
    }
    // Los vectores son otros: el índice del proyecto actual ya no les corresponde (F14-01).
    nuevo.reindexar();

    let mut informe = Informe {
        formato: formato.key(),
        importacion,
        altas: d.altas,
        bajas,
        sin_cambios: emparejados - cambiados.len(),
        revision_conservada: emparejados - reiniciados.len(),
        cambiados,
        reiniciados,
        observaciones_conservadas,
        estado_proyecto_antes: p.estado.key(),
        estado_proyecto_despues: p.estado.key(),
    };
    // Un proyecto aprobado deja de estarlo si cambió el diseño que se aprobó.
    if p.estado == EstadoProyecto::Aprobado && informe.cambia_el_diseno() {
        nuevo.estado = EstadoProyecto::EnRevision;
    }
    informe.estado_proyecto_despues = nuevo.estado.key();

    Ok(Preparado {
        proyecto: nuevo,
        informe,
    })
}

/// Estado que conserva un objeto emparejado y, si cambió su diseño, su entrada del informe.
fn trasladar(
    estado: EstadoObjeto,
    obs: &[Observacion],
    m: Option<&diff::Modificado>,
    reiniciados: &mut Vec<String>,
) -> (EstadoObjeto, Option<Cambiado>) {
    let Some(m) = m else {
        return (estado, None);
    };
    let solo_procedencia = m.cambios.iter().all(|c| c.campo.ends_with(".fuente"));
    let nuevo = if estado == EstadoObjeto::Aprobado && !solo_procedencia {
        reiniciados.push(m.codigo.clone());
        EstadoObjeto::Pendiente
    } else {
        estado
    };
    let c = Cambiado {
        tipo: m.tipo,
        codigo: m.codigo.clone(),
        familia: m.familia.clone(),
        estado_antes: estado.key(),
        estado_despues: nuevo.key(),
        revision: if nuevo == estado {
            "conservada"
        } else {
            "reiniciada"
        },
        solo_procedencia,
        observaciones: obs.len(),
        cambios: m.cambios.clone(),
    };
    (nuevo, Some(c))
}

/// The library model (`biblioteca aplicar`, `biblioteca hornear`) and the data it measures, with
/// source `modelo:<id>`, are presentation, not design (D46 P1): they follow every object the
/// delivery keeps, so they do not count as a change. An object that comes back as another family
/// is another object and loses them (D64).
fn keep_library_presentation(p: &Project, entrega: &mut Project) {
    for n in entrega.nodes.iter_mut() {
        if let Some(v) = p.node_by_code(&n.code).filter(|v| v.family == n.family) {
            n.modelo = n.modelo.take().or_else(|| v.modelo.clone());
            keep_model_data(&v.datos, &mut n.datos);
        }
    }
    for l in entrega.links.iter_mut() {
        if let Some(v) = p.link_by_code(&l.code).filter(|v| v.family == l.family) {
            l.modelo = l.modelo.take().or_else(|| v.modelo.clone());
            keep_model_data(&v.datos, &mut l.datos);
        }
    }
}

fn keep_model_data(before: &BTreeMap<String, Dato>, delivered: &mut BTreeMap<String, Dato>) {
    for (k, d) in before
        .iter()
        .filter(|(_, d)| d.fuente.starts_with("modelo:"))
    {
        delivered.entry(k.clone()).or_insert_with(|| d.clone());
    }
}
