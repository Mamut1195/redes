//! «Respaldo visual» (VR-06, D150) with the real binary: `redes validar` gives a notice, not «no
//! evaluable», on a straight valve where the main turns without an elbow, on the unbaked chain
//! (`redes proyecto cadena`) and on the versioned one of `demo/`; `redes objeto ver` gives the
//! valve's drawing note the inspector shows. Nothing is corrected and nothing is saved.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api;
use serde_json::Value as Json;

const NO_BLENDER: &str = "Z:/no-blender-here/blender.exe";
const CHAIN: &str = "cadena-completa.redes";
const RULE: &str = "cambio_direccion";
/// The two valves of the chain where the main turns 90° without an elbow.
const KINKED_VALVES: [&str; 2] = ["VL-108", "VL-109"];
/// `redes_core::validar::STRAIGHT_PIECE_TURN`, as an agent reads it in the envelope.
const STRAIGHT_PIECE_TURN: &str =
    "referencia de Redes, no norma: una válvula es una pieza recta (D150)";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The chain as `redes proyecto cadena` writes it, without baking.
fn unbaked_chain(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let project = dir.join("cadena.redes");
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(["proyecto", "cadena", "--salida"])
        .arg(&project)
        .arg("--quiet")
        .current_dir(&dir)
        .output()
        .expect("runs the binary");
    assert!(
        out.status.success(),
        "{} {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    project
}

/// Copies the versioned chain with what it cites (terrain, catalogues, manifest and baked pieces)
/// to a scratch folder, without a lock file; returns the copied `.redes`.
fn versioned_chain(name: &str) -> PathBuf {
    let dir = scratch_dir(name);
    let demo = repo().join("demo");
    for entry in std::fs::read_dir(&demo).unwrap() {
        let path = entry.unwrap().path();
        let file = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_file()
            && !file.contains(".cerrojo")
            && (file.starts_with("cadena-completa.") || file == "biblioteca.json")
        {
            std::fs::copy(&path, dir.join(&file)).unwrap();
        }
    }
    copy_tree(&demo.join("biblioteca"), &dir.join("biblioteca"));
    copy_tree(&demo.join("catalogos"), &dir.join("catalogos"));
    dir.join(CHAIN)
}

fn copy_tree(from: &Path, to: &Path) {
    let Ok(entries) = std::fs::read_dir(from) else {
        return;
    };
    std::fs::create_dir_all(to).unwrap();
    for entry in entries {
        let path = entry.unwrap().path();
        let target = to.join(path.file_name().unwrap());
        if path.is_dir() {
            copy_tree(&path, &target);
        } else {
            std::fs::copy(&path, &target).unwrap();
        }
    }
}

/// `redes -p project args…` without Blender nor a shared library of the user: the exit code and
/// the envelope, whose `ok:false` goes with an exit other than 0.
fn redes(project: &Path, args: &[&str]) -> (i32, Json) {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env("REDES_BLENDER", NO_BLENDER)
        .env("REDES_BIBLIOTECA", dir.join("compartida-ausente"))
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let envelope: Json = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    if let Some(ok) = envelope["ok"].as_bool() {
        assert_eq!(ok, code == 0, "ok:false ⇔ exit ≠ 0: {envelope}");
    }
    (code, envelope)
}

fn findings_of_rule(envelope: &Json) -> Vec<Json> {
    envelope["data"]["hallazgos"]
        .as_array()
        .expect("findings")
        .iter()
        .filter(|h| h["regla"] == RULE)
        .cloned()
        .collect()
}

/// CA-10 on one copy: the notices on VL-108 and VL-109 with their figures, unit, source and
/// message; no unevaluable turn at a valve; the summary counts them; `ok:true` and exit 0;
/// `--solo cambio_direccion` gives the same; the `.redes` stays byte for byte.
fn assert_the_valve_notices(project: &Path) {
    let before = std::fs::read(project).unwrap();
    let (exit, all) = redes(project, &["validar"]);
    assert_eq!(exit, 0, "{all}");
    assert_eq!(all["ok"], true, "a report even with findings (D6): {all}");
    let found = findings_of_rule(&all);
    let p = api::abrir(project).expect("opens");
    for code in KINKED_VALVES {
        let at: Vec<&Json> = found.iter().filter(|h| h["objetos"][0] == code).collect();
        assert_eq!(at.len(), 1, "{code}: {found:?}");
        let h = at[0];
        assert_eq!(h["severidad"], "aviso", "{h}");
        let objects: Vec<&str> = h["objetos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|o| o.as_str().unwrap())
            .collect();
        assert_eq!(objects.len(), 3, "{h}");
        let valve = p.node_by_code(code).expect("the valve");
        let arrives = p.link_by_code(objects[1]).expect("a pipe");
        let leaves = p.link_by_code(objects[2]).expect("a pipe");
        assert_eq!(
            arrives.to, valve.id,
            "{code}: the pipe that arrives first: {h}"
        );
        assert_eq!(
            leaves.from, valve.id,
            "{code}: then the one that leaves: {h}"
        );
        let measured = h["medido"].as_f64().expect("the turn");
        assert!((measured - 90.0).abs() <= 0.1, "{h}");
        assert_eq!(h["umbral"].as_f64(), Some(0.5), "{h}");
        assert_eq!(h["unidad"], "°");
        assert_eq!(h["fuente_umbral"], STRAIGHT_PIECE_TURN, "{h}");
        let message = h["mensaje"].as_str().unwrap();
        for words in ["pieza recta", "no trae codo", "no se corrige", "falta"] {
            assert!(message.contains(words), "«{words}» in {message}");
        }
    }
    for h in &found {
        if h["severidad"] != "no_evaluable" {
            continue;
        }
        let first = h["objetos"][0].as_str().and_then(|c| p.node_by_code(c));
        assert!(
            !first.is_some_and(|n| redes_core::family_key::Family::Valve.is(&n.family)),
            "no unevaluable turn at a valve: {h}"
        );
    }
    let summary = all["data"]["resumen"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["regla"] == RULE)
        .expect("the rule's summary")
        .clone();
    assert!(
        summary["incumplen"].as_u64().unwrap() >= KINKED_VALVES.len() as u64,
        "{summary}"
    );
    assert!(
        summary["descripcion"].as_str().unwrap().contains("D150"),
        "{summary}"
    );

    let (exit, only) = redes(project, &["validar", "--solo", RULE]);
    assert_eq!(exit, 0, "{only}");
    assert_eq!(findings_of_rule(&only), found, "`--solo` gives the same");
    assert_eq!(
        std::fs::read(project).unwrap(),
        before,
        "without --guardar nothing is saved"
    );
}

/// CA-10: on the unbaked chain and on the versioned one of `demo/`.
#[test]
fn ca10_validar_gives_the_valve_notice_on_the_unbaked_and_the_versioned_chain() {
    assert_the_valve_notices(&unbaked_chain("respaldo-visual-ca10-sin-hornear"));
    assert_the_valve_notices(&versioned_chain("respaldo-visual-ca10-versionada"));
}

/// CA-13 (the note): `redes objeto ver --codigo VL-108` gives the drawing note of the inspector,
/// from the same core function, naming the pipe from the side.
#[test]
fn ca13_objeto_ver_gives_the_side_pipe_note_of_vl108() {
    let project = unbaked_chain("respaldo-visual-ca13");
    let p = api::abrir(&project).expect("opens");
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    for code in KINKED_VALVES {
        let (exit, env) = redes(&project, &["objeto", "ver", "--codigo", code]);
        assert_eq!(exit, 0, "{env}");
        let shown: Vec<String> = env["data"]["secciones"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|s| s["clave"] == "dibujo")
            .flat_map(|s| s["filas"].as_array().cloned().unwrap_or_default())
            .map(|r| r["texto"].as_str().unwrap().to_string())
            .collect();
        let n = p.node_by_code(code).expect("the valve");
        let expected: Vec<String> = api::escena::drawing_notes(&p, n, &rules)
            .iter()
            .map(|note| api::inspector::drawing_note_line(note))
            .collect();
        assert_eq!(shown, expected, "{code}: the inspector's notes, in order");
        let note = shown
            .iter()
            .find(|t| t.contains("entra de costado"))
            .unwrap_or_else(|| panic!("{code}: the side pipe's note: {shown:?}"));
        assert!(
            note.contains("la válvula es recta") && note.contains("no trae codo"),
            "{note}"
        );
    }
}
