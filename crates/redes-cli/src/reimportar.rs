//! `redes importar reimportar`: carga una entrega nueva sin perder la revisión (ING-10, F13-06).
//!
//! La lógica vive en `redes_core::reimportar` (D9) y entra por el canal de cambios como el comando
//! `reimportar` (F15-14d); aquí solo se traduce a argumentos y al sobre.

use std::path::PathBuf;

use clap::Args;
use redes_core::api::diferencias::Opciones;
use redes_core::api::reimportar::{Formato, Informe, preparar, reimport_command};
use redes_core::api::{
    Envelope, ErrorCode, FuentesDisco, InformeImportacion, Project, RedesError, redes_err,
};
use serde_json::json;

pub const CMD: &str = "importar.reimportar";

#[derive(Args)]
pub struct ReimportarArgs {
    /// Entrega nueva: `redes.plan/1` (.json) o DXF exportado por Redes (.dxf).
    #[arg(long)]
    pub archivo: PathBuf,
    /// `plan` o `dxf`; por defecto, por la extensión del archivo.
    #[arg(long)]
    pub formato: Option<String>,
    /// Acepta dar de baja objetos que tenían revisión (aprobado, observado u observaciones); sin
    /// ella la reimportación falla con `E_STATE_BAJAS_CON_REVISION` y no cambia nada.
    #[arg(long)]
    pub aceptar_bajas: bool,
    /// Movimiento en planta que no cuenta como cambio de diseño (m).
    #[arg(long, default_value_t = 0.01)]
    pub tolerancia_pos: f64,
    #[command(flatten)]
    pub crs: crate::SourceCrsArgs,
    /// Umbrales del informe de calidad del terreno, si la entrega trae puntos de terreno (F21-04).
    #[command(flatten)]
    pub calidad: crate::QualityArgs,
    /// Voltea las aristas de los triángulos planos del `terreno` que trae la entrega (terrazas
    /// falsas de curvas de nivel), como `importar topografia --sin-terrazas`: no mueve puntos y
    /// queda en `fuentes` (F21-08c).
    #[arg(long)]
    pub sin_terrazas: bool,
}

fn falla(e: RedesError, pista: &str) -> Envelope {
    Envelope::from_error(CMD, &e, pista)
}

pub fn ejecutar(p: &mut Project, a: &ReimportarArgs, dry: bool) -> Envelope {
    let formato = match a.formato.as_deref() {
        None => Formato::por_extension(&a.archivo),
        Some("plan") => Formato::Plan,
        Some("dxf") => Formato::Dxf,
        Some(otro) => {
            return falla(
                redes_err!(ArgInvalid, "--formato admite `plan` o `dxf`, no `{otro}`"),
                "Omítalo para deducirlo de la extensión.",
            );
        }
    };
    if !a.tolerancia_pos.is_finite() || a.tolerancia_pos < 0.0 {
        return falla(
            redes_err!(ArgInvalid, "--tolerancia-pos debe ser un numero >= 0"),
            "Por defecto 0,01 m.",
        );
    }
    let quality = match a.calidad.options() {
        Ok(q) => q,
        Err(e) => return falla(e, "Umbrales en metros, mayores que 0."),
    };
    let op = Opciones {
        tolerancia_pos: a.tolerancia_pos,
        ..Opciones::default()
    };
    let comando = reimport_command(
        crate::imported_file(&a.archivo),
        formato,
        a.aceptar_bajas,
        &op,
        a.crs.source(),
        a.sin_terrazas,
    );
    let informe = match crate::apply_import(p, comando).map(|e| e.informe) {
        Ok(Some(InformeImportacion::Reimportar(informe))) => informe,
        Ok(_) => return crate::unexpected_report(CMD),
        Err(e) if e.code() == ErrorCode::StateRemovalsWithReview => {
            return removals_refused(p, a, formato, &op, e, dry);
        }
        Err(e) => {
            let code = e.code();
            let hint = if code == ErrorCode::Crs {
                crate::CRS_HINT
            } else {
                "La entrega entra como `redes.plan/1` (skill `skills/redes-ingesta`) o como el DXF que exportó Redes."
            };
            return falla(e, hint);
        }
    };
    let calidad = delivered_terrain_quality(&informe, p, &quality);
    let discarded = crate::discarded_warnings(&informe.importacion.descartados);
    let mut data = datos(&informe, &a.archivo, dry, !dry, p);
    data["calidad"] = json!(calidad);
    let mut warnings = calidad.map(|q| q.warnings()).unwrap_or_default();
    warnings.extend(discarded);
    Envelope::ok(CMD).with_data(data).with_diagnostics(warnings)
}

