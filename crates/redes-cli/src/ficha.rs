//! `redes ficha <familia> [subtipo]`: the reference sheet (D20) that covers a family and subtype,
//! with its path and review status, so an agent reads it before choosing a subtype (F20-09).

use std::path::{Path, PathBuf};

use redes_core::envelope::{Diagnostic, Envelope, Severity};
use redes_core::families;
use redes_core::family_sheet::{self, NO_SHEET, SheetIndex};
use serde_json::json;

pub const CMD: &str = "ficha";

pub fn ejecutar(family: &str, subtype: Option<&str>, given_dir: Option<&Path>) -> Envelope {
    match look_up(family, subtype, given_dir) {
        Ok(env) => env,
        Err(diagnostic) => Envelope::fail(CMD, vec![*diagnostic]),
    }
}

fn look_up(
    family: &str,
    subtype: Option<&str>,
    given_dir: Option<&Path>,
) -> Result<Envelope, Box<Diagnostic>> {
    let def = families::family(family).ok_or_else(|| {
        Box::new(
            Diagnostic::new(
                "E_ARG_INVALID",
                Severity::Error,
                format!("familia desconocida: {family}"),
            )
            .hint("`redes esquema` lista las familias del registro."),
        )
    })?;
    if let Some(s) = subtype
        && def.ty(s).is_none()
    {
        return Err(Box::new(
            Diagnostic::new(
                "E_ARG_INVALID",
                Severity::Error,
                format!("subtipo '{s}' no existe en {family}"),
            )
            .hint(format!(
                "`redes esquema --familia {family}` lista sus subtipos."
            )),
        ));
    }
    let dir = sheets_dir(given_dir).ok_or_else(|| {
        Box::new(
            Diagnostic::new(
                "E_IO_NOT_FOUND",
                Severity::Error,
                format!(
                    "no se encontró la carpeta de fichas ({}/{})",
                    family_sheet::SHEETS_DIR,
                    family_sheet::INDEX_FILE
                ),
            )
            .hint("Pase --fichas <carpeta> o ejecute desde el repositorio o el paquete."),
        )
    })?;
    let index = SheetIndex::load(&dir).map_err(sheet_error)?;
    let sheet =
        family_sheet::find_sheet(&dir, family, subtype.unwrap_or(family_sheet::WHOLE_FAMILY))
            .map_err(sheet_error)?;
    let of_family: Vec<_> = index
        .of_family(family)
        .map(|e| json!({ "archivo": e.file, "subtipos": e.subtypes }))
        .collect();
    let (ficha, estado) = match &sheet {
        Some(s) => (
            json!({
                "archivo": s.file,
                "ruta": s.path.display().to_string(),
                "estado": s.status.label(),
                "estado_cabecera": s.status_text,
            }),
            s.status.label(),
        ),
        None => (serde_json::Value::Null, NO_SHEET),
    };
    Ok(Envelope::ok(CMD).with_data(json!({
        "familia": family,
        "subtipo": subtype,
        "ficha": ficha,
        "estado": estado,
        "fichas_de_la_familia": of_family,
    })))
}

/// `--fichas`, else the folder of the package next to the executable or of the repository the
/// command runs in.
fn sheets_dir(given: Option<&Path>) -> Option<PathBuf> {
    if let Some(dir) = given {
        return Some(dir.to_path_buf());
    }
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let starts: Vec<PathBuf> = [exe_dir, std::env::current_dir().ok()]
        .into_iter()
        .flatten()
        .collect();
    family_sheet::sheets_dir_from(&starts)
}

/// A load error of the index or of a sheet, coded by its own prefix (`E_IO_NOT_FOUND: …`).
fn sheet_error(message: String) -> Box<Diagnostic> {
    let code = message
        .split(':')
        .next()
        .filter(|c| c.starts_with("E_"))
        .unwrap_or("E_FMT_PARSE")
        .to_string();
    Box::new(Diagnostic::new(&code, Severity::Error, message))
}
