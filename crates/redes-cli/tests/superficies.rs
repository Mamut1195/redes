//! Several surfaces with the real binary (F21-07): `importar topografia --superficie` and
//! `--agregar`, `superficie listar|referencia|quitar`, the profile with a line per surface, and
//! `ok:false` with a non-zero exit. Quantities and exports do not change with another surface.

use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::{Value, json};

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!(
        "redes-cli-superficies-{name}-{}",
        std::process::id()
    ));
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

fn ok(args: &[&str], dir: &Path) -> Value {
    let (code, j) = run(args, dir);
    assert_eq!(code, 0, "{args:?}: {j}");
    j
}

fn codes(j: &Value) -> Vec<String> {
    j["diagnostics"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|d| d["code"].as_str().map(str::to_string))
        .collect()
}

/// A plane survey of `cols` × 4 points 10 m apart from column `first`, numbered `<prefix>-i-j`.
fn survey(dir: &Path, file: &str, prefix: &str, first: usize, cols: usize, z: f64) -> String {
    let mut puntos = Vec::new();
    for i in first..first + cols {
        for j in 0..4 {
            puntos.push(json!({
                "numero": format!("{prefix}-{i}-{j}"),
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

fn new_project(dir: &Path) -> String {
    let path = dir.join("p.redes").to_str().unwrap().to_string();
    ok(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "p",
            "--crs",
            "EPSG:32717",
            "--salida",
            &path,
        ],
        dir,
    );
    path
}

fn names(listing: &Value) -> Vec<(String, bool)> {
    listing["data"]["superficies"]
        .as_array()
        .unwrap()
        .iter()
        .map(|s| {
            (
                s["nombre"].as_str().unwrap().to_string(),
                s["referencia"].as_bool().unwrap(),
            )
        })
        .collect()
}

#[test]
fn surfaces_are_imported_listed_chosen_and_removed() {
    let d = tempdir("ciclo");
    let p = new_project(&d);
    let a = survey(&d, "lev", "A", 0, 4, 100.0);
    let b = survey(&d, "diseno", "B", 0, 4, 95.0);
    let c = survey(&d, "ampl", "C", 0, 4, 99.0);
    for (file, name) in [(&a, "existente"), (&b, "proyectada"), (&c, "ampliacion")] {
        let j = ok(
            &[
                "-p",
                &p,
                "importar",
                "topografia",
                "--archivo",
                file,
                "--superficie",
                name,
            ],
            &d,
        );
        assert_eq!(j["data"]["topografia"]["superficie"], name, "{j}");
    }
    let listing = ok(&["-p", &p, "superficie", "listar"], &d);
    assert_eq!(
        names(&listing),
        [
            ("existente".into(), true),
            ("proyectada".into(), false),
            ("ampliacion".into(), false)
        ]
    );
    assert_eq!(listing["data"]["superficies"][1]["fuentes"][0], b.as_str());
    let terrain_files = std::fs::read_dir(&d)
        .unwrap()
        .flatten()
        .filter(|e| e.file_name().to_string_lossy().ends_with(".redes-terreno"))
        .count();
    assert_eq!(terrain_files, 3);

    ok(&["-p", &p, "superficie", "referencia", "proyectada"], &d);
    let listing = ok(&["-p", &p, "superficie", "listar"], &d);
    assert_eq!(listing["data"]["referencia"], "proyectada");

    let (code, j) = run(&["-p", &p, "superficie", "referencia", "nada"], &d);
    assert_eq!(
        (code, codes(&j)),
        (1, vec!["E_SUPERFICIE_NO_EXISTE".to_string()])
    );

    // Removing the reference of three leaves none chosen: heights come from no surface.
    let j = ok(&["-p", &p, "superficie", "quitar", "proyectada"], &d);
    assert!(j["data"]["referencia"].is_null(), "{j}");
    assert_eq!(codes(&j), ["W_SUPERFICIE_SIN_REFERENCIA"]);
    let j = ok(&["-p", &p, "validar"], &d);
    assert_eq!(codes(&j), ["W_SUPERFICIE_SIN_REFERENCIA"]);
    let (code, j) = run(&["-p", &p, "importar", "topografia", "--archivo", &a], &d);
    assert_eq!(
        (code, codes(&j)),
        (1, vec!["E_SUPERFICIE_AMBIGUA".to_string()])
    );
    // Two left: removing one leaves the other as the reference.
    let j = ok(&["-p", &p, "superficie", "quitar", "ampliacion"], &d);
    assert_eq!(j["data"]["referencia"], "existente");
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn adding_points_keeps_the_surface_and_says_what_it_had() {
    let d = tempdir("agregar");
    let p = new_project(&d);
    let west = survey(&d, "oeste", "A", 0, 3, 100.0);
    let east = survey(&d, "este", "B", 3, 3, 100.0);
    ok(
        &["-p", &p, "importar", "topografia", "--archivo", &west],
        &d,
    );
    let j = ok(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            &east,
            "--agregar",
        ],
        &d,
    );
    assert_eq!(j["data"]["topografia"]["puntos_previos"], 12, "{j}");
    assert_eq!(j["data"]["topografia"]["puntos"], 24);
    assert_eq!(j["data"]["superficies"][0]["puntos"], 24);

    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            &east,
            "--agregar",
            "--superficie",
            "otra",
        ],
        &d,
    );
    assert_eq!(
        (code, codes(&j)),
        (1, vec!["E_SUPERFICIE_NO_EXISTE".to_string()])
    );
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            &east,
            "--superficie",
            " ",
        ],
        &d,
    );
    assert_eq!(
        (code, codes(&j)),
        (1, vec!["E_SUPERFICIE_NOMBRE".to_string()])
    );
    let (code, j) = run(
        &[
            "-p",
            &p,
            "importar",
            "topografia",
            "--archivo",
            &east,
            "--agregar",
        ],
        &d,
    );
    assert_eq!(code, 3, "{j}");
    assert_eq!(codes(&j), ["E_TOPO_PUNTO"]);
    assert!(
        j["error"]["hint"].as_str().unwrap().contains("--agregar"),
        "{j}"
    );
    let _ = std::fs::remove_dir_all(&d);
}

/// The chain with its synthetic proposed surface: the profile draws both lines, quantities and
/// the DXF are those of the chain alone.
#[test]
fn the_profile_draws_both_surfaces_and_nothing_else_changes() {
    let d = tempdir("cadena");
    let one = d.join("una.redes").to_str().unwrap().to_string();
    let two = d.join("dos.redes").to_str().unwrap().to_string();
    ok(&["proyecto", "cadena", "--salida", &one], &d);
    ok(
        &[
            "proyecto",
            "cadena",
            "--superficie-proyectada-sintetica",
            "--salida",
            &two,
        ],
        &d,
    );
    let listing = ok(&["-p", &two, "superficie", "listar"], &d);
    assert_eq!(
        names(&listing),
        [("existente".into(), true), ("proyectada".into(), false)]
    );
    let svg = d.join("perfil.svg");
    let tramos = "TB-005,TB-006,TB-007,TB-008,TB-009,TB-010,TB-011,TB-012";
    let j = ok(
        &[
            "-p",
            &two,
            "perfil",
            "--tramos",
            tramos,
            "--salida",
            svg.to_str().unwrap(),
        ],
        &d,
    );
    let line = &j["data"]["perfil"]["superficies"][0];
    assert_eq!(line["nombre"], "proyectada");
    let points = line["puntos"].as_array().unwrap();
    assert!(points.iter().any(|q| q["z"].is_null()));
    assert!(points.iter().any(|q| q["z"].is_number()));
    let drawn = std::fs::read_to_string(&svg).unwrap();
    assert!(drawn.contains("proyectada") && drawn.contains("Rasante (referencia)"));
    let plain = ok(&["-p", &one, "perfil", "--tramos", tramos], &d);
    assert!(plain["data"]["perfil"]["superficies"].is_null());
    assert_eq!(
        plain["data"]["perfil"]["rasante"],
        j["data"]["perfil"]["rasante"]
    );

    let quantities = |p: &str| ok(&["-p", p, "cantidades"], &d)["data"].clone();
    assert_eq!(quantities(&one), quantities(&two));
    let dxf = |p: &str, out: &str| {
        let path = d.join(out);
        ok(
            &[
                "-p",
                p,
                "exportar",
                "dxf",
                "--salida",
                path.to_str().unwrap(),
            ],
            &d,
        );
        std::fs::read_to_string(path).unwrap()
    };
    assert_eq!(dxf(&one, "una.dxf"), dxf(&two, "dos.dxf"));
    let _ = std::fs::remove_dir_all(&d);
}

#[test]
fn the_schema_lists_the_surface_codes() {
    let d = tempdir("esquema");
    let j = ok(&["esquema"], &d);
    let listed = j["data"]["codigos_error"].to_string();
    for code in [
        "E_SUPERFICIE_NO_EXISTE",
        "E_SUPERFICIE_NOMBRE",
        "E_SUPERFICIE_AMBIGUA",
        "E_SUPERFICIE_AGREGAR",
        "W_SUPERFICIE_SIN_REFERENCIA",
    ] {
        assert!(listed.contains(code), "{code}");
    }
    let _ = std::fs::remove_dir_all(&d);
}

/// RD-T1 (D29): a second surface in another vertical datum goes in with `W_DATUM_SUPERFICIES`;
/// one in the same datum, without it.
#[test]
fn a_surface_in_another_vertical_datum_is_warned_of() {
    let d = tempdir("datum");
    let p = new_project(&d);
    let a = survey(&d, "lev", "A", 0, 4, 100.0);
    let b = survey(&d, "diseno", "B", 0, 4, 95.0);
    let c = survey(&d, "igm", "C", 0, 4, 99.0);
    let doc: Value = serde_json::from_str(&std::fs::read_to_string(&c).unwrap()).unwrap();
    let mut doc = doc;
    doc["datum_vertical"] = json!("nivelacion_igm");
    std::fs::write(&c, doc.to_string()).unwrap();
    let import = |file: &str, name: &str| {
        ok(
            &[
                "-p",
                &p,
                "importar",
                "topografia",
                "--archivo",
                file,
                "--superficie",
                name,
            ],
            &d,
        )
    };
    import(&a, "existente");
    let same = import(&b, "proyectada");
    assert!(
        !codes(&same).contains(&"W_DATUM_SUPERFICIES".to_string()),
        "{same}"
    );
    let mixed = import(&c, "ampliacion");
    let mix: Vec<&Value> = mixed["diagnostics"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|w| w["code"] == "W_DATUM_SUPERFICIES")
        .collect();
    assert_eq!(mix.len(), 2, "one per other surface: {mixed}");
    assert!(
        mix[0]["message"].as_str().unwrap().contains("EGM2008"),
        "{mixed}"
    );
    assert_eq!(mix[0]["severity"], "warning", "{mixed}");
    let listing = ok(&["-p", &p, "superficie", "listar"], &d);
    assert_eq!(names(&listing).len(), 3, "the surface went in");
}
