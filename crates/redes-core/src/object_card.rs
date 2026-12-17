//! The card of one object (Paridad CLI–app, D-0): what the inspector shows of a node or a link,
//! row by row, for `redes objeto ver`. Each row carries the inspector's key and the text it
//! writes (`—` where the delivery brought nothing) and, behind that text, the figure the model
//! holds with its unit and source. The rows come from the same functions the inspector reads
//! (`object_sheet`, `cantidades`, `inspector_values`, `crs`); nothing is computed here that the
//! inspector does not show, and a missing value stays `None`, never filled (D4).

use std::collections::BTreeMap;

use crate::biblioteca::{Biblioteca, Entrada};
use crate::cantidades::{node_weight, node_weight_text};
use crate::crs::latitude_longitude;
use crate::families::{Value, family};
use crate::inspector_values::flume_function;
use crate::model::{Dato, ElementId, EstadoObjeto, Link, Node, Project, SIN_DATO};
use crate::object_sheet::{
    SheetRow, delivery_source, elevation, height_reference_row, imported_data, length_note,
    link_attributes, link_field, link_fields, link_lengths, node_attributes, node_field,
    node_measures,
};
use crate::view::NetworkLayer;

/// Prefix of the keys of the node's measures, as the inspector keys them.
const MEASURE_KEY: &str = "inspector-medida";
/// Prefix of the keys of the link's length rows.
const LENGTH_KEY: &str = "longitud";
/// Prefix of the keys of the link's own fields and of its height reference.
const LINK_FIELD_KEY: &str = "tramo";
/// Prefix of the keys of the imported data.
const IMPORTED_DATUM_KEY: &str = "dato";
/// Prefix of the keys of the attributes.
const ATTRIBUTE_KEY: &str = "attr";
/// The row «Atributos (N de M declarados)».
const ATTRIBUTES_SUMMARY_KEY: &str = "inspector-atributos";

/// Whether the card is of a node or of a link.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CardKind {
    Node,
    Link,
}

impl CardKind {
    /// Its name in the CLI's envelope.
    pub fn key(self) -> &'static str {
        match self {
            CardKind::Node => "nodo",
            CardKind::Link => "tramo",
        }
    }
}

/// What a row holds behind its text: a figure, or a text when it is not a quantity.
#[derive(Clone, Debug, PartialEq)]
pub enum CardValue {
    Number(f64),
    Text(String),
}

/// One row of the card, as the inspector shows it.
#[derive(Clone, Debug, PartialEq)]
pub struct CardRow {
    /// The inspector's key of the element that shows this value.
    pub key: String,
    pub label: String,
    /// What the inspector writes: `—` when there is no value.
    pub text: String,
    /// `None` when the delivery did not bring it.
    pub value: Option<CardValue>,
    /// The figure's unit; `None` when there is no figure or it has no unit.
    pub unit: Option<String>,
    /// Where the value comes from, or why there is none.
    pub source: Option<String>,
}

/// A section of the card, in the inspector's order.
#[derive(Clone, Debug, PartialEq)]
pub struct CardSection {
    pub key: &'static str,
    pub title: String,
    pub rows: Vec<CardRow>,
}

/// The card of a node or a link.
#[derive(Clone, Debug, PartialEq)]
pub struct ObjectCard {
    pub code: String,
    pub kind: CardKind,
    pub family: String,
    pub subtype: String,
    pub state: EstadoObjeto,
    pub network: NetworkLayer,
    /// The codes of a link's ends; `None` for a node, or for an end that is not in the project.
    pub from: Option<String>,
    pub to: Option<String>,
    pub sections: Vec<CardSection>,
}

impl ObjectCard {
    /// The row keyed `key` in any section.
    pub fn row(&self, key: &str) -> Option<&CardRow> {
        self.sections
            .iter()
            .flat_map(|s| &s.rows)
            .find(|r| r.key == key)
    }
}

/// The card of the live object `code` (found without regard to case, like the search), or `None`
/// when the project has no such node or link. `bib` is the project's library, for the box of the
/// piece a node is drawn with.
pub fn object_card(p: &Project, bib: Option<&Biblioteca>, code: &str) -> Option<ObjectCard> {
    if let Some(n) = p.node_by_code(code) {
        return Some(node_card(p, bib, n));
    }
    p.link_by_code(code).map(|l| link_card(p, l))
}

