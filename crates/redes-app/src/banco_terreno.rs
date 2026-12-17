//! Large-terrain bench (F21-00): measures before anything is optimised.
//!
//! `redes-app --banco-terreno todo [--tamanos 1,5,20] [--salida out\f21-00]` runs every stage of
//! every size in its own child process (`--banco-terreno <stage>`), each under a wall-clock and a
//! memory cap, so a size that does not finish is recorded as «no termina» instead of hanging the
//! machine. Each child prints one `BANCO {json}` line; the parent gathers them in
//! `<salida>/resultados.json` and prints the table of docs/21 §4.14.
//!
//! The 3D stage times the app's own depth pass (`Compositor3d::draw_scene`) on an offscreen target,
//! and the painter stage the app's own scene build, both with a scripted orbit.
//! `--obras-visibles todas` draws the 3D stage with the works window of every work (F21-09);
//! `--curvas <m>` draws it with contour lines at that interval (F21-02), and `--densidad <m>`
//! with the «Densidad» layer at that threshold (F21-04); `--suavizado` draws it with «Vista
//! suavizada» on (F21-05), and `--proyecto <archivo.redes>` measures another project's GPU stage.

use std::collections::BTreeMap;
use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::{Arc, PoisonError};
use std::time::{Duration, Instant};

use redes_core::api::demos::{BENCH_SEED, SITE_CRS};
use redes_core::api::escena::{Camera, Layers, Opciones, WorksMask, WorksVisible};
use redes_core::api::terreno::{
    Survey, SurveyChain, SurveyPoint, SurveyPoints, Terrain, VerticalDatum,
};
use redes_core::api::{self, Project};
use serde_json::{Value, json};

const NETWORK_LINKS: usize = 20_000;
const Z_QUERIES: usize = 100_000;
const PROFILE_ROW: usize = 50;
const PROFILE_STEP_M: f64 = 1.0;
const TARGET_SIZE: (u32, u32) = (1280, 800);
/// The canvas of the app window at 1280 × 800 (`State::new`).
const APP_VIEWPORT: [f32; 2] = [742.0, 714.0];
const DEFAULT_FRAMES: usize = 120;
const DEFAULT_TIME_CAP_S: u64 = 120;
const DEFAULT_MEMORY_CAP_GB: f64 = 6.0;

/// Runs the bench if the command line asks for it; returns the exit code.
pub fn run_if_requested() -> Option<i32> {
    let args: Vec<String> = std::env::args().collect();
    let at = args.iter().position(|a| a == "--banco-terreno")?;
    let stage = args.get(at + 1).cloned().unwrap_or_default();
    let options = Options::parse(&args);
    let result = match stage.as_str() {
        "todo" => return Some(orchestrate(&options)),
        "generar" => generate(&options),
        "tin" => triangulate(&options),
        "importar" => import(&options),
        "armar" => assemble(&options),
        "armar-segunda" => assemble_second_surface(&options),
        "abrir" => open_painter(&options),
        "gpu" => open_gpu(&options),
        "orto-generar" => generate_photo(&options),
        "orto-importar" => import_photo(&options),
        "adaptadores" => list_adapters(),
        other => Err(format!(
            "etapa desconocida «{other}»: todo, generar, tin, importar, armar, armar-segunda, abrir, gpu, orto-generar, orto-importar o adaptadores"
        )),
    };
    match result {
        Ok(mut report) => {
            report["ram_pico_mb"] = json!(memory::peak_mb());
            println!("BANCO {report}");
            Some(0)
        }
        Err(e) => {
            eprintln!("banco-terreno {stage}: {e}");
            Some(1)
        }
    }
}

struct Options {
    points: usize,
    sizes_m: Vec<f64>,
    out: PathBuf,
    frames: usize,
    adapter: Option<String>,
    also_adapter: Option<String>,
    time_cap: Duration,
    memory_cap_mb: f64,
    /// `--obras-visibles todas`: the GPU stage draws with the works window of every work (F21-09).
    works: WorksVisible,
    /// `--curvas <m>`: the GPU stage draws contour lines at that interval (F21-02).
    contours_m: Option<f64>,
    /// `--densidad <m>`: the GPU stage draws the «Densidad» layer at that threshold (F21-04).
    density_m: Option<f64>,
    /// `--ortofoto-px <lado>`: the synthetic orthophoto of `orto-generar`, this many pixels on its
    /// longer side (F21-03).
    photo_px: u32,
    /// `--sin-ortofoto`: the GPU stage draws the project's orthophoto off, for the comparison.
    without_photo: bool,
    /// `--segunda-superficie`: the project with a second surface of as many points, shown
    /// translucent beside the reference (F21-07).
    second_surface: bool,
    /// `--suavizado`: the GPU stage draws with «Vista suavizada» on (F21-05).
    smoothing: bool,
    /// `--proyecto <archivo.redes>`: the GPU stage opens this project instead of the bench's (a
    /// sparse survey, F21-05).
    project: Option<PathBuf>,
    /// `--cerca <k>`: the GPU stage orbits `k` times closer than the whole-site view, so the
    /// near tiles are leaves (F21-05).
    closer: f64,
    /// `--entrada las|malla`: the terrain comes as a LAS cloud of `--puntos` ground returns (plus
    /// roofs, noise and withheld returns) or as a grid alone of `--puntos` nodes (F21-06d).
    input: TerrainInput,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum TerrainInput {
    Survey,
    Las,
    Grid,
}

impl Options {
    fn parse(args: &[String]) -> Options {
        let value = |flag: &str| {
            args.iter()
                .position(|a| a == flag)
                .and_then(|i| args.get(i + 1))
                .cloned()
        };
        Options {
            points: value("--puntos")
                .and_then(|v| v.parse().ok())
                .unwrap_or(1_000_000),
            sizes_m: value("--tamanos")
                .unwrap_or_else(|| "1,5,20".into())
                .split(',')
                .filter_map(|v| v.trim().parse().ok())
                .collect(),
            out: value("--salida")
                .map(PathBuf::from)
                .unwrap_or_else(|| PathBuf::from("out").join("f21-00")),
            frames: value("--frames")
                .and_then(|v| v.parse().ok())
                .unwrap_or(DEFAULT_FRAMES),
            adapter: value("--adaptador"),
            also_adapter: value("--tambien"),
            time_cap: Duration::from_secs(
                value("--limite-s")
                    .and_then(|v| v.parse().ok())
                    .unwrap_or(DEFAULT_TIME_CAP_S),
            ),
            memory_cap_mb: value("--limite-ram-gb")
                .and_then(|v| v.parse::<f64>().ok())
                .unwrap_or(DEFAULT_MEMORY_CAP_GB)
                * 1024.0,
            works: value("--obras-visibles")
                .and_then(|v| WorksVisible::from_name(&v))
                .unwrap_or_default(),
            contours_m: value("--curvas").and_then(|v| v.parse().ok()),
            density_m: value("--densidad").and_then(|v| v.parse().ok()),
            photo_px: value("--ortofoto-px")
                .and_then(|v| v.parse().ok())
                .unwrap_or(16_384),
            without_photo: args.iter().any(|a| a == "--sin-ortofoto"),
            second_surface: args.iter().any(|a| a == "--segunda-superficie"),
            smoothing: args.iter().any(|a| a == "--suavizado"),
            project: value("--proyecto").map(PathBuf::from),
            closer: value("--cerca")
                .and_then(|v| v.parse::<f64>().ok())
                .filter(|k| *k >= 1.0)
                .unwrap_or(1.0),
            input: match value("--entrada").as_deref() {
                Some("las") => TerrainInput::Las,
                Some("malla") => TerrainInput::Grid,
                _ => TerrainInput::Survey,
            },
        }
    }

