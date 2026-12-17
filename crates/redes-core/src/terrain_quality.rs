//! Quality and density of a topographic survey (F21-04): what `importar topografia` reports in
//! its `calidad` block and what the view's «Densidad» layer marks.
//!
//! It only looks (D4, D21): nothing here moves, fills, smooths or reclassifies a point, and the
//! terrain, `z_at`, the profile and `validar` never see it. The thresholds are review conventions
//! the user can change, not a norm.

use crate::error::RedesError;
use crate::redes_err;
use std::collections::HashMap;

use serde::Serialize;

use crate::envelope::{Diagnostic, Severity};
use crate::geom::P2;
use crate::terrain::{SurfacePoint, Survey, Terrain};

/// The default thresholds and the options the user gives: in `base`, since
/// `importar_topografia` carries them (F15-14d).
pub use crate::base::{
    DEFAULT_DENSITY_CELL_M, DEFAULT_SAME_PLACE_M, DEFAULT_SPIKE_M, QualityOptions,
};
/// A triangle with a side longer than [`DEFAULT_MAX_EDGE_M`] has no measured point over that
/// span: a sparse zone. The layer's settings live in `base` with the rest of the look (F15-14c).
pub use crate::base::{DEFAULT_MAX_EDGE_M, DensitySettings};
pub use crate::terrain_terraces::SAME_HEIGHT_M;
/// Locations listed per check; the count says how many there are in all.
pub const LOCATIONS: usize = 10;
/// The density grid never has more cells than this: a larger survey gets larger cells.
const DENSITY_CELLS_MAX: f64 = 1_000_000.0;
const SQUARE_METRES_PER_HECTARE: f64 = 10_000.0;

impl QualityOptions {
    /// `Err` with an `E_ARG_INVALID` message when a threshold is not a positive number.
    pub fn checked(self) -> Result<QualityOptions, RedesError> {
        for (flag, v) in [
            ("--lado-max", self.max_edge_m),
            ("--espiga", self.spike_m),
            ("--tolerancia-planta", self.same_place_m),
            ("--celda-densidad", self.density_cell_m),
        ] {
            if !(v.is_finite() && v > 0.0) {
                return Err(redes_err!(
                    ArgInvalid,
                    "{flag} debe ser un número de metros mayor que 0, no {v}"
                ));
            }
        }
        Ok(self)
    }
}

/// Where a check found something, in the project's CRS.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Location {
    pub e: f64,
    pub n: f64,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub z: Option<f64>,
    /// What the check measured there: the longest side, the jump over the neighbours (negative
    /// below them), the distance in plan, the points per hectare.
    #[serde(rename = "valor")]
    pub value: f64,
    /// The height difference of two points in one place.
    #[serde(rename = "dz_m", skip_serializing_if = "Option::is_none")]
    pub dz_m: Option<f64>,
    /// Survey point numbers involved, when the survey has them.
    #[serde(rename = "puntos", skip_serializing_if = "Vec::is_empty")]
    pub numbers: Vec<String>,
    /// The breakline, for a breakline check.
    #[serde(rename = "linea", skip_serializing_if = "Option::is_none")]
    pub line: Option<String>,
    /// The other point of a near duplicate, to name it.
    #[serde(skip)]
    pub other: Option<[f64; 2]>,
}

/// How many places a check found, and the first [`LOCATIONS`] (the worst first).
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct Finding {
    pub total: usize,
    #[serde(rename = "ubicaciones")]
    pub locations: Vec<Location>,
}

impl Finding {
    fn from_ranked(mut ranked: Vec<(f64, Location)>, total: usize) -> Finding {
        ranked.sort_by(|a, b| b.0.total_cmp(&a.0));
        ranked.truncate(LOCATIONS);
        Finding {
            total,
            locations: ranked.into_iter().map(|(_, l)| l).collect(),
        }
    }
}

/// Points per hectare over a grid of cells whose centre lies on the surface.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct DensitySummary {
    #[serde(rename = "celda_m")]
    pub cell_m: f64,
    #[serde(rename = "celdas")]
    pub cells: usize,
    #[serde(rename = "puntos_por_ha_min")]
    pub min: Option<f64>,
    #[serde(rename = "puntos_por_ha_mediana")]
    pub median: Option<f64>,
    #[serde(rename = "puntos_por_ha_max")]
    pub max: Option<f64>,
    /// The sparsest cells, centre and points per hectare.
    #[serde(rename = "mas_escasas")]
    pub sparsest: Vec<Location>,
    #[serde(rename = "mas_densa")]
    pub densest: Option<Location>,
    /// Cells on the surface with no TIN vertex at all.
    #[serde(rename = "sin_puntos")]
    pub empty: Finding,
}