fn node_card(p: &Project, bib: Option<&Biblioteca>, n: &Node) -> ObjectCard {
    let piece = n
        .modelo
        .as_deref()
        .and_then(|id| bib?.piezas.iter().find(|x| x.id == id));
    let mut sections = vec![section(
        "geometria",
        "Geometría",
        node_geometry(p, n, piece),
    )];
    if let Some(function) = flume_function(n) {
        let declared = Some(function).filter(|f| f != SIN_DATO);
        let row = text_row("aforador-funcion", "función", declared);
        sections.push(section("funcion", "Función del aforador", vec![row]));
    }
    if !n.datos.is_empty() {
        sections.push(imported_section(&n.datos));
        sections.extend(weight_row(n).map(|r| section("peso", "Peso", vec![r])));
    }
    let attributes = node_attributes(p, n);
    sections.extend(attribute_section(&attributes, |key| {
        attribute_figure(&n.family, &n.attrs, node_field(n, key), key)
    }));
    sections.extend(missing_section(&n.sin_dato));
    ObjectCard {
        code: n.code.clone(),
        kind: CardKind::Node,
        family: n.family.clone(),
        subtype: n.ty.clone(),
        state: n.estado,
        network: NetworkLayer::of(&n.family),
        from: None,
        to: None,
        sections,
    }
}

fn link_card(p: &Project, l: &Link) -> ObjectCard {
    let mut sections = vec![section("geometria", "Geometría", link_geometry(p, l))];
    if !l.datos.is_empty() {
        sections.push(imported_section(&l.datos));
    }
    let attributes = link_attributes(p, l);
    sections.extend(attribute_section(&attributes, |key| {
        attribute_figure(&l.family, &l.attrs, link_field(l, key), key)
    }));
    sections.extend(missing_section(&l.sin_dato));
    ObjectCard {
        code: l.code.clone(),
        kind: CardKind::Link,
        family: l.family.clone(),
        subtype: l.ty.clone(),
        state: l.estado,
        network: NetworkLayer::of(&l.family),
        from: end_code(p, l.from),
        to: end_code(p, l.to),
        sections,
    }
}

fn section(key: &'static str, title: &str, rows: Vec<CardRow>) -> CardSection {
    CardSection {
        key,
        title: title.to_string(),
        rows,
    }
}

/// The node's «Geometría»: east and north, latitude and longitude when the CRS gives them, the
/// elevations, the measures with their source and the inner diameter.
fn node_geometry(p: &Project, n: &Node, piece: Option<&Entrada>) -> Vec<CardRow> {
    let delivery = delivery_source(p);
    let mut rows = vec![
        figure_row(
            "inspector-este",
            "Este (E)",
            Some(n.pos.x),
            3,
            "m",
            &delivery,
        ),
        figure_row(
            "inspector-norte",
            "Norte (N)",
            Some(n.pos.y),
            3,
            "m",
            &delivery,
        ),
    ];
    rows.extend(latitude_longitude_rows(p, n));
    rows.extend([
        elevation_row(
            "inspector-cota-terreno",
            "Cota terreno",
            n.cota_terreno(),
            &delivery,
        ),
        elevation_row("inspector-cota-tapa", "Cota tapa", n.cota_tapa(), &delivery),
        elevation_row(
            "inspector-cota-solera",
            "Cota solera",
            n.cota_solera(),
            &delivery,
        ),
    ]);
    rows.extend(node_measures(n, piece).iter().map(|r| {
        sheet_row(MEASURE_KEY, r, |key| match (key, piece) {
            ("altura", _) => n.altura_dato().map(|h| figure(h, 2, "m")),
            ("caja_pieza", Some(piece)) => {
                let [l, w, h] = piece.dimensiones_m;
                let size = format!("{l:.2} × {w:.2} × {h:.2}");
                Some((CardValue::Text(size), Some("m".to_string())))
            }
            _ => None,
        })
    }));
    rows.push(figure_row(
        "inspector-diametro-interior",
        "Diámetro interior",
        n.inner_diameter_m(),
        2,
        "m",
        &delivery,
    ));
    rows
}

/// Latitude and longitude on the project's own datum, named in the label (F21-10); nothing when
/// its CRS cannot be read, never a guess (D25).
fn latitude_longitude_rows(p: &Project, n: &Node) -> Vec<CardRow> {
    let Some((lat, lon, datum)) = latitude_longitude(&p.crs, n.pos.x, n.pos.y) else {
        return Vec::new();
    };
    let source = format!("Este y Norte en {} llevados a {datum}", p.crs);
    vec![
        figure_row(
            "inspector-latitud",
            &format!("Latitud ({datum})"),
            Some(lat),
            7,
            "°",
            &source,
        ),
        figure_row(
            "inspector-longitud",
            &format!("Longitud ({datum})"),
            Some(lon),
            7,
            "°",
            &source,
        ),
    ]
}

