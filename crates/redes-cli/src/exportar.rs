//! `redes exportar`: salida hacia CAD (DXF), SIG (GeoJSON) y visores 3D (glTF).

use std::path::{Path, PathBuf};

use clap::Subcommand;
use redes_core::api::exportar::{ExportScope, Network};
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

/// Which objects an export carries (F18-08).
#[derive(clap::Args, Clone, Default)]
pub struct ScopeArgs {
    /// Entrega solo los objetos aprobados.
    #[arg(long)]
    solo_aprobados: bool,
    /// Entrega solo una red: `agua` (agua potable) o `saneamiento` (sanitario, pluvial y
    /// combinado). Un nodo común (accesorio, cruce) va con la red de sus tramos; uno sin tramos de
    /// ninguna red (hito, caseta) no entra (D67). Otro valor: E_ARG_INVALID.
    #[arg(long, value_name = "RED")]
    red: Option<String>,
}

#[derive(Subcommand)]
pub enum ExportarCmd {
    /// DXF con una capa por familia (para el detallado en CAD). Con --crs, en otro CRS proyectado.
    Dxf {
        #[arg(long)]
        salida: PathBuf,
        #[command(flatten)]
        alcance: ScopeArgs,
        #[command(flatten)]
        crs: TargetCrsArgs,
        /// Añade las curvas de nivel del terreno a este intervalo en metros (capas
        /// CURVAS_MAESTRAS y CURVAS_INTERMEDIAS, polilíneas 3D a su cota). Solo presentación (D21).
        #[arg(long)]
        curvas: Option<f64>,
        /// Cada cuántas curvas va una maestra (con --curvas).
        #[arg(long, default_value_t = 5)]
        curvas_maestra: u32,
        /// Añade el TIN del terreno tal como está: un 3DFACE por triángulo en la capa TERRENO, a la
        /// cota de sus vértices (D67). Sin terreno en el proyecto: E_ARG_INVALID.
        #[arg(long)]
        terreno: bool,
    },
    /// GeoJSON con los datos importados como propiedades. Admite un CRS geográfico (--crs
    /// EPSG:4326: longitud y latitud en grados); las longitudes siguen en metros del proyecto.
    Geojson {
        #[arg(long)]
        salida: PathBuf,
        #[command(flatten)]
        alcance: ScopeArgs,
        #[command(flatten)]
        crs: TargetCrsArgs,
        /// Añade el TIN del terreno tal como está: un elemento MultiPolygon con sus triángulos y la
        /// cota de cada vértice (D67). Sin terreno en el proyecto: E_ARG_INVALID.
        #[arg(long)]
        terreno: bool,
    },
    /// Planta 2D en DXF para armar los planos en CAD (Z = 0, sin cajetín): capas por red,
    /// familia, DN y estado; pozos, válvulas, hidrantes y unidades de planta como bloques;
    /// rótulos con código, DN, material y la longitud y pendiente declaradas (nunca medidas).
    /// Lleva los bordes del levantamiento si el terreno los tiene.
    Planta {
        #[arg(long)]
        salida: PathBuf,
        #[command(flatten)]
        alcance: ScopeArgs,
        /// Añade las curvas de nivel del terreno a este intervalo en metros, a Z = 0, con la cota
        /// rotulada en las maestras. Solo presentación (D21). Sin terreno: E_ARG_INVALID.
        #[arg(long)]
        curvas: Option<f64>,
        /// Cada cuántas curvas va una maestra (con --curvas).
        #[arg(long, default_value_t = 5)]
        curvas_maestra: u32,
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
            ExportarCmd::Planta { .. } => "exportar.planta",
            ExportarCmd::Gltf { .. } => "exportar.gltf",
        }
    }
}

