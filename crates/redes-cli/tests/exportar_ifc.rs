//! Contract of `redes exportar ifc` with the real binary (F19-02, D77).
//!
//! The export itself runs only where Blender 5.1 can import IfcOpenShell (the Bonsai extension,
//! or a folder in `$REDES_IFCOPENSHELL`) and skips saying so elsewhere; the CI has neither. The
//! rest run everywhere: without Blender, with a stand-in Blender whose Python lacks IfcOpenShell,
//! and the dry run.

mod comun;
use comun::scratch_dir;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";

fn run_with(args: &[&str], dir: &Path, keep_ifcopenshell: bool) -> (i32, serde_json::Value) {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_redes"));
    cmd.args(args)
        .current_dir(dir)
        .env_remove("REDES_BLENDER")
        .env_remove("REDES_RECETAS");
    if !keep_ifcopenshell {
        cmd.env_remove("REDES_IFCOPENSHELL");
    }
    let out = cmd.output().expect("runs the binary");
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

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    run_with(args, dir, false)
}

fn recipes() -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../tools/blender")
        .display()
        .to_string()
}

fn demo_project(dir: &Path) -> PathBuf {
    let project = dir.join("demo.redes");
    let p = redes_core::demo::project().unwrap();
    redes_core::project_io::save(&p, &project).unwrap();
    project
}

/// The demo with two declared construction stages (F19-03): the first two nodes and the first
/// link. The rest declare none.
fn staged_demo() -> redes_core::model::Project {
    use redes_core::families::Value;
    let mut p = redes_core::demo::project().unwrap();
    let stage = |s: &str| Value::Text(s.into());
    p.nodes[0].attrs.insert("etapa".into(), stage("Etapa 1"));
    p.nodes[1].attrs.insert("etapa".into(), stage("Etapa 1"));
    p.links[0].attrs.insert("etapa".into(), stage("Etapa 2"));
    p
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

fn nothing_written(dir: &Path) {
    assert!(!dir.join("x.ifc").exists());
    assert!(!dir.join("x.ifc.json").exists());
    let left: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("x."))
        .collect();
    assert!(left.is_empty(), "{left:?}");
}

