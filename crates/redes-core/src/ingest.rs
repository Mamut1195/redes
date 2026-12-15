//! Ingesta: lo que entra a un proyecto de Redes (D5).
//!
//! Es la mitad "entrada" del producto. Aquí **no se calcula nada ni se adivina nada**: se lee,
//! se valida estructura y lo que falta queda ausente. Tres caminos y ninguno más:
//!
//! 1. **Plan JSON** (`redes.plan/1`): el contrato canónico. Los formatos ajenos (Civil 3D, SWMM,
//!    EPANET, DXF o GeoJSON de terceros, Excel) los adapta un agente con la skill
//!    `skills/redes-ingesta`, que escribe este JSON.
//! 2. **DXF de Redes**: la vuelta del DXF que exporta Redes (capa `REDES_INFO`, F8).
//! 3. **Topografía** (`redes.topografia/1`, D18): la escribe un agente con la skill; la valida y
//!    triangula [`crate::survey`].
//!
//! Todos devuelven un [`ImportReport`] con lo leído, lo descartado y los avisos, con motivo.

use crate::error::{ErrorCode, RedesError};
use crate::redes_err;
use std::collections::BTreeMap;
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::catalogue::{Assignment, Network};
use crate::crs::{Crs, Reprojection};
use crate::families::Value;
use crate::geom::{P2, P3};
use crate::model::{
    Dato, DeclaredHeightReference, ElementId, EstadoObjeto, Fuente, HeightReference, Link, Node,
    Project,
};
use crate::pinned_element::NodeElement;
use crate::sources::Fuentes;
use crate::terrain::{SurfacePoint, Terrain, VerticalDatum};
use crate::terrain_terraces::TerraceFlips;
use crate::zone::Zone;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ImportReport {
    pub formato: String,
    pub nodos: usize,
    pub arcos: usize,
    pub puntos_terreno: usize,
    /// Objetos descartados de verdad (no se pudieron importar).
    pub descartados: Vec<String>,
    /// Objetos que entraron con algún dato ausente (F12-03): se muestran con `—`, no se rellenan.
    #[serde(default)]
    pub avisos: Vec<String>,
    /// Catalogues the plan named and that were assigned (F20-00f).
    #[serde(default)]
    pub catalogos: usize,
    /// The reprojection applied to the delivery, with its datum shift (F21-10); `None` when it
    /// came in the project's CRS.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reproyeccion: Option<String>,
    /// [`EPOCH_MIX`] warnings: the delivery's epoch against the project's (RD-T10).
    #[serde(skip)]
    pub epoch_warnings: Vec<String>,
    /// What `--sin-terrazas` did to the terrain the plan brought (F21-08c); `None` when it was
    /// not asked or the plan brought no terrain.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sin_terrazas: Option<TerraceFlips>,
    /// Nodes whose library element was pinned, and those drawn with their fallback piece because
    /// it was not found (F25-05, D132).
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elementos_fijados: usize,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub elementos_no_encontrados: usize,
    /// What looking for the elements in the layers warned about: `(code, message)`.
    #[serde(skip)]
    pub element_warnings: Vec<(&'static str, String)>,
}

fn is_zero(n: &usize) -> bool {
    *n == 0
}

// ---------------------------------------------------------------------------------------------
// Plan JSON (contrato canónico para la skill de ingesta)

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Plan {
    #[serde(default = "schema_plan")]
    pub schema: String,
    pub proyecto: PlanProyecto,
    #[serde(default)]
    pub terreno: Vec<[f64; 3]>,
    #[serde(default)]
    pub objetos: Vec<PlanObjeto>,
    /// Named groups of objects a catalogue can be assigned to (F20-00e).
    #[serde(default)]
    pub zonas: Vec<PlanZone>,
}

/// A zone of the plan with the catalogues the delivery assigns to it (F20-00f). Only the zone
/// is kept in the project; the catalogues enter as if by `importar catalogo --zona`.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlanZone {
    #[serde(flatten)]
    pub zone: Zone,
    #[serde(rename = "catalogos", default, skip_serializing_if = "Vec::is_empty")]
    pub catalogues: Vec<PlanZoneCatalogue>,
}

/// A catalogue file named by a zone: the network is said, never guessed from the material.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PlanZoneCatalogue {
    /// Path of the `redes.catalogo/1` file, relative to the plan file.
    #[serde(rename = "archivo")]
    pub file: String,
    #[serde(rename = "red")]
    pub network: Network,
}

/// Única versión del plan que se importa (D10): antes de v1 no hay conversiones.
pub const PLAN_SCHEMA: &str = "redes.plan/1";

fn schema_plan() -> String {
    PLAN_SCHEMA.into()
}

