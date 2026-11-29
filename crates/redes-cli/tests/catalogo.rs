//! `redes importar catalogo` with the real binary (D22, F20-00a): the two demo catalogues
//! validate and are assigned to a network, an incomplete one fails with a non-zero exit code
//! naming field and DN, and `redes esquema` lists the command and its codes.

use std::path::{Path, PathBuf};
use std::process::Command;

fn demo(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos")
        .join(name)
        .to_str()
        .unwrap()
        .to_string()
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-cat-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or(serde_json::Value::Null);
    (code, envelope)
}

fn new_project(dir: &Path) -> String {
    let p = dir.join("p.redes").to_str().unwrap().to_string();
    let (code, _) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "t",
            "--crs",
            "EPSG:32717",
            "--salida",
            &p,
        ],
        dir,
    );
    assert_eq!(code, 0);
    p
}

const PVC: &str = "pvc-plastigama-presion-ec.catalogo.json";
const PEAD: &str = "pead-pavco-ntp-iso-4427.catalogo.json";

#[test]
fn the_demo_catalogues_validate_dry_and_then_are_assigned() {
    let d = tempdir("ok");
    let p = new_project(&d);
    let before = std::fs::read_to_string(&p).unwrap();
    for (file, material) in [(PVC, "pvc"), (PEAD, "pead")] {
        let (code, j) = run(
            &[
                "-p",
                &p,
                "--dry-run",
                "importar",
                "catalogo",
                "--archivo",
                &demo(file),
                "--red",
                "agua",
            ],
            &d,
        );
        assert_eq!((code, &j["ok"]), (0, &serde_json::json!(true)), "{j}");
        assert_eq!(j["data"]["catalogo"]["material"], material);
    }
    assert_eq!(
        std::fs::read_to_string(&p).unwrap(),
        before,
        "dry run writes nothing"
    );

    for file in [PVC, PEAD] {
        let (code, j) = run(
            &[
                "-p",
                &p,
                "importar",
                "catalogo",
                "--archivo",
                &demo(file),
                "--red",
                "agua",
            ],
            &d,
        );
        assert_eq!(code, 0, "{j}");
    }
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &d);
    let cats = info["data"]["catalogos"].as_array().unwrap();
    assert_eq!(cats.len(), 2, "{info}");
    assert!(cats.iter().all(|c| c["red"] == "agua"));
    let formats: Vec<_> = info["data"]["fuentes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|f| f["formato"] == "catalogo")
        .collect();
    assert_eq!(formats.len(), 2);
}

#[test]
fn an_incomplete_catalogue_fails_naming_field_and_dn() {
    let d = tempdir("falta");
    let p = new_project(&d);
    let mut v: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(demo(PVC)).unwrap()).unwrap();
    v["tubos"][11].as_object_mut().unwrap().remove("espesor_mm");
    let broken = d.join("roto.catalogo.json");
    std::fs::write(&broken, v.to_string()).unwrap();
    let before = std::fs::read_to_string(&p).unwrap();

    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "catalogo",
            "--archivo",
            broken.to_str().unwrap(),
            "--red",
            "agua",
        ],
        &d,
    );
    assert_ne!(code, 0, "ok:false needs a non-zero exit code");
    assert_eq!(j["ok"], false);
    assert_eq!(j["error"]["code"], "E_CATALOGO_FALTA", "{j}");
    let msg = j["error"]["message"].as_str().unwrap();
    assert!(
        msg.contains("DN 110") && msg.contains("`espesor_mm`"),
        "{msg}"
    );
    assert_eq!(std::fs::read_to_string(&p).unwrap(), before);
}

/// The `redes.catalogo/1` blocks of the worked examples in `skills/redes-catalogo` (F20-00b).
fn skill_examples() -> Vec<(String, String)> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../skills/redes-catalogo/references");
    let mut out = Vec::new();
    for entry in std::fs::read_dir(&dir).expect("the skill has references") {
        let path = entry.unwrap().path();
        let text = std::fs::read_to_string(&path).unwrap();
        for block in text.split("```json").skip(1) {
            let json = block.split("```").next().unwrap();
            if json.contains("redes.catalogo/1") {
                let name = path.file_name().unwrap().to_string_lossy().to_string();
                out.push((name, json.to_string()));
            }
        }
    }
    out
}

#[test]
fn following_the_skill_gives_catalogues_the_cli_accepts() {
    let d = tempdir("skill");
    let p = new_project(&d);
    let examples = skill_examples();
    let mut materials = Vec::new();
    for (i, (from, json)) in examples.iter().enumerate() {
        let file = d.join(format!("ejemplo-{i}.catalogo.json"));
        std::fs::write(&file, json).unwrap();
        let (code, j) = run(
            &[
                "-p",
                &p,
                "--dry-run",
                "importar",
                "catalogo",
                "--archivo",
                file.to_str().unwrap(),
                "--red",
                "agua",
            ],
            &d,
        );
        assert_eq!(code, 0, "{from}: {j}");
        materials.push(
            j["data"]["catalogo"]["material"]
                .as_str()
                .unwrap()
                .to_string(),
        );
    }
    materials.sort();
    assert_eq!(
        materials,
        ["pead", "pvc"],
        "one worked example per material"
    );
}

#[test]
fn an_unknown_network_is_an_argument_error() {
    let d = tempdir("red");
    let p = new_project(&d);
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "catalogo",
            "--archivo",
            &demo(PVC),
            "--red",
            "riego",
        ],
        &d,
    );
    assert_eq!(code, 2, "{j}");
    assert_eq!(j["error"]["code"], "E_ARG_INVALID");
}

#[test]
fn the_schema_lists_the_command_and_its_codes() {
    let d = tempdir("esquema");
    let (_, j) = run(&["esquema"], &d);
    let text = j.to_string();
    for needle in [
        "importar catalogo",
        "redes.catalogo/1",
        "E_CATALOGO_FALTA",
        "E_CATALOGO_VALOR",
        "E_CATALOGO_DUPLICADO",
    ] {
        assert!(text.contains(needle), "{needle} is not in the schema");
    }
}
