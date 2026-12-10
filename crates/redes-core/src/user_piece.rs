//! The breakdown of a user's own piece (F20-15, D24): a `.glb` modelled in Blender by the user or
//! an agent following `skills/redes-modelado`, with its `<piece>.despiece.json` next to it.
//!
//! A user's piece has no recipe, so its breakdown file carries what a recipe contract says (the
//! parts that are not counted) and its rows are checked against the `.glb` itself: every declared
//! component has objects, every drawn object is declared, and each measured quantity is what the
//! mesh measures. A piece whose breakdown fails is still drawn, but stays out of the bill with
//! the reason (never counted half right).

use std::collections::{BTreeMap, BTreeSet};

use serde::Deserialize;

use crate::biblioteca::MeshObject;
use crate::breakdown::{BREAKDOWN_SCHEMA, Component};
use crate::model::Dato;

/// Units a user's piece is modelled in: the `.glb` is measured in metres.
pub const PIECE_UNITS: &str = "m";
/// A volume row matches its objects within this fraction of the measured volume…
pub const VOLUME_TOLERANCE_REL: f64 = 0.005;
/// …or within 1 cm³, whichever is larger. The rows are written to 6 decimals (council of 01/12 on
/// F20-15, Q1): a floor of 0.0001 m³ was as large as the stem of the example valve and hid a wrong
/// declaration of it.
pub const VOLUME_TOLERANCE_M3: f64 = 1e-6;

const VOLUME_UNIT: &str = "m3";
const PIECES_UNIT: &str = "u";

/// The `<piece>.despiece.json` of a user's piece.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct UserBreakdownFile {
    schema: String,
    #[serde(rename = "pieza")]
    piece: String,
    #[serde(rename = "unidades")]
    units: String,
    #[serde(rename = "componentes")]
    components: Vec<StrictComponent>,
    #[serde(rename = "no_se_cuenta", default)]
    not_counted: Vec<NotCounted>,
}

/// A row as [`Component`], with unknown fields refused so a typo is not lost silently.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct StrictComponent {
    #[serde(rename = "componente")]
    name: String,
    #[serde(rename = "descripcion")]
    description: String,
    #[serde(rename = "cantidad")]
    quantity: Option<f64>,
    #[serde(rename = "unidad")]
    unit: String,
    material: Option<String>,
    dn_mm: Option<u32>,
    #[serde(rename = "clase")]
    class: Option<String>,
    #[serde(rename = "fuente")]
    source: Option<String>,
    #[serde(rename = "motivo")]
    reason: Option<String>,
    /// The material's density with its source, for a volume row (F15-11c, D26).
    #[serde(rename = "densidad", default)]
    density: Option<Dato>,
}

impl From<StrictComponent> for Component {
    fn from(c: StrictComponent) -> Component {
        Component {
            name: c.name,
            description: c.description,
            quantity: c.quantity,
            unit: c.unit,
            material: c.material,
            dn_mm: c.dn_mm,
            class: c.class,
            source: c.source,
            reason: c.reason,
            density: c.density,
        }
    }
}

/// A drawn part that is not a material of the piece (the water of the bore).
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NotCounted {
    #[serde(rename = "componente")]
    pub name: String,
    #[serde(rename = "motivo")]
    pub reason: String,
}

/// What is wrong with a user's breakdown, by the warning the CLI gives for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Problem {
    /// The file breaks the contract (`W_DESPIECE_INVALIDO`).
    Invalid(String),
    /// A drawn object no component declares (`W_DESPIECE_NO_DECLARADO`).
    Undeclared(String),
    /// A declared component with no object (`W_DESPIECE_SIN_OBJETO`).
    WithoutObject(String),
    /// A quantity that is not what the mesh measures (`W_DESPIECE_CANTIDAD`).
    Quantity(String),
}

impl Problem {
    pub fn code(&self) -> &'static str {
        match self {
            Problem::Invalid(_) => "W_DESPIECE_INVALIDO",
            Problem::Undeclared(_) => "W_DESPIECE_NO_DECLARADO",
            Problem::WithoutObject(_) => "W_DESPIECE_SIN_OBJETO",
            Problem::Quantity(_) => "W_DESPIECE_CANTIDAD",
        }
    }
    pub fn text(&self) -> &str {
        match self {
            Problem::Invalid(t)
            | Problem::Undeclared(t)
            | Problem::WithoutObject(t)
            | Problem::Quantity(t) => t,
        }
    }
}