/// Rechaza un plan de otra versión antes de leer sus campos: un `redes.plan/2` (o futuro) no se
/// interpreta como si fuera `/1`. Sin `schema` se toma `/1`, como hasta ahora.
fn comprobar_version_plan(crudo: &serde_json::Value) -> Result<(), RedesError> {
    let schema = match crudo.get("schema") {
        None => return Ok(()),
        Some(serde_json::Value::String(s)) => s.clone(),
        Some(otro) => otro.to_string(),
    };
    if schema == PLAN_SCHEMA {
        return Ok(());
    }
    if schema.starts_with("redes.plan/") {
        return Err(redes_err!(
            FormatVersion,
            "el plan es `{schema}` y esta app solo importa `{PLAN_SCHEMA}`; reescríbalo con la skill `skills/redes-ingesta` (contrato `{PLAN_SCHEMA}`)"
        ));
    }
    Err(redes_err!(
        FormatUnsupported,
        "`{schema}` no es un plan; se espera `\"schema\": \"{PLAN_SCHEMA}\"`"
    ))
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PlanProyecto {
    pub nombre: String,
    /// Declared CRS (EPSG code, PROJ string or WKT, F21-10). Empty and without `--crs` → `E_CRS`
    /// (F12-13): it used to default to EPSG:32717 silently.
    #[serde(default)]
    pub crs: String,
    /// The datum transformation to use, when EPSG publishes several (PSAD56): `EPSG:3990`…
    #[serde(rename = "transformacion", default)]
    pub transformation: String,
    /// Coordinate epoch in decimal years (RD-T10), e.g. 2016.43. Absent means undeclared.
    #[serde(rename = "epoca", default)]
    pub epoch: Option<f64>,
    /// Vertical datum of the heights (F17-12). Absent means undeclared, never a guess.
    #[serde(default)]
    pub datum_vertical: VerticalDatum,
    #[serde(default)]
    pub fuente_app: String,
    #[serde(default)]
    pub fuente_archivo: String,
}

// ---------------------------------------------------------------------------------------------
// Coordinate reference system (F12-13, F21-10): declared, never guessed, reprojected once here.

/// What the command line says about a delivery's CRS: in `base`, since the import commands carry
/// it (F15-14d).
pub use crate::base::SourceCrs;

/// How a delivery reaches the project: the reprojection to apply to its coordinates, the CRS the
/// project ends up in, and the warning when an empty project adopts the delivery's CRS.
#[derive(Clone, Debug)]
pub struct IncomingCrs {
    pub reprojection: Reprojection,
    pub project_crs: String,
    pub adopted: Option<String>,
    /// The declared coordinate epoch (RD-T10), recorded in `fuentes[].epoca`.
    pub epoch: Option<f64>,
}

impl IncomingCrs {
    pub fn apply(&self, e: f64, n: f64) -> (f64, f64) {
        self.reprojection.apply(e, n)
    }

    /// What `fuentes` and the report record: empty when nothing was reprojected.
    pub fn record(&self) -> Option<String> {
        (!self.reprojection.is_identity()).then(|| self.reprojection.description.clone())
    }

    /// One warning per other epoch the project's deliveries declare (RD-T10, D38): the
    /// SIRGAS frames move with the plate a few centimetres a year, and Redes does not carry
    /// coordinates from one epoch to another. A delivery without an epoch is not compared.
    pub fn epoch_mix(&self, p: &Project) -> Vec<String> {
        let Some(epoch) = self.epoch else {
            return Vec::new();
        };
        let mut others: BTreeMap<String, Vec<&str>> = BTreeMap::new();
        for f in &p.fuentes {
            if let Some(other) = f.epoch.filter(|e| (e - epoch).abs() > EPOCH_TOLERANCE) {
                others
                    .entry(format_epoch(other))
                    .or_default()
                    .push(f.archivo.as_str());
            }
        }
        others
            .into_iter()
            .map(|(other, files)| {
                format!(
                    "la entrega declara la época {} y {} del proyecto la época {other}; Redes no traslada coordenadas entre épocas: entre ellas puede haber centímetros por el movimiento de la placa",
                    format_epoch(epoch),
                    files.join(", ")
                )
            })
            .collect()
    }
}

/// The warning code of a delivery in another epoch (RD-T10).
pub const EPOCH_MIX: &str = "W_EPOCA_DISTINTA";
/// Two epochs closer than this (years, under a minute) are the same declaration.
const EPOCH_TOLERANCE: f64 = 1e-6;
/// The epochs Redes accepts, in decimal years: a typo (16.4, 20164) is refused, not used.
const EPOCH_RANGE: std::ops::RangeInclusive<f64> = 1900.0..=2200.0;

fn format_epoch(epoch: f64) -> String {
    let text = format!("{epoch:.4}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// The coordinate epoch, from the file or `--epoca`; both and different is an error, as for the
/// CRS.
fn declared_epoch(
    in_file: Option<f64>,
    given: Option<f64>,
    origen: &str,
) -> Result<Option<f64>, RedesError> {
    let epoch = match (in_file, given) {
        (Some(f), Some(g)) if (f - g).abs() > EPOCH_TOLERANCE => {
            return Err(redes_err!(
                Crs,
                "{origen} declara la época {} y la orden pide {}; quite una de las dos",
                format_epoch(f),
                format_epoch(g)
            ));
        }
        (f, g) => f.or(g),
    };
    match epoch {
        Some(e) if !(e.is_finite() && EPOCH_RANGE.contains(&e)) => Err(redes_err!(
            Crs,
            "{origen} declara la época {e}; se espera un año decimal entre {} y {} (p. ej. 2016.43)",
            EPOCH_RANGE.start(),
            EPOCH_RANGE.end()
        )),
        e => Ok(e),
    }
}

/// One declaration from the file or the command line; both and different is an error, not a
/// choice.
fn one_declaration(
    in_file: &str,
    given: Option<&str>,
    what: &str,
    origen: &str,
) -> Result<Option<String>, RedesError> {
    let in_file = Some(in_file.trim()).filter(|s| !s.is_empty());
    let given = given.map(str::trim).filter(|s| !s.is_empty());
    match (in_file, given) {
        (Some(f), Some(g)) if f != g => Err(redes_err!(
            Crs,
            "{origen} declara {what} «{f}» y la orden pide «{g}»; quite una de las dos"
        )),
        (f, g) => Ok(f.or(g).map(str::to_string)),
    }
}

/// Reads the delivery's CRS against the project's and builds the reprojection (F21-10).
///
/// - No CRS in the file nor `--crs` → `E_CRS`.
/// - An empty project adopts a projected delivery's CRS (there is nothing to misalign); with a
///   geographic delivery it keeps its own, since a project works in metres.
/// - Otherwise the delivery is reprojected to the project's CRS, with the datum shift EPSG
///   publishes, or the one the delivery names where there are several (PSAD56).
pub fn incoming_crs(
    p: &Project,
    crs_in_file: &str,
    transformation_in_file: &str,
    epoch_in_file: Option<f64>,
    given: &SourceCrs,
    origen: &str,
) -> Result<IncomingCrs, RedesError> {
    let epoch = declared_epoch(epoch_in_file, given.epoch, origen)?;
    let declared = one_declaration(crs_in_file, given.crs.as_deref(), "el CRS", origen)?
        .ok_or_else(|| {
            redes_err!(Crs,
                "{origen} no declara su sistema de coordenadas: dígalo en el archivo o con --crs (p. ej. EPSG:32717, EPSG:24877)"
            )
        })?;
    let transformation = one_declaration(
        transformation_in_file,
        given.transformation.as_deref(),
        "la transformación",
        origen,
    )?;
    let source = Crs::parse(&declared).map_err(|e| with_origin(e, origen))?;
    let adopts = p.is_empty() && !given.keep_project_crs && !source.is_geographic();
    let target = if adopts {
        source.clone()
    } else {
        Crs::parse_projected(&p.crs)
            .map_err(|e| with_origin(e, &format!("el proyecto ({})", p.crs)))?
    };
    let reprojection = Reprojection::new(&source, &target, transformation.as_deref())
        .map_err(|e| with_origin(e, origen))?;
    let adopted = (adopts && Crs::parse(&p.crs).ok().as_ref() != Some(&source)).then(|| {
        format!(
            "el proyecto estaba vacío y adopta el CRS de {origen}: {} (antes {})",
            source.id, p.crs
        )
    });
    Ok(IncomingCrs {
        project_crs: target.id.clone(),
        reprojection,
        adopted,
        epoch,
    })
}

fn with_origin(e: RedesError, origen: &str) -> RedesError {
    if e.code() == ErrorCode::Crs {
        e.context(origen)
    } else {
        e
    }
}

/// Coordinates that do not fit the declared CRS: degrees under a projected CRS (a GeoJSON in
/// lon/lat passed off as UTM would land thousands of kilometres away) or metres under a
/// geographic one.
pub(crate) fn check_coordinates<'a>(
    source: &Crs,
    points: impl Iterator<Item = (&'a str, f64, f64)>,
    origen: &str,
) -> Result<(), RedesError> {
    let degrees = |e: f64, n: f64| e.abs() <= 180.0 && n.abs() <= 90.0;
    let geographic = source.is_geographic();
    let bad: Vec<String> = points
        .filter(|(_, e, n)| degrees(*e, *n) != geographic)
        .map(|(what, e, n)| format!("{what} ({e}, {n})"))
        .take(3)
        .collect();
    if bad.is_empty() {
        return Ok(());
    }
    Err(if geographic {
        redes_err!(
            Crs,
            "{origen} declara {} (grados: e = longitud, n = latitud) y trae coordenadas fuera de ±180/±90: {}",
            source.id,
            bad.join(", ")
        )
    } else {
        redes_err!(
            Crs,
            "{origen} trae coordenadas que parecen grados lon/lat, no metros de {}: {}. Si son grados, declare el CRS geográfico (EPSG:4326, 4674, 4686, 4248…)",
            source.id,
            bad.join(", ")
        )
    })
}

/// How far past its EPSG area of use a UTM zone is still accepted: one neighbouring zone. Ecuador
/// draws all of its mainland in 17S, which reaches into 18S and north of the equator (D37).
pub const AREA_OF_USE_MARGIN_DEG: f64 = 6.0;

/// Coordinates that fall outside the declared CRS's area of use, beyond the margin of
/// [`AREA_OF_USE_MARGIN_DEG`]: another zone's or another hemisphere's numbers under this CRS
/// (RD-T4). Only the corners of the extent are unprojected unless one of them falls outside.
pub(crate) fn check_area_of_use<'a, I>(
    source: &Crs,
    points: impl Fn() -> I,
    origen: &str,
) -> Result<(), RedesError>
where
    I: Iterator<Item = (&'a str, f64, f64)>,
{
    let Some(area) = source.area_of_use() else {
        return Ok(());
    };
    let inside = |e: f64, n: f64| {
        let (lon, lat) = source.to_geographic(e, n);
        area.contains_with_margin(lon, lat, AREA_OF_USE_MARGIN_DEG)
    };
    let Some(extent) = points().fold(None, |b: Option<[f64; 4]>, (_, e, n)| {
        Some(b.map_or([e, n, e, n], |[e0, n0, e1, n1]| {
            [e0.min(e), n0.min(n), e1.max(e), n1.max(n)]
        }))
    }) else {
        return Ok(());
    };
    let [e0, n0, e1, n1] = extent;
    if [(e0, n0), (e0, n1), (e1, n0), (e1, n1)]
        .iter()
        .all(|&(e, n)| inside(e, n))
    {
        return Ok(());
    }
    let outside: Vec<String> = points()
        .filter(|&(_, e, n)| !inside(e, n))
        .take(3)
        .map(|(what, e, n)| {
            let (lon, lat) = source.to_geographic(e, n);
            format!("{what} ({e}, {n}) → lon {lon:.3}, lat {lat:.3}")
        })
        .collect();
    if outside.is_empty() {
        return Ok(());
    }
    Err(redes_err!(
        CrsOutOfArea,
        "{origen} declara {} y trae coordenadas fuera de su área de uso (EPSG: {}; Redes admite {AREA_OF_USE_MARGIN_DEG}° de margen): {}. Son números de otra zona, de otro hemisferio u otro sistema: compruebe el CRS declarado",
        source.id,
        area.describe(),
        outside.join(", ")
    ))
}

/// Every plan coordinate, named for the messages.
fn plan_coordinates(plan: &Plan) -> impl Iterator<Item = (&str, f64, f64)> {
    let terrain = plan
        .terreno
        .iter()
        .map(|v| ("punto de terreno", v[0], v[1]));
    let objects = plan.objetos.iter().flat_map(|o| match o {
        PlanObjeto::Nodo { codigo, e, n, .. } => vec![(codigo.as_str(), *e, *n)],
        PlanObjeto::Arco {
            codigo, vertices, ..
        } => vertices
            .iter()
            .filter(|v| v.len() >= 2)
            .map(|v| (codigo.as_str(), v[0], v[1]))
            .collect(),
    });
    let zone_vertices = plan
        .zonas
        .iter()
        .map(|z| &z.zone)
        .flat_map(|z| z.polygon.iter().map(move |v| (z.name.as_str(), v[0], v[1])));
    terrain.chain(objects).chain(zone_vertices)
}

/// Moves every plan coordinate to the project's CRS; heights are not touched.
fn reproject_plan(plan: &mut Plan, incoming: &IncomingCrs) {
    if incoming.reprojection.is_identity() {
        return;
    }
    let move_xy = |x: &mut f64, y: &mut f64| (*x, *y) = incoming.apply(*x, *y);
    for v in &mut plan.terreno {
        let [x, y, _] = v;
        move_xy(x, y);
    }
    for o in &mut plan.objetos {
        match o {
            PlanObjeto::Nodo { e, n, .. } => move_xy(e, n),
            PlanObjeto::Arco { vertices, .. } => {
                for v in vertices.iter_mut().filter(|v| v.len() >= 2) {
                    let (head, tail) = v.split_at_mut(1);
                    move_xy(&mut head[0], &mut tail[0]);
                }
            }
        }
    }
    for z in &mut plan.zonas {
        for v in &mut z.zone.polygon {
            let [x, y] = v;
            move_xy(x, y);
        }
    }
}

/// Compares the vertical datum of what comes in with the project's network heights and its
/// terrain (F17-12). Two declared datums that differ are an `E_DATUM` error: Redes does not
/// convert between geoid models. When one side is undeclared nothing can be checked, so it is a
/// warning, never a silent pass.
pub(crate) fn check_vertical_datum(
    network: VerticalDatum,
    terrain: Option<VerticalDatum>,
    incoming: VerticalDatum,
    origen: &str,
) -> Result<Option<String>, RedesError> {
    let existing = [
        ("las cotas de la red del proyecto", Some(network)),
        ("el terreno del proyecto", terrain),
    ];
    for (who, datum) in existing {
        let Some(datum) = datum else { continue };
        if datum.is_declared() && incoming.is_declared() && datum != incoming {
            return Err(redes_err!(
                Datum,
                "{origen} declara cotas en {} y {who} están en {}; Redes no convierte entre datums verticales: convierta en origen o declare el mismo datum",
                incoming.label(),
                datum.label()
            ));
        }
    }
    let declared_elsewhere = existing
        .iter()
        .find_map(|(who, d)| d.filter(|d| d.is_declared()).map(|d| (*who, d)));
    Ok(match declared_elsewhere {
        Some((who, d)) if !incoming.is_declared() => Some(format!(
            "{origen} no declara datum vertical y {who} están en {}: no se puede comprobar que las cotas casen",
            d.label()
        )),
        _ => None,
    })
}

/// Un objeto del plan. Los nombres de campo son el contrato: uno desconocido se rechaza con
/// `E_FMT_CAMPO` antes de leer nada (F12-15), porque antes se perdía en silencio.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
pub enum PlanObjeto {
    Nodo {
        #[serde(default)]
        codigo: String,
        familia: String,
        #[serde(default)]
        subtipo: String,
        e: f64,
        n: f64,
        /// Cota de solera (m).
        #[serde(default)]
        cota: Option<f64>,
        #[serde(default)]
        cota_terreno: Option<f64>,
        /// Cota de tapa. Si falta, queda ausente: no se copia el terreno (F12-03).
        #[serde(default)]
        cota_tapa: Option<f64>,
        /// Cota del eje de la tubería en el nudo (m), la de una red a presión (`Elev` de un
        /// nudo de EPANET). No es solera: va a `datos.cota_eje` y solo sirve para ubicar el
        /// nodo en altura (F12-15).
        #[serde(default)]
        cota_eje: Option<f64>,
        /// Diámetro interior del pozo o de la estructura, en **metros**.
        #[serde(default)]
        diametro: Option<f64>,
        /// Dispositivo de enlace (bomba, válvula, vertedero): nodos del origen que une sin tramo
        /// propio (F12-15). Ver [`crate::model::Enlace`].
        #[serde(default)]
        desde: Option<String>,
        #[serde(default)]
        hasta: Option<String>,
        #[serde(default)]
        attrs: BTreeMap<String, Value>,
        #[serde(default)]
        datos: BTreeMap<String, PlanDato>,
        /// Catalogue file of this object, relative to the plan (F20-00f): as `--tramos`.
        #[serde(default)]
        catalogo: Option<String>,
        /// The piece ends a line on purpose (F20-12): its free ports are meant, so `validar`
        /// does not report them. Kept as the attribute `extremo_libre`.
        #[serde(default)]
        extremo_libre: bool,
        /// The library element the node uses (F25-05, D132; docs/28 §8.1): the import resolves it
        /// in the layers and pins it, or the node keeps its fallback piece.
        #[serde(default)]
        elemento: Option<PlanElement>,
    },
    Arco {
        #[serde(default)]
        codigo: String,
        familia: String,
        #[serde(default)]
        subtipo: String,
        desde: String,
        hasta: String,
        /// Diámetro **nominal** (DN), mm.
        #[serde(default)]
        diametro_mm: Option<u32>,
        /// Diámetro **interior** (mm), el que dan SWMM o EPANET. Va a `attrs.diametro_interior`.
        #[serde(default)]
        diametro_interior_mm: Option<f64>,
        /// Forma de la sección (lista `seccion` de la familia). Va a `attrs.seccion`.
        #[serde(default)]
        seccion: Option<String>,
        /// Alto y ancho interiores de una sección no circular (m). Van a `datos.altura_seccion`
        /// y `datos.ancho_seccion`; nunca se convierten en un DN.
        #[serde(default)]
        alto_m: Option<f64>,
        #[serde(default)]
        ancho_m: Option<f64>,
        /// Solera (fondo interior) del tramo en su inicio y su fin, si el origen la declara.
        #[serde(default)]
        cota_solera_inicio: Option<f64>,
        #[serde(default)]
        cota_solera_fin: Option<f64>,
        /// What the link's heights stand for: `eje`, `solera` or `clave` (D27). Required for the
        /// Z of a pressure link's vertices; see [`link_height_reference`].
        #[serde(default)]
        referencia_z: Option<String>,
        /// Vértices `[E,N,Z]` (Z en la referencia `referencia_z`) o `[E,N]` (sin Z: se
        /// interpola, ver F12-15).
        #[serde(default)]
        vertices: Vec<Vec<f64>>,
        #[serde(default)]
        attrs: BTreeMap<String, Value>,
        #[serde(default)]
        datos: BTreeMap<String, PlanDato>,
        /// Catalogue file of this object, relative to the plan (F20-00f): as `--tramos`.
        #[serde(default)]
        catalogo: Option<String>,
    },
}

impl PlanObjeto {
    /// Code and catalogue file of an object that names one.
    fn named_catalogue(&self) -> Option<(&str, &str)> {
        let (PlanObjeto::Nodo {
            codigo, catalogo, ..
        }
        | PlanObjeto::Arco {
            codigo, catalogo, ..
        }) = self;
        catalogo
            .as_deref()
            .filter(|f| !f.trim().is_empty())
            .map(|f| (codigo.as_str(), f))
    }
}

/// The element a plan node names: its reference, the parameters of the variant and where the
/// delivery took it from.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlanElement {
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(rename = "parametros", default)]
    pub parameters: BTreeMap<String, serde_json::Value>,
    #[serde(rename = "fuente", default)]
    pub source: String,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct PlanDato {
    pub valor: f64,
    #[serde(default)]
    pub unidad: String,
    #[serde(default)]
    pub fuente: String,
}

// ---------------------------------------------------------------------------------------------
// Campos del contrato (F12-15). Un campo que no está aquí se rechaza: antes se perdía en silencio.

const CAMPOS_RAIZ: &[&str] = &["schema", "proyecto", "terreno", "objetos", "zonas"];
const ZONE_FIELDS: &[&str] = &["nombre", "codigos", "poligono", "catalogos"];
const ZONE_CATALOGUE_FIELDS: &[&str] = &["archivo", "red"];
const CAMPOS_PROYECTO: &[&str] = &[
    "nombre",
    "crs",
    "transformacion",
    "epoca",
    "datum_vertical",
    "fuente_app",
    "fuente_archivo",
];
const CAMPOS_NODO: &[&str] = &[
    "tipo",
    "codigo",
    "familia",
    "subtipo",
    "e",
    "n",
    "cota",
    "cota_terreno",
    "cota_tapa",
    "cota_eje",
    "diametro",
    "desde",
    "hasta",
    "attrs",
    "datos",
    "catalogo",
    "extremo_libre",
    "elemento",
];
const CAMPOS_ARCO: &[&str] = &[
    "tipo",
    "codigo",
    "familia",
    "subtipo",
    "desde",
    "hasta",
    "diametro_mm",
    "diametro_interior_mm",
    "seccion",
    "alto_m",
    "ancho_m",
    "cota_solera_inicio",
    "cota_solera_fin",
    "referencia_z",
    "vertices",
    "attrs",
    "datos",
    "catalogo",
];
const CAMPOS_DATO: &[&str] = &["valor", "unidad", "fuente"];
const ELEMENT_FIELDS: &[&str] = &["ref", "parametros", "fuente"];

/// Nombres que un agente escribe a menudo en lugar del del contrato. La distancia de edición no
/// los encuentra (`trazado` no se parece a `vertices`).
const SINONIMOS: &[(&str, &str)] = &[
    ("trazado", "vertices"),
    ("geometria", "vertices"),
    ("coordenadas", "vertices"),
    ("puntos", "vertices"),
    ("polilinea", "vertices"),
    ("dn", "diametro_mm"),
    ("diametro_nominal", "diametro_mm"),
    ("di", "diametro_interior_mm"),
    ("diametro_interior", "diametro_interior_mm"),
    ("solera", "cota"),
    ("cota_solera", "cota"),
    ("cota_fondo", "cota"),
    ("rasante", "cota_terreno"),
    ("cota_rasante", "cota_terreno"),
    ("terreno", "cota_terreno"),
    ("tapa", "cota_tapa"),
    ("eje", "cota_eje"),
    ("referencia", "referencia_z"),
    ("referencia_cota", "referencia_z"),
    ("cota_referencia", "referencia_z"),
    ("x", "e"),
    ("y", "n"),
    ("este", "e"),
    ("norte", "n"),
    ("inicio", "desde"),
    ("fin", "hasta"),
    ("nodo_inicio", "desde"),
    ("nodo_fin", "hasta"),
    ("from", "desde"),
    ("to", "hasta"),
    ("id", "codigo"),
    ("nombre", "codigo"),
    ("forma", "seccion"),
    ("alto", "alto_m"),
    ("altura", "alto_m"),
    ("ancho", "ancho_m"),
    ("atributos", "attrs"),
    ("unidades", "unidad"),
];

/// Distancia de edición (Levenshtein) entre dos textos cortos.
fn distancia(a: &str, b: &str) -> usize {
    let b: Vec<char> = b.chars().collect();
    let mut fila: Vec<usize> = (0..=b.len()).collect();
    for (i, ca) in a.chars().enumerate() {
        let mut diag = fila[0];
        fila[0] = i + 1;
        for (j, cb) in b.iter().enumerate() {
            let arriba = fila[j + 1];
            fila[j + 1] = (diag + usize::from(ca != *cb))
                .min(arriba + 1)
                .min(fila[j] + 1);
            diag = arriba;
        }
    }
    fila[b.len()]
}

/// El campo válido más parecido a `campo`, si lo hay.
fn sugerencia(campo: &str, validos: &[&'static str]) -> Option<&'static str> {
    let c = campo.to_lowercase();
    if let Some((_, s)) = SINONIMOS.iter().find(|(k, _)| *k == c) {
        // Solo si el sinónimo es válido aquí (`nombre` es válido en `proyecto`, no en un objeto).
        return validos.iter().find(|v| *v == s).copied();
    }
    let tope = (c.chars().count() / 3).max(2);
    validos
        .iter()
        .map(|v| (distancia(&c, v), *v))
        .filter(|(d, _)| *d <= tope)
        .min_by_key(|(d, _)| *d)
        .map(|(_, v)| v)
}

/// Comprueba que el plan solo usa campos del contrato. Devuelve `E_FMT_CAMPO` con **todos** los
/// campos desconocidos, el objeto donde están y el nombre válido más parecido.
fn revisar_campos(v: &serde_json::Value) -> Result<(), RedesError> {
    use serde_json::Value as J;
    let mut malos: Vec<String> = Vec::new();
    let mut revisa = |donde: &str, obj: &serde_json::Map<String, J>, validos: &[&'static str]| {
        for k in obj.keys().filter(|k| !validos.contains(&k.as_str())) {
            let pista = match sugerencia(k, validos) {
                Some(s) => format!(" (¿quiso decir «{s}»?)"),
                None => format!(" (válidos: {})", validos.join(", ")),
            };
            malos.push(format!("{donde}: «{k}»{pista}"));
        }
    };
    let Some(raiz) = v.as_object() else {
        return Ok(()); // serde dirá qué falla
    };
    revisa("raíz", raiz, CAMPOS_RAIZ);
    if let Some(pr) = raiz.get("proyecto").and_then(J::as_object) {
        revisa("proyecto", pr, CAMPOS_PROYECTO);
    }
    for (i, o) in raiz
        .get("objetos")
        .and_then(J::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some(o) = o.as_object() else { continue };
        let tipo = o.get("tipo").and_then(J::as_str).unwrap_or("");
        let codigo = o.get("codigo").and_then(J::as_str).unwrap_or("");
        let donde = format!("objetos[{i}] ({tipo} {codigo})");
        let validos = match tipo {
            "nodo" => CAMPOS_NODO,
            "arco" => CAMPOS_ARCO,
            _ => continue, // tipo desconocido: lo rechaza serde con su nombre
        };
        revisa(&donde, o, validos);
        for (k, d) in o.get("datos").and_then(J::as_object).into_iter().flatten() {
            if let Some(d) = d.as_object() {
                revisa(&format!("{donde}.datos.{k}"), d, CAMPOS_DATO);
            }
        }
        if let Some(e) = o.get("elemento").and_then(J::as_object) {
            revisa(&format!("{donde}.elemento"), e, ELEMENT_FIELDS);
        }
    }
    for (i, z) in raiz
        .get("zonas")
        .and_then(J::as_array)
        .into_iter()
        .flatten()
        .enumerate()
    {
        let Some(z) = z.as_object() else { continue };
        revisa(&format!("zonas[{i}]"), z, ZONE_FIELDS);
        for (k, c) in z
            .get("catalogos")
            .and_then(J::as_array)
            .into_iter()
            .flatten()
            .enumerate()
        {
            if let Some(c) = c.as_object() {
                revisa(
                    &format!("zonas[{i}].catalogos[{k}]"),
                    c,
                    ZONE_CATALOGUE_FIELDS,
                );
            }
        }
    }
    if malos.is_empty() {
        Ok(())
    } else {
        Err(redes_err!(
            FormatField,
            "el plan usa campos que no son del contrato redes.plan/1 y se perderían: {}",
            malos.join("; ")
        ))
    }
}

// ---------------------------------------------------------------------------------------------
// Unidades (F12-15): se avisa de lo que parece un error de unidad; nunca se corrige.

/// Diámetro de un pozo o estructura (m) mayor que esto: casi seguro está en mm.
const DIAMETRO_NODO_MAX_M: f64 = 20.0;
/// DN o DI de un tubo (mm) menor que esto: casi seguro está en m o en pulgadas.
const DIAMETRO_TUBO_MIN_MM: f64 = 10.0;
/// Alto o ancho de una sección (m) mayor que esto: casi seguro está en mm.
const SECCION_MAX_M: f64 = 20.0;

fn aviso_diametro_nodo(rep: &mut ImportReport, codigo: &str, campo: &str, d: f64) {
    if d > DIAMETRO_NODO_MAX_M {
        rep.avisos.push(format!(
            "nodo {codigo}: {campo} = {d} m es mayor que {DIAMETRO_NODO_MAX_M} m; ¿está en mm? El diámetro del nodo va en metros (se importa tal cual)"
        ));
    }
}

fn aviso_diametro_tubo(rep: &mut ImportReport, codigo: &str, campo: &str, d: f64) {
    if d > 0.0 && d < DIAMETRO_TUBO_MIN_MM {
        rep.avisos.push(format!(
            "arco {codigo}: {campo} = {d} mm es menor que {DIAMETRO_TUBO_MIN_MM} mm; ¿está en m o en pulgadas? El diámetro del tubo va en mm (se importa tal cual)"
        ));
    }
}

/// Opciones de un atributo de lista de una familia, si lo es.
fn opciones(familia: &str, attr: &str) -> Option<&'static [&'static str]> {
    match crate::families::family(familia)?.attr(attr)?.ty {
        crate::families::AttrType::Enum(v) => Some(v),
        _ => None,
    }
}

/// RD-M1, D71: every list attribute the plan declares is checked against the family's list, and
/// the one naming the kind against the subtype. What does not match is kept as declared and
/// reported: it is a discrepancy of the source, not something to correct.
fn warn_list_attrs(
    object: &str,
    familia: &str,
    subtipo: &str,
    attrs: &BTreeMap<String, Value>,
    rep: &mut ImportReport,
) {
    let Some(def) = crate::families::family(familia) else {
        return;
    };
    let kind = def.kind_attr().map(|a| a.key);
    for (key, value) in attrs {
        let Some(lista) = opciones(familia, key) else {
            continue;
        };
        let text = value.as_str().unwrap_or_default();
        if !lista.contains(&text) {
            rep.avisos.push(format!(
                "{object}: attrs.{key} = {} no está en la lista de {familia} ({}); se importa tal cual",
                serde_json::to_string(value).unwrap_or_default(),
                lista.join(", ")
            ));
        } else if kind == Some(key.as_str()) && text != subtipo {
            rep.avisos.push(format!(
                "{object}: attrs.{key} = «{text}» y el subtipo «{subtipo}» no dicen lo mismo; se importan tal cual"
            ));
        }
    }
}

/// Where a plan link's heights come from, to tell their reference (D27).
struct LinkHeights<'a> {
    declared: Option<&'a str>,
    pressure: bool,
    declares_inverts: bool,
    vertices_have_z: bool,
    ends_on_axis: bool,
}

/// The reference of a plan link's heights and, when the plan did not write `referencia_z`, the
/// field that tells it (D27): `cota_solera_*` are inverts, a gravity link's heights are inverts by
/// the contract, and a pressure link between two `cota_eje` runs on that axis. A pressure link
/// whose vertex Z comes without a reference keeps it unknown (`None`): nothing is assumed.
fn link_height_reference(
    h: LinkHeights,
) -> Result<Option<(HeightReference, Option<&'static str>)>, String> {
    if let Some(text) = h.declared {
        let r = HeightReference::parse(text)
            .ok_or_else(|| format!("referencia_z «{text}» no es eje, solera ni clave (D27)"))?;
        if h.declares_inverts && r != HeightReference::Solera {
            return Err(format!(
                "cota_solera_inicio/fin con referencia_z «{text}»: una solera no es esa referencia y no se convierte (D27)"
            ));
        }
        return Ok(Some((r, None)));
    }
    Ok(if h.declares_inverts {
        Some((HeightReference::Solera, Some("cota_solera_inicio/fin")))
    } else if !h.pressure {
        Some((
            HeightReference::Solera,
            Some("tramo por gravedad (redes.plan/1)"),
        ))
    } else if !h.vertices_have_z && h.ends_on_axis {
        Some((HeightReference::Eje, Some("cota_eje de sus nodos")))
    } else {
        None
    })
}

/// The pipe axis height the source declared at a pressure node (`datos.cota_eje`, F12-15).
fn axis_height(n: &Node) -> Option<f64> {
    n.datos
        .get("cota_eje")
        .map(|d| d.valor)
        .filter(|z| z.is_finite())
}

enum Vertices {
    Con(Vec<P3>),
    SinZ(Vec<P2>),
}

fn leer_vertices(v: &[Vec<f64>]) -> Result<Vertices, String> {
    if v.iter().flatten().any(|c| !c.is_finite()) {
        return Err("vértice con una coordenada no finita".into());
    }
    if v.iter().all(|c| c.len() == 3) {
        Ok(Vertices::Con(
            v.iter().map(|c| P3::new(c[0], c[1], c[2])).collect(),
        ))
    } else if v.iter().all(|c| c.len() == 2) {
        Ok(Vertices::SinZ(
            v.iter().map(|c| P2::new(c[0], c[1])).collect(),
        ))
    } else {
        Err("los vértices deben ser todos [E,N,Z] o todos [E,N] (sin Z)".into())
    }
}

/// Z por longitud en planta entre `z0` y `z1` (geometría de dibujo, no dato).
fn interpolar_z(planta: &[P2], z0: f64, z1: f64) -> Vec<P3> {
    let mut total = 0.0;
    let mut acum = vec![0.0];
    for w in planta.windows(2) {
        total += w[0].dist(w[1]);
        acum.push(total);
    }
    planta
        .iter()
        .zip(&acum)
        .map(|(q, s)| {
            let t = if total > 0.0 { s / total } else { 0.0 };
            P3::new(q.x, q.y, z0 + (z1 - z0) * t)
        })
        .collect()
}

/// Importa un plan JSON y lo aplica al proyecto.
///
/// Para validar sin escribir (`--dry-run`), se llama sobre una copia del proyecto: el informe es
/// el mismo que el de la importación real.
///
/// All or nothing: a catalogue the plan names that cannot be imported or assigned fails the whole
/// plan with the catalogue's own error, and the project stays as it was (F20-00f).
///
/// The files are read through `fuentes` (F15-14d); the journal entry is `aplicar`'s.
pub fn import_plan(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
) -> Result<ImportReport, RedesError> {
    import_plan_from(p, fuentes, path, &SourceCrs::default())
}

/// [`import_plan`] with the command line's `--crs` and `--transformacion`.
pub fn import_plan_from(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
) -> Result<ImportReport, RedesError> {
    import_plan_flipping(p, fuentes, path, given, false)
}

/// [`import_plan_from`] that, with `flip_terraces`, flips the false terraces of the terrain the
/// plan brings before its nodes read their ground height from it (`--sin-terrazas`, F21-08c).
pub fn import_plan_flipping(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
    flip_terraces: bool,
) -> Result<ImportReport, RedesError> {
    let text = fuentes.leer_texto(path)?;
    import_plan_all_or_nothing(p, fuentes, &text, path, given, flip_terraces)
}

/// [`import_plan_from`] of a plan already read (F15-08). `origin` names the plan in the project's
/// sources, and its folder is where `fuentes` gives the catalogues the plan names.
pub fn import_plan_text(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    text: &str,
    origin: &Path,
    given: &SourceCrs,
) -> Result<ImportReport, RedesError> {
    import_plan_all_or_nothing(p, fuentes, text, origin, given, false)
}

fn import_plan_all_or_nothing(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    text: &str,
    origin: &Path,
    given: &SourceCrs,
    flip_terraces: bool,
) -> Result<ImportReport, RedesError> {
    let mut work = p.clone();
    let rep = import_plan_into(&mut work, fuentes, text, origin, given, flip_terraces)?;
    *p = work;
    Ok(rep)
}

fn import_plan_into(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    text: &str,
    path: &Path,
    given: &SourceCrs,
    flip_terraces: bool,
) -> Result<ImportReport, RedesError> {
    let mut plan = read_plan(text)?;
    let dropped_implantation = check_plan_implantation(&mut plan)?;
    let incoming = plan_crs(p, &mut plan, given)?;
    let was_empty = p.is_empty();
    let zones: Vec<Zone> = plan.zonas.iter().map(|z| z.zone.clone()).collect();
    check_zones(&zones)?;
    let mut rep = plan_report(p, &plan, &incoming)?;
    rep.avisos.extend(dropped_implantation);
    let fuente_plan = plan_source(&plan.proyecto);
    import_plan_terrain(p, &plan, flip_terraces, &mut rep);
    let codes = import_plan_nodes(p, &plan, &fuente_plan, &mut rep);
    import_plan_links(p, &plan, &codes, &fuente_plan, &mut rep);
    store_zones(p, &zones, &mut rep);
    record_plan_source(p, &plan.proyecto, path, &incoming, rep.sin_terrazas);
    adopt_plan_project(p, &plan.proyecto, &incoming, was_empty);
    let plan_dir = path.parent().unwrap_or(Path::new(""));
    assign_plan_catalogues(p, fuentes, &plan, plan_dir, &mut rep)?;
    Ok(rep)
}

/// The plan read and checked against the contract: its version and its field names, before
/// anything is touched.
fn read_plan(text: &str) -> Result<Plan, RedesError> {
    let crudo: serde_json::Value =
        serde_json::from_str(text).map_err(|e| redes_err!(FormatParse, "{e}"))?;
    comprobar_version_plan(&crudo)?;
    revisar_campos(&crudo)?;
    let plan = serde_json::from_str(text).map_err(|e| redes_err!(FormatParse, "{e}"))?;
    check_plan_data_complete(&plan)?;
    Ok(plan)
}

/// D146: every `dato` of the plan brings its unit and its source; a missing, empty or blank one
/// refuses the whole plan, every fault at once, and nothing is filled in.
fn check_plan_data_complete(plan: &Plan) -> Result<(), RedesError> {
    let mut faults = Vec::new();
    for o in &plan.objetos {
        let (class, codigo, datos) = match o {
            PlanObjeto::Nodo { codigo, datos, .. } => ("nodo", codigo, datos),
            PlanObjeto::Arco { codigo, datos, .. } => ("tramo", codigo, datos),
        };
        for (key, d) in datos {
            let missing = match (d.unidad.trim().is_empty(), d.fuente.trim().is_empty()) {
                (true, true) => "«unidad» y «fuente»",
                (true, false) => "«unidad»",
                (false, true) => "«fuente»",
                (false, false) => continue,
            };
            faults.push(format!("{class} {codigo}: datos.{key}: falta {missing}"));
        }
    }
    if faults.is_empty() {
        Ok(())
    } else {
        Err(redes_err!(
            FormatField,
            "dato sin unidad o sin fuente (D146): {}",
            faults.join("; ")
        ))
    }
}

/// D96 a: a node's implantation keys checked against their unit and the values they admit, every
/// fault at once and before anything is touched; on a link they are dropped with a warning, since
/// only a structure sits on a platform.
fn check_plan_implantation(plan: &mut Plan) -> Result<Vec<String>, RedesError> {
    let mut refused = Vec::new();
    let mut dropped = Vec::new();
    for o in &mut plan.objetos {
        match o {
            PlanObjeto::Nodo { codigo, datos, .. } => {
                for (key, d) in datos.iter() {
                    if let Some(why) = crate::implantation::refusal(key, d.valor, &d.unidad) {
                        refused.push(format!("nodo {codigo}: datos.{key}: {why}"));
                    }
                }
            }
            PlanObjeto::Arco { codigo, datos, .. } => datos.retain(|key, _| {
                let keep = !crate::implantation::is_implantation_key(key);
                if !keep {
                    dropped.push(format!(
                        "tramo {codigo}: datos.{key} descartado: solo una estructura (nodo) se implanta (D96)"
                    ));
                }
                keep
            }),
        }
    }
    if refused.is_empty() {
        Ok(dropped)
    } else {
        Err(redes_err!(
            FormatField,
            "implantación mal declarada (D96): {}",
            refused.join("; ")
        ))
    }
}

/// The plan's CRS checked against the project's and its coordinates moved to it (F12-13): the
/// CRS is checked before anything is touched.
fn plan_crs(p: &Project, plan: &mut Plan, given: &SourceCrs) -> Result<IncomingCrs, RedesError> {
    let incoming = incoming_crs(
        p,
        &plan.proyecto.crs,
        &plan.proyecto.transformation,
        plan.proyecto.epoch,
        given,
        "el plan",
    )?;
    check_coordinates(
        &incoming.reprojection.source,
        plan_coordinates(plan),
        "el plan",
    )?;
    check_area_of_use(
        &incoming.reprojection.source,
        || plan_coordinates(plan),
        "el plan",
    )?;
    reproject_plan(plan, &incoming);
    Ok(incoming)
}

/// The report a plan import starts with: its epochs, its vertical datum against the project's and
/// the CRS it was adopted or reprojected from.
fn plan_report(
    p: &Project,
    plan: &Plan,
    incoming: &IncomingCrs,
) -> Result<ImportReport, RedesError> {
    let mut rep = ImportReport {
        formato: "plan".into(),
        epoch_warnings: incoming.epoch_mix(p),
        ..Default::default()
    };
    // The plan's own terrain replaces the project's: only the network heights are compared then.
    let kept_terrain = if plan.terreno.is_empty() {
        p.terrain.as_ref().map(|t| t.vertical_datum)
    } else {
        None
    };
    rep.avisos.extend(check_vertical_datum(
        p.vertical_datum,
        kept_terrain,
        plan.proyecto.datum_vertical,
        "el plan",
    )?);
    rep.avisos.extend(incoming.adopted.clone());
    rep.reproyeccion = incoming.record();
    Ok(rep)
}

/// Fuente de los `datos` que salen de un campo del plan (cota_eje, alto_m…).
fn plan_source(proyecto: &PlanProyecto) -> String {
    let app = if proyecto.fuente_app.is_empty() {
        "plan"
    } else {
        proyecto.fuente_app.as_str()
    };
    if proyecto.fuente_archivo.is_empty() {
        app.to_string()
    } else {
        format!(
            "{app} ({})",
            crate::base::delivery_file_name(&proyecto.fuente_archivo)
        )
    }
}

/// A length in metres the plan declared, with the plan as its source.
fn dato_m(valor: f64, fuente_plan: &str) -> Dato {
    Dato {
        valor,
        unidad: "m".into(),
        fuente: fuente_plan.to_string(),
    }
}

/// The plan's own terrain replaces the project's reference surface.
fn import_plan_terrain(p: &mut Project, plan: &Plan, flip_terraces: bool, rep: &mut ImportReport) {
    if plan.terreno.is_empty() {
        return;
    }
    let pts = plan
        .terreno
        .iter()
        .map(|v| SurfacePoint::new(v[0], v[1], v[2]))
        .collect::<Vec<_>>();
    rep.puntos_terreno = pts.len();
    let mut tin = Terrain::build(&plan.proyecto.nombre, pts);
    tin.vertical_datum = plan.proyecto.datum_vertical;
    if flip_terraces {
        rep.sin_terrazas = Some(crate::terrain_terraces::flip_flat_triangles(&mut tin));
    }
    p.replace_reference(tin);
}

/// A link device of the plan (F12-15) waiting for every node: its id, code and the codes of the
/// nodes it joins.
type PendingDevice = (ElementId, String, Option<String>, Option<String>);

/// The plan's nodes, then the link devices among them. Gives the index of codes the links
/// resolve `desde`/`hasta` with.
fn import_plan_nodes(
    p: &mut Project,
    plan: &Plan,
    fuente_plan: &str,
    rep: &mut ImportReport,
) -> BTreeMap<String, ElementId> {
    let mut codes: BTreeMap<String, ElementId> = BTreeMap::new();
    let mut devices: Vec<PendingDevice> = Vec::new();
    for o in &plan.objetos {
        let Some(read) = plan_node(p, o, fuente_plan, rep) else {
            continue;
        };
        let code = read.node.code.clone();
        match p.add_node(read.node) {
            Ok(id) => {
                codes.insert(code.clone(), id);
                rep.nodos += 1;
                if read.desde.is_some() || read.hasta.is_some() {
                    devices.push((id, code, read.desde.clone(), read.hasta.clone()));
                }
            }
            Err(e) => rep.descartados.push(format!("nodo {}: {e}", read.codigo)),
        }
    }
    link_plan_devices(p, devices, &codes, rep);
    codes
}

/// A plan node ready to add, with the code the plan gave and the nodes it joins as a device.
struct PlanNodeRead<'a> {
    node: Node,
    codigo: &'a str,
    desde: &'a Option<String>,
    hasta: &'a Option<String>,
}

/// The node `o` describes, if it is a node that can be placed in height.
fn plan_node<'a>(
    p: &Project,
    o: &'a PlanObjeto,
    fuente_plan: &str,
    rep: &mut ImportReport,
) -> Option<PlanNodeRead<'a>> {
    let PlanObjeto::Nodo {
        codigo,
        familia,
        subtipo,
        e,
        n,
        cota,
        cota_terreno,
        cota_tapa,
        cota_eje,
        diametro,
        desde,
        hasta,
        attrs,
        datos,
        extremo_libre,
        elemento,
        ..
    } = o
    else {
        return None;
    };
    let declared = DeclaredNodeHeights {
        solera: *cota,
        terreno: *cota_terreno,
        tapa: *cota_tapa,
        eje: *cota_eje,
    };
    let heights = node_heights(p, codigo, P2::new(*e, *n), declared, rep)?;
    let mut ds = to_datos(datos);
    if let Some(z) = cota_eje {
        ds.insert("cota_eje".to_string(), dato_m(*z, fuente_plan));
    }
    let ty = if subtipo.is_empty() {
        default_subtype(familia)
    } else {
        subtipo.clone()
    };
    warn_list_attrs(&format!("nodo {codigo}"), familia, &ty, attrs, rep);
    let node = Node {
        id: ElementId::new(0, 0),
        family: familia.clone(),
        ty,
        code: if codigo.is_empty() {
            p.next_code(familia)
        } else {
            codigo.clone()
        },
        pos: P2::new(*e, *n),
        // Lo ausente guarda solo un valor de dibujo (la cota de arriba que sí hay, o la
        // solera): la pieza queda plana y `sin_dato` impide mostrarlo como dato.
        z_terrain: heights.terreno.unwrap_or(heights.dibujo),
        z_rim: heights.tapa.unwrap_or(heights.dibujo),
        z_invert: heights.solera.unwrap_or(heights.dibujo),
        attrs: node_attrs(attrs, *extremo_libre, *diametro, codigo, rep),
        datos: ds,
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        modelo: None,
        elemento: elemento.as_ref().map(|e| asked_element(e, fuente_plan)),
        deleted: false,
        sin_dato: heights.sin_dato,
    };
    Some(PlanNodeRead {
        node,
        codigo,
        desde,
        hasta,
    })
}