/// The link's «Geometría»: its ends, DN and path heights, its lengths with their source, what
/// they are, the reference of its heights, its own fields and why it is drawn as a line.
fn link_geometry(p: &Project, l: &Link) -> Vec<CardRow> {
    let delivery = delivery_source(p);
    let cotas = l.cotas_trazado();
    let dn = l.dn();
    let mut rows = vec![
        text_row("inspector-desde", "Desde", end_code(p, l.from)),
        text_row("inspector-hasta", "Hasta", end_code(p, l.to)),
        CardRow {
            key: "inspector-dn".into(),
            label: "Diámetro nominal".into(),
            text: dn.map_or_else(|| SIN_DATO.to_string(), |d| format!("DN {d}")),
            value: dn.map(|d| CardValue::Number(f64::from(d))),
            unit: dn.map(|_| "mm".to_string()),
            source: dn.map(|_| delivery.clone()),
        },
        elevation_row(
            "inspector-cota-inicial",
            "Cota inicial",
            cotas.map(|c| c.0),
            &delivery,
        ),
        elevation_row(
            "inspector-cota-final",
            "Cota final",
            cotas.map(|c| c.1),
            &delivery,
        ),
    ];
    rows.extend(
        link_lengths(p, l)
            .iter()
            .map(|r| sheet_row(LENGTH_KEY, r, |key| length_figure(l, key))),
    );
    rows.push(text_row(
        "inspector-longitud-nota",
        "longitudes",
        Some(length_note()),
    ));
    rows.push(sheet_row(LINK_FIELD_KEY, &height_reference_row(l), |_| {
        None
    }));
    rows.extend(link_fields(p, l).iter().map(|r| {
        sheet_row(LINK_FIELD_KEY, r, |key| match key {
            "vertices" => Some((CardValue::Number(l.path.len() as f64), None)),
            "cota_solera_inicio" => l.cota_solera_inicio.map(|z| figure(z, 3, "m")),
            "cota_solera_fin" => l.cota_solera_fin.map(|z| figure(z, 3, "m")),
            _ => None,
        })
    }));
    rows.extend(
        l.line_reason()
            .map(|why| text_row("inspector-dibujo", "dibujo", Some(why.to_string()))),
    );
    rows
}

/// The figure behind a length row, by the key `link_lengths` gives it.
fn length_figure(l: &Link, key: &str) -> Option<(CardValue, Option<String>)> {
    match key {
        "longitud_planta" => Some(figure(l.length_2d(), 2, "m")),
        "longitud_3d" => l.length_3d_from_data().ok().map(|v| figure(v, 2, "m")),
        _ => {
            if let Some(attribute) = key.strip_prefix("attrs.") {
                return l
                    .num(attribute)
                    .map(|v| (CardValue::Number(v), Some("m".to_string())));
            }
            let d = l.datos.get(key.strip_prefix("datos.")?)?;
            Some(datum_figure(d))
        }
    }
}

/// «Datos importados (no calculados)», each with its own value, unit and source.
fn imported_section(datos: &BTreeMap<String, Dato>) -> CardSection {
    let rows = imported_data(datos)
        .iter()
        .map(|r| {
            sheet_row(IMPORTED_DATUM_KEY, r, |key| {
                datos.get(key).map(datum_figure)
            })
        })
        .collect();
    section("datos_importados", "Datos importados (no calculados)", rows)
}

/// The node's weight as the inspector writes it (D26): tonnes with the declared density's source,
/// or `—` and why. `None` when it has no volume to weigh.
fn weight_row(n: &Node) -> Option<CardRow> {
    let text = node_weight_text(n)?;
    let weight = node_weight(n)?.ok();
    Some(CardRow {
        key: "inspector-peso".into(),
        label: "peso".into(),
        text,
        value: weight.as_ref().map(|w| figure(w.tonnes, 2, "t").0),
        unit: weight.as_ref().map(|_| "t".to_string()),
        source: weight.map(|w| w.density_source),
    })
}

/// «Atributos (N de M declarados)» over every attribute of the family, the declared ones first
/// with their source and the others `—` (F18-03); nothing for a family without attributes.
fn attribute_section(
    attributes: &[SheetRow],
    figure_of: impl Fn(&str) -> Option<(CardValue, Option<String>)>,
) -> Option<CardSection> {
    if attributes.is_empty() {
        return None;
    }
    let declared = attributes.iter().filter(|r| r.value.is_some()).count();
    let title = format!("Atributos ({declared} de {} declarados)", attributes.len());
    let mut rows = vec![text_row(
        ATTRIBUTES_SUMMARY_KEY,
        "atributos",
        Some(title.clone()),
    )];
    rows.extend(
        attributes
            .iter()
            .map(|r| sheet_row(ATTRIBUTE_KEY, r, &figure_of)),
    );
    Some(CardSection {
        key: "atributos",
        title,
        rows,
    })
}

