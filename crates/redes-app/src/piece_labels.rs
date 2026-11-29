//! The «Pieza horneada» lines of the inspector in Spanish (D13, F20-00e): each catalogue value of
//! a baked piece with its label, its value in mm, m or degrees, and where it came from. The
//! recipe parameters keep their internal English names; only what is shown is translated.

use redes_core::bake::{EXTRAS_PREFIX, piece_source};
use redes_core::biblioteca::Entrada;
use redes_core::model::SIN_DATO;
use serde_json::Value as Json;

#[derive(Clone, Copy, Debug, PartialEq)]
enum Shown {
    Millimetres,
    Metres,
    Degrees,
    Text,
}

/// The Spanish label and display unit of each catalogue parameter of the recipes.
fn label_of(param: &str) -> Option<(&'static str, Shown)> {
    Some(match param {
        "outside_diameter_m" => ("diámetro exterior", Shown::Millimetres),
        "inner_diameter_m" => ("diámetro interior", Shown::Millimetres),
        "wall_thickness_m" => ("espesor de pared", Shown::Millimetres),
        "segment_length_m" => ("longitud de tubo", Shown::Metres),
        "joint_type" => ("tipo de junta", Shown::Text),
        "angle_deg" => ("ángulo", Shown::Degrees),
        "insertion_m" => ("profundidad de inserción", Shown::Millimetres),
        _ => return None,
    })
}

/// The source line of the piece and one line per catalogue value, or `None` for a piece whose
/// recipe reads no catalogue.
pub fn piece_lines(piece: &Entrada) -> Option<(String, Vec<String>)> {
    let (line, sources) = piece_source(piece)?;
    let lines = sources
        .iter()
        .map(|(param, source)| {
            let raw = piece.extras.get(&format!("{EXTRAS_PREFIX}{param}"));
            match label_of(param) {
                Some((label, shown)) => {
                    let value = value_text(raw.map(String::as_str), shown);
                    format!("{label}: {value} · {}", source_text(source, &value))
                }
                // A parameter without a label shows its name: the test of every recipe catches it.
                None => format!("{param}: {}", source_text(source, "")),
            }
        })
        .collect();
    Some((source_text(&line, ""), lines))
}

/// The manifest keeps numbers and objects as JSON text and words as bare text.
fn value_text(raw: Option<&str>, shown: Shown) -> String {
    let Some(raw) = raw else {
        return SIN_DATO.to_string();
    };
    match serde_json::from_str::<Json>(raw).unwrap_or_else(|_| Json::from(raw)) {
        Json::Null => SIN_DATO.to_string(),
        Json::Number(n) => n
            .as_f64()
            .map_or(SIN_DATO.to_string(), |v| number(v, shown)),
        Json::Object(per_port) if shown == Shown::Millimetres => per_port
            .iter()
            .map(|(port, v)| match v.as_f64() {
                Some(v) => format!("{port} {}", number(v, shown)),
                None => format!("{port} {SIN_DATO}"),
            })
            .collect::<Vec<_>>()
            .join(", "),
        // The recipe's table by material: its value is a drawing proportion, not a datum.
        Json::Object(_) => "tabla de la receta".into(),
        Json::String(s) => s.replace('_', " "),
        other => other.to_string(),
    }
}

fn number(v: f64, shown: Shown) -> String {
    match shown {
        Shown::Millimetres => format!("{} mm", trimmed(v * 1000.0, 1)),
        Shown::Metres => format!("{} m", trimmed(v, 2)),
        Shown::Degrees => format!("{}°", trimmed(v, 1)),
        Shown::Text => trimmed(v, 3),
    }
}

fn trimmed(v: f64, decimals: usize) -> String {
    let text = format!("{v:.decimals$}");
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.').to_string()
    } else {
        text
    }
}

