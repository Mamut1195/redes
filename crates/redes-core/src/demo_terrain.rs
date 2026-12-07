//! Large synthetic site for the terrain bench (F21-00): a hilly survey of 1 M to 20 M points with a
//! gully, a road cut, sharp peaks and uneven density, and the F14 comb network laid on it.
//!
//! Nothing here is random at run time: every point comes from a hash of `(seed, cell)`, so the same
//! size and seed give the same bytes on any machine. It only feeds benches; no product command
//! writes it (the files go to `out/f21-00/`).

use std::io::{self, Write};

use crate::geom::P2;
use crate::terrain::{ClipRing, PointClass, SurfacePoint, TinInput};

/// South-west corner and size of the site, in metres (EPSG:32717). The comb network of
/// `tests/comun` (rows 40 m apart, manholes every 30 m from E 758 000, N 9 797 000) sits inside.
pub const SITE_E0: f64 = 757_950.0;
pub const SITE_N0: f64 = 9_796_950.0;
pub const SITE_WIDTH: f64 = 6_070.0;
pub const SITE_HEIGHT: f64 = 4_100.0;
pub const SITE_CRS: &str = "EPSG:32717";

/// Seed of the bench terrains.
pub const BENCH_SEED: u64 = 21;

const BREAKLINE_STEP_M: f64 = 4.0;
const BOUNDARY_STEP_M: f64 = 25.0;
/// Breaklines stop this far from the boundary so no constraint ends on a boundary edge.
const BREAKLINE_MARGIN_M: f64 = 2.0;

const GULLY_DEPTH_M: f64 = 9.0;
const GULLY_HALF_WIDTH_M: f64 = 45.0;
const ROAD_HALF_WIDTH_M: f64 = 5.0;
/// Horizontal run of the cut slope, from the road edge to the top of the cut.
const CUT_RUN_M: f64 = 6.0;
const ROAD_CUT_DEPTH_M: f64 = 3.5;

/// Sharp peaks: plan position from the south-west corner, height and base radius (cones).
const PEAKS: [(f64, f64, f64, f64); 5] = [
    (800.0, 2000.0, 35.0, 70.0),
    (2500.0, 3700.0, 28.0, 50.0),
    (4100.0, 1800.0, 40.0, 90.0),
    (5400.0, 3000.0, 30.0, 60.0),
    (1700.0, 1500.0, 22.0, 40.0),
];

/// Patches surveyed with one point every four cells: (x0, y0, x1, y1) from the south-west corner.
const SPARSE_PATCHES: [(f64, f64, f64, f64); 2] = [
    (3900.0, 2000.0, 5300.0, 2700.0),
    (200.0, 3600.0, 1200.0, 4000.0),
];

fn gully_axis(x: f64) -> f64 {
    3200.0 + 140.0 * (x / 700.0).sin()
}

fn road_axis(x: f64) -> f64 {
    900.0 + 90.0 * (x / 900.0 + 1.3).sin()
}

/// Rolling hills with a regional slope and a little roughness, before the gully, road and peaks.
fn hills(x: f64, y: f64) -> f64 {
    2480.0
        + 18.0 * (x / 430.0 + 0.7).sin() * (y / 610.0).cos()
        + 11.0 * ((x + 2.0 * y) / 950.0).sin()
        + 26.0 * x / SITE_WIDTH
        + 0.6 * (x / 23.0).sin() * (y / 31.0).sin()
}

fn natural(x: f64, y: f64) -> f64 {
    let mut z = hills(x, y);
    for (px, py, h, r) in PEAKS {
        let d = (x - px).hypot(y - py);
        z += h * (1.0 - d / r).max(0.0);
    }
    let across_gully = (y - gully_axis(x)).abs();
    if across_gully < GULLY_HALF_WIDTH_M {
        z -= GULLY_DEPTH_M * (1.0 - across_gully / GULLY_HALF_WIDTH_M);
    }
    z
}

/// Ground height at a site position (metres from the south-west corner): the natural ground with
/// a flat road cut into it, the cut slopes blending into the natural ground.
fn ground(x: f64, y: f64) -> f64 {
    let nat = natural(x, y);
    let across_road = (y - road_axis(x)).abs();
    if across_road >= ROAD_HALF_WIDTH_M + CUT_RUN_M {
        return nat;
    }
    let road = natural(x, road_axis(x)) - ROAD_CUT_DEPTH_M;
    if across_road <= ROAD_HALF_WIDTH_M {
        return road;
    }
    let t = (across_road - ROAD_HALF_WIDTH_M) / CUT_RUN_M;
    road + (nat - road) * t
}

