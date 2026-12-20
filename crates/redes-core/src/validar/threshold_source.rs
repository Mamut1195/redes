//! Where each finding's threshold comes from (D28, RD-I8): the `--reglas` file that set it, or
//! Redes' reference value, which is not a norm. Rules that compare against zero or against the
//! catalogue have no adjustable threshold and say so instead.

use std::collections::BTreeMap;

use super::bend_angle::BEND_ANGLE_TOLERANCE;
use super::element::{SUPPORT, SUPPORT_TOLERANCE};
use super::ground::GROUND_TOLERANCE;
use super::{Hallazgo, ReglasValidacion, categoria, rango_de};
use crate::families::Category;
use crate::model::Project;

/// A threshold that keeps Redes' reference value (D6): typical, not a norm.
pub const REDES_REFERENCE: &str = "referencia de Redes, no norma";
/// A threshold saved in the project with a value other than the reference and no file named.
pub const UNDECLARED_PROJECT_THRESHOLD: &str = "umbral del proyecto sin fuente declarada";
/// A rule that compares two declared values with each other (zero is not a threshold).
pub const GEOMETRIC_RULE: &str = "sin umbral ajustable: comparación geométrica entre datos";
/// What the joint rules read instead of a threshold (D112, D117, D139).
pub const JOINT_SOURCES: &str =
    "sin umbral: catálogo del fabricante, norma de bridas del usuario o plan (D112, D117)";
/// The direction change rule reads its limits from the assigned catalogue (D22).
pub const CATALOGUE_LIMIT: &str = "catálogo del fabricante asignado al tramo (D22)";
/// A turn at a straight valve the catalogue cannot judge is weighed against «runs straight on»
/// (0.5°, F20-00c): the valve is a straight piece (D150, D-1 (a) of «Respaldo visual»).
pub const STRAIGHT_PIECE_TURN: &str =
    "referencia de Redes, no norma: una válvula es una pieza recta (D150)";
/// Position tolerance never has a reference value: without it the rule is not evaluable.
pub const NO_POSITION_TOLERANCE: &str =
    "sin umbral: falta `tolerancia_posicion_m` en las reglas (no tiene valor de referencia)";

/// The cover-against-ground tolerance has no reference value either (D62).
pub const NO_GROUND_TOLERANCE: &str =
    "sin umbral: falta `tapa_terreno_tolerancia_m` en las reglas (no tiene valor de referencia)";

/// Nor has the bend angle tolerance (D83).
pub const NO_BEND_ANGLE_TOLERANCE: &str = "sin umbral: falta `codo_angulo_tolerancia_grados` en las reglas (no tiene valor de referencia)";

const POSITION_TOLERANCE: &str = "tolerancia_posicion_m";

/// The label of the `--reglas` file a threshold came from.
pub fn rules_file_label(file_name: &str) -> String {
    format!("archivo de reglas «{file_name}» (--reglas)")
}

/// The source of every threshold key of a set of rules.
pub(super) struct ThresholdSources {
    by_key: BTreeMap<String, String>,
}

impl ThresholdSources {
    pub(super) fn new(rules: &ReglasValidacion) -> ThresholdSources {
        let mine = object_of(rules);
        let reference = object_of(&ReglasValidacion::default());
        let by_key = ReglasValidacion::claves()
            .into_iter()
            .map(|key| {
                let label = match rules.sources.get(&key) {
                    Some(declared) => declared.clone(),
                    None if key == POSITION_TOLERANCE && rules.tolerancia_posicion_m.is_none() => {
                        NO_POSITION_TOLERANCE.to_string()
                    }
                    None if key == GROUND_TOLERANCE
                        && rules.tapa_terreno_tolerancia_m.is_none() =>
                    {
                        NO_GROUND_TOLERANCE.to_string()
                    }
                    None if key == BEND_ANGLE_TOLERANCE
                        && rules.codo_angulo_tolerancia_grados.is_none() =>
                    {
                        NO_BEND_ANGLE_TOLERANCE.to_string()
                    }
                    None if mine.get(&key) == reference.get(&key) => REDES_REFERENCE.to_string(),
                    None => UNDECLARED_PROJECT_THRESHOLD.to_string(),
                };
                (key, label)
            })
            .collect();
        ThresholdSources { by_key }
    }

