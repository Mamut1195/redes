//! RD-M9 (D81): the dismantling joint, the flange adapter and the road culvert, real binary. A
//! plan with the three is imported and each is drawn from what it declares; where Blender is
//! installed each recipe bakes its piece, a closed solid.

use std::path::{Path, PathBuf};
use std::process::Command;

const PIECES: [(&str, &str); 3] = [
    ("JD-01", "build_dismantling_joint"),
    ("AB-01", "build_flange_adapter"),
    ("CR-01", "build_road_culvert"),
];

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER")
        .env("REDES_BIBLIOTECA", dir.join("compartida"))
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(v["ok"].as_bool() == Some(false), code != 0, "{v}");
    (code, v)
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-rd-m9-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn imported(dir: &Path) -> PathBuf {
    let project = dir.join("rd-m9.redes");
    let p = project.to_str().unwrap();
    let new = [
        "proyecto",
        "nuevo",
        "--nombre",
        "RD-M9",
        "--crs",
        "EPSG:32717",
        "--salida",
        p,
    ];
    assert_eq!(run(&new, dir).0, 0);
    let plan = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/rd_m9/plan.json");
    let (code, v) = run(
        &[
            "-p",
            p,
            "importar",
            "plan",
            "--archivo",
            plan.to_str().unwrap(),
        ],
        dir,
    );
    assert_eq!(code, 0, "{v}");
    project
}

#[test]
fn the_three_pieces_are_drawn_from_what_they_declare() {
    let dir = tempdir("dibujo");
    let project = redes_core::project_io::load(&imported(&dir)).unwrap();
    for (code, _) in PIECES {
        let n = project.node_by_code(code).unwrap();
        let mesh = redes_core::view::pieza_con_detalle(&project, n, 2);
        let (lo, hi) = mesh.bbox();
        assert!(
            hi[2] - lo[2] > 0.2,
            "{code} is drawn, not the «sin dato» symbol"
        );
        let notes = redes_core::piece_inputs::fallback_drawing_notes(&project, n);
        assert!(
            !notes.iter().any(|n| n.contains("sin dato")),
            "{code}: {notes:?}"
        );
    }
    let joint = project.node_by_code("JD-01").unwrap();
    let notes = redes_core::piece_inputs::fallback_drawing_notes(&project, joint);
    assert!(
        notes.iter().any(|n| n.contains("brida de 25 mm")),
        "{notes:?}"
    );
}

fn installed_blender() -> Option<PathBuf> {
    std::env::var_os("REDES_BLENDER")
        .map(PathBuf::from)
        .into_iter()
        .chain(
            std::env::var_os("ProgramFiles")
                .map(|p| PathBuf::from(p).join("Blender Foundation/Blender 5.1/blender.exe")),
        )
        .find(|p| p.is_file())
}

#[test]
fn blender_bakes_the_three_pieces_as_closed_solids() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = tempdir("horneado");
    let project = imported(&dir);
    for (code, recipe) in PIECES {
        let recipe = repo().join(format!("tools/blender/{recipe}.receta.json"));
        let (status, v) = run(
            &[
                "-p",
                project.to_str().unwrap(),
                "biblioteca",
                "hornear",
                "--receta",
                recipe.to_str().unwrap(),
                "--blender",
                blender.to_str().unwrap(),
                "--sin-blend",
            ],
            &dir,
        );
        assert_eq!(status, 0, "{code}: {v}");
        assert_eq!(v["data"]["objetos"], 1, "{code}: {v}");
        assert_eq!(v["data"]["con_pieza"], 1, "{code}: {v}");
    }
    let manifest =
        redes_core::biblioteca::Biblioteca::cargar(&dir.join("biblioteca.json")).unwrap();
    assert_eq!(manifest.piezas.len(), 3);
    for entry in &manifest.piezas {
        let glb = std::fs::read(dir.join(&entry.archivo)).unwrap();
        let m = redes_core::biblioteca::cantidades_glb(&glb).unwrap();
        assert!(m.cerrada(), "{}: a closed solid", entry.id);
    }
    let p = redes_core::project_io::load(&project).unwrap();
    for (code, _) in PIECES {
        assert!(p.node_by_code(code).unwrap().modelo.is_some(), "{code}");
    }
}
