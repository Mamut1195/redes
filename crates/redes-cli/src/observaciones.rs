//! Comandos de revisión de un objeto con observaciones con historial (F13-03).
//!
//! `objeto aprobar | observar | cerrar-observacion | observaciones | reabrir`. La lógica vive en
//! el núcleo; aquí cada orden se traduce a un `Comando` del canal de cambios (F15-14b) y su
//! `Efecto`, al sobre JSON.

use clap::Subcommand;
use redes_core::api::{
    self, Comando, Diagnostic, Efecto, Envelope, ErrorCode, ErrorRevision, Observacion, P3,
    Project, RedesError, Severity,
};
use serde_json::json;

#[derive(Subcommand)]
pub enum RevisionCmd {
    /// Marca un objeto como aprobado. Con observaciones abiertas falla (`E_STATE_OBS_ABIERTAS`) salvo que
    /// se cierren todas en el mismo acto con `--cerrar-todas "texto"`.
    Aprobar {
        #[arg(long)]
        codigo: String,
        /// Texto de cierre para todas las observaciones abiertas del objeto.
        #[arg(long, value_name = "TEXTO")]
        cerrar_todas: Option<String>,
    },
    /// Añade una observación abierta (no sobrescribe las anteriores); el objeto queda observado.
    Observar {
        #[arg(long)]
        codigo: String,
        /// Qué hay que corregir en la app de origen.
        #[arg(long, alias = "nota", default_value = "")]
        texto: String,
        /// Punto al que se refiere, `E,N,Z` en coordenadas del proyecto.
        #[arg(long, value_name = "E,N,Z")]
        ubicacion: Option<String>,
    },
    /// Cierra una observación; si era la última abierta, el objeto vuelve a pendiente.
    CerrarObservacion {
        #[arg(long)]
        codigo: String,
        /// Número de la observación (`objeto observaciones`).
        #[arg(long)]
        id: u32,
        /// Qué se hizo para cerrarla.
        #[arg(long)]
        texto: Option<String>,
    },
    /// Historial de observaciones de un objeto (abiertas y cerradas).
    Observaciones {
        #[arg(long)]
        codigo: String,
    },
    /// Devuelve un objeto aprobado a pendiente; con observaciones abiertas falla
    /// (`E_STATE_OBS_ABIERTAS`): se cierran antes con `objeto cerrar-observacion`.
    Reabrir {
        #[arg(long)]
        codigo: String,
    },
}

impl RevisionCmd {
    pub fn id(&self) -> &'static str {
        match self {
            RevisionCmd::Aprobar { .. } => "objeto.aprobar",
            RevisionCmd::Observar { .. } => "objeto.observar",
            RevisionCmd::CerrarObservacion { .. } => "objeto.cerrar_observacion",
            RevisionCmd::Observaciones { .. } => "objeto.observaciones",
            RevisionCmd::Reabrir { .. } => "objeto.reabrir",
        }
    }
}

/// Runs the command. The four that change the project build a [`Comando`] and go through the
/// change channel (`api::aplicar`, F15-14b); the envelope is derived from its [`Efecto`]. With
/// `--dry-run` `p` is already the copy `run` will not save.
pub fn ejecutar(p: &mut Project, cmd: RevisionCmd, dry: bool) -> Envelope {
    let id = cmd.id();
    let (codigo, comando) = match cmd {
        RevisionCmd::Aprobar {
            codigo,
            cerrar_todas,
        } => (
            codigo.clone(),
            Comando::AprobarObjeto {
                codigo,
                cerrar_todas,
            },
        ),
        RevisionCmd::Observar {
            codigo,
            texto,
            ubicacion,
        } => {
            let ubicacion = match ubicacion.as_deref().map(punto).transpose() {
                Ok(u) => u,
                Err(e) => {
                    return Envelope::fail(
                        id,
                        vec![
                            Diagnostic::new("E_ARG_MISSING", Severity::Error, e)
                                .hint("Use `--ubicacion E,N,Z`, p. ej. `758010.5,9797010,2498.4`."),
                        ],
                    );
                }
            };
            (
                codigo.clone(),
                Comando::Observar {
                    codigo,
                    texto,
                    ubicacion,
                },
            )
        }
        RevisionCmd::CerrarObservacion { codigo, id, texto } => (
            codigo.clone(),
            Comando::CerrarObservacion { codigo, id, texto },
        ),
        RevisionCmd::Observaciones { codigo } => return history(p, id, &codigo),
        RevisionCmd::Reabrir { codigo } => (codigo.clone(), Comando::ReabrirObjeto { codigo }),
    };
    let approves = matches!(comando, Comando::AprobarObjeto { .. });
    match api::aplicar(p, comando) {
        Ok(efecto) => Envelope::ok(id).with_data(effect_data(p, &codigo, approves, &efecto, dry)),
        Err(e) => refusal(p, id, &codigo, &e),
    }
}