/// What the origin did not bring for the object, as the inspector lists it under «Procedencia».
fn missing_section(missing: &[String]) -> Option<CardSection> {
    if missing.is_empty() {
        return None;
    }
    let list = missing.join(", ");
    let row = CardRow {
        key: "procedencia-sin-dato".into(),
        label: "sin dato en el origen".into(),
        text: format!("Sin dato en el origen: {list}"),
        value: Some(CardValue::Text(list)),
        unit: None,
        source: None,
    };
    Some(section("sin_dato", "Sin dato en el origen", vec![row]))
}

/// The figure behind an attribute: the model's own field for the heights and the DN, else the
/// declared value; a number carries the family's unit, a text or a yes/no none.
fn attribute_figure(
    family_key: &str,
    attrs: &BTreeMap<String, Value>,
    stored: Option<Option<f64>>,
    key: &str,
) -> Option<(CardValue, Option<String>)> {
    let unit = family(family_key)
        .and_then(|f| f.attr(key))
        .map(|a| a.unit.symbol())
        .filter(|u| !u.is_empty())
        .map(str::to_string);
    let number = match stored {
        Some(stored) => stored?,
        None => match attrs.get(key)? {
            Value::Num(x) => *x,
            Value::Int(i) => *i as f64,
            Value::Bool(_) | Value::Text(_) => return None,
        },
    };
    Some((CardValue::Number(number), unit))
}

/// A row of the inspector's sheet with the figure behind its text; a value without a figure is
/// a text, and a row without value has neither.
fn sheet_row(
    prefix: &str,
    r: &SheetRow,
    figure_of: impl Fn(&str) -> Option<(CardValue, Option<String>)>,
) -> CardRow {
    let (value, unit) = match &r.value {
        None => (None, None),
        Some(text) => match figure_of(&r.key) {
            Some((value, unit)) => (Some(value), unit),
            None => (Some(CardValue::Text(text.clone())), None),
        },
    };
    CardRow {
        key: format!("{prefix}-{}", r.key),
        label: r.label.clone(),
        text: r.value_text(),
        value,
        unit,
        source: r.source.clone(),
    }
}

/// A figure written to `decimals`, its value the number the text shows.
fn figure_row(
    key: &str,
    label: &str,
    x: Option<f64>,
    decimals: usize,
    unit: &str,
    source: &str,
) -> CardRow {
    let text = x.map(|v| format!("{v:.decimals$} {unit}"));
    CardRow {
        key: key.to_string(),
        label: label.to_string(),
        value: x.map(|v| figure(v, decimals, unit).0),
        unit: x.map(|_| unit.to_string()),
        source: x.map(|_| source.to_string()),
        text: text.unwrap_or_else(|| SIN_DATO.to_string()),
    }
}

/// An elevation as the inspector writes it everywhere, to the millimetre (D65), or `—`.
fn elevation_row(key: &str, label: &str, z: Option<f64>, source: &str) -> CardRow {
    let mut row = figure_row(key, label, z, 3, "m", source);
    row.text = z.map_or_else(|| SIN_DATO.to_string(), elevation);
    row
}

/// A row that is not a quantity: its text, or `—`.
fn text_row(key: &str, label: &str, text: Option<String>) -> CardRow {
    CardRow {
        key: key.to_string(),
        label: label.to_string(),
        text: text.clone().unwrap_or_else(|| SIN_DATO.to_string()),
        value: text.map(CardValue::Text),
        unit: None,
        source: None,
    }
}

/// The number a text written to `decimals` shows, with its unit.
fn figure(x: f64, decimals: usize, unit: &str) -> (CardValue, Option<String>) {
    let shown = format!("{x:.decimals$}").parse().unwrap_or(x);
    (CardValue::Number(shown), Some(unit.to_string()))
}

fn datum_figure(d: &Dato) -> (CardValue, Option<String>) {
    let unit = (!d.unidad.trim().is_empty()).then(|| d.unidad.clone());
    (CardValue::Number(d.valor), unit)
}

/// The code of a link's end node, or `None` when it is not in the project.
fn end_code(p: &Project, id: ElementId) -> Option<String> {
    p.node(id).map(|n| n.code.clone())
}

#[cfg(test)]
mod tests;
