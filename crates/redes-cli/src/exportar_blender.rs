//! `redes exportar blender`: the project as a Blender scene (F19-01, D75).
//!
//! The core writes the scene text (`redes.escena_blender/1`) and `tools/blender/build_scene.py`
//! builds the `.blend` with Blender without a window, launched like `biblioteca hornear` (D15).
//! The scene text stays next to the `.blend` (`<nombre>.escena.json`): the same project gives the
//! same text. Without Blender nothing is written and the command fails with
//! `E_BLENDER_NO_ENCONTRADO`.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use redes_core::api::biblioteca::Biblioteca;
use redes_core::api::escena_blender::{
    BlenderScene, BlenderSceneRequest, LOCAL_HEIGHTS_WARNING, SCENE_CONTRACT, SCENE_SCRIPT,
    blender_scene,
};
use redes_core::api::{
    Diagnostic, DiskStorage, Envelope, ErrorCode, Project, RedesError, Severity, Storage, redes_err,
};
use serde_json::json;

pub const CMD: &str = "exportar.blender";

/// Where the portable package keeps the recipes, next to `redes.exe` (D23).
const PACKAGED_RECIPES: &str = "tools/blender";
/// The shared driver the scene recipe reads its parameters with.
const DRIVER: &str = "redes_bake.py";
const SCENE_SUFFIX: &str = ".escena.json";

#[derive(clap::Args)]
pub struct BlenderArgs {
    /// El `.blend` que se escribe. Junto a él queda `<nombre>.escena.json`, el texto de la escena
    /// que lee la receta (dos exportaciones del mismo proyecto dan el mismo texto).
    #[arg(long)]
    pub salida: PathBuf,
    /// Código del objeto que mira la cámara «foco»; por defecto, el primer nodo con pieza
    /// horneada o, si no hay, el primer nodo. Un código que no existe: E_ARG_INVALID.
    #[arg(long)]
    pub foco: Option<String>,
    /// Carpeta con `build_scene.py`, su contrato y `redes_bake.py` (por defecto, la del paquete:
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

pub fn run(p: &Project, path: &Path, args: &BlenderArgs, dry: bool) -> Envelope {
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
        ErrorCode::BakeFailed => {
            "Pruebe la receta a mano: blender -b --factory-startup --python-exit-code 1 --python tools/blender/build_scene.py -- <params.json> (params: escena y output)."
        }
        ErrorCode::ArgInvalid => {
            "Use el código de un nodo o tramo del proyecto (redes objeto lista)."
        }
        ErrorCode::IoNotFound => {
            "Indique la carpeta de las recetas con --recetas tools/blender o $REDES_RECETAS."
        }
        _ => "Revise el proyecto, su biblioteca y los permisos de la carpeta de salida.",
    }
}

fn export(p: &Project, path: &Path, args: &BlenderArgs, dry: bool) -> Result<Envelope, RedesError> {
    let library = project_library(p, path)?;
    let req = BlenderSceneRequest {
        library: library.as_ref().map(|(b, dir)| (b, dir.as_path())),
        focus: args.foco.as_deref(),
    };
    let scene = blender_scene(p, &req, &DiskStorage)?;
    let blender = crate::hornear::find_blender(args.blender.as_deref());
    let recipe = scene_recipe(args.recetas.as_deref());
    let scene_file = scene_text_path(&args.salida);
    if dry {
        return Ok(Envelope::ok(CMD)
            .with_data(json!({
                "dry_run": true,
                "salida": args.salida.display().to_string(),
                "escena": scene_file.display().to_string(),
                "bytes_escena": scene.text.len(),
                "blender": blender.map(|b| b.display().to_string()),
                "receta": recipe.map(|r| r.display().to_string()),
                "resumen": scene.summary,
                "origen": origin_json(&scene),
            }))
            .with_diagnostics(local_heights_warning(&scene)));
    }
    let blender = blender.ok_or_else(|| {
        redes_err!(
            BlenderNotFound,
            "exportar blender necesita Blender 5.1 y no se encontró (--blender, $REDES_BLENDER, instalación estándar o PATH)"
        )
    })?;
    let recipe = recipe.ok_or_else(|| {
        redes_err!(
            IoNotFound,
            "no se encontró {SCENE_SCRIPT} con {SCENE_CONTRACT} y {DRIVER} (--recetas o tools/blender junto a redes.exe)"
        )
    })?;
    DiskStorage
        .write(&scene_file, scene.text.as_bytes())
        .map_err(|e| RedesError::io_at(&scene_file, &e))?;
    let seconds = build_blend(&blender, &recipe, &scene_file, &args.salida)?;
    Ok(Envelope::ok(CMD)
        .with_data(report(&scene, args, &scene_file, &blender, seconds))
        .with_diagnostics(local_heights_warning(&scene)))
}

/// The origin the scene's coordinates start from (D95), so nobody reads a Blender Z as a height.
fn origin_json(scene: &BlenderScene) -> serde_json::Value {
    scene.local.as_ref().map_or(
        serde_json::Value::Null,
        |l| json!({ "e": l.origen[0], "n": l.origen[1], "z": l.origen[2] }),
    )
}

