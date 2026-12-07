//! No function over 150 lines in `crates/*/src` (F15-05).
//!
//! Reads the sources of the three crates, blanks out comments, strings and character literals,
//! and measures each `fn` with a body from the line of its `fn` keyword to the line of its closing
//! brace. The unit tests (`tests.rs` files and the trailing `#[cfg(test)] mod`) are left out, as in
//! `module_layers.rs`. Functions still over the limit are listed in [`KNOWN_LONG_FUNCTIONS`], which
//! can only shrink: every entry must still exist and still be too long.

use std::path::{Path, PathBuf};

const MAX_LINES: usize = 150;

/// Functions still over [`MAX_LINES`] (debt, F15-05). Remove an entry when its function is split;
/// never add one: split the new function instead.
///
/// Each one is `(file relative to crates/, function name)`. They wait for F15-05b: the CLI's, until
/// F15-14e–f stop rewriting `main.rs`; the plan and DXF imports, to be split with their own tests.
const KNOWN_LONG_FUNCTIONS: &[(&str, &str)] = &[
    ("redes-cli/src/main.rs", "run"),
    ("redes-cli/src/main.rs", "exportar"),
    ("redes-core/src/ingest.rs", "import_plan_into"),
    ("redes-core/src/ingest.rs", "importar_de_capa_info"),
];

struct LongFunction {
    file: String,
    name: String,
    lines: usize,
}

impl std::fmt::Debug for LongFunction {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}: {} ({} lines)", self.file, self.name, self.lines)
    }
}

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
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.file_name().is_some_and(|n| n != "tests.rs")
        {
            out.push(path);
        }
    }
}

/// The source with comments, strings and character literals replaced by spaces (newlines kept,
/// so line numbers still match), cut before the trailing `#[cfg(test)] mod`.
fn blank_code(text: &str) -> Vec<u8> {
    let src = text.as_bytes();
    let mut out = src.to_vec();
    let mut i = 0;
    let blank = |out: &mut Vec<u8>, from: usize, to: usize| {
        for b in &mut out[from..to] {
            if *b != b'\n' {
                *b = b' ';
            }
        }
    };
    while i < src.len() {
        let rest = &src[i..];
        if rest.starts_with(b"//") {
            let end = rest
                .iter()
                .position(|&b| b == b'\n')
                .map_or(src.len(), |p| i + p);
            blank(&mut out, i, end);
            i = end;
        } else if rest.starts_with(b"/*") {
            let end = block_comment_end(src, i);
            blank(&mut out, i, end);
            i = end;
        } else if let Some(end) = raw_string_end(src, i) {
            blank(&mut out, i, end);
            i = end;
        } else if src[i] == b'"' {
            let end = quoted_end(src, i, b'"');
            blank(&mut out, i, end);
            i = end;
        } else if src[i] == b'\'' {
            match char_literal_end(src, i) {
                Some(end) => {
                    blank(&mut out, i, end);
                    i = end;
                }
                None => i += 1,
            }
        } else {
            i += 1;
        }
    }
    cut_trailing_tests(out)
}

fn is_ident_byte(src: &[u8], at: usize) -> bool {
    src.get(at)
        .is_some_and(|b| b.is_ascii_alphanumeric() || *b == b'_')
}

fn block_comment_end(src: &[u8], start: usize) -> usize {
    let mut depth = 0usize;
    let mut i = start;
    while i + 1 < src.len() {
        if src[i] == b'/' && src[i + 1] == b'*' {
            depth += 1;
            i += 2;
        } else if src[i] == b'*' && src[i + 1] == b'/' {
            depth -= 1;
            i += 2;
            if depth == 0 {
                return i;
            }
        } else {
            i += 1;
        }
    }
    src.len()
}

/// The end of `r"…"`, `r#"…"#`, `br"…"` starting at `start`, if one starts there.
fn raw_string_end(src: &[u8], start: usize) -> Option<usize> {
    if is_ident_byte(src, start.wrapping_sub(1)) {
        return None;
    }
    let mut i = start;
    if src.get(i) == Some(&b'b') {
        i += 1;
    }
    if src.get(i) != Some(&b'r') {
        return None;
    }
    i += 1;
    let hashes = src[i..].iter().take_while(|&&b| b == b'#').count();
    i += hashes;
    if src.get(i) != Some(&b'"') {
        return None;
    }
    i += 1;
    let closing: Vec<u8> = std::iter::once(b'"')
        .chain(std::iter::repeat_n(b'#', hashes))
        .collect();
    let found = src[i..].windows(closing.len()).position(|w| w == closing)?;
    Some(i + found + closing.len())
}

fn quoted_end(src: &[u8], start: usize, quote: u8) -> usize {
    let mut i = start + 1;
    while i < src.len() {
        match src[i] {
            b'\\' => i += 2,
            b if b == quote => return i + 1,
            _ => i += 1,
        }
    }
    src.len()
}