    fn label(&self) -> String {
        match self.input {
            TerrainInput::Survey => size_label(self.points),
            TerrainInput::Las => format!("las-{}", size_label(self.points)),
            TerrainInput::Grid => format!("malla-{}", size_label(self.points)),
        }
    }
    fn survey_path(&self) -> PathBuf {
        match self.input {
            TerrainInput::Las => self
                .out
                .join(format!("nube-{}.las", size_label(self.points))),
            _ => self.out.join(format!("terreno-{}.json", self.label())),
        }
    }
    fn network_path(&self) -> PathBuf {
        self.out.join("red-20k.json")
    }
    fn project_path(&self) -> PathBuf {
        if let Some(own) = &self.project {
            return own.clone();
        }
        if self.second_surface {
            return self
                .out
                .join(format!("red-terreno-{}-2sup.redes", self.label()));
        }
        self.single_surface_path()
    }
    fn single_surface_path(&self) -> PathBuf {
        self.out.join(format!("red-terreno-{}.redes", self.label()))
    }
    fn photo_path(&self) -> PathBuf {
        self.out
            .join(format!("ortofoto-{}-{}px.png", self.label(), self.photo_px))
    }
}

fn size_label(points: usize) -> String {
    if points % 1_000_000 == 0 {
        format!("{}M", points / 1_000_000)
    } else {
        format!("{}k", points / 1_000)
    }
}

fn ms(t0: Instant) -> f64 {
    t0.elapsed().as_secs_f64() * 1000.0
}

fn mb(bytes: u64) -> f64 {
    bytes as f64 / (1024.0 * 1024.0)
}

fn median_p95(mut samples: Vec<f64>) -> (f64, f64) {
    if samples.is_empty() {
        return (f64::NAN, f64::NAN);
    }
    samples.sort_by(f64::total_cmp);
    let p95 = ((samples.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
    (
        samples[samples.len() / 2],
        samples[p95.min(samples.len() - 1)],
    )
}

// ---------------------------------------------------------------------------------------------
// Stages (each runs in its own process)

fn generate(o: &Options) -> Result<Value, String> {
    std::fs::create_dir_all(&o.out).map_err(|e| e.to_string())?;
    if o.input != TerrainInput::Survey {
        return generate_cloud_or_grid(o);
    }
    let t0 = Instant::now();
    let survey = api::demos::bench_survey(o.points, BENCH_SEED);
    let generate_ms = ms(t0);
    let t0 = Instant::now();
    let file = std::fs::File::create(o.survey_path()).map_err(|e| e.to_string())?;
    let mut out = std::io::BufWriter::with_capacity(1 << 20, file);
    survey.write_json(&mut out).map_err(|e| e.to_string())?;
    out.flush().map_err(|e| e.to_string())?;
    let write_ms = ms(t0);
    std::fs::write(
        o.network_path(),
        api::demos::bench_network_plan(NETWORK_LINKS),
    )
    .map_err(|e| e.to_string())?;
    let bytes = std::fs::metadata(o.survey_path()).map_or(0, |m| m.len());
    Ok(json!({
        "etapa": "generar",
        "puntos": survey.points.len(),
        "quiebres": survey.breaklines.len(),
        "generar_ms": generate_ms,
        "escribir_ms": write_ms,
        "json_mb": mb(bytes),
    }))
}

/// The LAS cloud or the grid of the site (F21-06d), and the network over it.
fn generate_cloud_or_grid(o: &Options) -> Result<Value, String> {
    use redes_core::api::demos::{LasCrs, LasLayout, LasSite, write_site_las};
    let t0 = Instant::now();
    let path = o.survey_path();
    let what = if o.input == TerrainInput::Las {
        let site = LasSite::whole(o.points, LasLayout::V14Format6, LasCrs::Wkt);
        let written = write_site_las(&path, &site).map_err(|e| e.to_string())?;
        json!({
            "registros": written.records,
            "por_clase": written.by_class,
            "retenidos": written.withheld,
        })
    } else {
        let file = std::fs::File::create(&path).map_err(|e| e.to_string())?;
        let mut out = std::io::BufWriter::with_capacity(1 << 20, file);
        let shape = api::demos::write_grid_json(&mut out, o.points).map_err(|e| e.to_string())?;
        out.flush().map_err(|e| e.to_string())?;
        json!({
            "filas": shape.rows,
            "columnas": shape.cols,
            "celda_m": shape.cell_m,
            "nodos": shape.rows * shape.cols,
            "sin_dato": shape.nodata_nodes,
        })
    };
    let write_ms = ms(t0);
    std::fs::write(
        o.network_path(),
        api::demos::bench_network_plan(NETWORK_LINKS),
    )
    .map_err(|e| e.to_string())?;
    let bytes = std::fs::metadata(&path).map_or(0, |m| m.len());
    Ok(json!({
        "etapa": "generar",
        "entrada": o.label(),
        "escrito": what,
        "escribir_ms": write_ms,
        "archivo_mb": mb(bytes),
    }))
}

fn triangulate(o: &Options) -> Result<Value, String> {
    let survey = api::demos::bench_survey(o.points, BENCH_SEED);
    let input = survey.tin_input();
    drop(survey);
    let t0 = Instant::now();
    let terrain = Terrain::triangulate("banco", VerticalDatum::Egm2008, input)
        .map_err(|c| format!("{} quiebres se cruzan", c.edges.len()))?;
    let tin_ms = ms(t0);
    let (z_us, z_hits) = time_z_at(&terrain);
    let t0 = Instant::now();
    let pyramid = terrain.ensure_pyramid();
    let pyramid_ms = ms(t0);
    let root = pyramid
        .root()
        .map_or(0, |r| pyramid.nodes()[r as usize].triangle_count);
    let t0 = Instant::now();
    let display = display_copy(&terrain);
    let display_ms = ms(t0);
    Ok(json!({
        "etapa": "tin",
        "vertices": terrain.points.len(),
        "triangulos": terrain.tris.len(),
        "tin_ms": tin_ms,
        "z_at_us": z_us,
        "z_at_con_cota": z_hits,
        "piramide_ms": pyramid_ms,
        "piramide_teselas": pyramid.nodes().len(),
        "piramide_niveles": u32::from(pyramid.layout.depth) + 1,
        "piramide_raiz_triangulos": root,
        "aligerado_ms": display_ms,
        "aligerado_triangulos": display.tris.len(),
    }))
}

/// Memory when each import stage ends (F21-06c): the process peak so far and what it holds now.
static IMPORT_STAGES: std::sync::Mutex<Vec<Value>> = std::sync::Mutex::new(Vec::new());
static IMPORT_START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();

fn record_import_stage(stage: &'static str) {
    let at_ms = IMPORT_START.get().map_or(0.0, |t0| ms(*t0));
    let row = json!({
        "etapa": stage,
        "ms": at_ms,
        "ram_pico_mb": memory::peak_mb(),
        "ram_ahora_mb": memory::now_mb(),
    });
    // Also as it happens: a size killed past the cap still shows how far it got.
    eprintln!("etapa {row}");
    IMPORT_STAGES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .push(row);
}

/// `redes importar plan` of the bench network, through the change channel as the CLI does.
fn import_network(p: &mut Project, o: &Options) -> Result<(), String> {
    let comando = api::Comando::ImportarPlan {
        archivo: api::ImportedFile::at(o.network_path().to_string_lossy()),
        crs: Default::default(),
        sin_terrazas: false,
    };
    api::aplicar_con(p, comando, &api::FuentesDisco)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The CLI path: `redes importar plan` then `redes importar topografia`, then save.
fn import(o: &Options) -> Result<Value, String> {
    let mut p = Project::new("Banco terreno", SITE_CRS);
    let t0 = Instant::now();
    import_network(&mut p, o)?;
    let plan_ms = ms(t0);
    let _ = IMPORT_START.set(Instant::now());
    record_import_stage("red");
    redes_core::api::importar::on_import_stage(record_import_stage);
    let t0 = Instant::now();
    let comando = api::Comando::ImportarTopografia {
        archivo: api::ImportedFile::at(o.survey_path().to_string_lossy()),
        superficie: None,
        agregar: false,
        sin_terrazas: false,
        crs: Default::default(),
        nube: Default::default(),
        calidad: Default::default(),
    };
    let report = match api::aplicar_con(&mut p, comando, &api::FuentesDisco)
        .map_err(|e| e.to_string())?
        .informe
    {
        Some(api::InformeImportacion::Topografia(report)) => report,
        _ => return Err("la importación no trajo su informe".into()),
    };
    let survey_ms = ms(t0);
    let (save_ms, bytes) = save(&p, &o.project_path())?;
    record_import_stage("guardar");
    let stages = std::mem::take(&mut *IMPORT_STAGES.lock().unwrap_or_else(PoisonError::into_inner));
    Ok(json!({
        "etapas": stages,
        "etapa": "importar",
        "importar_red_ms": plan_ms,
        "importar_terreno_ms": survey_ms,
        "calidad_ms": report.calidad_ms,
        "calidad_avisos": report.calidad.warnings().iter().map(|w| &w.code).collect::<Vec<_>>(),
        "triangulos_largos": report.calidad.long_triangles.total,
        "espigas": report.calidad.spikes.total,
        "densidad_puntos_ha": [report.calidad.density.min, report.calidad.density.median, report.calidad.density.max],
        "triangulos": report.triangulos,
        "vertices_tin": report.vertices_tin,
        "nube": report.las.as_ref().map(|l| json!({"conservados": l.conservados, "descartados": l.descartados, "retenidos": l.retenidos})),
        "triangulacion_malla": report.triangulacion_malla,
        "guardar_ms": save_ms,
        "redes_mb": mb(bytes),
    }))
}

/// What the journal names as the survey file: the bench builds it in memory.
const SYNTHETIC_SURVEY: &str = "levantamiento sintético del banco";

/// The journal entry of a survey the bench built in memory instead of importing: the command an
/// import of it would be, without a fingerprint since no file was read.
fn synthetic_survey(surface: Option<&str>) -> api::Comando {
    api::Comando::ImportarTopografia {
        archivo: api::ImportedFile::at(SYNTHETIC_SURVEY),
        superficie: surface.map(str::to_string),
        agregar: false,
        sin_terrazas: false,
        crs: Default::default(),
        nube: Default::default(),
        calidad: Default::default(),
    }
}

/// The same project without reading the survey JSON, for sizes whose import does not finish:
/// the TIN and the survey are built in memory as the import would build them.
fn assemble(o: &Options) -> Result<Value, String> {
    let mut p = Project::new("Banco terreno", SITE_CRS);
    import_network(&mut p, o)?;
    let survey = api::demos::bench_survey(o.points, BENCH_SEED);
    let t0 = Instant::now();
    let mut terrain = Terrain::triangulate(
        &format!("banco-{}", survey.points.len()),
        VerticalDatum::Egm2008,
        survey.tin_input(),
    )
    .map_err(|c| format!("{} quiebres se cruzan", c.edges.len()))?;
    let tin_ms = ms(t0);
    terrain.survey = Some(survey_record(&survey));
    drop(survey);
    p.terrain = Some(terrain);
    p.commit(synthetic_survey(None));
    let (save_ms, bytes) = save(&p, &o.project_path())?;
    Ok(json!({
        "etapa": "armar",
        "tin_ms": tin_ms,
        "guardar_ms": save_ms,
        "redes_mb": mb(bytes),
    }))
}

fn survey_record(s: &api::demos::BenchSurvey) -> Survey {
    let mut points = SurveyPoints::with_capacity(s.points.len());
    for (i, (q, kind)) in s.points.iter().zip(&s.kinds).enumerate() {
        points.push(SurveyPoint {
            number: &(i + 1).to_string(),
            e: q.e,
            n: q.n,
            z: q.z,
            description: kind.description(),
            class: kind.class(),
        });
    }
    Survey {
        source: "banco F21-00 (terreno sintético)".into(),
        points,
        breaklines: s
            .breaklines
            .iter()
            .map(|(d, chain)| SurveyChain {
                description: d.to_string(),
                points: chain.clone(),
            })
            .collect(),
        boundary: s.boundary.clone(),
        holes: Vec::new(),
        grid: None,
    }
}

fn save(p: &Project, path: &Path) -> Result<(f64, u64), String> {
    let t0 = Instant::now();
    redes_core::api::guardar(p, path).map_err(|e| e.to_string())?;
    let save_ms = ms(t0);
    Ok((save_ms, std::fs::metadata(path).map_or(0, |m| m.len())))
}

/// The bench project with a second surface (F21-07): another survey of the same site and as many
/// points, triangulated apart, under the name «segunda». Built once; the GPU stage opens it with
/// `--segunda-superficie`.
fn assemble_second_surface(o: &Options) -> Result<Value, String> {
    let mut p = redes_core::api::abrir(&o.single_surface_path()).map_err(|e| e.to_string())?;
    let survey = api::demos::bench_survey(o.points, BENCH_SEED + 1);
    let t0 = Instant::now();
    let mut second = Terrain::triangulate("segunda", VerticalDatum::Egm2008, survey.tin_input())
        .map_err(|c| format!("{} quiebres se cruzan", c.edges.len()))?;
    let tin_ms = ms(t0);
    second.survey = Some(survey_record(&survey));
    drop(survey);
    let t0 = Instant::now();
    second.ensure_pyramid();
    let pyramid_ms = ms(t0);
    p.other_surfaces.push(second);
    p.commit(synthetic_survey(Some("segunda")));
    let (save_ms, bytes) = save(&p, &o.project_path())?;
    Ok(json!({
        "etapa": "armar-segunda",
        "tin_ms": tin_ms,
        "piramide_ms": pyramid_ms,
        "guardar_ms": save_ms,
        "redes_mb": mb(bytes),
    }))
}

/// The bench project as the app opens it; if the app refuses the file (or there is none), the
/// same project built in memory without its survey record, and why the app could not open it.
fn open_project(o: &Options) -> Result<(Project, Option<String>), String> {
    let refused = match redes_core::api::abrir(&o.project_path()) {
        Ok(p) => return Ok((p, None)),
        Err(e) => e,
    };
    let mut p = Project::new("Banco terreno", SITE_CRS);
    import_network(&mut p, o)?;
    let input = api::demos::bench_survey(o.points, BENCH_SEED).tin_input();
    let terrain = Terrain::triangulate("banco", VerticalDatum::Egm2008, input)
        .map_err(|c| format!("{} quiebres se cruzan", c.edges.len()))?;
    p.terrain = Some(terrain);
    Ok((p, Some(refused.to_string())))
}

/// What the app does when it opens a project and before its first painter frame.
fn open_painter(o: &Options) -> Result<Value, String> {
    let start = Instant::now();
    let (p, open_error) = open_project(o)?;
    let open_ms = ms(start);
    let pyramid_cached = p.terrain.as_ref().is_some_and(|t| t.pyramid().is_some());
    let t0 = Instant::now();
    let display = p.terrain.as_ref().map(display_copy);
    let display_ms = ms(t0);
    let mut cam = app_camera(&p);
    let build = |cam: &Camera| {
        api::escena::build_with_library(
            &p,
            display.as_ref(),
            cam,
            Layers::default(),
            None,
            &Opciones::default(),
            &api::escena::ModelPieces::new(),
            &Default::default(),
        )
    };
    let t0 = Instant::now();
    let first = build(&cam);
    let first_build_ms = ms(t0);
    let first_frame_ms = ms(start);
    let primitives = first.prims.len();
    drop(first);
    let mut frames = Vec::with_capacity(o.frames);
    for _ in 0..o.frames {
        cam.orbit(360.0 / o.frames as f32, 0.0);
        let t0 = Instant::now();
        std::hint::black_box(build(&cam));
        frames.push(ms(t0));
    }
    let (median, p95) = median_p95(frames);
    let terrain = p.terrain.as_ref().ok_or("el proyecto no tiene terreno")?;
    let (z_us, _) = time_z_at(terrain);
    let t0 = Instant::now();
    let profile = redes_core::api::perfil::desde_tramos(
        &p,
        &api::demos::row_link_codes(PROFILE_ROW),
        PROFILE_STEP_M,
    )
    .map_err(|e| format!("{e:?}"))?;
    let profile_ms = ms(t0);
    std::hint::black_box(profile);
    Ok(json!({
        "etapa": "abrir",
        "abrir_ms": open_ms,
        "no_abre": open_error,
        "piramide_en_cache": pyramid_cached,
        "aligerado_ms": display_ms,
        "primer_frame_ms": first_frame_ms,
        "escena_primer_frame_ms": first_build_ms,
        "primitivas": primitives,
        "frame_mediana_ms": median,
        "frame_p95_ms": p95,
        "fps_mediana": 1000.0 / median,
        "z_at_us": z_us,
        "perfil_ms": profile_ms,
    }))
}

/// What the app does with `--gpu3d`: open, build the GPU scene, upload it and orbit.
fn open_gpu(o: &Options) -> Result<Value, String> {
    let start = Instant::now();
    let (p, open_error) = open_project(o)?;
    let open_ms = ms(start);
    // The app builds a missing pyramid in the background; here it is built in place and timed.
    let t0 = Instant::now();
    let pyramid_cached = p.terrain.as_ref().is_some_and(|t| t.pyramid().is_some());
    for (t, _) in p.surfaces() {
        t.ensure_pyramid();
    }
    let pyramid_ms = ms(t0);
    let p = Arc::new(p);
    let t0 = Instant::now();
    let gpu = Gpu::new(o.adapter.as_deref())?;
    let init_ms = ms(t0);

    let mut geom = crate::gpu3d::Geometry {
        budget: crate::gpu3d::device_budget(gpu.device.limits().max_buffer_size),
        ..Default::default()
    };
    let t0 = Instant::now();
    geom.load_with_models(
        &p,
        Layers::default(),
        &[],
        &Default::default(),
        &mut Default::default(),
    );
    let scene_ms = ms(t0);
    let mut cam = bench_camera(&p, o);
    let (adapter, mut detail) = app_detail(&gpu);
    let first_level = detail.level();
    geom.set_detail(detail.current());
    geom.set_surfaces(&p, true, other_surface_draws(&p));
    let works = add_works_window(&p, o, &mut geom);
    let contours_trace_ms = add_contours(&p, o, &mut geom)?;
    let density_report = add_density_mask(&p, o, &mut geom)?;
    geom.terrain_look.photo.shown = !o.without_photo;
    geom.terrain_look.smoothing = o.smoothing;
    geom.set_camera(&cam);
    let scene = Arc::clone(&geom.scene);

    // The first frame is a capture's: every selected tile before it is drawn. Then the window's
    // streaming, a few tiles per frame while the camera orbits.
    let mut compositor =
        crate::gpu3d::Compositor3d::with_streaming(crate::terrain_gpu::Streaming::Immediate);
    let t0 = Instant::now();
    compositor.ensure(&gpu.device, &gpu.queue, TARGET_SIZE, gpu.format);
    compositor.upload_scene(&gpu.device, &gpu.queue, &scene);
    gpu.wait()?;
    let upload_ms = ms(t0);
    let t0 = Instant::now();
    gpu.frame(&mut compositor, &geom)?;
    let first_render_ms = ms(t0);
    let first_frame_ms = ms(start);
    let first_terrain_triangles = drawn_terrain_triangles(&compositor);
    let first_smoothed = compositor.terrain_tiles().map_or(0, |t| t.drawn_smoothed());
    compositor.set_streaming(crate::terrain_gpu::Streaming::Spread);

    let mut orbit = Orbit {
        o,
        gpu: &gpu,
        cam: &mut cam,
        geom: &mut geom,
        compositor: &mut compositor,
        detail: &mut detail,
    };
    let stats = orbit.run()?;
    let (median, p95) = median_p95(stats.frames);
    let (plan_median, _) = median_p95(stats.plan_ms);
    let limits = gpu.adapter.limits();
    let tiles = compositor.terrain_tiles();
    let mut report = json!({
        "etapa": "gpu",
        "adaptador": gpu.describe(),
        "rendimiento": adapter.line(),
        "detalle": detail.setting().label(),
        "detalle_nivel_inicial": first_level,
        "detalle_triangulos_inicial": crate::detail::LEVELS[first_level].triangle_budget,
        "detalle_nivel_final": detail.level(),
        "detalle_nivel_minimo": stats.lowest_level,
        "detalle_cambios": stats.level_changes,
        "abrir_ms": open_ms,
        "no_abre": open_error,
        "piramide_en_cache": pyramid_cached,
        "piramide_ms": pyramid_ms,
        "iniciar_gpu_ms": init_ms,
        "escena_ms": scene_ms,
        "subir_ms": upload_ms,
        "primer_render_ms": first_render_ms,
        "primer_frame_ms": first_frame_ms,
        "terreno_primer_frame_triangulos": first_terrain_triangles,
        "frame_mediana_ms": median,
        "frame_p95_ms": p95,
        "fps_mediana": 1000.0 / median,
        "plan_mediana_ms": plan_median,
        "triangulos_max": stats.triangles,
        "terreno_triangulos_max": stats.terrain_triangles,
        "red_triangulos_max": stats.network_triangles,
        "red_niveles_ultimo_frame": crate::detail::describe_levels(&geom.plan),
        "frames_con_teselas_en_camino": stats.stand_in_frames,
        "teselas_dibujadas_ultimo_frame": tiles.map_or(0, |t| t.drawn_tiles()),
        "teselas_gpu_mb": mb(stats.tiles_gpu),
        "teselas_presupuesto_mb": mb(tiles.map_or(0, |t| t.budget_bytes())),
        "teselas_bufer_mayor_mb": mb(tiles.map_or(0, |t| t.largest_buffer())),
        "gpu_pedida_mb": mb(scene.requested_bytes),
        "gpu_subida_mb": mb(scene.gpu_bytes() + stats.tiles_gpu),
        "bufer_mayor_mb": mb(largest_buffer(&scene)),
        "tope_dispositivo_mb": mb(gpu.device.limits().max_buffer_size),
        "tope_adaptador_mb": mb(limits.max_buffer_size),
        "cabe_en_el_tope_del_dispositivo": scene.requested_bytes <= geom.budget,
        "cabe_en_el_tope_del_adaptador": scene.requested_bytes <= limits.max_buffer_size,
        "recortada": scene.warning,
    });
    report["suavizado"] = json!({
        "encendido": o.smoothing,
        "teselas_max": stats.smoothed_tiles,
        "teselas_primer_frame": first_smoothed,
    });
    report["cerca"] = json!(o.closer);
    report["superficies_visibles"] = json!(geom.visible_surfaces());
    report["otras_superficies"] = other_surfaces_report(&compositor);
    report["obras_visibles"] = json!({
        "alcance": o.works.name(),
        "huellas": works.footprints,
        "ventana_ms": works.ms,
        "celdas": geom.works_window.as_ref().map(|m| [m.width, m.height]),
    });
    if let Some(density) = density_report {
        report["densidad"] = density;
    }
    if let Some(photo) = &p.ortofoto {
        report["ortofoto"] = orthophoto_report(photo, &compositor, o, stats.photo_frames_loading);
    }
    report["luz"] = json!([
        light_cost(&gpu, &mut compositor, &geom, &scene, TARGET_SIZE, o.frames)?,
        light_cost(&gpu, &mut compositor, &geom, &scene, (2560, 1600), o.frames)?,
    ]);
    if let Some(interval) = o.contours_m {
        report["curvas"] = json!({
            "intervalo_m": interval,
            "trazar_todo_ms": contours_trace_ms,
            "memoria_mb": mb(geom.contours.as_ref().map_or(0, |c| c.memory_bytes() as u64)),
            "segmentos_max": stats.contour_segments,
            "gpu_mb": mb(stats.contour_gpu),
        });
    }
    Ok(report)
}

/// What the redesign's light adds to a frame of `size` device pixels (F18-19): the 3D pass into
/// the light's HDR frame alone, then with the light over it (a warm light in the middle, the cool
/// one and two floating panels, as the window), in alternating pairs at the last orbit's camera;
/// medians of `frames` pairs, each waited for.
fn light_cost(
    gpu: &Gpu,
    compositor: &mut crate::gpu3d::Compositor3d,
    geom: &crate::gpu3d::Geometry,
    scene: &api::escena::pase3d::Scene,
    size: (u32, u32),
    frames: usize,
) -> Result<Value, String> {
    use crate::lighting::{FrameLight, Lamp, Tone, lights};
    let target = gpu
        .device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("banco-luz-destino"),
            size: wgpu::Extent3d {
                width: size.0,
                height: size.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: gpu.format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        })
        .create_view(&Default::default());
    compositor.set_srgb_blend(Some(true));
    compositor.ensure(&gpu.device, &gpu.queue, size, crate::lighting::HDR);
    compositor.upload_scene(&gpu.device, &gpu.queue, scene);
    compositor.upload_plan(&gpu.device, &gpu.queue, &geom.plan);
    let mut light = FrameLight::default();
    light.ensure(&gpu.device, &gpu.queue, None, size, gpu.format, true);
    let (w, h) = (size.0 as f32, size.1 as f32);
    let lamp = Lamp {
        at: [w * 0.5, h * 0.5],
        tone: Tone::Selection,
    };
    let scale = w / TARGET_SIZE.0 as f32;
    let lit = lights(Some(lamp), true, scale);
    let panels = [
        rune_light::Prim::rect(w * 0.70, h * 0.05, w * 0.27, h * 0.8)
            .radius(14.0 * scale)
            .floating(10.0 * scale, 26.0 * scale),
        rune_light::Prim::rect(w * 0.02, h * 0.02, w * 0.5, 40.0 * scale)
            .radius(10.0 * scale)
            .floating(10.0 * scale, 26.0 * scale),
    ];
    let mut plain = Vec::with_capacity(frames);
    let mut with_light = Vec::with_capacity(frames);
    for _ in 0..frames.max(1) {
        for lit_frame in [false, true] {
            let t0 = Instant::now();
            let mut encoder = gpu.device.create_command_encoder(&Default::default());
            if let Some(base) = light.base() {
                compositor.draw_scene(
                    &gpu.queue,
                    &mut encoder,
                    base,
                    [0, 0, size.0, size.1],
                    &geom.view(),
                    &geom.plan,
                );
            }
            if lit_frame {
                light.light(
                    &gpu.device,
                    &gpu.queue,
                    &mut encoder,
                    &target,
                    &crate::lighting::scene(&panels, &lit, true),
                );
            }
            gpu.queue.submit([encoder.finish()]);
            gpu.wait()?;
            if lit_frame {
                with_light.push(ms(t0));
            } else {
                plain.push(ms(t0));
            }
        }
    }
    compositor.set_srgb_blend(None);
    let (plain_median, _) = median_p95(plain);
    let (lit_median, lit_p95) = median_p95(with_light);
    Ok(json!({
        "px": [size.0, size.1],
        "frame_sin_luz_mediana_ms": plain_median,
        "frame_con_luz_mediana_ms": lit_median,
        "frame_con_luz_p95_ms": lit_p95,
        "luz_mediana_ms": lit_median - plain_median,
    }))
}

/// The app's camera on the target size, `--cerca` times closer.
fn bench_camera(p: &Project, o: &Options) -> Camera {
    let mut cam = app_camera(p);
    cam.viewport = [TARGET_SIZE.0 as f32, TARGET_SIZE.1 as f32];
    cam.distance /= o.closer;
    cam
}

/// The app's detail (F21-11): it starts where the adapter's class says and follows the orbit's
/// frame times, unless `REDES_DETALLE` fixes it.
fn app_detail(gpu: &Gpu) -> (crate::gpu_choice::AdapterSummary, crate::detail::Detail) {
    let adapter = crate::gpu_choice::AdapterSummary::of(&gpu.device);
    let mut detail = crate::detail::Detail::with_setting(crate::detail::DetailSetting::from_env());
    detail.start_for(adapter.class, adapter.max_buffer_size);
    (adapter, detail)
}

fn largest_buffer(scene: &api::escena::pase3d::Scene) -> u64 {
    (scene.vertices.len() as u64)
        .max(scene.indices.len() as u64)
        .max(scene.instance_buffer_bytes() as u64)
}

/// The surfaces other than the reference, each in its colour.
fn other_surface_draws(p: &Project) -> Vec<crate::surface_gpu::SurfaceDraw> {
    p.other_surfaces
        .iter()
        .enumerate()
        .map(|(k, t)| crate::surface_gpu::SurfaceDraw {
            name: t.name.clone(),
            colour: redes_core::api::terreno::surface_colour(k),
        })
        .collect()
}

/// How many footprints the works window was built from, and how long it took.
struct WorksWindowTiming {
    footprints: usize,
    ms: f64,
}

fn add_works_window(
    p: &Project,
    o: &Options,
    geom: &mut crate::gpu3d::Geometry,
) -> WorksWindowTiming {
    let t0 = Instant::now();
    let footprints = api::escena::footprints(
        p,
        Layers::default(),
        o.works,
        None,
        api::escena::DEFAULT_MARGIN_M,
        &Default::default(),
    );
    geom.works_window = WorksMask::build(&footprints, 4096).map(Arc::new);
    WorksWindowTiming {
        footprints: footprints.len(),
        ms: ms(t0),
    }
}

/// With `--curvas`, the contours of the whole pyramid traced in place; how long they took.
fn add_contours(
    p: &Project,
    o: &Options,
    geom: &mut crate::gpu3d::Geometry,
) -> Result<Option<f64>, String> {
    let Some(interval) = o.contours_m else {
        return Ok(None);
    };
    let t = p.terrain.as_ref().ok_or("sin terreno")?;
    let set = Arc::new(
        redes_core::api::terreno::curvas::ContourSet::new(t, interval).ok_or("sin pirámide")?,
    );
    let t0 = Instant::now();
    if let Some(root) = t.pyramid().and_then(|py| py.root()) {
        set.tile(t, root);
    }
    let trace_ms = ms(t0);
    geom.terrain_look.contours.shown = true;
    geom.terrain_look.contours.interval_m = interval;
    geom.contours = Some(set);
    Ok(Some(trace_ms))
}

/// With `--densidad`, the mask of the sparse survey and its figures.
fn add_density_mask(
    p: &Project,
    o: &Options,
    geom: &mut crate::gpu3d::Geometry,
) -> Result<Option<Value>, String> {
    let Some(max_edge_m) = o.density_m else {
        return Ok(None);
    };
    let t = p.terrain.as_ref().ok_or("sin terreno")?;
    let t0 = Instant::now();
    let mask = redes_core::api::terreno::calidad::SparseMask::build(
        t,
        redes_core::api::P2::new(p.origin.x, p.origin.y),
        max_edge_m,
        4096,
    );
    let report = json!({
        "lado_max_m": max_edge_m,
        "construir_ms": ms(t0),
        "triangulos_largos": mask.long_triangles,
        "celdas": [mask.width, mask.height],
        "memoria_mb": mb(mask.memory_bytes() as u64),
    });
    geom.density = Some(Arc::new(mask));
    Ok(Some(report))
}

/// The camera going once round the scene, a frame per step, with the app's detail following
/// the frame times.
struct Orbit<'a> {
    o: &'a Options,
    gpu: &'a Gpu,
    cam: &'a mut Camera,
    geom: &'a mut crate::gpu3d::Geometry,
    compositor: &'a mut crate::gpu3d::Compositor3d,
    detail: &'a mut crate::detail::Detail,
}

/// What the orbit measured: frame times and the largest figures of any frame.
#[derive(Default)]
struct OrbitStats {
    frames: Vec<f64>,
    plan_ms: Vec<f64>,
    triangles: u64,
    terrain_triangles: u64,
    network_triangles: u64,
    tiles_gpu: u64,
    stand_in_frames: usize,
    level_changes: usize,
    lowest_level: usize,
    contour_segments: u64,
    contour_gpu: u64,
    photo_frames_loading: usize,
    smoothed_tiles: usize,
}

impl Orbit<'_> {
    fn run(&mut self) -> Result<OrbitStats, String> {
        let frames = self.o.frames;
        let mut stats = OrbitStats {
            frames: Vec::with_capacity(frames),
            plan_ms: Vec::with_capacity(frames),
            lowest_level: self.detail.level(),
            ..Default::default()
        };
        for _ in 0..frames {
            self.cam.orbit(360.0 / frames as f32, 0.0);
            let t0 = Instant::now();
            self.geom.set_camera(self.cam);
            stats.plan_ms.push(ms(t0));
            self.gpu.frame(self.compositor, self.geom)?;
            let frame_ms = ms(t0);
            stats.frames.push(frame_ms);
            if let Some(d) = self.detail.observe(frame_ms) {
                self.geom.set_detail(d);
                stats.level_changes += 1;
            }
            stats.lowest_level = stats.lowest_level.min(self.detail.level());
            self.measure_frame(&mut stats);
        }
        Ok(stats)
    }

    fn measure_frame(&self, stats: &mut OrbitStats) {
        let compositor = &*self.compositor;
        let tiles = compositor.terrain_tiles();
        let terrain = drawn_terrain_triangles(compositor);
        stats.terrain_triangles = stats.terrain_triangles.max(terrain);
        stats.network_triangles = stats.network_triangles.max(self.geom.plan.triangles);
        stats.triangles = stats.triangles.max(self.geom.plan.triangles + terrain);
        let resident = tiles.map_or(0, |t| t.resident_bytes())
            + compositor
                .surface_tiles()
                .map(|t| t.resident_bytes())
                .sum::<u64>();
        stats.tiles_gpu = stats.tiles_gpu.max(resident);
        stats.stand_in_frames += usize::from(
            tiles.is_some_and(|t| t.busy()) || compositor.surface_tiles().any(|t| t.busy()),
        );
        if let Some(c) = compositor.contour_tiles() {
            stats.contour_segments = stats.contour_segments.max(c.drawn_segments());
            stats.contour_gpu = stats.contour_gpu.max(c.resident_bytes());
        }
        stats.photo_frames_loading +=
            usize::from(compositor.photo_tiles().is_some_and(|t| t.busy()));
        stats.smoothed_tiles = stats
            .smoothed_tiles
            .max(tiles.map_or(0, |t| t.drawn_smoothed()));
    }
}

fn other_surfaces_report(compositor: &crate::gpu3d::Compositor3d) -> Value {
    compositor
        .surface_tiles()
        .map(|t| {
            json!({
                "triangulos_ultimo_frame": t.drawn_triangles(),
                "teselas_ultimo_frame": t.drawn_tiles(),
                "gpu_mb": mb(t.resident_bytes()),
                "cache_presupuesto_mb": mb(t.budget_bytes()),
            })
        })
        .collect()
}

fn orthophoto_report(
    photo: &api::ortofoto::Orthophoto,
    compositor: &crate::gpu3d::Compositor3d,
    o: &Options,
    frames_loading: usize,
) -> Value {
    let gpu_tiles = compositor.photo_tiles();
    json!({
        "dibujada": !o.without_photo,
        "px": [photo.width_px, photo.height_px],
        "m_por_px": photo.metres_per_px,
        "ranuras": gpu_tiles.map(|t| t.slots()),
        "teselas_gpu": gpu_tiles.map(|t| t.resident()),
        "teselas_gpu_por_nivel": gpu_tiles.map(|t| t.resident_by_level()),
        "teselas_elegidas_ultimo_frame": gpu_tiles.map(|t| t.selected),
        "teselas_suplentes_ultimo_frame": gpu_tiles.map(|t| t.stand_ins),
        "teselas_subidas": gpu_tiles.map(|t| t.uploaded_total),
        "gpu_mb": mb(gpu_tiles.map_or(0, |t| t.gpu_bytes())),
        "frames_con_teselas_en_camino": frames_loading,
        "errores_lectura": gpu_tiles.map(|t| t.read_errors.clone()),
    })
}

/// Terrain triangles the last frame drew, on every visible surface.
fn drawn_terrain_triangles(compositor: &crate::gpu3d::Compositor3d) -> u64 {
    compositor
        .terrain_tiles()
        .map_or(0, |t| t.drawn_triangles())
        + compositor
            .surface_tiles()
            .map(|t| t.drawn_triangles())
            .sum::<u64>()
}

/// The synthetic orthophoto of the bench site, `--ortofoto-px` on its longer side, as a PNG with
/// its world file (F21-03). Not a photograph: `demo_orthophoto` paints it from the terrain.
fn generate_photo(o: &Options) -> Result<Value, String> {
    let (p, _) = open_project(o)?;
    let t = p.terrain.as_ref().ok_or("el proyecto no tiene terreno")?;
    let side_m = t.bbox.width().max(t.bbox.height());
    let m_px = side_m / f64::from(o.photo_px.max(1));
    let t0 = Instant::now();
    let world = redes_core::api::demos::write_synthetic(&p, &o.photo_path(), m_px)
        .map_err(|e| e.to_string())?;
    Ok(json!({
        "etapa": "orto-generar",
        "m_por_px": m_px,
        "generar_y_escribir_ms": ms(t0),
        "png_mb": mb(std::fs::metadata(o.photo_path()).map_or(0, |m| m.len())),
        "world": world.display().to_string(),
    }))
}

/// `redes importar ortofoto` of that image into the bench project, timed, and the project saved.
fn import_photo(o: &Options) -> Result<Value, String> {
    let mut p = redes_core::api::abrir(&o.project_path()).map_err(|e| e.to_string())?;
    let comando = api::Comando::ImportarOrtofoto {
        archivo: api::ImportedFile::at(o.photo_path().to_string_lossy()),
        world: None,
        crs: redes_core::api::importar::SourceCrs {
            crs: Some(p.crs.clone()),
            ..Default::default()
        },
        nota: Some(redes_core::api::demos::SYNTHETIC_NOTE.into()),
    };
    let t0 = Instant::now();
    let report = match api::aplicar_con(&mut p, comando, &api::FuentesDisco)
        .map_err(|e| e.to_string())?
        .informe
    {
        Some(api::InformeImportacion::Ortofoto(report)) => report,
        _ => return Err("la importación no trajo su informe".into()),
    };
    let import_ms = ms(t0);
    let (save_ms, _) = save(&p, &o.project_path())?;
    Ok(json!({
        "etapa": "orto-importar",
        "importar_ms": import_ms,
        "guardar_ms": save_ms,
        "ancho_px": report.width_px,
        "alto_px": report.height_px,
        "niveles": report.levels,
        "teselas": report.tiles,
        "archivo_mb": mb(report.file_bytes),
    }))
}

fn list_adapters() -> Result<Value, String> {
    let instance = Gpu::instance();
    let adapters = pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()));
    Ok(json!({
        "etapa": "adaptadores",
        "adaptadores": adapters.iter().map(describe_adapter).collect::<Vec<_>>(),
    }))
}

