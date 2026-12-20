//! «Respaldo visual», ticket 07 (VR-07, CA-17): `redes objeto ver` gives the drawing notes of a
//! fallback screen as the inspector does (D154): the channel's length with its origin (D-2 (a)) and
//! which measure is a drawing proportion and not data. Runs the real binary on a copy of the
//! versioned chain whose RJ-002 has lost its baked piece and three of its measures.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api;
use serde_json::Value as Json;

const SCREEN: &str = "RJ-002";

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The versioned chain and what it cites, copied to a scratch folder without its lock file.
fn copy_the_chain(name: &str) -> PathBuf {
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
    for folder in ["biblioteca", "catalogos"] {
        copy_tree(&demo.join(folder), &dir.join(folder));
    }
    dir.join("cadena-completa.redes")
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

/// RJ-002 as a delivery without its baked piece nor its `inclinacion`, `espesor_pared` and
/// `ancho` would bring it.
fn without_its_piece_and_three_measures(project: &Path) {
    let mut saved: Json = serde_json::from_str(&std::fs::read_to_string(project).unwrap()).unwrap();
    let screen = saved["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|o| o["code"] == SCREEN)
        .expect("the screen in the project");
    screen["modelo"] = Json::Null;
    let attrs = screen["attrs"].as_object_mut().expect("its attributes");
    for key in ["inclinacion", "espesor_pared", "ancho"] {
        assert!(attrs.remove(key).is_some(), "{key}");
    }
    std::fs::write(project, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
}

/// The card of `code` from the real binary, without Blender nor a library of the user.
fn card(project: &Path, code: &str) -> Json {
    let dir = project.parent().unwrap();
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .arg("-p")
        .arg(project)
        .args(["objeto", "ver", "--codigo", code])
        .current_dir(dir)
        .env_remove("REDES_RECETAS")
        .env("REDES_BLENDER", "Z:/no-blender-here/blender.exe")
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
    assert_eq!(out.status.code(), Some(0), "{envelope}");
    assert_eq!(envelope["ok"], true, "{envelope}");
    envelope["data"].clone()
}

fn drawing_texts(card: &Json) -> Vec<String> {
    card["secciones"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|s| s["clave"] == "dibujo")
        .flat_map(|s| s["filas"].as_array().cloned().unwrap_or_default())
        .map(|r| r["texto"].as_str().expect("a text").to_string())
        .collect()
}

/// CA-17: the card's drawing notes of RJ-002 without its piece and three of its measures are the
/// inspector's, text for text; they give the channel's length with its origin (D-2 (a)) and say
/// that its width, its walls and the lean of its bars are drawing proportions, not data. The
/// project is read, not changed.
#[test]
fn ca17_objeto_ver_says_which_measure_of_the_fallback_screen_is_drawing() {
    let project = copy_the_chain("reja-en-su-canal-ca17");
    without_its_piece_and_three_measures(&project);
    let before = std::fs::read(&project).unwrap();

    let shown = drawing_texts(&card(&project, SCREEN));

    let p = api::abrir(&project).unwrap();
    let n = p.node_by_code(SCREEN).unwrap();
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    let inspector: Vec<String> = api::escena::drawing_notes(&p, n, &rules)
        .iter()
        .map(|note| api::inspector::drawing_note_line(note))
        .collect();
    assert_eq!(shown, inspector, "the inspector's notes, in order");
    for expected in [
        "canal de 3.00 m de largo: forma de la receta, sin fuente",
        "ancho de 1.20 m, proporción de dibujo: sin ancho declarado",
        "muros y losa de 0.12 m, proporción de dibujo: sin espesor de pared declarado",
        "barras a 90°, proporción de dibujo: sin inclinación declarada",
    ] {
        assert!(
            shown.iter().any(|line| line.contains(expected)),
            "{expected}: {shown:?}"
        );
    }
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "D16: nothing filled in"
    );
}

/// ADV-T1-06 (CA-17, D154): with RJ-002 drawn as its fallback, `redes objeto ver` says, as the
/// inspector does, text for text, that CL-307 reaches its channel downstream of the bars; the
/// project is read, not changed.
#[test]
fn ca17_objeto_ver_says_cl307_reaches_the_channel_downstream_of_the_bars() {
    let project = copy_the_chain("reja-en-su-canal-aguas-abajo");
    let mut saved: Json =
        serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    saved["nodes"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|o| o["code"] == SCREEN)
        .expect("the screen in the project")["modelo"] = Json::Null;
    std::fs::write(&project, serde_json::to_string_pretty(&saved).unwrap()).unwrap();
    let before = std::fs::read(&project).unwrap();

    let shown = drawing_texts(&card(&project, SCREEN));

    let p = api::abrir(&project).unwrap();
    let n = p.node_by_code(SCREEN).unwrap();
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    let inspector: Vec<String> = api::escena::drawing_notes(&p, n, &rules)
        .iter()
        .map(|note| api::inspector::drawing_note_line(note))
        .collect();
    assert_eq!(shown, inspector, "the inspector's notes, in order");
    let expected = "el colector CL-307 entra aguas abajo de la reja: el agua que trae no cruza las \
                    barras; el dibujo sigue al diseño y no se corrige";
    assert!(
        shown.iter().any(|line| line.contains(expected)),
        "{shown:?}"
    );
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "read, not changed"
    );
}
