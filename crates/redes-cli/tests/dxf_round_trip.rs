//! Round trip through Redes' own DXF with the real binary (RD-B1, RD-I1): `exportar dxf` and then
//! `importar dxf` into a new project gives back the same objects, heights and missing data, and an
//! import that leaves something out says so object by object.

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str], dir: &Path) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let stdout = String::from_utf8_lossy(&out.stdout).to_string();
    let v: serde_json::Value = serde_json::from_str(&stdout)
        .unwrap_or_else(|e| panic!("not an envelope ({e}): {stdout:?}"));
    let code = out.status.code().unwrap_or(-1);
    assert_eq!(
        v["ok"].as_bool() == Some(false),
        code != 0,
        "ok:false ⇔ exit code ≠ 0: {v}"
    );
    v
}

fn run_ok(args: &[&str], dir: &Path) -> serde_json::Value {
    let v = run(args, dir);
    assert_eq!(v["ok"], true, "{args:?}: {v}");
    v
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-cli-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).expect("temporary folder");
    d
}

fn core_fixture(name: &str) -> String {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../redes-core/tests/fixtures")
        .join(name)
        .display()
        .to_string()
}

fn new_project(dir: &Path, file: &str) {
    run_ok(
        &[
            "proyecto",
            "nuevo",
            "--nombre",
            "vuelta",
            "--crs",
            "EPSG:32717",
            "--salida",
            file,
        ],
        dir,
    );
}

/// Imports the plan, exports the DXF, imports it into a new project and returns the second
/// import's envelope and the `proyecto diff` between both projects.
fn round_trip(dir: &Path, plan: &str) -> (serde_json::Value, serde_json::Value) {
    new_project(dir, "a.redes");
    run_ok(
        &[
            "-p",
            "a.redes",
            "importar",
            "plan",
            "--archivo",
            &core_fixture(plan),
        ],
        dir,
    );
    run_ok(
        &["-p", "a.redes", "exportar", "dxf", "--salida", "red.dxf"],
        dir,
    );
    new_project(dir, "b.redes");
    let back = run_ok(
        &["-p", "b.redes", "importar", "dxf", "--archivo", "red.dxf"],
        dir,
    );
    let diff = run_ok(
        &["proyecto", "diff", "--a", "a.redes", "--b", "b.redes"],
        dir,
    );
    (back, diff)
}

/// RD-B1: the EPANET network (junctions with only `cota_eje`) comes back whole: 9 of 9 nodes,
/// 6 of 6 pipes, same codes, ends and heights, nothing discarded and nothing to diff.
#[test]
fn the_pressure_network_comes_back_whole() {
    let dir = tempdir("rt-epanet");
    let (back, diff) = round_trip(&dir, "epanet_si_lps.plan.json");
    let data = &back["data"];
    assert_eq!(
        (&data["nodos"], &data["arcos"], &data["descartados"]),
        (&9.into(), &6.into(), &0.into()),
        "{data}"
    );
    assert_eq!(back["warnings"].as_array().map(Vec::len), Some(0), "{back}");
    assert_eq!(diff["data"]["resumen"]["sin_cambios"], true, "{diff}");
    // The DXF stands each junction on its declared axis height, never on Z = 0.
    let dxf = std::fs::read_to_string(dir.join("red.dxf")).unwrap();
    assert!(
        dxf.contains(
            "66\n1\n2\nAX_ACCESORIO_DE_TUBERIA\n10\n759505.0000\n20\n9795005.0000\n30\n2480.0000\n"
        ),
        "NB at its cota_eje"
    );
}

/// RD-I1: the SWMM network keeps its missing data: the Z interpolated between the ends stays
/// drawing (`sin_dato.cota_vertices`), so `proyecto diff` finds nothing.
#[test]
fn the_gravity_network_keeps_its_missing_data() {
    let dir = tempdir("rt-swmm");
    let (back, diff) = round_trip(&dir, "swmm_si_cms.plan.json");
    assert_eq!(back["data"]["descartados"], 0, "{back}");
    assert_eq!(diff["data"]["resumen"]["sin_cambios"], true, "{diff}");
}

/// RD-B1: an object that does not get in is a `W_OBJETO_DESCARTADO` warning with its reason, one
/// per object, and `data.descartados` counts them; the rest of the drawing is imported.
#[test]
fn discarded_objects_are_warned_and_counted() {
    let dir = tempdir("rt-discarded");
    let text = |s: &str| format!("0\nTEXT\n8\nREDES_INFO\n10\n0\n20\n0\n30\n0\n1\n{s}\n");
    let lines = [
        "REDES|1|CRS|EPSG:32717",
        "REDES|1|N|saneamiento.pozo|inspeccion|PZ-1|pendiente|758000|9797000||2498|2500",
        "REDES|1|N|saneamiento.pozo|inspeccion|PZ-2|pendiente|758040|9797000||2497|2499",
        "REDES|1|N|saneamiento.pozo|inspeccion|PZ-3|pendiente|758080|9797000|||",
        "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-1|pendiente|200|758000,9797000,2498;758040,9797000,2497|||PZ-1|PZ-2|",
        "REDES|1|L|saneamiento.tuberia|colector_sanitario|CL-2|pendiente|200|758040,9797000,2497;758080,9797000,2496|||PZ-2|PZ-3|",
    ];
    let body: String = lines.iter().map(|l| text(l)).collect();
    std::fs::write(
        dir.join("red.dxf"),
        format!("0\nSECTION\n2\nENTITIES\n{body}0\nENDSEC\n0\nEOF\n"),
    )
    .unwrap();
    new_project(&dir, "p.redes");
    let v = run_ok(
        &["-p", "p.redes", "importar", "dxf", "--archivo", "red.dxf"],
        &dir,
    );
    assert_eq!(
        (&v["data"]["nodos"], &v["data"]["arcos"]),
        (&2.into(), &1.into())
    );
    assert_eq!(v["data"]["descartados"], 2, "{v}");
    let warnings = v["warnings"].as_array().expect("warnings");
    assert_eq!(warnings.len(), 2, "{v}");
    for (w, code) in warnings.iter().zip(["PZ-3", "CL-2"]) {
        assert_eq!(w["code"], "W_OBJETO_DESCARTADO", "{w}");
        assert!(w["message"].as_str().unwrap().contains(code), "{w}");
    }
    let schema = run_ok(&["esquema"], &dir);
    let codes = schema["data"]["codigos_error"].as_array().unwrap();
    assert!(
        codes.iter().any(|c| c[0] == "W_OBJETO_DESCARTADO"),
        "registered in `redes esquema`"
    );
}
