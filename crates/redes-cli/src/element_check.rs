//! `redes biblioteca validar --elemento <carpeta> [--estricto]` (F25-01, D131, F25-12): checks a
//! library element against `redes.biblioteca/1` and writes nothing.

use std::path::Path;

use redes_core::api::biblioteca::{ElementCheck, check_element, triangle_cap};
use redes_core::api::{Diagnostic, Envelope, ErrorCode, FuentesDisco, Severity};
use serde_json::json;

pub const CMD: &str = "biblioteca.validar";

const HINT: &str = "Vea docs/28 §5 (contrato redes.biblioteca/1) y §7 (qué se comprueba).";

pub fn validate(folder: &Path, strict: bool) -> Envelope {
    // The identity is read from the folder's own names, so `.` must become them.
    let folder = std::path::absolute(folder).unwrap_or_else(|_| folder.to_path_buf());
    let check = check_element(&FuentesDisco, &folder);
    let mut env = Envelope::ok(CMD).with_data(report(&check, &folder));
    let mut diagnostics = diagnostics(&check);
    if strict {
        diagnostics.extend(strict_failure(&diagnostics));
    }
    if !diagnostics.is_empty() {
        env = env.with_diagnostics(diagnostics);
    }
    env
}

/// With `--estricto`, the error a warning becomes when nothing else failed (F25-12): the official
/// layer enters the package without a single warning.
pub fn strict_failure(diagnostics: &[Diagnostic]) -> Option<Diagnostic> {
    if diagnostics.iter().any(Diagnostic::is_error) {
        return None;
    }
    let warned: Vec<&str> = diagnostics
        .iter()
        .filter(|d| d.severity == Severity::Warning)
        .map(|d| d.code.as_str())
        .collect();
    let first = warned.first()?;
    Some(
        Diagnostic::new(
            ErrorCode::LibraryStrict.as_str(),
            Severity::Error,
            format!(
                "--estricto: {} aviso(s), el primero {first}; en modo estricto un aviso falla",
                warned.len()
            ),
        )
        .hint(HINT),
    )
}

fn report(check: &ElementCheck, folder: &Path) -> serde_json::Value {
    let manifest = check.manifest.as_ref();
    json!({
        "elemento": folder.display().to_string(),
        "manifiesto": check.manifest_path.display().to_string(),
        "estado": check.state(),
        "id": manifest.map(|m| &m.id),
        "version": manifest.map(|m| &m.version),
        "nivel": manifest.map(|m| m.level),
        "licencia": manifest.map(|m| &m.licence),
        "triangulos": {
            "declarados": manifest.map(|m| m.triangles),
            "medidos": check.measured_triangles,
            "tope": manifest.map(|m| triangle_cap(m.level)),
        },
        "despiece": { "estado": check.breakdown_state() },
        "errores": check.errors.len(),
        "avisos": check.warnings.len(),
    })
}

pub fn diagnostics(check: &ElementCheck) -> Vec<Diagnostic> {
    let file = check.manifest_path.display().to_string();
    let errors = check.errors.iter().map(|e| {
        Diagnostic::new(
            e.error.code().as_str(),
            Severity::Error,
            e.error.to_string(),
        )
        .field(&e.field)
        .details(json!({ "archivo": file, "campo": e.field }))
        .hint(HINT)
    });
    let warnings = check.warnings.iter().map(|w| {
        Diagnostic::new(w.code, Severity::Warning, w.message.clone())
            .field(&w.field)
            .details(json!({ "archivo": file, "campo": w.field }))
    });
    errors.chain(warnings).collect()
}