/// The element a plan node asks for, not yet looked for in the layers: the import pins it next
/// (`library_pin`). Without its own source it takes the plan's.
fn asked_element(e: &PlanElement, fuente_plan: &str) -> NodeElement {
    NodeElement {
        asked: e.reference.trim().to_string(),
        pinned: None,
        parameters: e.parameters.clone(),
        source: if e.source.trim().is_empty() {
            fuente_plan.to_string()
        } else {
            e.source.clone()
        },
        missing: None,
    }
}

/// The heights a plan node declares.
struct DeclaredNodeHeights {
    solera: Option<f64>,
    terreno: Option<f64>,
    tapa: Option<f64>,
    eje: Option<f64>,
}

/// A node's heights as data, the height it is drawn at and the data it lacks.
struct NodeHeights {
    solera: Option<f64>,
    terreno: Option<f64>,
    tapa: Option<f64>,
    dibujo: f64,
    sin_dato: Vec<String>,
}

/// F12-03: nada se rellena. La cota de terreno puede salir del TIN que trae el mismo plan (es un
/// dato del origen, y se avisa); la solera y la tapa, solo del plan. `None`, with the node
/// discarded, when there is no height at all to place it.
fn node_heights(
    p: &Project,
    codigo: &str,
    planta: P2,
    declared: DeclaredNodeHeights,
    rep: &mut ImportReport,
) -> Option<NodeHeights> {
    let cota_terreno = declared.terreno;
    let del_tin = cota_terreno
        .is_none()
        .then(|| p.terrain.as_ref().and_then(|t| t.z_at(planta)))
        .flatten();
    let zt = cota_terreno.or(del_tin);
    let (zs, zr) = (declared.solera, declared.tapa);
    // La cota del eje (red a presión) solo ubica el nodo cuando no hay otra: no es
    // solera, ni terreno, ni tapa (F12-15).
    let Some(dibujo) = zr.or(zt).or(zs).or(declared.eje) else {
        rep.descartados.push(format!(
            "nodo {codigo}: sin ninguna cota (solera, tapa, terreno ni eje, y sin TIN en su planta): no se puede ubicar en altura"
        ));
        return None;
    };
    let mut sin_dato = Vec::new();
    for (falta, clave) in [
        (zt.is_none(), crate::model::COTA_TERRENO),
        (zr.is_none(), crate::model::COTA_TAPA),
        (zs.is_none(), crate::model::COTA_SOLERA),
    ] {
        if falta {
            sin_dato.push(clave.to_string());
        }
    }
    if del_tin.is_some() {
        rep.avisos.push(format!(
            "nodo {codigo}: cota_terreno tomada del TIN del plan"
        ));
    }
    if !sin_dato.is_empty() {
        let plano = zs.is_none() || (zt.is_none() && zr.is_none());
        rep.avisos.push(format!(
            "nodo {codigo}: sin {} (se muestra «—»{})",
            sin_dato.join(", "),
            match (plano, zr.or(zt).or(zs).is_none()) {
                (true, true) => "; se dibuja plano, a la cota del eje",
                (true, false) => "; se dibuja plano, sin altura",
                _ => "",
            }
        ));
    }
    Some(NodeHeights {
        solera: zs,
        terreno: zt,
        tapa: zr,
        dibujo,
        sin_dato,
    })
}

