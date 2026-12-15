//! The commands that create a project instead of opening one: `proyecto nuevo` and the
//! demonstrations (`demo`, `plantilla`, `ciudad`, `cadena`, `catalogo`, `catalogo-total`). They
//! save through the CLI's one `save` (D50).

use std::path::{Path, PathBuf};

use redes_core::api::{self, Envelope, Project, RedesError, journal_identity, redes_err};
use serde_json::json;

use crate::{
    Answer, ProyectoCmd, SaveTo, apply_import, demo_failure, imported_file, io_error, save, slug,
    system_clock,
};

const NEW_PROJECT_CRS_HINT: &str = "Diga el CRS del proyecto con --crs: un código EPSG de la tabla (p. ej. EPSG:32717 para WGS 84 / UTM 17S, EPSG:31977 para SIRGAS 2000 / UTM 17S, EPSG:24877 para PSAD56 / UTM 17S), una cadena PROJ o un WKT. Si no lo sabe, pregunte a quien hizo el diseño. SIRGAS-ECU no tiene código EPSG: confirme con quien lo entregó antes de usar EPSG:31977. TMQ (Quito) solo entra como cadena PROJ o WKT completa que dé el usuario. Lista completa: `redes esquema` (crs.admitidos).";

/// The project's CRS is never assumed (D25): without `--crs` there is no project.
fn declared_project_crs(flag: Option<&str>) -> Result<String, RedesError> {
    let Some(flag) = flag.filter(|f| !f.trim().is_empty()) else {
        return Err(redes_err!(
            Crs,
            "proyecto nuevo necesita --crs: Redes no supone el sistema de coordenadas del proyecto"
        ));
    };
    api::crs::Crs::parse_projected(flag).map(|c| c.id)
}

/// `proyecto nuevo`: an empty project in the declared CRS, written to `salida` or to the name's
/// slug.
pub fn new_project(nombre: &str, crs: Option<&str>, salida: Option<&Path>, dry: bool) -> Answer {
    let crs = match declared_project_crs(crs) {
        Ok(c) => c,
        Err(e) => {
            return Answer::Report(Envelope::from_error(
                "proyecto.nuevo",
                &e,
                NEW_PROJECT_CRS_HINT,
            ));
        }
    };
    let mut p = Project::new(nombre, &crs);
    p.set_journal_user(journal_identity(|k| std::env::var(k).ok()));
    p.set_clock(system_clock());
    let path = salida
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(format!("{}.redes", slug(nombre))));
    if !dry && let Some(failed) = save(&p, SaveTo::New(&path), "proyecto.nuevo") {
        return Answer::AsIs(failed);
    }
    Answer::Report(
        Envelope::ok("proyecto.nuevo")
            .with_project(&p, &path.display().to_string())
            .with_data(
                json!({ "nombre": p.name, "crs": p.crs, "archivo": path.display().to_string() }),
            )
            .with_artifact("proyecto", &path.display().to_string()),
    )
}

/// A demonstration the CLI writes: its command, how it is built and the file it goes to when
/// `--salida` is not given.
pub struct Demo<'a> {
    command: &'static str,
    build: fn() -> Result<Project, RedesError>,
    default_file: &'static str,
    salida: Option<&'a Path>,
}

/// The demonstration `cmd` asks for, if it asks for one.
pub fn demo_of(cmd: &ProyectoCmd) -> Option<Demo<'_>> {
    let (command, build, default_file, salida): (_, fn() -> _, _, _) = match cmd {
        ProyectoCmd::Plantilla { salida } => (
            "proyecto.plantilla",
            api::demos::plantilla,
            "proyecto-nuevo.redes",
            salida,
        ),
        ProyectoCmd::Cadena { salida, .. } => (
            "proyecto.cadena",
            api::demos::cadena,
            "cadena-completa.redes",
            salida,
        ),
        ProyectoCmd::Ciudad { salida } => (
            "proyecto.ciudad",
            api::demos::ciudad,
            "ciudad-san-bartolo.redes",
            salida,
        ),
        ProyectoCmd::CatalogoTotal { salida } => (
            "proyecto.catalogo_total",
            api::demos::catalogo_completo,
            "catalogo-total.redes",
            salida,
        ),
        ProyectoCmd::Catalogo { salida } => (
            "proyecto.catalogo",
            api::demos::catalogo,
            "catalogo.redes",
            salida,
        ),
        ProyectoCmd::Demo { salida } => (
            "proyecto.demo",
            api::demos::project,
            "la-esperanza.redes",
            salida,
        ),
        _ => return None,
    };
    Some(Demo {
        command,
        build,
        default_file,
        salida: salida.as_deref(),
    })
}

/// Builds the demonstration, adds what `proyecto cadena` asks for on top, and writes it.
pub fn write_demo(demo: &Demo, cmd: &ProyectoCmd, dry: bool) -> Answer {
    let nombre = demo.command;
    let mut p = match (demo.build)() {
        Ok(p) => p,
        Err(e) => return Answer::AsIs(demo_failure(nombre, &e)),
    };
    p.set_clock(system_clock());
    let path = demo
        .salida
        .map_or_else(|| PathBuf::from(demo.default_file), Path::to_path_buf);
    if let ProyectoCmd::Cadena {
        superficie_proyectada_sintetica: true,
        ..
    } = cmd
        && let Err(e) = api::demos::add_proposed_surface(&mut p)
    {
        return Answer::AsIs(demo_failure(nombre, &e));
    }
    if let ProyectoCmd::Cadena {
        ortofoto_sintetica: Some(m_px),
        ..
    } = cmd
        && !dry
        && let Err(e) = add_synthetic_orthophoto(&mut p, &path, *m_px)
    {
        return Answer::AsIs(io_error(nombre, &e));
    }
    if !dry && let Some(failed) = save(&p, SaveTo::New(&path), nombre) {
        return Answer::AsIs(failed);
    }
    let (pnd, ok, obs) = p.revision_counts();
    Answer::Report(
        Envelope::ok(nombre)
            .with_project(&p, &path.display().to_string())
            .with_data(json!({
                "nombre": p.name,
                "objetos": p.count(),
                "revision": { "pendientes": pnd, "aprobados": ok, "observados": obs },
                "archivo": path.display().to_string()
            }))
            .with_artifact("proyecto", &path.display().to_string()),
    )
}

/// `proyecto cadena --ortofoto-sintetica`: paints the demo's synthetic orthophoto beside the
/// project and imports it like any delivery, saying it is synthetic.
fn add_synthetic_orthophoto(p: &mut Project, project: &Path, m_px: f64) -> Result<(), RedesError> {
    if !(m_px.is_finite() && m_px > 0.0) {
        return Err(redes_err!(
            ArgInvalid,
            "--ortofoto-sintetica {m_px}: se esperan metros por píxel mayores que 0"
        ));
    }
    let stem = project
        .file_stem()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "proyecto".into());
    let png = project.with_file_name(format!("{stem}.ortofoto-sintetica.png"));
    api::demos::write_synthetic(p, &png, m_px)?;
    let comando = api::Comando::ImportarOrtofoto {
        archivo: imported_file(&png),
        world: None,
        crs: api::importar::SourceCrs {
            crs: Some(p.crs.clone()),
            ..Default::default()
        },
        nota: Some(api::demos::SYNTHETIC_NOTE.into()),
    };
    apply_import(p, comando).map(|_| ())
}
