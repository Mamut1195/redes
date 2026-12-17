//! The user's thresholds for the geometric validation (F13-01). They are saved in the project,
//! so they sit below [`crate::model`]; the rules that use them live in [`crate::validar`].

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

/// Rango admitido `[min, max]`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Rango {
    pub min: f64,
    pub max: f64,
}

/// Umbrales de la validación. Los valores por defecto son **referencia típica**: ajústelos a su
/// norma. Se guardan en el proyecto (`Project::reglas_validacion`) o se pasan con `--reglas`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct ReglasValidacion {
    /// Pendiente admitida de los colectores sanitarios (m/m).
    pub pendiente_sanitario: Rango,
    /// Pendiente admitida de los colectores pluviales y canales (m/m).
    pub pendiente_pluvial: Rango,
    /// Pendiente admitida de los colectores combinados (m/m).
    pub pendiente_combinado: Rango,
    /// Salto de solera en un pozo por encima del cual se espera un subtipo de caída (m).
    pub salto_max_sin_caida_m: f64,
    /// Recubrimiento mínimo de la tubería de alcantarillado (m).
    pub recubrimiento_min_alcantarillado_m: f64,
    /// Recubrimiento mínimo de la tubería de agua potable (m).
    pub recubrimiento_min_agua_m: f64,
    /// Profundidad máxima de un pozo, tapa − solera (m).
    pub profundidad_max_pozo_m: f64,
    /// Separación horizontal mínima entre agua potable y alcantarillado (m).
    pub separacion_horizontal_min_m: f64,
    /// Separación vertical mínima, con el agua por encima, cuando no se cumple la horizontal (m).
    pub separacion_vertical_min_m: f64,
    /// Tolerancia absoluta entre longitud declarada y medida (m).
    pub longitud_tolerancia_m: f64,
    /// Tolerancia relativa entre longitud declarada y medida (tanto por uno).
    pub longitud_tolerancia_rel: f64,
    /// Distance under which two drawn points are the same one (m): a pipe end at its piece, two
    /// copies of one object, a crossing at a node (F20-12). It depends on how the delivery was
    /// drawn, so there is no reference value: without it those rules are not evaluable.
    pub tolerancia_posicion_m: Option<f64>,
    /// How far a node's declared cover (or ground) level may stand off the reference surface
    /// (m) (F18-07, D62). The TIN's own accuracy and the survey decide it, so there is no
    /// reference value: without it `tapa_terreno` is not evaluable.
    pub tapa_terreno_tolerancia_m: Option<f64>,
    /// How far a bend's declared `angulo` may stand off the turn of its two pipes in plan
    /// (degrees) (RD-I7d, D83). How the delivery was drawn decides it, so there is no reference
    /// value: without it `angulo_codo` is not evaluable.
    pub codo_angulo_tolerancia_grados: Option<f64>,
    /// How far the height a pinned element's `apoyo` asks may stand off the one its mouths on the
    /// drawn axis of its pipes give before it is a discrepancy (m) (D149, D-1 (a) of Vista de
    /// cerca). The reference is a drawing one, not a norm: a centimetre does not show in the view.
    pub elemento_apoyo_tolerancia_m: f64,
    /// The `--reglas` file each threshold came from, by key (D28). It is kept when the thresholds
    /// are saved in the project, so a later run still names the file; a key missing here is
    /// Redes' reference, or a project value with no declared source.
    #[serde(rename = "fuentes", skip_serializing_if = "BTreeMap::is_empty")]
    pub sources: BTreeMap<String, String>,
}

impl Default for ReglasValidacion {
    fn default() -> Self {
        ReglasValidacion {
            pendiente_sanitario: Rango {
                min: 0.005,
                max: 0.15,
            },
            pendiente_pluvial: Rango {
                min: 0.003,
                max: 0.15,
            },
            pendiente_combinado: Rango {
                min: 0.003,
                max: 0.15,
            },
            salto_max_sin_caida_m: 0.75,
            recubrimiento_min_alcantarillado_m: 1.0,
            recubrimiento_min_agua_m: 0.8,
            profundidad_max_pozo_m: 5.0,
            separacion_horizontal_min_m: 3.0,
            separacion_vertical_min_m: 0.30,
            longitud_tolerancia_m: 0.5,
            longitud_tolerancia_rel: 0.01,
            tolerancia_posicion_m: None,
            tapa_terreno_tolerancia_m: None,
            codo_angulo_tolerancia_grados: None,
            elemento_apoyo_tolerancia_m: 0.01,
            sources: BTreeMap::new(),
        }
    }
}

impl ReglasValidacion {
    /// Rechaza umbrales sin sentido (negativos, no finitos, `min > max`).
    pub fn comprobar(&self) -> Result<(), String> {
        let escalares = [
            ("salto_max_sin_caida_m", self.salto_max_sin_caida_m),
            (
                "recubrimiento_min_alcantarillado_m",
                self.recubrimiento_min_alcantarillado_m,
            ),
            ("recubrimiento_min_agua_m", self.recubrimiento_min_agua_m),
            ("profundidad_max_pozo_m", self.profundidad_max_pozo_m),
            (
                "separacion_horizontal_min_m",
                self.separacion_horizontal_min_m,
            ),
            ("separacion_vertical_min_m", self.separacion_vertical_min_m),
            ("longitud_tolerancia_m", self.longitud_tolerancia_m),
            ("longitud_tolerancia_rel", self.longitud_tolerancia_rel),
            (
                "tolerancia_posicion_m",
                self.tolerancia_posicion_m.unwrap_or(0.0),
            ),
            (
                "tapa_terreno_tolerancia_m",
                self.tapa_terreno_tolerancia_m.unwrap_or(0.0),
            ),
            (
                "codo_angulo_tolerancia_grados",
                self.codo_angulo_tolerancia_grados.unwrap_or(0.0),
            ),
            (
                "elemento_apoyo_tolerancia_m",
                self.elemento_apoyo_tolerancia_m,
            ),
        ];
        for (k, v) in escalares {
            if !v.is_finite() || v < 0.0 {
                return Err(format!("{k} debe ser un número ≥ 0 (vale {v})"));
            }
        }
        // `-0.0` passes `< 0.0` and would be reported as an «umbral» of -0 (observation 4 of
        // Vista de cerca's review).
        if self.elemento_apoyo_tolerancia_m.is_sign_negative() {
            return Err("elemento_apoyo_tolerancia_m debe ser un número ≥ 0 (vale -0)".to_string());
        }
        for (k, r) in [
            ("pendiente_sanitario", self.pendiente_sanitario),
            ("pendiente_pluvial", self.pendiente_pluvial),
            ("pendiente_combinado", self.pendiente_combinado),
        ] {
            if !r.min.is_finite() || !r.max.is_finite() || r.min < 0.0 || r.min > r.max {
                return Err(format!(
                    "{k}: rango inválido [{}, {}] (0 ≤ min ≤ max)",
                    r.min, r.max
                ));
            }
        }
        Ok(())
    }

    /// Claves que admite el archivo de reglas (para rechazar un campo mal escrito).
    pub fn claves() -> Vec<String> {
        match serde_json::to_value(ReglasValidacion::default()) {
            Ok(serde_json::Value::Object(m)) => m.keys().cloned().collect(),
            _ => Vec::new(),
        }
    }
}
