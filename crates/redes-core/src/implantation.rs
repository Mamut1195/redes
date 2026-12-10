//! The implantation of a structure (D96 a, docs/26 §3.1): four optional keys of a node's `datos`
//! that a plan may bring from the design. They are data with their unit and source like any other,
//! read and shown as declared; Redes never derives one from the ground or the invert.

/// Level of the platform the structure sits on, in the plan's vertical datum. Not `cota_terreno`.
pub const COTA_IMPLANTACION: &str = "cota_implantacion";
/// Width of the platform beyond the structure's footprint.
pub const MARGEN_IMPLANTACION: &str = "margen_implantacion";
/// Cut slope, horizontal per unit of vertical.
pub const TALUD_CORTE: &str = "talud_corte";
/// Fill slope, horizontal per unit of vertical.
pub const TALUD_RELLENO: &str = "talud_relleno";

/// The unit a slope is declared in: `1.5` is 1.5H:1V.
pub const SLOPE_UNIT: &str = "H/V";

/// What values a key admits besides a finite number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Admits {
    AnyLevel,
    ZeroOrMore,
    MoreThanZero,
}

/// One implantation key, the only unit it is read in and the values it admits.
struct ImplantationKey {
    key: &'static str,
    unit: &'static str,
    admits: Admits,
}

const KEYS: [ImplantationKey; 4] = [
    ImplantationKey {
        key: COTA_IMPLANTACION,
        unit: "m",
        admits: Admits::AnyLevel,
    },
    ImplantationKey {
        key: MARGEN_IMPLANTACION,
        unit: "m",
        admits: Admits::ZeroOrMore,
    },
    ImplantationKey {
        key: TALUD_CORTE,
        unit: SLOPE_UNIT,
        admits: Admits::MoreThanZero,
    },
    ImplantationKey {
        key: TALUD_RELLENO,
        unit: SLOPE_UNIT,
        admits: Admits::MoreThanZero,
    },
];

/// Whether `key` is one of the four implantation keys.
pub fn is_implantation_key(key: &str) -> bool {
    KEYS.iter().any(|k| k.key == key)
}

/// Why a declared `valor` in `unidad` cannot be the implantation key `key`, or `None` when it can
/// (or `key` is not an implantation key). Nothing is converted: a slope in degrees or a level in
/// feet is refused, not turned into H/V or metres.
pub fn refusal(key: &str, valor: f64, unidad: &str) -> Option<String> {
    let spec = KEYS.iter().find(|k| k.key == key)?;
    if unidad != spec.unit {
        return Some(format!(
            "unidad «{unidad}», se espera «{}» (no se convierte)",
            spec.unit
        ));
    }
    match spec.admits {
        _ if !valor.is_finite() => Some(format!("valor {valor} no es un número finito")),
        Admits::ZeroOrMore if valor < 0.0 => Some(format!("valor {valor} negativo")),
        Admits::MoreThanZero if valor <= 0.0 => Some(format!(
            "valor {valor}: un talud es mayor que 0 (horizontal por cada unidad vertical)"
        )),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_four_keys_take_their_unit_and_nothing_else() {
        assert_eq!(refusal(COTA_IMPLANTACION, 3024.1, "m"), None);
        assert_eq!(refusal(MARGEN_IMPLANTACION, 0.0, "m"), None);
        assert_eq!(refusal(TALUD_CORTE, 1.0, "H/V"), None);
        assert_eq!(refusal(TALUD_RELLENO, 1.5, "H/V"), None);
        assert!(refusal(COTA_IMPLANTACION, 3024.1, "ft").is_some());
        assert!(refusal(MARGEN_IMPLANTACION, 1.0, "H/V").is_some());
        assert!(refusal(TALUD_CORTE, 1.0, "m").is_some());
        assert!(refusal(TALUD_RELLENO, 45.0, "°").is_some());
    }

    #[test]
    fn a_slope_is_more_than_zero_and_a_margin_not_negative() {
        assert!(refusal(TALUD_CORTE, 0.0, "H/V").is_some());
        assert!(refusal(TALUD_RELLENO, -1.0, "H/V").is_some());
        assert!(refusal(MARGEN_IMPLANTACION, -0.5, "m").is_some());
        assert_eq!(refusal(COTA_IMPLANTACION, -12.0, "m"), None);
        assert!(refusal(COTA_IMPLANTACION, f64::NAN, "m").is_some());
    }

    #[test]
    fn other_keys_are_not_judged() {
        assert!(!is_implantation_key("cota_terreno"));
        assert!(is_implantation_key(TALUD_RELLENO));
        assert_eq!(refusal("caudal", -1.0, "ft"), None);
    }
}
