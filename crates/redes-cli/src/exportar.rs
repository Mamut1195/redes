//! `redes exportar`: salida hacia CAD (DXF), SIG (GeoJSON) y visores 3D (glTF).

use std::path::{Path, PathBuf};

use clap::Subcommand;
use redes_core::api::terreno::curvas::{ContourSettings, MIN_INTERVAL_M};
use redes_core::api::{self, Diagnostic, Envelope, Project, RedesError, Severity, redes_err};
use serde_json::json;

use crate::io_error;

/// The CRS an export is written in, when it is not the project's (F21-10).
#[derive(clap::Args, Clone, Default)]
pub struct TargetCrsArgs {
    /// CRS de la salida: código EPSG, cadena PROJ o WKT; por defecto, el del proyecto.
    #[arg(long)]
    crs: Option<String>,
    /// Transformación de datum publicada (EPSG:3990…), obligatoria hacia o desde PSAD56.
    #[arg(long, requires = "crs")]
    transformacion: Option<String>,
}

#[derive(Subcommand)]
pub enum ExportarCmd {
    /// DXF con una capa por familia (para el detallado en CAD). Con --crs, en otro CRS proyectado.
    Dxf {
        #[arg(long)]
        salida: PathBuf,
        /// Entrega solo los objetos aprobados.
        #[arg(long)]
        solo_aprobados: bool,
        #[command(flatten)]
        crs: TargetCrsArgs,
        /// Añade las curvas de nivel del terreno a este intervalo en metros (capas
        /// CURVAS_MAESTRAS y CURVAS_INTERMEDIAS, polilíneas 3D a su cota). Solo presentación (D21).
        #[arg(long)]
        curvas: Option<f64>,
        /// Cada cuántas curvas va una maestra (con --curvas).
        #[arg(long, default_value_t = 5)]
        curvas_maestra: u32,
    },
    /// GeoJSON con los datos importados como propiedades. Admite un CRS geográfico (--crs
    /// EPSG:4326: longitud y latitud en grados); las longitudes siguen en metros del proyecto.
    Geojson {
        #[arg(long)]
        salida: PathBuf,
        #[command(flatten)]
        crs: TargetCrsArgs,
    },
    /// glTF binario (.glb) para verlo en Blender, three.js o cualquier visor estándar.
    Gltf {
        #[arg(long)]
        salida: PathBuf,
        /// No incluir el terreno.
        #[arg(long)]
        sin_terreno: bool,
    },
}

impl ExportarCmd {
    pub fn id(&self) -> &'static str {
        match self {
            ExportarCmd::Dxf { .. } => "exportar.dxf",
            ExportarCmd::Geojson { .. } => "exportar.geojson",
            ExportarCmd::Gltf { .. } => "exportar.gltf",
        }
    }
}

pub fn export(p: &Project, cmd: ExportarCmd, dry: bool) -> Envelope {
    match cmd {
        ExportarCmd::Dxf {
            salida,
            solo_aprobados,
            crs,
            curvas,
            curvas_maestra,
        } => export_dxf(
            p,
            &DxfRequest {
                salida: &salida,
                solo_aprobados,
                crs: &crs,
                curvas,
                curvas_maestra,
            },
            dry,
        ),
        ExportarCmd::Gltf {
            salida,
            sin_terreno,
        } => export_gltf(p, &salida, sin_terreno, dry),
        ExportarCmd::Geojson { salida, crs } => export_geojson(p, &salida, &crs, dry),
    }
}

/// What `exportar dxf` was asked for.
struct DxfRequest<'a> {
    salida: &'a Path,
    solo_aprobados: bool,
    crs: &'a TargetCrsArgs,
    curvas: Option<f64>,
    curvas_maestra: u32,
}

/// The output CRS and, when the export moves the coordinates, the reprojection's description.
struct OutputCrs {
    reprojection: Option<api::crs::Reprojection>,
    id: String,
    description: Option<String>,
}

impl OutputCrs {
    fn asked(
        p: &Project,
        args: &TargetCrsArgs,
        projected_only: bool,
    ) -> Result<OutputCrs, RedesError> {
        let reprojection = export_target(p, args, projected_only)?;
        Ok(OutputCrs {
            id: reprojection
                .as_ref()
                .map_or(p.crs.clone(), |r| r.target.id.clone()),
            description: reprojection
                .as_ref()
                .and_then(|r| (!r.is_identity()).then(|| r.description.clone())),
            reprojection,
        })
    }
}

/// The reprojection an export asks for with `--crs`; `None` keeps the project's CRS.
fn export_target(
    p: &Project,
    args: &TargetCrsArgs,
    projected_only: bool,
) -> Result<Option<api::crs::Reprojection>, RedesError> {
    let Some(asked) = &args.crs else {
        return Ok(None);
    };
    api::crs::export_reprojection(
        &p.crs,
        asked,
        args.transformacion.as_deref(),
        projected_only,
    )
    .map(Some)
}

fn crs_failure(command: &str, e: &RedesError) -> Envelope {
    Envelope::from_error(command, e, crate::CRS_HINT)
}

