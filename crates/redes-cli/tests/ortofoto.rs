//! `redes importar ortofoto` with the real binary (F21-03): the CRS is declared or it is
//! `E_CRS`, the georeference comes with the image or it is `E_ORTOFOTO_GEORREF`, the envelope
//! says size, resolution, extent and coverage, `ok:false` goes with a non-zero exit, and the
//! photo changes nothing but the view: quantities, `validar` and the DXF stay as they were.

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::ortho_file::{Rgba, RgbaImage};
use serde_json::Value;

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-ortofoto-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn run(args: &[&str], dir: &Path) -> (i32, Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    let code = out.status.code().unwrap_or(-1);
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(
        envelope["ok"].as_bool(),
        Some(code == 0),
        "ok:false ⇔ exit ≠ 0: {envelope}"
    );
    (code, envelope)
}

fn codes(j: &Value) -> Vec<String> {
    j["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str().map(str::to_string))
        .collect()
}

/// The city demo and a PNG over the west half of its terrain at 4 m/px, with its world file.
fn city_with_half_photo(dir: &Path) -> (String, PathBuf) {
    let project = dir.join("ciudad.redes");
    let path = project.to_str().unwrap().to_string();
    let (code, j) = run(&["proyecto", "ciudad", "--salida", &path], dir);
    assert_eq!(code, 0, "{j}");
    let b = redes_core::demo_city::ciudad()
        .unwrap()
        .terrain
        .unwrap()
        .bbox;
    let px = 4.0;
    let png = dir.join("mitad.png");
    RgbaImage::from_pixel(
        (b.width() / 2.0 / px) as u32,
        (b.height() / px).ceil() as u32,
        Rgba([90, 120, 70, 255]),
    )
    .save(&png)
    .unwrap();
    std::fs::write(
        png.with_extension("pgw"),
        format!(
            "{px}\n0\n0\n-{px}\n{}\n{}\n",
            b.xmin + px / 2.0,
            b.ymax - px / 2.0
        ),
    )
    .unwrap();
    (path, png)
}

fn photo_files(dir: &Path) -> Vec<String> {
    std::fs::read_dir(dir)
        .unwrap()
        .flatten()
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.ends_with(".redes-ortofoto"))
        .collect()
}

#[test]
fn the_crs_and_the_georeference_are_declared_never_assumed() {
    let dir = tempdir("errores");
    let (p, png) = city_with_half_photo(&dir);
    let png = png.to_str().unwrap();
    let (code, j) = run(&["-p", &p, "importar", "ortofoto", png], &dir);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_CRS"], "{j}");
    std::fs::remove_file(dir.join("mitad.pgw")).unwrap();
    let (code, j) = run(
        &["-p", &p, "importar", "ortofoto", png, "--crs", "EPSG:32717"],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_ORTOFOTO_GEORREF"], "{j}");
    std::fs::write(dir.join("roto.png"), b"esto no es una imagen").unwrap();
    std::fs::write(dir.join("roto.pgw"), "1\n0\n0\n-1\n0\n0\n").unwrap();
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "ortofoto",
            "roto.png",
            "--crs",
            "EPSG:32717",
        ],
        &dir,
    );
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_ORTOFOTO"], "{j}");
    assert!(photo_files(&dir).is_empty());
}

