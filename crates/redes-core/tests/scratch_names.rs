//! The tests of the three crates make their temporary files only through `scratch_dir` (F18-02c).
//!
//! Two tests of one binary that wrote the same `<name>-<pid>` path raced on Windows: one read the
//! other's file empty or was refused it (F18-02b). `redes-core/src/scratch.rs` is the only file
//! that names the system's temporary folder; every other source of `crates/*/src` and
//! `crates/*/tests` goes through it, so no fixed temporary name can come back. What it cannot see:
//! a test that writes a fixed path outside the temporary folder.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};

/// The system's temporary folder, however it is named; split so this file does not name it.
const TEMP_FOLDER: &[&str] = &[concat!("env::temp", "_dir"), concat!("temp", "_dir()")];

/// The one file allowed to name it, relative to `crates`.
const SCRATCH: &str = "redes-core/src/scratch.rs";

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries {
        let path = entry.unwrap().path();
        if path.is_dir() {
            rust_files(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn without_comments(text: &str) -> String {
    text.lines()
        .map(|line| line.find("//").map_or(line, |at| &line[..at]))
        .collect::<Vec<_>>()
        .join("\n")
}

#[test]
fn only_the_scratch_helper_names_the_temporary_folder() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    for krate in std::fs::read_dir(&crates).unwrap() {
        let krate = krate.unwrap().path();
        rust_files(&krate.join("src"), &mut files);
        rust_files(&krate.join("tests"), &mut files);
    }
    assert!(
        files.len() > 100,
        "the sources were not found: {}",
        files.len()
    );
    let mut found = Vec::new();
    for file in files {
        let name = file
            .strip_prefix(&crates)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        if name == SCRATCH {
            continue;
        }
        let code = without_comments(&std::fs::read_to_string(&file).unwrap());
        if TEMP_FOLDER.iter().any(|needle| code.contains(needle)) {
            found.push(name);
        }
    }
    assert!(
        found.is_empty(),
        "a temporary path outside scratch_dir (use it: a fixed name races between tests): {found:?}"
    );
}

#[test]
fn two_calls_with_the_same_name_get_two_empty_folders() {
    let (a, b) = (scratch_dir("mismo"), scratch_dir("mismo"));
    assert_ne!(a, b);
    for dir in [&a, &b] {
        assert!(dir.is_dir(), "{dir:?}");
        assert_eq!(std::fs::read_dir(dir).unwrap().count(), 0, "{dir:?}");
    }
    let _ = (std::fs::remove_dir_all(&a), std::fs::remove_dir_all(&b));
}