/// Why a piece imported without a breakdown file has none.
pub fn missing_breakdown_reason(file_name: &str) -> String {
    format!("pieza propia sin despiece: no hay {file_name} junto al .glb")
}

/// Why a piece whose breakdown failed has none: its problems, in one line.
pub fn invalid_breakdown_reason(problems: &[Problem]) -> String {
    let texts: Vec<&str> = problems.iter().map(Problem::text).collect();
    format!(
        "despiece de la pieza propia no válido: {}",
        texts.join("; ")
    )
}

/// The rows of a user's piece, if its breakdown file holds against the objects of its `.glb`.
pub fn check_user_breakdown(
    breakdown: &[u8],
    objects: &[MeshObject],
    scale: f64,
) -> Result<Vec<Component>, Vec<Problem>> {
    let file = parse(breakdown).map_err(|e| vec![Problem::Invalid(e)])?;
    let mut problems = header_problems(&file, scale);
    let rows: Vec<Component> = file.components.into_iter().map(Component::from).collect();
    problems.extend(rows_problems(&rows, &file.not_counted));
    problems.extend(parts_problems(
        &rows,
        &file.not_counted,
        &BTreeSet::new(),
        objects,
    ));
    if problems.is_empty() {
        Ok(rows)
    } else {
        Err(problems)
    }
}

/// What is wrong with the rows and the parts not counted of a breakdown, before looking at the
/// `.glb`: a library element's breakdown is checked by the same rules (F25-01).
pub fn rows_problems(rows: &[Component], not_counted: &[NotCounted]) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut invalid = |text: String| out.push(Problem::Invalid(text));
    if rows.is_empty() {
        invalid("despiece sin componentes".into());
    }
    for row in rows {
        for text in row_problems(row) {
            invalid(text);
        }
    }
    for part in not_counted {
        if part.reason.trim().is_empty() {
            invalid(format!("{}: no se cuenta sin motivo", part.name));
        }
        if rows.iter().any(|r| r.name == part.name) {
            invalid(format!(
                "{}: está en componentes y en no_se_cuenta",
                part.name
            ));
        }
    }
    out
}

/// What is wrong between a breakdown and the objects of its `.glb`: drawn objects nobody declares,
/// declared parts with no object and quantities that are not what the mesh measures. `referenced`
/// are parts drawn by other library elements (a component's `parte`, F25-01): an object may carry
/// them, but none has to.
pub fn parts_problems(
    rows: &[Component],
    not_counted: &[NotCounted],
    referenced: &BTreeSet<&str>,
    objects: &[MeshObject],
) -> Vec<Problem> {
    let not_counted: BTreeSet<&str> = not_counted.iter().map(|n| n.name.as_str()).collect();
    let drawable: BTreeSet<&str> = not_counted.union(referenced).copied().collect();
    let mut out = undeclared_objects(objects, rows, &drawable);
    out.extend(components_without_objects(objects, rows, &not_counted));
    out.extend(quantity_mismatches(objects, rows));
    out
}

fn parse(bytes: &[u8]) -> Result<UserBreakdownFile, String> {
    let text = std::str::from_utf8(bytes).map_err(|e| format!("no es UTF-8: {e}"))?;
    let raw: serde_json::Value = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| format!("JSON ilegible: {e}"))?;
    match raw.get("schema").and_then(serde_json::Value::as_str) {
        Some(BREAKDOWN_SCHEMA) => {}
        Some(other) => return Err(format!("esquema {other} (se espera {BREAKDOWN_SCHEMA})")),
        None => return Err(format!("falta \"schema\": \"{BREAKDOWN_SCHEMA}\"")),
    }
    serde_json::from_value(raw).map_err(|e| format!("no cumple el contrato: {e}"))
}

fn header_problems(file: &UserBreakdownFile, scale: f64) -> Vec<Problem> {
    let mut out = Vec::new();
    let mut invalid = |text: String| out.push(Problem::Invalid(text));
    if file.schema != BREAKDOWN_SCHEMA {
        invalid(format!("esquema {}", file.schema));
    }
    if file.piece.trim().is_empty() {
        invalid("sin nombre de pieza (pieza)".into());
    }
    if file.units != PIECE_UNITS {
        invalid(format!(
            "unidades «{}»: la pieza se modela y se mide en metros («{PIECE_UNITS}»)",
            file.units
        ));
    }
    if (scale - 1.0).abs() > 1e-12 {
        invalid(format!(
            "se importa con --escala {scale}: el despiece se midió en la pieza sin escalar"
        ));
    }
    out
}