#[test]
fn the_import_reports_the_photo_and_what_it_misses() {
    let dir = tempdir("importa");
    let (p, png) = city_with_half_photo(&dir);
    let png = png.to_str().unwrap();
    let args = ["-p", &p, "importar", "ortofoto", png, "--crs", "EPSG:32717"];
    let (code, dry) = run(&[&["--dry-run"][..], &args[..]].concat(), &dir);
    assert_eq!(code, 0, "{dry}");
    assert!(photo_files(&dir).is_empty(), "--dry-run writes nothing");
    let (code, j) = run(&args, &dir);
    assert_eq!(code, 0, "{j}");
    let o = &j["data"]["ortofoto"];
    assert_eq!(o["m_por_px"], serde_json::json!([4.0, 4.0]));
    assert_eq!(
        o["remuestreo"].as_str().unwrap().split(':').next(),
        Some("ninguno")
    );
    let coverage = o["cobertura_terreno"].as_f64().unwrap();
    assert!((0.3..0.7).contains(&coverage), "{coverage}");
    assert!(o["red_fuera"].as_u64().unwrap() > 0);
    assert_eq!(
        codes(&j),
        ["W_ORTOFOTO_NO_CUBRE_TERRENO", "W_ORTOFOTO_NO_CUBRE_RED"]
    );
    assert_eq!(dry["data"]["ortofoto"]["ancho_px"], o["ancho_px"]);
    assert!(dry["data"]["ortofoto"]["archivo"].is_null(), "{dry}");
    assert_eq!(photo_files(&dir).len(), 1);
    // The envelope names the tile file the save wrote beside the project (F15-14d).
    assert_eq!(o["archivo"].as_str(), Some(photo_files(&dir)[0].as_str()));
    let (_, info) = run(&["-p", &p, "proyecto", "info"], &dir);
    let recorded = &info["data"]["ortofoto"];
    assert_eq!(recorded["fuente"], "mitad.png");
    assert_eq!(recorded["crs"], "EPSG:32717");
    assert!(recorded["problema"].is_null());
    // A missing pyramid does not stop the project: it opens without the photo and says why.
    std::fs::remove_file(dir.join(&photo_files(&dir)[0])).unwrap();
    let (code, info) = run(&["-p", &p, "proyecto", "info"], &dir);
    assert_eq!(code, 0, "{info}");
    let problem = info["data"]["ortofoto"]["problema"].as_str().unwrap();
    assert!(problem.starts_with("E_ORTOFOTO_INVALIDA"), "{problem}");
}

/// The photo is drawn and nothing else: quantities, `validar` and the DXF do not change, and
/// the DXF carries no orthophoto.
#[test]
fn the_photo_changes_no_output() {
    let dir = tempdir("salidas");
    let (p, png) = city_with_half_photo(&dir);
    let outputs = |tag: &str| {
        let dxf = dir.join(format!("{tag}.dxf"));
        let (code, _) = run(
            &[
                "-p",
                &p,
                "exportar",
                "dxf",
                "--salida",
                dxf.to_str().unwrap(),
            ],
            &dir,
        );
        assert_eq!(code, 0);
        let (_, quantities) = run(&["-p", &p, "cantidades"], &dir);
        let (_, check) = run(&["-p", &p, "--dry-run", "validar"], &dir);
        (
            std::fs::read_to_string(dxf).unwrap(),
            quantities["data"].clone(),
            check["data"].clone(),
        )
    };
    let before = outputs("antes");
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "ortofoto",
            png.to_str().unwrap(),
            "--crs",
            "EPSG:32717",
        ],
        &dir,
    );
    assert_eq!(code, 0, "{j}");
    let after = outputs("despues");
    assert_eq!(before.1, after.1, "quantities");
    assert_eq!(before.2, after.2, "validar");
    let strip = |dxf: &str| {
        dxf.lines()
            .filter(|l| !l.contains("revision") && !l.contains("REVISION"))
            .collect::<Vec<_>>()
            .join("\n")
    };
    assert_eq!(strip(&before.0), strip(&after.0), "the DXF");
    assert!(!after.0.to_lowercase().contains("ortofoto"));
}

#[test]
fn the_schema_lists_the_command_and_its_codes() {
    let dir = tempdir("esquema");
    let (_, j) = run(&["esquema"], &dir);
    let text = j.to_string();
    for code in [
        "E_ORTOFOTO",
        "E_ORTOFOTO_GEORREF",
        "E_ORTOFOTO_GRANDE",
        "E_ORTOFOTO_INVALIDA",
        "W_ORTOFOTO_NO_CUBRE_TERRENO",
        "W_ORTOFOTO_NO_CUBRE_RED",
        "W_ORTOFOTO_SIN_TERRENO",
    ] {
        assert!(text.contains(&format!("\"{code}\"")), "{code}");
    }
    assert!(text.contains("importar ortofoto") || text.contains("importar.ortofoto"));
}
