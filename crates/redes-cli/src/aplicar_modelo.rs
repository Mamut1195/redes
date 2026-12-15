//! `redes biblioteca aplicar`: a library model for some objects, through the change channel
//! (`asignar_modelo`, F15-14e). The pipes are drawn entering the model's ports; their vertices
//! stay as designed (D46 P1).

use std::path::{Path, PathBuf};

use redes_core::api::{self, Comando, Envelope, Project, RedesError};
use serde_json::json;

use crate::round;

pub const CMD: &str = "biblioteca.aplicar";

/// What the command line asks for.
pub struct Pedido<'a> {
    pub modelo: &'a str,
    pub codigos: &'a [String],
    pub familia: Option<&'a str>,
    pub subtipo: Option<&'a str>,
    /// The folder of `biblioteca.json`; the project's own by default.
    pub carpeta: Option<&'a Path>,
}

pub fn ejecutar(work: &mut Project, project_path: &Path, pedido: &Pedido, dry: bool) -> Envelope {
    let project_dir = absolute(api::folder_of(project_path));
    let manifest = pedido
        .carpeta
        .map_or_else(|| project_dir.clone(), absolute)
        .join("biblioteca.json");
    let comando = Comando::AsignarModelo {
        modelo: Some(pedido.modelo.to_string()),
        codigos: pedido.codigos.to_vec(),
        familia: pedido.familia.map(str::to_string),
        subtipo: pedido.subtipo.map(str::to_string),
        biblioteca: as_the_project_records_it(&manifest, &project_dir),
    };
    let fuentes = api::FuentesEnCarpeta::new(&api::FuentesDisco, &project_dir);
    match api::aplicar_con(work, comando, &fuentes) {
        Ok(efecto) => report(work, project_path, &manifest, pedido, &efecto, dry),
        Err(e) => Envelope::from_error(CMD, &e, hint(&e)),
    }
}

fn report(
    work: &Project,
    project_path: &Path,
    manifest: &Path,
    pedido: &Pedido,
    efecto: &api::Efecto,
    dry: bool,
) -> Envelope {
    // What the `.glb` measures, as the manifest records it.
    let piece = api::biblioteca::Biblioteca::cargar(manifest)
        .ok()
        .and_then(|b| b.piezas.into_iter().find(|x| x.id == pedido.modelo));
    let shown = project_path.display().to_string();
    Envelope::ok(CMD)
        .with_project(work, &shown)
        .with_data(json!({
            "modelo": pedido.modelo,
            "codigos": efecto.codigos,
            "familia": pedido.familia,
            "subtipo": pedido.subtipo,
            "aplicados": efecto.aplicados.unwrap_or(0),
            "conservados_por_otra_fuente": efecto.conservados_por_otra_fuente,
            "volumen_m3": piece.as_ref().and_then(|p| p.volumen_m3).map(|v| round(v, 4)),
            "area_m2": piece.as_ref().and_then(|p| p.area_m2).map(|v| round(v, 3)),
            "guardado": !dry,
        }))
        .with_artifact("proyecto", &shown)
}

fn hint(e: &RedesError) -> &'static str {
    match e.code() {
        api::ErrorCode::IoNotFound => {
            "No hay biblioteca.json en esa carpeta: importe la pieza con `redes biblioteca importar` o indique --carpeta."
        }
        api::ErrorCode::StateNotFound => {
            "Revise el código del objeto o el id de la pieza (`redes biblioteca lista`)."
        }
        api::ErrorCode::ProjectPathOutside => LIBRARY_OUTSIDE_HINT,
        _ => {
            "Indique --codigo o --familia (con --subtipo si hace falta) y una pieza de esa familia."
        }
    }
}

/// What to do when the library would sit outside the project's folder (audit SEG-02).
pub(crate) const LIBRARY_OUTSIDE_HINT: &str = "--carpeta debe quedar dentro de la carpeta del proyecto (el .redes solo cita rutas relativas a ella): copie allí la biblioteca u omita --carpeta para usar la del proyecto.";

/// A folder as an absolute path, so the manifest can be put relative to the project's.
pub(crate) fn absolute(dir: &Path) -> PathBuf {
    let dir = if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    };
    std::path::absolute(dir).unwrap_or_else(|_| dir.to_path_buf())
}

/// The manifest relative to the project's folder, with `/`, as the project records its library.
/// One outside that folder is given as it is, for the channel to refuse it (`E_PROJ_RUTA_FUERA`).
pub(crate) fn as_the_project_records_it(manifest: &Path, project_dir: &Path) -> String {
    manifest
        .strip_prefix(project_dir)
        .unwrap_or(manifest)
        .to_string_lossy()
        .replace('\\', "/")
}