fn row_problems(row: &Component) -> Vec<String> {
    let name = &row.name;
    let mut out = Vec::new();
    let blank = |v: &Option<String>| v.as_deref().is_none_or(|t| t.trim().is_empty());
    if name.trim().is_empty() {
        out.push("fila sin componente".to_string());
    }
    if row.description.trim().is_empty() {
        out.push(format!("{name}: sin descripcion"));
    }
    if row.unit != VOLUME_UNIT && row.unit != PIECES_UNIT {
        out.push(format!(
            "{name}: unidad «{}» (se mide en «{VOLUME_UNIT}» o «{PIECES_UNIT}»)",
            row.unit
        ));
    }
    match row.quantity {
        Some(q) if !q.is_finite() || q < 0.0 => out.push(format!("{name}: cantidad {q}")),
        Some(_) => {
            if blank(&row.source) {
                out.push(format!("{name}: sin fuente"));
            }
            if blank(&row.material) {
                out.push(format!("{name}: sin material"));
            }
        }
        None => {
            if blank(&row.reason) {
                out.push(format!("{name}: sin_dato sin motivo"));
            }
        }
    }
    if let Some(d) = &row.density {
        if row.unit != VOLUME_UNIT {
            out.push(format!(
                "{name}: densidad en una fila en «{}» (solo se pesa un volumen, «{VOLUME_UNIT}»)",
                row.unit
            ));
        }
        if let Err(why) = crate::cantidades::declared_density_t_m3(d) {
            out.push(format!("{name}: {why}"));
        }
    }
    out
}

fn undeclared_objects(
    objects: &[MeshObject],
    rows: &[Component],
    not_counted: &BTreeSet<&str>,
) -> Vec<Problem> {
    objects
        .iter()
        .filter_map(|o| match o.part.as_deref() {
            None => Some(Problem::Undeclared(format!(
                "objeto «{}» sin redes_parte: no se sabe de qué componente es",
                o.name
            ))),
            Some(part) if !rows.iter().any(|r| r.name == part) && !not_counted.contains(part) => {
                Some(Problem::Undeclared(format!(
                    "objeto «{}» de componente «{part}» no declarado en el despiece",
                    o.name
                )))
            }
            Some(_) => None,
        })
        .collect()
}

fn components_without_objects(
    objects: &[MeshObject],
    rows: &[Component],
    not_counted: &BTreeSet<&str>,
) -> Vec<Problem> {
    let drawn: BTreeSet<&str> = objects.iter().filter_map(|o| o.part.as_deref()).collect();
    let measured = rows
        .iter()
        .filter(|r| r.quantity.is_some())
        .map(|r| r.name.as_str());
    let declared: BTreeSet<&str> = measured.chain(not_counted.iter().copied()).collect();
    declared
        .into_iter()
        .filter(|name| !drawn.contains(name))
        .map(|name| {
            Problem::WithoutObject(format!(
                "componente «{name}» declarado sin ningún objeto con redes_parte «{name}»"
            ))
        })
        .collect()
}

/// Component and material a row or an object is measured by.
type QuantityKey = (String, String);

