//! Goldens of what «La Esperanza» delivers (docs/fabrica/determinismo.md, «Contrato roto»): the
//! round-trip DXF R12, the GeoJSON, the quantities CSV and the review record (acta) CSV.
//!
//! The project is the one `redes proyecto demo` writes (`api::demos::project`), saved and opened
//! again as the CLI does before it exports, with a fixed clock: nothing here reads the time, the
//! disk or a path, so no redaction is needed. The exports are the texts the CLI writes
//! (`exportar dxf`, `exportar geojson`, `cantidades --csv`, `acta --salida x.csv`) with their
//! defaults.
//!
//! The DXF is thousands of group-code lines whose geometry `dxf_round_trip` and the R12 checker
//! already test; its snapshot is a summary a reviewer can read: the header, the layers, the count
//! of entities by layer and type, every `REDES_INFO` line (the data the round trip depends on)
//! and the fingerprint of the whole file, so any change to the drawing still fails here. The
//! GeoJSON (one feature per line) and the two CSV are kept whole.
//!
//! A golden changes only when the ticket asks for it: `cargo insta review` shows the diff, the
//! reviewer reads it and Jonnathan sees it at gate 3. The first run creates the snapshots in
//! `tests/snapshots/` (`cargo insta test --accept -p redes-core --test golden_exportaciones`, or
//! `INSTA_UPDATE=always`); the CI runs with `INSTA_UPDATE=no`.

use std::collections::BTreeMap;
use std::path::Path;

use redes_core::api::acta::acta_now;
use redes_core::api::cantidades::{ALL_QUANTITIES, a_csv, quantity_rows};
use redes_core::api::exportar::{DxfExtras, ExportScope, GeojsonExport, dxf_text, geojson_text};
use redes_core::api::{
    Clock, Comando, MemoryStorage, Project, abrir_de, aplicar, demos, guardar_en,
};

/// 2026-12-07T13:45:09Z: the record's issue time and the remarks' dates.
const FIXED_CLOCK: Clock = Clock::Fixed(1_796_651_109);

const BOM: char = '\u{feff}';

/// «La Esperanza» as the CLI exports it: built, saved, opened again.
fn la_esperanza() -> Project {
    let built = demos::project().expect("the demo builds");
    let storage = MemoryStorage::new();
    let path = Path::new("la-esperanza.redes");
    guardar_en(&storage, &built, path).expect("the demo saves");
    let mut p = abrir_de(&storage, path).expect("the demo opens");
    p.set_clock(FIXED_CLOCK);
    p
}

/// The text after its UTF-8 BOM, which Excel needs and the snapshot does not show.
fn without_bom(text: &str) -> &str {
    text.strip_prefix(BOM).unwrap_or_else(|| {
        panic!(
            "the CSV starts with a BOM: {:?}",
            &text[..text.len().min(40)]
        )
    })
}

#[test]
fn dxf_r12_de_la_esperanza() {
    let p = la_esperanza();
    let (text, written) = dxf_text(&p, &ExportScope::default(), &DxfExtras::default());
    let summary = format!(
        "objetos: {}\nlineas: {}\nblake3: {}\n\n{}",
        written.objects,
        text.lines().count(),
        blake3::hash(text.as_bytes()).to_hex(),
        dxf_summary(&text)
    );
    insta::assert_snapshot!("dxf_r12_resumen", summary);
}

#[test]
fn geojson_de_la_esperanza() {
    let p = la_esperanza();
    let (text, written) = geojson_text(&p, &GeojsonExport::default());
    assert!(written.features > 0, "the demo has features");
    insta::assert_snapshot!("geojson", text);
}

#[test]
fn csv_de_cantidades_de_la_esperanza() {
    let p = la_esperanza();
    let csv = a_csv(&quantity_rows(&p, ALL_QUANTITIES));
    insta::assert_snapshot!("cantidades_csv", without_bom(&csv));
}

