//! A family key is written in one place: the table of `redes_core::family_key` (F15-04, D55).
//!
//! Reads the production sources of the core, the CLI and the app and fails on any family key of
//! the registry written as a string literal outside that table: code that branches on a family
//! names it as a `Family`, so adding or renaming a family never means hunting `match` arms. Left
//! out, as data and not branching: the tests (`tests.rs`, `tests/` folders and the trailing
//! `#[cfg(test)] mod`) and the demo projects (`demo*.rs`), which write a plan by hand the way a
//! fixture does.

use std::path::{Path, PathBuf};

/// The source folders under the rule, relative to `crates/`.
const SCANNED: &[&str] = &[
    "redes-core/src",
    "redes-cli/src",
    "redes-app/src",
    "redes-app/examples",
];

/// The one file allowed to write a family key.
const THE_TABLE: &str = "family_key.rs";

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
            if path.file_name().is_some_and(|n| n != "tests") {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs") {
            out.push(path);
        }
    }
}

fn under_the_rule(path: &Path) -> bool {
    let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
    name != THE_TABLE && name != "tests.rs" && !name.starts_with("demo")
}

/// The source up to its trailing inline test module.
fn production_lines(text: &str) -> Vec<&str> {
    let lines: Vec<&str> = text.lines().collect();
    let test_module = (0..lines.len()).find(|&i| {
        lines[i].trim() == "#[cfg(test)]"
            && lines
                .get(i + 1)
                .is_some_and(|next| next.trim_start().starts_with("mod ") && next.contains('{'))
    });
    lines[..test_module.unwrap_or(lines.len())].to_vec()
}

/// `file:line: key` for every family key written as a literal in production code.
fn literal_keys(path: &Path, text: &str, keys: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (number, line) in production_lines(text).into_iter().enumerate() {
        for key in keys {
            if line.contains(&format!("\"{key}\"")) {
                found.push(format!("{}:{}: {key}", path.display(), number + 1));
            }
        }
    }
    found
}

fn registry_keys() -> Vec<&'static str> {
    redes_core::families::families()
        .iter()
        .map(|f| f.key)
        .collect()
}

#[test]
fn a_family_key_is_written_only_in_the_family_table() {
    let keys = registry_keys();
    let mut files = Vec::new();
    for dir in SCANNED {
        rust_files(&crates_dir().join(dir), &mut files);
    }
    assert!(files.len() > 50, "the scan found too few sources");
    let found: Vec<String> = files
        .iter()
        .filter(|path| under_the_rule(path))
        .flat_map(|path| literal_keys(path, &std::fs::read_to_string(path).unwrap(), &keys))
        .collect();
    assert!(
        found.is_empty(),
        "family keys written outside redes_core::family_key (name the family as a `Family`):\n{}",
        found.join("\n")
    );
}

#[test]
fn the_scan_sees_a_key_in_a_match_and_skips_the_test_module() {
    let keys = ["saneamiento.pozo"];
    let source = "fn f(x: &str) -> u8 {\n    match x {\n        \"saneamiento.pozo\" => 1,\n        _ => 0,\n    }\n}\n\n#[cfg(test)]\nmod tests {\n    const K: &str = \"saneamiento.pozo\";\n}\n";
    let found = literal_keys(Path::new("x.rs"), source, &keys);
    assert_eq!(found, vec!["x.rs:3: saneamiento.pozo".to_string()]);
    assert!(literal_keys(Path::new("x.rs"), "let s = \"saneamiento.pozos\";", &keys).is_empty());
}

#[test]
fn the_table_and_the_demos_are_outside_the_rule() {
    assert!(!under_the_rule(Path::new("src/family_key.rs")));
    assert!(!under_the_rule(Path::new("src/demo_cadena.rs")));
    assert!(!under_the_rule(Path::new("src/works_window/tests.rs")));
    assert!(under_the_rule(Path::new("src/view.rs")));
}