fn quantity_mismatches(objects: &[MeshObject], rows: &[Component]) -> Vec<Problem> {
    let mut out = Vec::new();
    for unit in [VOLUME_UNIT, PIECES_UNIT] {
        let declared = declared_by_key(rows, unit);
        let components: BTreeSet<&str> = declared.keys().map(|(c, _)| c.as_str()).collect();
        let mut measured: BTreeMap<QuantityKey, f64> = BTreeMap::new();
        for o in objects {
            let Some(part) = o.part.as_deref().filter(|p| components.contains(p)) else {
                continue;
            };
            if unit == VOLUME_UNIT && !o.closed() {
                out.push(Problem::Quantity(format!(
                    "objeto «{}» de «{part}»: malla abierta o no múltiple ({} aristas que no comparten exactamente dos caras), su volumen no se puede medir",
                    o.name, o.open_edges
                )));
            }
            if unit == PIECES_UNIT
                && let Some(n) = o.pieces.filter(|n| *n < 1.0 || n.fract() != 0.0)
            {
                out.push(Problem::Quantity(format!(
                    "objeto «{}» de «{part}»: redes_piezas {n} no es un número entero de piezas",
                    o.name
                )));
            }
            let amount = if unit == VOLUME_UNIT {
                o.volume_m3
            } else {
                o.counted_pieces()
            };
            let key = (part.to_string(), o.material.clone().unwrap_or_default());
            *measured.entry(key).or_insert(0.0) += amount;
        }
        let keys: BTreeSet<&QuantityKey> = declared.keys().chain(measured.keys()).collect();
        for key in keys {
            let d = declared.get(key).copied().unwrap_or(0.0);
            let m = measured.get(key).copied().unwrap_or(0.0);
            if !quantity_matches(unit, d, m) {
                out.push(Problem::Quantity(mismatch_text(unit, key, d, m)));
            }
        }
    }
    out
}

fn declared_by_key(rows: &[Component], unit: &str) -> BTreeMap<QuantityKey, f64> {
    let mut out = BTreeMap::new();
    for r in rows.iter().filter(|r| r.unit == unit) {
        if let Some(q) = r.quantity {
            let key = (r.name.clone(), r.material.clone().unwrap_or_default());
            *out.entry(key).or_insert(0.0) += q;
        }
    }
    out
}

/// Whether a declared quantity is the measured one: pieces exactly, volumes within the tolerance.
pub fn quantity_matches(unit: &str, declared: f64, measured: f64) -> bool {
    if unit == PIECES_UNIT {
        return (declared - measured).abs() < 1e-9;
    }
    (declared - measured).abs() <= (VOLUME_TOLERANCE_REL * measured.abs()).max(VOLUME_TOLERANCE_M3)
}