#[test]
fn acta_csv_de_la_esperanza() {
    let mut p = la_esperanza();
    for (codigo, texto) in [
        ("PZ-001", "Cota de tapa no coincide con el levantamiento"),
        ("CL-002", "Revisar dirección del flujo"),
    ] {
        let comando = Comando::Observar {
            codigo: codigo.to_string(),
            texto: texto.to_string(),
            ubicacion: None,
        };
        aplicar(&mut p, comando).expect("the demo has the object");
    }
    let csv = acta_now(&p).a_csv();
    insta::assert_snapshot!("acta_csv", without_bom(&csv));
}

/// One DXF group: its code and its value.
type Group<'a> = (&'a str, &'a str);

fn groups(text: &str) -> Vec<Group<'_>> {
    let lines: Vec<&str> = text.lines().collect();
    lines
        .chunks(2)
        .filter_map(|pair| match pair {
            [code, value] => Some((code.trim(), *value)),
            _ => None,
        })
        .collect()
}

/// The sections of a DXF by name, each with its groups.
fn sections<'a>(groups: &[Group<'a>]) -> Vec<(&'a str, Vec<Group<'a>>)> {
    let mut out: Vec<(&str, Vec<Group>)> = Vec::new();
    let mut open: Option<(&str, Vec<Group>)> = None;
    let mut i = 0;
    while i < groups.len() {
        match (groups[i], groups.get(i + 1)) {
            (("0", "SECTION"), Some(&("2", name))) => {
                open = Some((name, Vec::new()));
                i += 2;
                continue;
            }
            (("0", "ENDSEC"), _) => {
                out.extend(open.take());
            }
            (group, _) => {
                if let Some((_, body)) = open.as_mut() {
                    body.push(group);
                }
            }
        }
        i += 1;
    }
    out
}

/// Each entity of a section: its type and its groups.
fn entities<'a>(body: &[Group<'a>]) -> Vec<(&'a str, Vec<Group<'a>>)> {
    let mut out: Vec<(&str, Vec<Group>)> = Vec::new();
    for &group in body {
        match group {
            ("0", kind) => out.push((kind, Vec::new())),
            other => {
                if let Some((_, groups)) = out.last_mut() {
                    groups.push(other);
                }
            }
        }
    }
    out
}

fn value_of<'a>(groups: &[Group<'a>], code: &str) -> Option<&'a str> {
    groups.iter().find(|(c, _)| *c == code).map(|(_, v)| *v)
}

/// The header verbatim, the layers, the blocks, the entities by layer and type, and the
/// `REDES_INFO` lines in order.
fn dxf_summary(text: &str) -> String {
    let all = groups(text);
    let mut out = String::new();
    for (name, body) in sections(&all) {
        out.push_str(&format!("== {name} ({} grupos)\n", body.len()));
        match name {
            "HEADER" => {
                for (code, value) in &body {
                    out.push_str(&format!("{code} {value}\n"));
                }
            }
            "TABLES" => {
                for (kind, groups) in entities(&body) {
                    if kind == "LAYER" {
                        out.push_str(&format!(
                            "capa {} color {}\n",
                            value_of(&groups, "2").unwrap_or("?"),
                            value_of(&groups, "62").unwrap_or("?")
                        ));
                    }
                }
            }
            "BLOCKS" => {
                for (kind, groups) in entities(&body) {
                    if kind == "BLOCK" {
                        out.push_str(&format!(
                            "bloque {}\n",
                            value_of(&groups, "2").unwrap_or("?")
                        ));
                    }
                }
            }
            "ENTITIES" => out.push_str(&entities_summary(&body)),
            _ => {}
        }
    }
    out
}

fn entities_summary(body: &[Group]) -> String {
    let mut counts: BTreeMap<(&str, &str), usize> = BTreeMap::new();
    let mut info = Vec::new();
    for (kind, groups) in entities(body) {
        let layer = value_of(&groups, "8").unwrap_or("?");
        *counts.entry((layer, kind)).or_default() += 1;
        if layer == "REDES_INFO" {
            info.extend(value_of(&groups, "1"));
        }
    }
    let mut out = String::from("-- entidades por capa y tipo\n");
    for ((layer, kind), n) in counts {
        out.push_str(&format!("{layer} {kind} {n}\n"));
    }
    out.push_str("-- REDES_INFO\n");
    for line in info {
        out.push_str(line);
        out.push('\n');
    }
    out
}
