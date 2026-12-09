//! F19-06 (D94): every DXF Redes writes is an R12 file AutoCAD opens. The demos `cadena` and
//! `ciudad` go out through the real binary as the round-trip DXF (also with contours and terrain),
//! the plan and the profiles, and each file passes the R12 checker of `tests/r12`.

mod comun;
mod r12;
use comun::scratch_dir;

use std::path::Path;
use std::process::Command;

fn run(args: &[&str], dir: &Path) -> serde_json::Value {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let v: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not an envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    assert_eq!(v["ok"], true, "{args:?}: {v}");
    v
}

const EXPORTS: [(&str, &[&str]); 4] = [
    ("ida-y-vuelta.dxf", &["exportar", "dxf"]),
    (
        "ida-y-vuelta-terreno.dxf",
        &["exportar", "dxf", "--curvas", "5", "--terreno"],
    ),
    ("planta.dxf", &["exportar", "planta", "--curvas", "5"]),
    ("perfiles.dxf", &["exportar", "perfiles", "--todos"]),
];

fn check_demo(demo: &str) {
    let dir = scratch_dir(&format!("r12-{demo}"));
    run(&["proyecto", demo, "--salida", "p.redes"], &dir);
    let mut failures = Vec::new();
    for (file, command) in EXPORTS {
        let mut args = vec!["-p", "p.redes"];
        args.extend_from_slice(command);
        args.extend_from_slice(&["--salida", file]);
        run(&args, &dir);
        let bytes = std::fs::read(dir.join(file)).expect("written");
        if !r12::problems(&bytes).is_empty() {
            failures.push(r12::report(&format!("{demo}/{file}"), &bytes, 8));
        }
    }
    assert!(failures.is_empty(), "{failures:#?}");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn the_chain_goes_out_as_r12_files_autocad_opens() {
    check_demo("cadena");
}

#[test]
fn the_city_goes_out_as_r12_files_autocad_opens() {
    check_demo("ciudad");
}

/// Checks every `.dxf` of the folder `REDES_DXF_R12` names, recursively: the delivered files of a
/// review (`out\revisar\`). Run by hand with `--ignored`.
#[test]
#[ignore = "checks the folder REDES_DXF_R12 names"]
fn the_dxf_files_of_a_folder_are_r12() {
    let Some(root) = std::env::var_os("REDES_DXF_R12") else {
        return;
    };
    let mut pending = vec![std::path::PathBuf::from(root)];
    let mut reports = Vec::new();
    let mut checked = 0;
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).expect("a folder").flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("dxf"))
            {
                let bytes = std::fs::read(&path).expect("readable");
                checked += 1;
                let problems = r12::problems(&bytes);
                eprintln!("{}: {} problemas", path.display(), problems.len());
                if !problems.is_empty() {
                    reports.push(r12::report(&path.display().to_string(), &bytes, 12));
                }
            }
        }
    }
    assert!(checked > 0, "no .dxf under the folder");
    assert!(reports.is_empty(), "{reports:#?}");
}