/// The `calidad` block of the import.
#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct SurveyQuality {
    #[serde(rename = "parametros")]
    pub options: Option<QualityOptions>,
    #[serde(rename = "tolerancia_cota_m")]
    pub same_height_m: f64,
    /// Survey points with the plan and height of another (within a millimetre): they enter once.
    #[serde(rename = "duplicados")]
    pub duplicates: Finding,
    /// TIN vertices closer than the plan tolerance with different heights.
    #[serde(rename = "casi_coincidentes")]
    pub near_duplicates: Finding,
    #[serde(rename = "triangulos_largos")]
    pub long_triangles: Finding,
    #[serde(rename = "espigas")]
    pub spikes: Finding,
    /// Breakline spans where the surface is not (outside the boundary, inside a hole).
    #[serde(rename = "quiebres_fuera")]
    pub breaklines_off_surface: Finding,
    /// Flat triangles: three corners at one height, the false terraces of a TIN made from
    /// contours (F21-08).
    #[serde(rename = "terrazas")]
    pub terraces: Finding,
    #[serde(rename = "densidad")]
    pub density: DensitySummary,
}

/// What the import already knows and the TIN no longer shows: the repeated survey points (the
/// TIN keeps one of each), and that the survey's breaklines were validated, so their spans can be
/// checked against the surface.
#[derive(Clone, Debug, Default)]
pub struct ImportFacts {
    pub duplicates: Vec<Location>,
    pub check_breaklines: bool,
}

/// The checks of a triangulated survey.
pub fn assess(t: &Terrain, opts: &QualityOptions, facts: ImportFacts) -> SurveyQuality {
    let mut q = SurveyQuality {
        options: Some(*opts),
        same_height_m: SAME_HEIGHT_M,
        duplicates: Finding {
            total: facts.duplicates.len(),
            locations: facts.duplicates.into_iter().take(LOCATIONS).collect(),
        },
        near_duplicates: near_duplicates(t, opts.same_place_m),
        long_triangles: long_triangles(t, opts.max_edge_m),
        spikes: spikes(t, opts.spike_m),
        breaklines_off_surface: match &t.survey {
            Some(survey) if facts.check_breaklines => breaklines_off_surface(t, survey),
            _ => Finding::default(),
        },
        terraces: terraces(t),
        density: DensityGrid::build(t, opts.density_cell_m).summary(t),
    };
    if let Some(survey) = &t.survey {
        name_vertices(&mut q, survey);
    }
    q
}

fn plan_distance(a: SurfacePoint, b: SurfacePoint) -> f64 {
    (a.e - b.e).hypot(a.n - b.n)
}

fn near_duplicates(t: &Terrain, tolerance_m: f64) -> Finding {
    let mut pairs: Vec<[u32; 2]> = t
        .tris
        .iter()
        .flat_map(|tri| (0..3).map(move |k| [tri[k], tri[(k + 1) % 3]]))
        .filter(|&[a, b]| {
            let (pa, pb) = (t.points[a as usize], t.points[b as usize]);
            plan_distance(pa, pb) <= tolerance_m && (pa.z - pb.z).abs() > SAME_HEIGHT_M
        })
        .map(|[a, b]| [a.min(b), a.max(b)])
        .collect();
    pairs.sort_unstable();
    pairs.dedup();
    let total = pairs.len();
    let ranked = pairs
        .into_iter()
        .map(|[a, b]| {
            let (pa, pb) = (t.points[a as usize], t.points[b as usize]);
            let dz = pb.z - pa.z;
            let place = Location {
                e: pa.e,
                n: pa.n,
                z: Some(pa.z),
                value: plan_distance(pa, pb),
                dz_m: Some(dz),
                other: Some([pb.e, pb.n]),
                ..Location::default()
            };
            (dz.abs(), place)
        })
        .collect();
    Finding::from_ranked(ranked, total)
}

/// The longest side of each triangle against the threshold, located at the centroid.
fn long_triangles(t: &Terrain, max_edge_m: f64) -> Finding {
    let mut total = 0;
    let mut worst: Vec<(f64, Location)> = Vec::new();
    for tri in &t.tris {
        let longest = longest_side(t, tri);
        if longest <= max_edge_m {
            continue;
        }
        total += 1;
        if worst.len() == LOCATIONS && worst.iter().all(|(v, _)| *v >= longest) {
            continue;
        }
        let [a, b, c] = tri.map(|i| t.points[i as usize]);
        worst.push((
            longest,
            Location {
                e: (a.e + b.e + c.e) / 3.0,
                n: (a.n + b.n + c.n) / 3.0,
                z: Some((a.z + b.z + c.z) / 3.0),
                value: longest,
                ..Location::default()
            },
        ));
        if worst.len() > LOCATIONS {
            worst.sort_by(|x, y| y.0.total_cmp(&x.0));
            worst.truncate(LOCATIONS);
        }
    }
    Finding::from_ranked(worst, total)
}