pub fn export(p: &Project, cmd: ExportarCmd, dry: bool) -> Envelope {
    match cmd {
        ExportarCmd::Dxf {
            salida,
            alcance,
            crs,
            curvas,
            curvas_maestra,
            terreno,
        } => export_dxf(
            p,
            &DxfRequest {
                salida: &salida,
                alcance: &alcance,
                crs: &crs,
                curvas,
                curvas_maestra,
                terreno,
            },
            dry,
        ),
        ExportarCmd::Planta {
            salida,
            alcance,
            curvas,
            curvas_maestra,
        } => export_plan(
            p,
            &PlanRequest {
                salida: &salida,
                alcance: &alcance,
                curvas,
                curvas_maestra,
            },
            dry,
        ),
        ExportarCmd::Gltf {
            salida,
            sin_terreno,
        } => export_gltf(p, &salida, sin_terreno, dry),
        ExportarCmd::Geojson {
            salida,
            alcance,
            crs,
            terreno,
        } => export_geojson(
            p,
            &GeojsonRequest {
                salida: &salida,
                alcance: &alcance,
                crs: &crs,
                terreno,
            },
            dry,
        ),
    }
}

/// What `exportar dxf` was asked for.
struct DxfRequest<'a> {
    salida: &'a Path,
    alcance: &'a ScopeArgs,
    crs: &'a TargetCrsArgs,
    curvas: Option<f64>,
    curvas_maestra: u32,
    terreno: bool,
}

/// What `exportar geojson` was asked for.
struct GeojsonRequest<'a> {
    salida: &'a Path,
    alcance: &'a ScopeArgs,
    crs: &'a TargetCrsArgs,
    terreno: bool,
}

impl ScopeArgs {
    /// The scope asked for, or why `--red` is refused.
    fn scope(&self) -> Result<ExportScope, Box<Diagnostic>> {
        let network = match &self.red {
            None => None,
            Some(red) => Some(Network::parse(red).ok_or_else(|| {
                Box::new(Diagnostic::new(
                    "E_ARG_INVALID",
                    Severity::Error,
                    format!("--red `{red}`: se espera `agua` o `saneamiento`"),
                ))
            })?),
        };
        Ok(ExportScope {
            only_approved: self.solo_aprobados,
            network,
        })
    }
}

/// The scope of an export, or why it is refused before anything is written: a `--red` it does
/// not know, `--terreno` on a project without terrain.
fn scope_or_refusal(
    p: &Project,
    alcance: &ScopeArgs,
    terreno: bool,
) -> Result<ExportScope, Box<Diagnostic>> {
    let scope = alcance.scope()?;
    if terreno && p.terrain.is_none() {
        return Err(Box::new(
            Diagnostic::new(
                "E_ARG_INVALID",
                Severity::Error,
                "--terreno: el proyecto no tiene terreno".to_string(),
            )
            .hint("Importe la topografía con `redes importar topografia`."),
        ));
    }
    Ok(scope)
}

/// The scope as the envelope reports it.
fn scope_report(scope: &ExportScope) -> serde_json::Value {
    json!({
        "solo_aprobados": scope.only_approved,
        "red": scope.network.map(Network::key),
    })
}

/// The objects a delivery of only the approved ones, or of one network, leaves out.
fn left_out(p: &Project, scope: &ExportScope, written: usize) -> usize {
    if *scope == ExportScope::default() {
        return 0;
    }
    let (pend, ok, obs) = api::revision_summary(p);
    (pend + ok + obs).saturating_sub(written)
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
    let scope = match scope_or_refusal(p, req.alcance, req.terreno) {
        Ok(scope) => scope,
        Err(refused) => return Envelope::fail("exportar.dxf", vec![*refused]),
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
            "solo_aprobados": scope.only_approved,
            "alcance": scope_report(&scope),
            "crs": out.id,
            "reproyeccion": out.description,
            "curvas_intervalo_m": req.curvas,
            "terreno": req.terreno,
        }));
    }
    let export = api::exportar::DxfExport {
        scope,
        to: out.reprojection.as_ref(),
        contours: contours.as_ref(),
        terrain: req.terreno,
    };
    match api::exportar::export_dxf_as(p, req.salida, &export) {
        Ok(w) => Envelope::ok("exportar.dxf")
            .with_data(json!({
                "salida": salida,
                "entidades": w.objects,
                "curvas": w.contour_lines.map(|l| json!({
                    "lineas": l,
                    "intervalo_m": req.curvas,
                    "maestra_cada": req.curvas_maestra,
                    "capas": [api::exportar::CONTOUR_INDEX_LAYER, api::exportar::CONTOUR_INTERMEDIATE_LAYER],
                })),
                "terreno": w.terrain_faces.map(|caras| json!({
                    "caras": caras,
                    "capa": api::exportar::TERRAIN_LAYER,
                })),
                "capas": "una por familia",
                "crs": out.id,
                "reproyeccion": out.description,
                "solo_aprobados": scope.only_approved,
                "alcance": scope_report(&scope),
                "omitidos": left_out(p, &scope, w.objects),
            }))
            .with_artifact("dxf", &salida),
        Err(e) => io_error("exportar.dxf", &e),
    }
}

