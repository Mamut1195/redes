//! Contours as input with the real binary (F21-08): the Civil 3D contours of
//! `fixtures/curvas_civil3d/` translated by the ingestion skill enter with `importar topografia`,
//! the false terraces are warned (`W_TOPO_TERRAZAS`) and `--sin-terrazas` flips them away, in the
//! envelope and in the project's `fuentes`.

mod comun;
use comun::scratch_dir;

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/curvas_civil3d")
}

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    (code, envelope)
}

fn import_contours(dir: &Path, extra: &[&str]) -> (String, Value) {
    let project = dir.join("p.redes").to_str().unwrap().to_string();
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "curvas",
            "--crs",
            "EPSG:32717",
            "--salida",
            &project,
        ],
        dir,
    );
    assert_eq!(code, 0, "{j}");
    let survey = fixtures().join("curvas_civil3d.topografia.json");
    let mut args = vec![
        "-p",
        &project,
        "importar",
        "topografia",
        "--archivo",
        survey.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    let (code, j) = run(&args, dir);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["ok"], true, "{j}");
    (project, j)
}

fn warning<'a>(j: &'a Value, code: &str) -> Option<&'a Value> {
    j["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .find(|w| w["code"] == code)
}

#[test]
fn contours_import_with_their_false_terraces_warned() {
    let d = scratch_dir("terrazas");
    let (_, j) = import_contours(&d, &[]);
    let terraces = &j["data"]["calidad"]["terrazas"];
    let total = terraces["total"].as_u64().unwrap();
    assert!(total > 100, "{terraces}");
    assert_eq!(terraces["ubicaciones"].as_array().unwrap().len(), 10);
    let w = warning(&j, "W_TOPO_TERRAZAS").expect("W_TOPO_TERRAZAS");
    assert_eq!(w["severity"], "warning");
    assert!(
        w["message"]
            .as_str()
            .unwrap()
            .starts_with(&format!("{total} triángulo(s) planos")),
        "{w}"
    );
    assert_eq!(w["details"]["total"], total);
    assert!(j["data"]["topografia"].get("sin_terrazas").is_none(), "{j}");
}

#[test]
fn without_terraces_the_flips_are_reported_and_kept_in_the_sources() {
    let d = scratch_dir("sin-terrazas");
    let (project, j) = import_contours(&d, &["--sin-terrazas"]);
    let flips = &j["data"]["topografia"]["sin_terrazas"];
    let before = flips["triangulos_planos_antes"].as_u64().unwrap();
    let after = flips["triangulos_planos_despues"].as_u64().unwrap();
    assert!(before > 100 && after <= 10, "{flips}");
    assert_eq!(
        flips["aristas_volteadas"].as_u64().unwrap(),
        before - after,
        "{flips}"
    );
    assert_eq!(j["data"]["calidad"]["terrazas"]["total"], after, "{j}");
    let notes = j["data"]["topografia"]["avisos"].to_string();
    assert!(notes.contains("--sin-terrazas"), "{notes}");
    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    let source = saved["fuentes"].as_array().unwrap().last().unwrap().clone();
    assert!(
        source["triangulacion"]
            .as_str()
            .is_some_and(|s| s.starts_with("sin terrazas (--sin-terrazas)")),
        "{source}"
    );
}

/// A `redes.plan/1` whose `terreno` is the fixture's contour points, with one manhole.
fn contour_plan(dir: &Path, name: &str) -> PathBuf {
    let survey: Value = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("curvas_civil3d.topografia.json")).unwrap(),
    )
    .unwrap();
    let points = survey["puntos"].as_array().unwrap();
    let terreno: Vec<Value> = points
        .iter()
        .map(|p| serde_json::json!([p["e"], p["n"], p["z"]]))
        .collect();
    let (e, n) = (&points[0]["e"], &points[0]["n"]);
    let plan = serde_json::json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "curvas", "crs": "EPSG:32717" },
        "objetos": [{ "tipo": "nodo", "codigo": "P1", "familia": "saneamiento.pozo",
                      "e": e, "n": n, "cota": 2480.0 }],
        "terreno": terreno
    });
    let path = dir.join(name);
    std::fs::write(&path, plan.to_string()).unwrap();
    path
}