#[test]
fn without_blender_it_fails_and_writes_nothing() {
    let dir = scratch_dir("sin");
    let p = demo_project(&dir).display().to_string();
    let (code, v) = run(
        &[
            "-p",
            &p,
            "exportar",
            "ifc",
            "--salida",
            "x.ifc",
            "--blender",
            NO_BLENDER,
            "--recetas",
            &recipes(),
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_BLENDER_NO_ENCONTRADO", "{v}");
    assert_eq!(v["command"], "exportar.ifc");
    nothing_written(&dir);
}

/// A stand-in for Blender whose Python cannot import IfcOpenShell: it says so as
/// `export_ifc.py` does and fails.
#[cfg(windows)]
#[test]
fn without_ifcopenshell_it_fails_with_its_own_error_and_writes_nothing() {
    let dir = scratch_dir("sin-ifcopenshell");
    let p = demo_project(&dir).display().to_string();
    let fake = dir.join("blender.cmd");
    std::fs::write(
        &fake,
        "@echo REDES_SIN_IFCOPENSHELL: No module named 'ifcopenshell'\r\n@exit /b 1\r\n",
    )
    .unwrap();
    let fake = fake.display().to_string();
    let (code, v) = run(
        &[
            "-p",
            &p,
            "exportar",
            "ifc",
            "--salida",
            "x.ifc",
            "--blender",
            &fake,
            "--recetas",
            &recipes(),
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(v["error"]["code"], "E_IFCOPENSHELL_NO_ENCONTRADO", "{v}");
    assert!(
        v["error"]["hint"]
            .as_str()
            .unwrap_or_default()
            .contains("Bonsai"),
        "{v}"
    );
    nothing_written(&dir);
}

/// F19-01d: a bare `-p cadena.redes` reads its library from the current folder.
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
            "ifc",
            "--salida",
            "x.ifc",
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
fn a_dry_run_says_what_the_model_holds_and_writes_nothing() {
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
            "ifc",
            "--salida",
            "x.ifc",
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
    assert!(data["receta"].as_str().unwrap().ends_with("export_ifc.py"));
    let demo = redes_core::demo::project().unwrap();
    let summary = &data["resumen"];
    assert_eq!(summary["crs"], "EPSG:32717");
    assert_eq!(
        summary["sistemas"],
        serde_json::json!(["agua", "saneamiento"])
    );
    let total: u64 = summary["entidades"]
        .as_object()
        .unwrap()
        .values()
        .map(|n| n.as_u64().unwrap())
        .sum();
    assert_eq!(total as usize, demo.nodes.len() + demo.links.len(), "{v}");
    assert!(summary["entidades"]["IfcPipeSegment"].as_u64().unwrap() > 0);
    nothing_written(&dir);
    assert_eq!(std::fs::read(&project).unwrap(), before, "not saved");
}

fn step_ids(text: &str, entity: &str) -> BTreeSet<String> {
    let head = format!("={entity}('");
    text.lines()
        .filter_map(|l| l.split_once(&head))
        .map(|(_, rest)| rest.chars().take(22).collect())
        .collect()
}

#[test]
fn ifcopenshell_writes_the_model_and_reads_it_back() {
    let Some(blender) = installed_blender() else {
        eprintln!("skipped: Blender 5.1 is not installed (set REDES_BLENDER to run it)");
        return;
    };
    let dir = scratch_dir("ifc");
    let project = dir.join("demo.redes");
    redes_core::project_io::save(&staged_demo(), &project).unwrap();
    let p = project.display().to_string();
    let exe = blender.display().to_string();
    let export = |name: &str| {
        run_with(
            &[
                "-p",
                &p,
                "exportar",
                "ifc",
                "--salida",
                name,
                "--blender",
                &exe,
                "--recetas",
                &recipes(),
            ],
            &dir,
            true,
        )
    };
    let (code, v) = export("a.ifc");
    if v["error"]["code"] == "E_IFCOPENSHELL_NO_ENCONTRADO" {
        assert_ne!(code, 0);
        assert!(!dir.join("a.ifc").exists() && !dir.join("a.ifc.json").exists());
        eprintln!(
            "skipped: Blender's Python cannot import IfcOpenShell (install Bonsai or set REDES_IFCOPENSHELL to run it)"
        );
        return;
    }
    assert_eq!(code, 0, "{v}");
    let (code, _) = export("b.ifc");
    assert_eq!(code, 0);
    let demo = redes_core::demo::project().unwrap();
    let back = &v["data"]["releido"];
    assert_eq!(back["n_errores_validacion"], 0, "{back}");
    assert_eq!(back["esquema_ifc"], "IFC4X3_ADD2");
    assert_eq!(back["crs"], "EPSG:32717");
    assert_eq!(back["este"].as_f64().unwrap(), demo.origin.x);
    assert_eq!(back["norte"].as_f64().unwrap(), demo.origin.y);
    let objects = demo.nodes.len() + demo.links.len();
    assert_eq!(
        back["elementos"],
        objects + 1,
        "the objects and the terrain"
    );
    let mut expected = v["data"]["resumen"]["entidades"].clone();
    expected["IfcGeographicElement"] =
        (expected["IfcGeographicElement"].as_u64().unwrap_or(0) + 1).into();
    assert_eq!(back["entidades"], expected);
    assert!(back["sistemas"].as_object().unwrap().len() == 2, "{back}");
    assert_eq!(
        back["etapas"],
        serde_json::json!({"Etapa 1": 2, "Etapa 2": 1}),
        "one IfcGroup per declared stage with its members (F19-03)"
    );
    assert_eq!(back["etapas"], v["data"]["resumen"]["etapas"]);

    let a = std::fs::read_to_string(dir.join("a.ifc")).unwrap();
    let b = std::fs::read_to_string(dir.join("b.ifc")).unwrap();
    assert!(a.contains("FILE_SCHEMA(('IFC4X3_ADD2'))"));
    let groups = step_ids(&a, "IFCGROUP");
    assert_eq!(groups.len(), 2, "the stage groups, systems apart");
    assert_eq!(groups, step_ids(&b, "IFCGROUP"), "stable stage GlobalIds");
    let segments = step_ids(&a, "IFCPIPESEGMENT");
    assert_eq!(
        segments.len() as u64,
        back["entidades"]["IfcPipeSegment"].as_u64().unwrap()
    );
    assert_eq!(segments, step_ids(&b, "IFCPIPESEGMENT"), "stable GlobalIds");
    assert_eq!(
        std::fs::read(dir.join("a.ifc.json")).unwrap(),
        std::fs::read(dir.join("b.ifc.json")).unwrap()
    );
}