pub fn longest_side(t: &Terrain, tri: &[u32; 3]) -> f64 {
    let [a, b, c] = tri.map(|i| t.points[i as usize]);
    plan_distance(a, b)
        .max(plan_distance(b, c))
        .max(plan_distance(c, a))
}

/// A vertex above every neighbour (or below every one) by more than the threshold. The jump is
/// to the nearest of them in height: a summit on a slope is not a spike, a lone point a few
/// metres over its whole ring is.
fn spikes(t: &Terrain, spike_m: f64) -> Finding {
    let n = t.points.len();
    let mut lowest = vec![f64::INFINITY; n];
    let mut highest = vec![f64::NEG_INFINITY; n];
    // Every edge is a side of some triangle, so the two other corners of each triangle give
    // every vertex all its neighbours (some twice, which a minimum and a maximum do not mind).
    for tri in &t.tris {
        for k in 0..3 {
            let v = tri[k] as usize;
            for other in [tri[(k + 1) % 3], tri[(k + 2) % 3]] {
                let z = t.points[other as usize].z;
                lowest[v] = lowest[v].min(z);
                highest[v] = highest[v].max(z);
            }
        }
    }
    let mut ranked = Vec::new();
    let mut total = 0;
    for (i, p) in t.points.iter().enumerate() {
        if !lowest[i].is_finite() {
            continue;
        }
        let jump = if p.z - highest[i] > spike_m {
            p.z - highest[i]
        } else if lowest[i] - p.z > spike_m {
            p.z - lowest[i]
        } else {
            continue;
        };
        total += 1;
        ranked.push((
            jump.abs(),
            Location {
                e: p.e,
                n: p.n,
                z: Some(p.z),
                value: jump,
                ..Location::default()
            },
        ));
    }
    Finding::from_ranked(ranked, total)
}

/// Flat triangles, the largest first, located at the centroid with their area in `valor`. A flat
/// triangle is not an error of the survey: it is how the TIN joins three points of one contour,
/// and the reviewer judges whether the ground there is really level.
fn terraces(t: &Terrain) -> Finding {
    let mut total = 0;
    let mut largest: Vec<(f64, Location)> = Vec::new();
    for tri in t
        .tris
        .iter()
        .filter(|tri| crate::terrain_terraces::is_flat(t, tri))
    {
        total += 1;
        let [a, b, c] = tri.map(|i| t.points[i as usize]);
        let area = ((b.e - a.e) * (c.n - a.n) - (c.e - a.e) * (b.n - a.n)).abs() * 0.5;
        largest.push((
            area,
            Location {
                e: (a.e + b.e + c.e) / 3.0,
                n: (a.n + b.n + c.n) / 3.0,
                z: Some(a.z),
                value: area,
                ..Location::default()
            },
        ));
        if largest.len() > 4 * LOCATIONS {
            largest.sort_by(|x, y| y.0.total_cmp(&x.0));
            largest.truncate(LOCATIONS);
        }
    }
    Finding::from_ranked(largest, total)
}

/// Breakline spans sampled at a quarter, a half and three quarters: where one has no height the
/// line runs off the surface, so the surface there ignores it.
fn breaklines_off_surface(t: &Terrain, survey: &Survey) -> Finding {
    let points = &survey.points;
    let at = |i: u32| {
        let q = points.get(i as usize);
        SurfacePoint::new(q.e, q.n, q.z)
    };
    let mut ranked = Vec::new();
    for (k, chain) in survey.breaklines.iter().enumerate() {
        for span in chain.points.windows(2) {
            let [a, b] = [at(span[0]), at(span[1])];
            let off = [0.25, 0.5, 0.75]
                .map(|f| P2::new(a.e + (b.e - a.e) * f, a.n + (b.n - a.n) * f))
                .into_iter()
                .find(|p| t.z_at(*p).is_none());
            if let Some(p) = off {
                ranked.push((
                    plan_distance(a, b),
                    Location {
                        e: p.x,
                        n: p.y,
                        z: None,
                        value: plan_distance(a, b),
                        numbers: span
                            .iter()
                            .map(|&i| points.number(i as usize).to_string())
                            .collect(),
                        line: Some(crate::survey_points::chain_name(
                            "quiebre",
                            k,
                            &chain.description,
                        )),
                        ..Location::default()
                    },
                ));
            }
        }
    }
    let total = ranked.len();
    Finding::from_ranked(ranked, total)
}

