//! Banco con red sintética grande (F14-10, amplía el presupuesto de frame de F9-03).
//!
//! Una red en peine de 20 000 tramos (`comun::plan_sintetico`, sin azar: reproducible) se importa,
//! se dibuja, se guarda, se abre y se reimporta, y cada fase tiene un umbral. Un recorrido lineal
//! por tramo (lo que había antes de F14-01) multiplica la escena por más de 10: el banco está para
//! que una regresión cuadrática ponga el CI en rojo.
//!
//! Dos comprobaciones:
//! - **umbral absoluto** por fase, ~5× lo medido en local (16 hilos, Windows 11) para que los
//!   runners de GitHub, más lentos y ruidosos, no den falsos rojos; dos juegos: release (el que
//!   vigila el CI, paso «Banco») y depuración (`cargo test --workspace`, `scripts/mutar.ps1`);
//! - **crecimiento** de la escena de 5k a 20k tramos (×3,9 objetos): lineal da ~×4 y cuadrático
//!   ~×15. No depende de lo rápida que sea la máquina, así que pilla la regresión aunque el
//!   runner sea lento.
//!
//! Cifras: `cargo test --release -p redes-core --test banco -- --include-ignored --nocapture`.

mod comun;

use std::collections::BTreeMap;

/// Umbrales en ms por fase.
struct Umbral {
    ingesta: f64,
    escena: f64,
    malla3d: f64,
    abrir: f64,
    reimportar: f64,
    /// One review command through `Sesion` with undo history (F15-14a).
    aplicar: f64,
}

const RELEASE: Umbral = Umbral {
    ingesta: 1_000.0,
    escena: 100.0,
    malla3d: MALLA3D_RELEASE,
    abrir: 600.0,
    reimportar: 2_000.0,
    aplicar: 250.0,
};

const DEPURACION: Umbral = Umbral {
    ingesta: 5_000.0,
    escena: 600.0,
    malla3d: MALLA3D_DEPURACION,
    abrir: 6_000.0,
    reimportar: 8_000.0,
    aplicar: 2_500.0,
};

/// Malla 3D (F14-05): armar la escena instanciada de 20k tramos, en ms.
const MALLA3D_RELEASE: f64 = 1_000.0;
const MALLA3D_DEPURACION: f64 = 20_000.0;

/// GPU bytes per object (vertices + indices + instances, over the pieces). With every manhole
/// copying its full mesh it was ~60 kB; 20k objects under the 512 MB budget need < 26 kB.
const GPU_BYTES_PER_OBJECT_MAX: f64 = 4_000.0;

/// Máximo de escena(20k) / escena(5k). Lineal ≈ 4, cuadrático ≈ 15.
const CRECIMIENTO_MAX: f64 = 8.0;

fn pasadas(t: &BTreeMap<&'static str, f64>, u: &Umbral) -> Vec<String> {
    [
        ("ingesta", u.ingesta),
        ("escena", u.escena),
        ("malla3d", u.malla3d),
        ("abrir", u.abrir),
        ("reimportar", u.reimportar),
        ("aplicar", u.aplicar),
    ]
    .iter()
    .filter(|(fase, max)| t[fase] >= *max)
    .map(|(fase, max)| format!("{fase} {:.0} ms (umbral {max:.0} ms)", t[fase]))
    .collect()
}

/// 20 000 tramos dentro del umbral: importa, dibuja, abre y reimporta sin recorridos cuadráticos.
#[test]
fn banco_20k_tramos_dentro_del_umbral() {
    let (t, gpu) = comun::banco(20_000);
    let red_5k = comun::proyecto(5_000);
    let escena_5k = comun::escena_ms(&red_5k, 9);
    let malla_5k_mb = comun::gpu_scene(&red_5k).gpu_bytes() as f64 / (1024.0 * 1024.0);
    let crecimiento = t["escena"] / escena_5k.max(0.01);
    let (perfil, umbral) = if cfg!(debug_assertions) {
        ("depuración", &DEPURACION)
    } else {
        ("release", &RELEASE)
    };
    println!("20k tramos ({perfil}): {t:.1?}; escena 5k {escena_5k:.1} ms, ×{crecimiento:.1}");
    println!("malla 3D de 20k tramos: {gpu:.1?}; de 5k: {malla_5k_mb:.1} MB");

    let mut fallos = pasadas(&t, umbral);
    if gpu.bytes_per_object > GPU_BYTES_PER_OBJECT_MAX {
        fallos.push(format!(
            "la malla 3D pide {:.0} bytes por objeto (máximo {GPU_BYTES_PER_OBJECT_MAX})",
            gpu.bytes_per_object
        ));
    }
    if let Some(aviso) = &gpu.warning {
        fallos.push(format!("la malla 3D no cabe en el tope: {aviso}"));
    }
    if crecimiento >= CRECIMIENTO_MAX {
        fallos.push(format!(
            "la escena crece ×{crecimiento:.1} de 5k a 20k tramos (máximo ×{CRECIMIENTO_MAX})"
        ));
    }
    assert!(
        fallos.is_empty(),
        "el banco de 20k tramos ({perfil}) pasa del umbral: {}",
        fallos.join("; ")
    );
}

