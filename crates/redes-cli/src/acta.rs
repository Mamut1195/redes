//! `redes acta`: acta de revisión en CSV o HTML imprimible (F13-04).
//!
//! El contenido lo arma `redes_core::acta`; aquí se elige el formato, se escribe el archivo y se
//! resume en el sobre. No escribe el proyecto.

use std::path::PathBuf;

use redes_core::api::acta::{ActaFormat, acta_now, write_acta};
use redes_core::api::{Diagnostic, Envelope, Project, Severity};
use serde_json::json;

#[derive(clap::Args)]
pub struct ActaArgs {
    /// `csv` (Excel, con BOM y `;`) o `html` (imprimible). Sin él se deduce de la extensión de --salida.
    #[arg(long)]
    pub formato: Option<String>,
    /// Archivo de salida. Sin él solo se devuelve el resumen en el sobre JSON.
    #[arg(long)]
    pub salida: Option<PathBuf>,
}

fn falla(code: &str, msg: String, pista: &str) -> Envelope {
    Envelope::fail(
        "acta",
        vec![Diagnostic::new(code, Severity::Error, msg).hint(pista)],
    )
}

pub fn ejecutar(p: &Project, a: &ActaArgs, dry: bool) -> Envelope {
    let formato = a.formato.clone().or_else(|| {
        a.salida
            .as_ref()
            .and_then(|s| s.extension())
            .map(|e| e.to_string_lossy().to_string())
    });
    let formato = match formato.as_deref().map(|f| (f, ActaFormat::parse(f))) {
        None if a.salida.is_none() => None,
        Some((_, Some(f))) => Some(f),
        otro => {
            return falla(
                "E_ARG_INVALID",
                format!(
                    "formato de acta no admitido: {}",
                    otro.map_or("(sin extensión)", |(f, _)| f)
                ),
                "Use `--formato csv` o `--formato html`, o una salida `.csv` / `.html`.",
            );
        }
    };

    let mut env = Envelope::ok("acta");
    let mut escrito = None;
    let acta = match (&a.salida, formato) {
        (Some(_), Some(_)) if dry => {
            escrito = Some(false);
            acta_now(p)
        }
        (Some(salida), Some(f)) => match write_acta(p, salida, f) {
            Ok(acta) => {
                env = env.with_artifact(f.key(), &salida.display().to_string());
                escrito = Some(true);
                acta
            }
            Err(e) => {
                return Envelope::from_error(
                    "acta",
                    &e,
                    "Compruebe que la carpeta existe y que el archivo no está abierto en Excel.",
                );
            }
        },
        _ => acta_now(p),
    };
    let r = acta.resumen;
    env.with_data(json!({
        "formato": formato.map(ActaFormat::key),
        "salida": a.salida.as_ref().map(|s| s.display().to_string()),
        "escrito": escrito,
        "emitida_utc": acta.emitida_utc,
        "revision": acta.revision,
        "estado_proyecto": acta.estado_proyecto,
        "con_autor": acta.con_autor(),
        "resumen": {
            "objetos": r.objetos,
            "pendientes": r.pendientes,
            "aprobados": r.aprobados,
            "observados": r.observados,
            "observaciones": r.observaciones,
            "abiertas": r.abiertas,
            "cerradas": r.cerradas,
        },
    }))
}
