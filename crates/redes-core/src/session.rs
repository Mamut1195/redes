//! The single change channel (F15-14a, docs/25 §2.2 option 1, D46).
//!
//! [`aplicar`] validates a [`Comando`], applies it and journals it once; when it fails the project
//! is left as it was. The imports read their files through a [`Fuentes`] port
//! ([`aplicar_con`], F15-14d), and so does a model assignment its library manifest (F15-14e).
//! [`Sesion`] wraps it with the shared project the app draws and the
//! undo history (F14-08). The facade names are Spanish, like docs/25 fixes them (D48).

mod batch;
mod element;
mod imports;
mod presentation;

use std::sync::Arc;

use serde::Serialize;

pub use batch::{BATCH_SCHEMA, BatchFailure, apply_batch, apply_batch_in_layers, parse_batch};
pub use imports::{Importados, InformeImportacion};

use crate::base::{Comando, ImportedFile};
use crate::envelope::Diagnostic;
use crate::error::{ErrorCode, RedesError};
use crate::library_layers::LibraryRoots;
use crate::model::{EstadoObjeto, EstadoProyecto, Project};
use crate::pinned_element::UndoCopies;
use crate::redes_err;
use crate::sources::{Fuentes, SinFuentes};
use crate::undo::History;

/// What a command did: what the CLI puts in the envelope's `data` and the app in its status bar.
/// Only codes, ids, states, counts and warnings: never a computed number (D4).
#[derive(Clone, Debug, Default, Serialize)]
pub struct Efecto {
    /// The project's revision after the command.
    pub revision: u64,
    /// The objects the command touched, by their canonical code.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub codigos: Vec<String>,
    /// The remark the command added or closed.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub observacion: Option<u32>,
    /// The remarks closed while approving an object.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub cerradas: Vec<u32>,
    /// The review state the object was left in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estado_objeto: Option<EstadoObjeto>,
    /// The project's state, when the command changed it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub estado_proyecto: Option<EstadoProyecto>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub avisos: Vec<Diagnostic>,
    /// How many objects a model or a baked piece was assigned to.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub aplicados: Option<usize>,
    /// `<code>:<key>` of each datum a model did not overwrite because another source wrote it.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub conservados_por_otra_fuente: Vec<String>,
    /// The full reference of the library element a command pinned, with the layer that won.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub referencia: Option<String>,
    /// BLAKE3 of the pinned element's manifest.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub huella: Option<String>,
    /// The file an import read, with its fingerprint, as the journal cites it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub archivo: Option<ImportedFile>,
    /// What an import brought in.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub importacion: Option<Importados>,
    /// The import's full report, for the CLI's envelope; not part of the effect's JSON.
    #[serde(skip)]
    pub informe: Option<InformeImportacion>,
}

/// Applies `comando` to `p` and journals it in one entry. On error `p` is untouched: every
/// operation checks before it writes. An import needs its files: [`aplicar_con`].
pub fn aplicar(p: &mut Project, comando: Comando) -> Result<Efecto, RedesError> {
    aplicar_con(p, comando, &SinFuentes)
}

/// [`aplicar`] with the files an import reads (F15-14d): the CLI and the app pass the disk, the
/// tests memory. The journal entry cites the fingerprint of the file read.
pub fn aplicar_con(
    p: &mut Project,
    comando: Comando,
    fuentes: &dyn Fuentes,
) -> Result<Efecto, RedesError> {
    apply_in_layers(p, comando, fuentes, None)
}

/// [`aplicar_con`] whose plan import looks for its nodes' library elements in the layers of
/// `roots` and pins them (F25-05, D132): the caller gives the layers, the core reads no
/// environment (F15-08).
pub fn aplicar_con_bibliotecas(
    p: &mut Project,
    comando: Comando,
    fuentes: &dyn Fuentes,
    roots: &LibraryRoots,
) -> Result<Efecto, RedesError> {
    apply_in_layers(p, comando, fuentes, Some(roots))
}