/// The painter's display copy once the pyramid is there (`State::new` builds it in the
/// background when it was not cached; here it is built in place and counted).
fn display_copy(t: &Terrain) -> Terrain {
    t.ensure_pyramid();
    crate::painter_terrain(t)
}

fn app_camera(p: &Project) -> Camera {
    let mut cam = Camera {
        viewport: APP_VIEWPORT,
        ..Camera::default()
    };
    cam.fit(p);
    cam.z_scale = 2.0;
    cam
}

/// Mean microseconds per `z_at` over the deterministic query set, and how many had a height.
fn time_z_at(t: &Terrain) -> (f64, usize) {
    let queries = api::demos::query_points(Z_QUERIES, BENCH_SEED);
    // An opened terrain builds its index on the first query (the app, on a thread: F21-11).
    t.prepare_height_index();
    let t0 = Instant::now();
    let hits = queries.iter().filter(|q| t.z_at(**q).is_some()).count();
    (t0.elapsed().as_secs_f64() * 1e6 / Z_QUERIES as f64, hits)
}

// ---------------------------------------------------------------------------------------------
// Headless GPU

struct Gpu {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    format: wgpu::TextureFormat,
    target: wgpu::TextureView,
}

fn describe_adapter(a: &wgpu::Adapter) -> Value {
    let info = a.get_info();
    let limits = a.limits();
    json!({
        "nombre": info.name,
        "backend": format!("{:?}", info.backend),
        "tipo": format!("{:?}", info.device_type),
        "driver": format!("{} {}", info.driver, info.driver_info),
        "max_buffer_size_mb": mb(limits.max_buffer_size),
        "max_texture_dimension_2d": limits.max_texture_dimension_2d,
        "max_storage_buffer_binding_size_mb": mb(limits.max_storage_buffer_binding_size),
    })
}

