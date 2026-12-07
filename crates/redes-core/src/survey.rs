//! `redes.topografia/1`: the canonical survey contract (D18, F17-11).
//!
//! An agent following `skills/redes-ingesta/references/topografia.md` translates the field survey
//! (PNEZD text, DXF, LandXML) and classifies every point; this module only validates the file and
//! triangulates it. Nothing is reclassified, renumbered or filled in: a file that does not add up
//! is rejected with the reason.

use crate::error::RedesError;
use crate::redes_err;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::geom::P2;
use crate::ingest::{
    IncomingCrs, SourceCrs, check_area_of_use, check_coordinates, check_vertical_datum,
    incoming_crs,
};
use crate::las::{LasOptions, LasReport};
use crate::model::{Fuente, Project};
use crate::sources::Fuentes;
use crate::surfaces::SurfaceImport;
use crate::survey_points::{IndexTable, NumberIndex, NumberList, SurveyPoints, mix};
use crate::terrain::{
    ClipRing, GridUse, PointClass, RingTest, SurfacePoint, Survey, SurveyChain, SurveyPoint,
    Terrain, TinInput, VerticalDatum, segments_cross,
};
use crate::terrain_file::MAX_TIN_POINTS;
use crate::terrain_quality::{ImportFacts, Location, QualityOptions, SurveyQuality};
use crate::terrain_terraces::TerraceFlips;

pub const SURVEY_SCHEMA: &str = "redes.topografia/1";

/// Two TIN points closer than this in plan are the same place.
const SAME_PLACE_M: f64 = 0.001;
/// Two heights closer than this are the same height.
const SAME_HEIGHT_M: f64 = 0.001;
/// Grid nodes accepted at most (4 000 × 4 000): a DEM covers far more than a project needs, so a
/// grid this big is one that was not cropped to the site. A grid alone is triangulated cell by
/// cell, so 4 M nodes cost what 4 M survey points cost (F21-06d).
const GRID_NODES_MAX: usize = 16_000_000;
/// Examples listed in an error message; the count says how many there are in all.
const EXAMPLES: usize = 8;
/// No ground lies 100 km above or below its datum: a height past this is an undeclared no-data
/// value or a unit slip, never terrain (RD-T3).
const MAX_ABS_HEIGHT_M: f64 = 1e5;
/// A grid value this close to `sin_dato`, relative to it, is that sentinel: a DEM exported through
/// single precision writes −9999 back as −9999.0001 (RD-T3).
const NODATA_RELATIVE_TOLERANCE: f64 = 1e-6;

/// A new surface whose vertical datum is not that of another surface of the project (RD-T1).
pub const DATUM_MIX: &str = "W_DATUM_SUPERFICIES";

/// The warnings a survey import gives with a code, for `redes esquema`.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    DATUM_MIX,
    "importar topografia: la superficie declara otro datum vertical que otra superficie del proyecto, o una de las dos no lo declara; se importa, pero Redes no convierte entre datums (D29) y sus cotas no casan entre sí",
    0,
)];

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SurveyFile {
    pub schema: String,
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(default)]
    pub crs: String,
    /// The datum shift to use where EPSG publishes several (PSAD56), e.g. `EPSG:3990` (F21-10).
    #[serde(rename = "transformacion", default)]
    pub transformation: String,
    /// Coordinate epoch in decimal years (RD-T10). Absent means undeclared.
    #[serde(rename = "epoca", default)]
    pub epoch: Option<f64>,
    #[serde(rename = "datum_vertical")]
    pub vertical_datum: VerticalDatum,
    #[serde(rename = "fuente", default)]
    pub source: String,
    #[serde(rename = "puntos", default)]
    pub points: SurveyPoints,
    #[serde(rename = "quiebres", default)]
    pub breaklines: Vec<FileChain>,
    #[serde(rename = "contorno", default)]
    pub boundary: NumberList,
    #[serde(rename = "huecos", default)]
    pub holes: Vec<FileChain>,
    #[serde(rename = "malla", default)]
    pub grid: Option<ElevationGrid>,
}

/// A chain as the file writes it: the numbers of its points.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FileChain {
    #[serde(rename = "descripcion", default)]
    pub description: String,
    #[serde(rename = "puntos")]
    pub points: NumberList,
}

/// A regular elevation grid (a DEM such as Copernicus GLO-30), already projected to the CRS.
/// `values` go row by row from the north-west cell: rows advance south, columns east.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElevationGrid {
    #[serde(rename = "e_centro_noroeste")]
    pub northwest_center_e: f64,
    #[serde(rename = "n_centro_noroeste")]
    pub northwest_center_n: f64,
    #[serde(rename = "celda_m")]
    pub cell_m: f64,
    #[serde(rename = "filas")]
    pub rows: usize,
    #[serde(rename = "columnas")]
    pub cols: usize,
    #[serde(rename = "sin_dato", default)]
    pub nodata: Option<f64>,
    #[serde(rename = "valores")]
    pub values: Vec<f64>,
    #[serde(rename = "fuente", default)]
    pub source: String,
}

impl ElevationGrid {
    fn has_height(&self, z: f64) -> bool {
        z.is_finite() && self.nodata.is_none_or(|nd| !is_nodata(z, nd))
    }

    fn geometry(&self) -> crate::grid_tin::GridGeometry {
        crate::grid_tin::GridGeometry {
            northwest_e: self.northwest_center_e,
            northwest_n: self.northwest_center_n,
            cell_m: self.cell_m,
            rows: self.rows,
            cols: self.cols,
        }
    }

    fn checked(&self) -> Result<(), RedesError> {
        if !(self.cell_m.is_finite() && self.cell_m > 0.0) {
            return Err(redes_err!(
                TopoGrid,
                "celda_m = {}; debe ser un tamaño de celda positivo en metros",
                self.cell_m
            ));
        }
        if self.rows == 0
            || self.cols == 0
            || self.rows.saturating_mul(self.cols) != self.values.len()
        {
            return Err(redes_err!(
                TopoGrid,
                "filas × columnas = {} × {} y hay {} valores; deben coincidir",
                self.rows,
                self.cols,
                self.values.len()
            ));
        }
        Ok(())
    }
}

fn is_nodata(z: f64, nodata: f64) -> bool {
    (z - nodata).abs() <= NODATA_RELATIVE_TOLERANCE * nodata.abs().max(1.0)
}

