//! LAS clouds and large grids as terrain with the real binary (F21-06d): a synthetic flight
//! over the bench site (ground, roofs, low noise and withheld returns) enters with
//! `importar topografia`, keeping only the classes asked for; LAZ, a missing CRS, a cloud without
//! ground and cloud options on a survey file fail with their codes; a grid alone is triangulated
//! cell by cell.

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::demo_las::{LasCrs, LasLayout, LasSite, LasWritten, write_site_las};
use serde_json::Value;

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-las-{name}-{}", std::process::id()));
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
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap_or(Value::Null);
    assert_eq!(
        envelope["ok"] == true,
        code == 0,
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

fn new_project(dir: &Path) -> String {
    let project = dir.join("p.redes").to_str().unwrap().to_string();
    let (code, j) = run(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "nube",
            "--crs",
            "EPSG:32717",
            "--salida",
            &project,
        ],
        dir,
    );
    assert_eq!(code, 0, "{j}");
    project
}

/// 20 000 ground returns over the village corner of the bench site, with roofs, low noise and
/// withheld returns.
fn village(dir: &Path, name: &str, layout: LasLayout, crs: LasCrs) -> (PathBuf, LasWritten) {
    let mut site = LasSite::whole(20_000, layout, crs);
    site.extent = [2100.0, 1100.0, 2700.0, 1700.0];
    let path = dir.join(name);
    let written = write_site_las(&path, &site).unwrap();
    (path, written)
}

fn import(project: &str, file: &Path, extra: &[&str], dir: &Path) -> (i32, Value) {
    let mut args = vec![
        "-p",
        project,
        "importar",
        "topografia",
        "--archivo",
        file.to_str().unwrap(),
    ];
    args.extend_from_slice(extra);
    run(&args, dir)
}

fn saved_sources(project: &str) -> Vec<Value> {
    let text = std::fs::read_to_string(project).unwrap();
    let doc: Value = serde_json::from_str(&text).unwrap();
    doc["fuentes"].as_array().cloned().unwrap_or_default()
}

#[test]
fn a_classified_cloud_enters_with_its_ground_only() {
    let d = tempdir("suelo");
    let project = new_project(&d);
    let (cloud, written) = village(&d, "vuelo.las", LasLayout::V14Format6, LasCrs::Wkt);
    let (code, j) = import(&project, &cloud, &[], &d);
    assert_eq!(code, 0, "{j}");
    let topo = &j["data"]["topografia"];
    let las = &topo["las"];
    let ground = written.by_class.iter().find(|c| c.0 == 2).unwrap().1;
    assert_eq!(las["version"], "1.4");
    assert_eq!(las["formato_puntos"], 6);
    assert_eq!(las["puntos_archivo"], written.records);
    assert_eq!(las["retenidos"], written.withheld);
    assert_eq!(las["conservados"], ground - written.withheld);
    assert_eq!(las["clases_pedidas"], serde_json::json!([2]));
    let classes: Vec<(u64, bool)> = las["por_clase"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| {
            (
                c["clase"].as_u64().unwrap(),
                c["conservada"].as_bool().unwrap(),
            )
        })
        .collect();
    assert_eq!(classes, vec![(2, true), (6, false), (7, false)]);
    assert_eq!(las["crs_origen"], "archivo (WKT)");
    assert_eq!(topo["datum_vertical"], "egm2008");
    assert_eq!(topo["puntos"], ground - written.withheld);
    assert_eq!(topo["vertices_tin"], ground - written.withheld);
    let e = &las["limites"]["e"];
    assert!(
        e[0].as_f64().unwrap() >= 760_050.0 && e[1].as_f64().unwrap() <= 760_650.0,
        "{e}"
    );
    let z = &las["limites"]["z"];
    assert!(
        z[1].as_f64().unwrap() - z[0].as_f64().unwrap() < 60.0,
        "no roof nor withheld: {z}"
    );
    let fuente = saved_sources(&project).pop().unwrap();
    assert_eq!(fuente["formato"], "las");
    assert_eq!(fuente["crs"], "EPSG:32717");
    assert!(
        fuente["app"].as_str().unwrap().starts_with("LAS 1.4"),
        "{fuente}"
    );
    assert!(fuente.get("aligerado").is_none(), "{fuente}");
}

#[test]
fn a_cloud_without_its_crs_takes_the_command_line_one() {
    let d = tempdir("crs");
    let project = new_project(&d);
    let (cloud, _) = village(&d, "sin-crs.las", LasLayout::V12Format3, LasCrs::Missing);
    let (code, j) = import(&project, &cloud, &[], &d);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_CRS"], "{j}");
    let (code, j) = import(&project, &cloud, &["--crs", "EPSG:32717"], &d);
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["data"]["topografia"]["las"]["crs_origen"], "--crs");
    assert_eq!(j["data"]["topografia"]["las"]["version"], "1.2");
    let (geo, _) = village(&d, "claves.las", LasLayout::V12Format3, LasCrs::GeoKeys);
    let (code, j) = import(&project, &geo, &["--crs", "EPSG:32718"], &d);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_CRS"], "{j}");
}

