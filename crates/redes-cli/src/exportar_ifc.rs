//! `redes exportar ifc`: the project as IFC 4.3 for Bonsai (F19-02, D77).
//!
//! The core writes the text (`redes.escena_ifc/1`: the Blender scene of `exportar blender` plus
//! the IFC class of each object, the systems and the georeference) and
//! `tools/blender/export_ifc.py` writes the `.ifc` with IfcOpenShell inside Blender without a
//! window: Blender reads the baked `.glb` pieces, IfcOpenShell writes and reads back the file. The
//! text stays next to the `.ifc` (`<nombre>.ifc.json`). Without Blender, or without IfcOpenShell
//! in its Python, nothing is written.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use redes_core::api::escena_blender::BlenderSceneRequest;
use redes_core::api::ifc::{
    IFC_CONTRACT, IFC_SCRIPT, IfcScene, UNREADABLE_STAGE_WARNING, ifc_scene,
};
use redes_core::api::{
    Diagnostic, DiskStorage, Envelope, ErrorCode, Project, RedesError, Severity, Storage, redes_err,
};
use serde_json::json;

use crate::exportar_blender::{absolute, project_library, tail};

pub const CMD: &str = "exportar.ifc";

/// Where the portable package keeps the recipes, next to `redes.exe` (D23).
const PACKAGED_RECIPES: &str = "tools/blender";
const DRIVER: &str = "redes_bake.py";
const TEXT_SUFFIX: &str = ".ifc.json";
/// What `export_ifc.py` prints when Blender's Python cannot import IfcOpenShell.
const MISSING_MARKER: &str = "REDES_SIN_IFCOPENSHELL";

#[derive(clap::Args)]
pub struct IfcArgs {
    /// El `.ifc` (IFC 4.3) que se escribe. Junto a él queda `<nombre>.ifc.json`, el texto que lee
    /// el guion (dos exportaciones del mismo proyecto dan el mismo texto).
    #[arg(long)]
    pub salida: PathBuf,
    /// Carpeta donde buscar IfcOpenShell antes que en el Python de Blender (donde lo instala la
    /// extensión Bonsai); p. ej. una instalada con `pip install --target <carpeta> ifcopenshell`
    /// para el Python de la versión de Blender.
    #[arg(long, env = "REDES_IFCOPENSHELL")]
    pub ifcopenshell: Option<PathBuf>,
    /// Carpeta con `export_ifc.py`, su contrato y `redes_bake.py` (por defecto, la del paquete:
    /// `tools/blender/` junto a `redes.exe`).
    #[arg(long, env = "REDES_RECETAS")]
    pub recetas: Option<PathBuf>,
    /// Ejecutable de Blender 5.1; por defecto, la instalación estándar o el PATH.
    #[arg(long, env = "REDES_BLENDER")]
    pub blender: Option<PathBuf>,
}

/// `exportar::export` has no project folder; `run_on_project` sends this command here first.
pub fn dispatch_bug() -> Envelope {
    Envelope::from_error(
        CMD,
        &redes_err!(Internal, "{CMD} no se despacha sin la carpeta del proyecto"),
        "",
    )
}

pub fn run(p: &Project, path: &Path, args: &IfcArgs, dry: bool) -> Envelope {
    match export(p, path, args, dry) {
        Ok(env) => env,
        Err(e) => Envelope::from_error(CMD, &e, hint(e.code())),
    }
}

fn hint(code: ErrorCode) -> &'static str {
    match code {
        ErrorCode::BlenderNotFound => {
            "Instale Blender 5.1 o indíquelo con --blender / $REDES_BLENDER. No se escribió nada."
        }
        ErrorCode::IfcOpenShellNotFound => {
            "Instale la extensión Bonsai en Blender 5.1 (trae IfcOpenShell) o indique una carpeta con IfcOpenShell para su Python con --ifcopenshell / $REDES_IFCOPENSHELL. No se escribió nada."
        }
        ErrorCode::BakeFailed => {
            "Pruebe el guion a mano: blender -b --factory-startup --python-exit-code 1 --python tools/blender/export_ifc.py -- <params.json> (params: escena, ifcopenshell, resumen y output)."
        }
        ErrorCode::Crs => {
            "Declare el CRS del proyecto (EPSG, PROJ o WKT): el IFC no se georreferencia con uno supuesto."
        }
        ErrorCode::IoNotFound => {
            "Indique la carpeta de las recetas con --recetas tools/blender o $REDES_RECETAS."
        }
        _ => "Revise el proyecto, su biblioteca y los permisos de la carpeta de salida.",
    }
}