/// Gives the spikes and near duplicates the survey numbers of their vertices, by plan position
/// to the millimetre (the TIN keeps the survey's coordinates, not its numbering).
fn name_vertices(q: &mut SurveyQuality, survey: &Survey) {
    let key = |e: f64, n: f64| ((e * 1000.0).round() as i64, (n * 1000.0).round() as i64);
    let places = |l: &Location| {
        let mut p = vec![key(l.e, l.n)];
        p.extend(l.other.map(|[e, n]| key(e, n)));
        p
    };
    let mut wanted: HashMap<(i64, i64), Vec<String>> = HashMap::new();
    for l in q
        .spikes
        .locations
        .iter()
        .chain(&q.near_duplicates.locations)
    {
        for place in places(l) {
            wanted.insert(place, Vec::new());
        }
    }
    if wanted.is_empty() {
        return;
    }
    for p in survey.points.iter().filter(|p| p.class.enters_tin()) {
        if let Some(numbers) = wanted.get_mut(&key(p.e, p.n)) {
            numbers.push(p.number.to_string());
        }
    }
    for l in q
        .spikes
        .locations
        .iter_mut()
        .chain(q.near_duplicates.locations.iter_mut())
    {
        l.numbers = places(l)
            .iter()
            .flat_map(|p| wanted.get(p).cloned().unwrap_or_default())
            .collect();
    }
}

/// TIN vertices per cell of a square grid over the terrain, and which cells have their centre on
/// the surface.
#[derive(Clone, Debug, PartialEq)]
pub struct DensityGrid {
    pub min: [f64; 2],
    pub cell_m: f64,
    pub width: usize,
    pub height: usize,
    counts: Vec<u32>,
    on_surface: Vec<bool>,
}

impl DensityGrid {
    /// The grid with each cell's centre tested against the surface (`z_at`).
    pub fn build(t: &Terrain, cell_m: f64) -> DensityGrid {
        let mut grid = DensityGrid::counted(t, cell_m);
        if !t.is_empty() {
            for c in 0..grid.counts.len() {
                grid.on_surface[c] = t.z_at(grid.centre(c)).is_some();
            }
        }
        grid
    }

    /// The grid without asking `z_at`, whose index takes 1.5 s to build at 5 M points: a cell is on
    /// the surface when it holds a vertex (the view's layer adds the cells it marks).
    fn counted(t: &Terrain, cell_m: f64) -> DensityGrid {
        let mut grid = DensityGrid::layout(t, cell_m);
        grid.counts = vec![0; grid.width * grid.height];
        grid.on_surface = vec![false; grid.width * grid.height];
        if t.is_empty() {
            return grid;
        }
        for p in &t.points {
            if let Some(c) = grid.cell_of(P2::new(p.e, p.n)) {
                grid.counts[c] += 1;
                grid.on_surface[c] = true;
            }
        }
        grid
    }

    /// Where the cells over `t` lie, without storing any: enough to find the cell of a point.
    fn layout(t: &Terrain, cell_m: f64) -> DensityGrid {
        let (w, h) = (t.bbox.width().max(0.0), t.bbox.height().max(0.0));
        let mut cell = cell_m.max(1e-3);
        if (w / cell).ceil() * (h / cell).ceil() > DENSITY_CELLS_MAX {
            cell = ((w * h) / DENSITY_CELLS_MAX).sqrt();
        }
        DensityGrid {
            min: [t.bbox.xmin, t.bbox.ymin],
            cell_m: cell,
            width: ((w / cell).ceil() as usize).max(1),
            height: ((h / cell).ceil() as usize).max(1),
            counts: Vec::new(),
            on_surface: Vec::new(),
        }
    }

    fn cell_of(&self, p: P2) -> Option<usize> {
        let col = ((p.x - self.min[0]) / self.cell_m).floor();
        let row = ((p.y - self.min[1]) / self.cell_m).floor();
        if !(col >= -1.0 && row >= -1.0) {
            return None;
        }
        // The bbox's far edge falls on the next cell: it belongs to the last.
        let (col, row) = (
            (col.max(0.0) as usize).min(self.width - 1),
            (row.max(0.0) as usize).min(self.height - 1),
        );
        let inside = p.x <= self.min[0] + self.width as f64 * self.cell_m + 1e-9
            && p.y <= self.min[1] + self.height as f64 * self.cell_m + 1e-9;
        inside.then_some(row * self.width + col)
    }

    fn centre(&self, c: usize) -> P2 {
        let (col, row) = (c % self.width, c / self.width);
        P2::new(
            self.min[0] + (col as f64 + 0.5) * self.cell_m,
            self.min[1] + (row as f64 + 0.5) * self.cell_m,
        )
    }

    fn per_hectare(&self, count: u32) -> f64 {
        f64::from(count) * SQUARE_METRES_PER_HECTARE / (self.cell_m * self.cell_m)
    }

    /// Points per hectare of the cell holding `p` (project CRS), if its centre is on the surface.
    pub fn points_per_ha(&self, p: P2) -> Option<f64> {
        let c = self.cell_of(p)?;
        self.on_surface[c].then(|| self.per_hectare(self.counts[c]))
    }