impl Gpu {
    fn instance() -> wgpu::Instance {
        let mut descriptor = wgpu::InstanceDescriptor::new_without_display_handle();
        descriptor.backends = wgpu::Backends::all();
        descriptor.backend_options.dx12.shader_compiler = wgpu::Dx12Compiler::Fxc;
        wgpu::Instance::new(descriptor)
    }

    /// The adapter Rune takes for offscreen work (low power), or the one named: `fallback` asks
    /// wgpu for its software adapter, any other text matches part of the adapter name.
    fn new(wanted: Option<&str>) -> Result<Gpu, String> {
        let instance = Gpu::instance();
        let adapter = match wanted {
            Some("fallback") => {
                pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                    force_fallback_adapter: true,
                    ..Default::default()
                }))
                .map_err(|e| format!("sin adaptador por software: {e}"))?
            }
            Some(name) => {
                let name = name.to_lowercase();
                pollster::block_on(instance.enumerate_adapters(wgpu::Backends::all()))
                    .into_iter()
                    .find(|a| a.get_info().name.to_lowercase().contains(&name))
                    .ok_or_else(|| format!("ningún adaptador se llama «{name}»"))?
            }
            None => pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::LowPower,
                ..Default::default()
            }))
            .map_err(|e| format!("sin adaptador: {e}"))?,
        };
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("banco-terreno"),
            required_limits: rune_limits(&adapter),
            memory_hints: wgpu::MemoryHints::MemoryUsage,
            ..Default::default()
        }))
        .map_err(|e| format!("sin dispositivo: {e}"))?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("banco-terreno-destino"),
            size: wgpu::Extent3d {
                width: TARGET_SIZE.0,
                height: TARGET_SIZE.1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            view_formats: &[],
        });
        let target = texture.create_view(&Default::default());
        Ok(Gpu {
            adapter,
            device,
            queue,
            format,
            target,
        })
    }

    fn describe(&self) -> Value {
        describe_adapter(&self.adapter)
    }

    fn wait(&self) -> Result<(), String> {
        self.device
            .poll(wgpu::PollType::Wait {
                submission_index: None,
                timeout: None,
            })
            .map(|_| ())
            .map_err(|e| e.to_string())
    }

    /// One frame of the depth pass, waited for: the time includes the GPU's work.
    fn frame(
        &self,
        compositor: &mut crate::gpu3d::Compositor3d,
        geom: &crate::gpu3d::Geometry,
    ) -> Result<(), String> {
        compositor.upload_plan(&self.device, &self.queue, &geom.plan);
        compositor.prepare_works_window(
            &self.device,
            &self.queue,
            geom.works_window.as_ref(),
            geom.works_style,
        );
        compositor.prepare_terrain(
            &self.device,
            &self.queue,
            geom.terrain.as_ref(),
            geom.lod_view.as_ref(),
            geom.z_scale,
            geom.surface_budget(),
            geom.visible_surfaces(),
            &geom.terrain_look,
        );
        compositor.prepare_surfaces(
            &self.device,
            &self.queue,
            geom.surfaces_of.as_ref(),
            &geom.other_surfaces,
            geom.lod_view.as_ref(),
            geom.z_scale,
            geom.surface_budget(),
            geom.visible_surfaces(),
            &geom.terrain_look,
        );
        let snap = geom.take(geom.generation);
        compositor.prepare_contours(&self.device, &self.queue, &snap);
        compositor.prepare_photo(&self.device, &self.queue, &snap);
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("banco-terreno"),
            });
        compositor.draw_scene(
            &self.queue,
            &mut encoder,
            &self.target,
            [0, 0, TARGET_SIZE.0, TARGET_SIZE.1],
            &geom.view(),
            &geom.plan,
        );
        self.queue.submit([encoder.finish()]);
        self.wait()
    }
}