fn export(p: &Project, path: &Path, args: &IfcArgs, dry: bool) -> Result<Envelope, RedesError> {
    let library = project_library(p, path)?;
    let req = BlenderSceneRequest {
        library: library.as_ref().map(|(b, dir)| (b, dir.as_path())),
        focus: None,
    };
    let model = ifc_scene(p, &req, &DiskStorage)?;
    let blender = crate::hornear::find_blender(args.blender.as_deref());
    let recipe = ifc_recipe(args.recetas.as_deref());
    let text_file = ifc_text_path(&args.salida);
    if dry {
        return Ok(Envelope::ok(CMD)
            .with_data(json!({
                "dry_run": true,
                "salida": args.salida.display().to_string(),
                "texto": text_file.display().to_string(),
                "bytes_texto": model.text.len(),
                "blender": blender.map(|b| b.display().to_string()),
                "receta": recipe.map(|r| r.display().to_string()),
                "resumen": model.summary,
            }))
            .with_diagnostics(unreadable_stage_warnings(&model)));
    }
    let blender = blender.ok_or_else(|| {
        redes_err!(
            BlenderNotFound,
            "exportar ifc necesita Blender 5.1 (lee las piezas .glb y lleva IfcOpenShell con Bonsai) y no se encontró (--blender, $REDES_BLENDER, instalación estándar o PATH)"
        )
    })?;
    let recipe = recipe.ok_or_else(|| {
        redes_err!(
            IoNotFound,
            "no se encontró {IFC_SCRIPT} con {IFC_CONTRACT} y {DRIVER} (--recetas o tools/blender junto a redes.exe)"
        )
    })?;
    DiskStorage
        .write(&text_file, model.text.as_bytes())
        .map_err(|e| RedesError::io_at(&text_file, &e))?;
    let job = IfcJob {
        blender: &blender,
        recipe: &recipe,
        text: &text_file,
        ifc: &args.salida,
        ifcopenshell: args.ifcopenshell.as_deref(),
    };
    let written = match write_ifc(&job) {
        Ok(written) => written,
        Err(e) => {
            let _ = std::fs::remove_file(&text_file);
            return Err(e);
        }
    };
    Ok(Envelope::ok(CMD)
        .with_data(report(&model, args, &text_file, &blender, &written))
        .with_diagnostics(unreadable_stage_warnings(&model)))
}

/// One warning per object whose stage cannot be read (D146): it went out in no stage group.
fn unreadable_stage_warnings(model: &IfcScene) -> Vec<Diagnostic> {
    model
        .summary
        .etapa_ilegible
        .iter()
        .map(|u| {
            Diagnostic::new(
                UNREADABLE_STAGE_WARNING,
                Severity::Warning,
                format!(
                    "{} {}: la etapa «{}» no es texto ni un entero; se exporta fuera de todo grupo de etapa",
                    u.clase, u.codigo, u.valor
                ),
            )
            .at(u.id, &u.codigo)
            .hint("Pida al proyectista la etapa como texto o entero y vuelva a importar la entrega; Redes no la redondea ni la adivina.")
        })
        .collect()
}

fn report(
    model: &IfcScene,
    args: &IfcArgs,
    text_file: &Path,
    blender: &Path,
    written: &Written,
) -> serde_json::Value {
    json!({
        "salida": args.salida.display().to_string(),
        "texto": text_file.display().to_string(),
        "bytes_texto": model.text.len(),
        "blender": blender.display().to_string(),
        "segundos_blender": (written.seconds * 1000.0).round() / 1000.0,
        "resumen": model.summary,
        "releido": written.read_back,
    })
}