/// A plan node's attributes: the declared ones, `extremo_libre` (F20-12) and the inner diameter,
/// whose size is checked.
fn node_attrs(
    attrs: &BTreeMap<String, Value>,
    extremo_libre: bool,
    diametro: Option<f64>,
    codigo: &str,
    rep: &mut ImportReport,
) -> BTreeMap<String, Value> {
    let mut a = attrs.clone();
    if extremo_libre {
        a.insert(crate::validar::FREE_END.to_string(), Value::Bool(true));
    }
    if let Some(d) = diametro {
        aviso_diametro_nodo(rep, codigo, "diametro", d);
        a.insert("diametro_interior".to_string(), Value::Num(d));
    } else if let Some(d) = a.get("diametro_interior").and_then(Value::as_f64) {
        aviso_diametro_nodo(rep, codigo, "attrs.diametro_interior", d);
    }
    a
}

/// Dispositivos de enlace (F12-15): la bomba o la válvula une sus nodos sin tramo inventado.
fn link_plan_devices(
    p: &mut Project,
    devices: Vec<PendingDevice>,
    codes: &BTreeMap<String, ElementId>,
    rep: &mut ImportReport,
) {
    for (id, code, desde, hasta) in devices {
        let mut resuelve = |lado: &str, c: Option<String>| -> Option<ElementId> {
            let c = c?;
            let otro = codes
                .get(&c)
                .copied()
                .or_else(|| p.node_by_code(&c).map(|n| n.id));
            match otro {
                Some(o) if o == id => {
                    rep.avisos.push(format!(
                        "nodo {code}: {lado} «{c}» es el propio nodo; se ignora"
                    ));
                    None
                }
                Some(o) => Some(o),
                None => {
                    rep.avisos.push(format!(
                        "nodo {code}: {lado} «{c}» no existe; el dispositivo queda sin unir por ese lado"
                    ));
                    None
                }
            }
        };
        let (d, h) = (resuelve("desde", desde), resuelve("hasta", hasta));
        if d.is_some() || h.is_some() {
            p.enlaces.push(crate::model::Enlace {
                dispositivo: id,
                desde: d,
                hasta: h,
            });
        }
    }
}

/// The plan's links, each between two nodes already imported.
fn import_plan_links(
    p: &mut Project,
    plan: &Plan,
    codes: &BTreeMap<String, ElementId>,
    fuente_plan: &str,
    rep: &mut ImportReport,
) {
    for o in &plan.objetos {
        let Some((codigo, built)) = plan_link(p, o, codes, fuente_plan, rep) else {
            continue;
        };
        match built.map(|link| p.add_link(link)) {
            Ok(Ok(_)) => rep.arcos += 1,
            Ok(Err(e)) => rep.descartados.push(format!("arco {codigo}: {e}")),
            Err(why) => rep.descartados.push(format!("arco {codigo}: {why}")),
        }
    }
}

