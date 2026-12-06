//! `redes esquema` matches the binary (F15-16): every command that runs is listed with the
//! arguments its own help shows, and every `E_*`/`W_*` code the sources can emit is in the
//! catalogue. Both sides come from the real binary, never from a copied list.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use serde_json::Value;

fn run(args: &[&str]) -> String {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .output()
        .expect("runs the binary");
    String::from_utf8_lossy(&out.stdout).into_owned()
}

fn schema() -> Value {
    serde_json::from_str(&run(&["esquema"])).expect("esquema prints an envelope")
}

/// The entries of one section (`Commands:`, `Arguments:`, `Options:`) of a short `-h`: one line
/// each, indented, with the name first.
fn help_section(help: &str, title: &str) -> Vec<String> {
    help.lines()
        .skip_while(|l| *l != title)
        .skip(1)
        .take_while(|l| l.starts_with("  "))
        .map(|l| l.trim().to_string())
        .collect()
}

fn subcommands(path: &[String]) -> Vec<String> {
    let args: Vec<&str> = path.iter().map(String::as_str).chain(["-h"]).collect();
    help_section(&run(&args), "Commands:")
        .iter()
        .filter_map(|l| l.split_whitespace().next().map(str::to_string))
        .filter(|name| name != "help")
        .collect()
}

/// The argument names a command's help shows: `--long` for options, the lowercased value name
/// for positionals.
fn help_arguments(path: &[String]) -> BTreeSet<String> {
    let args: Vec<&str> = path.iter().map(String::as_str).chain(["-h"]).collect();
    let help = run(&args);
    let options = help_section(&help, "Options:").into_iter().filter_map(|l| {
        l.split_whitespace()
            .take_while(|t| t.starts_with(['-', '<', '[']))
            .find_map(|t| t.strip_prefix("--"))
            .map(|t| t.trim_end_matches(',').to_string())
    });
    let positionals = help_section(&help, "Arguments:")
        .into_iter()
        .filter_map(|l| {
            l.split_whitespace().next().map(|t| {
                t.trim_matches(|c| matches!(c, '<' | '>' | '[' | ']' | '.'))
                    .to_lowercase()
            })
        });
    options
        .chain(positionals)
        .filter(|n| n != "help" && n != "version")
        .collect()
}

fn leaves(path: Vec<String>, out: &mut Vec<Vec<String>>) {
    let subs = subcommands(&path);
    if subs.is_empty() {
        out.push(path);
        return;
    }
    for sub in subs {
        let mut next = path.clone();
        next.push(sub);
        leaves(next, out);
    }
}

fn names(list: &Value) -> BTreeSet<String> {
    list.as_array()
        .expect("a list")
        .iter()
        .map(|a| a["nombre"].as_str().expect("nombre").to_string())
        .collect()
}

#[test]
fn every_command_is_published_with_the_arguments_its_help_shows() {
    let schema = schema();
    let globals = names(&schema["data"]["opciones_globales"]);
    assert!(
        globals.contains("project") && globals.contains("dry-run"),
        "{globals:?}"
    );
    let published = schema["data"]["comandos"].as_array().expect("comandos");

    let mut binary = Vec::new();
    leaves(Vec::new(), &mut binary);
    assert!(binary.len() > 40, "{binary:?}");
    for path in &binary {
        let name = path.join(" ");
        let entry = published
            .iter()
            .find(|c| c["nombre"] == name.as_str())
            .unwrap_or_else(|| panic!("`{name}` is not in `redes esquema`"));
        let mut listed = names(&entry["argumentos"]);
        listed.extend(globals.iter().cloned());
        assert_eq!(listed, help_arguments(path), "arguments of `{name}`");
    }
    assert_eq!(published.len(), binary.len(), "{published:?}");
}

#[test]
fn a_command_without_subcommands_lists_its_arguments() {
    let schema = schema();
    let perfil = schema["data"]["comandos"]
        .as_array()
        .expect("comandos")
        .iter()
        .find(|c| c["nombre"] == "perfil")
        .expect("perfil");
    assert!(
        !perfil["argumentos"]
            .as_array()
            .expect("argumentos")
            .is_empty(),
        "{perfil}"
    );
}

#[test]
fn the_input_formats_are_the_ones_the_binary_imports() {
    let entrada = schema()["data"]["formatos"]["entrada"].to_string();
    assert!(
        !entrada.contains("csv"),
        "csv(E,N,Z) left in F17-11: {entrada}"
    );
    for format in [
        "redes.plan/1",
        "redes.topografia/1",
        "LAS",
        "redes.catalogo/1",
        "glb",
    ] {
        assert!(entrada.contains(format), "{format} missing: {entrada}");
    }
}

fn rust_sources(dir: &Path, out: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).expect("reads the sources") {
        let path = entry.expect("entry").path();
        if path.is_dir() {
            rust_sources(&path, out);
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.file_name().is_some_and(|n| n != "tests.rs")
        {
            out.push(path);
        }
    }
}

/// The source up to its test module: codes only a test writes are not emitted.
fn without_test_module(text: &str) -> &str {
    let lines: Vec<&str> = text.lines().collect();
    let start = lines
        .windows(2)
        .position(|w| w[0].trim() == "#[cfg(test)]" && w[1].trim_start().starts_with("mod "));
    match start {
        Some(i) => {
            let offset: usize = lines[..i].iter().map(|l| l.len() + 1).sum();
            &text[..offset.min(text.len())]
        }
        None => text,
    }
}

/// Every string literal that is a whole code (`"E_X"`, `"W_X"`); prefixes like `"W_TOPO_"` are not.
fn code_literals(text: &str) -> BTreeSet<String> {
    text.split('"')
        .skip(1)
        .step_by(2)
        .filter(|s| {
            (s.starts_with("E_") || s.starts_with("W_"))
                && !s.ends_with('_')
                && s.len() > 2
                && s.chars()
                    .all(|c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_')
        })
        .map(str::to_string)
        .collect()
}

#[test]
fn every_code_the_sources_emit_is_in_the_catalogue() {
    let crates = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let mut files = Vec::new();
    rust_sources(&crates.join("redes-cli").join("src"), &mut files);
    rust_sources(&crates.join("redes-core").join("src"), &mut files);

    let catalogue: BTreeSet<String> = schema()["data"]["codigos_error"]
        .as_array()
        .expect("codigos_error")
        .iter()
        .map(|c| c[0].as_str().expect("code").to_string())
        .collect();
    let mut missing = Vec::new();
    for file in &files {
        let text = std::fs::read_to_string(file).expect("reads a source");
        for code in code_literals(without_test_module(&text)) {
            if !catalogue.contains(&code) {
                missing.push(format!("{code} ({})", file.display()));
            }
        }
    }
    assert!(missing.is_empty(), "not in `redes esquema`: {missing:#?}");
}

#[test]
fn the_literal_scan_skips_prefixes_and_the_test_module() {
    let text = "let a = \"W_UNO\"; let b = \"W_TOPO_\"; let c = \"E_x\";\n#[cfg(test)]\nmod tests {\n \"E_DOS\" }\n";
    assert_eq!(
        code_literals(without_test_module(text)),
        BTreeSet::from(["W_UNO".to_string()])
    );
}