/// What the import read and built, for the CLI envelope.
#[derive(Clone, Debug, Default, Serialize)]
pub struct SurveyReport {
    pub nombre: String,
    pub crs: String,
    pub datum_vertical: &'static str,
    pub puntos: usize,
    pub por_clase: HashMap<&'static str, usize>,
    pub quiebres: usize,
    pub contorno: bool,
    pub huecos: usize,
    pub nodos_malla: usize,
    pub vertices_tin: usize,
    pub triangulos: usize,
    /// The reprojection applied to the survey (F21-10); absent when it came in the project's CRS.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reproyeccion: Option<String>,
    /// The surface it went into (F21-07) and whether that is the reference one.
    pub superficie: String,
    pub referencia: bool,
    /// `--agregar`: the points the surface already had; the rest came with this file.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub puntos_previos: Option<usize>,
    /// `--sin-terrazas` (F21-08): the flat triangles before and after, and the edges flipped.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub sin_terrazas: Option<TerraceFlips>,
    /// How a grid alone was triangulated (F21-06d); absent when the grid went through the CDT
    /// with survey points.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub triangulacion_malla: Option<&'static str>,
    /// What a LAS cloud brought and what was kept of it (F21-06d).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub las: Option<LasReport>,
    pub avisos: Vec<String>,
    /// The warnings with a code ([`WARNING_CODES`]); the CLI gives them as diagnostics.
    #[serde(skip)]
    pub coded_warnings: Vec<(&'static str, String)>,
    /// Quality and density of the survey (F21-04); the CLI puts it in its own `calidad` block.
    #[serde(skip)]
    pub calidad: SurveyQuality,
    /// What those checks took, for the bench.
    #[serde(skip)]
    pub calidad_ms: f64,
}

static IMPORT_STAGE_HOOK: std::sync::OnceLock<fn(&'static str)> = std::sync::OnceLock::new();

/// Has `hook` called with the name of each stage of a survey import as it ends («leer», «plan»,
/// «triangular», «calidad», «piramide»): the bench measures the memory of each one there (F21-06c).
pub fn on_import_stage(hook: fn(&'static str)) {
    let _ = IMPORT_STAGE_HOOK.set(hook);
}

fn stage_done(name: &'static str) {
    if let Some(hook) = IMPORT_STAGE_HOOK.get() {
        hook(name);
    }
}

/// Reads, validates and triangulates a `redes.topografia/1` file into the project's terrain, and
/// builds its level-of-detail pyramid so the first opening does not have to (F21-06).
///
/// The file is parsed as it streams in, straight into the contract's types: no JSON tree of a
/// survey of millions of points is ever held (that tree took 4.8 GB at 5 M points).
///
/// The file is read through `fuentes` (F15-14d); the journal entry is `aplicar`'s.
pub fn import_survey(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
) -> Result<SurveyReport, RedesError> {
    import_survey_from(p, fuentes, path, &SourceCrs::default())
}

/// [`import_survey`] with the command line's `--crs` and `--transformacion`.
pub fn import_survey_from(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
) -> Result<SurveyReport, RedesError> {
    import_survey_with(p, fuentes, path, given, &QualityOptions::default())
}

/// [`import_survey_from`] with the user's thresholds for the quality report (F21-04).
pub fn import_survey_with(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
    quality: &QualityOptions,
) -> Result<SurveyReport, RedesError> {
    import_survey_into(p, fuentes, path, given, quality, &SurfaceImport::default())
}

/// [`import_survey_with`] into a named surface, replacing it or adding to it (F21-07).
pub fn import_survey_into(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
    quality: &QualityOptions,
    asked: &SurfaceImport,
) -> Result<SurveyReport, RedesError> {
    import_terrain(
        p,
        fuentes,
        path,
        given,
        quality,
        asked,
        &LasOptions::default(),
    )
}

/// [`import_survey_into`] of a `redes.topografia/1` or an ASPRS LAS cloud, with what the command
/// line asks of the cloud (F21-06d).
pub fn import_terrain(
    p: &mut Project,
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
    quality: &QualityOptions,
    asked: &SurfaceImport,
    las: &LasOptions,
) -> Result<SurveyReport, RedesError> {
    let target = p.import_target(asked)?;
    let base = match (&target.name, target.add) {
        (Some(name), true) => p.surface(name),
        _ => None,
    };
    let delivery = read_delivery(fuentes, path, given, las)?;
    stage_done("leer");
    let was_empty = p.is_empty();
    let (mut terrain, mut report, incoming) = terrain_from(
        p,
        delivery.file,
        path,
        &delivery.given,
        quality,
        base,
        asked.flip_terraces,
    )?;
    report.avisos.splice(0..0, delivery.warnings);
    report.las = delivery.las;
    if let Some(name) = target.name {
        terrain.name = name;
    }
    report.superficie = terrain.name.clone();
    for (code, message) in vertical_datum_mix(p, &terrain) {
        report.avisos.push(message.clone());
        report.coded_warnings.push((code, message));
    }
    for message in incoming.epoch_mix(p) {
        report.avisos.push(message.clone());
        report
            .coded_warnings
            .push((crate::ingest::EPOCH_MIX, message));
    }
    terrain.ensure_pyramid();
    stage_done("piramide");
    p.crs = incoming.project_crs.clone();
    let triangulation: Vec<String> = report
        .triangulacion_malla
        .map(|d| format!("malla: {d}"))
        .into_iter()
        .chain(report.sin_terrazas.map(|f| f.source_note()))
        .collect();
    p.fuentes.push(Fuente {
        app: terrain
            .survey
            .as_ref()
            .map(|s| s.source.clone())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "topografía".into()),
        archivo: path.display().to_string(),
        formato: if report.las.is_some() {
            "las"
        } else {
            "topografia"
        }
        .into(),
        importado_en: crate::ingest::today(),
        crs: Some(incoming.reprojection.source.id.clone()),
        reprojection: incoming.record(),
        superficie: Some(terrain.name.clone()),
        triangulation: (!triangulation.is_empty()).then(|| triangulation.join("; ")),
        thinning: report.las.as_ref().and_then(|l| l.source_note()),
        epoch: incoming.epoch,
    });
    p.put_surface(terrain);
    report.referencia = p.reference_surface_name() == Some(report.superficie.as_str());
    if was_empty {
        p.center_origin();
    }
    Ok(report)
}

/// The project's other surfaces whose heights are not in `incoming`'s vertical datum. Redes does
/// not convert between datums (D29): the mix is said, and the surface still goes in, since each
/// one is drawn with its own heights (RD-T1).
fn vertical_datum_mix(p: &Project, incoming: &Terrain) -> Vec<(&'static str, String)> {
    let new = incoming.vertical_datum;
    p.surfaces()
        .map(|(t, _)| t)
        .filter(|t| t.name != incoming.name && t.vertical_datum != new)
        .map(|t| {
            let other = t.vertical_datum;
            let why = if new.is_declared() && other.is_declared() {
                "Redes no convierte entre datums verticales (D29): sus cotas no casan entre sí; convierta en origen o declare el mismo datum"
            } else {
                "una de las dos no declara datum vertical: no se puede comprobar que sus cotas casen"
            };
            let message = format!(
                "la superficie «{}» está en {} y la superficie «{}» en {}: {why}",
                incoming.name,
                new.label(),
                t.name,
                other.label()
            );
            (DATUM_MIX, message)
        })
        .collect()
}

/// A delivery read into the contract, with the `--crs` left to apply and what it warned of.
struct Delivery {
    file: SurveyFile,
    given: SourceCrs,
    las: Option<LasReport>,
    warnings: Vec<String>,
}

/// A LAS cloud becomes a survey of `terreno` points and nothing else (no breaklines, boundary,
/// holes or grid); anything else is read as `redes.topografia/1`.
fn read_delivery(
    fuentes: &dyn Fuentes,
    path: &Path,
    given: &SourceCrs,
    las: &LasOptions,
) -> Result<Delivery, RedesError> {
    if crate::las::is_las(fuentes, path) {
        let cloud = crate::las::read_cloud(fuentes, path, las, given)?;
        let name = path
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_default();
        return Ok(Delivery {
            file: SurveyFile {
                schema: SURVEY_SCHEMA.into(),
                name,
                crs: cloud.crs,
                transformation: String::new(),
                epoch: None,
                vertical_datum: cloud.vertical_datum,
                source: cloud.source,
                points: cloud.points,
                breaklines: Vec::new(),
                boundary: NumberList::default(),
                holes: Vec::new(),
                grid: None,
            },
            given: cloud.given,
            las: Some(cloud.report),
            warnings: cloud.warnings,
        });
    }
    if !las.is_default() {
        return Err(redes_err!(
            ArgInvalid,
            "--clases, --paso y --datum-vertical son solo para nubes LAS; un redes.topografia/1 dice la clase de cada punto y su datum_vertical en el archivo"
        ));
    }
    let parsed = serde_json::from_reader(fuentes.abrir(path)?);
    let survey = checked(parsed, || {
        declared_schema(serde_json::from_reader(fuentes.abrir(path)?))
    })?;
    Ok(Delivery {
        file: survey,
        given: given.clone(),
        las: None,
        warnings: Vec::new(),
    })
}

/// The terrain a `redes.topografia/1` text describes, checked against the project it would go
/// into (CRS, vertical datum). `path` names the file in messages and gives the fallback name.
pub fn survey_terrain(
    p: &Project,
    text: &str,
    path: &Path,
) -> Result<(Terrain, SurveyReport), RedesError> {
    let survey = checked(serde_json::from_str(text), || {
        declared_schema(serde_json::from_str(text))
    })?;
    terrain_from(
        p,
        survey,
        path,
        &SourceCrs::default(),
        &QualityOptions::default(),
        None,
        false,
    )
    .map(|(t, r, _)| (t, r))
}

fn terrain_from(
    p: &Project,
    mut file: SurveyFile,
    path: &Path,
    given: &SourceCrs,
    quality: &QualityOptions,
    base: Option<&Terrain>,
    flip_terraces: bool,
) -> Result<(Terrain, SurveyReport, IncomingCrs), RedesError> {
    const ORIGIN: &str = "la topografía";
    let incoming = incoming_crs(
        p,
        &file.crs,
        &file.transformation,
        file.epoch,
        given,
        ORIGIN,
    )?;
    let grid_origin = file
        .grid
        .as_ref()
        .map(|g| ("malla", g.northwest_center_e, g.northwest_center_n));
    check_coordinates(
        &incoming.reprojection.source,
        file.points
            .iter()
            .map(|q| (q.number, q.e, q.n))
            .chain(grid_origin),
        ORIGIN,
    )?;
    check_area_of_use(
        &incoming.reprojection.source,
        || {
            file.points
                .iter()
                .map(|q| (q.number, q.e, q.n))
                .chain(grid_origin)
        },
        ORIGIN,
    )?;
    check_heights(&file)?;
    if !incoming.reprojection.is_identity() {
        if file.grid.is_some() {
            return Err(redes_err!(
                Crs,
                "la malla de elevación viene en {} y el proyecto está en {}: una rejilla reproyectada deja de ser regular; recórtela y remuestréela en el CRS del proyecto en origen",
                incoming.reprojection.source.id,
                incoming.project_crs
            ));
        }
        for i in 0..file.points.len() {
            let q = file.points.get(i);
            let (e, n) = incoming.apply(q.e, q.n);
            file.points.set_plan(i, e, n);
        }
    }
    let mut avisos = Vec::new();
    avisos.extend(check_vertical_datum(
        p.vertical_datum,
        None,
        file.vertical_datum,
        "la topografía",
    )?);
    let previous_points = match base {
        Some(t) => Some(join_survey(t, &mut file)?),
        None => None,
    };
    let name = if file.name.is_empty() {
        path.file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "topografia".into())
    } else {
        file.name.clone()
    };
    let Built {
        mut terrain,
        chains,
        grid_use,
        facts,
        grid_triangulation,
    } = match file.grid.as_ref() {
        Some(grid) if file.points.is_empty() && base.is_none() => {
            grid_alone(&name, file.vertical_datum, grid, &mut avisos)?
        }
        _ => surveyed(&name, &file, base, &mut avisos)?,
    };
    avisos.extend(incoming.adopted.clone());
    let mut por_clase = HashMap::new();
    for i in 0..file.points.len() {
        *por_clase.entry(file.points.class(i).key()).or_insert(0) += 1;
    }
    if terrain.tris.is_empty() {
        return Err(redes_err!(
            TopoEmpty,
            "no queda ningún triángulo: los puntos son colineales o el contorno no encierra ninguno"
        ));
    }
    let flips = flip_terraces.then(|| crate::terrain_terraces::flip_flat_triangles(&mut terrain));
    if let Some(f) = &flips {
        avisos.push(format!(
            "--sin-terrazas: {} arista(s) volteada(s) entre triángulos levantados; triángulos planos {} → {}. Cambia la interpolación entre curvas, no las cotas de los puntos",
            f.flipped_edges, f.flat_before, f.flat_after
        ));
    }
    let mut report = SurveyReport {
        nombre: name,
        crs: incoming.project_crs.clone(),
        reproyeccion: incoming.record(),
        datum_vertical: file.vertical_datum.key(),
        puntos: file.points.len(),
        por_clase,
        quiebres: chains.breaklines.len(),
        contorno: !chains.boundary.is_empty(),
        huecos: chains.holes.len(),
        nodos_malla: grid_use.as_ref().map_or(0, |g| g.nodes_used),
        vertices_tin: terrain.points.len(),
        triangulos: terrain.tris.len(),
        puntos_previos: previous_points,
        sin_terrazas: flips,
        triangulacion_malla: grid_triangulation,
        avisos,
        ..SurveyReport::default()
    };
    terrain.survey = Some(Survey {
        source: file.source,
        points: file.points,
        breaklines: chains.breaklines,
        boundary: chains.boundary,
        holes: chains.holes,
        grid: grid_use,
    });
    let t0 = std::time::Instant::now();
    report.calidad = crate::terrain_quality::assess(&terrain, quality, facts);
    report.calidad_ms = t0.elapsed().as_secs_f64() * 1000.0;
    stage_done("calidad");
    Ok((terrain, report, incoming))
}

/// Heights no ground can have: of the points that enter the TIN, and of the grid nodes that are
/// not `sin_dato` (RD-T3). A LAS cloud comes through here too, as survey points.
fn check_heights(file: &SurveyFile) -> Result<(), RedesError> {
    let impossible = |z: f64| z.abs() > MAX_ABS_HEIGHT_M;
    let mut found: Vec<String> = file
        .points
        .iter()
        .filter(|q| q.class.enters_tin() && impossible(q.z))
        .map(|q| format!("{} (z {})", q.number, q.z))
        .collect();
    if let Some(grid) = &file.grid {
        let cols = grid.cols.max(1);
        found.extend(
            grid.values
                .iter()
                .enumerate()
                .filter(|&(_, &z)| grid.has_height(z) && impossible(z))
                .map(|(i, z)| {
                    format!(
                        "malla fila {} columna {} (z {z})",
                        i / cols + 1,
                        i % cols + 1
                    )
                }),
        );
    }
    if found.is_empty() {
        return Ok(());
    }
    Err(redes_err!(
        TopoElevation,
        "{} cota(s) imposibles, de más de {MAX_ABS_HEIGHT_M} m en valor absoluto: {}. Suele ser un valor «sin dato» que no se declaró (`sin_dato` de la malla) o cotas en otra unidad; corríjalo en la traducción, nunca se recorta",
        found.len(),
        examples(&found)
    ))
}

/// The TIN of a delivery and what the survey keeps of how it was built.
struct Built {
    terrain: Terrain,
    chains: ResolvedChains,
    grid_use: Option<GridUse>,
    facts: ImportFacts,
    grid_triangulation: Option<&'static str>,
}

/// Survey points (with the grid around them, if any) through the constrained Delaunay.
fn surveyed(
    name: &str,
    file: &SurveyFile,
    base: Option<&Terrain>,
    avisos: &mut Vec<String>,
) -> Result<Built, RedesError> {
    let base_survey = base.and_then(|t| t.survey.as_ref());
    let (plan, chains) = plan_tin(
        &file.points,
        &SurveyChains::of(base_survey, file),
        file.grid.as_ref(),
        avisos,
    )?;
    if plan.input.points.len() > MAX_TIN_POINTS {
        return Err(redes_err!(
            TopoTooLarge,
            "{} puntos entrarían al TIN y el máximo es {MAX_TIN_POINTS}; parta el levantamiento por zonas o aligérelo en origen",
            plan.input.points.len()
        ));
    }
    let TinPlan {
        input,
        names,
        grid_use,
        facts,
    } = plan;
    stage_done("plan");
    let terrain = Terrain::triangulate(name, file.vertical_datum, input)
        .map_err(|c| names.crossing_error(&c.edges, &file.points))?;
    drop(names);
    stage_done("triangular");
    Ok(Built {
        terrain,
        chains,
        grid_use,
        facts,
        grid_triangulation: None,
    })
}

/// A grid with no survey points: two triangles per cell, no Delaunay (F21-06d).
fn grid_alone(
    name: &str,
    vertical_datum: VerticalDatum,
    grid: &ElevationGrid,
    avisos: &mut Vec<String>,
) -> Result<Built, RedesError> {
    grid.checked()?;
    if grid.values.len() > GRID_NODES_MAX {
        return Err(redes_err!(
            TopoGrid,
            "la malla tiene {} nodos (máximo {GRID_NODES_MAX}); recorte la malla a la zona del proyecto",
            grid.values.len()
        ));
    }
    let tin = crate::grid_tin::triangulate(&grid.geometry(), &grid.values, |z| grid.has_height(z));
    stage_done("plan");
    if tin.nodata_nodes > 0 {
        avisos.push(format!(
            "{} nodo(s) de la malla sin dato: las celdas que los tocan quedan sin triángulos y sin cota",
            tin.nodata_nodes
        ));
    }
    let nodes_used = tin.points.len();
    let terrain = Terrain::from_triangles(name, vertical_datum, tin.points, tin.tris);
    stage_done("triangular");
    Ok(Built {
        terrain,
        chains: ResolvedChains {
            breaklines: Vec::new(),
            boundary: Vec::new(),
            holes: Vec::new(),
        },
        grid_use: Some(GridUse {
            source: grid.source.clone(),
            cell_m: grid.cell_m,
            rows: grid.rows,
            cols: grid.cols,
            nodes_used,
        }),
        facts: ImportFacts {
            duplicates: Vec::new(),
            check_breaklines: false,
        },
        grid_triangulation: Some(crate::grid_tin::DIAGONAL),
    })
}

/// `--agregar` (F21-07): the surface's own survey goes in front of the file's, in the project's
/// CRS already, so the union is validated and triangulated like any survey. The point numbers of
/// both must differ (no number is chosen over another); points at the same place are the quality
/// report's duplicates (F21-04). Returns how many points the surface had.
fn join_survey(base: &Terrain, file: &mut SurveyFile) -> Result<usize, RedesError> {
    let cannot = |why: &str| {
        redes_err!(
            SurfaceMerge,
            "no se puede agregar a la superficie «{}»: {why}",
            base.name
        )
    };
    let Some(survey) = &base.survey else {
        return Err(cannot(
            "no guarda los puntos de su levantamiento (no entró como redes.topografia/1); vuelva a importarla entera",
        ));
    };
    if survey.grid.is_some() || file.grid.is_some() {
        return Err(cannot(
            "una malla de elevación no se une con otros puntos; importe la superficie entera de nuevo",
        ));
    }
    if !survey.boundary.is_empty() && !file.boundary.is_empty() {
        return Err(cannot(
            "las dos traen contorno y una superficie tiene uno; quite uno de ellos o escriba el contorno de la unión",
        ));
    }
    if base.vertical_datum != file.vertical_datum {
        return Err(redes_err!(
            Datum,
            "la superficie «{}» está en {} y el archivo en {}",
            base.name,
            base.vertical_datum.key(),
            file.vertical_datum.key()
        ));
    }
    let previous = survey.points.len();
    file.points = survey.points.joined(&file.points);
    file.source = match (survey.source.is_empty(), file.source.is_empty()) {
        (_, true) => survey.source.clone(),
        (true, false) => file.source.clone(),
        (false, false) if survey.source == file.source => file.source.clone(),
        (false, false) => format!("{}; {}", survey.source, file.source),
    };
    Ok(previous)
}

/// Only the `schema` of a file that did not read as the contract: another version must say so,
/// not fail on a field that changed.
#[derive(Deserialize)]
struct DeclaredSchema {
    #[serde(default)]
    schema: Option<serde_json::Value>,
}

/// `Err` when the file is not even a JSON object (a PNEZD text, a truncated file).
fn declared_schema(
    parsed: Result<DeclaredSchema, serde_json::Error>,
) -> Result<Option<String>, RedesError> {
    let declared = parsed.map_err(|e| redes_err!(FormatParse, "{e}"))?;
    Ok(declared.schema.map(|v| match v {
        serde_json::Value::String(s) => s,
        other => other.to_string(),
    }))
}

/// Schema first (another version must not be read as this one), then the strict structure.
fn checked(
    parsed: Result<SurveyFile, serde_json::Error>,
    schema_of_unreadable: impl FnOnce() -> Result<Option<String>, RedesError>,
) -> Result<SurveyFile, RedesError> {
    let (schema, structure_error) = match parsed {
        Ok(file) => (Some(file.schema.clone()), Ok(file)),
        Err(e) => (schema_of_unreadable()?, Err(e)),
    };
    match schema.as_deref() {
        Some(SURVEY_SCHEMA) => {}
        Some(s) if s.starts_with("redes.topografia/") => {
            return Err(redes_err!(
                FormatVersion,
                "la topografía es `{s}` y esta app solo importa `{SURVEY_SCHEMA}`"
            ));
        }
        Some(s) => {
            return Err(redes_err!(
                FormatUnsupported,
                "`{s}` no es una topografía; se espera `\"schema\": \"{SURVEY_SCHEMA}\"`"
            ));
        }
        None => {
            return Err(redes_err!(
                FormatUnsupported,
                "falta `\"schema\": \"{SURVEY_SCHEMA}\"`"
            ));
        }
    }
    structure_error.map_err(|e| {
        let msg = e.to_string();
        if msg.contains("unknown field") {
            redes_err!(
                FormatField,
                "campo que no es del contrato {SURVEY_SCHEMA}: {msg}"
            )
        } else {
            redes_err!(FormatParse, "{msg}")
        }
    })
}

/// The chains to validate and triangulate: those of the surface added to (`--agregar`), already
/// as point indices, then the file's, as numbers.
struct SurveyChains<'a> {
    breaklines: Vec<ChainIn<'a>>,
    boundary: Option<ChainIn<'a>>,
    holes: Vec<ChainIn<'a>>,
}

