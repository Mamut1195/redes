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

/// F19-04: the plan export is published with its scope and contour options.
#[test]
fn the_plan_export_is_published() {
    let schema = schema();
    let planta = schema["data"]["comandos"]
        .as_array()
        .expect("comandos")
        .iter()
        .find(|c| c["nombre"] == "exportar planta")
        .expect("exportar planta");
    let args = names(&planta["argumentos"]);
    for arg in [
        "salida",
        "solo-aprobados",
        "red",
        "curvas",
        "curvas-maestra",
    ] {
        assert!(args.contains(arg), "{arg} in {args:?}");
    }
}

/// F19-05: the profile export is published with its choice of collectors, scope and scales.
#[test]
fn the_profile_export_is_published() {
    let schema = schema();
    let perfiles = schema["data"]["comandos"]
        .as_array()
        .expect("comandos")
        .iter()
        .find(|c| c["nombre"] == "exportar perfiles")
        .expect("exportar perfiles");
    let args = names(&perfiles["argumentos"]);
    for arg in [
        "salida",
        "colector",
        "todos",
        "solo-aprobados",
        "red",
        "escala-h",
        "escala-v",
        "separacion",
        "paso",
    ] {
        assert!(args.contains(arg), "{arg} in {args:?}");
    }
}

/// F19-01: the Blender scene export is published with its focus, recipes and Blender options.
#[test]
fn the_blender_scene_export_is_published() {
    let schema = schema();
    let blender = schema["data"]["comandos"]
        .as_array()
        .expect("comandos")
        .iter()
        .find(|c| c["nombre"] == "exportar blender")
        .expect("exportar blender");
    let args = names(&blender["argumentos"]);
    for arg in ["salida", "foco", "recetas", "blender"] {
        assert!(args.contains(arg), "{arg} in {args:?}");
    }
}

