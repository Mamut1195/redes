//! An error or warning code is written in its table, not as a loose literal (retro 16/12, rule
//! `codigos-en-su-tabla` of docs/fabrica/determinismo.md).
//!
//! An `E_*` code lives in the core's `ErrorCode` table (D41) and the CLI and the app name it from
//! `api`; a `W_*` code is a row of a `WARNING_CODES` table, the contract `redes esquema` publishes,
//! and is named through that table's constant. Reads the production code of the CLI and the app and
//! counts, per file, the `"E_…"`/`"W_…"` literals outside the rows of a `WARNING_CODES` table. The
//! files that already had some are listed with their count, and the list only shrinks.
//!
//! Left out: the tests (`tests.rs`, `tests/` folders and every `#[test]` or `#[cfg(test)]` item,
//! wherever it sits in the file, so production code after a test module is still read) and the
//! demo projects (`demo*.rs`).

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The source folders under the rule, relative to `crates/`.
const SCANNED: &[&str] = &["redes-cli/src", "redes-app/src"];

/// Files with loose code literals and how many, relative to `crates/` (baseline 49 on 16/12). The
/// list only shrinks: a new literal names the core's `ErrorCode` or its `WARNING_CODES` row, and a
/// file whose count drops gets its number lowered here (or leaves the list at zero).
const KNOWN_LOOSE_CODES: &[(&str, usize)] = &[
    ("redes-cli/src/acta.rs", 1),
    ("redes-cli/src/exportar.rs", 10),
    ("redes-cli/src/ficha.rs", 3),
    ("redes-cli/src/hornear.rs", 11),
    ("redes-cli/src/limpiar.rs", 1),
    ("redes-cli/src/loose_element.rs", 1),
    ("redes-cli/src/main.rs", 12),
    ("redes-cli/src/observaciones.rs", 1),
    ("redes-cli/src/perfil.rs", 1),
    ("redes-cli/src/superficie.rs", 1),
    ("redes-cli/src/validar.rs", 7),
];

/// The declaration of a `WARNING_CODES` table; its rows, the array after `=`, are the published
/// codes.
const TABLE_START: &str = "WARNING_CODES: &[";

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
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if name != "tests" {
                rust_files(&path, out);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" && !name.starts_with("demo") {
            out.push(path);
        }
    }
}

/// The source with comments blanked and every string literal's contents blanked (quotes kept), so
/// braces and brackets can be matched; plus each string literal's char offset and contents.
fn mask(text: &str) -> (Vec<char>, Vec<(usize, String)>) {
    let chars: Vec<char> = text.chars().collect();
    let mut masked = chars.clone();
    let mut literals = Vec::new();
    let blank = |masked: &mut Vec<char>, from: usize, to: usize| {
        for c in &mut masked[from..to] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let after_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        if c == '/' && next == Some('/') {
            let end = (i..chars.len())
                .find(|&j| chars[j] == '\n')
                .unwrap_or(chars.len());
            blank(&mut masked, i, end);
            i = end;
        } else if c == '/' && next == Some('*') {
            let end = (i + 2..chars.len())
                .find(|&j| chars[j] == '*' && chars.get(j + 1) == Some(&'/'))
                .map_or(chars.len(), |j| j + 2);
            blank(&mut masked, i, end);
            i = end;
        } else if c == 'r' && !after_word && matches!(next, Some('"') | Some('#')) {
            let hashes = chars[i + 1..].iter().take_while(|&&h| h == '#').count();
            let open = i + 1 + hashes;
            if chars.get(open) != Some(&'"') {
                i += 1;
                continue;
            }
            let close = (open + 1..chars.len())
                .find(|&j| chars[j] == '"' && (1..=hashes).all(|k| chars.get(j + k) == Some(&'#')))
                .unwrap_or(chars.len());
            literals.push((open, chars[open + 1..close].iter().collect()));
            blank(&mut masked, open + 1, close);
            i = close + 1 + hashes;
        } else if c == '"' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            let close = j.min(chars.len());
            literals.push((i, chars[i + 1..close].iter().collect()));
            blank(&mut masked, i + 1, close);
            i = close + 1;
        } else if c == '\'' && next == Some('\\') {
            let close = (i + 2..chars.len())
                .find(|&j| chars[j] == '\'')
                .unwrap_or(chars.len());
            blank(&mut masked, i + 1, close);
            i = close + 1;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            blank(&mut masked, i + 1, i + 2);
            i += 3;
        } else {
            i += 1;
        }
    }
    (masked, literals)
}

/// Offsets of every occurrence of `needle` in the masked source.
fn find_all(masked: &[char], needle: &str) -> Vec<usize> {
    let needle: Vec<char> = needle.chars().collect();
    (0..masked.len().saturating_sub(needle.len() - 1))
        .filter(|&i| masked[i..i + needle.len()] == needle[..])
        .collect()
}

/// The offset just past the delimiter that closes the one at `open`.
fn matching_close(masked: &[char], open: usize) -> usize {
    let (opening, closing) = match masked[open] {
        '{' => ('{', '}'),
        '[' => ('[', ']'),
        _ => ('(', ')'),
    };
    let mut depth = 0usize;
    for (j, &c) in masked.iter().enumerate().skip(open) {
        if c == opening {
            depth += 1;
        } else if c == closing {
            depth -= 1;
            if depth == 0 {
                return j + 1;
            }
        }
    }
    masked.len()
}