fn apply_in_layers(
    p: &mut Project,
    comando: Comando,
    fuentes: &dyn Fuentes,
    roots: Option<&LibraryRoots>,
) -> Result<Efecto, RedesError> {
    let mut efecto = if imports::is_import(&comando) {
        imports::importar(p, comando, fuentes, roots)?
    } else if element::is_element(&comando) {
        element::apply(p, comando, fuentes, roots)?
    } else if presentation::is_presentation(&comando) {
        presentation::apply(p, comando, fuentes)?
    } else {
        apply_in_project(p, comando)?
    };
    efecto.revision = p.revision;
    Ok(efecto)
}

/// The commands that need nothing but the project.
fn apply_in_project(p: &mut Project, comando: Comando) -> Result<Efecto, RedesError> {
    Ok(match &comando {
        Comando::Observar {
            codigo,
            texto,
            ubicacion,
        } => {
            let id = p.observar(codigo, texto, *ubicacion)?;
            object_effect(p, codigo, |e| e.observacion = Some(id))
        }
        Comando::CerrarObservacion { codigo, id, texto } => {
            p.cerrar_observacion(codigo, *id, texto.as_deref())?;
            object_effect(p, codigo, |e| e.observacion = Some(*id))
        }
        Comando::AprobarObjeto {
            codigo,
            cerrar_todas,
        } => {
            let closed = p.aprobar_objeto(codigo, cerrar_todas.as_deref())?;
            object_effect(p, codigo, |e| e.cerradas = closed)
        }
        Comando::ReabrirObjeto { codigo } => {
            p.reabrir_objeto(codigo)?;
            object_effect(p, codigo, |_| {})
        }
        Comando::AprobarProyecto => {
            p.aprobar_proyecto()?;
            Efecto {
                estado_proyecto: Some(p.estado),
                ..Efecto::default()
            }
        }
        Comando::ElegirSuperficieReferencia { nombre } => {
            p.set_reference_surface(nombre)?;
            journalled(p, comando.clone())
        }
        Comando::QuitarSuperficie { nombre } => {
            p.remove_surface(nombre)?;
            journalled(p, comando.clone())
        }
        Comando::GuardarReglasValidacion { reglas } => {
            reglas
                .comprobar()
                .map_err(|e| redes_err!(ArgInvalid, "umbral inválido: {e}"))?;
            p.reglas_validacion = Some(reglas.clone());
            journalled(p, comando.clone())
        }
        Comando::AspectoTerreno { aspecto } => {
            let aspecto = aspecto.sanitised();
            p.terrain_look = Some(aspecto);
            journalled(p, Comando::AspectoTerreno { aspecto })
        }
        other => return Err(routed_elsewhere(other)),
    })
}

/// Journals a command whose arm already changed the project; it touched no object.
fn journalled(p: &mut Project, comando: Comando) -> Efecto {
    p.commit(comando);
    Efecto::default()
}

/// The imports and the presentation commands, which [`aplicar_con`] sends to their own modules.
fn routed_elsewhere(comando: &Comando) -> RedesError {
    RedesError::new(
        ErrorCode::Internal,
        format!("el comando `{}` no se aplica aquí", comando.op()),
    )
}

/// The effect on one object: its canonical code and the state it was left in.
fn object_effect(p: &Project, typed: &str, fill: impl FnOnce(&mut Efecto)) -> Efecto {
    let (code, state) = match p.node_by_code(typed) {
        Some(n) => (n.code.clone(), n.estado),
        None => p
            .link_by_code(typed)
            .map_or((typed.to_string(), EstadoObjeto::Pendiente), |l| {
                (l.code.clone(), l.estado)
            }),
    };
    let mut efecto = Efecto {
        codigos: vec![code],
        estado_objeto: Some(state),
        ..Efecto::default()
    };
    fill(&mut efecto);
    efecto
}

/// The only way to change a project (docs/25 §2.1 B): the CLI opens a short one per call, without
/// history; the app keeps a long one with the undo history.
#[derive(Debug)]
pub struct Sesion {
    proyecto: Arc<Project>,
    historial: Option<History>,
}