struct ChainIn<'a> {
    description: &'a str,
    points: ChainPoints<'a>,
}

#[derive(Clone, Copy)]
enum ChainPoints<'a> {
    Numbers(&'a NumberList),
    Indices(&'a [u32]),
}

impl<'a> ChainIn<'a> {
    fn of_file(c: &'a FileChain) -> ChainIn<'a> {
        ChainIn {
            description: &c.description,
            points: ChainPoints::Numbers(&c.points),
        }
    }

    fn of_survey(c: &'a SurveyChain) -> ChainIn<'a> {
        ChainIn {
            description: &c.description,
            points: ChainPoints::Indices(&c.points),
        }
    }
}

impl<'a> SurveyChains<'a> {
    fn of(base: Option<&'a Survey>, file: &'a SurveyFile) -> SurveyChains<'a> {
        let base_breaklines = base.into_iter().flat_map(|s| &s.breaklines);
        let base_holes = base.into_iter().flat_map(|s| &s.holes);
        let boundary = if !file.boundary.is_empty() {
            Some(ChainIn {
                description: "contorno",
                points: ChainPoints::Numbers(&file.boundary),
            })
        } else {
            base.filter(|s| !s.boundary.is_empty()).map(|s| ChainIn {
                description: "contorno",
                points: ChainPoints::Indices(&s.boundary),
            })
        };
        SurveyChains {
            breaklines: base_breaklines
                .map(ChainIn::of_survey)
                .chain(file.breaklines.iter().map(ChainIn::of_file))
                .collect(),
            boundary,
            holes: base_holes
                .map(ChainIn::of_survey)
                .chain(file.holes.iter().map(ChainIn::of_file))
                .collect(),
        }
    }
}

/// The chains as the survey keeps them: point indices, in the order the file listed them.
struct ResolvedChains {
    breaklines: Vec<SurveyChain>,
    boundary: Vec<u32>,
    holes: Vec<SurveyChain>,
}

/// The validated triangulation input, with what is needed to name a conflict.
struct TinPlan {
    input: TinInput,
    names: ConstraintNames,
    grid_use: Option<GridUse>,
    /// What the quality report needs and the TIN no longer shows (F21-04).
    facts: ImportFacts,
}

/// What names the constraint edges of a TIN in an error: the chain each one comes from and the
/// survey point behind each vertex. Kept compact (an index per edge and per point) because a
/// survey from contours has a constraint edge per point (F21-06c).
struct ConstraintNames {
    /// TIN vertex of each survey point (`NO_VERTEX` for excluded points).
    vertex_of_point: Vec<u32>,
    /// TIN vertices that are survey points; the rest are grid nodes.
    survey_vertices: u32,
    constraints: Vec<[u32; 2]>,
    /// For each constraint edge, an index into `chains`.
    origin: Vec<u32>,
    chains: Vec<String>,
}

const NO_VERTEX: u32 = u32::MAX;

impl ConstraintNames {
    fn crossing_error(&self, edges: &[[u32; 2]], points: &SurveyPoints) -> RedesError {
        let wanted: HashSet<u32> = edges.iter().flatten().copied().collect();
        let mut point_of: HashMap<u32, usize> = HashMap::new();
        for (i, &v) in self.vertex_of_point.iter().enumerate() {
            if wanted.contains(&v) {
                point_of.entry(v).or_insert(i);
            }
        }
        let mut origin_of: HashMap<[u32; 2], u32> = HashMap::new();
        for (&[a, b], &o) in self.constraints.iter().zip(&self.origin) {
            if wanted.contains(&a) && wanted.contains(&b) {
                origin_of.insert(edge_key(a, b), o);
            }
        }
        let name = |v: u32| match point_of.get(&v) {
            Some(&i) if v < self.survey_vertices => points.number(i).to_string(),
            _ => format!("nodo de malla {v}"),
        };
        let described: Vec<String> = edges
            .iter()
            .map(|&[a, b]| {
                let origin = origin_of
                    .get(&edge_key(a, b))
                    .map(|&o| self.chains[o as usize].clone())
                    .unwrap_or_else(|| "una restricción".into());
                format!("{origin} (tramo {}–{})", name(a), name(b))
            })
            .collect();
        redes_err!(
            TopoGeometry,
            "{} tramo(s) de quiebre o de contorno cruzan otro: {}. Dos líneas de quiebre no pueden cortarse fuera de un punto común; corríjalo en la traducción",
            described.len(),
            examples(&described)
        )
    }

    fn add(&mut self, edge: [u32; 2], chain: u32) {
        self.constraints.push(edge);
        self.origin.push(chain);
    }
}

fn plan_tin(
    points: &SurveyPoints,
    chains: &SurveyChains<'_>,
    grid: Option<&ElevationGrid>,
    avisos: &mut Vec<String>,
) -> Result<(TinPlan, ResolvedChains), RedesError> {
    let by_number = index_numbers(points)?;
    let TinVertices {
        of_point: vertex_of_point,
        points: mut tin,
        repeats,
    } = tin_vertices(points)?;
    let mut names = ConstraintNames {
        survey_vertices: tin.len() as u32,
        vertex_of_point,
        constraints: Vec::new(),
        origin: Vec::new(),
        chains: Vec::new(),
    };
    let mut resolved = ResolvedChains {
        breaklines: Vec::with_capacity(chains.breaklines.len()),
        boundary: Vec::new(),
        holes: Vec::with_capacity(chains.holes.len()),
    };
    let in_breakline = add_breaklines(chains, &by_number, points, &mut names, &mut resolved)?;

    let mut in_ring = vec![false; points.len()];
    let boundary = match &chains.boundary {
        None => {
            avisos.push(
                "sin contorno: el TIN cubre el casco convexo de los puntos; en las concavidades no hay medida y la cota es una interpolación larga"
                    .into(),
            );
            None
        }
        Some(chain) => {
            let (listed, ring) = resolve_ring("el contorno", chain.points, &by_number, points)?;
            for &i in &ring {
                in_ring[i as usize] = true;
            }
            resolved.boundary = listed;
            Some(clip_ring("el contorno", &ring, points, &mut names))
        }
    };
    let mut holes = Vec::new();
    let boundary_test = boundary.as_ref().map(RingTest::new);
    for (k, chain) in chains.holes.iter().enumerate() {
        let who = chain_name("hueco", k, chain.description);
        let (listed, ring) = resolve_ring(&who, chain.points, &by_number, points)?;
        if let Some(b) = &boundary_test
            && let Some(&out) = ring
                .iter()
                .find(|&&i| !b.contains(plan_of(points.get(i as usize))))
        {
            return Err(redes_err!(
                TopoGeometry,
                "{who}: el punto {} queda fuera del contorno",
                points.number(out as usize)
            ));
        }
        for &i in &ring {
            in_ring[i as usize] = true;
        }
        holes.push(clip_ring(&who, &ring, points, &mut names));
        resolved.holes.push(SurveyChain {
            description: chain.description.to_string(),
            points: listed,
        });
    }
    drop(boundary_test);
    drop(by_number);
    warn_unused_classes(points, &in_breakline, &in_ring, avisos);
    drop((in_breakline, in_ring));

    let grid_use = match grid {
        Some(grid) => Some(add_grid_nodes(
            grid,
            &mut tin,
            &names.constraints,
            boundary.as_ref(),
            &holes,
        )?),
        None => None,
    };
    if tin.len() < 3 {
        return Err(redes_err!(
            TopoEmpty,
            "hay {} punto(s) que entran al TIN (terreno, quiebre, contorno o malla); se necesitan al menos 3",
            tin.len()
        ));
    }
    let constraints = names.constraints.clone();
    Ok((
        TinPlan {
            input: TinInput {
                points: tin,
                constraints,
                boundary,
                holes,
            },
            names,
            grid_use,
            facts: ImportFacts {
                duplicates: repeats,
                check_breaklines: true,
            },
        },
        resolved,
    ))
}

/// Every breakline as constraint edges of the TIN. Returns which points lie on one.
fn add_breaklines(
    chains: &SurveyChains<'_>,
    by_number: &NumberIndex,
    points: &SurveyPoints,
    names: &mut ConstraintNames,
    resolved: &mut ResolvedChains,
) -> Result<Vec<bool>, RedesError> {
    let mut in_breakline = vec![false; points.len()];
    for (k, chain) in chains.breaklines.iter().enumerate() {
        let who = chain_name("quiebre", k, chain.description);
        let idx = resolve_chain(&who, chain.points, by_number, points, BREAKLINE_CLASSES)?;
        if idx.len() < 2 {
            return Err(redes_err!(
                TopoGeometry,
                "{who} tiene {} punto(s); una línea de quiebre necesita al menos 2",
                idx.len()
            ));
        }
        let chain_id = names.chains.len() as u32;
        for pair in idx.windows(2) {
            let (a, b) = (
                names.vertex_of_point[pair[0] as usize],
                names.vertex_of_point[pair[1] as usize],
            );
            assert!(
                a != NO_VERTEX && b != NO_VERTEX,
                "breakline classes enter the TIN"
            );
            if a == b {
                return Err(redes_err!(
                    TopoGeometry,
                    "{who} repite la planta entre los puntos {} y {}",
                    points.number(pair[0] as usize),
                    points.number(pair[1] as usize)
                ));
            }
            names.add([a, b], chain_id);
        }
        names.chains.push(who);
        for &i in &idx {
            in_breakline[i as usize] = true;
        }
        resolved.breaklines.push(SurveyChain {
            description: chain.description.to_string(),
            points: idx,
        });
    }
    Ok(in_breakline)
}

/// The nodes of the elevation grid that enter the TIN, appended to its vertices.
fn add_grid_nodes(
    grid: &ElevationGrid,
    tin: &mut Vec<SurfacePoint>,
    constraints: &[[u32; 2]],
    boundary: Option<&ClipRing>,
    holes: &[ClipRing],
) -> Result<GridUse, RedesError> {
    let nodes = grid_nodes(grid, tin, constraints, boundary, holes)?;
    let used = nodes.len();
    tin.extend(nodes);
    Ok(GridUse {
        source: grid.source.clone(),
        cell_m: grid.cell_m,
        rows: grid.rows,
        cols: grid.cols,
        nodes_used: used,
    })
}

const BREAKLINE_CLASSES: &[PointClass] = &[PointClass::Breakline, PointClass::Boundary];

pub(crate) fn chain_name(kind: &str, k: usize, description: &str) -> String {
    if description.is_empty() {
        format!("{kind} {}", k + 1)
    } else {
        format!("{kind} {} «{}»", k + 1, description)
    }
}

fn edge_key(a: u32, b: u32) -> [u32; 2] {
    [a.min(b), a.max(b)]
}

fn plan_of(q: SurveyPoint<'_>) -> P2 {
    P2::new(q.e, q.n)
}

/// Every point has a number and no number repeats.
fn index_numbers(points: &SurveyPoints) -> Result<NumberIndex, RedesError> {
    if let Some(q) = points.iter().find(|q| q.number.trim().is_empty()) {
        return Err(redes_err!(
            TopoPoint,
            "el punto en ({}, {}) no tiene número; cada punto del levantamiento lleva el suyo",
            q.e,
            q.n
        ));
    }
    let index = NumberIndex::build(points);
    if index.repeated.is_empty() {
        return Ok(index);
    }
    let repeated: Vec<String> = index
        .repeated
        .iter()
        .map(|&i| points.number(i as usize).to_string())
        .collect();
    Err(redes_err!(
        TopoPoint,
        "{} número(s) de punto repetidos: {}. Cada número es único; no se elige uno",
        repeated.len(),
        examples(&repeated)
    ))
}

/// Which survey points become TIN vertices. Same plan and same height: the first one stands for
/// both (with a warning). Same plan and different heights: the surface would need two heights in
/// one place, so the file is rejected.
struct TinVertices {
    /// TIN vertex of each survey point (`NO_VERTEX` for excluded points).
    of_point: Vec<u32>,
    points: Vec<SurfacePoint>,
    /// Points with the plan and height of an earlier one: the TIN keeps the earlier one.
    repeats: Vec<Location>,
}

fn tin_vertices(points: &SurveyPoints) -> Result<TinVertices, RedesError> {
    let place = |i: usize| {
        let q = points.get(i);
        [
            (q.e / SAME_PLACE_M).round() as i64,
            (q.n / SAME_PLACE_M).round() as i64,
        ]
    };
    let mut vertex_of_point = vec![NO_VERTEX; points.len()];
    let mut tin = Vec::with_capacity(points.len());
    let mut at_place = IndexTable::with_capacity(points.len());
    let mut clashes = Vec::new();
    let mut repeats = Vec::new();
    for i in 0..points.len() {
        let q = points.get(i);
        if !q.class.enters_tin() {
            continue;
        }
        let here = place(i);
        let hash = mix(here[0] as u64 ^ mix(here[1] as u64));
        match at_place.insert_or_get(hash, i as u32, |j| place(j as usize) == here) {
            Some(first) => {
                let f = points.get(first as usize);
                if (f.z - q.z).abs() > SAME_HEIGHT_M {
                    clashes.push(format!(
                        "{} (z {}) y {} (z {})",
                        f.number, f.z, q.number, q.z
                    ));
                } else {
                    repeats.push(Location {
                        e: q.e,
                        n: q.n,
                        z: Some(q.z),
                        value: plan_of(q).dist(plan_of(f)),
                        numbers: vec![q.number.to_string(), f.number.to_string()],
                        ..Location::default()
                    });
                    vertex_of_point[i] = vertex_of_point[first as usize];
                }
            }
            None => {
                vertex_of_point[i] = tin.len() as u32;
                tin.push(SurfacePoint::new(q.e, q.n, q.z));
            }
        }
    }
    if !clashes.is_empty() {
        return Err(redes_err!(
            TopoCoincident,
            "{} par(es) de puntos del TIN en la misma planta con distinta cota: {}. La superficie no puede tener dos cotas en un sitio: marque uno como excluido o corríjalo en el origen",
            clashes.len(),
            examples(&clashes)
        ));
    }
    tin.shrink_to_fit();
    Ok(TinVertices {
        of_point: vertex_of_point,
        points: tin,
        repeats,
    })
}

/// The survey points a chain cites, checked: each one exists, has an allowed class and does not
/// repeat the one before.
fn resolve_chain(
    who: &str,
    chain: ChainPoints<'_>,
    by_number: &NumberIndex,
    points: &SurveyPoints,
    allowed: &[PointClass],
) -> Result<Vec<u32>, RedesError> {
    let len = match chain {
        ChainPoints::Numbers(list) => list.len(),
        ChainPoints::Indices(list) => list.len(),
    };
    let mut idx: Vec<u32> = Vec::with_capacity(len);
    for k in 0..len {
        let i = match chain {
            ChainPoints::Indices(list) => list[k],
            ChainPoints::Numbers(list) => {
                let number = list.get(k);
                by_number.find(points, number).ok_or_else(|| {
                    redes_err!(
                        TopoReference,
                        "{who} cita el punto «{number}», que no está en `puntos`"
                    )
                })?
            }
        };
        let number = points.number(i as usize);
        let class = points.class(i as usize);
        if !allowed.contains(&class) {
            let allowed: Vec<&str> = allowed.iter().map(|c| c.key()).collect();
            return Err(redes_err!(
                TopoReference,
                "{who} cita el punto «{number}», de clase {}; aquí solo valen {}",
                class.key(),
                allowed.join(" o ")
            ));
        }
        if idx.last() == Some(&i) {
            return Err(redes_err!(
                TopoGeometry,
                "{who} repite seguido el punto «{number}»"
            ));
        }
        idx.push(i);
    }
    Ok(idx)
}

/// A closed ring: at least three distinct points and no edge crossing another. The closing point
/// may be repeated at the end. Returns the chain as listed and the ring without that repetition.
fn resolve_ring(
    who: &str,
    chain: ChainPoints<'_>,
    by_number: &NumberIndex,
    points: &SurveyPoints,
) -> Result<(Vec<u32>, Vec<u32>), RedesError> {
    const ANY: &[PointClass] = &[
        PointClass::Ground,
        PointClass::Breakline,
        PointClass::Boundary,
        PointClass::Excluded,
    ];
    let listed = resolve_chain(who, chain, by_number, points, ANY)?;
    let mut ring = listed.clone();
    if ring.len() > 1 && ring.first() == ring.last() {
        ring.pop();
    }
    let distinct: HashSet<u32> = ring.iter().copied().collect();
    if distinct.len() < 3 || distinct.len() != ring.len() {
        return Err(redes_err!(
            TopoGeometry,
            "{who} necesita al menos 3 puntos distintos y no repetir ninguno ({} citados, {} distintos)",
            ring.len(),
            distinct.len()
        ));
    }
    let plan: Vec<P2> = ring
        .iter()
        .map(|&i| plan_of(points.get(i as usize)))
        .collect();
    let n = plan.len();
    let number = |k: usize| points.number(ring[k % n] as usize);
    for i in 0..n {
        for j in i + 1..n {
            let adjacent = j == i + 1 || (i == 0 && j == n - 1);
            if !adjacent && segments_cross(plan[i], plan[(i + 1) % n], plan[j], plan[(j + 1) % n]) {
                return Err(redes_err!(
                    TopoGeometry,
                    "{who} se corta a sí mismo: el lado {}–{} cruza el lado {}–{}",
                    number(i),
                    number(i + 1),
                    number(j),
                    number(j + 1)
                ));
            }
        }
    }
    Ok((listed, ring))
}

/// The ring in plan. When every vertex is a TIN vertex its edges become constraints and the clip
/// is exact; an excluded vertex (a building corner) has no height for the surface, so that ring
/// clips by overlap instead.
fn clip_ring(
    who: &str,
    ring: &[u32],
    points: &SurveyPoints,
    names: &mut ConstraintNames,
) -> ClipRing {
    let vertices: Vec<u32> = ring
        .iter()
        .map(|&i| names.vertex_of_point[i as usize])
        .collect();
    let on_tin = vertices.iter().all(|&v| v != NO_VERTEX);
    if on_tin {
        let chain_id = names.chains.len() as u32;
        names.chains.push(who.to_string());
        let n = vertices.len();
        for k in 0..n {
            let (a, b) = (vertices[k], vertices[(k + 1) % n]);
            if a != b {
                names.add([a, b], chain_id);
            }
        }
    }
    ClipRing {
        vertices: ring
            .iter()
            .map(|&i| plan_of(points.get(i as usize)))
            .collect(),
        on_tin,
    }
}

fn warn_unused_classes(
    points: &SurveyPoints,
    in_breakline: &[bool],
    in_ring: &[bool],
    avisos: &mut Vec<String>,
) {
    let loose = |class: PointClass, used: &[bool]| -> Vec<String> {
        (0..points.len())
            .filter(|&i| points.class(i) == class && !used[i])
            .map(|i| points.number(i).to_string())
            .collect()
    };
    let loose_breaks = loose(PointClass::Breakline, in_breakline);
    if !loose_breaks.is_empty() {
        avisos.push(format!(
            "{} punto(s) de clase quiebre no están en ninguna línea de quiebre (entran como terreno): {}",
            loose_breaks.len(),
            examples(&loose_breaks)
        ));
    }
    let loose_bounds = loose(PointClass::Boundary, in_ring);
    if !loose_bounds.is_empty() {
        avisos.push(format!(
            "{} punto(s) de clase contorno no están en el contorno ni en un hueco (entran como terreno): {}",
            loose_bounds.len(),
            examples(&loose_bounds)
        ));
    }
}

/// Grid nodes that enter the TIN. Survey wins where it exists: a node closer than one cell to a
/// survey vertex or to a constraint edge is left out, so the DEM never fights the measured points
/// or bends a breakline. Nodes outside the boundary or inside a hole are left out too.
fn grid_nodes(
    grid: &ElevationGrid,
    survey: &[SurfacePoint],
    constraints: &[[u32; 2]],
    boundary: Option<&ClipRing>,
    holes: &[ClipRing],
) -> Result<Vec<SurfacePoint>, RedesError> {
    grid.checked()?;
    let cell = grid.cell_m;
    let mut occupied: HashSet<(i64, i64)> = HashSet::new();
    let mut mark = |p: P2| {
        occupied.insert(((p.x / cell).floor() as i64, (p.y / cell).floor() as i64));
    };
    for q in survey {
        mark(P2::new(q.e, q.n));
    }
    for [a, b] in constraints {
        let (a, b) = (survey[*a as usize], survey[*b as usize]);
        let (pa, pb) = (P2::new(a.e, a.n), P2::new(b.e, b.n));
        let steps = (pa.dist(pb) / (cell * 0.5)).ceil().max(1.0) as usize;
        for s in 0..=steps {
            mark(pa.lerp(pb, s as f64 / steps as f64));
        }
    }
    let near_survey = |p: P2| {
        let (cx, cy) = ((p.x / cell).floor() as i64, (p.y / cell).floor() as i64);
        (-1..=1).any(|dx| (-1..=1).any(|dy| occupied.contains(&(cx + dx, cy + dy))))
    };
    let boundary = boundary.map(RingTest::new);
    let holes: Vec<RingTest> = holes.iter().map(RingTest::new).collect();
    let mut nodes = Vec::new();
    for row in 0..grid.rows {
        for col in 0..grid.cols {
            let z = grid.values[row * grid.cols + col];
            if !grid.has_height(z) {
                continue;
            }
            let (e, n) = grid.geometry().node(row, col);
            let p = P2::new(e, n);
            let outside = boundary.as_ref().is_some_and(|b| !b.contains(p));
            let in_hole = holes.iter().any(|h| h.contains(p));
            if outside || in_hole || near_survey(p) {
                continue;
            }
            nodes.push(SurfacePoint::new(p.x, p.y, z));
        }
    }
    if nodes.len() > GRID_NODES_MAX {
        return Err(redes_err!(
            TopoGrid,
            "{} nodos de malla entrarían al TIN (máximo {GRID_NODES_MAX}); recorte la malla a la zona del proyecto",
            nodes.len()
        ));
    }
    Ok(nodes)
}

fn examples(items: &[String]) -> String {
    let mut s = items
        .iter()
        .take(EXAMPLES)
        .cloned()
        .collect::<Vec<_>>()
        .join(", ");
    if items.len() > EXAMPLES {
        s.push_str(&format!(" y {} más", items.len() - EXAMPLES));
    }
    s
}