/// The contract words `no_publicado`/`no_aplica` read as Spanish, and a `—` already shown as the
/// value is not repeated.
fn source_text(source: &str, value: &str) -> String {
    let plain = source
        .replace("no_publicado", "no publicado")
        .replace("no_aplica", "no aplica");
    match plain.strip_prefix(&format!("{SIN_DATO} · ")) {
        Some(rest) if value == SIN_DATO => rest.to_string(),
        _ => plain,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use redes_core::bake::{LoadedRecipe, ParamSource, SPEC_EXTRA};
    use std::path::Path;

    fn recipes() -> Vec<LoadedRecipe> {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender");
        let mut out = Vec::new();
        for entry in std::fs::read_dir(dir).unwrap() {
            let path = entry.unwrap().path();
            if path.to_string_lossy().ends_with(".receta.json") {
                out.push(LoadedRecipe::load(&path).unwrap());
            }
        }
        out
    }

    fn piece(extras: &[(&str, &str)]) -> Entrada {
        let mut e = Entrada {
            id: "x".into(),
            familia: "agua.tuberia".into(),
            subtipo: None,
            dn_mm: None,
            archivo: String::new(),
            escala: 1.0,
            triangulos: 0,
            dimensiones_m: [0.0; 3],
            bytes: 0,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            anclas: Default::default(),
            extras: Default::default(),
            licencia: None,
            autor: None,
        };
        for (k, v) in extras {
            e.extras.insert(k.to_string(), v.to_string());
        }
        e
    }

    /// Every catalogue parameter of every recipe, as the manifest keeps it, is shown in Spanish:
    /// no internal name reaches the inspector.
    #[test]
    fn no_english_parameter_name_leaks_into_the_inspector() {
        let mut names = Vec::new();
        for r in recipes() {
            for (name, source) in &r.recipe.params {
                if matches!(source, ParamSource::Catalogue { .. }) {
                    names.push(name.clone());
                }
            }
        }
        names.sort();
        names.dedup();
        assert!(names.contains(&"inner_diameter_m".to_string()), "{names:?}");
        let mut extras = vec![(SPEC_EXTRA.to_string(), "catálogo X".to_string())];
        for name in &names {
            extras.push((format!("{SPEC_EXTRA}.{name}"), "catálogo".into()));
            extras.push((format!("{EXTRAS_PREFIX}{name}"), "0.1".into()));
        }
        let borrowed: Vec<(&str, &str)> = extras
            .iter()
            .map(|(k, v)| (k.as_str(), v.as_str()))
            .collect();
        let (_, lines) = piece_lines(&piece(&borrowed)).unwrap();
        assert_eq!(lines.len(), names.len());
        for line in &lines {
            for name in &names {
                assert!(!line.contains(name.as_str()), "«{name}» in «{line}»");
            }
            assert!(!line.contains('_'), "an internal key in «{line}»");
        }
    }

    #[test]
    fn values_show_in_mm_m_or_degrees_followed_by_their_source() {
        let (line, lines) = piece_lines(&piece(&[
            (SPEC_EXTRA, "catálogo Plastigama"),
            ("horneado.especificacion.inner_diameter_m", "catálogo"),
            ("horneado.inner_diameter_m", "0.1032"),
            ("horneado.especificacion.segment_length_m", "catálogo"),
            ("horneado.segment_length_m", "6.0"),
            ("horneado.especificacion.angle_deg", "catálogo"),
            ("horneado.angle_deg", "45.0"),
            ("horneado.especificacion.joint_type", "catálogo"),
            ("horneado.joint_type", "campana_espiga"),
            ("horneado.especificacion.insertion_m", "catálogo"),
            ("horneado.insertion_m", "{\"a\":0.063,\"b\":0.063}"),
            (
                "horneado.especificacion.outside_diameter_m",
                "no_publicado en el catálogo: — · sin especificación de fabricante",
            ),
            ("horneado.outside_diameter_m", "null"),
        ]))
        .unwrap();
        assert_eq!(line, "catálogo Plastigama");
        for expected in [
            "diámetro interior: 103.2 mm · catálogo",
            "longitud de tubo: 6 m · catálogo",
            "ángulo: 45° · catálogo",
            "tipo de junta: campana espiga · catálogo",
            "profundidad de inserción: a 63 mm, b 63 mm · catálogo",
            "diámetro exterior: — · no publicado en el catálogo: — · sin especificación de fabricante",
        ] {
            assert!(lines.iter().any(|l| l == expected), "{expected}: {lines:?}");
        }
        let (_, lines) = piece_lines(&piece(&[
            (SPEC_EXTRA, "sin especificación de fabricante"),
            (
                "horneado.especificacion.outside_diameter_m",
                "— · sin especificación de fabricante",
            ),
            ("horneado.outside_diameter_m", "null"),
        ]))
        .unwrap();
        assert_eq!(
            lines,
            ["diámetro exterior: — · sin especificación de fabricante"]
        );
    }
}
