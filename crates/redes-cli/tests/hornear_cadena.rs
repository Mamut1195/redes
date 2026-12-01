//! The recipes of the chain's last nine objects rebake their versioned pilots byte for byte, with
//! the same breakdown (F20-08b).
//!
//! Runs only where Blender 5.1 is installed and skips cleanly elsewhere (the CI has no Blender);
//! `redes-core/tests/cadena_horneada.rs` checks the same pilots without it.

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::bake;

/// Recipe and its pilot parameter file in `tools/blender/piloto/chain/`.
const PILOTS: &[(&str, &str)] = &[
    ("build_plant_screen", "build_plant_screen_manual"),
    ("build_purge_valve", "build_purge_valve"),
    ("build_parshall_flume", "build_parshall_flume"),
    ("build_disinfection", "build_disinfection"),
    ("build_shed", "build_shed"),
    ("build_tank", "build_tank"),
    ("build_pond", "build_pond"),
    ("build_outfall", "build_outfall"),
];

fn installed_blender() -> Option<PathBuf> {
    let candidates = std::env::var_os("REDES_BLENDER")
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::var_os("ProgramFiles")
                .map(|p| PathBuf::from(p).join("Blender Foundation/Blender 5.1/blender.exe")),
        );
    candidates.into_iter().find(|p| p.is_file())
}

fn tools() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender")
}

#[test]
fn blender_rebakes_every_chain_pilot_byte_for_byte() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = std::env::temp_dir().join(format!("redes-hornear-cadena-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, file) in PILOTS {
        let out = Command::new(env!("CARGO_BIN_EXE_redes"))
            .args(["biblioteca", "hornear", "--receta"])
            .arg(tools().join(format!("{name}.receta.json")))
            .arg("--parametros")
            .arg(tools().join(format!("piloto/chain/{file}.json")))
            .arg("--blender")
            .arg(&blender)
            .args(["--sin-blend", "--carpeta"])
            .arg(&dir)
            .env_remove("REDES_BLENDER")
            .output()
            .expect("runs the binary");
        let v: serde_json::Value = serde_json::from_slice(&out.stdout).expect("an envelope");
        assert!(out.status.success(), "{file}: {v}");
        let key = v["data"]["juegos"][0]["clave"].as_str().unwrap();
        let versioned = |ext: &str| {
            std::fs::read(tools().join(format!("piloto/chain/{key}.{ext}")))
                .unwrap_or_else(|_| panic!("{file}: the versioned pilot is not named {key}"))
        };
        let fresh = std::fs::read(bake::cached_glb(&dir, key)).unwrap();
        assert!(
            fresh == versioned("glb"),
            "{file}: the pilot .glb must be today's bake"
        );
        let breakdown = std::fs::read(bake::cached_breakdown(&dir, key)).unwrap();
        assert!(
            breakdown == versioned("despiece.json"),
            "{file}: the pilot breakdown must be today's"
        );
    }
}
