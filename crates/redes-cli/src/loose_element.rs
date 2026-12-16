//! `redes biblioteca importar --glb <pieza.glb> --familia F --capa usuario|empresa` (F25-12,
//! docs/28 §8.1): the loose `.glb` of a user's piece (F20-15) enters a layer as an element of
//! `redes.biblioteca/1`, not as a normalised copy in the project's library.
//!
//! The element is written aside, next to the `.glb`, validated and imported like any element
//! (`importar --elemento`): the model as modelled (its parts, materials and anchors kept), its
//! breakdown `<pieza>.despiece.json`, its invert anchor as `apoyo` and the licence given. What the
//! piece does not say (the joints of its connections, the source of its sheet) is not made up: the
//! sheet is a drawing until the author cites a source, and the element brings no connections.

use std::path::{Path, PathBuf};

use redes_core::api::biblioteca::{
    ANCLA_SOLERA, BREAKDOWN_SCHEMA, ELEMENT_SCHEMA, MANIFEST_FILE, PIECE_UNITS, anclas_de_glb,
    check_element,
};
use redes_core::api::cantidades::BREAKDOWN_SUFFIX;
use redes_core::api::{Diagnostic, Envelope, ErrorCode, FuentesDisco, RedesError, Severity};
use serde_json::{Map, Value, json};

use crate::layers::{IMPORT_CMD, WritableLayer};

const VERSION: &str = "1.0";
const MODEL_FILE: &str = "modelo.glb";
const IDENTITY_MAX_CHARS: usize = 40;

/// What `importar --glb … --capa` was asked to publish.
pub struct LooseGlb<'a> {
    pub glb: &'a Path,
    pub family: &'a str,
    pub subtype: Option<&'a str>,
    pub level: u8,
    pub scale: f64,
    pub name: Option<&'a str>,
    pub licence: Option<&'a str>,
    pub author: Option<&'a str>,
    pub layer: WritableLayer,
}

fn failed(code: ErrorCode, message: String, hint: &str) -> Envelope {
    Envelope::fail(
        IMPORT_CMD,
        vec![Diagnostic::new(code.as_str(), Severity::Error, message).hint(hint)],
    )
}

pub fn import(piece: &LooseGlb) -> Envelope {
    if (piece.scale - 1.0).abs() > 1e-12 {
        return failed(
            ErrorCode::ArgInvalid,
            format!(
                "--escala {}: un elemento se modela en metros y no se escala al importarlo",
                piece.scale
            ),
            "Escale la pieza en Blender (y su despiece con ella) o impórtela sin --capa.",
        );
    }
    let Some(licence) = piece.licence.filter(|l| !l.trim().is_empty()) else {
        return failed(
            ErrorCode::ArgMissing,
            "un elemento lleva licencia: indique --licencia (un SPDX como CC-BY-4.0 o MIT)".into(),
            "La licencia se muestra en el inspector y en `biblioteca lista` (D141).",
        );
    };
    let bytes = match std::fs::read(piece.glb) {
        Ok(b) => b,
        Err(e) => return Envelope::from_error(IMPORT_CMD, &RedesError::io_at(piece.glb, &e), ""),
    };
    let stem = piece
        .glb
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("pieza");
    let staging = staging_root(piece.glb, stem);
    let result = publish(piece, licence, stem, &bytes, &staging);
    let _ = std::fs::remove_dir_all(&staging);
    result.unwrap_or_else(|e| Envelope::from_error(IMPORT_CMD, &e, ""))
}

/// Where the element is written before it is imported: beside the `.glb`, one per process.
fn staging_root(glb: &Path, stem: &str) -> PathBuf {
    let dir = glb.parent().unwrap_or(Path::new("."));
    dir.join(format!(".{stem}.elemento-{}", std::process::id()))
}

fn publish(
    piece: &LooseGlb,
    licence: &str,
    stem: &str,
    bytes: &[u8],
    staging: &Path,
) -> Result<Envelope, RedesError> {
    let family = identity_part(piece.family);
    let name = identity_part(piece.name.unwrap_or(stem));
    let folder = staging.join(&family).join(&name).join(VERSION);
    let io = |path: &Path| {
        let path = path.to_path_buf();
        move |e: std::io::Error| RedesError::io_at(&path, &e)
    };
    std::fs::create_dir_all(&folder).map_err(io(&folder))?;
    let model = folder.join(MODEL_FILE);
    std::fs::write(&model, bytes).map_err(io(&model))?;
    let mut manifest = manifest(piece, licence, &format!("{family}/{name}"), bytes)?;
    let breakdown = piece
        .glb
        .with_file_name(format!("{stem}{BREAKDOWN_SUFFIX}"));
    let refused = add_breakdown(&mut manifest, &breakdown)?;
    let manifest_path = folder.join(MANIFEST_FILE);
    write_json(&manifest_path, &manifest)?;
    // The triangles are the validator's own count of the model, so the manifest says them right.
    let measured = check_element(&FuentesDisco, &folder).measured_triangles;
    manifest.insert("triangulos".into(), json!(measured.unwrap_or(0)));
    write_json(&manifest_path, &manifest)?;
    let mut env = crate::layers::import(&folder, piece.layer);
    env.diagnostics.extend(refused);
    Ok(env)
}