/// The item after a test attribute ends at its first `;` or at the close of its body, whichever
/// comes first outside parentheses and brackets.
fn item_end(masked: &[char], from: usize) -> usize {
    let mut nesting = 0usize;
    for (j, &c) in masked.iter().enumerate().skip(from) {
        match c {
            '(' | '[' => nesting += 1,
            ')' | ']' => nesting = nesting.saturating_sub(1),
            ';' if nesting == 0 => return j + 1,
            '{' if nesting == 0 => return matching_close(masked, j),
            _ => {}
        }
    }
    masked.len()
}

/// Ranges of the source outside the rule: test items and the rows of `WARNING_CODES` tables.
fn excluded_ranges(masked: &[char]) -> Vec<(usize, usize)> {
    let mut ranges = Vec::new();
    for attribute in ["#[test]", "#[cfg(test)]"] {
        for at in find_all(masked, attribute) {
            ranges.push((at, item_end(masked, at + attribute.chars().count())));
        }
    }
    for at in find_all(masked, TABLE_START) {
        let value = (at..masked.len()).find(|&j| masked[j] == '=');
        let open = value.and_then(|v| (v..masked.len()).find(|&j| masked[j] == '['));
        if let Some(open) = open {
            ranges.push((open, matching_close(masked, open)));
        }
    }
    ranges
}

fn is_code(literal: &str) -> bool {
    let rest = literal
        .strip_prefix("E_")
        .or_else(|| literal.strip_prefix("W_"));
    rest.is_some_and(|r| {
        !r.is_empty()
            && r.chars()
                .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
    })
}

/// The `E_*`/`W_*` literals of production code outside the `WARNING_CODES` rows.
fn loose_codes(text: &str) -> Vec<String> {
    let (masked, literals) = mask(text);
    let excluded = excluded_ranges(&masked);
    literals
        .into_iter()
        .filter(|(at, literal)| {
            is_code(literal) && !excluded.iter().any(|&(from, to)| (from..to).contains(at))
        })
        .map(|(_, literal)| literal)
        .collect()
}

fn loose_codes_per_file() -> BTreeMap<String, Vec<String>> {
    let crates = crates_dir();
    let mut files = Vec::new();
    for dir in SCANNED {
        rust_files(&crates.join(dir), &mut files);
    }
    assert!(files.len() > 50, "the scan found too few sources");
    files
        .iter()
        .filter_map(|file| {
            let codes = loose_codes(&std::fs::read_to_string(file).unwrap());
            let name = file.strip_prefix(&crates).unwrap().to_string_lossy();
            (!codes.is_empty()).then(|| (name.replace('\\', "/"), codes))
        })
        .collect()
}

#[test]
fn error_and_warning_codes_are_named_from_their_table() {
    let found = loose_codes_per_file();
    let known = |name: &str| {
        KNOWN_LOOSE_CODES
            .iter()
            .find(|(file, _)| *file == name)
            .map_or(0, |&(_, count)| count)
    };
    let grew: Vec<String> = found
        .iter()
        .filter(|(name, codes)| codes.len() > known(name))
        .map(|(name, codes)| format!("{name}: {} (known {}): {codes:?}", codes.len(), known(name)))
        .collect();
    let shrank: Vec<String> = KNOWN_LOOSE_CODES
        .iter()
        .filter_map(|&(name, count)| {
            let now = found.get(name).map_or(0, Vec::len);
            (now < count).then(|| format!("{name}: {count} -> {now}"))
        })
        .collect();
    assert!(
        grew.is_empty(),
        "new E_*/W_* literal in the CLI or the app: name an E_* code as the core's `ErrorCode` from `api`, and a W_* code through its row of a `WARNING_CODES` table:\n{}",
        grew.join("\n")
    );
    assert!(
        shrank.is_empty(),
        "fewer loose codes than known: lower KNOWN_LOOSE_CODES (or drop the file at zero):\n{}",
        shrank.join("\n")
    );
}

#[test]
fn the_code_scan_skips_tables_tests_and_comments_but_not_code_after_a_test_module() {
    let source = r##"
pub const WARNING_CODES: &[(&str, &str, i32)] = &[("W_IN_TABLE", "a [bracket", 0)];
const LOOSE: &str = "W_LOOSE";
fn f() -> &'static str {
    let _quote = '"';
    let _text = "the E_NOT_A_CODE text";
    // "E_IN_COMMENT"
    "E_RETURNED"
}
#[cfg(test)]
mod tests {
    const T: &str = "E_IN_TEST_MODULE";
}
#[test]
fn t() { assert_eq!(super::f(), "E_IN_TEST"); }
#[cfg(not(test))]
const AFTER: &str = r#"E_RAW_AFTER"#;
"##;
    assert_eq!(
        loose_codes(source),
        ["W_LOOSE", "E_RETURNED", "E_RAW_AFTER"]
    );
}

#[test]
fn a_code_is_an_upper_case_name_after_its_prefix() {
    assert!(is_code("E_ARG_INVALID"));
    assert!(is_code("W_SIN_ANCLA2"));
    assert!(!is_code("E_"));
    assert!(!is_code("W_minúscula"));
    assert!(!is_code("X_ARG"));
}