/// The removals that would lose a review, refused: the envelope lists them with their state and
/// remarks, read again from the delivery since the refused command left nothing behind.
fn removals_refused(
    p: &Project,
    a: &ReimportarArgs,
    formato: Formato,
    op: &Opciones,
    refusal: RedesError,
    dry: bool,
) -> Envelope {
    let env = falla(
        refusal,
        "Revise `data.bajas` (trae su estado y sus observaciones). Si la baja es correcta, repita con `--aceptar-bajas`; si no, pida la entrega corregida.",
    );
    match preparar(
        p,
        &FuentesDisco,
        &a.archivo,
        formato,
        op,
        &a.crs.source(),
        a.sin_terrazas,
    ) {
        Ok(prep) => env.with_data(datos(&prep.informe, &a.archivo, dry, false, p)),
        Err(_) => env,
    }
}

/// The quality of the terrain the delivery brings, if it brings one (a plan with `terreno`).
fn delivered_terrain_quality(
    informe: &Informe,
    entrega: &Project,
    quality: &redes_core::api::terreno::calidad::QualityOptions,
) -> Option<redes_core::api::terreno::calidad::SurveyQuality> {
    if informe.importacion.puntos_terreno == 0 {
        return None;
    }
    let terrain = entrega.terrain.as_ref()?;
    Some(redes_core::api::terreno::calidad::assess(
        terrain,
        quality,
        Default::default(),
    ))
}

fn datos(
    i: &Informe,
    archivo: &std::path::Path,
    dry: bool,
    guardado: bool,
    resultado: &Project,
) -> serde_json::Value {
    let (pnd, ok, obs) = resultado.revision_counts();
    let r = &i.importacion;
    json!({
        "archivo": archivo.display().to_string(),
        "formato": i.formato,
        "resumen": {
            "altas": i.altas.len(),
            "bajas": i.bajas.len(),
            "bajas_con_revision": i.bajas_con_revision().count(),
            "cambiados": i.cambiados.len(),
            "sin_cambios": i.sin_cambios,
            "revision_conservada": i.revision_conservada,
            "revision_reiniciada": i.reiniciados.len(),
            "observaciones_conservadas": i.observaciones_conservadas,
            "cambia_el_diseno": i.cambia_el_diseno(),
        },
        "altas": i.altas,
        "bajas": i.bajas,
        "cambiados": i.cambiados,
        "reiniciados": i.reiniciados,
        "estado_proyecto": { "antes": i.estado_proyecto_antes, "despues": i.estado_proyecto_despues },
        "revision": { "pendientes": pnd, "aprobados": ok, "observados": obs },
        "importacion": {
            "nodos": r.nodos,
            "arcos": r.arcos,
            "puntos_terreno": r.puntos_terreno,
            "sin_terrazas": r.sin_terrazas,
            "descartados": r.descartados,
            "avisos": r.avisos,
        },
        "dry_run": dry,
        "guardado": guardado,
        "siguiente": if dry {
            "sin --dry-run para reimportar"
        } else if i.reiniciados.is_empty() {
            "redes objeto lista --estado pendiente"
        } else {
            "revise los reiniciados: redes objeto lista --estado pendiente"
        },
    })
}
