//! Paridad CLI–app, CA-06 (base): the core writes the lines of a baked piece and of its breakdown
//! that the app's inspector wrote before they moved down (ticket 01). The expected texts come from
//! the `--tree` of the app built on `main`, on the versioned chain demo:
//! `tests/fixtures/inspector_pieza_main.json` (see its `_origen`).
//!
//! AX-001 is a node whose piece reads the manufacturer's catalogue; TB-112 a pipe without one, whose
//! values say «sin especificación de fabricante»; AF-001 a flume whose breakdown weighs its volumes.

use std::path::{Path, PathBuf};

use redes_core::api::Project;
use redes_core::api::biblioteca::Biblioteca;
use redes_core::api::cantidades::object_breakdown;
use redes_core::api::inspector::{
    adaptable_lines, breakdown_line, breakdown_weight_line, missing_breakdown_line, piece_lines,
};
use serde_json::Value as Json;

fn demo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo")
}

fn chain() -> (Project, Biblioteca) {
    let folder = demo();
    let p = redes_core::api::abrir(&folder.join("cadena-completa.redes")).unwrap();
    let library = Biblioteca::cargar(&folder.join("biblioteca.json")).unwrap();
    (p, library)
}

fn expected(code: &str) -> Json {
    let path =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/inspector_pieza_main.json");
    let all: Json = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    all["objetos"][code].clone()
}

fn modelo_of(p: &Project, code: &str) -> String {
    let node = p.nodes.iter().find(|n| !n.deleted && n.code == code);
    let link = p.links.iter().find(|l| !l.deleted && l.code == code);
    node.and_then(|n| n.modelo.clone())
        .or_else(|| link.and_then(|l| l.modelo.clone()))
        .unwrap()
}

/// The «Pieza horneada» lines as the inspector lays them out: the catalogue values, then the
/// adaptable measures; and the source line, when the recipe reads a catalogue.
fn piece_section(p: &Project, library: &Biblioteca, code: &str) -> (Vec<String>, Option<String>) {
    let id = modelo_of(p, code);
    let piece = library.piezas.iter().find(|e| e.id == id).unwrap();
    let adaptable = adaptable_lines(piece);
    match piece_lines(piece) {
        Some((source, values)) => (
            values
                .into_iter()
                .chain(adaptable)
                .map(|l| l.text)
                .collect(),
            Some(format!("fuente: {source}")),
        ),
        None => (adaptable.into_iter().map(|l| l.text).collect(), None),
    }
}

/// The «Despiece» lines with the inspector's keys: one per component and, under a weighed
/// volume, its weight.
fn breakdown_section(p: &Project, library: &Biblioteca, code: &str) -> Vec<(String, String)> {
    let rows = match object_breakdown(p, Some(library), code).unwrap() {
        Ok(rows) => rows,
        Err(reason) => {
            let line = missing_breakdown_line(p, code, &reason).unwrap();
            return vec![("despiece-sin".into(), line)];
        }
    };
    let mut out = Vec::new();
    for row in rows {
        out.push((format!("despiece-{}", row.name), breakdown_line(&row)));
        if let Some(weight) = breakdown_weight_line(&row) {
            out.push((format!("despiece-peso-{}", row.name), weight.text));
        }
    }
    out
}

fn texts(v: &Json) -> Vec<String> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|s| s.as_str().unwrap().to_string())
        .collect()
}

fn keyed(v: &Json) -> Vec<(String, String)> {
    v.as_array()
        .unwrap()
        .iter()
        .map(|pair| {
            (
                pair[0].as_str().unwrap().to_string(),
                pair[1].as_str().unwrap().to_string(),
            )
        })
        .collect()
}

fn assert_like_the_inspector(code: &str) {
    let (p, library) = chain();
    let want = expected(code);
    let (lines, source) = piece_section(&p, &library, code);
    assert_eq!(lines, texts(&want["pieza"]), "{code}: pieza horneada");
    assert_eq!(
        source.as_deref(),
        want["fuente"].as_str(),
        "{code}: fuente de la pieza"
    );
    assert_eq!(
        breakdown_section(&p, &library, code),
        keyed(&want["despiece"]),
        "{code}: despiece"
    );
}

/// CA-06: a node whose piece reads the manufacturer's catalogue.
#[test]
fn ca06_a_node_with_a_catalogue_piece_reads_like_the_inspector() {
    assert_like_the_inspector("AX-001");
}

/// CA-06: a piece without catalogue says «sin especificación de fabricante» value by value.
#[test]
fn ca06_a_piece_without_catalogue_reads_like_the_inspector() {
    assert_like_the_inspector("TB-112");
    let lines = texts(&expected("TB-112")["pieza"]);
    assert!(
        lines
            .iter()
            .any(|l| l == "diámetro exterior: — · sin especificación de fabricante"),
        "{lines:?}"
    );
}

/// CA-06: the breakdown of a flume, with the weight line under each volume.
#[test]
fn ca06_a_breakdown_with_its_weight_reads_like_the_inspector() {
    assert_like_the_inspector("AF-001");
    let breakdown = keyed(&expected("AF-001")["despiece"]);
    assert!(
        breakdown
            .iter()
            .any(|(k, _)| k.starts_with("despiece-peso-")),
        "{breakdown:?}"
    );
}
