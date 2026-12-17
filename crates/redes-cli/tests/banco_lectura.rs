//! «Paridad CLI–app», CA-29: the new readings of the real binary on the bench's 20 000-link comb
//! (docs/21 §4.3) with a journal of 20 000 entries, timed from start to finish: `objeto ver` of a
//! node and of a link and `proyecto historial --codigo`, each in 1 000 ms. What each does after
//! opening is the core bench's `banco_ficha_e_historial_20k` (100 ms); here `proyecto historial
//! --limite 1`, which lists one entry, is the cost of starting and opening. Median of 7 runs.
//! Release only, by hand:
//! `cargo test --release -p redes-cli --test banco_lectura -- --ignored --nocapture`.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Instant;

use redes_core::api::demos::bench_network_plan;
use serde_json::{Value as Json, json};

const LINKS: usize = 20_000;
const JOURNAL: usize = 20_000;
const NODE: &str = "PZ-50-100";
const LINK: &str = "CL-50-100";
/// One journal entry in this many is a change of `NODE`.
const EVERY_NTH_IS_THE_NODE: usize = 100;
const RUNS: usize = 7;
const WHOLE_COMMAND_MS: f64 = 1_000.0;

fn redes(dir: &Path, args: &[&str]) -> (i32, Json) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .env_remove("APPDATA")
        .env_remove("REDES_JOURNAL_USUARIO")
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout);
    let envelope = serde_json::from_str(&stdout).unwrap_or(Json::Null);
    (out.status.code().unwrap_or(-1), envelope)
}

/// The comb imported by the binary, then its journal grown to `JOURNAL` observations spread over
/// its manholes, one in `EVERY_NTH_IS_THE_NODE` of `NODE`.
fn comb_with_journal() -> PathBuf {
    let dir = scratch_dir("banco-lectura");
    std::fs::write(dir.join("plan.json"), bench_network_plan(LINKS)).unwrap();
    let project = dir.join("peine.redes");
    let path = project.to_str().unwrap();
    for args in [
        vec![
            "proyecto",
            "nuevo",
            "--nombre",
            "peine",
            "--crs",
            "EPSG:32717",
            "--salida",
            path,
        ],
        vec!["-p", path, "importar", "plan", "--archivo", "plan.json"],
    ] {
        let (code, env) = redes(&dir, &args);
        assert_eq!(code, 0, "{args:?}: {env}");
    }
    let mut kept: Json = serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    let manholes: Vec<String> = kept["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .map(|n| n["code"].as_str().unwrap().to_string())
        .filter(|c| c != NODE)
        .collect();
    let base = kept["revision"].as_u64().unwrap();
    let journal = kept["journal"].as_array_mut().unwrap();
    for i in journal.len()..JOURNAL {
        let code = if i % EVERY_NTH_IS_THE_NODE == 0 {
            NODE.to_string()
        } else {
            manholes[i % manholes.len()].clone()
        };
        journal.push(json!({
            "revision": base + 1 + i as u64,
            "comando": { "op": "observar", "codigo": code, "texto": format!("observación {i}") },
            "cuando": "2026-12-17T10:00:00Z",
        }));
    }
    kept["revision"] = json!(base + JOURNAL as u64);
    std::fs::write(&project, serde_json::to_string(&kept).unwrap()).unwrap();
    project
}

/// Median of `RUNS` whole runs of `args`, in ms; each must succeed.
fn median_ms(project: &Path, args: &[&str]) -> f64 {
    let dir = project.parent().unwrap();
    let mut whole = vec!["-p", project.to_str().unwrap()];
    whole.extend_from_slice(args);
    let mut t: Vec<f64> = (0..RUNS)
        .map(|_| {
            let t0 = Instant::now();
            let (code, env) = redes(dir, &whole);
            let ms = t0.elapsed().as_secs_f64() * 1000.0;
            assert_eq!(code, 0, "{args:?}: {env}");
            ms
        })
        .collect();
    t.sort_by(f64::total_cmp);
    t[t.len() / 2]
}

#[test]
#[ignore]
fn ca29_the_readings_of_the_20k_comb_end_to_end() {
    if cfg!(debug_assertions) {
        panic!("CA-29 is timed in release: cargo test --release");
    }
    let project = comb_with_journal();
    let lower = NODE.to_lowercase();
    let timed = [
        (
            "abrir (historial --limite 1)",
            vec!["proyecto", "historial", "--limite", "1"],
        ),
        ("objeto ver nodo", vec!["objeto", "ver", "--codigo", NODE]),
        ("objeto ver tramo", vec!["objeto", "ver", "--codigo", LINK]),
        (
            "historial --codigo",
            vec!["proyecto", "historial", "--codigo", lower.as_str()],
        ),
    ];
    let mut failed = Vec::new();
    for (name, args) in &timed {
        let ms = median_ms(&project, args);
        println!(
            "CA-29, 20k tramos y journal de {JOURNAL}: {name}: {ms:.1} ms (mediana de {RUNS})"
        );
        if *name != timed[0].0 && ms > WHOLE_COMMAND_MS {
            failed.push(format!("{name} {ms:.0} ms"));
        }
    }
    assert!(
        failed.is_empty(),
        "CA-29: past {WHOLE_COMMAND_MS} ms: {failed:?}"
    );
}
