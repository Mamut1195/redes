//! Breakdown (despiece) of every baked piece (D24, F20-10).
//!
//! A recipe declares in its contract (`despiece` of `X.receta.json`) the components of its piece:
//! measured by the volume of their objects, counted by pieces, or known to be missing and why. The
//! Blender driver writes the rows next to the `.glb`; here they are checked against the contract
//! and kept in the manifest. Nothing is priced (D3) and nothing is filled in: a component whose
//! quantity no datum gives stays `—` with its reason.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::bake::ParamSource;

pub const BREAKDOWN_SCHEMA: &str = "redes.despiece/1";
/// Name of the breakdown file next to `<key>.glb`.
pub const BREAKDOWN_SUFFIX: &str = ".despiece.json";
/// How the contract says a component is quantified.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum Measure {
    /// Volume of the component's objects (m³).
    #[serde(rename = "volumen")]
    Volume,
    /// Pieces the component's objects stand for (`redes_piezas`).
    #[serde(rename = "piezas")]
    Pieces,
    /// A component of the piece whose quantity no datum gives: a `—` row with its reason.
    #[serde(rename = "sin_dato")]
    Missing,
    /// A drawn part that is not a material of its own (the water, the sockets of a fitting).
    #[serde(rename = "no_se_cuenta")]
    NotCounted,
}

impl Measure {
    fn unit(self) -> Option<&'static str> {
        match self {
            Measure::Volume => Some("m3"),
            Measure::Pieces => Some("u"),
            Measure::Missing | Measure::NotCounted => None,
        }
    }
}

/// Where the quantity of a component comes from, as the contract names it.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(untagged)]
pub enum SourceTerm {
    /// `diseño` (the project data) or `receta` (a shape value of the recipe).
    Named(SourceKind),
    /// The source the `especificacion` parameter gives to one catalogue parameter.
    Specification {
        #[serde(rename = "especificacion")]
        param: String,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize)]
pub enum SourceKind {
    #[serde(rename = "diseño")]
    Design,
    #[serde(rename = "receta")]
    Recipe,
}

/// One component the recipe declares.
#[derive(Clone, Debug, PartialEq, Deserialize)]
pub struct ContractItem {
    #[serde(rename = "medida")]
    pub measure: Measure,
    #[serde(rename = "descripcion")]
    pub description: String,
    #[serde(rename = "fuente", default)]
    pub sources: Vec<SourceTerm>,
    /// The recipe may not draw it (the cone of a shallow manhole, rungs that do not fit).
    #[serde(rename = "opcional", default)]
    pub optional: bool,
    #[serde(rename = "unidad", default)]
    pub unit: Option<String>,
    #[serde(rename = "motivo", default)]
    pub reason: Option<String>,
    /// Parameter whose value is the DN of a missing component (the bolts of a DN 100 valve).
    #[serde(rename = "dn_de", default)]
    pub dn_param: Option<String>,
}

/// The `despiece` of a recipe contract, by component.
pub type Contract = BTreeMap<String, ContractItem>;

/// What is wrong in a contract, against the recipe's parameters; empty if nothing.
pub fn contract_problems(
    contract: &Contract,
    params: &BTreeMap<String, ParamSource>,
) -> Vec<String> {
    let mut out = Vec::new();
    if contract.is_empty() {
        out.push("despiece sin componentes".to_string());
    }
    let has_specification = params
        .values()
        .any(|s| matches!(s, ParamSource::Specification));
    for (name, item) in contract {
        let measured = item.measure.unit().is_some();
        if item.description.trim().is_empty() {
            out.push(format!("{name}: sin descripcion"));
        }
        if measured && item.sources.is_empty() {
            out.push(format!("{name}: sin fuente"));
        }
        if measured && item.unit.is_some() {
            out.push(format!("{name}: la unidad la da la medida, no se declara"));
        }
        if item.measure == Measure::Missing && item.unit.is_none() {
            out.push(format!("{name}: sin_dato necesita unidad"));
        }
        if !measured && item.reason.as_deref().is_none_or(|r| r.trim().is_empty()) {
            out.push(format!("{name}: sin motivo"));
        }
        for term in &item.sources {
            let SourceTerm::Specification { param } = term else {
                continue;
            };
            let reads_catalogue = matches!(params.get(param), Some(ParamSource::Catalogue { .. }));
            if !reads_catalogue || !has_specification {
                out.push(format!(
                    "{name}: la fuente especificacion «{param}» no es un parámetro de catálogo"
                ));
            }
        }
        if let Some(param) = &item.dn_param
            && !params.contains_key(param)
        {
            out.push(format!("{name}: dn_de «{param}» no es un parámetro"));
        }
    }
    out
}