/// F21-08c: a plan delivery with contour terrain flips its false terraces on `importar plan` and
/// on `reimportar` with `--sin-terrazas`, in the envelope, in the quality report and in the
/// project's sources; without the flag the terraces are only warned.
#[test]
fn a_reimported_plan_flips_its_terraces_when_asked() {
    let d = scratch_dir("reimportar-sin-terrazas");
    let project = d.join("p.redes").to_str().unwrap().to_string();
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "curvas",
            "--crs",
            "EPSG:32717",
            "--salida",
            &project,
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let plan = contour_plan(&d, "plan.json");
    let plan = plan.to_str().unwrap();
    let (code, j) = run(
        &[
            "-p",
            &project,
            "importar",
            "plan",
            "--archivo",
            plan,
            "--sin-terrazas",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let flips = &j["data"]["sin_terrazas"];
    assert!(flips["aristas_volteadas"].as_u64().unwrap() > 0, "{j}");

    let (code, j) = run(
        &["-p", &project, "importar", "reimportar", "--archivo", plan],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let terraces = j["data"]["calidad"]["terrazas"]["total"].as_u64().unwrap();
    assert!(warning(&j, "W_TOPO_TERRAZAS").is_some(), "{j}");
    assert_eq!(j["data"]["importacion"]["sin_terrazas"], Value::Null, "{j}");

    let (code, j) = run(
        &[
            "-p",
            &project,
            "importar",
            "reimportar",
            "--archivo",
            plan,
            "--sin-terrazas",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    let flips = &j["data"]["importacion"]["sin_terrazas"];
    let before = flips["triangulos_planos_antes"].as_u64().unwrap();
    let after = flips["triangulos_planos_despues"].as_u64().unwrap();
    assert_eq!(before, terraces, "{flips}");
    assert!(after < before, "{flips}");
    assert_eq!(j["data"]["calidad"]["terrazas"]["total"], after, "{j}");

    let saved: Value = serde_json::from_str(&std::fs::read_to_string(&project).unwrap()).unwrap();
    let source = saved["fuentes"].as_array().unwrap().last().unwrap().clone();
    assert!(
        source["triangulacion"]
            .as_str()
            .is_some_and(|s| s.starts_with("sin terrazas (--sin-terrazas)")),
        "{source}"
    );
    let journal = saved["journal"].as_array().unwrap();
    let last = &journal.last().unwrap()["comando"];
    assert_eq!(last["op"], "reimportar", "{last}");
    assert_eq!(last["sin_terrazas"], true, "{last}");
}

/// A polyline of the DXF: its layer and its vertices (E, N, elevation).
type Polyline = (String, Vec<[f64; 3]>);
/// A TEXT of the DXF: insertion E, N and the text.
type Label = (f64, f64, String);

/// The contour polylines and the labels of the fixture's DXF.
fn dxf_contours() -> (Vec<Polyline>, Vec<Label>) {
    let text = std::fs::read_to_string(fixtures().join("curvas_civil3d.dxf")).unwrap();
    let lines: Vec<&str> = text.lines().map(str::trim).collect();
    let pairs: Vec<(i32, &str)> = lines
        .chunks(2)
        .map(|c| (c[0].parse().unwrap(), c[1]))
        .collect();
    let (mut polylines, mut labels) = (Vec::new(), Vec::new());
    let mut i = 0;
    while i < pairs.len() {
        match pairs[i] {
            (0, "LWPOLYLINE") => {
                let (mut layer, mut z, mut plan) = (String::new(), 0.0, Vec::new());
                i += 1;
                while pairs[i].0 != 0 {
                    match pairs[i] {
                        (8, v) => layer = v.to_string(),
                        (38, v) => z = v.parse().unwrap(),
                        (10, v) => plan.push([v.parse().unwrap(), 0.0]),
                        (20, v) => plan.last_mut().unwrap()[1] = v.parse().unwrap(),
                        _ => {}
                    }
                    i += 1;
                }
                polylines.push((layer, plan.iter().map(|[e, n]| [*e, *n, z]).collect()));
            }
            (0, "POLYLINE") => {
                let (mut layer, mut vertices) = (String::new(), Vec::new());
                i += 1;
                while pairs[i] != (0, "SEQEND") {
                    match pairs[i] {
                        (8, v) if layer.is_empty() => layer = v.to_string(),
                        (0, "VERTEX") => vertices.push([0.0; 3]),
                        (10, v) => vertices.last_mut().unwrap()[0] = v.parse().unwrap(),
                        (20, v) => vertices.last_mut().unwrap()[1] = v.parse().unwrap(),
                        (30, v) => vertices.last_mut().unwrap()[2] = v.parse().unwrap(),
                        _ => {}
                    }
                    i += 1;
                }
                polylines.push((layer, vertices));
            }
            (0, "TEXT") => {
                let (mut e, mut n, mut s) = (0.0, 0.0, String::new());
                i += 1;
                while pairs[i].0 != 0 {
                    match pairs[i] {
                        (10, v) => e = v.parse().unwrap(),
                        (20, v) => n = v.parse().unwrap(),
                        (1, v) => s = v.to_string(),
                        _ => {}
                    }
                    i += 1;
                }
                labels.push((e, n, s));
            }
            _ => i += 1,
        }
    }
    (polylines, labels)
}

fn mm(v: f64) -> i64 {
    (v * 1000.0).round() as i64
}

/// The translation keeps every vertex of every contour with its elevation, one breakline per
/// contour, leaves out the contour drawn without elevation and invents no height.
#[test]
fn the_translation_keeps_every_contour_vertex_with_its_elevation() {
    let (polylines, labels) = dxf_contours();
    let survey: Value = serde_json::from_str(
        &std::fs::read_to_string(fixtures().join("curvas_civil3d.topografia.json")).unwrap(),
    )
    .unwrap();
    let points = survey["puntos"].as_array().unwrap();
    let heights: HashMap<(i64, i64), f64> = points
        .iter()
        .map(|p| {
            (
                (mm(p["e"].as_f64().unwrap()), mm(p["n"].as_f64().unwrap())),
                p["z"].as_f64().unwrap(),
            )
        })
        .collect();
    assert_eq!(heights.len(), points.len(), "two points in one place");
    let layers = ["C-TOPO-MAJR", "C-TOPO-MINR"];
    let mut with_elevation = 0;
    let mut levels = std::collections::BTreeSet::new();
    for (layer, vertices) in &polylines {
        assert!(layers.contains(&layer.as_str()), "{layer}");
        let z = vertices[0][2];
        if z == 0.0 {
            for [e, n, _] in vertices {
                assert!(
                    !heights.contains_key(&(mm(*e), mm(*n))),
                    "a contour without elevation entered"
                );
            }
            continue;
        }
        with_elevation += 1;
        levels.insert(mm(z));
        for [e, n, vz] in vertices {
            assert_eq!(*vz, z, "a contour with two elevations");
            assert_eq!(
                heights.get(&(mm(*e), mm(*n))),
                Some(&z),
                "vertex ({e}, {n}) of {z}"
            );
        }
    }
    assert_eq!(survey["quiebres"].as_array().unwrap().len(), with_elevation);
    for p in points {
        assert_eq!(p["clase"], "quiebre");
        assert!(levels.contains(&mm(p["z"].as_f64().unwrap())), "{p}");
    }
    assert!(!labels.is_empty());
    for (_, _, text) in &labels {
        assert!(
            levels.contains(&mm(text.parse::<f64>().unwrap())),
            "label {text}"
        );
    }
    assert!(survey.get("contorno").is_none());
}
