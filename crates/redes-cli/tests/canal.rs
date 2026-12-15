//! The CLI's review commands go through the change channel (F15-14b, D50): one place saves, and
//! only what changed the project is written; `--dry-run` works on a copy and writes nothing.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};
use std::process::Command;

fn run(args: &[&str], dir: &Path) -> (i32, serde_json::Value) {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let envelope = serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "not an envelope ({e}): {}",
            String::from_utf8_lossy(&out.stdout)
        )
    });
    (out.status.code().unwrap_or(-1), envelope)
}

/// A demo project written by hand with extra blank space: any save, even of the same project,
/// rewrites it, so «byte-identical» proves nothing was saved.
fn padded_demo(dir: &Path) -> (PathBuf, String, String) {
    let path = dir.join("p.redes");
    let p = path.to_str().unwrap();
    let (code, _) = run(&["proyecto", "demo", "--salida", p], dir);
    assert_eq!(code, 0);
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let node = saved["nodes"][0]["code"].as_str().unwrap().to_string();
    let link = saved["links"][0]["code"].as_str().unwrap().to_string();
    std::fs::write(
        &path,
        format!("{}\n\n\n", serde_json::to_string(&saved).unwrap()),
    )
    .unwrap();
    (path, node, link)
}

fn revision_on_disk(path: &Path) -> u64 {
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    saved["revision"].as_u64().unwrap()
}

#[test]
fn a_dry_run_review_writes_nothing_and_names_the_file_as_it_is() {
    let d = scratch_dir("dry");
    let (path, node, link) = padded_demo(&d);
    let p = path.to_str().unwrap();
    let before = std::fs::read(&path).unwrap();
    let revision = revision_on_disk(&path);
    for args in [
        vec!["observar", "--codigo", &node, "--texto", "Tapa"],
        vec!["aprobar", "--codigo", &link],
        vec!["reabrir", "--codigo", &link],
    ] {
        let mut all = vec!["--dry-run", "-p", p, "objeto"];
        all.extend(args.iter().copied());
        let (code, j) = run(&all, &d);
        assert_eq!(code, 0, "{all:?}: {j}");
        assert_eq!(j["data"]["dry_run"], true, "{j}");
        assert_eq!(j["project"]["revision"], revision, "{all:?}: {j}");
        assert_eq!(std::fs::read(&path).unwrap(), before, "{all:?} wrote");
    }
    // What it would do is still told: the remark it would add and the state it would leave.
    let (_, j) = run(
        &[
            "--dry-run",
            "-p",
            p,
            "objeto",
            "observar",
            "--codigo",
            &node,
            "--texto",
            "Tapa",
        ],
        &d,
    );
    assert_eq!(j["data"]["id"], 1, "{j}");
    assert_eq!(j["data"]["estado"], "observado", "{j}");
}

#[test]
fn a_refused_review_leaves_the_file_byte_identical() {
    let d = scratch_dir("refused");
    let (path, node, _) = padded_demo(&d);
    let p = path.to_str().unwrap();
    let before = std::fs::read(&path).unwrap();
    for (args, code, hint) in [
        (vec!["observar", "--codigo", &node], 2, "--texto"),
        (
            vec!["observar", "--codigo", "NO-EXISTE", "--texto", "x"],
            4,
            "redes objeto lista",
        ),
        (
            vec!["cerrar-observacion", "--codigo", &node, "--id", "9"],
            4,
            "redes objeto observaciones",
        ),
    ] {
        let mut all = vec!["-p", p, "objeto"];
        all.extend(args.iter().copied());
        let (exit, j) = run(&all, &d);
        assert_eq!(j["ok"], false, "{all:?}: {j}");
        assert_eq!(exit, code, "{all:?}: {j}");
        assert!(
            j["error"]["hint"].as_str().unwrap().contains(hint),
            "{all:?}: {j}"
        );
        assert_eq!(std::fs::read(&path).unwrap(), before, "{all:?} wrote");
    }
    // Approving a project with objects pending is refused by the core and writes nothing.
    let (exit, j) = run(&["-p", p, "proyecto", "aprobar"], &d);
    assert_eq!((exit, &j["error"]["code"]), (3, &"E_STATE_PENDING".into()));
    assert_eq!(std::fs::read(&path).unwrap(), before);
}

#[test]
fn an_applied_review_is_saved_with_its_command() {
    let d = scratch_dir("applied");
    let (path, node, _) = padded_demo(&d);
    let p = path.to_str().unwrap();
    let revision = revision_on_disk(&path);
    let (code, j) = run(
        &[
            "-p", p, "objeto", "observar", "--codigo", &node, "--texto", "Tapa",
        ],
        &d,
    );
    assert_eq!(code, 0, "{j}");
    assert_eq!(j["project"]["revision"], revision + 1, "{j}");
    assert_eq!(revision_on_disk(&path), revision + 1);
    let saved: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
    let last = saved["journal"].as_array().unwrap().last().unwrap();
    assert_eq!(
        last["comando"],
        serde_json::json!({"op": "observar", "codigo": node, "texto": "Tapa"})
    );
}

/// One place writes a project: the end of `run` (and the commands that create one), through one
/// function, the held save that checks the revision on disk (D147). No list of command names
/// decides it any more (D50), and no save that skips the hold is called.
#[test]
fn the_cli_writes_a_project_in_one_place() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut calls = Vec::new();
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().is_some_and(|e| e == "rs") {
            let text = std::fs::read_to_string(&path).unwrap();
            for (n, line) in text.lines().enumerate() {
                if line.contains("api::guardar_retenido(") {
                    calls.push(format!("{}:{}", path.display(), n + 1));
                }
                for unheld in ["api::guardar(", "api::guardar_en(", "guardar_si_no_cambio("] {
                    assert!(
                        !line.contains(unheld),
                        "{}:{}: {unheld} saves without holding the .redes from its opening",
                        path.display(),
                        n + 1
                    );
                }
                assert!(
                    !line.contains("fn mutates") && !line.contains("fn muta("),
                    "{}:{}: a list of the commands that write is back",
                    path.display(),
                    n + 1
                );
            }
        }
    }
    assert_eq!(calls.len(), 1, "{calls:?}");
}