fn mismatch_text(
    unit: &str,
    (part, material): &QuantityKey,
    declared: f64,
    measured: f64,
) -> String {
    let what = if material.is_empty() {
        format!("«{part}»")
    } else {
        format!("«{part}» de {material}")
    };
    if unit == PIECES_UNIT {
        return format!("{what}: declara {declared} piezas y el modelo tiene {measured}");
    }
    format!(
        "{what}: declara {declared:.6} m³ y el modelo mide {measured:.6} m³ (tolerancia: {} % o {VOLUME_TOLERANCE_M3} m³)",
        VOLUME_TOLERANCE_REL * 100.0
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn object(name: &str, part: Option<&str>, material: &str, volume: f64) -> MeshObject {
        MeshObject {
            name: name.into(),
            part: part.map(str::to_string),
            material: Some(material.into()),
            pieces: None,
            volume_m3: volume,
            open_edges: 0,
            triangles: 12,
            bounds: None,
        }
    }

    fn valve() -> Vec<MeshObject> {
        vec![
            object("cuerpo", Some("cuerpo"), "hierro_ductil", 0.0062),
            object("brida_entrada", Some("bridas"), "hierro_ductil", 0.0008),
            object("brida_salida", Some("bridas"), "hierro_ductil", 0.0008),
            object("agua", Some("agua"), "agua", 0.002),
        ]
    }

    fn file(rows: serde_json::Value) -> Vec<u8> {
        serde_json::to_vec(&serde_json::json!({
            "schema": "redes.despiece/1",
            "pieza": "valvula",
            "unidades": "m",
            "componentes": rows,
            "no_se_cuenta": [{"componente": "agua", "motivo": "no es material"}],
        }))
        .unwrap()
    }

    fn row(name: &str, quantity: serde_json::Value, unit: &str) -> serde_json::Value {
        serde_json::json!({
            "componente": name, "descripcion": name, "cantidad": quantity, "unidad": unit,
            "material": "hierro_ductil", "dn_mm": null, "clase": null,
            "fuente": "diseño", "motivo": null,
        })
    }

    fn valid_rows() -> serde_json::Value {
        serde_json::json!([
            row("cuerpo", 0.0062.into(), "m3"),
            row("bridas", 2.into(), "u")
        ])
    }

    fn codes(r: Result<Vec<Component>, Vec<Problem>>) -> Vec<&'static str> {
        r.expect_err("problems").iter().map(Problem::code).collect()
    }

    #[test]
    fn a_breakdown_that_matches_its_objects_gives_its_rows() {
        let rows = check_user_breakdown(&file(valid_rows()), &valve(), 1.0).expect("valid");
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[1].quantity, Some(2.0));
    }

    /// F15-11c: a volume row may declare its material's density with its source, and the row is
    /// weighed with it; a density without source, in another unit or on a row of pieces is refused.
    #[test]
    fn a_volume_row_may_declare_its_density_with_its_source() {
        let density = |valor: f64, unidad: &str, fuente: &str| serde_json::json!({"valor": valor, "unidad": unidad, "fuente": fuente});
        let mut body = row("cuerpo", 0.0062.into(), "m3");
        body["densidad"] = density(7100.0, "kg/m3", "ficha del fabricante, p. 4");
        let rows = serde_json::json!([body, row("bridas", 2.into(), "u")]);
        let got = check_user_breakdown(&file(rows), &valve(), 1.0).expect("valid");
        let w = got[0].weight().unwrap().unwrap();
        assert!((w.tonnes - 0.0062 * 7.1).abs() < 1e-12, "{w:?}");
        assert_eq!(w.density_source, "ficha del fabricante, p. 4");
        assert_eq!(
            got[1].weight(),
            None,
            "a row of pieces has no volume to weigh"
        );

        for (bad, why) in [
            (density(7100.0, "kg/m3", " "), "sin densidad declarada"),
            (density(7.1, "lb/ft3", "ficha"), "Redes no lee"),
            (density(0.0, "t/m3", "ficha"), "Redes no lee"),
        ] {
            let mut body = row("cuerpo", 0.0062.into(), "m3");
            body["densidad"] = bad;
            let rows = serde_json::json!([body, row("bridas", 2.into(), "u")]);
            let problems = check_user_breakdown(&file(rows), &valve(), 1.0).unwrap_err();
            assert_eq!(problems.len(), 1, "{problems:?}");
            assert!(problems[0].text().contains(why), "{problems:?}");
        }
        let mut flanges = row("bridas", 2.into(), "u");
        flanges["densidad"] = density(7.1, "t/m3", "ficha");
        let rows = serde_json::json!([row("cuerpo", 0.0062.into(), "m3"), flanges]);
        let problems = check_user_breakdown(&file(rows), &valve(), 1.0).unwrap_err();
        assert_eq!(problems.len(), 1, "{problems:?}");
        assert!(problems[0].text().contains("solo se pesa un volumen"));
    }

    #[test]
    fn an_object_no_component_declares_is_undeclared() {
        let mut objects = valve();
        objects.push(object("volante", Some("volante"), "acero", 0.001));
        objects.push(object("suelto", None, "acero", 0.001));
        let got = codes(check_user_breakdown(&file(valid_rows()), &objects, 1.0));
        assert_eq!(got, ["W_DESPIECE_NO_DECLARADO"; 2]);
    }

    #[test]
    fn a_component_with_no_object_is_reported() {
        let rows = serde_json::json!([
            row("cuerpo", 0.0062.into(), "m3"),
            row("bridas", 2.into(), "u"),
            row("vastago", 0.0001.into(), "m3"),
        ]);
        let got = codes(check_user_breakdown(&file(rows), &valve(), 1.0));
        assert!(got.contains(&"W_DESPIECE_SIN_OBJETO"), "{got:?}");
    }

    #[test]
    fn a_missing_row_needs_no_object_but_a_reason() {
        let mut pernos = row("pernos", serde_json::Value::Null, "u");
        pernos["motivo"] = "el catálogo no los publica".into();
        let rows = serde_json::json!([
            row("cuerpo", 0.0062.into(), "m3"),
            row("bridas", 2.into(), "u"),
            pernos.clone()
        ]);
        assert!(check_user_breakdown(&file(rows), &valve(), 1.0).is_ok());
        pernos["motivo"] = serde_json::Value::Null;
        let rows = serde_json::json!([
            row("cuerpo", 0.0062.into(), "m3"),
            row("bridas", 2.into(), "u"),
            pernos
        ]);
        assert_eq!(
            codes(check_user_breakdown(&file(rows), &valve(), 1.0)),
            ["W_DESPIECE_INVALIDO"]
        );
    }

    #[test]
    fn a_volume_is_checked_within_the_stated_tolerance() {
        let tolerance = (0.0062 * VOLUME_TOLERANCE_REL).max(VOLUME_TOLERANCE_M3);
        for (declared, ok) in [
            (0.0062 + tolerance * 0.9, true),
            (0.0062 + tolerance * 1.1, false),
        ] {
            let rows = serde_json::json!([
                row("cuerpo", declared.into(), "m3"),
                row("bridas", 2.into(), "u")
            ]);
            assert_eq!(
                check_user_breakdown(&file(rows), &valve(), 1.0).is_ok(),
                ok,
                "{declared}"
            );
        }
        assert!(quantity_matches("m3", 10.04, 10.0));
        assert!(!quantity_matches("m3", 10.06, 10.0));
        assert!(!quantity_matches("u", 3.0, 2.0));
    }

    #[test]
    fn pieces_count_objects_or_their_declared_pieces() {
        let rows = serde_json::json!([
            row("cuerpo", 0.0062.into(), "m3"),
            row("bridas", 3.into(), "u")
        ]);
        assert_eq!(
            codes(check_user_breakdown(&file(rows.clone()), &valve(), 1.0)),
            ["W_DESPIECE_CANTIDAD"]
        );
        let mut objects = valve();
        objects[2].pieces = Some(2.0);
        assert!(check_user_breakdown(&file(rows), &objects, 1.0).is_ok());
    }

    /// Council of 01/12 on F20-15, Q2: an object without `redes_piezas` is one piece in a row
    /// counted in `u`, and its volume (not a piece) in a row counted in `m3`.
    #[test]
    fn an_object_without_declared_pieces_is_one_piece_only_in_a_pieces_row() {
        let objects = valve();
        assert!(objects.iter().all(|o| o.pieces.is_none()));
        assert_eq!(objects[1].counted_pieces(), 1.0);
        assert!(check_user_breakdown(&file(valid_rows()), &objects, 1.0).is_ok());
        let body_in_pieces =
            serde_json::json!([row("cuerpo", 1.into(), "u"), row("bridas", 2.into(), "u")]);
        assert!(check_user_breakdown(&file(body_in_pieces), &objects, 1.0).is_ok());
        let body_as_a_piece_in_m3 =
            serde_json::json!([row("cuerpo", 1.into(), "m3"), row("bridas", 2.into(), "u")]);
        assert_eq!(
            codes(check_user_breakdown(
                &file(body_as_a_piece_in_m3),
                &objects,
                1.0
            )),
            ["W_DESPIECE_CANTIDAD"]
        );
        let mut half = valve();
        half[1].pieces = Some(0.5);
        half[2].pieces = Some(1.5);
        assert_eq!(
            codes(check_user_breakdown(&file(valid_rows()), &half, 1.0)),
            ["W_DESPIECE_CANTIDAD"; 2]
        );
    }

    /// Council of 01/12 on F20-15, Q1: the floor is 1 cm³, so a small part declared wrong by
    /// more than that is caught even where 0.5 % of it is less.
    #[test]
    fn a_small_part_declared_wrong_is_caught_by_the_floor() {
        let mut objects = valve();
        objects.push(object(
            "vastago",
            Some("vastago"),
            "hierro_ductil",
            0.000077,
        ));
        let with_stem = |declared: f64| {
            let rows = serde_json::json!([
                row("cuerpo", 0.0062.into(), "m3"),
                row("bridas", 2.into(), "u"),
                row("vastago", declared.into(), "m3")
            ]);
            check_user_breakdown(&file(rows), &objects, 1.0)
        };
        assert!(with_stem(0.000077).is_ok());
        assert!(with_stem(0.0000775).is_ok(), "within 1 cm³");
        assert_eq!(codes(with_stem(0.0001)), ["W_DESPIECE_CANTIDAD"]);
        assert!(quantity_matches("m3", 0.0000079, 0.000007));
        assert!(!quantity_matches("m3", 0.0000081, 0.000007));
    }

    #[test]
    fn an_open_mesh_has_no_volume_to_count() {
        let mut objects = valve();
        objects[0].open_edges = 4;
        assert_eq!(
            codes(check_user_breakdown(&file(valid_rows()), &objects, 1.0)),
            ["W_DESPIECE_CANTIDAD"]
        );
    }

    #[test]
    fn a_row_without_source_or_material_another_unit_or_a_scale_is_invalid() {
        let mut no_source = row("cuerpo", 0.0062.into(), "m3");
        no_source["fuente"] = serde_json::Value::Null;
        let rows = serde_json::json!([no_source, row("bridas", 2.into(), "u")]);
        assert_eq!(
            codes(check_user_breakdown(&file(rows), &valve(), 1.0)),
            ["W_DESPIECE_INVALIDO"]
        );
        let mut no_material = row("bridas", 2.into(), "u");
        no_material["material"] = serde_json::Value::Null;
        let rows = serde_json::json!([row("cuerpo", 0.0062.into(), "m3"), no_material]);
        assert!(
            codes(check_user_breakdown(&file(rows), &valve(), 1.0))
                .contains(&"W_DESPIECE_INVALIDO")
        );
        let rows = serde_json::json!([
            row("cuerpo", 0.0062.into(), "kg"),
            row("bridas", 2.into(), "u")
        ]);
        assert!(
            codes(check_user_breakdown(&file(rows), &valve(), 1.0))
                .contains(&"W_DESPIECE_INVALIDO")
        );
        assert_eq!(
            codes(check_user_breakdown(&file(valid_rows()), &valve(), 2.0)),
            ["W_DESPIECE_INVALIDO"]
        );
    }

    #[test]
    fn the_file_must_state_metres_its_schema_and_no_stray_field() {
        let mut doc: serde_json::Value = serde_json::from_slice(&file(valid_rows())).unwrap();
        doc["unidades"] = "mm".into();
        let bytes = serde_json::to_vec(&doc).unwrap();
        assert_eq!(
            codes(check_user_breakdown(&bytes, &valve(), 1.0)),
            ["W_DESPIECE_INVALIDO"]
        );
        doc["unidades"] = "m".into();
        doc["schema"] = "redes.despiece/2".into();
        let bytes = serde_json::to_vec(&doc).unwrap();
        assert_eq!(
            codes(check_user_breakdown(&bytes, &valve(), 1.0)),
            ["W_DESPIECE_INVALIDO"]
        );
        doc["schema"] = "redes.despiece/1".into();
        doc["receta"] = "x".into();
        let bytes = serde_json::to_vec(&doc).unwrap();
        assert_eq!(
            codes(check_user_breakdown(&bytes, &valve(), 1.0)),
            ["W_DESPIECE_INVALIDO"]
        );
    }

    /// The fixture of `crates/redes-cli/tests/fixtures/pieza_propia/`, modelled as the skill teaches, holds.
    #[test]
    fn the_example_valve_modelled_with_the_skill_holds_against_its_glb() {
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../crates/redes-cli/tests/fixtures/pieza_propia");
        let glb = std::fs::read(dir.join("valvula_compuerta_ejemplo.glb")).unwrap();
        let breakdown = std::fs::read(dir.join("valvula_compuerta_ejemplo.despiece.json")).unwrap();
        let objects = crate::biblioteca::mesh_objects(&glb).unwrap();
        let names: Vec<&str> = objects.iter().map(|o| o.name.as_str()).collect();
        assert_eq!(
            names,
            [
                "agua",
                "brida_entrada",
                "brida_salida",
                "cuerpo",
                "vastago",
                "volante"
            ]
        );
        assert!(objects.iter().all(MeshObject::closed), "{objects:?}");
        let body = &objects[3];
        assert_eq!(body.part.as_deref(), Some("cuerpo"));
        assert_eq!(body.material.as_deref(), Some("hierro_ductil"));
        assert!(
            (body.volume_m3 - 0.2 * 0.14 * 0.22).abs() < 1e-6,
            "{}",
            body.volume_m3
        );
        let rows = check_user_breakdown(&breakdown, &objects, 1.0).expect("valid");
        assert_eq!(rows.len(), 5);
    }

    #[test]
    fn a_part_cannot_be_both_counted_and_not_counted() {
        let rows = serde_json::json!([
            row("cuerpo", 0.0062.into(), "m3"),
            row("bridas", 2.into(), "u"),
            row("agua", 0.002.into(), "m3")
        ]);
        assert!(
            codes(check_user_breakdown(&file(rows), &valve(), 1.0))
                .contains(&"W_DESPIECE_INVALIDO")
        );
    }
}
