//! Contract of `redes exportar blender` with the real binary (F19-01, D75).
//!
//! The Blender test runs only where Blender 5.1 is installed and skips cleanly elsewhere (the CI
//! has no Blender); the rest run everywhere with a fake Blender path.

mod comun;
use comun::scratch_dir;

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
    let dir = scratch_dir("sin");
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
    let dir = scratch_dir("dry");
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
    // D95: the envelope says the origin the scene's coordinates start from, height included.
    assert_eq!(data["origen"]["e"], p.origin.x, "{v}");
    assert!(data["origen"]["z"].as_f64().unwrap() > 1000.0, "{v}");
    assert!(
        v["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .any(|w| w["code"] == "W_ESCENA_COTA_LOCAL"),
        "{v}"
    );
    assert!(!dir.join("x.blend").exists());
    assert!(!dir.join("x.escena.json").exists());
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "the project is not saved"
    );
}

/// F19-01d: `-p cadena.redes` from the project's own folder has an empty parent; the library
/// beside it is read from `.`, not from the empty path `std::path::absolute` refuses.
#[test]
fn a_bare_project_name_finds_its_library_in_the_current_folder() {
    let dir = scratch_dir("nombre-solo");
    let mut p = redes_core::demo::project().unwrap();
    p.biblioteca = Some("biblioteca.json".into());
    redes_core::project_io::save(&p, &dir.join("cadena.redes")).unwrap();
    let (code, v) = run(
        &[
            "--dry-run",
            "-p",
            "cadena.redes",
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
    assert_eq!(v["data"]["dry_run"], true, "{v}");
}

#[test]
fn a_focus_that_names_no_object_is_an_invalid_argument() {
    let dir = scratch_dir("foco");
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

/// The lines `<TAG> <json>` a Blender probe printed.
fn probe_lines(stdout: &str, tag: &str) -> Vec<serde_json::Value> {
    let prefix = format!("{tag} ");
    stdout
        .lines()
        .filter_map(|l| l.strip_prefix(&prefix))
        .map(|j| serde_json::from_str(j).unwrap_or_else(|e| panic!("{tag} ({e}): {j}")))
        .collect()
}

/// F19-01c (D95): the `.blend` opens looking at the network, near Z = 0, every 3D view clipped to
/// its size, and the scene, its `LEEME` and the envelope say which origin was taken away.
#[test]
fn the_blend_opens_on_the_network_and_says_its_local_origin() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = scratch_dir("blender-vista");
    let project = demo_project(&dir);
    let (code, v) = run(
        &[
            "-p",
            &project.display().to_string(),
            "exportar",
            "blender",
            "--salida",
            "vista.blend",
            "--blender",
            &blender.display().to_string(),
            "--recetas",
            &recipes(),
        ],
        &dir,
    );
    assert_eq!(code, 0, "{v}");
    let origin = &v["data"]["origen"];
    let z0 = origin["z"].as_f64().expect("origen.z");
    let demo = redes_core::demo::project().unwrap();
    assert_eq!(origin["e"], demo.origin.x);
    assert!(z0 > 1000.0 && z0 == z0.floor(), "{origin}");
    let warning = v["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == "W_ESCENA_COTA_LOCAL")
        .unwrap_or_else(|| panic!("no W_ESCENA_COTA_LOCAL: {v}"));
    assert!(
        warning["message"]
            .as_str()
            .unwrap()
            .contains(&format!("{z0}"))
    );

    let probe_script = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/blender_vista/comprobar_vista.py");
    let probe = Command::new(&blender)
        .args(["-b", "--factory-startup"])
        .arg(dir.join("vista.blend"))
        .args(["--python-exit-code", "1", "--python"])
        .arg(&probe_script)
        .output()
        .unwrap();
    let text = String::from_utf8_lossy(&probe.stdout);
    assert!(probe.status.success(), "{text}");
    let boxes = probe_lines(&text, "CAJA");
    let scene_box = boxes.first().unwrap_or_else(|| panic!("{text}"));
    let diagonal = scene_box["diagonal"].as_f64().unwrap();
    let centre_z = scene_box["centro"][2].as_f64().unwrap();
    assert!(
        centre_z.abs() < 500.0,
        "the network near Z = 0: {scene_box}"
    );
    let views = probe_lines(&text, "VISTA");
    assert!(!views.is_empty(), "{text}");
    for view in &views {
        assert_eq!(view["ve_el_centro"], true, "{view}");
        assert!(
            view["recorte_inicio"].as_f64().unwrap() <= 0.1 + 1e-6,
            "{view}"
        );
        assert!(
            view["recorte_fin"].as_f64().unwrap() >= 1.5 * diagonal,
            "{view}"
        );
        assert_eq!(view["lente_mm"], 50.0, "{view}");
    }
    let notice = &probe_lines(&text, "AVISO")[0];
    assert_eq!(notice["redes_origen"][2].as_f64(), Some(z0), "{notice}");
    assert_eq!(notice["redes_origen_z"], format!("{z0}"), "{notice}");
    assert!(
        notice["leeme"]
            .as_str()
            .unwrap()
            .contains("Coordenadas locales")
    );
    assert_eq!(notice["marcas"].as_array().unwrap().len(), 1, "{notice}");
    assert!(
        notice["editores_de_texto"]
            .as_array()
            .unwrap()
            .iter()
            .all(|t| t == "LEEME"),
        "{notice}"
    );
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn blender_builds_the_scene_and_the_same_project_gives_the_same_text() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = scratch_dir("blender");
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
