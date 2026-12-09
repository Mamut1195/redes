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

#[test]
fn no_production_code_reads_the_clock() {
    let found = offenders(&["SystemTime"], |_| false);
    assert!(
        found.is_empty(),
        "the caller hands the time in with Project::set_clock: {found:?}"
    );
}