/// Ground height at a projected position (E, N), in metres.
pub fn ground_height(e: f64, n: f64) -> f64 {
    ground(e - SITE_E0, n - SITE_N0)
}

/// Survey points per cell: 4 near the road, the gully and the peaks, 1 elsewhere, and one every
/// four cells in the sparse patches (the share is the long-run average).
fn points_per_cell(x: f64, y: f64) -> f64 {
    let near_road = (y - road_axis(x)).abs() < 60.0;
    let near_gully = (y - gully_axis(x)).abs() < 90.0;
    let near_peak = PEAKS
        .iter()
        .any(|(px, py, _, r)| (x - px).hypot(y - py) < r + 50.0);
    if near_road || near_gully || near_peak {
        return 4.0;
    }
    let sparse = SPARSE_PATCHES
        .iter()
        .any(|(x0, y0, x1, y1)| x >= *x0 && x < *x1 && y >= *y0 && y < *y1);
    if sparse { 0.25 } else { 1.0 }
}

fn mix(mut z: u64) -> u64 {
    z = z.wrapping_add(0x9E37_79B9_7F4A_7C15);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

/// A number in [0, 1) from the seed and a position key.
pub(crate) fn unit(seed: u64, a: u64, b: u64, k: u64) -> f64 {
    let h = mix(seed ^ mix(a ^ mix(b ^ mix(k))));
    (h >> 11) as f64 / (1u64 << 53) as f64
}

fn round_mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// What a generated point stands for: it becomes the survey class and description.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointKind {
    Ground,
    Peak,
    Breakline(&'static str),
    Boundary,
}

impl PointKind {
    pub fn class(self) -> PointClass {
        match self {
            PointKind::Ground | PointKind::Peak => PointClass::Ground,
            PointKind::Breakline(_) => PointClass::Breakline,
            PointKind::Boundary => PointClass::Boundary,
        }
    }
    pub fn description(self) -> &'static str {
        match self {
            PointKind::Ground => "TN",
            PointKind::Peak => "cima",
            PointKind::Breakline(d) => d,
            PointKind::Boundary => "contorno",
        }
    }
}

/// A generated survey: points (rounded to the millimetre, as written), what each one is,
/// breaklines and the boundary ring as indices into `points`.
#[derive(Clone, Debug, Default)]
pub struct BenchSurvey {
    pub points: Vec<SurfacePoint>,
    pub kinds: Vec<PointKind>,
    pub breaklines: Vec<(&'static str, Vec<u32>)>,
    pub boundary: Vec<u32>,
}

impl BenchSurvey {
    fn push(&mut self, x: f64, y: f64, kind: PointKind) -> u32 {
        let (e, n) = (round_mm(SITE_E0 + x), round_mm(SITE_N0 + y));
        let z = round_mm(ground_height(e, n));
        self.points.push(SurfacePoint::new(e, n, z));
        self.kinds.push(kind);
        (self.points.len() - 1) as u32
    }

    /// The triangulation input the import builds from this survey, without the JSON round trip.
    pub fn tin_input(&self) -> TinInput {
        let mut constraints = Vec::new();
        for (_, chain) in &self.breaklines {
            constraints.extend(chain.windows(2).map(|w| [w[0], w[1]]));
        }
        let ring = &self.boundary;
        constraints.extend((0..ring.len()).map(|k| [ring[k], ring[(k + 1) % ring.len()]]));
        let boundary = ClipRing {
            vertices: ring
                .iter()
                .map(|&i| {
                    let q = self.points[i as usize];
                    P2::new(q.e, q.n)
                })
                .collect(),
            on_tin: true,
        };
        TinInput {
            points: self.points.clone(),
            constraints,
            boundary: Some(boundary),
            holes: Vec::new(),
        }
    }

