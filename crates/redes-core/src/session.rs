//! The single change channel (F15-14a, docs/25 §2.2 option 1, D46).
//!
//! [`aplicar`] validates a [`Comando`], applies it and journals it once; when it fails the project
//! is left as it was. [`Sesion`] wraps it with the shared project the app draws and the undo
//! history (F14-08). The facade names are Spanish, like docs/25 fixes them (D48).

use std::sync::Arc;

use serde::Serialize;

use crate::base::Comando;
use crate::envelope::Diagnostic;
use crate::error::{ErrorCode, RedesError};
use crate::model::{EstadoObjeto, EstadoProyecto, Project};
use crate::redes_err;
use crate::undo::History;

/// What a command did: what the CLI puts in the envelope's `data` and the app in its status bar.
/// Only codes, ids, states and warnings: never a computed number (D4).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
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
}

/// Applies `comando` to `p` and journals it in one entry. On error `p` is untouched: every
/// operation checks before it writes.
pub fn aplicar(p: &mut Project, comando: Comando) -> Result<Efecto, RedesError> {
    let mut efecto = match &comando {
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
        other => return Err(not_in_the_channel_yet(other)),
    };
    efecto.revision = p.revision;
    Ok(efecto)
}

/// Journals a command whose arm already changed the project; it touched no object.
fn journalled(p: &mut Project, comando: Comando) -> Efecto {
    p.commit(comando);
    Efecto::default()
}

/// The commands journalled by their own functions until their ticket moves them here.
fn not_in_the_channel_yet(comando: &Comando) -> RedesError {
    let ticket = match comando {
        Comando::AsignarModelo { .. } | Comando::AsignarPiezasHorneadas { .. } => "F15-14e",
        _ => "F15-14d",
    };
    RedesError::new(
        ErrorCode::FormatUnsupported,
        format!(
            "el comando `{}` aún no pasa por el canal de cambios ({ticket}): use su orden de la CLI",
            comando.op()
        ),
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

    /// The project, without the session.
    pub fn en_proyecto(self) -> Project {
        Arc::unwrap_or_clone(self.proyecto)
    }

    /// Applies `comando`; with history it records the step to undo it. Without history the project
    /// is changed in place unless the views share it; with history it is copied, because the step
    /// is the difference against the version before (F14-08), and a refusal puts that version back.
    pub fn aplicar(&mut self, comando: Comando) -> Result<Efecto, RedesError> {
        let Some(historial) = self.historial.as_mut() else {
            return aplicar(Arc::make_mut(&mut self.proyecto), comando);
        };
        let before = Arc::clone(&self.proyecto);
        match aplicar(Arc::make_mut(&mut self.proyecto), comando) {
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

    /// Puts `editado` in place of the project and records the step to undo it; the caller has
    /// journalled its command. Only the app's model picker uses it, until F15-14e moves
    /// `asignar_modelo` (which needs the piece library) into [`aplicar`].
    pub fn sustituir(&mut self, editado: Project) {
        if let Some(historial) = self.historial.as_mut() {
            historial.record(&self.proyecto, &editado);
        }
        self.proyecto = Arc::new(editado);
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