#[test]
fn a_laz_cloud_and_a_cloud_without_ground_fail_with_their_codes() {
    let d = tempdir("errores");
    let project = new_project(&d);
    let (cloud, _) = village(&d, "vuelo.las", LasLayout::V12Format3, LasCrs::GeoKeys);
    let mut bytes = std::fs::read(&cloud).unwrap();
    bytes[104] |= 0x80;
    let laz = d.join("vuelo.laz");
    std::fs::write(&laz, bytes).unwrap();
    let (code, j) = import(&project, &laz, &[], &d);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_LAS_LAZ"], "{j}");
    assert!(j.to_string().contains("pdal translate"), "{j}");
    let (code, j) = import(&project, &cloud, &["--clases", "9"], &d);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_LAS_SIN_CLASES"], "{j}");
    let mut bytes = std::fs::read(&cloud).unwrap();
    bytes[25] = 0;
    let old = d.join("viejo.las");
    std::fs::write(&old, bytes).unwrap();
    let (code, j) = import(&project, &old, &[], &d);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_LAS_FORMATO"], "{j}");
}

#[test]
fn thinning_is_asked_for_and_recorded() {
    let d = tempdir("paso");
    let project = new_project(&d);
    let (cloud, written) = village(&d, "vuelo.las", LasLayout::V14Format6, LasCrs::Wkt);
    let (code, j) = import(&project, &cloud, &["--paso", "10"], &d);
    assert_eq!(code, 0, "{j}");
    let thinning = &j["data"]["topografia"]["las"]["aligerado"];
    let ground = written.by_class.iter().find(|c| c.0 == 2).unwrap().1;
    assert_eq!(thinning["antes"], ground - written.withheld);
    let after = thinning["despues"].as_u64().unwrap();
    assert!(after < ground / 4 && after > 2_000, "{thinning}");
    assert_eq!(j["data"]["topografia"]["puntos"], after);
    let fuente = saved_sources(&project).pop().unwrap();
    assert!(
        fuente["aligerado"]
            .as_str()
            .unwrap()
            .starts_with("--paso 10 m"),
        "{fuente}"
    );
    assert!(
        fuente["aligerado"]
            .as_str()
            .unwrap()
            .contains("más cercano al centro"),
        "RD-T5: {fuente}"
    );
    assert_eq!(j["data"]["topografia"]["las"]["solape"], 0, "RD-T6: {j}");
    let (code, j) = import(&project, &cloud, &["--paso", "10", "--paso-mas-bajo"], &d);
    assert_eq!(code, 0, "{j}");
    let fuente = saved_sources(&project).pop().unwrap();
    assert!(
        fuente["aligerado"].as_str().unwrap().contains("más bajo"),
        "{fuente}"
    );
    let (code, _) = import(&project, &cloud, &["--paso-mas-bajo"], &d);
    assert_ne!(code, 0, "--paso-mas-bajo needs --paso");
    let (code, j) = import(&project, &cloud, &["--paso", "0"], &d);
    assert_ne!(code, 0);
    assert_eq!(codes(&j), ["E_ARG_INVALID"], "{j}");
}

#[test]
fn cloud_options_are_refused_for_a_survey_file() {
    let d = tempdir("json");
    let project = new_project(&d);
    let grid = d.join("malla.topografia.json");
    let mut out = std::fs::File::create(&grid).unwrap();
    redes_core::demo_terrain::write_grid_json(&mut out, 2_000).unwrap();
    drop(out);
    for extra in [
        &["--clases", "2"][..],
        &["--paso", "5"],
        &["--datum-vertical", "egm96"],
    ] {
        let (code, j) = import(&project, &grid, extra, &d);
        assert_ne!(code, 0, "{extra:?}");
        assert_eq!(codes(&j), ["E_ARG_INVALID"], "{extra:?}: {j}");
    }
}

/// A grid alone: two triangles per cell, none over the pond's nodata nodes, and the
/// triangulation said in the envelope and in `fuentes`.
#[test]
fn a_grid_alone_is_triangulated_cell_by_cell() {
    let d = tempdir("malla");
    let project = new_project(&d);
    let grid = d.join("malla.topografia.json");
    let mut out = std::fs::File::create(&grid).unwrap();
    let shape = redes_core::demo_terrain::write_grid_json(&mut out, 40_000).unwrap();
    drop(out);
    assert!(shape.nodata_nodes > 0, "{shape:?}");
    let (code, j) = import(&project, &grid, &[], &d);
    assert_eq!(code, 0, "{j}");
    let topo = &j["data"]["topografia"];
    assert_eq!(
        topo["triangulacion_malla"],
        "dos triángulos por celda, diagonal noroeste–sureste"
    );
    let cells = (shape.rows - 1) * (shape.cols - 1);
    let tris = topo["triangulos"].as_u64().unwrap() as usize;
    assert!(
        tris < 2 * cells && tris > 2 * cells - 8 * shape.nodata_nodes,
        "{tris} of {cells} cells"
    );
    assert!(
        topo["avisos"]
            .as_array()
            .unwrap()
            .iter()
            .any(|a| a.as_str().unwrap().contains("sin dato")),
        "{topo}"
    );
    let fuente = saved_sources(&project).pop().unwrap();
    assert!(
        fuente["triangulacion"]
            .as_str()
            .unwrap()
            .starts_with("malla: dos triángulos por celda"),
        "{fuente}"
    );
}

#[test]
fn the_schema_lists_the_las_codes() {
    let d = tempdir("esquema");
    let (_, j) = run(&["esquema"], &d);
    let text = j.to_string();
    for code in ["E_LAS_FORMATO", "E_LAS_LAZ", "E_LAS_SIN_CLASES"] {
        assert!(text.contains(&format!("\"{code}\"")), "{code}");
    }
    assert!(text.contains("LAS 1.2–1.4"));
}