/// Paridad CLI–app, CA-29: what `objeto ver` and `proyecto historial --codigo` do after opening, in
/// ms, release and debug.
const FICHA_RELEASE: f64 = 100.0;
const FICHA_DEPURACION: f64 = 2_000.0;
/// The object the bench reads: a manhole mid-comb, and a link of its row.
const NODO_FICHA: &str = "PZ-50-100";
const TRAMO_FICHA: &str = "CL-50-100";
/// One journal entry in this many is a change of `NODO_FICHA`.
const CADA_CUANTAS_DEL_NODO: usize = 100;

/// The 20k comb saved with a journal of `entradas` observations, spread over its manholes, and
/// opened from the disk as the CLI opens it (with its code index).
fn comb_with_journal(entradas: usize) -> redes_core::api::Project {
    use redes_core::api::{self, Comando, JournalEntry};
    let mut p = comun::proyecto(20_000);
    let manholes: Vec<String> = p
        .nodes
        .iter()
        .filter(|n| n.code != NODO_FICHA)
        .map(|n| n.code.clone())
        .collect();
    p.journal = (0..entradas)
        .map(|i| JournalEntry {
            revision: i as u64 + 1,
            command: Comando::Observar {
                codigo: if i % CADA_CUANTAS_DEL_NODO == 0 {
                    NODO_FICHA.to_string()
                } else {
                    manholes[i % manholes.len()].clone()
                },
                texto: format!("observación {i}"),
                ubicacion: None,
            },
            usuario: None,
            cuando: Some("2026-12-17T10:00:00Z".into()),
        })
        .collect();
    p.revision = entradas as u64;
    let ruta = comun::temporal("ficha-20k.redes");
    api::guardar(&p, &ruta).expect("guarda");
    let abierto = api::abrir(&ruta).expect("abre");
    let _ = std::fs::remove_file(&ruta);
    abierto
}

