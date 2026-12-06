//! The CLI and the app enter the engine only through `redes_core::api` (F15-13, D46, D48).
//!
//! Reads the sources of `redes-cli` and `redes-app` (their `src/` and the app's `examples/`) and
//! fails on any `redes_core` path that does not go through `api`. The CLI's integration tests
//! (`crates/redes-cli/tests`) build fixtures and stay outside this rule (D48).
//!
//! While the migration lasts, [`NOT_YET_THROUGH_THE_FACADE`] lists the files that may still name
//! other modules; every one of them must still do it, so the list can only shrink until it is
//! empty (F15-13b empties the CLI's, F15-13c the app's).

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The source folders under the rule, relative to `crates/`.
const SCANNED: &[&str] = &["redes-cli/src", "redes-app/src", "redes-app/examples"];

/// Files, relative to `crates/`, that still import from outside `api`. Remove an entry when its
/// file is migrated; never add one.
const NOT_YET_THROUGH_THE_FACADE: &[&str] = &[
    // The CLI (F15-13b).
    "redes-cli/src/acta.rs",
    "redes-cli/src/diff.rs",
    "redes-cli/src/ficha.rs",
    "redes-cli/src/hornear.rs",
    "redes-cli/src/main.rs",
    "redes-cli/src/observaciones.rs",
    "redes-cli/src/perfil.rs",
    "redes-cli/src/reimportar.rs",
    "redes-cli/src/superficie.rs",
    "redes-cli/src/svg.rs",
    "redes-cli/src/validar.rs",
    // The app (F15-13c).
    "redes-app/src/banco_terreno.rs",
    "redes-app/src/contour_gpu.rs",
    "redes-app/src/detail.rs",
    "redes-app/src/gpu3d.rs",
    "redes-app/src/main.rs",
    "redes-app/src/modelos.rs",
    "redes-app/src/observaciones.rs",
    "redes-app/src/ortho_gpu.rs",
    "redes-app/src/perfil_panel.rs",
    "redes-app/src/piece_labels.rs",
    "redes-app/src/saving.rs",
    "redes-app/src/sheet_link.rs",
    "redes-app/src/surface_gpu.rs",
    "redes-app/src/surfaces_panel.rs",
    "redes-app/src/terrain_gpu.rs",
    "redes-app/src/validacion.rs",
    "redes-app/examples/rediseno/look.rs",
    "redes-app/examples/rediseno/main.rs",
    "redes-app/examples/rediseno/panels.rs",
    "redes-app/examples/rediseno/profile.rs",
];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn is_ident(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

/// The lines (1-based) where `redes_core` is named without going on to `::api`.
fn paths_outside_the_facade(text: &str) -> Vec<usize> {
    let mut lines = Vec::new();
    for (number, line) in text.lines().enumerate() {
        let code = line.find("//").map_or(line, |at| &line[..at]);
        for (at, _) in code.match_indices("redes_core") {
            let before = code[..at].chars().next_back();
            let rest = &code[at + "redes_core".len()..];
            if before.is_some_and(is_ident) || rest.starts_with(is_ident) {
                continue;
            }
            let through_api = rest
                .strip_prefix("::api")
                .is_some_and(|after| !after.starts_with(is_ident));
            if !through_api {
                lines.push(number + 1);
            }
        }
    }
    lines
}

/// Every scanned file with a path outside `api`, as `crate/…/file.rs` → its lines.
fn offenders() -> Vec<(String, Vec<usize>)> {
    let crates = crates_dir();
    let mut found = Vec::new();
    for dir in SCANNED {
        let mut files = Vec::new();
        rust_files(&crates.join(dir), &mut files);
        for file in files {
            let lines = paths_outside_the_facade(&std::fs::read_to_string(&file).unwrap());
            if !lines.is_empty() {
                let name = file
                    .strip_prefix(&crates)
                    .unwrap()
                    .to_string_lossy()
                    .replace('\\', "/");
                found.push((name, lines));
            }
        }
    }
    found
}

#[test]
fn the_scan_tells_the_facade_from_the_rest() {
    assert!(paths_outside_the_facade("use redes_core::api::{Project, abrir};").is_empty());
    assert!(
        paths_outside_the_facade("use redes_core::api;\nlet x = redes_core::api::VERSION;")
            .is_empty()
    );
    assert!(paths_outside_the_facade("// redes_core::model is fine in a comment").is_empty());
    assert!(paths_outside_the_facade("let my_redes_core_x = 1;").is_empty());
    assert_eq!(
        paths_outside_the_facade("use redes_core::model::Project;"),
        [1]
    );
    assert_eq!(
        paths_outside_the_facade("\nuse redes_core::{api, view};"),
        [2]
    );
    assert_eq!(paths_outside_the_facade("use redes_core::apis::X;"), [1]);
    assert_eq!(paths_outside_the_facade("use redes_core as core;"), [1]);
    let crates = crates_dir();
    for dir in SCANNED {
        let mut files = Vec::new();
        rust_files(&crates.join(dir), &mut files);
        assert!(!files.is_empty(), "nothing to scan in {dir}");
    }
}

#[test]
fn the_cli_and_the_app_import_only_from_the_facade() {
    let allowed: BTreeSet<&str> = NOT_YET_THROUGH_THE_FACADE.iter().copied().collect();
    let outside: Vec<String> = offenders()
        .into_iter()
        .filter(|(file, _)| !allowed.contains(file.as_str()))
        .map(|(file, lines)| format!("{file}:{lines:?}"))
        .collect();
    assert!(
        outside.is_empty(),
        "these files import redes_core without going through redes_core::api: {outside:?}"
    );
}

#[test]
fn the_list_of_files_still_outside_the_facade_only_shrinks() {
    let still: BTreeSet<String> = offenders().into_iter().map(|(file, _)| file).collect();
    let stale: Vec<_> = NOT_YET_THROUGH_THE_FACADE
        .iter()
        .filter(|file| !still.contains(**file))
        .collect();
    assert!(
        stale.is_empty(),
        "these files already import only from api: remove them from NOT_YET_THROUGH_THE_FACADE: \
         {stale:?}"
    );
}
