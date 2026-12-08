//! Contract of `redes exportar blender` with the real binary (F19-01, D75).
//!
//! The Blender test runs only where Blender 5.1 is installed and skips cleanly elsewhere (the CI
//! has no Blender); the rest run everywhere with a fake Blender path.

use std::path::{Path, PathBuf};
use std::process::Command;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER")
        .env_remove("REDES_RECETAS")
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        code != 0,
        "ok:false ⇔ exit ≠ 0: {v}"
    );
    (code, v)
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-blender-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temp dir");
    d
}

fn recipes() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender")
        .display()
        .to_string()
}

/// The demo project saved in `dir`.
fn demo_project(dir: &Path) -> PathBuf {
    let project = dir.join("demo.redes");
    let p = redes_core::demo::project().unwrap();
    redes_core::project_io::save(&p, &project).unwrap();
    project
}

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

#[test]
fn without_blender_it_fails_and_writes_nothing() {
    let dir = tempdir("sin");
    let project = demo_project(&dir);
    let p = project.display().to_string();
    let (code, v) = run(
        &[
            "-p",
            &p,
            "exportar",
            "blender",
            "--salida",
            "x.blend",
            "--blender",
            NO_BLENDER,
            "--recetas",
            &recipes(),
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_BLENDER_NO_ENCONTRADO", "{v}");
    assert_eq!(v["command"], "exportar.blender");
    assert!(!dir.join("x.blend").exists());
    assert!(!dir.join("x.escena.json").exists());
}

#[test]
fn a_dry_run_says_what_the_scene_holds_and_writes_nothing() {
    let dir = tempdir("dry");
    let project = demo_project(&dir);
    let p = project.display().to_string();
    let before = std::fs::read(&project).unwrap();
    let (code, v) = run(
        &[
            "--dry-run",
            "-p",
            &p,
            "exportar",
            "blender",
            "--salida",
            "x.blend",
            "--blender",
            NO_BLENDER,
            "--recetas",
            &recipes(),
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let data = &v["data"];
    assert_eq!(data["dry_run"], true);
    assert_eq!(data["blender"], serde_json::Value::Null, "{v}");
    assert!(data["receta"].as_str().unwrap().ends_with("build_scene.py"));
    let p = redes_core::demo::project().unwrap();
    assert_eq!(
        data["resumen"]["objetos"],
        p.nodes.len() + p.links.len(),
        "{v}"
    );
    assert_eq!(data["resumen"]["horneados"], 0);
    assert!(data["resumen"]["triangulos_terreno"].as_u64().unwrap() > 0);
    assert!(data["bytes_escena"].as_u64().unwrap() > 0);
    assert!(!dir.join("x.blend").exists());
    assert!(!dir.join("x.escena.json").exists());
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "the project is not saved"
    );
}

#[test]
fn a_focus_that_names_no_object_is_an_invalid_argument() {
    let dir = tempdir("foco");
    let project = demo_project(&dir);
    let p = project.display().to_string();
    let (code, v) = run(
        &[
            "--dry-run",
            "-p",
            &p,
            "exportar",
            "blender",
            "--salida",
            "x.blend",
            "--foco",
            "NO-EXISTE",
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_ARG_INVALID", "{v}");
}

#[test]
fn blender_builds_the_scene_and_the_same_project_gives_the_same_text() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = tempdir("blender");
    let project = demo_project(&dir);
    let p = project.display().to_string();
    let exe = blender.display().to_string();
    let export = |name: &str| {
        let (code, v) = run(
            &[
                "-p",
                &p,
                "exportar",
                "blender",
                "--salida",
                name,
                "--blender",
                &exe,
                "--recetas",
                &recipes(),
            ],
            &dir,
        );
        assert_eq!(code, 0, "{v}");
        v
    };
    let v = export("a.blend");
    export("b.blend");
    let blend = std::fs::read(dir.join("a.blend")).unwrap();
    assert!(blend.starts_with(b"BLENDER"), "an uncompressed .blend");
    assert_eq!(
        std::fs::read(dir.join("a.escena.json")).unwrap(),
        std::fs::read(dir.join("b.escena.json")).unwrap()
    );

    let probe = Command::new(&blender)
        .args(["-b", "--factory-startup"])
        .arg(dir.join("a.blend"))
        .args([
            "--python-exit-code",
            "1",
            "--python-expr",
            "import bpy; s = bpy.context.scene; \
             print('REDES', s['redes_origen_e'], s.camera.name, \
             len([o for o in s.objects if 'redes_codigo' in o and o.parent is None])); \
             ejes = [o for o in s.objects if 'redes_eje_de' in o]; \
             s.frame_set(s.timeline_markers['planta'].frame); \
             planta = (s.camera.name, round(ejes[0].data.bevel_depth, 4)); \
             s.frame_set(s.timeline_markers['iso'].frame); \
             print('EJES', len(ejes), s.frame_end == len(s.timeline_markers), \
             s.camera.name, round(ejes[0].data.bevel_depth, 4), *planta)",
        ])
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&probe.stdout);
    let line = text
        .lines()
        .find(|l| l.starts_with("REDES "))
        .unwrap_or_else(|| panic!("{text}"));
    let demo = redes_core::demo::project().unwrap();
    let objects = v["data"]["resumen"]["objetos"].as_u64().unwrap();
    assert_eq!(
        line,
        format!("REDES {} iso {objects}", demo.origin.x),
        "{text}"
    );
    // F19-01b (D76): a review line per link, a marker per camera, and the line keeps a few
    // pixels of width in each camera.
    let scene: serde_json::Value =
        serde_json::from_slice(&std::fs::read(dir.join("a.escena.json")).unwrap()).unwrap();
    let radius = |name: &str| {
        scene["camaras"]
            .as_array()
            .unwrap()
            .iter()
            .find(|c| c["nombre"] == name)
            .unwrap()["radio_eje_m"]
            .as_f64()
            .unwrap()
    };
    let lines = scene["revision"]["ejes"].as_array().unwrap().len();
    let ejes = text
        .lines()
        .find(|l| l.starts_with("EJES "))
        .unwrap_or_else(|| panic!("{text}"));
    let round4 = |x: f64| format!("{}", (x * 1e4).round() / 1e4);
    assert_eq!(
        ejes,
        format!(
            "EJES {lines} True iso {} planta {}",
            round4(radius("iso")),
            round4(radius("planta"))
        ),
        "{text}"
    );
}