impl Sesion {
    /// A session without undo, as the CLI uses one per call.
    pub fn nueva(proyecto: Project) -> Sesion {
        Sesion {
            proyecto: Arc::new(proyecto),
            historial: None,
        }
    }

    /// A session that keeps `historial` to undo and redo, as the app does.
    pub fn con_historial(proyecto: Arc<Project>, historial: History) -> Sesion {
        Sesion {
            proyecto,
            historial: Some(historial),
        }
    }

    pub fn proyecto(&self) -> &Project {
        &self.proyecto
    }

    /// The project as the views share it: a new `Arc` after each change.
    pub fn compartido(&self) -> Arc<Project> {
        Arc::clone(&self.proyecto)
    }

    pub fn historial(&self) -> Option<&History> {
        self.historial.as_ref()
    }

    /// The element copies a save from this session keeps besides those the project cites: the
    /// ones its undo and redo steps can bring back (F25-06, DAT-01). None without history.
    pub fn copias_del_historial(&self) -> UndoCopies {
        self.historial
            .as_ref()
            .map(History::cited_copies)
            .unwrap_or_default()
    }

    /// The project, without the session.
    pub fn en_proyecto(self) -> Project {
        Arc::unwrap_or_clone(self.proyecto)
    }

    /// Applies `comando`; with history it records the step to undo it. Without history the project
    /// is changed in place unless the views share it; with history it is copied, because the step
    /// is the difference against the version before (F14-08), and a refusal puts that version back.
    pub fn aplicar(&mut self, comando: Comando) -> Result<Efecto, RedesError> {
        self.aplicar_con(comando, &SinFuentes)
    }

    /// [`Sesion::aplicar`] of a command that reads files, such as an import (F15-14d).
    pub fn aplicar_con(
        &mut self,
        comando: Comando,
        fuentes: &dyn Fuentes,
    ) -> Result<Efecto, RedesError> {
        self.apply(comando, fuentes, None)
    }

    /// [`Sesion::aplicar_con`] with the library layers of `roots`, as the app pins an element
    /// (F25-06): undo then gives back the nodes, the trees and the journal entry.
    pub fn aplicar_con_bibliotecas(
        &mut self,
        comando: Comando,
        fuentes: &dyn Fuentes,
        roots: &LibraryRoots,
    ) -> Result<Efecto, RedesError> {
        self.apply(comando, fuentes, Some(roots))
    }

    /// A command that changed nothing (an element the nodes already had, CA-11) leaves no step:
    /// undo then takes back the edit before it.
    fn apply(
        &mut self,
        comando: Comando,
        fuentes: &dyn Fuentes,
        roots: Option<&LibraryRoots>,
    ) -> Result<Efecto, RedesError> {
        let Some(historial) = self.historial.as_mut() else {
            return apply_in_layers(Arc::make_mut(&mut self.proyecto), comando, fuentes, roots);
        };
        let before = Arc::clone(&self.proyecto);
        let imports = comando.imports();
        match apply_in_layers(Arc::make_mut(&mut self.proyecto), comando, fuentes, roots) {
            Ok(efecto) if self.proyecto.revision == before.revision => Ok(efecto),
            Ok(efecto) if imports => {
                historial.record_whole(before, Arc::clone(&self.proyecto));
                Ok(efecto)
            }
            Ok(efecto) => {
                historial.record(&before, &self.proyecto);
                Ok(efecto)
            }
            Err(e) => {
                self.proyecto = before;
                Err(e)
            }
        }
    }

    /// Takes the project back one step; `false` without history or with nothing to undo. Undo is
    /// not a command: it brings the journal back as it was, as F14-08 does.
    pub fn deshacer(&mut self) -> bool {
        match self.historial.as_mut() {
            Some(historial) if historial.undo_steps() > 0 => {
                historial.undo(Arc::make_mut(&mut self.proyecto))
            }
            _ => false,
        }
    }

    /// Replays the last undone step; `false` without history or with nothing to redo.
    pub fn rehacer(&mut self) -> bool {
        match self.historial.as_mut() {
            Some(historial) if historial.redo_steps() > 0 => {
                historial.redo(Arc::make_mut(&mut self.proyecto))
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests;