/// The link `o` describes, if it is a link, with the code the plan gave: built, or why it is
/// left out.
fn plan_link<'a>(
    p: &Project,
    o: &'a PlanObjeto,
    codes: &BTreeMap<String, ElementId>,
    fuente_plan: &str,
    rep: &mut ImportReport,
) -> Option<(&'a str, Result<Link, String>)> {
    let PlanObjeto::Arco {
        codigo,
        familia,
        subtipo,
        desde,
        hasta,
        diametro_mm,
        diametro_interior_mm,
        seccion,
        alto_m,
        ancho_m,
        cota_solera_inicio,
        cota_solera_fin,
        referencia_z,
        vertices,
        attrs,
        datos,
        ..
    } = o
    else {
        return None;
    };
    let built = (|| {
        let missing_end = || format!("extremo inexistente ({desde} → {hasta})");
        let (Some(&from), Some(&to)) = (codes.get(desde), codes.get(hasta)) else {
            return Err(missing_end());
        };
        let verts = leer_vertices(vertices)?;
        let mut a_attrs = section_attrs(familia, attrs, seccion.as_deref())?;
        let (Some(a), Some(b)) = (p.node(from), p.node(to)) else {
            return Err(missing_end());
        };
        let ty = if subtipo.is_empty() {
            default_subtype(familia)
        } else {
            subtipo.clone()
        };
        warn_list_attrs(&format!("arco {codigo}"), familia, &ty, attrs, rep);
        let reference = link_height_reference(LinkHeights {
            declared: referencia_z.as_deref(),
            pressure: crate::topology::es_a_presion(familia, &ty),
            declares_inverts: cota_solera_inicio.is_some() || cota_solera_fin.is_some(),
            vertices_have_z: matches!(&verts, Vertices::Con(v) if v.len() >= 2),
            ends_on_axis: axis_height(a).is_some() && axis_height(b).is_some(),
        })?;
        let ends = LinkEnds::new(a, b, reference, (*cota_solera_inicio, *cota_solera_fin));
        let mut sin_dato = Vec::new();
        let path = link_path(
            verts,
            &ends,
            reference.is_some(),
            codigo,
            &mut sin_dato,
            rep,
        );
        let dn = diametro_mm.filter(|d| *d > 0);
        if dn.is_none() {
            sin_dato.push(crate::model::DIAMETRO_NOMINAL.to_string());
        }
        link_diameters(dn, *diametro_interior_mm, attrs, &mut a_attrs, codigo, rep);
        let ds = section_datos(datos, *alto_m, *ancho_m, fuente_plan, codigo, rep);
        warn_missing_link_data(&sin_dato, codigo, rep);
        Ok(Link {
            id: ElementId::new(0, 0),
            family: familia.clone(),
            ty,
            code: if codigo.is_empty() {
                p.next_code(familia)
            } else {
                codigo.clone()
            },
            from,
            to,
            path,
            // Sin DN declarado queda 0 («sin dato»), no 200 (F12-03).
            d_mm: dn.unwrap_or(0),
            attrs: a_attrs,
            datos: ds,
            estado: EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            cota_solera_inicio: *cota_solera_inicio,
            cota_solera_fin: *cota_solera_fin,
            deleted: false,
            sin_dato,
            modelo: None,
            height_reference: declared_reference(reference, fuente_plan),
        })
    })();
    Some((codigo, built))
}

/// The link's attributes with its section shape, which must be in the family's `seccion` list.
fn section_attrs(
    familia: &str,
    attrs: &BTreeMap<String, Value>,
    seccion: Option<&str>,
) -> Result<BTreeMap<String, Value>, String> {
    let mut a_attrs = attrs.clone();
    let Some(s) = seccion else {
        return Ok(a_attrs);
    };
    match opciones(familia, "seccion") {
        Some(lista) if lista.contains(&s) => {
            a_attrs.insert("seccion".into(), Value::Text(s.to_string()));
            Ok(a_attrs)
        }
        Some(lista) => Err(format!(
            "seccion «{s}» no está en la lista de {familia}: {}",
            lista.join(", ")
        )),
        None => Err(format!("la familia {familia} no tiene atributo «seccion»")),
    }
}

/// The two end nodes of a link and the heights of its path there, when they are data.
struct LinkEnds<'a> {
    a: &'a Node,
    b: &'a Node,
    z0: Option<f64>,
    z1: Option<f64>,
}

