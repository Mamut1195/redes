//! Presupuesto de frame: la reconstrucción de la escena no puede degradarse sin que se note.
//!
//! En depuración el pintor es ~10 veces más lento que en release, así que el umbral es holgado a
//! propósito: sirve de trinquete contra regresiones grandes, no de medida de rendimiento fina.

use std::time::Instant;

use redes_core::model::Project;
use redes_core::view::{Camera, Layers, Opciones, build_opts};

fn p95(mut muestras: Vec<f64>) -> f64 {
    muestras.sort_by(f64::total_cmp);
    let i = ((muestras.len() as f64 * 0.95).ceil() as usize).saturating_sub(1);
    muestras[i.min(muestras.len() - 1)]
}

fn mide(p: &Project, cam: &Camera, opts: Opciones, repeticiones: usize) -> (f64, f64) {
    let mut tiempos = Vec::new();
    for _ in 0..repeticiones {
        let t0 = Instant::now();
        let escena = build_opts(p, p.terrain.as_ref(), cam, Layers::default(), None, &opts);
        std::hint::black_box(&escena);
        tiempos.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let p50 = {
        let mut t = tiempos.clone();
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    };
    (p50, p95(tiempos))
}

#[test]
fn la_ciudad_y_el_corte_caben_en_el_presupuesto() {
    let p = redes_core::demo_city::ciudad();
    let mut cam = Camera::default();
    cam.viewport = [900.0, 600.0];
    cam.fit(&p);

    let (p50_c, p95_c) = mide(&p, &cam, Opciones::default(), 15);
    let (p50_x, p95_x) = mide(
        &p,
        &cam,
        Opciones {
            corte_x: Some(320.0),
            ..Opciones::default()
        },
        15,
    );

    println!("ciudad: p50 {p50_c:.1} ms, p95 {p95_c:.1} ms");
    println!("corte:  p50 {p50_x:.1} ms, p95 {p95_x:.1} ms");

    assert!(p95_c < 800.0, "la ciudad tardó {p95_c:.1} ms (p95)");
    assert!(p95_x < 800.0, "el corte tardó {p95_x:.1} ms (p95)");
    // El corte no puede costar más de tres veces la escena completa: si pasa, algo se ha roto.
    assert!(
        p95_x < p95_c * 3.0 + 50.0,
        "el corte cuesta {p95_x:.1} ms frente a {p95_c:.1} ms de la ciudad"
    );
}

/// Terrain bench budgets, ~3× what was measured after F21-06 part A on 01/12/2026 (docs/21
/// §4.15; GPU bytes, being deterministic, +10 %): a slower TIN, `z_at`, profile, pyramid or painter
/// scene fails here before it reaches a user. `display_ms` is building the pyramid plus cutting the
/// painter's copy from it.
struct TerrainBudget {
    tin_ms: f64,
    z_at_us: f64,
    profile_ms: f64,
    display_ms: f64,
    painter_ms: f64,
    /// GPU bytes the 3D scene asks for, in MB: deterministic, so the margin is small.
    gpu_mb: f64,
}

/// Measured: TIN 1.1 s, `z_at` 0.7 µs (36 before F21-06), profile 1.5 ms (37), pyramid and copy
/// 218 ms, painter 14 ms, 262 MB.
const TERRAIN_1M_RELEASE: TerrainBudget = TerrainBudget {
    tin_ms: 3_500.0,
    z_at_us: 3.0,
    profile_ms: 10.0,
    display_ms: 700.0,
    painter_ms: 45.0,
    gpu_mb: 290.0,
};

/// Measured: TIN 13 s, `z_at` 1.7 µs, profile 4.7 ms, pyramid and copy 3.1 s, painter 83 ms.
const TERRAIN_1M_DEBUG: TerrainBudget = TerrainBudget {
    tin_ms: 40_000.0,
    z_at_us: 6.0,
    profile_ms: 20.0,
    display_ms: 9_500.0,
    painter_ms: 250.0,
    gpu_mb: 290.0,
};

/// Measured: TIN 6.6 s, `z_at` 0.7 µs (190 before), profile 1.9 ms (240), pyramid and copy
/// 781 ms, painter 13 ms, 1 177 MB (the 3D pass still uploads the whole TIN: F21-06 part B).
const TERRAIN_5M_RELEASE: TerrainBudget = TerrainBudget {
    tin_ms: 17_000.0,
    z_at_us: 3.0,
    profile_ms: 10.0,
    display_ms: 2_500.0,
    painter_ms: 45.0,
    gpu_mb: 1_300.0,
};

/// Measures of the terrain bench for a survey of `points` points with the 20k-link network.
#[derive(Debug)]
struct TerrainFigures {
    tin_ms: f64,
    z_at_us: f64,
    profile_ms: f64,
    display_ms: f64,
    painter_ms: f64,
    gpu_mb: f64,
}

fn measure_terrain(points: usize) -> TerrainFigures {
    use redes_core::demo_terrain::{self, BENCH_SEED};
    use redes_core::terrain::{Terrain, VerticalDatum};

    let plan = std::env::temp_dir().join(format!(
        "redes-banco-terreno-red-{points}-{}.json",
        std::process::id()
    ));
    std::fs::write(&plan, demo_terrain::bench_network_plan(20_000)).unwrap();
    let mut p = Project::new("Banco terreno", demo_terrain::SITE_CRS);
    redes_core::ingest::import_plan(&mut p, &plan).expect("imports the network");
    let _ = std::fs::remove_file(&plan);

    let input = demo_terrain::bench_survey(points, BENCH_SEED).tin_input();
    let t0 = Instant::now();
    let terrain = Terrain::triangulate("banco", 32717, VerticalDatum::Egm2008, input)
        .expect("the bench breaklines do not cross");
    let tin_ms = ms(t0);

    let queries = demo_terrain::query_points(20_000, BENCH_SEED);
    let t0 = Instant::now();
    let hits = queries
        .iter()
        .filter(|q| terrain.z_at(**q).is_some())
        .count();
    let z_at_us = t0.elapsed().as_secs_f64() * 1e6 / queries.len() as f64;
    assert_eq!(hits, queries.len(), "every query falls on the site");

    // The painter's copy (F21-06): build the pyramid and cut it at the app's 30 000 triangles.
    let t0 = Instant::now();
    let display = terrain.ensure_pyramid().display_terrain(&terrain, 30_000);
    let display_ms = ms(t0);

    p.terrain = Some(terrain);
    let t0 = Instant::now();
    redes_core::perfil::desde_tramos(&p, &demo_terrain::row_link_codes(50), 1.0)
        .expect("one row of the comb is a profile");
    let profile_ms = ms(t0);

    let mut cam = Camera {
        viewport: [742.0, 714.0],
        z_scale: 2.0,
        ..Camera::default()
    };
    cam.fit(&p);
    let mut painter = Vec::new();
    for _ in 0..5 {
        cam.orbit(72.0, 0.0);
        let t0 = Instant::now();
        let scene = build_opts(
            &p,
            Some(&display),
            &cam,
            Layers::default(),
            None,
            &Opciones::default(),
        );
        std::hint::black_box(&scene);
        painter.push(ms(t0));
    }
    painter.sort_by(f64::total_cmp);

    let scene = redes_core::scene3d::Scene::build(
        &p,
        Layers::default(),
        &[],
        &mut redes_core::mallas::CachePiezas::default(),
        redes_core::scene3d::GPU_BUDGET,
    );
    TerrainFigures {
        tin_ms,
        z_at_us,
        profile_ms,
        display_ms,
        painter_ms: painter[painter.len() / 2],
        gpu_mb: scene.requested_bytes as f64 / (1024.0 * 1024.0),
    }
}

fn over_budget(f: &TerrainFigures, b: &TerrainBudget) -> Vec<String> {
    [
        ("TIN", f.tin_ms, b.tin_ms, "ms"),
        ("z_at", f.z_at_us, b.z_at_us, "µs"),
        ("perfil", f.profile_ms, b.profile_ms, "ms"),
        (
            "pirámide y copia del pintor",
            f.display_ms,
            b.display_ms,
            "ms",
        ),
        ("pintor", f.painter_ms, b.painter_ms, "ms"),
        ("GPU pedida", f.gpu_mb, b.gpu_mb, "MB"),
    ]
    .iter()
    .filter(|(_, value, max, _)| value > max)
    .map(|(what, value, max, unit)| {
        format!("{what} {value:.1} {unit} (presupuesto {max:.0} {unit})")
    })
    .collect()
}

fn ms(t0: Instant) -> f64 {
    t0.elapsed().as_secs_f64() * 1000.0
}

/// 1 M survey points with breaklines, peaks and uneven density under the 20k-link network: the
/// size CI runs (F21-00). The 5 M and 20 M figures come from `terreno_grande` and the app bench.
#[test]
fn el_terreno_de_1m_cabe_en_el_presupuesto() {
    let f = measure_terrain(1_000_000);
    let (profile, budget) = if cfg!(debug_assertions) {
        ("depuración", &TERRAIN_1M_DEBUG)
    } else {
        ("release", &TERRAIN_1M_RELEASE)
    };
    println!("terreno 1M ({profile}): {f:.1?}");
    let over = over_budget(&f, budget);
    assert!(
        over.is_empty(),
        "terreno 1M ({profile}): {}",
        over.join("; ")
    );
}

/// 5 M points (or `REDES_BANCO_TERRENO_PUNTOS`), release only: about 3 GB of RAM and a minute.
/// `cargo test --release -p redes-core --test rendimiento -- --ignored --nocapture`.
#[test]
#[ignore]
fn terreno_grande() {
    let points = std::env::var("REDES_BANCO_TERRENO_PUNTOS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5_000_000);
    let f = measure_terrain(points);
    println!("terreno {points} puntos: {f:.1?}");
    if points == 5_000_000 && !cfg!(debug_assertions) {
        let over = over_budget(&f, &TERRAIN_5M_RELEASE);
        assert!(over.is_empty(), "terreno 5M: {}", over.join("; "));
    }
}

#[test]
fn el_catalogo_completo_se_construye_rapido() {
    let p = redes_core::demo_catalog::catalogo_completo();
    let mut cam = Camera::default();
    cam.viewport = [900.0, 600.0];
    cam.fit(&p);
    let (p50, p95) = mide(&p, &cam, Opciones::default(), 10);
    println!("catálogo (46 familias): p50 {p50:.1} ms, p95 {p95:.1} ms");
    assert!(p95 < 800.0, "el catálogo tardó {p95:.1} ms (p95)");
}