fn mediana_ms(veces: usize, mut f: impl FnMut()) -> f64 {
    let mut t: Vec<f64> = (0..veces)
        .map(|_| {
            let t0 = std::time::Instant::now();
            f();
            t0.elapsed().as_secs_f64() * 1000.0
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

/// CA-29 (Paridad CLI–app): on the 20k comb with a journal of 20 000 entries, the card of a node
/// and of a link and the whole history of a code, as the CLI builds them after opening, each in
/// 100 ms (release). Median of 9. The whole command, open included, is timed on the binary by
/// `redes-cli`'s `tests/banco_lectura.rs`.
#[test]
fn banco_ficha_e_historial_20k() {
    use redes_core::api::inspector::{CardContext, object_card, typed_code_history};
    let p = comb_with_journal(20_000);
    let ctx = CardContext {
        sheets_dir: None,
        density_max_edge_m: None,
    };
    let card = |code: &str| {
        let card = object_card(&p, None, code, &ctx).expect("the object");
        std::hint::black_box(card);
    };
    let mut t = BTreeMap::new();
    t.insert("ficha nodo", mediana_ms(9, || card(NODO_FICHA)));
    t.insert("ficha tramo", mediana_ms(9, || card(TRAMO_FICHA)));
    t.insert(
        "historial",
        mediana_ms(9, || {
            let (_, entries) = typed_code_history(&p, &NODO_FICHA.to_lowercase());
            assert_eq!(entries.len(), 20_000 / CADA_CUANTAS_DEL_NODO);
        }),
    );
    let (perfil, umbral) = if cfg!(debug_assertions) {
        ("depuración", FICHA_DEPURACION)
    } else {
        ("release", FICHA_RELEASE)
    };
    println!("20k tramos, journal de 20 000 ({perfil}), después de abrir: {t:.2?}");
    let fallos: Vec<String> = t
        .iter()
        .filter(|(_, ms)| **ms > umbral)
        .map(|(fase, ms)| format!("{fase} {ms:.1} ms"))
        .collect();
    assert!(
        fallos.is_empty(),
        "CA-29 ({perfil}): pasan de {umbral:.0} ms: {}",
        fallos.join("; ")
    );
}

/// Paridad CLI–app (ticket 02 left it to the 11): the survey's density at a manhole of the 20k
/// comb lying on a terrain of `REDES_BANCO_PUNTOS` points (5 M by default), alone and inside the
/// card. Run by hand in release:
/// `cargo test --release -p redes-core --test banco banco_densidad_en_un_punto -- --ignored --nocapture`.
#[test]
#[ignore]
fn banco_densidad_en_un_punto() {
    use redes_core::api::demos::{BENCH_SEED, bench_network_plan, bench_survey};
    use redes_core::api::inspector::{CardContext, object_card};
    use redes_core::api::terreno::{Terrain, VerticalDatum};
    let puntos: usize = std::env::var("REDES_BANCO_PUNTOS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(5_000_000);
    let ruta = comun::temporal("plan-densidad.json");
    std::fs::write(&ruta, bench_network_plan(20_000)).unwrap();
    let mut p = redes_core::api::Project::new("Sintetica", "EPSG:32717");
    redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &ruta)
        .expect("importa");
    let _ = std::fs::remove_file(&ruta);
    let t0 = std::time::Instant::now();
    let survey = bench_survey(puntos, BENCH_SEED);
    let terrain = Terrain::triangulate("banco", VerticalDatum::Egm2008, survey.tin_input())
        .expect("triangulates");
    let tin_ms = t0.elapsed().as_secs_f64() * 1000.0;
    println!(
        "terreno: {} puntos, {} triángulos (TIN en {tin_ms:.0} ms)",
        terrain.points.len(),
        terrain.tris.len()
    );
    p.terrain = Some(terrain);
    let edge = p.effective_terrain_look().density.max_edge_m;
    let at = p.node_by_code(NODO_FICHA).expect("the manhole").pos;
    let terrain = p.terrain.as_ref().unwrap();
    let mut densidad = None;
    let punto = mediana_ms(9, || {
        densidad = redes_core::terrain_quality::survey_density_at(terrain, p.origin, edge, at);
    });
    let ctx = CardContext {
        sheets_dir: None,
        density_max_edge_m: Some(edge),
    };
    let ficha = mediana_ms(9, || {
        std::hint::black_box(object_card(&p, None, NODO_FICHA, &ctx).expect("the manhole"));
    });
    println!(
        "densidad en {NODO_FICHA} ({densidad:?} pts/ha, lado {edge} m): {punto:.2} ms; ficha del nodo con densidad: {ficha:.2} ms (mediana de 9)"
    );
}

/// What a command through the session costs with a terrain of a million points beside the 20k
/// network (F15-14a, docs/25 §3.2): the copy of the project per `aplicar`. Run by hand in release.
#[test]
#[ignore]
fn banco_aplicar_con_terreno() {
    use redes_core::api::demos::{BENCH_SEED, bench_survey};
    use redes_core::api::terreno::{Terrain, VerticalDatum};
    let mut p = comun::proyecto(20_000);
    let survey = bench_survey(1_000_000, BENCH_SEED);
    let terrain = Terrain::triangulate("banco", VerticalDatum::Egm2008, survey.tin_input())
        .expect("triangulates");
    println!(
        "terreno: {} puntos, {} triángulos",
        terrain.points.len(),
        terrain.tris.len()
    );
    p.terrain = Some(terrain);
    let copia = comun::copy_ms(&p, 9);
    let aplicar = comun::apply_ms(p, 9);
    println!("20k tramos + 1 M puntos: copia {copia:.1} ms, aplicar {aplicar:.1} ms");
}

/// Cifras de 50 000 tramos (criterio de F14-01). Ignorada por defecto: se corre a mano en release.
#[test]
#[ignore]
fn banco_50k() {
    let (t, gpu) = comun::banco(50_000);
    println!("50k tramos: {t:.1?}; malla 3D {gpu:.1?}");
}

/// Guardar 50 000 tramos sin y con la comprobación de la revisión en disco (D147, C4): la segunda
/// toma el cerrojo del `.redes` y lee su cabecera antes de escribir. Mediana de 7 guardados de cada
/// uno, en ms. Se corre a mano en release:
/// `cargo test --release -p redes-core --test banco banco_guardar_con_revision -- --ignored --nocapture`.
#[test]
#[ignore]
fn banco_guardar_con_revision() {
    use redes_core::api::{self, DiskStorage};
    let p = comun::proyecto(50_000);
    let ruta = comun::temporal("guardar-50k.redes");
    api::guardar(&p, &ruta).expect("guarda");
    let mut plain = Vec::new();
    let mut checked = Vec::new();
    for _ in 0..7 {
        let t0 = std::time::Instant::now();
        api::guardar(&p, &ruta).expect("guarda");
        plain.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t0 = std::time::Instant::now();
        api::guardar_si_no_cambio(&DiskStorage, &p, &ruta, p.revision).expect("guarda");
        checked.push(t0.elapsed().as_secs_f64() * 1000.0);
    }
    let median = |mut t: Vec<f64>| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    };
    let (plain, checked) = (median(plain), median(checked));
    println!(
        "50k tramos: guardar {plain:.1} ms; guardar con revisión {checked:.1} ms (+{:.1} ms)",
        checked - plain
    );
}

/// Escribir el rescate al cerrar y guardar con un rescate vivo al lado (D148, C5), frente a guardar
/// el `.redes` sin rescate: 50 000 tramos sin archivos de terreno nuevos. Mediana de 7 de cada uno,
/// en ms. Se corre a mano en release:
/// `cargo test --release -p redes-core --test banco banco_rescate -- --ignored --nocapture`.
#[test]
#[ignore]
fn banco_rescate() {
    use redes_core::api;
    let p = comun::proyecto(50_000);
    let ruta = comun::temporal("rescate-50k.redes");
    api::guardar(&p, &ruta).expect("guarda");
    let _ = api::borrar_rescate(&ruta);
    let mut plain = Vec::new();
    let mut rescue = Vec::new();
    let mut beside = Vec::new();
    for _ in 0..7 {
        let t0 = std::time::Instant::now();
        api::guardar(&p, &ruta).expect("guarda");
        plain.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t0 = std::time::Instant::now();
        api::escribir_rescate(&p, &ruta, p.revision).expect("escribe el rescate");
        rescue.push(t0.elapsed().as_secs_f64() * 1000.0);
        let t0 = std::time::Instant::now();
        api::guardar(&p, &ruta).expect("guarda con el rescate al lado");
        beside.push(t0.elapsed().as_secs_f64() * 1000.0);
        api::borrar_rescate(&ruta).expect("borra el rescate");
    }
    let median = |mut t: Vec<f64>| {
        t.sort_by(f64::total_cmp);
        t[t.len() / 2]
    };
    let (plain, rescue, beside) = (median(plain), median(rescue), median(beside));
    println!(
        "50k tramos: guardar {plain:.1} ms; escribir el rescate {rescue:.1} ms; guardar con un rescate al lado {beside:.1} ms (+{:.1} ms)",
        beside - plain
    );
}

/// A grid of `rows` × `per_row` fallback unions DN 110, each row joined by 6 m pipes on their axis:
/// every pipe end lands on a fitting, so each one asks for the mouth of its leg (VR-05).
fn fittings_grid(rows: usize, per_row: usize) -> redes_core::model::Project {
    use redes_core::families::{Value, family};
    use redes_core::geom::{P2, P3};
    use redes_core::model::{
        DeclaredHeightReference, ElementId, EstadoObjeto, HeightReference, Link, Node, Project,
    };
    let mut p = Project::new("Accesorios", "EPSG:32717");
    let pipe_ty = family("agua.tuberia").unwrap().types[0].key.to_string();
    for row in 0..rows {
        let mut previous: Option<(ElementId, P2)> = None;
        for col in 0..per_row {
            let pos = P2::new(500_000.0 + col as f64 * 6.0, 9_800_000.0 + row as f64 * 6.0);
            let id = p
                .add_node(Node {
                    id: ElementId::new(0, 0),
                    family: "comun.accesorio".into(),
                    ty: "union".into(),
                    code: format!("U-{row}-{col}"),
                    pos,
                    z_terrain: 101.5,
                    z_rim: 101.5,
                    z_invert: 100.0,
                    attrs: [("diametro_nominal".to_string(), Value::Num(110.0))].into(),
                    datos: BTreeMap::new(),
                    modelo: None,
                    elemento: None,
                    estado: EstadoObjeto::Pendiente,
                    observaciones: Vec::new(),
                    deleted: false,
                    sin_dato: Vec::new(),
                })
                .unwrap();
            if let Some((from, at)) = previous {
                p.add_link(Link {
                    id: ElementId::new(0, 0),
                    family: "agua.tuberia".into(),
                    ty: pipe_ty.clone(),
                    code: format!("T-{row}-{col}"),
                    from,
                    to: id,
                    path: vec![P3::new(at.x, at.y, 100.0), P3::new(pos.x, pos.y, 100.0)],
                    d_mm: 110,
                    attrs: BTreeMap::new(),
                    datos: BTreeMap::new(),
                    estado: EstadoObjeto::Pendiente,
                    observaciones: Vec::new(),
                    deleted: false,
                    cota_solera_inicio: None,
                    cota_solera_fin: None,
                    sin_dato: Vec::new(),
                    modelo: None,
                    height_reference: Some(DeclaredHeightReference::new(
                        HeightReference::Eje,
                        "banco",
                    )),
                })
                .unwrap();
            }
            previous = Some((id, pos));
        }
    }
    p
}

/// Median of 5 GPU scenes and selection grids of `p`, in ms.
fn scene_and_selection_ms(p: &redes_core::model::Project) -> (f64, f64) {
    use redes_core::seleccion::RejillaSeleccion;
    use redes_core::view::Camera;
    let mut cam = Camera {
        viewport: [900.0, 600.0],
        ..Camera::default()
    };
    cam.fit(p);
    let scene = mediana_ms(5, || {
        std::hint::black_box(comun::gpu_scene(p));
    });
    let grid = mediana_ms(5, || {
        std::hint::black_box(RejillaSeleccion::nueva(p, &cam));
    });
    (scene, grid)
}

/// Armar la escena GPU de este tamaño, en ms (release): el tope de CA-04.
const ACCESORIOS_ESCENA_RELEASE: f64 = 1_000.0;
/// Armar la rejilla de selección (release): ~20× los 4,3 ms de antes del ticket 03 de VR-05.
const ACCESORIOS_REJILLA_RELEASE: f64 = 100.0;

/// VR-05 (ticket 03, H3 del adversario): 8 000 accesorios de respaldo y 7 920 tramos, cada extremo
/// recortado en la boca de su pata. Leer los tramos de un accesorio recorriendo todos los del
/// proyecto llevó la escena de 393 a 1 276 ms y la rejilla de selección de 4 a 294 ms; la escena de
/// 2 000 a 8 000 accesorios crece ~×4 si es lineal y ~×16 si es cuadrática.
#[test]
fn banco_8k_accesorios_sin_recorridos_cuadraticos() {
    let (scene_2k, grid_2k) = scene_and_selection_ms(&fittings_grid(20, 100));
    let (scene_8k, grid_8k) = scene_and_selection_ms(&fittings_grid(80, 100));
    let growth = scene_8k / scene_2k.max(0.01);
    let perfil = if cfg!(debug_assertions) {
        "depuración"
    } else {
        "release"
    };
    println!(
        "8 000 accesorios ({perfil}): escena {scene_8k:.1} ms, rejilla {grid_8k:.1} ms; 2 000: escena {scene_2k:.1} ms, rejilla {grid_2k:.1} ms; escena ×{growth:.1}"
    );
    let mut fallos = Vec::new();
    if growth >= CRECIMIENTO_MAX {
        fallos.push(format!(
            "la escena crece ×{growth:.1} (máximo ×{CRECIMIENTO_MAX})"
        ));
    }
    if !cfg!(debug_assertions) {
        if scene_8k >= ACCESORIOS_ESCENA_RELEASE {
            fallos.push(format!(
                "escena {scene_8k:.0} ms (tope {ACCESORIOS_ESCENA_RELEASE})"
            ));
        }
        if grid_8k >= ACCESORIOS_REJILLA_RELEASE {
            fallos.push(format!(
                "rejilla {grid_8k:.0} ms (tope {ACCESORIOS_REJILLA_RELEASE})"
            ));
        }
    }
    assert!(
        fallos.is_empty(),
        "8 000 accesorios ({perfil}): {}",
        fallos.join("; ")
    );
}

/// GPU memory the whole 3D scene may ask for: the budget of the view (`scene3d::GPU_BUDGET`).
const GPU_BUDGET_MB: f64 = 512.0;

/// Most the bent comb may take to build over the straight one (release): ×1.05 measured with
/// the joints counted without drawing them, ×3.2 when each was drawn to count it (ADV-04-01).
const QUEBRADA_SOBRE_RECTA_MAX: f64 = 1.5;

/// The 20k comb with every link laid as 11 straight stretches (10 inner vertices): along its chord,
/// or with the odd vertices moved 0.2 m aside in plan, so that each inner vertex turns (~7.6°).
fn comb_of_stretches(bent: bool) -> redes_core::model::Project {
    use redes_core::geom::P3;
    let mut p = comun::proyecto(20_000);
    for l in p.links.iter_mut().filter(|l| !l.deleted) {
        let (Some(&a), Some(&b)) = (l.path.first(), l.path.last()) else {
            continue;
        };
        let length = (b.x - a.x).hypot(b.y - a.y).max(1e-6);
        let aside = [-(b.y - a.y) / length, (b.x - a.x) / length];
        l.path = (0..=11)
            .map(|k| {
                let t = k as f64 / 11.0;
                let shift = if bent && k % 2 == 1 && k < 11 {
                    0.2
                } else {
                    0.0
                };
                P3::new(
                    a.x + (b.x - a.x) * t + aside[0] * shift,
                    a.y + (b.y - a.y) * t + aside[1] * shift,
                    a.z + (b.z - a.z) * t,
                )
            })
            .collect();
    }
    p
}

/// The GPU scene of one comb of stretches: build time (median of `times`), MB asked for, MB
/// uploaded, its warning, and the time to build the near pipes of every cell.
struct StretchScene {
    build_ms: f64,
    requested_mb: f64,
    uploaded_mb: f64,
    warning: Option<String>,
    near_ms: f64,
}

fn stretch_scene(p: &redes_core::model::Project, times: usize) -> StretchScene {
    let build_ms = mediana_ms(times, || {
        std::hint::black_box(comun::gpu_scene(p));
    });
    let scene = comun::gpu_scene(p);
    let t0 = std::time::Instant::now();
    for cell in 0..scene.batches.len() {
        std::hint::black_box(scene.near_mesh(cell));
    }
    let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
    StretchScene {
        build_ms,
        requested_mb: mb(scene.requested_bytes),
        uploaded_mb: mb(scene.gpu_bytes()),
        warning: scene.warning.clone(),
        near_ms: t0.elapsed().as_secs_f64() * 1e3,
    }
}

/// VR-05 (ticket 04, ADV-04-01): 20 000 links of 10 inner vertices that all turn fit the GPU
/// budget without a warning, as the same links laid straight do: the ball joints that cap the
/// turns live only in the near pipes a cell builds when the camera comes close, never in the
/// meshes the scene uploads. With a joint in the simple level the bent comb asked for 859 MB and
/// left 98 of its 272 meshes undrawn (`evidencia/04-adversario.md`).
#[test]
fn banco_20k_tramos_quebrados_caben_en_la_gpu() {
    let times = if cfg!(debug_assertions) { 1 } else { 3 };
    let straight = stretch_scene(&comb_of_stretches(false), times);
    let bent = stretch_scene(&comb_of_stretches(true), times);
    for (name, s) in [("recta", &straight), ("quebrada", &bent)] {
        println!(
            "20k tramos × 11 tramos rectos, {name}: armado {:.1} ms, GPU pedida {:.1} MB, subida {:.1} MB, aviso {:?}, near_mesh de todas las celdas {:.1} ms",
            s.build_ms, s.requested_mb, s.uploaded_mb, s.warning, s.near_ms
        );
    }
    let mut fallos = Vec::new();
    for (name, s) in [("recta", &straight), ("quebrada", &bent)] {
        if s.requested_mb > GPU_BUDGET_MB {
            fallos.push(format!(
                "la red {name} pide {:.1} MB de GPU (presupuesto {GPU_BUDGET_MB} MB)",
                s.requested_mb
            ));
        }
        if let Some(aviso) = &s.warning {
            fallos.push(format!("la red {name} no cabe: {aviso}"));
        }
    }
    let ratio = bent.build_ms / straight.build_ms.max(0.01);
    if !cfg!(debug_assertions) && ratio > QUEBRADA_SOBRE_RECTA_MAX {
        fallos.push(format!(
            "la red quebrada tarda ×{ratio:.2} lo de la recta en armarse (máximo ×{QUEBRADA_SOBRE_RECTA_MAX})"
        ));
    }
    assert!(fallos.is_empty(), "{}", fallos.join("; "));
}