/// The end of a character literal at `start`, or `None` for a lifetime (`'a`).
fn char_literal_end(src: &[u8], start: usize) -> Option<usize> {
    if src.get(start + 1) == Some(&b'\\') {
        return Some(quoted_end(src, start, b'\''));
    }
    let next_char_len = std::str::from_utf8(&src[start + 1..(start + 5).min(src.len())])
        .or_else(|e| std::str::from_utf8(&src[start + 1..start + 1 + e.valid_up_to()]))
        .ok()?
        .chars()
        .next()?
        .len_utf8();
    (src.get(start + 1 + next_char_len) == Some(&b'\'')).then_some(start + 2 + next_char_len)
}

fn cut_trailing_tests(mut code: Vec<u8>) -> Vec<u8> {
    let text = String::from_utf8_lossy(&code).into_owned();
    let mut offset = 0;
    let mut lines = text.split_inclusive('\n').peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines.peek().is_some_and(|next| {
                let next = next.trim();
                next.starts_with("mod ") && next.ends_with('{')
            })
        {
            code.truncate(offset);
            break;
        }
        offset += line.len();
    }
    code
}

fn line_of(code: &[u8], at: usize) -> usize {
    code[..at].iter().filter(|&&b| b == b'\n').count() + 1
}

/// Every function with a body: its name and its length in lines.
fn functions(code: &[u8]) -> Vec<(String, usize)> {
    let mut found = Vec::new();
    let mut i = 0;
    while let Some(p) = code[i..].windows(3).position(|w| w == b"fn ") {
        let at = i + p;
        i = at + 3;
        if is_ident_byte(code, at.wrapping_sub(1)) {
            continue;
        }
        let name_start = i + code[i..]
            .iter()
            .take_while(|b| b.is_ascii_whitespace())
            .count();
        let name_len = code[name_start..]
            .iter()
            .take_while(|b| b.is_ascii_alphanumeric() || **b == b'_')
            .count();
        if name_len == 0 {
            continue;
        }
        let name = String::from_utf8_lossy(&code[name_start..name_start + name_len]).into_owned();
        if let Some(close) = body_end(code, name_start + name_len) {
            found.push((name, line_of(code, close) - line_of(code, at) + 1));
        }
    }
    found
}

/// The closing brace of the body that follows a function signature, or `None` for a signature
/// without body (`fn f();` in a trait).
fn body_end(code: &[u8], from: usize) -> Option<usize> {
    let mut parens = 0i32;
    let mut i = from;
    while i < code.len() {
        match code[i] {
            b'(' | b'[' => parens += 1,
            b')' | b']' => parens -= 1,
            b';' if parens == 0 => return None,
            b'{' if parens == 0 => break,
            _ => {}
        }
        i += 1;
    }
    let mut depth = 0i32;
    while i < code.len() {
        match code[i] {
            b'{' => depth += 1,
            b'}' => {
                depth -= 1;
                if depth == 0 {
                    return Some(i);
                }
            }
            _ => {}
        }
        i += 1;
    }
    None
}

fn long_functions() -> Vec<LongFunction> {
    let crates = crates_dir();
    let mut files = Vec::new();
    for krate in ["redes-core", "redes-cli", "redes-app"] {
        rust_files(&crates.join(krate).join("src"), &mut files);
    }
    let mut long = Vec::new();
    for path in files {
        let text = std::fs::read_to_string(&path).unwrap();
        let file = path
            .strip_prefix(&crates)
            .unwrap()
            .to_string_lossy()
            .replace('\\', "/");
        for (name, lines) in functions(&blank_code(&text)) {
            if lines > MAX_LINES {
                long.push(LongFunction {
                    file: file.clone(),
                    name,
                    lines,
                });
            }
        }
    }
    long
}

fn is_known(f: &LongFunction) -> bool {
    KNOWN_LONG_FUNCTIONS
        .iter()
        .any(|(file, name)| f.file == *file && f.name == *name)
}

#[test]
fn no_function_exceeds_the_limit() {
    let new: Vec<_> = long_functions()
        .into_iter()
        .filter(|f| !is_known(f))
        .collect();
    assert!(
        new.is_empty(),
        "functions over {MAX_LINES} lines (split them into named steps): {new:#?}"
    );
}

#[test]
fn known_long_functions_are_still_long() {
    let long = long_functions();
    let gone: Vec<_> = KNOWN_LONG_FUNCTIONS
        .iter()
        .filter(|(file, name)| !long.iter().any(|f| f.file == *file && f.name == *name))
        .collect();
    assert!(
        gone.is_empty(),
        "these functions are no longer over {MAX_LINES} lines: remove them from \
         KNOWN_LONG_FUNCTIONS {gone:?}"
    );
}

#[test]
fn the_measure_sees_a_long_function() {
    let body = "    let x = 1;\n".repeat(MAX_LINES);
    let code = format!(
        "// fn fake() {{\nfn real<'a>(s: &'a str) -> char {{\n    let c = '{{';\n    let s = \"}}\";\n{body}    c\n}}\n"
    );
    let found = functions(&blank_code(&code));
    assert_eq!(found, vec![("real".to_string(), MAX_LINES + 5)]);
}