/// The remarks of one object, open and closed: a reading, not a change.
fn history(p: &Project, id: &str, codigo: &str) -> Envelope {
    match p.observaciones_de(codigo) {
        Some(obs) => Envelope::ok(id).with_data(json!({
            "codigo": codigo,
            "estado": estado_de(p, codigo),
            "abiertas": obs.iter().filter(|o| o.abierta()).count(),
            "observaciones": obs.iter().map(observacion_json).collect::<Vec<_>>(),
        })),
        None => refusal(
            p,
            id,
            codigo,
            &RedesError::from(ErrorRevision::NoExiste {
                codigo: codigo.to_string(),
            }),
        ),
    }
}

/// The envelope's `data` for an applied review command: the code as typed, what the [`Efecto`]
/// says (remark, closed remarks, state) and the project's review counts.
fn effect_data(
    p: &Project,
    codigo: &str,
    approves: bool,
    efecto: &Efecto,
    dry: bool,
) -> serde_json::Value {
    let mut data = json!({ "codigo": codigo });
    if approves {
        data["cerradas"] = json!(efecto.cerradas);
    }
    if let Some(n) = efecto.observacion {
        data["id"] = json!(n);
    }
    let (pnd, ok, obs) = p.revision_counts();
    data["estado"] = json!(efecto.estado_objeto.map(|e| e.key()));
    data["nota"] = json!(
        p.node_by_code(codigo)
            .and_then(|n| n.nota_vigente())
            .or_else(|| p.link_by_code(codigo).and_then(|l| l.nota_vigente()))
    );
    data["revision"] = json!({ "pendientes": pnd, "aprobados": ok, "observados": obs });
    if dry {
        data["dry_run"] = json!(true);
    }
    data
}

fn estado_de(p: &Project, codigo: &str) -> Option<&'static str> {
    p.node_by_code(codigo)
        .map(|n| n.estado.key())
        .or_else(|| p.link_by_code(codigo).map(|l| l.estado.key()))
}

/// Una observación en el sobre JSON (la misma forma que en el `.redes`).
pub fn observacion_json(o: &Observacion) -> serde_json::Value {
    let mut v = serde_json::to_value(o).unwrap_or_default();
    v["estado"] = json!(o.estado.key());
    v
}

fn punto(s: &str) -> Result<P3, String> {
    let v: Vec<f64> = s
        .split(',')
        .map(|t| t.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|_| format!("Ubicación ilegible: {s}"))?;
    match v.as_slice() {
        [x, y, z] if v.iter().all(|c| c.is_finite()) => Ok(P3::new(*x, *y, *z)),
        _ => Err(format!("La ubicación necesita E,N,Z: {s}")),
    }
}

/// A refused review command. The hint is chosen by the typed code (D41); a missing remark and a
/// missing object share `E_STATE_NOT_FOUND`, and the project, untouched by the refusal, tells them
/// apart.
fn refusal(p: &Project, id: &str, codigo: &str, e: &RedesError) -> Envelope {
    let history_hint = || {
        format!(
            "Vea el historial con `redes objeto observaciones --codigo {}`.",
            canonical_code(p, codigo)
        )
    };
    let pista = match e.code() {
        ErrorCode::StateNotFound if p.observaciones_de(codigo).is_some() => history_hint(),
        ErrorCode::StateRemarkClosed => history_hint(),
        ErrorCode::ArgMissing => "Use `--texto \"qué hay que corregir\"`.".to_string(),
        ErrorCode::StateOpenRemarks => {
            let codigo = canonical_code(p, codigo);
            format!(
                "Ciérrelas con `redes objeto cerrar-observacion --codigo {codigo} --id N`, o apruebe con `--cerrar-todas \"texto\"`."
            )
        }
        _ => "Liste con `redes objeto lista`.".to_string(),
    };
    Envelope::fail(
        id,
        vec![Diagnostic::new(e.code().as_str(), Severity::Error, e.message()).hint(pista)],
    )
}

/// The object's code as the project keeps it (codes are found without regard to case).
fn canonical_code(p: &Project, typed: &str) -> String {
    p.node_by_code(typed)
        .map(|n| n.code.clone())
        .or_else(|| p.link_by_code(typed).map(|l| l.code.clone()))
        .unwrap_or_else(|| typed.to_string())
}