impl<'a> LinkEnds<'a> {
    /// The link's own invert wins over the manhole's (F12-02); an axis comes from the ends'
    /// `cota_eje`. Without them the path goes to the node's drawing height, marked.
    fn new(
        a: &'a Node,
        b: &'a Node,
        reference: Option<(HeightReference, Option<&'static str>)>,
        (own_start, own_end): (Option<f64>, Option<f64>),
    ) -> Self {
        let end_height = |n: &Node, own: Option<f64>| match reference.map(|r| r.0) {
            Some(HeightReference::Solera) => own.or(n.cota_solera()),
            Some(HeightReference::Eje) => axis_height(n),
            Some(HeightReference::Clave) | None => None,
        };
        LinkEnds {
            a,
            b,
            z0: end_height(a, own_start),
            z1: end_height(b, own_end),
        }
    }

    /// The heights the path is drawn at: the data, or the nodes' inverts.
    fn drawn(&self) -> (f64, f64) {
        (
            self.z0.unwrap_or(self.a.z_invert),
            self.z1.unwrap_or(self.b.z_invert),
        )
    }

    fn lack_a_height(&self) -> bool {
        self.z0.is_none() || self.z1.is_none()
    }
}

/// The link's path: the plan's vertices with Z, or interpolated between the ends, or the straight
/// line between the nodes.
fn link_path(
    verts: Vertices,
    ends: &LinkEnds,
    has_reference: bool,
    codigo: &str,
    sin_dato: &mut Vec<String>,
    rep: &mut ImportReport,
) -> Vec<P3> {
    let (za, zb) = ends.drawn();
    match verts {
        Vertices::Con(v) if v.len() >= 2 => {
            if !has_reference {
                rep.avisos.push(format!(
                    "arco {codigo}: Z de los vértices sin referencia_z (eje, solera o clave): se dibuja como línea a esa cota y lo que necesita la referencia sale «—» (D27)"
                ));
            }
            v
        }
        Vertices::SinZ(planta) if planta.len() >= 2 => {
            // F12-15: la Z de los vértices se interpola por longitud entre las soleras de
            // los extremos. Es geometría de dibujo, no dato.
            if ends.lack_a_height() {
                sin_dato.push(crate::model::COTA_SOLERA.to_string());
            } else if planta.len() > 2 {
                sin_dato.push(crate::model::COTA_VERTICES.to_string());
                rep.avisos.push(format!(
                    "arco {codigo}: Z de {} vértices intermedios interpolada por longitud entre las soleras (dibujo, no dato)",
                    planta.len() - 2
                ));
            }
            interpolar_z(&planta, za, zb)
        }
        _ => {
            if ends.lack_a_height() {
                sin_dato.push(crate::model::COTA_SOLERA.to_string());
            }
            vec![
                P3::new(ends.a.pos.x, ends.a.pos.y, za),
                P3::new(ends.b.pos.x, ends.b.pos.y, zb),
            ]
        }
    }
}

/// Checks the size of the link's diameters and puts the inner one in its attributes.
fn link_diameters(
    dn: Option<u32>,
    diametro_interior_mm: Option<f64>,
    attrs: &BTreeMap<String, Value>,
    a_attrs: &mut BTreeMap<String, Value>,
    codigo: &str,
    rep: &mut ImportReport,
) {
    if let Some(d) = dn {
        aviso_diametro_tubo(rep, codigo, "diametro_mm", d as f64);
    }
    if let Some(di) = diametro_interior_mm {
        aviso_diametro_tubo(rep, codigo, "diametro_interior_mm", di);
        if let Some(otro) = attrs.get("diametro_interior").and_then(Value::as_f64)
            && (otro - di).abs() > 1e-9
        {
            rep.avisos.push(format!(
                "arco {codigo}: diametro_interior_mm ({di}) y attrs.diametro_interior ({otro}) no coinciden; se usa diametro_interior_mm"
            ));
        }
        a_attrs.insert("diametro_interior".into(), Value::Num(di));
    } else if let Some(di) = attrs.get("diametro_interior").and_then(Value::as_f64) {
        aviso_diametro_tubo(rep, codigo, "attrs.diametro_interior", di);
    }
}

/// The link's `datos` with the inner height and width of a non-circular section, never turned
/// into a DN.
fn section_datos(
    datos: &BTreeMap<String, PlanDato>,
    alto_m: Option<f64>,
    ancho_m: Option<f64>,
    fuente_plan: &str,
    codigo: &str,
    rep: &mut ImportReport,
) -> BTreeMap<String, Dato> {
    let mut ds = to_datos(datos);
    for (campo, clave, v) in [
        ("alto_m", "altura_seccion", alto_m),
        ("ancho_m", "ancho_seccion", ancho_m),
    ] {
        if let Some(v) = v {
            if v > SECCION_MAX_M {
                rep.avisos.push(format!(
                    "arco {codigo}: {campo} = {v} m es mayor que {SECCION_MAX_M} m; ¿está en mm? (se importa tal cual)"
                ));
            }
            ds.insert(clave.to_string(), dato_m(v, fuente_plan));
        }
    }
    ds
}

/// Warns of the data a link lacks; interpolated vertices are drawing, not missing data.
fn warn_missing_link_data(sin_dato: &[String], codigo: &str, rep: &mut ImportReport) {
    let de_dato: Vec<&str> = sin_dato
        .iter()
        .map(String::as_str)
        .filter(|k| *k != crate::model::COTA_VERTICES)
        .collect();
    if !de_dato.is_empty() {
        rep.avisos.push(format!(
            "arco {codigo}: sin {} (se muestra «—» y se dibuja como línea sin dato)",
            de_dato.join(", ")
        ));
    }
}

/// The link's height reference with its source: the plan, and the field that told it when the
/// plan did not write `referencia_z` (D27).
fn declared_reference(
    reference: Option<(HeightReference, Option<&'static str>)>,
    fuente_plan: &str,
) -> Option<DeclaredHeightReference> {
    reference.map(|(r, how)| {
        DeclaredHeightReference::new(
            r,
            match how {
                Some(how) => format!("{fuente_plan}: {how}"),
                None => fuente_plan.to_string(),
            },
        )
    })
}

/// The plan in the project's sources, with the CRS it came in.
fn record_plan_source(
    p: &mut Project,
    proyecto: &PlanProyecto,
    path: &Path,
    incoming: &IncomingCrs,
    flips: Option<TerraceFlips>,
) {
    p.fuentes.push(Fuente {
        app: if proyecto.fuente_app.is_empty() {
            "plan".into()
        } else {
            proyecto.fuente_app.clone()
        },
        archivo: crate::base::delivery_file_name(&if proyecto.fuente_archivo.is_empty() {
            path.to_string_lossy().into_owned()
        } else {
            proyecto.fuente_archivo.clone()
        }),
        formato: "plan".into(),
        importado_en: p.import_date(),
        crs: Some(incoming.reprojection.source.id.clone()),
        reprojection: incoming.record(),
        epoch: incoming.epoch,
        triangulation: flips.map(|f| f.source_note()),
        ..Default::default()
    });
}

/// What the plan says of the project itself: its name, its CRS and vertical datum; a project
/// that was empty is centred on what came in.
fn adopt_plan_project(
    p: &mut Project,
    proyecto: &PlanProyecto,
    incoming: &IncomingCrs,
    was_empty: bool,
) {
    if !proyecto.nombre.is_empty() {
        p.name = proyecto.nombre.clone();
    }
    p.crs = incoming.project_crs.clone();
    if proyecto.datum_vertical.is_declared() {
        p.vertical_datum = proyecto.datum_vertical;
    }
    if was_empty {
        p.center_origin();
    }
}

/// The catalogues the plan names, imported and assigned exactly as `importar catalogo --zona` and
/// `--tramos` would (F20-00f): same checks, same errors. Objects naming one file in one network
/// share one assignment, as `--tramos A,B` does.
fn assign_plan_catalogues(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    plan: &Plan,
    plan_dir: &Path,
    rep: &mut ImportReport,
) -> Result<(), RedesError> {
    let mut assignments: Vec<(String, Network, Assignment)> = Vec::new();
    for z in &plan.zonas {
        for c in &z.catalogues {
            let zone = Assignment::Zona {
                zona: z.zone.name.clone(),
            };
            assignments.push((c.file.clone(), c.network, zone));
        }
    }
    for (code, file) in plan.objetos.iter().filter_map(PlanObjeto::named_catalogue) {
        let network = object_network(p, code).map_err(|why| {
            redes_err!(
                CatalogueAssignment,
                "{code} nombra el catálogo «{file}» y {why}"
            )
        })?;
        let shared = assignments.iter_mut().find_map(|(f, n, a)| match a {
            Assignment::Tramos { codigos } if f == file && *n == network => Some(codigos),
            _ => None,
        });
        match shared {
            Some(codes) => codes.push(code.to_string()),
            None => assignments.push((
                file.to_string(),
                network,
                Assignment::Tramos {
                    codigos: vec![code.to_string()],
                },
            )),
        }
    }
    for (file, network, assignment) in assignments {
        let at = assignment.label();
        let report = crate::catalogue::import_catalogue(
            p,
            fuentes,
            &plan_dir.join(&file),
            network,
            assignment,
        )
        .map_err(|e| {
            e.map_message(|m| format!("{m} (catálogo «{file}» que el plan nombra para {at})"))
        })?;
        rep.catalogos += 1;
        rep.avisos.push(format!(
            "catálogo «{file}» ({} · {}) asignado a {at} de la red de {}",
            report.fabricante,
            report.linea,
            network.key()
        ));
        rep.avisos.extend(report.avisos);
    }
    Ok(())
}

/// The network of an object of the project, by its code: a link's family, a fitting's pipes.
fn object_network(p: &Project, code: &str) -> Result<Network, String> {
    if let Some(link) = p.link_by_code(code) {
        crate::catalogue::network_of_link(link)
    } else if let Some(node) = p.node_by_code(code) {
        crate::catalogue::network_of_node(p, node)
    } else {
        Err("no se importó".into())
    }
}

/// Zones are checked before anything is imported: a zone that cannot be read is `E_ZONA`.
fn check_zones(zones: &[Zone]) -> Result<(), RedesError> {
    let mut problems: Vec<String> = zones.iter().filter_map(Zone::defect).collect();
    let mut seen = std::collections::BTreeSet::new();
    for z in zones {
        if !seen.insert(z.name.trim()) {
            problems.push(format!("la zona «{}» está declarada dos veces", z.name));
        }
    }
    if problems.is_empty() {
        Ok(())
    } else {
        Err(redes_err!(Zone, "{}", problems.join("; ")))
    }
}

/// A zone of the plan replaces the project's zone of the same name. A code the project does not
/// have is reported: the zone keeps it as declared, and it matches nothing.
fn store_zones(p: &mut Project, zones: &[Zone], rep: &mut ImportReport) {
    for z in zones {
        let unknown: Vec<&str> = z
            .codes
            .iter()
            .filter(|c| p.node_by_code(c).is_none() && p.link_by_code(c).is_none())
            .map(String::as_str)
            .collect();
        if !unknown.is_empty() {
            rep.avisos.push(format!(
                "zona «{}»: {} no existe(n) en el proyecto",
                z.name,
                unknown.join(", ")
            ));
        }
        if let Some(old) = p.zonas.iter_mut().find(|old| old.name == z.name) {
            *old = z.clone();
            rep.avisos
                .push(format!("zona «{}»: reemplaza la del proyecto", z.name));
        } else {
            p.zonas.push(z.clone());
        }
    }
}

fn to_datos(m: &BTreeMap<String, PlanDato>) -> BTreeMap<String, Dato> {
    m.iter()
        .map(|(k, v)| {
            (
                k.clone(),
                Dato {
                    valor: v.valor,
                    unidad: v.unidad.clone(),
                    fuente: v.fuente.clone(),
                },
            )
        })
        .collect()
}

/// Subtipo por defecto de una familia: el primero del registro.
///
/// Antes era una tabla paralela que se quedó desfasada: 21 de 29 familias recibían un subtipo
/// inexistente y el objeto se perdía en la importación.
fn default_subtype(family: &str) -> String {
    crate::families::family(family)
        .and_then(|f| f.types.first())
        .map(|t| t.key.to_string())
        .unwrap_or_else(|| "inspeccion".to_string())
}

// ---------------------------------------------------------------------------------------------
// DXF de ida y vuelta (F8)

/// Importa un DXF **exportado por Redes**: lo reconstruye desde su capa `REDES_INFO`.
///
/// Es la vuelta de [`crate::export::export_dxf`]. Un DXF de otra aplicación (Civil 3D, un
/// levantamiento…) no trae esa capa y se rechaza con `E_FMT_NOT_REDES`: lo adapta un agente con
/// la skill `skills/redes-ingesta`, que escribe un `redes.plan/1` (D5). Antes se adivinaba la
/// familia por el nombre de la capa; esa heurística se retiró (F12-09).
///
/// The CRS comes from the `REDES|1|CRS|` line Redes writes (F21-10) or from `--crs`.
pub fn import_dxf(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
) -> Result<ImportReport, RedesError> {
    import_dxf_from(p, fuentes, path, &SourceCrs::default())
}

/// [`import_dxf`] with the command line's `--crs` and `--transformacion`.
pub fn import_dxf_from(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
) -> Result<ImportReport, RedesError> {
    let text = fuentes.leer_texto(path)?;
    import_dxf_text(p, &text, path, given)
}

/// [`import_dxf_from`] of a DXF already read (F15-08): `origin` only names it in the project's
/// sources.
/// All or nothing, like the plan: a DXF refused half-way leaves the project as it was.
pub fn import_dxf_text(
    p: &mut Project,
    text: &str,
    origin: &Path,
    given: &SourceCrs,
) -> Result<ImportReport, RedesError> {
    let mut work = p.clone();
    let rep = import_dxf_into(&mut work, text, origin, given)?;
    *p = work;
    Ok(rep)
}

fn import_dxf_into(
    p: &mut Project,
    text: &str,
    origin: &Path,
    given: &SourceCrs,
) -> Result<ImportReport, RedesError> {
    let pairs = dxf_pairs(text);
    if pairs.is_empty() || !pairs.iter().any(|(c, v)| c == "0" && v == "EOF") {
        return Err(redes_err!(
            FormatParse,
            "el archivo no parece un DXF ASCII completo (falta EOF)"
        ));
    }
    let textos = textos_redes_info(&pairs);
    if textos.is_empty() {
        return Err(redes_err!(
            FormatNotRedes,
            "el DXF no trae la capa REDES_INFO, así que no lo exportó Redes"
        ));
    }
    // A layer with nothing to import is not a Redes drawing, whatever its CRS says.
    if !textos.iter().any(|t| is_readable_object(t)) {
        return Err(no_objects_in_info());
    }
    let crs_in_file = textos
        .iter()
        .find_map(|t| t.strip_prefix(crate::export::CRS_INFO_PREFIX))
        .unwrap_or("");
    let epoch_in_file = dxf_epoch(&textos)?;
    let incoming = incoming_crs(p, crs_in_file, "", epoch_in_file, given, "el DXF")?;
    let mut rep = ImportReport {
        formato: "dxf".into(),
        reproyeccion: incoming.record(),
        ..Default::default()
    };
    rep.avisos.extend(incoming.adopted.clone());
    rep.epoch_warnings = incoming.epoch_mix(p);
    let was_empty = p.is_empty();
    import_info_layer(p, &textos, &incoming, &mut rep)?;
    p.crs = incoming.project_crs.clone();
    if was_empty {
        p.center_origin();
    }
    p.fuentes.push(Fuente {
        app: "Redes (DXF)".into(),
        archivo: origin
            .file_name()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default(),
        formato: "dxf".into(),
        importado_en: p.import_date(),
        crs: Some(incoming.reprojection.source.id.clone()),
        reprojection: incoming.record(),
        epoch: incoming.epoch,
        ..Default::default()
    });
    Ok(rep)
}

/// The coordinate epoch the drawing's `REDES_INFO` carries (RD-T10b); a value that is not a
/// number is refused, never read as no epoch.
fn dxf_epoch(textos: &[String]) -> Result<Option<f64>, RedesError> {
    let Some(text) = textos
        .iter()
        .find_map(|t| t.strip_prefix(crate::export::EPOCH_INFO_PREFIX))
    else {
        return Ok(None);
    };
    text.trim().parse().map(Some).map_err(|_| {
        redes_err!(
            Crs,
            "el DXF declara la época «{text}» en REDES_INFO; se espera un año decimal (p. ej. 2016.43)"
        )
    })
}

/// The payloads of the `TEXT` of layer `REDES_INFO`, decoded and with the pieces of a long one put
/// back together (F19-06, D94).
fn textos_redes_info(pairs: &[(String, String)]) -> Vec<String> {
    crate::export::r12::read_info_lines(&raw_info_texts(pairs))
}

fn raw_info_texts(pairs: &[(String, String)]) -> Vec<String> {
    // Un TEXT es: código 8 (capa), 10/20/30 (posición) y 1 (contenido).
    let mut textos: Vec<String> = Vec::new();
    let mut i = 0;
    while i + 1 < pairs.len() {
        if pairs[i].0 == "0" && pairs[i].1 == "TEXT" {
            let mut j = i + 1;
            let mut capa = String::new();
            let mut contenido = String::new();
            while j + 1 < pairs.len() && pairs[j].0 != "0" {
                match pairs[j].0.as_str() {
                    "8" => capa = pairs[j].1.clone(),
                    "1" => contenido = pairs[j].1.clone(),
                    _ => {}
                }
                j += 1;
            }
            if capa == "REDES_INFO" && !contenido.is_empty() {
                textos.push(contenido);
            }
            i = j;
            continue;
        }
        i += 1;
    }
    textos
}

/// A `REDES|1|N` line with its fields and a legible plan position, or a `REDES|1|L` line with its
/// fields: what [`import_info_layer`] can turn into an object.
fn is_readable_object(text: &str) -> bool {
    let Some(rest) = text.strip_prefix("REDES|1|") else {
        return false;
    };
    let fields: Vec<&str> = rest.split('|').collect();
    match fields.first() {
        Some(&"N") => {
            fields.len() >= 10
                && fields[5].parse::<f64>().is_ok_and(f64::is_finite)
                && fields[6].parse::<f64>().is_ok_and(f64::is_finite)
        }
        Some(&"L") => fields.len() >= LINK_INFO_FIELDS,
        _ => false,
    }
}

/// Fields of a `REDES|1|L` line after the prefix: `L`, family, subtype, code, state, DN, path,
/// two soleras, the two end codes, `sin_dato` (RD-B1, RD-I1) and the height reference with its
/// source (D27).
const LINK_INFO_FIELDS: usize = 14;

/// The `sin_dato` keys a link can carry in `REDES_INFO`.
const LINK_MISSING_KEYS: [&str; 3] = [
    crate::model::COTA_SOLERA,
    crate::model::COTA_VERTICES,
    crate::model::DIAMETRO_NOMINAL,
];

fn no_objects_in_info() -> RedesError {
    redes_err!(
        FormatNotRedes,
        "la capa REDES_INFO no trae ningún objeto legible (REDES|1|N/L)"
    )
}

/// Reconstruye el proyecto desde los textos de `REDES_INFO`.
///
/// Si la capa no trae ni un objeto legible devuelve `E_FMT_NOT_REDES` sin tocar el proyecto.
fn import_info_layer(
    p: &mut Project,
    textos: &[String],
    incoming: &IncomingCrs,
    rep: &mut ImportReport,
) -> Result<(), RedesError> {
    let carried = CarriedData::read(textos);
    let (ids, nodos_creados) = import_info_nodes(p, textos, &carried, incoming, rep);
    let arcos_creados = import_info_links(p, textos, &ids, &carried, incoming, rep);
    link_info_devices(p, textos, &ids);
    let mut zones = zones_of_info(textos, rep);
    for v in zones.iter_mut().flat_map(|z| z.polygon.iter_mut()) {
        let (x, y) = incoming.apply(v[0], v[1]);
        *v = [x, y];
    }
    store_zones(p, &zones, rep);

    if nodos_creados == 0 && arcos_creados == 0 {
        return Err(no_objects_in_info());
    }
    rep.nodos = nodos_creados;
    rep.arcos = arcos_creados;
    Ok(())
}

/// The attributes (`ATTRS|`) and data with their source (`DATOS|`) that `REDES_INFO` carries,
/// by object code.
#[derive(Default)]
struct CarriedData {
    attrs: BTreeMap<String, BTreeMap<String, Value>>,
    datos: BTreeMap<String, BTreeMap<String, Dato>>,
}

impl CarriedData {
    fn read(textos: &[String]) -> Self {
        let mut carried = CarriedData::default();
        for t in textos {
            if let Some((code, cuerpo)) = t.strip_prefix("ATTRS|").and_then(code_and_body) {
                carried
                    .attrs
                    .insert(code.to_string(), attrs_of_info(cuerpo));
            } else if let Some((code, cuerpo)) = t.strip_prefix("DATOS|").and_then(code_and_body) {
                carried
                    .datos
                    .insert(code.to_string(), datos_of_info(cuerpo));
            }
        }
        carried
    }

    fn attrs(&self, code: &str) -> BTreeMap<String, Value> {
        self.attrs.get(code).cloned().unwrap_or_default()
    }

    fn datos(&self, code: &str) -> BTreeMap<String, Dato> {
        self.datos.get(code).cloned().unwrap_or_default()
    }
}

/// `code|body` of an `ATTRS|` or `DATOS|` line.
fn code_and_body(resto: &str) -> Option<(&str, &str)> {
    let mut it = resto.splitn(2, '|');
    Some((it.next()?, it.next()?))
}

/// `clave=valor;…`: each value read as a number, a boolean or a text.
fn attrs_of_info(cuerpo: &str) -> BTreeMap<String, Value> {
    let mut m = BTreeMap::new();
    for par in cuerpo.split(';').filter(|s| !s.is_empty()) {
        if let Some((k, v)) = par.split_once('=') {
            m.insert(k.to_string(), parse_valor(v));
        }
    }
    m
}

/// `clave=valor=unidad=fuente;…`: the source may hold `=`; a value that is not a finite number
/// is left out.
fn datos_of_info(cuerpo: &str) -> BTreeMap<String, Dato> {
    let mut m = BTreeMap::new();
    for trozo in cuerpo.split(';').filter(|s| !s.is_empty()) {
        let partes: Vec<&str> = trozo.split('=').collect();
        if partes.len() < 4 {
            continue;
        }
        let valor = partes[1].parse::<f64>().unwrap_or(f64::NAN);
        if !valor.is_finite() {
            continue;
        }
        m.insert(
            partes[0].to_string(),
            Dato {
                valor,
                unidad: partes[2].to_string(),
                fuente: partes[3..].join("="),
            },
        );
    }
    m
}

/// The `REDES|1|<kind>|…` lines with their fields after the prefix, `kind` included.
fn info_lines<'a>(
    textos: &'a [String],
    kind: &'a str,
) -> impl Iterator<Item = (&'a str, Vec<&'a str>)> {
    textos
        .iter()
        .filter_map(|t| Some((t.as_str(), t.strip_prefix("REDES|1|")?)))
        .map(|(t, resto)| (t, resto.split('|').collect::<Vec<&str>>()))
        .filter(move |(_, campos)| campos.first() == Some(&kind))
}

/// The `REDES|1|N` nodes: the index of their codes and how many were created.
fn import_info_nodes(
    p: &mut Project,
    textos: &[String],
    carried: &CarriedData,
    incoming: &IncomingCrs,
    rep: &mut ImportReport,
) -> (BTreeMap<String, ElementId>, usize) {
    let mut ids: BTreeMap<String, ElementId> = Default::default();
    let mut nodos_creados = 0usize;
    for (t, campos) in info_lines(textos, "N") {
        let Some(node) = info_node(t, &campos, carried, incoming, rep) else {
            continue;
        };
        let code = node.code.clone();
        match p.add_node(node) {
            Ok(id) => {
                ids.insert(code, id);
                nodos_creados += 1;
            }
            Err(e) => rep.descartados.push(format!("nodo {code}: {e}")),
        }
    }
    (ids, nodos_creados)
}

/// The node of a `REDES|1|N` line, or `None` with the reason in the report.
fn info_node(
    t: &str,
    campos: &[&str],
    carried: &CarriedData,
    incoming: &IncomingCrs,
    rep: &mut ImportReport,
) -> Option<Node> {
    if !is_readable_object(t) {
        rep.descartados.push(format!(
            "nodo {}: línea REDES|1|N incompleta o sin planta legible",
            campos.get(3).copied().unwrap_or("?")
        ));
        return None;
    }
    let (familia, subtipo) = (campos[1], campos[2]);
    let code = campos[3].to_string();
    let (Ok(x), Ok(y)) = (campos[5].parse::<f64>(), campos[6].parse::<f64>()) else {
        return None;
    };
    let (x, y) = incoming.apply(x, y);
    let node_datos = carried.datos(&code);
    // Una cota vacía o ilegible queda ausente (F12-03): ni 0 ni «tapa − 1». Como en el plan,
    // la del eje (red a presión) solo ubica el nodo cuando no hay otra (RD-B1).
    let cota = |s: &str| s.trim().parse::<f64>().ok().filter(|v| v.is_finite());
    let (zr, zs, zt) = (cota(campos[7]), cota(campos[8]), cota(campos[9]));
    let eje = node_datos
        .get("cota_eje")
        .map(|d| d.valor)
        .filter(|v| v.is_finite());
    let Some(dibujo) = zr.or(zt).or(zs).or(eje) else {
        rep.descartados.push(format!(
            "nodo {code}: sin ninguna cota legible (solera, tapa, terreno ni eje)"
        ));
        return None;
    };
    let sin_dato: Vec<String> = [
        (zt.is_none(), crate::model::COTA_TERRENO),
        (zr.is_none(), crate::model::COTA_TAPA),
        (zs.is_none(), crate::model::COTA_SOLERA),
    ]
    .iter()
    .filter(|(falta, _)| *falta)
    .map(|(_, k)| k.to_string())
    .collect();
    if !sin_dato.is_empty() {
        rep.avisos
            .push(format!("nodo {code}: sin {}", sin_dato.join(", ")));
    }
    Some(Node {
        id: ElementId::new(0, 0),
        family: familia.to_string(),
        ty: subtipo.to_string(),
        attrs: carried.attrs(&code),
        code,
        pos: P2::new(x, y),
        z_terrain: zt.unwrap_or(dibujo),
        z_rim: zr.unwrap_or(dibujo),
        z_invert: zs.unwrap_or(dibujo),
        datos: node_datos,
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        modelo: None,
        elemento: None,
        deleted: false,
        sin_dato,
    })
}

/// The `REDES|1|L` links between the nodes already read; gives how many were created.
fn import_info_links(
    p: &mut Project,
    textos: &[String],
    ids: &BTreeMap<String, ElementId>,
    carried: &CarriedData,
    incoming: &IncomingCrs,
    rep: &mut ImportReport,
) -> usize {
    let mut arcos_creados = 0usize;
    for (_, campos) in info_lines(textos, "L") {
        let code = campos.get(3).copied().unwrap_or("?");
        match info_link(p, &campos, ids, carried, incoming, rep).map(|link| p.add_link(link)) {
            Ok(Ok(_)) => arcos_creados += 1,
            Ok(Err(e)) => rep.descartados.push(format!("arco {code}: {e}")),
            Err(why) => rep.descartados.push(format!("arco {code}: {why}")),
        }
    }
    arcos_creados
}

/// The link of a `REDES|1|L` line, or why it is left out.
fn info_link(
    p: &Project,
    campos: &[&str],
    ids: &BTreeMap<String, ElementId>,
    carried: &CarriedData,
    incoming: &IncomingCrs,
    rep: &mut ImportReport,
) -> Result<Link, String> {
    let code = campos.get(3).copied().unwrap_or("?").to_string();
    if campos.len() < LINK_INFO_FIELDS {
        return Err("línea REDES|1|L incompleta (sin los códigos de sus extremos o la referencia de sus cotas); reexporte el DXF con esta versión".into());
    }
    let (familia, subtipo) = (campos[1], campos[2]);
    // DN vacío, ilegible o 0: ausente, no 200 (F12-03).
    let dn = campos[5].trim().parse::<u32>().ok().filter(|d| *d > 0);
    let trazado = info_path(campos[6], incoming);
    if trazado.len() < 2 {
        return Err("trazado ilegible (menos de dos vértices x,y,z)".into());
    }
    // Extremos por el código del nodo, nunca por cercanía (RD-B1): un extremo que no vino en
    // el DXF descarta el tramo con su motivo.
    let (desde_code, hasta_code) = (campos[9].trim(), campos[10].trim());
    let (Some(&desde), Some(&hasta)) = (ids.get(desde_code), ids.get(hasta_code)) else {
        return Err(format!(
            "extremo que no está en el DXF ({desde_code} → {hasta_code})"
        ));
    };
    // Soleras del tramo: campos 7 y 8 si la línea los trae (vacío = ausente); si no, la regla
    // del plan: la del pozo del extremo. Sin ninguna de las dos, las Z del trazado son de
    // dibujo y el tramo vuelve sin cotas de dato, como salió (F12-15).
    let solera = |i: usize| {
        campos
            .get(i)
            .and_then(|s| s.trim().parse::<f64>().ok())
            .filter(|v| v.is_finite())
    };
    let (si, sf) = (solera(7), solera(8));
    let reference = HeightReference::parse(campos[12])
        .map(|r| DeclaredHeightReference::new(r, campos[13..].join("|").trim()));
    // Only inverts fall back on the manhole's (D27); other heights are data unless the line
    // carried them as missing.
    let de_pozo = |id: ElementId| p.node(id).and_then(|n| n.cota_solera());
    let sin_solera = reference
        .as_ref()
        .is_some_and(|r| r.value == HeightReference::Solera)
        && (si.or(de_pozo(desde)).is_none() || sf.or(de_pozo(hasta)).is_none());
    let sin_dato = info_link_missing(campos[11], sin_solera, dn.is_none());
    if !sin_dato.is_empty() {
        rep.avisos
            .push(format!("arco {code}: sin {}", sin_dato.join(", ")));
    }
    let (attrs, datos) = (carried.attrs(&code), carried.datos(&code));
    Ok(Link {
        id: ElementId::new(0, 0),
        family: familia.to_string(),
        ty: subtipo.to_string(),
        code,
        from: desde,
        to: hasta,
        path: trazado,
        d_mm: dn.unwrap_or(0),
        attrs,
        datos,
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        cota_solera_inicio: si,
        cota_solera_fin: sf,
        deleted: false,
        sin_dato,
        modelo: None,
        height_reference: reference,
    })
}

/// `x,y,z;…` moved to the project's CRS; a vertex without its three numbers is left out.
fn info_path(field: &str, incoming: &IncomingCrs) -> Vec<P3> {
    field
        .split(';')
        .filter_map(|v| {
            let c: Vec<f64> = v
                .split(',')
                .filter_map(|n| n.parse().ok().filter(|n: &f64| n.is_finite()))
                .collect();
            (c.len() == 3).then(|| {
                let (x, y) = incoming.apply(c[0], c[1]);
                P3::new(x, y, c[2])
            })
        })
        .collect()
}

/// The carried `sin_dato` comes back as it left (RD-I1); what the line itself lacks is added, so
/// a datum never turns from missing into data.
fn info_link_missing(field: &str, sin_solera: bool, sin_dn: bool) -> Vec<String> {
    let mut sin_dato: Vec<String> = field
        .split(',')
        .map(str::trim)
        .filter(|k| LINK_MISSING_KEYS.contains(k))
        .map(String::from)
        .collect();
    for (falta, clave) in [
        (sin_solera, crate::model::COTA_SOLERA),
        (sin_dn, crate::model::DIAMETRO_NOMINAL),
    ] {
        if falta && !sin_dato.iter().any(|k| k == clave) {
            sin_dato.push(clave.to_string());
        }
    }
    sin_dato
}

/// Dispositivos de enlace (F12-15): `REDES|1|E|dispositivo|desde|hasta`. Un DXF anterior no
/// trae estas líneas y abre igual.
fn link_info_devices(p: &mut Project, textos: &[String], ids: &BTreeMap<String, ElementId>) {
    for t in textos {
        let Some(resto) = t.strip_prefix("REDES|1|E|") else {
            continue;
        };
        let campos: Vec<&str> = resto.split('|').collect();
        let id = |i: usize| campos.get(i).and_then(|c| ids.get(c.trim())).copied();
        let Some(disp) = id(0) else {
            continue;
        };
        let (desde, hasta) = (id(1), id(2));
        if desde.is_some() || hasta.is_some() {
            p.enlaces.push(crate::model::Enlace {
                dispositivo: disp,
                desde,
                hasta,
            });
        }
    }
}

/// The zones `REDES_INFO` carries (F20-00f). One that cannot be read, or would not be accepted
/// from a plan, is left out with the reason.
fn zones_of_info(texts: &[String], rep: &mut ImportReport) -> Vec<Zone> {
    let mut zones: Vec<Zone> = Vec::new();
    for json in texts
        .iter()
        .filter_map(|t| t.strip_prefix(crate::export::ZONE_INFO_PREFIX))
    {
        match serde_json::from_str::<Zone>(json) {
            Ok(z) => match z.defect() {
                Some(why) => rep.descartados.push(format!("zona: {why}")),
                None if zones.iter().any(|old| old.name == z.name) => rep
                    .descartados
                    .push(format!("la zona «{}» está dos veces", z.name)),
                None => zones.push(z),
            },
            Err(e) => rep.descartados.push(format!("zona ilegible: {e}")),
        }
    }
    zones
}

/// Interpreta el texto de un atributo exportado: número, entero, booleano o texto.
fn parse_valor(v: &str) -> Value {
    // The integer first, as `Value` opens it (D145): read as `3.0`, an `etapa` left the IFC stages.
    if let Ok(i) = v.parse::<i64>() {
        return Value::Int(i);
    }
    // `inf` or `NaN` stays the text it is: serde would write the number as `null` (DAT-03).
    if let Some(n) = v.parse::<f64>().ok().filter(|n| n.is_finite()) {
        return Value::Num(n);
    }
    match v {
        "true" => Value::Bool(true),
        "false" => Value::Bool(false),
        otro => Value::Text(otro.to_string()),
    }
}

fn dxf_pairs(text: &str) -> Vec<(String, String)> {
    let mut out = Vec::new();
    let mut lines = text.lines();
    while let (Some(c), Some(v)) = (lines.next(), lines.next()) {
        out.push((c.trim().to_string(), v.trim().to_string()));
    }
    out
}

#[cfg(test)]
mod tests {
    /// RD-T4: the corners of the extent are a shortcut; a corner outside while every point is
    /// inside is not an error (the band is curved in the grid).
    #[test]
    fn only_points_outside_the_area_of_use_are_an_error() {
        let utm = crate::crs::Crs::from_epsg(32717).unwrap();
        let east = utm.from_geographic(-72.2, -1.0);
        let south = utm.from_geographic(-81.0, -60.0);
        let (lon, _) = utm.to_geographic(east.0, south.1);
        assert!(lon > -72.0, "the corner is outside the band: {lon}");
        let points = [("este", east.0, east.1), ("sur", south.0, south.1)];
        super::check_area_of_use(&utm, || points.into_iter(), "la prueba").unwrap();

        let far = utm.from_geographic(-71.5, -1.0);
        let points = [("este", far.0, far.1), ("sur", south.0, south.1)];
        let err = super::check_area_of_use(&utm, || points.into_iter(), "la prueba").unwrap_err();
        assert!(
            err.to_string()
                .starts_with("E_CRS_FUERA_DE_AREA: la prueba"),
            "{err}"
        );
        assert!(
            err.to_string().contains("lon -71.500") && !err.to_string().contains("lat -60"),
            "{err}"
        );
    }

