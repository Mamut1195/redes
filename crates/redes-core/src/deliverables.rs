//! What the review hands out, written the same way from the CLI and from the app (F18-02): the
//! record (`acta`), the glTF, the quantities CSV, any export text, and the reimport command. Each
//! caller only picks the path and tells the result; the file and the error come from here.

use std::path::Path;

use crate::acta::Acta;
use crate::base::{Comando, DeliveryFormat, ImportedFile, SourceCrs};
use crate::cantidades::{self, Fila};
use crate::diff::Opciones;
use crate::error::RedesError;
use crate::export::{
    ExportScope, ProfileExport, ProfileScales, ProfilesWritten, collectors, export_profiles_as,
};
use crate::gltf::{self, OpcionesGltf};
use crate::model::Project;
use crate::storage::{DiskStorage, Storage};

/// Writes `bytes` as the whole of `path` on the disk, creating its folder; the error names the
/// path (`E_IO_*` by what the system answered).
pub fn write_file(path: &Path, bytes: &[u8]) -> Result<(), RedesError> {
    DiskStorage
        .write(path, bytes)
        .map_err(|e| RedesError::io_at(path, &e))
}

/// The two forms of the record: CSV for Excel, HTML to print.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ActaFormat {
    Csv,
    Html,
}

impl ActaFormat {
    /// `csv` or `html` (also `htm`), as `--formato` or an extension says it.
    pub fn parse(name: &str) -> Option<ActaFormat> {
        match name.to_lowercase().as_str() {
            "csv" => Some(ActaFormat::Csv),
            "html" | "htm" => Some(ActaFormat::Html),
            _ => None,
        }
    }

    pub fn key(self) -> &'static str {
        match self {
            ActaFormat::Csv => "csv",
            ActaFormat::Html => "html",
        }
    }

    pub fn text(self, acta: &Acta) -> String {
        match self {
            ActaFormat::Csv => acta.a_csv(),
            ActaFormat::Html => acta.a_html(),
        }
    }
}

/// The record of `p` issued now, by the project's clock.
pub fn acta_now(p: &Project) -> Acta {
    Acta::de(p, p.clock().utc_timestamp())
}

/// Issues the record of `p` and writes it at `path` in `format`.
pub fn write_acta(p: &Project, path: &Path, format: ActaFormat) -> Result<Acta, RedesError> {
    let acta = acta_now(p);
    write_file(path, format.text(&acta).as_bytes())?;
    Ok(acta)
}

/// What a glTF export wrote.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GlbWritten {
    pub bytes: usize,
    pub primitives: usize,
}

/// The `.glb` of `p`, or why it does not fit (`E_IO_TOO_LARGE`).
pub fn glb_bytes(p: &Project, opts: OpcionesGltf) -> Result<Vec<u8>, RedesError> {
    gltf::exportar_glb(p, opts).map_err(|e| crate::redes_err!(IoTooLarge, "{e}"))
}

/// Writes the `.glb` of `p` at `path`.
pub fn write_glb(p: &Project, path: &Path, opts: OpcionesGltf) -> Result<GlbWritten, RedesError> {
    let bytes = glb_bytes(p, opts)?;
    write_file(path, &bytes)?;
    Ok(GlbWritten {
        bytes: bytes.len(),
        primitives: gltf::contar_primitivas(p, opts.con_terreno),
    })
}

/// The group every quantity group goes in (`redes cantidades` without `--grupo`).
pub const ALL_QUANTITIES: &str = "todo";

/// The quantity rows of `group` (`familia`, `longitud`, `volumen`, `area`, `peso`), or of every
/// group with `todo` or nothing.
pub fn quantity_rows(p: &Project, group: &str) -> Vec<Fila> {
    let all = group == ALL_QUANTITIES || group.is_empty();
    let mut rows = Vec::new();
    if all || group == "familia" {
        rows.extend(cantidades::por_familia(p));
    }
    if all || group == "longitud" || group == "longitudes" {
        rows.extend(cantidades::longitudes(p));
    }
    if takes_declared_measures(group) {
        rows.extend(cantidades::de_modelos(p));
    }
    if all || group == "peso" {
        rows.extend(cantidades::pesos(p));
    }
    rows
}

/// Whether `group` takes the declared volumes and areas: they come together, so `volumen` and
/// `area` give both.
fn takes_declared_measures(group: &str) -> bool {
    group == ALL_QUANTITIES || group.is_empty() || group == "volumen" || group == "area"
}

/// The declared volumes and areas of `group` that are not added, with why: the same ones whose
/// rows [`quantity_rows`] gives (audit ING-10).
pub fn unreadable_measures(p: &Project, group: &str) -> Vec<(String, &'static str, &'static str)> {
    if takes_declared_measures(group) {
        cantidades::medidas_ilegibles(p)
    } else {
        Vec::new()
    }
}

/// Writes the CSV of the quantity rows of `group` at `path`.
pub fn write_quantities_csv(p: &Project, path: &Path, group: &str) -> Result<usize, RedesError> {
    let rows = quantity_rows(p, group);
    write_file(path, cantidades::a_csv(&rows).as_bytes())?;
    Ok(rows.len())
}

/// The ground is sampled every this many metres between manholes in a profile export, unless
/// asked otherwise (`exportar perfiles --paso`).
pub const DEFAULT_PROFILE_STEP_M: f64 = 5.0;

/// Writes the profiles of every collector and main of `p` (`exportar perfiles --todos` with its
/// default scales, spacing and step) at `path`; a project without one is refused
/// (`E_ARG_INVALID`).
pub fn write_all_profiles(p: &Project, path: &Path) -> Result<ProfilesWritten, RedesError> {
    let runs = collectors(p, &ExportScope::default())?;
    if runs.is_empty() {
        return Err(crate::redes_err!(
            ArgInvalid,
            "el proyecto no tiene ningún colector ni conducción que perfilar"
        ));
    }
    let scales = ProfileScales::default();
    let req = ProfileExport {
        runs: &runs,
        scales,
        spacing_m: scales.default_spacing(),
        step_m: DEFAULT_PROFILE_STEP_M,
    };
    export_profiles_as(p, path, &req)
}

/// The command that reimports the delivery at `archivo` over the project (D9): the same one
/// `importar reimportar` and the app send through the change channel.
pub fn reimport_command(
    archivo: ImportedFile,
    formato: DeliveryFormat,
    aceptar_bajas: bool,
    op: &Opciones,
    crs: SourceCrs,
    sin_terrazas: bool,
) -> Comando {
    Comando::Reimportar {
        archivo,
        formato,
        aceptar_bajas,
        tolerancia_pos: op.tolerancia_pos,
        tolerancia_cota: op.tolerancia_cota,
        crs,
        sin_terrazas,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_record_format_is_read_from_its_name_or_extension() {
        assert_eq!(ActaFormat::parse("CSV"), Some(ActaFormat::Csv));
        assert_eq!(ActaFormat::parse("htm"), Some(ActaFormat::Html));
        assert_eq!(ActaFormat::parse("pdf"), None);
        assert_eq!(ActaFormat::Html.key(), "html");
    }
}