fn write_json(path: &Path, value: &Map<String, Value>) -> Result<(), RedesError> {
    let text = serde_json::to_string_pretty(value)
        .map_err(|e| RedesError::new(ErrorCode::Internal, e.to_string()))?;
    std::fs::write(path, text + "\n").map_err(|e| RedesError::io_at(path, &e))
}

/// `[a-z0-9-]`, at most 40 characters: a family key `agua.valvula` becomes `agua-valvula`.
fn identity_part(text: &str) -> String {
    let mut out = String::new();
    for c in text.chars().map(|c| c.to_ascii_lowercase()) {
        if c.is_ascii_alphanumeric() {
            out.push(c);
        } else if !out.is_empty() && !out.ends_with('-') {
            out.push('-');
        }
    }
    let mut out: String = out.chars().take(IDENTITY_MAX_CHARS).collect();
    while out.ends_with('-') {
        out.pop();
    }
    if out.is_empty() { "pieza".into() } else { out }
}

fn manifest(
    piece: &LooseGlb,
    licence: &str,
    id: &str,
    bytes: &[u8],
) -> Result<Map<String, Value>, RedesError> {
    let file = piece
        .glb
        .file_name()
        .map(|f| f.to_string_lossy().into_owned())
        .unwrap_or_default();
    let mut m = Map::new();
    m.insert("schema".into(), json!(ELEMENT_SCHEMA));
    m.insert("id".into(), json!(id));
    m.insert("version".into(), json!(VERSION));
    m.insert("nivel".into(), json!(piece.level));
    m.insert("nombre".into(), json!(piece.name.unwrap_or(&file)));
    m.insert("familia_redes".into(), json!(piece.family));
    if let Some(subtype) = piece.subtype {
        m.insert("subtipo".into(), json!(subtype));
    }
    m.insert("unidades".into(), json!("m"));
    m.insert("modelo".into(), json!(MODEL_FILE));
    m.insert("origen".into(), origin(bytes));
    m.insert("licencia".into(), json!(licence));
    m.insert(
        "autor".into(),
        json!(piece.author.unwrap_or("sin declarar")),
    );
    m.insert(
        "ficha".into(),
        json!({
            "material": "ver despiece",
            "unidad_conteo": "u",
            "se_cuenta": false,
            "fuente": {
                "tipo": "dibujo",
                "cita": format!("pieza propia importada de {file}: lo que se cuenta es su despiece (redes.despiece/1); cite la norma o el fabricante para contarla como ficha"),
            },
        }),
    );
    let anchors = anclas_de_glb(bytes)?;
    if let Some(at) = anchors.get(ANCLA_SOLERA) {
        let pos: Vec<f64> = at.iter().map(|v| round_mm(f64::from(*v))).collect();
        m.insert(
            "apoyo".into(),
            json!({ "nombre": ANCLA_SOLERA, "pos": pos }),
        );
    }
    m.insert("triangulos".into(), json!(0));
    Ok(m)
}

fn round_mm(v: f64) -> f64 {
    (v * 1000.0).round() / 1000.0
}

/// The tool the `.glb` says made it (`asset.generator`): Blender's exporter, or another one.
fn origin(bytes: &[u8]) -> Value {
    let generator = glb_generator(bytes).unwrap_or_default();
    let tool = if generator.to_lowercase().contains("blender") {
        "blender"
    } else {
        "otro"
    };
    let version = if generator.trim().is_empty() {
        "sin declarar".to_string()
    } else {
        generator
    };
    json!({ "herramienta": tool, "version": version })
}

/// `asset.generator` of a binary glTF, read from its JSON chunk.
fn glb_generator(bytes: &[u8]) -> Option<String> {
    let length = u32::from_le_bytes(bytes.get(12..16)?.try_into().ok()?) as usize;
    let chunk = bytes.get(20..20usize.checked_add(length)?)?;
    let doc: Value = serde_json::from_slice(chunk).ok()?;
    Some(doc.get("asset")?.get("generator")?.as_str()?.to_string())
}