    /// The source of the threshold `finding` was judged against.
    pub(super) fn of_finding(&self, p: &Project, finding: &Hallazgo) -> String {
        let keys = threshold_keys(p, finding);
        if keys.is_empty() {
            return rule_without_threshold(&finding.regla).to_string();
        }
        let mut labels: Vec<&str> = Vec::new();
        for key in keys {
            let label = self
                .by_key
                .get(key.as_str())
                .map_or(REDES_REFERENCE, String::as_str);
            if !labels.contains(&label) {
                labels.push(label);
            }
        }
        labels.join("; ")
    }

    /// The source of the threshold of `key`.
    pub(super) fn of_key(&self, key: &str) -> String {
        self.by_key
            .get(key)
            .map_or_else(|| REDES_REFERENCE.to_string(), String::clone)
    }
}

fn object_of(rules: &ReglasValidacion) -> serde_json::Map<String, serde_json::Value> {
    match serde_json::to_value(rules) {
        Ok(serde_json::Value::Object(m)) => m,
        _ => serde_json::Map::new(),
    }
}

fn rule_without_threshold(rule: &str) -> &'static str {
    match rule {
        "cambio_direccion" => CATALOGUE_LIMIT,
        "brida_discrepante" | "pieza_sin_especificacion" => JOINT_SOURCES,
        _ => GEOMETRIC_RULE,
    }
}

/// The threshold keys a finding of its rule is judged against; empty for a rule without one.
fn threshold_keys(p: &Project, finding: &Hallazgo) -> Vec<String> {
    let link = || finding.objetos.iter().find_map(|code| p.link_by_code(code));
    match finding.regla.as_str() {
        "pendiente" => match link() {
            Some(l) => {
                let (system, _) = rango_de(l, &ReglasValidacion::default());
                vec![format!("pendiente_{system}")]
            }
            None => ["sanitario", "pluvial", "combinado"]
                .map(|s| format!("pendiente_{s}"))
                .to_vec(),
        },
        "salto_pozo" => vec!["salto_max_sin_caida_m".into()],
        "recubrimiento" => match link().and_then(|l| categoria(&l.family)) {
            Some(Category::Agua) => vec!["recubrimiento_min_agua_m".into()],
            _ => vec!["recubrimiento_min_alcantarillado_m".into()],
        },
        "profundidad_pozo" => vec!["profundidad_max_pozo_m".into()],
        "tapa_terreno" => vec![GROUND_TOLERANCE.into()],
        "angulo_codo" => vec![BEND_ANGLE_TOLERANCE.into()],
        SUPPORT => vec![SUPPORT_TOLERANCE.into()],
        "separacion" => vec![
            "separacion_horizontal_min_m".into(),
            "separacion_vertical_min_m".into(),
        ],
        "longitud" => vec![
            "longitud_tolerancia_m".into(),
            "longitud_tolerancia_rel".into(),
        ],
        "extremo_suelto" | "piezas_solapadas" | "cruce_sin_nodo" | "duplicado" => {
            vec![POSITION_TOLERANCE.into()]
        }
        _ => Vec::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_reference_value_is_not_a_norm_and_a_changed_one_without_file_says_so() {
        let mut rules = ReglasValidacion::default();
        let sources = ThresholdSources::new(&rules);
        assert_eq!(sources.by_key["profundidad_max_pozo_m"], REDES_REFERENCE);
        assert_eq!(sources.by_key[POSITION_TOLERANCE], NO_POSITION_TOLERANCE);
        assert_eq!(sources.by_key[GROUND_TOLERANCE], NO_GROUND_TOLERANCE);
        assert_eq!(
            sources.by_key[BEND_ANGLE_TOLERANCE],
            NO_BEND_ANGLE_TOLERANCE
        );

        rules.profundidad_max_pozo_m = 8.0;
        rules.tolerancia_posicion_m = Some(0.05);
        rules.tapa_terreno_tolerancia_m = Some(0.10);
        let sources = ThresholdSources::new(&rules);
        assert_eq!(
            sources.by_key["profundidad_max_pozo_m"],
            UNDECLARED_PROJECT_THRESHOLD
        );
        assert_eq!(
            sources.by_key[POSITION_TOLERANCE],
            UNDECLARED_PROJECT_THRESHOLD
        );
        assert_eq!(
            sources.by_key[GROUND_TOLERANCE],
            UNDECLARED_PROJECT_THRESHOLD
        );
        assert_eq!(sources.by_key["salto_max_sin_caida_m"], REDES_REFERENCE);

        let file = rules_file_label("epmaps.json");
        rules
            .sources
            .insert("profundidad_max_pozo_m".into(), file.clone());
        let sources = ThresholdSources::new(&rules);
        assert_eq!(sources.by_key["profundidad_max_pozo_m"], file);
    }
}