    /// El subtipo por defecto debe existir en su familia (ADV-03).
    #[test]
    fn el_subtipo_por_defecto_existe_en_todas_las_familias() {
        for f in crate::families::families() {
            let ty = default_subtype(f.key);
            assert!(
                f.types.iter().any(|t| t.key == ty),
                "{}/{}: subtipo por defecto inválido",
                f.key,
                ty
            );
        }
    }

    use super::*;

    #[test]
    fn importa_un_plan_minimo() {
        let plan = serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "Prueba", "crs": "EPSG:32717", "fuente_app": "SWMM" },
            "terreno": [[760000.0, 9796000.0, 2500.0], [760100.0, 9796000.0, 2499.0], [760000.0, 9796100.0, 2501.0]],
            "objetos": [
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo", "e": 760000.0, "n": 9796000.0, "cota": 2498.5 },
                { "tipo": "nodo", "codigo": "P2", "familia": "saneamiento.pozo", "e": 760050.0, "n": 9796000.0, "cota": 2498.2 },
                { "tipo": "arco", "codigo": "C1", "familia": "saneamiento.tuberia", "desde": "P1", "hasta": "P2", "diametro_mm": 200,
                  "datos": { "caudal": { "valor": 12.5, "unidad": "L/s", "fuente": "SWMM" } } }
            ]
        });
        // F15-08: the plan goes in as text; no file is written or read.
        let text = serde_json::to_string(&plan).unwrap();
        let mut p = Project::new("x", "EPSG:32717");
        p.set_clock(crate::base::Clock::Fixed(1_796_651_109));
        let origin = Path::new("entrega/p.json");
        let rep = import_plan_text(
            &mut p,
            &crate::sources::FuentesDisco,
            &text,
            origin,
            &SourceCrs::default(),
        )
        .unwrap();
        assert_eq!(rep.nodos, 2);
        assert_eq!(rep.arcos, 1);
        assert_eq!(rep.puntos_terreno, 3);
        assert!(p.links[0].datos.contains_key("caudal"));
        assert_eq!(
            p.fuentes[0].archivo, "p.json",
            "the name, not the folder (D86)"
        );
        assert_eq!(
            p.fuentes[0].importado_en, "2026-12-07",
            "the caller's clock"
        );
    }

    /// F21-08c: `--sin-terrazas` flips the plan's terrain before its nodes read their ground
    /// height from it, and the project's sources say so. The quadrilateral's Delaunay diagonal
    /// leaves a flat triangle (three corners at 10 m) under the node; the flip takes it away.
    #[test]
    fn a_plan_without_terraces_gives_its_nodes_the_flipped_ground() {
        let (e0, n0) = (760_000.0, 9_796_000.0);
        let plan = serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "Terrazas", "crs": "EPSG:32717" },
            "terreno": [[e0, n0, 10.0], [e0 + 10.0, n0, 10.0], [e0, n0 + 10.0, 10.0],
                        [e0 + 12.0, n0 + 12.0, 20.0]],
            "objetos": [
                { "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                  "e": e0 + 2.0, "n": n0 + 4.0, "cota": 5.0 }
            ]
        })
        .to_string();
        let import = |flip: bool| {
            let mut p = Project::new("x", "EPSG:32717");
            let rep = import_plan_all_or_nothing(
                &mut p,
                &crate::sources::FuentesDisco,
                &plan,
                Path::new("p.json"),
                &SourceCrs::default(),
                flip,
            )
            .unwrap();
            (p, rep)
        };
        let (kept, rep) = import(false);
        assert!(rep.sin_terrazas.is_none());
        assert_eq!(kept.nodes[0].z_terrain, 10.0);
        assert!(kept.fuentes[0].triangulation.is_none());

        let (flipped, rep) = import(true);
        let flips = rep.sin_terrazas.expect("the flips are reported");
        assert_eq!((flips.flat_before, flips.flat_after), (1, 0));
        assert_eq!(flips.flipped_edges, 1);
        let ground = flipped
            .terrain
            .as_ref()
            .unwrap()
            .z_at(P2::new(e0 + 2.0, n0 + 4.0));
        assert_eq!(Some(flipped.nodes[0].z_terrain), ground);
        assert!(flipped.nodes[0].z_terrain > 10.0);
        assert!(
            flipped.fuentes[0]
                .triangulation
                .as_deref()
                .is_some_and(|s| s.starts_with("sin terrazas (--sin-terrazas)")),
            "{:?}",
            flipped.fuentes[0]
        );
    }

    /// RD-M1, D71: a list value outside the family's list, and a kind that contradicts the
    /// subtype, are reported and kept as declared; one that matches says nothing.
    #[test]
    fn list_attributes_are_checked_against_the_registry_and_the_subtype() {
        let valve = |code: &str, attrs: serde_json::Value| {
            serde_json::json!({ "tipo": "nodo", "codigo": code, "familia": "agua.valvula",
                "subtipo": "reguladora_caudal", "e": 760000.0, "n": 9796000.0, "cota": 2498.5,
                "attrs": attrs })
        };
        let plan = serde_json::json!({
            "schema": "redes.plan/1",
            "proyecto": { "nombre": "Prueba", "crs": "EPSG:32717" },
            "objetos": [
                valve("V1", serde_json::json!({ "tipo_valvula": "reguladora_caudal" })),
                valve("V2", serde_json::json!({ "tipo_valvula": "reguladora" })),
                valve("V3", serde_json::json!({ "tipo_valvula": "compuerta" })),
                valve("V4", serde_json::json!({ "estado_operacion": "entreabierta" })),
            ]
        });
        let mut p = Project::new("x", "EPSG:32717");
        let rep = import_plan_text(
            &mut p,
            &crate::sources::FuentesMemoria::default(),
            &plan.to_string(),
            Path::new("p.json"),
            &SourceCrs::default(),
        )
        .unwrap();
        assert_eq!(rep.nodos, 4, "nothing is left out: {:?}", rep.descartados);
        let about = |code: &str| {
            rep.avisos
                .iter()
                .filter(|a| a.starts_with(&format!("nodo {code}: attrs.")))
                .cloned()
                .collect::<Vec<_>>()
        };
        assert!(about("V1").is_empty(), "{:?}", about("V1"));
        assert!(
            about("V2")
                .iter()
                .any(|a| a.contains("attrs.tipo_valvula = \"reguladora\" no está en la lista")),
            "{:?}",
            about("V2")
        );
        assert!(
            about("V3")
                .iter()
                .any(|a| a.contains("y el subtipo «reguladora_caudal» no dicen lo mismo")),
            "{:?}",
            about("V3")
        );
        assert!(
            about("V4")
                .iter()
                .any(|a| a.contains("attrs.estado_operacion")),
            "{:?}",
            about("V4")
        );
        let v2 = p.node_by_code("V2").unwrap();
        assert_eq!(v2.attrs["tipo_valvula"], Value::Text("reguladora".into()));
    }

    /// D10: solo `redes.plan/1`. Un `/2` o uno futuro dan `E_FMT_VERSION` y no tocan el proyecto;
    /// algo que no es un plan, `E_FMT_UNSUPPORTED`.
    #[test]
    fn rechaza_un_plan_de_otra_version() {
        let ruta = crate::scratch::scratch_dir("plan-v").join("plan-v.json");
        for (schema, codigo) in [
            ("redes.plan/2", "E_FMT_VERSION:"),
            ("redes.plan/0", "E_FMT_VERSION:"),
            ("redes.plan/1.1", "E_FMT_VERSION:"),
            ("redes.project/3", "E_FMT_UNSUPPORTED:"),
        ] {
            let plan = serde_json::json!({
                "schema": schema,
                "proyecto": { "nombre": "x", "crs": "EPSG:32717" },
                "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                              "e": 760000.0, "n": 9796000.0, "cota": 2498.5 }]
            });
            std::fs::write(&ruta, plan.to_string()).unwrap();
            let mut p = Project::new("x", "EPSG:32717");
            let err = import_plan(&mut p, &crate::sources::FuentesDisco, &ruta).unwrap_err();
            assert!(err.to_string().starts_with(codigo), "{schema}: {err}");
            assert!(
                err.to_string().contains(schema),
                "dice qué versión trae: {err}"
            );
            assert_eq!(p.count(), 0, "{schema}: no se importa nada");
        }
        let _ = std::fs::remove_file(&ruta);
    }

    /// En la vuelta del DXF, una cota o un DN vacíos quedan ausentes: ni 0, ni «tapa − 1», ni 200.
    #[test]
    fn la_vuelta_del_dxf_no_rellena_cotas_ni_dn() {
        let texto = |s: &str| format!("0\nTEXT\n8\nREDES_INFO\n10\n0\n20\n0\n30\n0\n1\n{s}\n");
        let dxf = format!(
            "0\nSECTION\n2\nENTITIES\n{}{}{}{}{}0\nENDSEC\n0\nEOF\n",
            texto("REDES|1|CRS|EPSG:32717"),
            texto("REDES|1|N|saneamiento.pozo|inspeccion|PZ-001|pendiente|0|0||98.0|"),
            texto("REDES|1|N|saneamiento.pozo|inspeccion|PZ-002|pendiente|10|0|||100.0"),
            texto("REDES|1|N|saneamiento.pozo|inspeccion|PZ-003|pendiente|50|50|||"),
            texto(
                "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-001|pendiente||0,0,98;10,0,97.9|||PZ-001|PZ-002||solera|prueba"
            ),
        );
        let mut p = Project::new("x", "EPSG:32717");
        let origin = Path::new("vuelta.dxf");
        let rep = import_dxf_text(&mut p, &dxf, origin, &SourceCrs::default()).expect("importa");
        assert_eq!(p.fuentes[0].archivo, "vuelta.dxf");
        let pz = p.node_by_code("PZ-001").unwrap();
        assert_eq!(pz.cota_solera(), Some(98.0));
        assert_eq!(pz.cota_tapa(), None);
        assert_eq!(pz.cota_terreno(), None);
        assert_eq!(
            p.node_by_code("PZ-002").unwrap().cota_terreno(),
            Some(100.0)
        );
        assert!(p.node_by_code("PZ-003").is_none(), "sin ninguna cota");
        assert!(rep.descartados.iter().any(|d| d.contains("PZ-003")));
        assert_eq!(p.link_by_code("CL-001").unwrap().dn(), None);
        assert!(!rep.avisos.is_empty());
    }

    fn import_info_lines(lines: &[&str], tag: &str) -> (Project, ImportReport) {
        let text = |s: &str| format!("0\nTEXT\n8\nREDES_INFO\n10\n0\n20\n0\n30\n0\n1\n{s}\n");
        let body: String = lines.iter().map(|l| text(l)).collect();
        let dxf = format!("0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n");
        let origin = std::path::PathBuf::from(format!("{tag}.dxf"));
        let mut p = Project::new("x", "EPSG:32717");
        let rep = import_dxf_text(&mut p, &dxf, &origin, &SourceCrs::default()).expect("imports");
        (p, rep)
    }

    /// RD-B1: a pressure node whose only height is `datos.cota_eje` comes back, standing on it,
    /// with tapa, solera and terreno still missing.
    #[test]
    fn a_node_with_only_the_axis_height_comes_back() {
        let (p, rep) = import_info_lines(
            &[
                "REDES|1|CRS|EPSG:32717",
                "REDES|1|N|comun.accesorio|union|N1|pendiente|0|0|||",
                "DATOS|N1|cota_eje=2480=m=EPANET (red.inp)",
            ],
            "eje",
        );
        assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
        let n = p.node_by_code("N1").expect("N1 comes back");
        assert_eq!(n.datos["cota_eje"].valor, 2480.0);
        assert_eq!(n.z_invert, 2480.0);
        assert_eq!(
            (n.cota_tapa(), n.cota_solera(), n.cota_terreno()),
            (None, None, None)
        );
    }

    /// RD-B1: a link's ends are its nodes' codes, never the nearest node; an end that is not in
    /// the DXF, or a line without end codes, discards the link with its reason.
    #[test]
    fn link_ends_are_resolved_by_code_not_by_distance() {
        let (p, rep) = import_info_lines(
            &[
                "REDES|1|CRS|EPSG:32717",
                "REDES|1|N|saneamiento.pozo|inspeccion|PZ-1|pendiente|0|0||98|",
                "REDES|1|N|saneamiento.pozo|inspeccion|PZ-2|pendiente|500|0||97|",
                // Its path ends next to PZ-1, but it says it goes PZ-2 → PZ-1.
                "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-1|pendiente|200|1,0,98;2,0,97|||PZ-2|PZ-1||solera|prueba",
                "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-2|pendiente|200|0,0,98;500,0,97|||PZ-1|PZ-9||solera|prueba",
                "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-3|pendiente|200|0,0,98;500,0,97",
            ],
            "ends",
        );
        let cl1 = p.link_by_code("CL-1").expect("CL-1 comes back");
        let code = |id| p.node(id).map(|n| n.code.as_str());
        assert_eq!((code(cl1.from), code(cl1.to)), (Some("PZ-2"), Some("PZ-1")));
        assert!(p.link_by_code("CL-2").is_none() && p.link_by_code("CL-3").is_none());
        assert_eq!(rep.descartados.len(), 2, "{:?}", rep.descartados);
        assert!(rep.descartados[0].contains("CL-2") && rep.descartados[0].contains("PZ-9"));
        assert!(rep.descartados[1].contains("CL-3"));
    }

    /// RD-I1: the link's `sin_dato` travels in `REDES_INFO` and comes back as it left; an unknown
    /// key is not taken in.
    #[test]
    fn the_link_missing_data_comes_back() {
        let (p, _) = import_info_lines(
            &[
                "REDES|1|CRS|EPSG:32717",
                "REDES|1|N|saneamiento.pozo|inspeccion|PZ-1|pendiente|0|0||98|",
                "REDES|1|N|saneamiento.pozo|inspeccion|PZ-2|pendiente|20|0||97|",
                "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-1|pendiente|200|0,0,98;10,0,97.5;20,0,97|||PZ-1|PZ-2|cota_vertices,inventada|solera|prueba",
            ],
            "missing",
        );
        let cl1 = p.link_by_code("CL-1").unwrap();
        assert_eq!(cl1.sin_dato, [crate::model::COTA_VERTICES]);
    }

    /// D27: the reference of the heights comes back with its source; an axis is data even though
    /// its nodes have no invert, and a line without reference stays without one.
    #[test]
    fn the_height_reference_comes_back() {
        let (p, _) = import_info_lines(
            &[
                "REDES|1|CRS|EPSG:32717",
                "DATOS|N1|cota_eje=100=m=EPANET",
                "DATOS|N2|cota_eje=99=m=EPANET",
                "REDES|1|N|comun.accesorio|union|N1|pendiente|0|0|||",
                "REDES|1|N|comun.accesorio|union|N2|pendiente|20|0|||",
                "REDES|1|L|agua.tuberia|conduccion|T1|pendiente|110|0,0,100;20,0,99|||N1|N2||eje|EPANET (red.inp)",
                "REDES|1|L|agua.tuberia|conduccion|T2|pendiente|110|0,0,100;20,0,99|||N1|N2|||",
            ],
            "reference",
        );
        let t1 = p.link_by_code("T1").unwrap();
        assert_eq!(t1.height_reference(), Some(HeightReference::Eje));
        assert_eq!(
            t1.height_reference.as_ref().unwrap().source,
            "EPANET (red.inp)"
        );
        assert_eq!(t1.cotas_trazado(), Some((100.0, 99.0)));
        let t2 = p.link_by_code("T2").unwrap();
        assert_eq!(t2.height_reference(), None);
        assert_eq!(t2.cotas_trazado(), Some((100.0, 99.0)));
    }

    /// F15-05b: the `DATOS|` body keeps a source that holds `=`, and leaves out a value that is
    /// not a finite number or a piece without its four parts, instead of inventing one.
    #[test]
    fn carried_data_keeps_its_source_and_leaves_out_what_it_cannot_read() {
        let textos = [
            "ATTRS|P1|material=PVC;profundo=true;n=3".to_string(),
            "DATOS|P1|caudal=12.5=L/s=SWMM (q=1);mal=NaN=m=x;corto=1=m".to_string(),
            "ATTRS|sin-cuerpo".to_string(),
        ];
        let carried = CarriedData::read(&textos);
        let datos = carried.datos("P1");
        assert_eq!(datos.len(), 1, "{datos:?}");
        assert_eq!(datos["caudal"].valor, 12.5);
        assert_eq!(datos["caudal"].unidad, "L/s");
        assert_eq!(datos["caudal"].fuente, "SWMM (q=1)");
        let attrs = carried.attrs("P1");
        assert_eq!(attrs["material"], Value::Text("PVC".into()));
        assert_eq!(attrs["profundo"], Value::Bool(true));
        assert_eq!(attrs["n"], Value::Int(3));
        assert!(carried.attrs("sin-cuerpo").is_empty());
        assert!(carried.datos("P2").is_empty());
    }

    /// F15-05b: a link's carried `sin_dato` keeps only the keys a link can lack, and what the
    /// line itself lacks is added once.
    #[test]
    fn a_link_lacks_what_it_carried_and_what_its_line_lacks() {
        let carried = format!("{},otra,", crate::model::COTA_VERTICES);
        assert_eq!(
            info_link_missing(&carried, false, false),
            vec![crate::model::COTA_VERTICES.to_string()]
        );
        let carried = crate::model::COTA_SOLERA.to_string();
        assert_eq!(
            info_link_missing(&carried, true, true),
            vec![
                crate::model::COTA_SOLERA.to_string(),
                crate::model::DIAMETRO_NOMINAL.to_string()
            ]
        );
    }

    /// F15-05b: a section shape enters the attributes only from the family's list.
    #[test]
    fn a_section_shape_comes_from_the_family_list() {
        let attrs = BTreeMap::new();
        let ok = section_attrs("saneamiento.tuberia", &attrs, Some("ovoide")).unwrap();
        assert_eq!(ok["seccion"], Value::Text("ovoide".into()));
        assert!(
            section_attrs("saneamiento.tuberia", &attrs, None)
                .unwrap()
                .is_empty()
        );
        let err = section_attrs("saneamiento.tuberia", &attrs, Some("estrella")).unwrap_err();
        assert!(
            err.starts_with("seccion «estrella» no está en la lista"),
            "{err}"
        );
        let err = section_attrs("saneamiento.pozo", &attrs, Some("ovoide")).unwrap_err();
        assert!(err.contains("no tiene atributo «seccion»"), "{err}");
    }
}