fn local_heights_warning(scene: &BlenderScene) -> Vec<Diagnostic> {
    scene
        .local
        .iter()
        .map(|l| {
            Diagnostic::new(LOCAL_HEIGHTS_WARNING, Severity::Warning, l.aviso.clone()).hint(
                "En Blender, sume redes_origen (E, N, Z) de la escena para volver a coordenadas del proyecto; el texto LEEME y el vacío «Coordenadas locales» de «cámaras y luz» lo repiten.",
            )
        })
        .collect()
}

fn report(
    scene: &BlenderScene,
    args: &BlenderArgs,
    scene_file: &Path,
    blender: &Path,
    seconds: f64,
) -> serde_json::Value {
    json!({
        "salida": args.salida.display().to_string(),
        "escena": scene_file.display().to_string(),
        "bytes_escena": scene.text.len(),
        "blender": blender.display().to_string(),
        "segundos_blender": (seconds * 1000.0).round() / 1000.0,
        "resumen": scene.summary,
        "origen": origin_json(scene),
    })
}

/// The project's library manifest and its folder as an absolute path, so Blender finds every
/// `.glb` wherever it runs from. A manifest the project names and cannot be read is an error.
pub(crate) fn project_library(
    p: &Project,
    path: &Path,
) -> Result<Option<(Biblioteca, PathBuf)>, RedesError> {
    let Some(name) = p.biblioteca.as_ref() else {
        return Ok(None);
    };
    let manifest = path.parent().unwrap_or(Path::new(".")).join(name);
    let library = Biblioteca::cargar(&manifest)?;
    let folder = manifest.parent().unwrap_or(Path::new("."));
    let folder = std::path::absolute(folder).map_err(|e| RedesError::io_at(folder, &e))?;
    Ok(Some((library, folder)))
}

/// `build_scene.py` in `--recetas`, else in the package next to the executable, with its
/// contract and the shared driver beside it.
fn scene_recipe(given: Option<&Path>) -> Option<PathBuf> {
    let packaged = std::env::current_exe()
        .ok()
        .and_then(|exe| Some(exe.parent()?.join(PACKAGED_RECIPES)));
    [given.map(Path::to_path_buf), packaged]
        .into_iter()
        .flatten()
        .find(|dir| {
            [SCENE_SCRIPT, SCENE_CONTRACT, DRIVER]
                .iter()
                .all(|f| dir.join(f).is_file())
        })
        .map(|dir| dir.join(SCENE_SCRIPT))
}

/// `x.blend` → `x.escena.json`, beside it.
fn scene_text_path(blend: &Path) -> PathBuf {
    let stem = blend
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "escena".into());
    blend.with_file_name(format!("{stem}{SCENE_SUFFIX}"))
}

/// Runs the recipe into a file beside the output and renames it in, so a failed run leaves the
/// previous `.blend` as it was. Returns Blender's seconds.
fn build_blend(
    blender: &Path,
    recipe: &Path,
    scene_file: &Path,
    blend: &Path,
) -> Result<f64, RedesError> {
    let staged = blend.with_extension(format!("tmp.{}.blend", std::process::id()));
    let params = blend.with_extension(format!("params.{}.json", std::process::id()));
    let job = json!({
        "escena": absolute(scene_file).display().to_string(),
        "output": absolute(&staged).display().to_string(),
    });
    DiskStorage
        .write(&params, job.to_string().as_bytes())
        .map_err(|e| RedesError::io_at(&params, &e))?;
    let t0 = Instant::now();
    let run = Command::new(blender)
        .args([
            "-b",
            "--factory-startup",
            "--python-exit-code",
            "1",
            "--python",
        ])
        .arg(recipe)
        .arg("--")
        .arg(absolute(&params))
        .output();
    let seconds = t0.elapsed().as_secs_f64();
    let _ = std::fs::remove_file(&params);
    let failure = match &run {
        Err(e) => Some(e.to_string()),
        Ok(out) if !out.status.success() || !staged.is_file() => {
            Some(tail(&out.stderr, &out.stdout))
        }
        Ok(_) => None,
    };
    if let Some(why) = failure {
        let _ = std::fs::remove_file(&staged);
        return Err(redes_err!(BakeFailed, "exportar blender: {why}"));
    }
    std::fs::rename(&staged, blend).map_err(|e| RedesError::io_at(blend, &e))?;
    Ok(seconds)
}

pub(crate) fn tail(stderr: &[u8], stdout: &[u8]) -> String {
    let text = String::from_utf8_lossy(if stderr.is_empty() { stdout } else { stderr });
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(6)..].join(" | ")
}

pub(crate) fn absolute(path: &Path) -> PathBuf {
    std::path::absolute(path).unwrap_or_else(|_| path.to_path_buf())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_scene_text_goes_beside_the_blend() {
        assert_eq!(
            scene_text_path(Path::new("out/x/cadena.blend")),
            Path::new("out/x/cadena.escena.json")
        );
    }
}