/// One row of a piece's breakdown, as the recipe writes it and the manifest keeps it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    #[serde(rename = "componente")]
    pub name: String,
    #[serde(rename = "descripcion")]
    pub description: String,
    /// `None` is a quantity no datum gives, shown `—` with [`Component::reason`].
    #[serde(rename = "cantidad")]
    pub quantity: Option<f64>,
    #[serde(rename = "unidad")]
    pub unit: String,
    pub material: Option<String>,
    pub dn_mm: Option<u32>,
    #[serde(rename = "clase")]
    pub class: Option<String>,
    #[serde(rename = "fuente")]
    pub source: Option<String>,
    #[serde(rename = "motivo")]
    pub reason: Option<String>,
}

/// The breakdown file of one baked piece.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PieceBreakdown {
    pub schema: String,
    #[serde(rename = "receta")]
    pub recipe: String,
    #[serde(rename = "componentes")]
    pub components: Vec<Component>,
}

/// Reads the breakdown the recipe wrote and checks it against the recipe's contract.
pub fn read_piece_breakdown(bytes: &[u8], contract: &Contract) -> Result<Vec<Component>, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("E_DESPIECE_INVALIDO: {e}"))?;
    let doc: PieceBreakdown = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("E_DESPIECE_INVALIDO: {e}"))?;
    if doc.schema != BREAKDOWN_SCHEMA {
        return Err(format!(
            "E_DESPIECE_INVALIDO: esquema {} (se espera {BREAKDOWN_SCHEMA})",
            doc.schema
        ));
    }
    let problems = breakdown_problems(&doc.components, contract);
    if problems.is_empty() {
        Ok(doc.components)
    } else {
        Err(format!("E_DESPIECE_INVALIDO: {}", problems.join("; ")))
    }
}