/// What `exportar planta` was asked for.
struct PlanRequest<'a> {
    salida: &'a Path,
    alcance: &'a ScopeArgs,
    curvas: Option<f64>,
    curvas_maestra: u32,
}

fn export_plan(p: &Project, req: &PlanRequest, dry: bool) -> Envelope {
    let scope = match scope_or_refusal(p, req.alcance, false) {
        Ok(scope) => scope,
        Err(refused) => return Envelope::fail("exportar.planta", vec![*refused]),
    };
    if let Some(refused) = contour_refusal(p, req.curvas) {
        return Envelope::fail("exportar.planta", vec![refused]);
    }
    let salida = req.salida.display().to_string();
    if dry {
        return Envelope::ok("exportar.planta").with_data(json!({
            "dry_run": true,
            "salida": salida,
            "alcance": scope_report(&scope),
            "curvas_intervalo_m": req.curvas,
        }));
    }
    let contours = contour_settings(req.curvas, req.curvas_maestra);
    let export = api::exportar::PlanExport {
        scope,
        contours: contours.as_ref(),
    };
    match api::exportar::export_plan_as(p, req.salida, &export) {
        Ok(w) => Envelope::ok("exportar.planta")
            .with_data(json!({
                "salida": salida,
                "objetos": w.objects,
                "simbolos": w.symbols,
                "rotulos": w.labels,
                "rotulos_apretados": w.crowded_labels,
                "curvas": w.contour_lines.map(|l| json!({
                    "lineas": l,
                    "intervalo_m": req.curvas,
                    "maestra_cada": req.curvas_maestra,
                })),
                "bordes_levantamiento": w.survey_edges,
                "capas": w.layers,
                "bloques": w.blocks,
                "estilo_texto": api::exportar::PLAN_TEXT_STYLE,
                "crs": p.crs,
                "alcance": scope_report(&scope),
                "omitidos": left_out(p, &scope, w.objects),
            }))
            .with_artifact("dxf", &salida),
        Err(e) => io_error("exportar.planta", &e),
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

fn export_geojson(p: &Project, req: &GeojsonRequest, dry: bool) -> Envelope {
    let out = match OutputCrs::asked(p, req.crs, false) {
        Ok(out) => out,
        Err(e) => return crs_failure("exportar.geojson", &e),
    };
    let scope = match scope_or_refusal(p, req.alcance, req.terreno) {
        Ok(scope) => scope,
        Err(refused) => return Envelope::fail("exportar.geojson", vec![*refused]),
    };
    let salida = req.salida.display().to_string();
    if dry {
        return Envelope::ok("exportar.geojson").with_data(json!({
            "dry_run": true,
            "salida": salida,
            "alcance": scope_report(&scope),
            "crs": out.id,
            "reproyeccion": out.description,
            "terreno": req.terreno,
        }));
    }
    let export = api::exportar::GeojsonExport {
        scope,
        to: out.reprojection.as_ref(),
        terrain: req.terreno,
    };
    match api::exportar::export_geojson_as(p, req.salida, &export) {
        Ok(w) => {
            let objects = w.features - usize::from(w.terrain_triangles.is_some());
            Envelope::ok("exportar.geojson")
                .with_data(json!({
                    "salida": salida,
                    "features": w.features,
                    "terreno": w.terrain_triangles.map(|t| json!({ "triangulos": t })),
                    "crs": out.id,
                    "reproyeccion": out.description,
                    "alcance": scope_report(&scope),
                    "omitidos": left_out(p, &scope, objects),
                }))
                .with_artifact("geojson", &salida)
        }
        Err(e) => io_error("exportar.geojson", &e),
    }
}