/// The limits Rune asks for (`render.rs`, `device_on`): wgpu's defaults with the adapter's texture
/// sizes, so `max_buffer_size` stays at wgpu's 256 MB whatever the adapter offers.
fn rune_limits(adapter: &wgpu::Adapter) -> wgpu::Limits {
    let limits = adapter.limits();
    let base = if limits.max_inter_stage_shader_variables
        < wgpu::Limits::default().max_inter_stage_shader_variables
        || limits.max_color_attachments < wgpu::Limits::default().max_color_attachments
        || limits.max_compute_workgroup_storage_size
            < wgpu::Limits::default().max_compute_workgroup_storage_size
    {
        wgpu::Limits::downlevel_defaults()
    } else {
        wgpu::Limits::default()
    };
    base.using_resolution(limits.clone())
        .using_alignment(limits)
}

// ---------------------------------------------------------------------------------------------
// Orchestrator

/// One child run: its report, or why it did not finish.
struct Outcome {
    report: Option<Value>,
    failure: Option<String>,
    wall_ms: f64,
    peak_mb: f64,
}

impl Outcome {
    fn json(&self, stage: &str, size: &str) -> Value {
        let mut v = self.report.clone().unwrap_or_else(|| json!({}));
        v["etapa"] = json!(stage);
        v["tamano"] = json!(size);
        v["proceso_ms"] = json!(self.wall_ms);
        v["proceso_ram_pico_mb"] = json!(self.peak_mb);
        if let Some(f) = &self.failure {
            v["no_termina"] = json!(f);
        }
        v
    }
}