    fn summary(&self, t: &Terrain) -> DensitySummary {
        let mut cells: Vec<(f64, usize)> = (0..self.counts.len())
            .filter(|&c| self.on_surface[c])
            .map(|c| (self.per_hectare(self.counts[c]), c))
            .collect();
        cells.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        let at = |(value, c): (f64, usize)| {
            let p = self.centre(c);
            Location {
                e: p.x,
                n: p.y,
                z: t.z_at(p),
                value,
                ..Location::default()
            }
        };
        let empty: Vec<(f64, Location)> = cells
            .iter()
            .filter(|(v, _)| *v == 0.0)
            .map(|&(v, c)| (-(c as f64), at((v, c))))
            .collect();
        let empty_total = empty.len();
        DensitySummary {
            cell_m: self.cell_m,
            cells: cells.len(),
            min: cells.first().map(|c| c.0),
            median: (!cells.is_empty()).then(|| cells[cells.len() / 2].0),
            max: cells.last().map(|c| c.0),
            sparsest: cells.iter().take(LOCATIONS).map(|&c| at(c)).collect(),
            densest: cells.last().map(|&c| at(c)),
            empty: Finding::from_ranked(empty, empty_total),
        }
    }
}

/// Warning codes of the `calidad` block, for `redes esquema`.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[
    (
        "W_TOPO_DUPLICADOS",
        "topografía: puntos que repiten planta y cota de otro (a 1 mm); entran una vez. Coordenadas y números en details",
        0,
    ),
    (
        "W_TOPO_CASI_COINCIDENTES",
        "topografía: vértices del TIN a menos de --tolerancia-planta (5 cm por omisión) con distinta cota (más de 1 mm); cara casi vertical o punto repetido con otra cota",
        0,
    ),
    (
        "W_TOPO_TRIANGULOS_LARGOS",
        "topografía: triángulos con un lado de más de --lado-max (50 m por omisión): zona con pocos puntos, la cota ahí es una interpolación larga",
        0,
    ),
    (
        "W_TOPO_ESPIGAS",
        "topografía: vértices más altos o más bajos que todos sus vecinos por más de --espiga (2 m por omisión): posible error de altura de jalón o de cota",
        0,
    ),
    (
        "W_TOPO_QUIEBRE_FUERA",
        "topografía: tramo de línea de quiebre fuera de la superficie (fuera del contorno o dentro de un hueco); ahí no cuenta",
        0,
    ),
    (
        "W_TOPO_TERRAZAS",
        "topografía: triángulos planos (sus tres vértices con la misma cota, a 1 mm), típicos de tres puntos de una misma curva de nivel: terraza falsa donde el terreno no es llano. --sin-terrazas los voltea donde se puede sin tocar las cotas",
        0,
    ),
    (
        "W_TOPO_ZONAS_SIN_PUNTOS",
        "topografía: celdas de --celda-densidad (100 m por omisión) sobre la superficie sin ningún vértice del TIN",
        0,
    ),
];

impl SurveyQuality {
    /// One warning per check that found something, with the count, the threshold and the first
    /// locations in the message and the whole finding in `details`. Never an error: the survey
    /// imports as it is (D4).
    pub fn warnings(&self) -> Vec<Diagnostic> {
        let opts = self.options.unwrap_or_default();
        let mut out = Vec::new();
        let mut warn =
            |code: &str, f: &Finding, what: String, place: &dyn Fn(&Location) -> String| {
                if f.total == 0 {
                    return;
                }
                let shown: Vec<String> = f.locations.iter().map(place).collect();
                let more = f.total.saturating_sub(f.locations.len());
                let tail = if more > 0 {
                    format!(" y {more} más")
                } else {
                    String::new()
                };
                out.push(
                    Diagnostic::new(
                        code,
                        Severity::Warning,
                        format!("{} {what}: {}{tail}", f.total, shown.join("; ")),
                    )
                    .hint(QUALITY_HINT)
                    .details(serde_json::to_value(f).unwrap_or_default()),
                );
            };
        let at = |l: &Location| format!("({:.3}, {:.3})", l.e, l.n);
        let numbers = |l: &Location| {
            if l.numbers.is_empty() {
                String::new()
            } else {
                format!(" [{}]", l.numbers.join(", "))
            }
        };
        warn(
            "W_TOPO_DUPLICADOS",
            &self.duplicates,
            "punto(s) repiten planta y cota de otro (a 1 mm) y entran una sola vez".into(),
            &|l| format!("{}{}", at(l), numbers(l)),
        );
        warn(
            "W_TOPO_CASI_COINCIDENTES",
            &self.near_duplicates,
            format!(
                "par(es) de vértices a menos de {} m en planta con distinta cota (más de {} m)",
                opts.same_place_m, SAME_HEIGHT_M
            ),
            &|l| {
                format!(
                    "{} a {:.3} m, dz {:+.3} m{}",
                    at(l),
                    l.value,
                    l.dz_m.unwrap_or(0.0),
                    numbers(l)
                )
            },
        );
        warn(
            "W_TOPO_TRIANGULOS_LARGOS",
            &self.long_triangles,
            format!(
                "triángulo(s) con un lado de más de {} m (zonas con pocos puntos)",
                opts.max_edge_m
            ),
            &|l| format!("{} lado {:.1} m", at(l), l.value),
        );
        warn(
            "W_TOPO_ESPIGAS",
            &self.spikes,
            format!(
                "vértice(s) más altos o más bajos que todos sus vecinos por más de {} m",
                opts.spike_m
            ),
            &|l| format!("{} salto {:+.2} m{}", at(l), l.value, numbers(l)),
        );
        warn(
            "W_TOPO_QUIEBRE_FUERA",
            &self.breaklines_off_surface,
            "tramo(s) de línea de quiebre fuera de la superficie (fuera del contorno o dentro de un hueco)"
                .into(),
            &|l| {
                format!(
                    "{} {}{}",
                    at(l),
                    l.line.as_deref().unwrap_or(""),
                    numbers(l)
                )
            },
        );
        warn(
            "W_TOPO_TERRAZAS",
            &self.terraces,
            format!(
                "triángulo(s) planos: sus tres vértices tienen la misma cota (a {SAME_HEIGHT_M} m), terraza falsa si son de una misma curva de nivel"
            ),
            &|l| {
                format!(
                    "{} cota {:.2} área {:.1} m²",
                    at(l),
                    l.z.unwrap_or(0.0),
                    l.value
                )
            },
        );
        warn(
            "W_TOPO_ZONAS_SIN_PUNTOS",
            &self.density.empty,
            format!(
                "celda(s) de {} m sobre la superficie sin ningún punto",
                self.density.cell_m
            ),
            &|l| at(l),
        );
        out
    }
}

