//! `redes cantidades`: objects, lengths, volumes and weights with their source, or the bill of
//! materials of the baked pieces (D24). It lists quantities; it never prices them (D3).

use std::path::{Path, PathBuf};

use clap::Args;
use redes_core::api::cantidades::Fila;
use redes_core::api::{Envelope, Project, RedesError};
use serde_json::json;

use crate::{Answer, bill_envelope, io_error, project_library, round};

#[derive(Args)]
pub struct CantidadesArgs {
    /// `familia`, `longitud`, `volumen`, `area`, `peso`, `todo` o `despiece` (lista de
    /// materiales: los componentes de las piezas horneadas sumados, D24).
    #[arg(long, default_value = "todo")]
    grupo: String,
    /// Escribe el listado en CSV (Excel lo abre con acentos).
    #[arg(long)]
    csv: Option<PathBuf>,
    /// Umbral de discrepancia declarado/medido, en porcentaje.
    #[arg(long, default_value_t = 10.0)]
    tolerancia: f64,
}

pub fn report(p: &Project, path: &Path, args: &CantidadesArgs, dry: bool) -> Answer {
    if args.grupo == "despiece" {
        bill(p, path, args.csv.as_deref(), dry)
    } else {
        quantities(p, path, args, dry)
    }
}

/// The bill of materials: the components of the baked pieces added up (D24).
fn bill(p: &Project, path: &Path, csv: Option<&Path>, dry: bool) -> Answer {
    let bib = project_library(p, path);
    let env = bill_envelope(p, path, bib.as_ref());
    let Some(destino) = csv else {
        return Answer::Report(env);
    };
    let bill = redes_core::api::cantidades::project_bill(p, bib.as_ref());
    with_csv(
        env,
        destino,
        redes_core::api::cantidades::bill_csv(&bill),
        dry,
    )
}

/// The rows of the asked groups, their totals, what has no weight and why, and the declared
/// quantities that differ from the measured ones.
fn quantities(p: &Project, path: &Path, args: &CantidadesArgs, dry: bool) -> Answer {
    let grupo = args.grupo.as_str();
    let todo = grupo == "todo" || grupo.is_empty();
    let filas = rows(p, grupo, todo);
    // La biblioteca del proyecto permite comparar lo declarado con lo medido.
    let bib = project_library(p, path);
    let discrepancias =
        redes_core::api::cantidades::discrepancias(p, bib.as_ref(), args.tolerancia);
    let without_weight: Vec<_> = if todo || grupo == "peso" {
        redes_core::api::cantidades::sin_peso(p)
            .into_iter()
            .map(|(code, why)| json!({ "objeto": code, "peso": "—", "motivo": why }))
            .collect()
    } else {
        Vec::new()
    };
    let env = Envelope::ok("cantidades")
        .with_project(p, &path.display().to_string())
        .with_data(json!({
            "filas": filas.iter().map(|f| json!({
                "grupo": f.grupo,
                "clave": f.clave,
                "unidad": f.unidad,
                "cantidad": round(f.cantidad, 3),
                "fuente": f.fuente,
                "medida": f.medida.map(|m| m.label()),
                "cantidad_planta": f.cantidad_planta.map(|v| round(v, 3)),
            })).collect::<Vec<_>>(),
            "totales": totals(&filas),
            "sin_peso": without_weight,
            "nota_longitudes": "longitud principal 3D cuando las cotas del tramo son dato, en planta si no (dicho en `medida`); medida en la cuadrícula del CRS del proyecto, sin factor de escala ni de elevación (D30)",
            "discrepancias": discrepancias.iter().map(|d| json!({
                "objeto": d.codigo,
                "familia": d.familia,
                "declarado": round(d.declarado, 4),
                "medido": round(d.medido, 4),
                "desvio_pct": round(d.desvio_pct, 2),
            })).collect::<Vec<_>>(),
            "precios": "fuera de alcance: la app emite cantidades, no valoraciones",
        }));
    match &args.csv {
        Some(destino) => with_csv(
            env,
            destino,
            redes_core::api::cantidades::a_csv(&filas),
            dry,
        ),
        None => Answer::Report(env),
    }
}

/// The rows of the asked group, or of every group with `todo`.
fn rows(p: &Project, grupo: &str, todo: bool) -> Vec<Fila> {
    let mut filas = Vec::new();
    if todo || grupo == "familia" {
        filas.extend(redes_core::api::cantidades::por_familia(p));
    }
    if todo || grupo == "longitud" || grupo == "longitudes" {
        filas.extend(redes_core::api::cantidades::longitudes(p));
    }
    if todo || grupo == "volumen" || grupo == "area" {
        filas.extend(redes_core::api::cantidades::de_modelos(p));
    }
    if todo || grupo == "peso" {
        filas.extend(redes_core::api::cantidades::pesos(p));
    }
    filas
}

fn totals(filas: &[Fila]) -> Vec<serde_json::Value> {
    redes_core::api::cantidades::totales(filas)
        .into_iter()
        .map(|t| {
            json!({
                "grupo": t.grupo,
                "unidad": t.unidad,
                "medida": t.medida,
                "cantidad": round(t.cantidad, 3),
                "cantidad_planta": t.cantidad_planta.map(|v| round(v, 3)),
            })
        })
        .collect()
}

/// The report with its CSV written next to it; a CSV that cannot be written fails the command
/// before anything is saved. A dry run names the CSV without writing it.
fn with_csv(env: Envelope, destino: &Path, texto: String, dry: bool) -> Answer {
    if !dry && let Err(e) = std::fs::write(destino, texto) {
        let e = RedesError::io_at(destino, &e);
        return Answer::AsIs(io_error("cantidades", &e));
    }
    Answer::Report(env.with_artifact("csv", &destino.display().to_string()))
}