fn run_child(o: &Options, args: &[&str]) -> Outcome {
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return not_started(e),
    };
    let mut cmd = Command::new(exe);
    cmd.args(args)
        .arg("--salida")
        .arg(&o.out)
        .arg("--frames")
        .arg(o.frames.to_string())
        .arg("--obras-visibles")
        .arg(o.works.name())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if let Some(m) = o.contours_m {
        cmd.arg("--curvas").arg(m.to_string());
    }
    if let Some(m) = o.density_m {
        cmd.arg("--densidad").arg(m.to_string());
    }
    match o.input {
        TerrainInput::Survey => {}
        TerrainInput::Las => {
            cmd.arg("--entrada").arg("las");
        }
        TerrainInput::Grid => {
            cmd.arg("--entrada").arg("malla");
        }
    }
    run_watched(cmd, o.time_cap, o.memory_cap_mb)
}

fn not_started(why: impl std::fmt::Display) -> Outcome {
    Outcome {
        report: None,
        failure: Some(format!("no arranca: {why}")),
        wall_ms: 0.0,
        peak_mb: 0.0,
    }
}

/// Runs `cmd` and kills it past the time or memory cap. Stdout is read on a thread so a chatty
/// child never blocks on a full pipe.
fn run_watched(mut cmd: Command, time_cap: Duration, memory_cap_mb: f64) -> Outcome {
    let start = Instant::now();
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return not_started(e),
    };
    let (Some(stdout), Some(stderr)) = (child.stdout.take(), child.stderr.take()) else {
        let _ = child.kill();
        return not_started("sin salida estándar que leer");
    };
    let reader = std::thread::spawn(move || {
        BufReader::new(stdout)
            .lines()
            .map_while(Result::ok)
            .filter_map(|l| l.strip_prefix("BANCO ").map(str::to_string))
            .last()
    });
    let errors = std::thread::spawn(move || {
        BufReader::new(stderr)
            .lines()
            .map_while(Result::ok)
            .filter(|l| !l.trim().is_empty())
            .collect::<Vec<_>>()
    });
    let mut peak = 0.0f64;
    let mut failure = None;
    let status = loop {
        let now = memory::of_child_mb(&child);
        peak = peak.max(now);
        if let Ok(Some(status)) = child.try_wait() {
            break Some(status);
        }
        if now > memory_cap_mb {
            failure = Some(format!(
                "no termina: pasa de {:.1} GB de RAM",
                memory_cap_mb / 1024.0
            ));
        } else if start.elapsed() > time_cap {
            failure = Some(format!("no termina: pasa de {} s", time_cap.as_secs()));
        }
        if failure.is_some() {
            let _ = child.kill();
            let _ = child.wait();
            break None;
        }
        std::thread::sleep(Duration::from_millis(25));
    };
    peak = peak.max(memory::of_child_mb(&child));
    let wall_ms = ms(start);
    let line = reader.join().ok().flatten();
    let stderr_lines = errors.join().unwrap_or_default();
    let last_error = stderr_lines.last().cloned();
    let report = line
        .and_then(|l| serde_json::from_str::<Value>(&l).ok())
        .or_else(|| rune_timings(&stderr_lines));
    if failure.is_none() && (report.is_none() || status.is_some_and(|s| !s.success())) {
        failure = Some(format!(
            "falla: {}",
            last_error.unwrap_or_else(|| "sin informe".into())
        ));
    }
    Outcome {
        report,
        failure,
        wall_ms,
        peak_mb: peak,
    }
}