const QUALITY_HINT: &str = "Avisos de revisión, no errores: la topografía se importó tal cual y Redes no corrige, rellena ni suaviza nada. Muéstreselos al usuario con sus coordenadas y pregúntele si el levantamiento es así o hay que corregirlo en el origen (skills/redes-ingesta/references/topografia.md §Calidad).";

/// The view's «Densidad» layer (F21-04): the plan cells covered by a TIN triangle with a side
/// longer than the user's threshold, one byte per cell (255 marked, 0 not), in project-local
/// metres like the works window. Built from the full TIN, never from a level of detail: a coarse
/// tile has long triangles where the survey is dense.
#[derive(Clone, Debug, PartialEq)]
pub struct SparseMask {
    pub max_edge_m: f64,
    pub min: [f64; 2],
    pub cell_m: f64,
    pub width: u32,
    pub height: u32,
    pub cells: Vec<u8>,
    pub long_triangles: usize,
    density: DensityGrid,
    terrain_key: (u32, usize, usize),
}

/// The byte of a marked cell.
pub const MARKED: u8 = 255;

impl SparseMask {
    /// The mask of `t` for triangles longer than `max_edge_m`, with no side over `max_side` cells.
    /// `origin` is the project's: the mask is in project-local metres.
    pub fn build(t: &Terrain, origin: P2, max_edge_m: f64, max_side: u32) -> SparseMask {
        let grid = MaskGrid::over(t, origin, max_side);
        let mut mask = SparseMask {
            max_edge_m,
            min: grid.min,
            cell_m: grid.cell_m,
            width: grid.width,
            height: grid.height,
            cells: vec![0; grid.width as usize * grid.height as usize],
            long_triangles: 0,
            density: DensityGrid::counted(t, DEFAULT_DENSITY_CELL_M),
            terrain_key: terrain_key(t),
        };
        for tri in &t.tris {
            if is_long(t, tri, max_edge_m) {
                mask.long_triangles += 1;
                mask.mark_triangle(local_corners(t, tri, origin));
            }
        }
        mask.add_marked_cells_to_the_surface(origin);
        mask
    }

    fn grid(&self) -> MaskGrid {
        MaskGrid {
            min: self.min,
            cell_m: self.cell_m,
            width: self.width,
            height: self.height,
        }
    }

    /// A density cell with no vertex is on the surface when a long triangle covers its centre.
    fn add_marked_cells_to_the_surface(&mut self, origin: P2) {
        for c in 0..self.density.counts.len() {
            let centre = self.density.centre(c);
            if !self.density.on_surface[c]
                && self.is_sparse([centre.x - origin.x, centre.y - origin.y])
            {
                self.density.on_surface[c] = true;
            }
        }
    }

    /// Marks the cells whose centre the triangle holds, and the one under its centroid so a
    /// triangle narrower than a cell still shows.
    fn mark_triangle(&mut self, c: [[f64; 2]; 3]) {
        let grid = self.grid();
        let span = grid.span(c);
        for r in span.rows.clone() {
            for k in span.cols.clone() {
                if grid.holds_centre(&span, k, r) {
                    self.cells[grid.index(k, r)] = MARKED;
                }
            }
        }
        self.cells[grid.index(span.centroid.0, span.centroid.1)] = MARKED;
    }

