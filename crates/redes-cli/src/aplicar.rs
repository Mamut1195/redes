//! `redes aplicar --comandos lote.json`: a `redes.comandos/1` batch, all or nothing (F15-14f,
//! D46 P3, D58).
//!
//! The core reads and applies the batch on a copy (`api::lote`); here the batch file is read,
//! its imports get the disk from the batch's folder, and the effects become the envelope. The
//! end of `run` saves, as for any other order (D50).

use std::path::{Path, PathBuf};

use clap::Args;
use redes_core::api::lote::{BatchFailure, apply_batch_in_layers, parse_batch};
use redes_core::api::{
    Comando, Diagnostic, Efecto, Envelope, ErrorCode, FuentesDisco, FuentesEnCarpeta,
    InformeImportacion, Project, RedesError, Severity,
};
use serde_json::json;

pub const CMD: &str = "aplicar";

#[derive(Args)]
pub struct AplicarArgs {
    /// Lote `redes.comandos/1` (JSON): los comandos se aplican todos o ninguno, en orden; las
    /// rutas relativas de sus importaciones se leen desde la carpeta del lote.
    #[arg(long, value_name = "LOTE")]
    pub comandos: PathBuf,
}

pub fn ejecutar(p: &mut Project, a: &AplicarArgs, dry: bool) -> Envelope {
    let text = match std::fs::read_to_string(&a.comandos) {
        Ok(text) => text,
        Err(e) => {
            return Envelope::from_error(
                CMD,
                &RedesError::io_at(&a.comandos, &e),
                "Verifique la ruta del lote (--comandos).",
            );
        }
    };
    let commands = match parse_batch(&text) {
        Ok(commands) => commands,
        Err(failure) => return refused(&failure),
    };
    let ops: Vec<&'static str> = commands.iter().map(Comando::op).collect();
    let fuentes = FuentesEnCarpeta::new(&FuentesDisco, batch_folder(&a.comandos));
    let layers = crate::layers::roots(false);
    match apply_batch_in_layers(p, commands, &fuentes, Some(&layers)) {
        Ok(effects) => {
            let warnings = effects.iter().flat_map(warnings_of).collect();
            let listed: Vec<serde_json::Value> = effects
                .iter()
                .zip(&ops)
                .enumerate()
                .map(|(index, (effect, op))| described(index, op, effect))
                .collect();
            Envelope::ok(CMD)
                .with_diagnostics(warnings)
                .with_data(json!({
                    "lote": a.comandos.display().to_string(),
                    "comandos": listed.len(),
                    "efectos": listed,
                    "revision": p.revision,
                    "dry_run": dry,
                    "guardado": !dry && !listed.is_empty(),
                }))
        }
        Err(failure) => refused(&failure),
    }
}

/// The folder relative paths are read from: the batch's own, or the current one for a bare name.
fn batch_folder(batch: &Path) -> PathBuf {
    batch.parent().map(Path::to_path_buf).unwrap_or_default()
}

/// One effect in the envelope, with its place in the batch and its `op`.
fn described(index: usize, op: &str, effect: &Efecto) -> serde_json::Value {
    let mut entry = json!({ "indice": index, "op": op });
    if let (Some(entry), Ok(serde_json::Value::Object(fields))) =
        (entry.as_object_mut(), serde_json::to_value(effect))
    {
        entry.extend(fields);
    }
    entry
}

/// The warnings of a command: its own and those of the import it ran, so a partial import is
/// never a silent `ok:true` inside a batch either (RD-B1).
fn warnings_of(effect: &Efecto) -> Vec<Diagnostic> {
    let mut warnings = effect.avisos.clone();
    match &effect.informe {
        Some(InformeImportacion::Plan(rep) | InformeImportacion::Dxf(rep)) => {
            warnings.extend(crate::discarded_warnings(&rep.descartados));
            warnings.extend(crate::epoch_warnings(&rep.epoch_warnings));
            warnings.extend(crate::element_warnings(&rep.element_warnings));
        }
        Some(InformeImportacion::Ortofoto(rep)) => {
            warnings.extend(
                rep.warnings
                    .iter()
                    .map(|(code, msg)| Diagnostic::new(code, Severity::Warning, msg.clone())),
            );
        }
        _ => {}
    }
    warnings
}

/// Nothing was written: the envelope names the command that failed and why.
fn refused(failure: &BatchFailure) -> Envelope {
    let hint = match (failure.index, failure.error.code()) {
        (None, ErrorCode::FormatParse | ErrorCode::FormatUnsupported) => {
            "Un lote es JSON: {\"schema\": \"redes.comandos/1\", \"comandos\": [{\"op\": …}, …]} (docs/04 §Lotes)."
        }
        (Some(_), _) => {
            "Nada se escribió: corrija ese comando y envíe el lote entero de nuevo. Los `op` y sus campos están en `redes esquema` (data.comandos_lote)."
        }
        (None, _) => {
            "Nada se escribió: los campos del lote están en `redes esquema` (data.comandos_lote)."
        }
    };
    Envelope::from_error(CMD, &failure.error, hint).with_data(json!({
        "indice": failure.index,
        "op": failure.op,
        "guardado": false,
    }))
}