/// What Rune itself prints for a `--snap` run: «gpu init N ms, first frame M ms».
fn rune_timings(stderr: &[String]) -> Option<Value> {
    let after = |line: &str, key: &str| -> Option<f64> {
        let rest = &line[line.find(key)? + key.len()..];
        rest.split_whitespace().next()?.parse().ok()
    };
    let line = stderr.iter().find(|l| l.contains("first frame"))?;
    Some(json!({
        "rune_gpu_init_ms": after(line, "gpu init "),
        "rune_primer_frame_ms": after(line, "first frame "),
    }))
}

/// Every stage of every size, then the table.
fn orchestrate(o: &Options) -> i32 {
    if let Err(e) = std::fs::create_dir_all(&o.out) {
        eprintln!("no se puede crear {}: {e}", o.out.display());
        return 1;
    }
    let mut rows: Vec<Value> = Vec::new();
    let mut log = |row: Value| {
        eprintln!("{row}");
        rows.push(row);
    };
    log(run_child(o, &["--banco-terreno", "adaptadores"]).json("adaptadores", "-"));
    for &size in &o.sizes_m {
        let points = (size * 1_000_000.0).round() as usize;
        let label = size_label(points);
        let points_arg = points.to_string();
        let stage = |name: &str| run_child(o, &["--banco-terreno", name, "--puntos", &points_arg]);

        let generated = stage("generar");
        log(generated.json("generar", &label));
        log(stage("tin").json("tin", &label));
        let imported = if generated.failure.is_none() {
            stage("importar")
        } else {
            Outcome {
                report: None,
                failure: Some("sin archivo de terreno".into()),
                wall_ms: 0.0,
                peak_mb: 0.0,
            }
        };
        log(imported.json("importar", &label));
        let mut have_project = imported.failure.is_none();
        if !have_project {
            let assembled = stage("armar");
            have_project = assembled.failure.is_none();
            log(assembled.json("armar", &label));
        }
        // Without a project file (or one the app refuses) these stages build it in memory.
        let opened = stage("abrir");
        let app_opens = have_project
            && opened
                .report
                .as_ref()
                .is_some_and(|r| r["no_abre"].is_null());
        log(opened.json("abrir-1", &label));
        log(stage("abrir").json("abrir-2", &label));
        log(stage("gpu").json("gpu", &label));
        if app_opens {
            log(app_snapshot(o, points, false).json("app-pintor", &label));
            log(app_snapshot(o, points, true).json("app-gpu3d", &label));
        }
        if size <= 1.0 {
            let warp = run_child(
                o,
                &[
                    "--banco-terreno",
                    "gpu",
                    "--puntos",
                    &points_arg,
                    "--adaptador",
                    "fallback",
                ],
            );
            log(warp.json("gpu-software", &label));
        }
        // `--tambien nvidia`: the same 3D stage on another adapter (any GPU the user may have).
        if let Some(other) = &o.also_adapter {
            let run = run_child(
                o,
                &[
                    "--banco-terreno",
                    "gpu",
                    "--puntos",
                    &points_arg,
                    "--adaptador",
                    other,
                ],
            );
            log(run.json(&format!("gpu-{other}"), &label));
        }
    }
    let path = o.out.join("resultados.json");
    let text = serde_json::to_string_pretty(&rows).unwrap_or_default();
    if let Err(e) = std::fs::write(&path, text) {
        eprintln!("no se pudo escribir {}: {e}", path.display());
    }
    print_table(&rows);
    0
}