    /// `p` (project-local) lies in a marked cell.
    pub fn is_sparse(&self, p: [f64; 2]) -> bool {
        let grid = self.grid();
        grid.cell_at(p)
            .is_some_and(|(k, r)| self.cells[grid.index(k, r)] == MARKED)
    }

    /// Points per hectare around `p` (project CRS), on a one-hectare grid; `None` off the surface.
    pub fn points_per_ha(&self, p: P2) -> Option<f64> {
        self.density.points_per_ha(p)
    }

    /// Built for this surface and this threshold.
    pub fn fits(&self, t: &Terrain, max_edge_m: f64) -> bool {
        self.terrain_key == terrain_key(t) && self.max_edge_m == max_edge_m
    }

    pub fn memory_bytes(&self) -> usize {
        self.cells.len() + self.density.counts.len() * 5
    }
}

/// A triangle the «Densidad» layer marks: a side longer than the user's threshold.
fn is_long(t: &Terrain, tri: &[u32; 3], max_edge_m: f64) -> bool {
    longest_side(t, tri) > max_edge_m
}

/// How many triangles of `t` the «Densidad» layer marks with the threshold `max_edge_m`: the
/// number its legend shows ([`SparseMask::long_triangles`]), without building the mask.
pub fn long_triangle_count(t: &Terrain, max_edge_m: f64) -> usize {
    t.tris
        .iter()
        .filter(|tri| is_long(t, tri, max_edge_m))
        .count()
}

fn terrain_key(t: &Terrain) -> (u32, usize, usize) {
    (t.version, t.points.len(), t.tris.len())
}

/// Cells along the longer side of the «Densidad» layer's mask: the most a texture can hold.
pub const SPARSE_MASK_SIDE: u32 = 4096;

/// Where the cells of a [`SparseMask`] lie, project-local: the build and a single-point query
/// mark the same cells by the same arithmetic.
#[derive(Clone, Copy, Debug)]
struct MaskGrid {
    min: [f64; 2],
    cell_m: f64,
    width: u32,
    height: u32,
}

/// The cells a triangle may mark: the range of its bounding box, its corners and the cell under
/// its centroid.
struct TriangleSpan {
    rows: std::ops::RangeInclusive<u32>,
    cols: std::ops::RangeInclusive<u32>,
    corners: [P2; 3],
    centroid: (u32, u32),
}

impl MaskGrid {
    fn over(t: &Terrain, origin: P2, max_side: u32) -> MaskGrid {
        let max_side = f64::from(max_side.max(1));
        let span = t.bbox.width().max(t.bbox.height()).max(1e-3);
        let cell_m = span / max_side;
        let side = |s: f64| ((s / cell_m).ceil() as u32).clamp(1, max_side as u32);
        MaskGrid {
            min: [t.bbox.xmin - origin.x, t.bbox.ymin - origin.y],
            cell_m,
            width: side(t.bbox.width()),
            height: side(t.bbox.height()),
        }
    }

    fn index(&self, k: u32, r: u32) -> usize {
        r as usize * self.width as usize + k as usize
    }

    fn column(&self, x: f64) -> u32 {
        ((x - self.min[0]) / self.cell_m)
            .floor()
            .clamp(0.0, f64::from(self.width) - 1.0) as u32
    }

    fn row(&self, y: f64) -> u32 {
        ((y - self.min[1]) / self.cell_m)
            .floor()
            .clamp(0.0, f64::from(self.height) - 1.0) as u32
    }

    fn centre(&self, k: u32, r: u32) -> P2 {
        P2::new(
            self.min[0] + (f64::from(k) + 0.5) * self.cell_m,
            self.min[1] + (f64::from(r) + 0.5) * self.cell_m,
        )
    }

    /// The cell holding `p` (project-local), `None` off the grid.
    fn cell_at(&self, p: [f64; 2]) -> Option<(u32, u32)> {
        let u = (p[0] - self.min[0]) / self.cell_m;
        let v = (p[1] - self.min[1]) / self.cell_m;
        (u >= 0.0 && v >= 0.0 && u < f64::from(self.width) && v < f64::from(self.height))
            .then_some((u as u32, v as u32))
    }

    fn span(&self, c: [[f64; 2]; 3]) -> TriangleSpan {
        let (x0, x1) = (
            c[0][0].min(c[1][0]).min(c[2][0]),
            c[0][0].max(c[1][0]).max(c[2][0]),
        );
        let (y0, y1) = (
            c[0][1].min(c[1][1]).min(c[2][1]),
            c[0][1].max(c[1][1]).max(c[2][1]),
        );
        let centroid = [
            (c[0][0] + c[1][0] + c[2][0]) / 3.0,
            (c[0][1] + c[1][1] + c[2][1]) / 3.0,
        ];
        TriangleSpan {
            rows: self.row(y0)..=self.row(y1),
            cols: self.column(x0)..=self.column(x1),
            corners: c.map(|p| P2::new(p[0], p[1])),
            centroid: (self.column(centroid[0]), self.row(centroid[1])),
        }
    }