    /// Writes the survey as `redes.topografia/1`, streamed: a 20 M point file never sits in memory.
    pub fn write_json(&self, out: &mut impl Write) -> io::Result<()> {
        write!(
            out,
            r#"{{"schema":"redes.topografia/1","nombre":"banco-{}","crs":"{SITE_CRS}","datum_vertical":"egm2008","fuente":"banco F21-00 (terreno sintético)","puntos":["#,
            self.points.len()
        )?;
        for (i, (q, kind)) in self.points.iter().zip(&self.kinds).enumerate() {
            if i > 0 {
                out.write_all(b",")?;
            }
            write!(
                out,
                r#"{{"numero":"{}","e":{:.3},"n":{:.3},"z":{:.3},"descripcion":"{}","clase":"{}"}}"#,
                i + 1,
                q.e,
                q.n,
                q.z,
                kind.description(),
                kind.class().key()
            )?;
        }
        out.write_all(br#"],"quiebres":["#)?;
        for (k, (description, chain)) in self.breaklines.iter().enumerate() {
            if k > 0 {
                out.write_all(b",")?;
            }
            write!(out, r#"{{"descripcion":"{description}","puntos":["#)?;
            write_numbers(out, chain)?;
            out.write_all(b"]}")?;
        }
        out.write_all(br#"],"contorno":["#)?;
        write_numbers(out, &self.boundary)?;
        out.write_all(b"]}")
    }
}

fn write_numbers(out: &mut impl Write, indices: &[u32]) -> io::Result<()> {
    for (k, i) in indices.iter().enumerate() {
        if k > 0 {
            out.write_all(b",")?;
        }
        write!(out, r#""{}""#, i + 1)?;
    }
    Ok(())
}

/// Average points per cell over the site, sampled on a coarse grid: it sizes the cell so the
/// survey lands near the requested count.
fn average_points_per_cell() -> f64 {
    let (nx, ny) = (300, 200);
    let mut sum = 0.0;
    for j in 0..ny {
        for i in 0..nx {
            let x = (i as f64 + 0.5) * SITE_WIDTH / nx as f64;
            let y = (j as f64 + 0.5) * SITE_HEIGHT / ny as f64;
            sum += points_per_cell(x, y);
        }
    }
    sum / (nx * ny) as f64
}

/// A survey of about `target` points (within ~1 %): boundary ring, seven breaklines (gully axis and
/// rims, road edges and tops of cut), the peak summits and jittered ground points with uneven
/// density.
pub fn bench_survey(target: usize, seed: u64) -> BenchSurvey {
    let mut s = BenchSurvey::default();
    add_boundary(&mut s);
    add_breaklines(&mut s);
    for (px, py, _, _) in PEAKS {
        s.push(px, py, PointKind::Peak);
    }
    let ground_target = target.saturating_sub(s.points.len()).max(1) as f64;
    let cell = (SITE_WIDTH * SITE_HEIGHT * average_points_per_cell() / ground_target).sqrt();
    add_ground_points(&mut s, cell, seed);
    s
}

fn add_boundary(s: &mut BenchSurvey) {
    let along = |len: f64| (len / BOUNDARY_STEP_M).round() as usize;
    let (nw, nh) = (along(SITE_WIDTH), along(SITE_HEIGHT));
    let mut ring = Vec::new();
    for k in 0..nw {
        ring.push(s.push(k as f64 * SITE_WIDTH / nw as f64, 0.0, PointKind::Boundary));
    }
    for k in 0..nh {
        let y = k as f64 * SITE_HEIGHT / nh as f64;
        ring.push(s.push(SITE_WIDTH, y, PointKind::Boundary));
    }
    for k in 0..nw {
        let x = SITE_WIDTH - k as f64 * SITE_WIDTH / nw as f64;
        ring.push(s.push(x, SITE_HEIGHT, PointKind::Boundary));
    }
    for k in 0..nh {
        let y = SITE_HEIGHT - k as f64 * SITE_HEIGHT / nh as f64;
        ring.push(s.push(0.0, y, PointKind::Boundary));
    }
    s.boundary = ring;
}

fn add_breaklines(s: &mut BenchSurvey) {
    let lines: [(&'static str, fn(f64) -> f64, f64); 7] = [
        ("quebrada eje", gully_axis, 0.0),
        ("quebrada borde norte", gully_axis, GULLY_HALF_WIDTH_M),
        ("quebrada borde sur", gully_axis, -GULLY_HALF_WIDTH_M),
        ("via pie norte", road_axis, ROAD_HALF_WIDTH_M),
        ("via pie sur", road_axis, -ROAD_HALF_WIDTH_M),
        ("via corona norte", road_axis, ROAD_HALF_WIDTH_M + CUT_RUN_M),
        (
            "via corona sur",
            road_axis,
            -(ROAD_HALF_WIDTH_M + CUT_RUN_M),
        ),
    ];
    let span = SITE_WIDTH - 2.0 * BREAKLINE_MARGIN_M;
    let steps = (span / BREAKLINE_STEP_M).round() as usize;
    for (description, axis, offset) in lines {
        let kind = PointKind::Breakline(description);
        let chain = (0..=steps)
            .map(|k| {
                let x = BREAKLINE_MARGIN_M + k as f64 * span / steps as f64;
                s.push(x, axis(x) + offset, kind)
            })
            .collect();
        s.breaklines.push((description, chain));
    }
}

/// Jittered grid: each cell (or each quarter of a dense cell) gets one point at a hashed spot
/// kept 5 % off its edges, so no two points share a millimetre.
fn add_ground_points(s: &mut BenchSurvey, cell: f64, seed: u64) {
    let nx = (SITE_WIDTH / cell).floor() as u64;
    let ny = (SITE_HEIGHT / cell).floor() as u64;
    let near_constraint = |x: f64, y: f64| {
        let to_gully = (y - gully_axis(x)).abs();
        let to_road = (y - road_axis(x)).abs();
        [0.0, GULLY_HALF_WIDTH_M]
            .iter()
            .any(|o| (to_gully - o).abs() < 0.05)
            || [ROAD_HALF_WIDTH_M, ROAD_HALF_WIDTH_M + CUT_RUN_M]
                .iter()
                .any(|o| (to_road - o).abs() < 0.05)
    };
    for j in 0..ny {
        for i in 0..nx {
            let (cx, cy) = ((i as f64 + 0.5) * cell, (j as f64 + 0.5) * cell);
            let per_cell = points_per_cell(cx, cy);
            let side: u64 = if per_cell >= 4.0 { 2 } else { 1 };
            if per_cell < 1.0 && (i % 2 != 0 || j % 2 != 0) {
                continue;
            }
            let sub = cell / side as f64;
            for k in 0..side * side {
                let (si, sj) = (k % side, k / side);
                let x = i as f64 * cell + (si as f64 + 0.05 + 0.9 * unit(seed, i, j, 2 * k)) * sub;
                let y =
                    j as f64 * cell + (sj as f64 + 0.05 + 0.9 * unit(seed, i, j, 2 * k + 1)) * sub;
                // Keep ground shots off the breaklines: a point on a constraint edge is the
                // breakline's to give.
                if near_constraint(x, y) {
                    continue;
                }
                s.push(x, y, PointKind::Ground);
            }
        }
    }
}

/// The shape of a generated elevation grid.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GridShape {
    pub rows: usize,
    pub cols: usize,
    pub cell_m: f64,
    pub nodata_nodes: usize,
}

/// A pond with no elevation (nodata) in the grid: centre and radii from the south-west corner.
const POND: (f64, f64, f64, f64) = (3000.0, 2300.0, 120.0, 80.0);
pub const GRID_NODATA: f64 = -9999.0;

fn in_pond(x: f64, y: f64) -> bool {
    let (cx, cy, rx, ry) = POND;
    ((x - cx) / rx).powi(2) + ((y - cy) / ry).powi(2) < 1.0
}

/// The site as a `redes.topografia/1` with only an elevation grid (`malla`) of about `nodes`
/// nodes at the centimetre, a pond of nodata in it (F21-06d), streamed.
pub fn write_grid_json(out: &mut impl Write, nodes: usize) -> io::Result<GridShape> {
    let cell = ((SITE_WIDTH * SITE_HEIGHT) / nodes.max(1) as f64).sqrt();
    let cell_m = (cell * 100.0).round() / 100.0;
    let cols = (SITE_WIDTH / cell_m).floor() as usize + 1;
    let rows = (SITE_HEIGHT / cell_m).floor() as usize + 1;
    let (west, north) = (SITE_E0, SITE_N0 + (rows - 1) as f64 * cell_m);
    write!(
        out,
        r#"{{"schema":"redes.topografia/1","nombre":"malla-{rows}x{cols}","crs":"{SITE_CRS}","datum_vertical":"egm2008","fuente":"banco F21-06d (malla sintética)","malla":{{"e_centro_noroeste":{west:.2},"n_centro_noroeste":{north:.2},"celda_m":{cell_m},"filas":{rows},"columnas":{cols},"sin_dato":{GRID_NODATA},"fuente":"malla sintética del sitio del banco","valores":["#
    )?;
    let mut nodata_nodes = 0;
    for r in 0..rows {
        let y = north - SITE_N0 - r as f64 * cell_m;
        for c in 0..cols {
            if r + c > 0 {
                out.write_all(b",")?;
            }
            let x = c as f64 * cell_m;
            if in_pond(x, y) {
                nodata_nodes += 1;
                write!(out, "{GRID_NODATA}")?;
            } else {
                write!(out, "{:.2}", ground(x, y))?;
            }
        }
    }
    out.write_all(b"]}}")?;
    Ok(GridShape {
        rows,
        cols,
        cell_m,
        nodata_nodes,
    })
}

/// `count` plan positions spread over the site (deterministic), for `z_at` timing.
pub fn query_points(count: usize, seed: u64) -> Vec<P2> {
    (0..count as u64)
        .map(|k| {
            P2::new(
                SITE_E0 + 1.0 + unit(seed, k, 7, 0) * (SITE_WIDTH - 2.0),
                SITE_N0 + 1.0 + unit(seed, k, 7, 1) * (SITE_HEIGHT - 2.0),
            )
        })
        .collect()
}

/// `redes.plan/1` of the F14 comb network (`tests/comun`: rows of 200 manholes 30 m apart, rows
/// 40 m apart, same codes), with each rim on this terrain and the invert 2 m below it.
pub fn bench_network_plan(links: usize) -> String {
    let per_row = 200usize;
    let rows = links.div_ceil(per_row - 1).max(1);
    let mut objects = Vec::with_capacity(rows * per_row * 2);
    let invert = |f: usize, c: usize| {
        let (e, n) = manhole_position(f, c);
        round_mm(ground_height(e, n) - 2.0)
    };
    for f in 0..rows {
        for c in 0..per_row {
            let (e, n) = manhole_position(f, c);
            let rim = round_mm(ground_height(e, n));
            objects.push(format!(
                r#"{{"tipo":"nodo","codigo":"PZ-{f}-{c}","familia":"saneamiento.pozo","subtipo":"inspeccion","e":{e},"n":{n},"cota":{},"cota_terreno":{rim}}}"#,
                invert(f, c)
            ));
        }
        for c in 0..per_row - 1 {
            objects.push(format!(
                r#"{{"tipo":"arco","codigo":"CL-{f}-{c}","familia":"saneamiento.tuberia","subtipo":"colector_sanitario","desde":"PZ-{f}-{c}","hasta":"PZ-{f}-{}","diametro_mm":200,"cota_solera_inicio":{},"cota_solera_fin":{}}}"#,
                c + 1,
                invert(f, c),
                invert(f, c + 1)
            ));
        }
    }
    format!(
        r#"{{"schema":"redes.plan/1","proyecto":{{"nombre":"Banco terreno","crs":"{SITE_CRS}"}},"objetos":[{}]}}"#,
        objects.join(",")
    )
}

fn manhole_position(row: usize, column: usize) -> (f64, f64) {
    (
        758_000.0 + column as f64 * 30.0,
        9_797_000.0 + row as f64 * 40.0,
    )
}

/// Codes of the links of one full row of the comb: a 199-link sewer line for profile timing.
pub fn row_link_codes(row: usize) -> Vec<String> {
    (0..199).map(|c| format!("CL-{row}-{c}")).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_same_seed_gives_the_same_survey() {
        let a = bench_survey(20_000, BENCH_SEED);
        let b = bench_survey(20_000, BENCH_SEED);
        assert_eq!(a.points, b.points);
        let c = bench_survey(20_000, BENCH_SEED + 1);
        assert_ne!(a.points, c.points, "another seed moves the ground shots");
    }

    #[test]
    fn the_survey_lands_near_the_requested_size() {
        let s = bench_survey(200_000, BENCH_SEED);
        let n = s.points.len() as f64;
        assert!((n / 200_000.0 - 1.0).abs() < 0.05, "{n} points");
    }

    /// The bench terrain must triangulate as the import would: breaklines and boundary as
    /// constraints, and the gully axis stays the thalweg (lower than its rims).
    #[test]
    fn the_survey_triangulates_with_its_breaklines() {
        let s = bench_survey(30_000, BENCH_SEED);
        let t = crate::terrain::Terrain::triangulate(
            "banco",
            crate::terrain::VerticalDatum::Egm2008,
            s.tin_input(),
        )
        .expect("breaklines do not cross");
        assert!(t.tris.len() > s.points.len());
        let x = 1000.0;
        let thalweg = P2::new(SITE_E0 + x, SITE_N0 + gully_axis(x));
        let rim = P2::new(SITE_E0 + x, SITE_N0 + gully_axis(x) + GULLY_HALF_WIDTH_M);
        let (zt, zr) = (t.z_at(thalweg).unwrap(), t.z_at(rim).unwrap());
        assert!(zt < zr - 5.0, "thalweg {zt} vs rim {zr}");
    }

    #[test]
    fn the_json_is_a_valid_survey() {
        let s = bench_survey(5_000, BENCH_SEED);
        let mut bytes = Vec::new();
        s.write_json(&mut bytes).unwrap();
        let dir = std::env::temp_dir().join(format!("redes-banco-terreno-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("terreno.json");
        std::fs::write(&path, &bytes).unwrap();
        let mut p = crate::model::Project::new("banco", SITE_CRS);
        let report = crate::survey::import_survey(&mut p, &crate::sources::FuentesDisco, &path)
            .expect("imports");
        assert_eq!(report.puntos, s.points.len());
        assert_eq!(report.quiebres, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