/// The real app, whole process: open the project and write one captured frame (`--snap`).
fn app_snapshot(o: &Options, points: usize, gpu3d: bool) -> Outcome {
    let sized = Options {
        points,
        sizes_m: Vec::new(),
        out: o.out.clone(),
        frames: o.frames,
        adapter: None,
        also_adapter: None,
        time_cap: o.time_cap,
        memory_cap_mb: o.memory_cap_mb,
        works: o.works,
        contours_m: o.contours_m,
        density_m: o.density_m,
        photo_px: o.photo_px,
        without_photo: o.without_photo,
        second_surface: o.second_surface,
        smoothing: o.smoothing,
        project: o.project.clone(),
        closer: o.closer,
        input: o.input,
    };
    let exe = match std::env::current_exe() {
        Ok(exe) => exe,
        Err(e) => return not_started(e),
    };
    let mut cmd = Command::new(exe);
    let png = o.out.join(format!(
        "captura-{}-{}.png",
        sized.label(),
        if gpu3d { "gpu3d" } else { "pintor" }
    ));
    let _ = std::fs::remove_file(&png);
    cmd.env("REDES_PROJECT", sized.project_path())
        .arg("--snap")
        .arg(&png)
        .arg("--scene")
        .arg("iso")
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    // The GPU view is the default (F21-11); the painter is asked for.
    if !gpu3d {
        cmd.arg("--cpu");
    }
    // `--adaptador` names the adapter Rune takes in the app too (`fallback`: WARP).
    if let Some(name) = o.adapter.as_deref() {
        let name = if name == "fallback" {
            "Microsoft Basic Render"
        } else {
            name
        };
        cmd.env("WGPU_ADAPTER_NAME", name);
    }
    let mut outcome = run_watched(cmd, o.time_cap, o.memory_cap_mb);
    let killed = outcome
        .failure
        .as_deref()
        .is_some_and(|f| f.starts_with("no termina"));
    if !killed {
        outcome.failure = (!png.is_file()).then(|| "falla: no escribió la captura".into());
    }
    outcome
}

fn print_table(rows: &[Value]) {
    let mut by_size: BTreeMap<String, Vec<&Value>> = BTreeMap::new();
    for r in rows {
        by_size
            .entry(r["tamano"].as_str().unwrap_or("-").to_string())
            .or_default()
            .push(r);
    }
    println!("| Tamaño | Etapa | Proceso (ms) | RAM pico (MB) | Cifras |");
    println!("|---|---|---:|---:|---|");
    for (size, rows) in by_size {
        for r in rows {
            let mut figures = r.as_object().cloned().unwrap_or_default();
            for k in ["etapa", "tamano", "proceso_ms", "proceso_ram_pico_mb"] {
                figures.remove(k);
            }
            println!(
                "| {size} | {} | {:.0} | {:.0} | {} |",
                r["etapa"].as_str().unwrap_or("?"),
                r["proceso_ms"].as_f64().unwrap_or(0.0),
                r["proceso_ram_pico_mb"].as_f64().unwrap_or(0.0),
                Value::Object(figures)
            );
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Process memory (Windows: working set and commit, whichever is larger)

mod memory {
    #[cfg(windows)]
    mod sys {
        use std::ffi::c_void;

        #[repr(C)]
        #[derive(Default)]
        pub struct ProcessMemoryCounters {
            pub cb: u32,
            pub page_fault_count: u32,
            pub peak_working_set_size: usize,
            pub working_set_size: usize,
            pub quota_peak_paged_pool_usage: usize,
            pub quota_paged_pool_usage: usize,
            pub quota_peak_non_paged_pool_usage: usize,
            pub quota_non_paged_pool_usage: usize,
            pub pagefile_usage: usize,
            pub peak_pagefile_usage: usize,
        }

        #[link(name = "kernel32")]
        unsafe extern "system" {
            fn K32GetProcessMemoryInfo(
                process: *mut c_void,
                counters: *mut ProcessMemoryCounters,
                cb: u32,
            ) -> i32;
            fn GetCurrentProcess() -> *mut c_void;
        }

        pub fn counters(process: *mut c_void) -> Option<ProcessMemoryCounters> {
            let mut c = ProcessMemoryCounters {
                cb: std::mem::size_of::<ProcessMemoryCounters>() as u32,
                ..Default::default()
            };
            // SAFETY: `c` is a valid, sized PROCESS_MEMORY_COUNTERS and `process` a live handle.
            let ok = unsafe { K32GetProcessMemoryInfo(process, &mut c, c.cb) };
            (ok != 0).then_some(c)
        }

        pub fn current() -> *mut c_void {
            // SAFETY: a pseudo-handle, always valid.
            unsafe { GetCurrentProcess() }
        }
    }

    const MB: f64 = 1024.0 * 1024.0;

    /// Peak of this process: working set or committed memory, whichever is larger.
    pub fn peak_mb() -> f64 {
        #[cfg(windows)]
        {
            sys::counters(sys::current()).map_or(0.0, |c| {
                c.peak_working_set_size.max(c.peak_pagefile_usage) as f64 / MB
            })
        }
        #[cfg(not(windows))]
        {
            0.0
        }
    }

    /// Current memory of this process: working set or committed memory, whichever is larger.
    pub fn now_mb() -> f64 {
        #[cfg(windows)]
        {
            sys::counters(sys::current()).map_or(0.0, |c| {
                c.working_set_size.max(c.pagefile_usage) as f64 / MB
            })
        }
        #[cfg(not(windows))]
        {
            0.0
        }
    }

    /// Current memory of a child: working set or committed memory, whichever is larger.
    pub fn of_child_mb(child: &std::process::Child) -> f64 {
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            sys::counters(child.as_raw_handle()).map_or(0.0, |c| {
                c.working_set_size.max(c.pagefile_usage) as f64 / MB
            })
        }
        #[cfg(not(windows))]
        {
            let _ = child;
            0.0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_median_and_p95_of_the_frames() {
        let (median, p95) = median_p95((1..=100).map(f64::from).collect());
        assert_eq!(median, 51.0);
        assert_eq!(p95, 95.0);
    }

    #[test]
    fn sizes_are_labelled_in_millions_or_thousands() {
        assert_eq!(size_label(5_000_000), "5M");
        assert_eq!(size_label(200_000), "200k");
    }
}