/// `export_ifc.py` in `--recetas`, else in the package next to the executable, with its contract
/// and the shared driver beside it.
fn ifc_recipe(given: Option<&Path>) -> Option<PathBuf> {
    let packaged = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(PACKAGED_RECIPES)));
    [given.map(Path::to_path_buf), packaged]
        .into_iter()
        .flatten()
        .find(|dir| {
            [IFC_SCRIPT, IFC_CONTRACT, DRIVER]
                .iter()
                .all(|f| dir.join(f).is_file())
        })
        .map(|dir| dir.join(IFC_SCRIPT))
}

/// `x.ifc` → `x.ifc.json`, beside it.
fn ifc_text_path(ifc: &Path) -> PathBuf {
    let stem = ifc
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "modelo".into());
    ifc.with_file_name(format!("{stem}{TEXT_SUFFIX}"))
}

struct IfcJob<'a> {
    blender: &'a Path,
    recipe: &'a Path,
    text: &'a Path,
    ifc: &'a Path,
    ifcopenshell: Option<&'a Path>,
}

struct Written {
    seconds: f64,
    /// What IfcOpenShell read back from the written file.
    read_back: serde_json::Value,
}

/// Runs the script into a file beside the output and renames it in, so a failed run leaves the
/// previous `.ifc` as it was.
fn write_ifc(job: &IfcJob) -> Result<Written, RedesError> {
    let pid = std::process::id();
    let staged = job.ifc.with_extension(format!("tmp.{pid}.ifc"));
    let params = job.ifc.with_extension(format!("params.{pid}.json"));
    let summary = job.ifc.with_extension(format!("resumen.{pid}.json"));
    let params_json = json!({
        "escena": absolute(job.text).display().to_string(),
        "ifcopenshell": job.ifcopenshell.map(|f| absolute(f).display().to_string()).unwrap_or_default(),
        "resumen": absolute(&summary).display().to_string(),
        "output": absolute(&staged).display().to_string(),
    });
    DiskStorage
        .write(&params, params_json.to_string().as_bytes())
        .map_err(|e| RedesError::io_at(&params, &e))?;
    let t0 = Instant::now();
    let run = Command::new(job.blender)
        .args([
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(job.recipe)
        .arg("--")
        .arg(absolute(&params))
        .output();
    let seconds = t0.elapsed().as_secs_f64();
    let _ = std::fs::remove_file(&params);
    let read_back = std::fs::read(&summary)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Value>(&b).ok());
    let _ = std::fs::remove_file(&summary);
    let failure = run_failure(&run, &staged, read_back.is_some());
    if let Some(e) = failure {
        let _ = std::fs::remove_file(&staged);
        return Err(e);
    }
    std::fs::rename(&staged, job.ifc).map_err(|e| RedesError::io_at(job.ifc, &e))?;
    Ok(Written {
        seconds,
        read_back: read_back.unwrap_or_default(),
    })
}

/// Why the run did not leave a `.ifc` and its summary, if it did not.
fn run_failure(
    run: &std::io::Result<std::process::Output>,
    staged: &Path,
    has_summary: bool,
) -> Option<RedesError> {
    let out = match run {
        Err(e) => return Some(redes_err!(BakeFailed, "exportar ifc: {e}")),
        Ok(out) => out,
    };
    let said = |marker: &str| {
        [&out.stdout, &out.stderr]
            .iter()
            .any(|s| String::from_utf8_lossy(s).contains(marker))
    };
    if said(MISSING_MARKER) {
        return Some(redes_err!(
            IfcOpenShellNotFound,
            "exportar ifc: el Python de Blender no importa IfcOpenShell (ni la extensión Bonsai ni --ifcopenshell / $REDES_IFCOPENSHELL)"
        ));
    }
    if !out.status.success() || !staged.is_file() || !has_summary {
        return Some(redes_err!(
            BakeFailed,
            "exportar ifc: {}",
            tail(&out.stderr, &out.stdout)
        ));
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_text_goes_beside_the_ifc() {
        assert_eq!(
            ifc_text_path(Path::new("out/x/cadena.ifc")),
            Path::new("out/x/cadena.ifc.json")
        );
    }
}
