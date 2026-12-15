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