/// Rows that break the contract: undeclared, in another unit, a measured quantity that is not a
/// finite non-negative number, a missing one with a number, or a required component left out.
pub fn breakdown_problems(rows: &[Component], contract: &Contract) -> Vec<String> {
    let mut out = Vec::new();
    for row in rows {
        let Some(item) = contract.get(&row.name) else {
            out.push(format!("{}: no está en el contrato", row.name));
            continue;
        };
        if item.measure == Measure::NotCounted {
            out.push(format!("{}: el contrato dice que no se cuenta", row.name));
            continue;
        }
        let unit = item.measure.unit().or(item.unit.as_deref()).unwrap_or("");
        if row.unit != unit {
            out.push(format!(
                "{}: unidad «{}», el contrato dice «{unit}»",
                row.name, row.unit
            ));
        }
        match (item.measure, row.quantity) {
            (Measure::Missing, Some(q)) => {
                out.push(format!("{}: sin_dato con cantidad {q}", row.name));
            }
            (Measure::Missing, None) => {}
            (_, Some(q)) if q.is_finite() && q >= 0.0 => {}
            (_, q) => out.push(format!("{}: cantidad {q:?}", row.name)),
        }
    }
    for (name, item) in contract {
        let required = !item.optional && item.measure != Measure::NotCounted;
        if required && !rows.iter().any(|r| &r.name == name) {
            out.push(format!("{name}: falta en el despiece"));
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(json: serde_json::Value) -> ContractItem {
        serde_json::from_value(json).unwrap()
    }

    fn manhole_contract() -> Contract {
        Contract::from([
            (
                "losa_fondo".to_string(),
                item(
                    serde_json::json!({"medida": "volumen", "descripcion": "losa", "fuente": ["diseño", "receta"]}),
                ),
            ),
            (
                "tapa".to_string(),
                item(
                    serde_json::json!({"medida": "piezas", "descripcion": "tapa", "fuente": ["receta"]}),
                ),
            ),
            (
                "cono".to_string(),
                item(
                    serde_json::json!({"medida": "volumen", "descripcion": "cono", "fuente": ["receta"], "opcional": true}),
                ),
            ),
            (
                "anillos".to_string(),
                item(
                    serde_json::json!({"medida": "sin_dato", "unidad": "u", "descripcion": "anillos", "motivo": "no consta"}),
                ),
            ),
            (
                "agua".to_string(),
                item(
                    serde_json::json!({"medida": "no_se_cuenta", "descripcion": "agua", "motivo": "no es material"}),
                ),
            ),
        ])
    }

    fn row(name: &str, quantity: Option<f64>, unit: &str) -> Component {
        Component {
            name: name.into(),
            description: name.into(),
            quantity,
            unit: unit.into(),
            material: Some("hormigon".into()),
            dn_mm: None,
            class: None,
            source: Some("receta".into()),
            reason: quantity.is_none().then(|| "no consta".to_string()),
        }
    }

    #[test]
    fn a_breakdown_that_follows_its_contract_passes() {
        let rows = [
            row("losa_fondo", Some(0.45), "m3"),
            row("tapa", Some(1.0), "u"),
            row("anillos", None, "u"),
        ];
        assert!(breakdown_problems(&rows, &manhole_contract()).is_empty());
    }

    #[test]
    fn a_breakdown_that_breaks_its_contract_says_where() {
        let contract = manhole_contract();
        let base = |extra: Vec<Component>| {
            let mut rows = vec![
                row("losa_fondo", Some(0.45), "m3"),
                row("tapa", Some(1.0), "u"),
                row("anillos", None, "u"),
            ];
            rows.extend(extra);
            breakdown_problems(&rows, &contract)
        };
        assert_eq!(
            base(vec![row("rejilla", Some(1.0), "u")]),
            vec!["rejilla: no está en el contrato"]
        );
        assert_eq!(
            base(vec![row("agua", Some(2.0), "m3")]),
            vec!["agua: el contrato dice que no se cuenta"]
        );
        let wrong_unit = [
            row("losa_fondo", Some(1.0), "u"),
            row("tapa", Some(1.0), "u"),
            row("anillos", None, "u"),
        ];
        assert_eq!(
            breakdown_problems(&wrong_unit, &contract),
            vec!["losa_fondo: unidad «u», el contrato dice «m3»"]
        );
        let lacking = [
            row("losa_fondo", Some(0.45), "m3"),
            row("anillos", None, "u"),
        ];
        assert_eq!(
            breakdown_problems(&lacking, &contract),
            vec!["tapa: falta en el despiece"]
        );
        let invented = [
            row("losa_fondo", Some(0.45), "m3"),
            row("tapa", Some(1.0), "u"),
            row("anillos", Some(4.0), "u"),
        ];
        assert_eq!(
            breakdown_problems(&invented, &contract),
            vec!["anillos: sin_dato con cantidad 4"]
        );
        let impossible = [
            row("losa_fondo", Some(-0.1), "m3"),
            row("tapa", None, "u"),
            row("anillos", None, "u"),
        ];
        assert_eq!(breakdown_problems(&impossible, &contract).len(), 2);
    }

    #[test]
    fn a_contract_without_reason_or_source_is_refused() {
        let params = BTreeMap::new();
        assert!(contract_problems(&manhole_contract(), &params).is_empty());
        let bad = Contract::from([
            (
                "a".to_string(),
                item(serde_json::json!({"medida": "volumen", "descripcion": "a"})),
            ),
            (
                "b".to_string(),
                item(serde_json::json!({"medida": "sin_dato", "descripcion": "b", "motivo": "x"})),
            ),
            (
                "c".to_string(),
                item(serde_json::json!({"medida": "no_se_cuenta", "descripcion": "c"})),
            ),
            (
                "d".to_string(),
                item(serde_json::json!({"medida": "piezas", "descripcion": "d",
                    "fuente": [{"especificacion": "segment_length_m"}]})),
            ),
            (
                "e".to_string(),
                item(
                    serde_json::json!({"medida": "sin_dato", "unidad": "u", "descripcion": "e",
                    "motivo": "x", "dn_de": "dn_mm"}),
                ),
            ),
            (
                "f".to_string(),
                item(
                    serde_json::json!({"medida": "piezas", "unidad": "u", "descripcion": " ",
                    "fuente": ["receta"]}),
                ),
            ),
        ]);
        assert_eq!(
            contract_problems(&bad, &params),
            vec![
                "a: sin fuente",
                "b: sin_dato necesita unidad",
                "c: sin motivo",
                "d: la fuente especificacion «segment_length_m» no es un parámetro de catálogo",
                "e: dn_de «dn_mm» no es un parámetro",
                "f: sin descripcion",
                "f: la unidad la da la medida, no se declara",
            ]
        );
        assert_eq!(
            contract_problems(&Contract::new(), &params),
            vec!["despiece sin componentes"]
        );
    }
}