fn export_dxf(p: &Project, req: &DxfRequest, dry: bool) -> Envelope {
    let out = match OutputCrs::asked(p, req.crs, true) {
        Ok(out) => out,
        Err(e) => return crs_failure("exportar.dxf", &e),
    };
    if let Some(refused) = contour_refusal(p, req.curvas) {
        return Envelope::fail("exportar.dxf", vec![refused]);
    }
    let contours = contour_settings(req.curvas, req.curvas_maestra);
    let salida = req.salida.display().to_string();
    if dry {
        return Envelope::ok("exportar.dxf").with_data(json!({
            "dry_run": true,
            "salida": salida,
            "solo_aprobados": req.solo_aprobados,
            "crs": out.id,
            "reproyeccion": out.description,
            "curvas_intervalo_m": req.curvas,
        }));
    }
    let to = out.reprojection.as_ref();
    let written = match &contours {
        Some(c) => {
            api::exportar::export_dxf_with_contours(p, req.salida, req.solo_aprobados, to, c)
                .map(|(n, lines)| (n, Some(lines)))
        }
        None => {
            api::exportar::export_dxf_in(p, req.salida, req.solo_aprobados, to).map(|n| (n, None))
        }
    };
    match written {
        Ok((n, lines)) => Envelope::ok("exportar.dxf")
            .with_data(json!({
                "salida": salida,
                "entidades": n,
                "curvas": lines.map(|l| json!({
                    "lineas": l,
                    "intervalo_m": req.curvas,
                    "maestra_cada": req.curvas_maestra,
                    "capas": [api::exportar::CONTOUR_INDEX_LAYER, api::exportar::CONTOUR_INTERMEDIATE_LAYER],
                })),
                "capas": "una por familia",
                "crs": out.id,
                "reproyeccion": out.description,
                "solo_aprobados": req.solo_aprobados,
                "omitidos": left_out(p, req.solo_aprobados),
            }))
            .with_artifact("dxf", &salida),
        Err(e) => io_error("exportar.dxf", &e),
    }
}

/// The objects a delivery of only the approved ones leaves out: the pending and the observed.
fn left_out(p: &Project, solo_aprobados: bool) -> serde_json::Value {
    if solo_aprobados {
        let (pend, _, obs) = api::revision_summary(p);
        json!(pend + obs)
    } else {
        json!(0)
    }
}

/// Why `--curvas` is refused, if it is: the interval goes in metres from [`MIN_INTERVAL_M`], and
/// the project needs terrain.
fn contour_refusal(p: &Project, curvas: Option<f64>) -> Option<Diagnostic> {
    match curvas {
        Some(m) if !(m.is_finite() && m >= MIN_INTERVAL_M) => Some(Diagnostic::new(
            "E_ARG_INVALID",
            Severity::Error,
            format!("--curvas {m}: el intervalo va en metros, desde {MIN_INTERVAL_M}"),
        )),
        Some(_) if p.terrain.is_none() => Some(
            Diagnostic::new(
                "E_ARG_INVALID",
                Severity::Error,
                "--curvas: el proyecto no tiene terreno".to_string(),
            )
            .hint("Importe la topografía con `redes importar topografia`."),
        ),
        _ => None,
    }
}

/// The contours `--curvas` asks for, once [`contour_refusal`] let them through.
fn contour_settings(curvas: Option<f64>, curvas_maestra: u32) -> Option<ContourSettings> {
    curvas.map(|m| ContourSettings {
        shown: true,
        interval_m: m,
        index_every: curvas_maestra,
        labels: false,
    })
}

fn export_gltf(p: &Project, salida: &Path, sin_terreno: bool, dry: bool) -> Envelope {
    let opts = api::exportar::OpcionesGltf {
        con_terreno: !sin_terreno,
    };
    let bytes = match api::exportar::exportar_glb(p, opts) {
        Ok(bytes) => bytes,
        Err(e) => return io_error("exportar.gltf", &redes_err!(IoTooLarge, "{e}")),
    };
    if dry {
        return Envelope::ok("exportar.gltf").with_data(json!({
            "dry_run": true,
            "salida": salida.display().to_string(),
            "bytes": bytes.len(),
            "primitivas": api::exportar::contar_primitivas(p, !sin_terreno),
        }));
    }
    match std::fs::write(salida, &bytes) {
        Ok(()) => Envelope::ok("exportar.gltf")
            .with_data(json!({
                "salida": salida.display().to_string(),
                "bytes": bytes.len(),
                "primitivas": api::exportar::contar_primitivas(p, !sin_terreno),
            }))
            .with_artifact("glb", &salida.display().to_string()),
        Err(e) => io_error("exportar.gltf", &RedesError::io_at(salida, &e)),
    }
}

fn export_geojson(p: &Project, salida: &Path, crs: &TargetCrsArgs, dry: bool) -> Envelope {
    let out = match OutputCrs::asked(p, crs, false) {
        Ok(out) => out,
        Err(e) => return crs_failure("exportar.geojson", &e),
    };
    if dry {
        return Envelope::ok("exportar.geojson").with_data(json!({
            "dry_run": true,
            "salida": salida.display().to_string(),
            "crs": out.id,
            "reproyeccion": out.description,
        }));
    }
    match api::exportar::export_geojson_in(p, salida, out.reprojection.as_ref()) {
        Ok(n) => Envelope::ok("exportar.geojson")
            .with_data(json!({
                "salida": salida.display().to_string(),
                "features": n,
                "crs": out.id,
                "reproyeccion": out.description,
            }))
            .with_artifact("geojson", &salida.display().to_string()),
        Err(e) => io_error("exportar.geojson", &e),
    }
}