/// The rows and the parts not counted of `<pieza>.despiece.json`, as the piece declared them. A
/// file of another schema or not in metres gives no row: its quantities would be counted in the
/// wrong unit (F25-06: a pinned element's rows are counted). Gives the warning that says so.
fn add_breakdown(
    manifest: &mut Map<String, Value>,
    file: &Path,
) -> Result<Option<Diagnostic>, RedesError> {
    if !file.is_file() {
        return Ok(None);
    }
    let text = std::fs::read_to_string(file).map_err(|e| RedesError::io_at(file, &e))?;
    let raw: Value = serde_json::from_str(text.trim_start_matches('\u{feff}')).map_err(|e| {
        RedesError::new(
            ErrorCode::FormatParse,
            format!("{}: JSON ilegible: {e}", file.display()),
        )
    })?;
    if let Some(why) = header_problem(&raw) {
        let name = file.file_name().map(|n| n.to_string_lossy().into_owned());
        let message = format!(
            "{}: {why}; el elemento entra sin despiece y no se cuenta",
            name.unwrap_or_default()
        );
        return Ok(Some(Diagnostic::new(
            INVALID_BREAKDOWN,
            Severity::Warning,
            message,
        )));
    }
    for (from, to) in [
        ("componentes", "despiece"),
        ("no_se_cuenta", "no_se_cuenta"),
    ] {
        if let Some(rows) = raw
            .get(from)
            .filter(|r| r.as_array().is_some_and(|a| !a.is_empty()))
        {
            manifest.insert(to.into(), without_nulls(rows));
        }
    }
    Ok(None)
}

/// The warning of a breakdown that does not pass (`redes esquema` publishes it).
const INVALID_BREAKDOWN: &str = "W_DESPIECE_INVALIDO";

/// What is wrong with the head of a breakdown file: its schema or its unit.
fn header_problem(raw: &Value) -> Option<String> {
    let schema = raw.get("schema").and_then(Value::as_str);
    if schema != Some(BREAKDOWN_SCHEMA) {
        return Some(format!(
            "esquema {} (se espera {BREAKDOWN_SCHEMA})",
            schema.unwrap_or("ausente")
        ));
    }
    let units = raw.get("unidades").and_then(Value::as_str);
    if units != Some(PIECE_UNITS) {
        return Some(format!(
            "unidades «{}»: la pieza se modela y se mide en metros («{PIECE_UNITS}»)",
            units.unwrap_or("ausentes")
        ));
    }
    None
}

/// A breakdown row with its empty fields left out, as a manifest writes it.
fn without_nulls(rows: &Value) -> Value {
    let Some(rows) = rows.as_array() else {
        return rows.clone();
    };
    Value::Array(
        rows.iter()
            .map(|row| match row.as_object() {
                Some(fields) => Value::Object(
                    fields
                        .iter()
                        .filter(|(_, v)| !v.is_null())
                        .map(|(k, v)| (k.clone(), v.clone()))
                        .collect(),
                ),
                None => row.clone(),
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_identity_part_is_lowercase_letters_digits_and_single_dashes() {
        assert_eq!(identity_part("agua.valvula"), "agua-valvula");
        assert_eq!(identity_part("Pozo  Tipo_A (2)"), "pozo-tipo-a-2");
        assert_eq!(identity_part("--"), "pieza");
        assert_eq!(identity_part("ñandú"), "and");
        let long = identity_part(&"a".repeat(60));
        assert_eq!(long.len(), IDENTITY_MAX_CHARS);
        assert_eq!(
            identity_part(&format!("{}-b", "a".repeat(39))),
            "a".repeat(39)
        );
    }

    #[test]
    fn the_generator_of_a_glb_says_its_tool() {
        let doc = br#"{"asset":{"version":"2.0","generator":"Khronos glTF Blender I/O v4.5"}}"#;
        let mut glb = b"glTF".to_vec();
        glb.extend(2u32.to_le_bytes());
        glb.extend(0u32.to_le_bytes());
        glb.extend((doc.len() as u32).to_le_bytes());
        glb.extend(b"JSON");
        glb.extend(doc);
        assert_eq!(origin(&glb)["herramienta"], "blender");
        assert_eq!(origin(b"nada")["herramienta"], "otro");
        assert_eq!(origin(b"nada")["version"], "sin declarar");
    }
}