    fn holds_centre(&self, span: &TriangleSpan, k: u32, r: u32) -> bool {
        let [a, b, d] = span.corners;
        crate::terrain::barycentric(self.centre(k, r), a, b, d)
            .is_some_and(|(u, v, w)| u >= 0.0 && v >= 0.0 && w >= 0.0)
    }

    /// Whether [`SparseMask::mark_triangle`] marks cell `(k, r)` for this triangle.
    fn marks(&self, c: [[f64; 2]; 3], k: u32, r: u32) -> bool {
        let span = self.span(c);
        span.centroid == (k, r)
            || (span.rows.contains(&r) && span.cols.contains(&k) && self.holds_centre(&span, k, r))
    }

    /// The cell `(k, r)` in the project CRS, grown by a cell on each side and to infinity at the
    /// grid's edge (a centroid beyond it is clamped into the edge cell).
    fn search_box(&self, k: u32, r: u32, origin: P2) -> (P2, P2) {
        let lo = |i: u32, min: f64| {
            if i == 0 {
                f64::NEG_INFINITY
            } else {
                min + (f64::from(i) - 1.0) * self.cell_m
            }
        };
        let hi = |i: u32, last: u32, min: f64| {
            if i == last {
                f64::INFINITY
            } else {
                min + (f64::from(i) + 2.0) * self.cell_m
            }
        };
        (
            P2::new(lo(k, self.min[0]) + origin.x, lo(r, self.min[1]) + origin.y),
            P2::new(
                hi(k, self.width - 1, self.min[0]) + origin.x,
                hi(r, self.height - 1, self.min[1]) + origin.y,
            ),
        )
    }
}

fn local_corners(t: &Terrain, tri: &[u32; 3], origin: P2) -> [[f64; 2]; 3] {
    tri.map(|i| {
        let p = t.points[i as usize];
        [p.e - origin.x, p.n - origin.y]
    })
}

/// The survey's density at `at` (project CRS), points per hectare, exactly as the «Densidad»
/// layer's mask of `max_edge_m` built with [`SPARSE_MASK_SIDE`] gives it, without building it:
/// one pass over the points and only the triangles near the spot. `None` off the surface.
pub fn survey_density_at(t: &Terrain, origin: P2, max_edge_m: f64, at: P2) -> Option<f64> {
    density_probe(t, origin, max_edge_m, SPARSE_MASK_SIDE, at).0
}

/// The density at `at` and how many triangles it looked at.
fn density_probe(
    t: &Terrain,
    origin: P2,
    max_edge_m: f64,
    max_side: u32,
    at: P2,
) -> (Option<f64>, usize) {
    if t.is_empty() {
        return (None, 0);
    }
    let density = DensityGrid::layout(t, DEFAULT_DENSITY_CELL_M);
    let Some(cell) = density.cell_of(at) else {
        return (None, 0);
    };
    let count = t
        .points
        .iter()
        .filter(|p| density.cell_of(P2::new(p.e, p.n)) == Some(cell))
        .count();
    if count > 0 {
        return (Some(density.per_hectare(count as u32)), 0);
    }
    let centre = density.centre(cell);
    let grid = MaskGrid::over(t, origin, max_side);
    let Some((k, r)) = grid.cell_at([centre.x - origin.x, centre.y - origin.y]) else {
        return (None, 0);
    };
    let (lo, hi) = grid.search_box(k, r, origin);
    let near = t.triangles_near(lo, hi);
    let marked = near.iter().any(|&i| {
        let tri = &t.tris[i as usize];
        longest_side(t, tri) > max_edge_m && grid.marks(local_corners(t, tri, origin), k, r)
    });
    (marked.then(|| density.per_hectare(0)), near.len())
}

/// The thresholds the layer's stepper goes through, metres.
pub const MAX_EDGE_STEPS_M: [f64; 12] = [
    5.0, 10.0, 15.0, 20.0, 25.0, 30.0, 40.0, 50.0, 75.0, 100.0, 150.0, 200.0,
];

/// The colour that marks sparse zones (linear, like every colour of the app): a magenta no ramp,
/// network or selection colour uses.
pub const SPARSE_COLOUR: [f32; 3] = [0.80, 0.16, 0.62];
/// How much of it covers the ground: the relief still reads under it.
pub const SPARSE_OPACITY: f32 = 0.55;

/// The painter's colour of a ground triangle in a sparse zone.
pub fn tint_sparse(colour: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|k| colour[k] + (SPARSE_COLOUR[k] - colour[k]) * SPARSE_OPACITY)
}

/// Paridad CLI–app (ticket 02): the density at a spot against the mask.
#[cfg(test)]
#[path = "terrain_quality/point_density/tests.rs"]
mod point_density_tests;
#[cfg(test)]
mod tests;
