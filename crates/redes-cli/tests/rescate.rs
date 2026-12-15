//! The CLI and the app's rescue file (C5, D148) with the real binary: a command that saves the
//! `.redes` with another surface keeps the terrain files a rescue beside it cites, and without a
//! rescue prunes them as before. The CLI never reads nor removes the rescue.

mod comun;
use comun::scratch_dir;

use std::path::Path;
use std::process::Command;

use serde_json::{Value, json};

fn ok(args: &[&str], dir: &Path) -> Value {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(out.status.code(), Some(0), "{args:?}: {envelope}");
    envelope
}

/// A plane survey of 4 × 4 points 10 m apart at height `z`.
fn survey(dir: &Path, file: &str, z: f64) -> String {
    let mut puntos = Vec::new();
    for i in 0..4 {
        for j in 0..4 {
            puntos.push(json!({
                "numero": format!("{file}-{i}-{j}"),
                "e": 760_000.0 + i as f64 * 10.0, "n": 9_780_000.0 + j as f64 * 10.0, "z": z,
                "descripcion": "TN", "clase": "terreno"
            }));
        }
    }
    let doc = json!({
        "schema": "redes.topografia/1", "nombre": file, "crs": "EPSG:32717",
        "datum_vertical": "egm2008", "puntos": puntos
    });
    let path = dir.join(format!("{file}.topografia.json"));
    std::fs::write(&path, doc.to_string()).unwrap();
    path.to_str().unwrap().to_string()
}

fn terrain_files(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".redes-terreno"))
        .collect();
    names.sort();
    names
}

/// A project with the survey `first` as its terrain, and the survey `second` to import over it.
fn project_with_terrain(dir: &Path) -> (String, String) {
    let p = dir.join("p.redes").to_str().unwrap().to_string();
    ok(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "p",
            "--crs",
            "EPSG:32717",
            "--salida",
            &p,
        ],
        dir,
    );
    let first = survey(dir, "lev", 100.0);
    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &first],
        dir,
    );
    (p, survey(dir, "nuevo", 95.0))
}

/// CA-08: with a rescue beside the `.redes` citing the first terrain, importing another surface
/// over it keeps that terrain file and the rescue as it was; without a rescue the save prunes it.
#[test]
fn ca08_a_cli_save_keeps_the_terrain_a_rescue_cites() {
    let d = scratch_dir("rescate_cli");
    let (p, second) = project_with_terrain(&d);
    let cited = terrain_files(&d);
    assert_eq!(cited.len(), 1, "{cited:?}");
    let redes: Value = serde_json::from_str(&std::fs::read_to_string(&p).unwrap()).unwrap();
    let rescue = json!({
        "schema": "redes.rescate/1",
        "revision_base": redes["revision"],
        "proyecto": redes,
    })
    .to_string();
    let rescue_path = d.join("p.redes.rescate");
    std::fs::write(&rescue_path, &rescue).unwrap();

    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &second],
        &d,
    );
    let now = terrain_files(&d);
    assert_eq!(now.len(), 2, "{now:?}");
    assert!(now.contains(&cited[0]), "the rescued terrain went: {now:?}");
    assert_eq!(
        std::fs::read_to_string(&rescue_path).unwrap(),
        rescue,
        "the CLI touched the rescue"
    );

    std::fs::remove_file(&rescue_path).unwrap();
    let third = survey(&d, "otro", 90.0);
    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &third],
        &d,
    );
    assert_eq!(
        terrain_files(&d).len(),
        1,
        "without a rescue the old terrains go"
    );
    let _ = std::fs::remove_dir_all(&d);
}