/// F19-02: the IFC export is published with its IfcOpenShell, recipes and Blender options, and
/// its missing-IfcOpenShell error with the others.
#[test]
fn the_ifc_export_is_published() {
    let schema = schema();
    let ifc = schema["data"]["comandos"]
        .as_array()
        .expect("comandos")
        .iter()
        .find(|c| c["nombre"] == "exportar ifc")
        .expect("exportar ifc");
    let args = names(&ifc["argumentos"]);
    for arg in ["salida", "ifcopenshell", "recetas", "blender"] {
        assert!(args.contains(arg), "{arg} in {args:?}");
    }
    assert!(
        schema["data"]
            .to_string()
            .contains("E_IFCOPENSHELL_NO_ENCONTRADO"),
        "the error is listed"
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

/// Runs the binary in `dir` and returns the code of its first diagnostic when it refuses.
fn refusal(args: &[&str], dir: &Path) -> Option<String> {
    let out = Command::new(env!("CARGO_BIN_EXE_redes"))
        .args(args)
        .current_dir(dir)
        .output()
        .expect("runs the binary");
    let v: Value = serde_json::from_slice(&out.stdout).expect("an envelope");
    (v["ok"] == false).then(|| {
        v["diagnostics"][0]["code"]
            .as_str()
            .unwrap_or("")
            .to_string()
    })
}

/// Every whole code a text names, `E_X` or `W_X`, with or without backticks; `W_TOPO_*` is a
/// family of codes, not one.
fn codes_named(text: &str) -> BTreeSet<String> {
    text.split(|c: char| !(c.is_ascii_uppercase() || c.is_ascii_digit() || c == '_'))
        .filter(|w| {
            (w.starts_with("E_") || w.starts_with("W_")) && w.len() > 2 && !w.ends_with('_')
        })
        .map(str::to_string)
        .collect()
}

fn long_help(path: &[&str]) -> String {
    let args: Vec<&str> = path.iter().copied().chain(["--help"]).collect();
    run(&args)
}

/// F18-11: a help that names a code names one the catalogue has.
#[test]
fn every_code_a_help_names_is_in_the_catalogue() {
    let catalogue = codes_named(&schema()["data"]["codigos_error"].to_string());
    let mut binary = Vec::new();
    leaves(Vec::new(), &mut binary);
    let mut unknown = Vec::new();
    for path in &binary {
        let path: Vec<&str> = path.iter().map(String::as_str).collect();
        for code in codes_named(&long_help(&path)) {
            if !catalogue.contains(&code) {
                unknown.push(format!("{code} ({})", path.join(" ")));
            }
        }
    }
    assert!(unknown.is_empty(), "{unknown:#?}");
}

/// F18-11: each refusal of the review commands is named by the help of the command that refuses,
/// and `proyecto aprobar` names both of its own in `redes esquema` too. The codes come from the
/// binary refusing, not from a list: a new refusal without its line in the help fails here.
#[test]
fn the_help_names_the_refusals_the_command_makes() {
    let dir = std::env::temp_dir().join(format!("redes-cli-ayuda-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("temp dir");
    let node = |code: &str, e: f64| {
        format!(
            r#"{{ "tipo": "nodo", "codigo": "{code}", "familia": "saneamiento.pozo", "subtipo": "inspeccion",
              "e": {e}, "n": 9797010.0, "cota": 2498.4, "cota_terreno": 2500.1 }}"#
        )
    };
    let plan = |nodes: &[String]| {
        format!(
            r#"{{ "schema": "redes.plan/1", "proyecto": {{ "nombre": "A", "crs": "EPSG:32717" }},
              "objetos": [{}] }}"#,
            nodes.join(",")
        )
    };
    let both = plan(&[node("PZ-1", 758010.0), node("PZ-2", 758040.0)]);
    std::fs::write(dir.join("v1.json"), both).unwrap();
    std::fs::write(dir.join("v2.json"), plan(&[node("PZ-1", 758010.0)])).unwrap();
    let p = |args: &[&str]| -> Option<String> {
        let all: Vec<&str> = ["-p", "p.redes"].iter().chain(args).copied().collect();
        refusal(&all, &dir)
    };
    let nuevo = [
        "proyecto",
        "nuevo",
        "--nombre",
        "A",
        "--crs",
        "EPSG:32717",
        "--salida",
        "p.redes",
    ];
    assert_eq!(refusal(&nuevo, &dir), None);
    assert_eq!(p(&["importar", "plan", "--archivo", "v1.json"]), None);

    let mut refusals: Vec<(&[&str], String)> = Vec::new();
    let aprobar_proyecto: &[&str] = &["proyecto", "aprobar"];
    refusals.extend(p(aprobar_proyecto).map(|c| (aprobar_proyecto, c)));
    assert_eq!(p(&["objeto", "aprobar", "--codigo", "PZ-1"]), None);
    assert_eq!(
        p(&["objeto", "observar", "--codigo", "PZ-2", "--texto", "Tapa"]),
        None
    );
    for (path, extra) in [
        (&["objeto", "aprobar"][..], &["--codigo", "PZ-2"][..]),
        (&["objeto", "reabrir"][..], &["--codigo", "PZ-2"][..]),
        (aprobar_proyecto, &[][..]),
        (
            &["importar", "reimportar"][..],
            &["--archivo", "v2.json"][..],
        ),
    ] {
        let args: Vec<&str> = path.iter().chain(extra).copied().collect();
        let code = p(&args).unwrap_or_else(|| panic!("`{}` should refuse", path.join(" ")));
        refusals.push((path, code));
    }
    let _ = std::fs::remove_dir_all(&dir);

    let codes: BTreeSet<&str> = refusals.iter().map(|(_, c)| c.as_str()).collect();
    assert_eq!(
        codes,
        BTreeSet::from([
            "E_STATE_PENDING",
            "E_STATE_OBSERVED",
            "E_STATE_OBS_ABIERTAS",
            "E_STATE_BAJAS_CON_REVISION"
        ]),
        "{refusals:?}"
    );
    for (path, code) in &refusals {
        assert!(
            codes_named(&long_help(path)).contains(code),
            "`{} --help` does not say it refuses with {code}",
            path.join(" ")
        );
    }
    let published = schema()["data"]["comandos"]
        .as_array()
        .expect("comandos")
        .iter()
        .find(|c| c["nombre"] == "proyecto aprobar")
        .expect("proyecto aprobar")["descripcion"]
        .to_string();
    for code in ["E_STATE_PENDING", "E_STATE_OBSERVED"] {
        assert!(codes_named(&published).contains(code), "{published}");
    }
}
