//! The core touches the disk and the clock only through its ports (F15-08b, D61).
//!
//! Imports read through `sources::Fuentes`, everything else the core keeps through
//! `storage::Storage`, and the time comes from the caller's `base::Clock`. Only the disk adapters
//! (`sources`, `storage` and the `atomic_file` behind `DiskStorage`) name `std::fs`; the demos,
//! which paint synthetic fixtures, are the exception the `demos` feature keeps apart (D42). No
//! production code reads `SystemTime`.

use std::path::{Path, PathBuf};

/// Files allowed to name `std::fs`, relative to `src`.
const DISK_ADAPTERS: &[&str] = &["atomic_file.rs", "sources.rs", "storage.rs"];

/// The tests' scratch folder: compiled only under `#[cfg(test)]` (F18-02c).
const TEST_SCRATCH: &str = "scratch.rs";

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path
                .file_name()
                .is_some_and(|n| n != "tests.rs" && n != TEST_SCRATCH)
        {
            out.push(path);
        }
    }
}

/// The code without comments and without the unit tests at the end of the file.
fn production_code(text: &str) -> String {
    let mut code = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines.peek().is_some_and(|next| {
                let next = next.trim_start();
                next.starts_with("mod ") && next.ends_with('{')
            })
        {
            break;
        }
        code.push_str(line.find("//").map_or(line, |at| &line[..at]));
        code.push('\n');
    }
    code
}

fn offenders(what: &[&str], allowed: impl Fn(&str) -> bool) -> Vec<String> {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    files.sort();
    let mut found = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(&src)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if allowed(&name) {
            continue;
        }
        let code = production_code(&std::fs::read_to_string(&file).unwrap());
        for needle in what {
            if code.contains(needle) {
                found.push(format!("{name}: {needle}"));
            }
        }
    }
    found
}

#[test]
fn only_the_disk_adapters_name_std_fs() {
    let found = offenders(&["std::fs", "File::open", "File::create"], |name| {
        DISK_ADAPTERS.contains(&name) || name.starts_with("demo")
    });
    assert!(
        found.is_empty(),
        "file access outside the ports (use Storage or Fuentes): {found:?}"
    );
}

/// The CLI and app files that still reach the disk on their own (ARQ-04, rule `fs-en-los-bordes`
/// of docs/fabrica/determinismo.md), relative to `crates/`. The list only shrinks: a new file
/// writes through `api` (deliverables' `write_file`, `Storage`) and a file that stopped naming the
/// disk leaves the list.
const EDGE_FILES_ON_THE_DISK: &[&str] = &[
    "redes-app/src/banco_terreno.rs",
    "redes-app/src/cli_equals_app.rs",
    "redes-app/src/modelos.rs",
    "redes-app/src/saving.rs",
    "redes-app/src/versioned_scripts.rs",
    "redes-cli/src/aplicar.rs",
    "redes-cli/src/assembly.rs",
    "redes-cli/src/diff.rs",
    "redes-cli/src/exportar_blender.rs",
    "redes-cli/src/exportar_ifc.rs",
    "redes-cli/src/hornear.rs",
    "redes-cli/src/loose_element.rs",
    "redes-cli/src/main.rs",
    "redes-cli/src/perfil.rs",
    "redes-cli/src/validar.rs",
    "redes-cli/src/vista.rs",
];

/// `fs::` after `use std::fs` counts too; `ortho_fs::` does not.
fn names_the_disk(code: &str) -> bool {
    ["std::fs", "fs::", "File::open", "File::create"]
        .iter()
        .any(|needle| {
            code.match_indices(needle).any(|(at, _)| {
                !code[..at]
                    .chars()
                    .next_back()
                    .is_some_and(|c| c.is_alphanumeric() || c == '_')
            })
        })
}

#[test]
fn the_cli_and_the_app_reach_the_disk_only_from_the_known_files() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
    let mut found = Vec::new();
    for edge in ["redes-cli", "redes-app"] {
        let mut files = Vec::new();
        rust_files(&crates.join(edge).join("src"), &mut files);
        for file in files {
            if names_the_disk(&production_code(&std::fs::read_to_string(&file).unwrap())) {
                let name = file.strip_prefix(crates).unwrap().to_string_lossy();
                found.push(name.replace('\\', "/"));
            }
        }
    }
    found.sort();
    let new: Vec<_> = found
        .iter()
        .filter(|f| !EDGE_FILES_ON_THE_DISK.contains(&f.as_str()))
        .collect();
    let gone: Vec<_> = EDGE_FILES_ON_THE_DISK
        .iter()
        .filter(|f| !found.iter().any(|n| n == *f))
        .collect();
    assert!(
        new.is_empty(),
        "new disk access in the CLI or the app: go through api (deliverables' write_file for an output, Storage or Fuentes): {new:?}"
    );
    assert!(
        gone.is_empty(),
        "these files no longer reach the disk: take them out of EDGE_FILES_ON_THE_DISK: {gone:?}"
    );
}

#[test]
fn the_disk_scan_sees_a_use_of_fs_and_not_a_lookalike() {
    assert!(names_the_disk("use std::fs;\n"));
    assert!(names_the_disk("fs::write(p, b)?;"));
    assert!(names_the_disk("let f = File::create(p)?;"));
    assert!(!names_the_disk("ortho_fs::read(p)"));
    assert!(!names_the_disk(&production_code(
        "fn a() {}\n// fs::write here is a comment\n"
    )));
}

#[test]
fn no_production_code_reads_the_clock() {
    let found = offenders(&["SystemTime"], |_| false);
    assert!(
        found.is_empty(),
        "the caller hands the time in with Project::set_clock: {found:?}"
    );
}
