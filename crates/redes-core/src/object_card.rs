//! The card of one object (Paridad CLI–app, D-0): what the inspector shows of a node or a link,
//! row by row, for `redes objeto ver`. Each row carries the inspector's key and the text it
//! writes (`—` where the delivery brought nothing) and, behind that text, the figure the model
//! holds with its unit and source. The rows come from the same functions the inspector reads
//! (`object_sheet`, `cantidades`, `inspector_values`, `crs`); nothing is computed here that the
//! inspector does not show, and a missing value stays `None`, never filled (D4).

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::bake::piece_library_line;
use crate::biblioteca::{Biblioteca, Entrada};
use crate::breakdown::{Component, object_breakdown};
use crate::cantidades::{node_weight, node_weight_text};
use crate::catalogue::{AssignedCatalogue, catalogue_of_link, catalogue_of_node};
use crate::crs::latitude_longitude;
use crate::families::{Value, family};
use crate::family_key::Family;
use crate::family_sheet::{SheetLine, topic_sheets_in};
use crate::geom::P2;
use crate::inspector_values::{
    HISTORY_ROWS, NO_HISTORY, flume_function, history_line, object_history, survey_density_text,
};
use crate::library_placement::pinned_element_of;
use crate::model::{Dato, ElementId, EstadoObjeto, Fuente, Link, Node, Project, SIN_DATO};
use crate::object_sheet::{
    SheetRow, delivery_source, elevation, height_reference_row, imported_data, length_note,
    link_attributes, link_field, link_fields, link_lengths, node_attributes, node_field,
    node_measures,
};
use crate::piece_labels::{
    PieceLine, adaptable_lines, breakdown_line, breakdown_weight_line, missing_breakdown_line,
    piece_lines,
};
use crate::storage::{DiskStorage, Storage};
use crate::terrain_quality::survey_density_at;
use crate::validar::{
    SUPPORT_DISCREPANCY_NOTE, SUPPORT_DISCREPANCY_SOURCE, drawing_notes, support_discrepancy,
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
    /// The library element a node asks for (D149); `None` for a link or a node without one.
    pub element: Option<CardElement>,
    pub sections: Vec<CardSection>,
}

/// What the card needs that the core does not read by itself.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CardContext {
    /// The folder of the family sheets, the one `redes ficha` reads; `None` when it was not found.
    pub sheets_dir: Option<PathBuf>,
    /// The longest side (m) of the «Densidad» layer in the terrain's look in force; `None` leaves
    /// the survey's density out, as the inspector does while the layer is off.
    pub density_max_edge_m: Option<f64>,
}

/// What the inspector says when a node asks for no library element.
pub const NO_ELEMENT: &str = "sin elemento de la biblioteca";

/// The library element a node asks for, as the inspector shows it (docs/28 §8.4).
#[derive(Clone, Debug, PartialEq)]
pub enum CardElement {
    /// Pinned in the project: its full reference, name and licence.
    Found {
        reference: String,
        name: String,
        licence: String,
        source: String,
    },
    /// Not in the project: the reference asked, drawn with the fallback piece.
    NotFound { asked: String, source: String },
}

impl CardElement {
    /// The element `n` asks for, or `None` when it asks for none.
    pub fn of(p: &Project, n: &Node) -> Option<CardElement> {
        let asked = n.elemento.as_ref()?;
        let source = asked.source.clone();
        Some(match pinned_element_of(p, n) {
            Some((reference, pinned)) => CardElement::Found {
                reference: reference.to_string(),
                name: pinned.name.clone(),
                licence: pinned.licence.clone(),
                source,
            },
            None => CardElement::NotFound {
                asked: asked.asked.clone(),
                source,
            },
        })
    }

    /// The inspector's key of its line.
    pub fn key(&self) -> &'static str {
        match self {
            CardElement::Found { .. } => "elemento-referencia",
            CardElement::NotFound { .. } => "elemento-no-encontrado",
        }
    }

    /// «reference · name · licence», or «elemento no encontrado: asked».
    pub fn line(&self) -> String {
        match self {
            CardElement::Found {
                reference,
                name,
                licence,
                ..
            } => format!("{reference} · {name} · {licence}"),
            CardElement::NotFound { asked, .. } => format!("elemento no encontrado: {asked}"),
        }
    }

    /// Where the plan took the element from, as the plan wrote it.
    pub fn source(&self) -> &str {
        match self {
            CardElement::Found { source, .. } | CardElement::NotFound { source, .. } => source,
        }
    }
}

/// Where the plan took the element from, or «—» when it does not say.
pub fn element_source_line(source: &str) -> String {
    let source = source.trim();
    if source.is_empty() {
        format!("fuente: {SIN_DATO}")
    } else {
        format!("fuente: {source}")
    }
}

/// A drawing note as the inspector writes it.
pub fn drawing_note_line(note: &str) -> String {
    format!("dibujo: {note}")
}

/// The catalogue an object is drawn with, as the inspector names it.
pub fn catalogue_title_line(c: &AssignedCatalogue) -> String {
    format!("catálogo: {}", c.title())
}

/// Why an object has no catalogue, as the inspector says it.
pub fn no_catalogue_line(why: &str) -> String {
    format!("sin catálogo: {why}")
}

/// Where a baked piece takes its measures, under its values.
pub fn piece_source_line(line: &str) -> String {
    format!("fuente: {line}")
}

/// A delivery the project was read from, under its file: app, format and date.
pub fn delivery_line(f: &Fuente) -> String {
    format!("{} · {} · {}", f.app, f.formato, f.importado_en)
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
/// when the project has no such node or link. `bib` is the project's library, for the piece an
/// object is drawn with and its breakdown.
pub fn object_card(
    p: &Project,
    bib: Option<&Biblioteca>,
    code: &str,
    ctx: &CardContext,
) -> Option<ObjectCard> {
    object_card_in(&DiskStorage, p, bib, code, ctx)
}

/// [`object_card`] reading the family sheets from `storage` (F15-08b, D61).
pub fn object_card_in(
    storage: &dyn Storage,
    p: &Project,
    bib: Option<&Biblioteca>,
    code: &str,
    ctx: &CardContext,
) -> Option<ObjectCard> {
    let read = CardReader { storage, ctx };
    if let Some(n) = p.node_by_code(code) {
        return Some(node_card(p, bib, n, &read));
    }
    p.link_by_code(code).map(|l| link_card(p, bib, l, &read))
}

/// What the card reads besides the project: the context and where the sheets are read from.
struct CardReader<'a> {
    storage: &'a dyn Storage,
    ctx: &'a CardContext,
}

/// The sections of a node in the inspector's order; the validation finding and the observations
/// have their own commands (`validar`, `objeto observaciones`).
fn node_card(p: &Project, bib: Option<&Biblioteca>, n: &Node, read: &CardReader) -> ObjectCard {
    let ctx = read.ctx;
    let piece = piece_of(bib, n.modelo.as_deref());
    let mut sections = vec![section(
        "geometria",
        "Geometría",
        node_geometry(p, n, piece, ctx),
    )];
    sections.extend(drawing_section(p, n));
    sections.push(sheets_section(read, &n.family, &n.ty, n.attrs.keys()));
    if let Some(function) = flume_function(n) {
        let declared = Some(function).filter(|f| f != SIN_DATO);
        let row = text_row("aforador-funcion", "función", declared);
        sections.push(section("funcion", "Función del aforador", vec![row]));
    }
    let element = CardElement::of(p, n);
    sections.push(element_section(element.as_ref()));
    sections.extend(breakdown_section(p, bib, &n.code));
    sections.extend(library_section(piece));
    // The only nodes a catalogue row describes: pipe fittings (D22).
    if Family::Fitting.is(&n.family) {
        sections.extend(catalogue_section(p, catalogue_of_node(p, n)));
    }
    sections.extend(baked_piece_section(piece));
    if !n.datos.is_empty() {
        sections.push(imported_section(&n.datos));
        sections.extend(weight_row(n).map(|r| section("peso", "Peso", vec![r])));
    }
    let attributes = node_attributes(p, n);
    sections.extend(attribute_section(&attributes, |key| {
        attribute_figure(&n.family, &n.attrs, node_field(n, key), key)
    }));
    sections.push(provenance_section(p, &n.sin_dato));
    sections.push(history_section(p, &n.code));
    ObjectCard {
        code: n.code.clone(),
        kind: CardKind::Node,
        family: n.family.clone(),
        subtype: n.ty.clone(),
        state: n.estado,
        network: NetworkLayer::of(&n.family),
        from: None,
        to: None,
        element,
        sections,
    }
}

fn link_card(p: &Project, bib: Option<&Biblioteca>, l: &Link, read: &CardReader) -> ObjectCard {
    let mut sections = vec![
        section("geometria", "Geometría", link_geometry(p, l)),
        sheets_section(read, &l.family, &l.ty, l.attrs.keys()),
    ];
    sections.extend(breakdown_section(p, bib, &l.code));
    sections.extend(catalogue_section(p, catalogue_of_link(p, l)));
    sections.extend(baked_piece_section(piece_of(bib, l.modelo.as_deref())));
    if !l.datos.is_empty() {
        sections.push(imported_section(&l.datos));
    }
    let attributes = link_attributes(p, l);
    sections.extend(attribute_section(&attributes, |key| {
        attribute_figure(&l.family, &l.attrs, link_field(l, key), key)
    }));
    sections.push(provenance_section(p, &l.sin_dato));
    sections.push(history_section(p, &l.code));
    ObjectCard {
        code: l.code.clone(),
        kind: CardKind::Link,
        family: l.family.clone(),
        subtype: l.ty.clone(),
        state: l.estado,
        network: NetworkLayer::of(&l.family),
        from: end_code(p, l.from),
        to: end_code(p, l.to),
        element: None,
        sections,
    }
}

fn piece_of<'a>(bib: Option<&'a Biblioteca>, modelo: Option<&str>) -> Option<&'a Entrada> {
    let id = modelo?;
    bib?.piezas.iter().find(|x| x.id == id)
}

/// How the node is drawn (D149): where its pinned element sits and the discrepancy of its
/// support, with its figure in m, reported and never corrected; or what its fallback piece draws
/// that is not its own data.
fn drawing_section(p: &Project, n: &Node) -> Option<CardSection> {
    let rules = p.reglas_validacion.clone().unwrap_or_default();
    let notes = drawing_notes(p, n, &rules);
    if notes.is_empty() {
        return None;
    }
    let discrepancy = support_discrepancy(p, n, &rules);
    let rows = notes
        .into_iter()
        .enumerate()
        .map(|(i, note)| {
            let mut row = text_row(
                &format!("dibujo-nota-{i}"),
                "dibujo",
                Some(drawing_note_line(&note)),
            );
            if let Some(offset) = discrepancy.filter(|_| note.starts_with(SUPPORT_DISCREPANCY_NOTE))
            {
                let (value, unit) = figure(offset, 3, "m");
                row.value = Some(value);
                row.unit = unit;
                row.source = Some(SUPPORT_DISCREPANCY_SOURCE.to_string());
            }
            row
        })
        .collect();
    Some(section("dibujo", "Notas de dibujo", rows))
}

/// The family sheet of the object and the topic sheets its declared attributes open (D20,
/// F20-09c), each with its path behind the text «file · status», as `redes ficha` finds them.
fn sheets_section<'a>(
    read: &CardReader,
    family: &str,
    subtype: &str,
    declared: impl Iterator<Item = &'a String>,
) -> CardSection {
    let dir = read.ctx.sheets_dir.as_deref();
    let line = SheetLine::of_in(read.storage, dir, family, subtype);
    let value = match &line {
        SheetLine::Found(sheet) => sheet.path.display().to_string(),
        SheetLine::Missing(why) => why.clone(),
    };
    let mut rows = vec![CardRow {
        key: "ficha-archivo".into(),
        label: "ficha".into(),
        text: line.text(),
        value: Some(CardValue::Text(value)),
        unit: None,
        source: None,
    }];
    let declared: Vec<&str> = declared.map(String::as_str).collect();
    rows.extend(
        topic_sheets_in(read.storage, dir, family, &declared)
            .into_iter()
            .map(|sheet| {
                let path = sheet.path.display().to_string();
                CardRow {
                    key: format!("ficha-tema-{}", sheet.file),
                    label: "ficha de tema".into(),
                    text: SheetLine::Found(sheet).text(),
                    value: Some(CardValue::Text(path)),
                    unit: None,
                    source: None,
                }
            }),
    );
    section("fichas", "Fichas", rows)
}

/// The library element the node asks for: its reference, name and licence, or that it was not
/// found, and where the plan took it from; or that it asks for none.
fn element_section(element: Option<&CardElement>) -> CardSection {
    let Some(element) = element else {
        let row = text_row("elemento-ninguno", "elemento", Some(NO_ELEMENT.to_string()));
        return section("elemento", "Elemento", vec![row]);
    };
    let asked = match element {
        CardElement::Found { reference, .. } => reference,
        CardElement::NotFound { asked, .. } => asked,
    };
    let mut line = text_row(element.key(), "elemento", Some(element.line()));
    line.value = Some(CardValue::Text(asked.clone()));
    let source = Some(element.source().trim())
        .filter(|s| !s.is_empty())
        .map(str::to_string);
    let mut source_row = text_row("elemento-fuente", "fuente", source);
    source_row.text = element_source_line(element.source());
    section("elemento", "Elemento", vec![line, source_row])
}

/// The breakdown of the object's piece (D24): each component with its quantity, unit and source
/// or `—` and why, and the weight of a volume as `cantidades --grupo despiece` gives it; a piece
/// without breakdown says why. Nothing for an object drawn without a library piece.
fn breakdown_section(p: &Project, bib: Option<&Biblioteca>, code: &str) -> Option<CardSection> {
    let rows = match object_breakdown(p, bib, code)? {
        Ok(rows) => rows.iter().flat_map(breakdown_rows).collect(),
        Err(reason) => {
            let line = missing_breakdown_line(p, code, &reason)?;
            let mut row = text_row("despiece-sin", "despiece", Some(line));
            row.value = Some(CardValue::Text(reason));
            vec![row]
        }
    };
    Some(section("despiece", "Despiece", rows))
}

/// Decimals of a component's quantity and weight: those of `cantidades --grupo despiece`.
const BREAKDOWN_DECIMALS: usize = 6;

fn breakdown_rows(c: &Component) -> Vec<CardRow> {
    let quantity = c.quantity.map(|q| figure(q, BREAKDOWN_DECIMALS, &c.unit));
    let mut rows = vec![CardRow {
        key: format!("despiece-{}", c.name),
        label: c.description.clone(),
        text: breakdown_line(c),
        source: match quantity {
            Some(_) => c.source.clone(),
            None => c.reason.clone(),
        },
        unit: quantity.as_ref().and_then(|q| q.1.clone()),
        value: quantity.map(|q| q.0),
    }];
    if let (Some(line), Some(weight)) = (breakdown_weight_line(c), c.weight()) {
        let (value, unit, source) = match weight {
            Ok(w) => {
                let (value, unit) = figure(w.tonnes, BREAKDOWN_DECIMALS, "t");
                (Some(value), unit, Some(w.density_source))
            }
            Err(why) => (None, None, Some(why.to_string())),
        };
        rows.push(CardRow {
            key: format!("despiece-peso-{}", c.name),
            label: "peso".into(),
            text: line.text,
            value,
            unit,
            source,
        });
    }
    rows
}

/// Where the piece a node is drawn with comes from (F20-13): the shared library or the project's
/// own and the start of its key, the piece's id behind it.
fn library_section(piece: Option<&Entrada>) -> Option<CardSection> {
    let piece = piece?;
    let line = piece_library_line(piece)?;
    let mut row = text_row("pieza-biblioteca", "biblioteca", Some(line));
    row.value = Some(CardValue::Text(piece.id.clone()));
    Some(section("pieza", "Pieza de biblioteca", vec![row]))
}

/// Which manufacturer's catalogue the object is drawn with and at which level it was assigned,
/// or why it has none (D22, F20-00e). Nothing while the project has no catalogue.
fn catalogue_section(
    p: &Project,
    assigned: Result<&AssignedCatalogue, String>,
) -> Option<CardSection> {
    if p.catalogos.is_empty() {
        return None;
    }
    let rows = match assigned {
        Ok(c) => {
            let mut title = text_row("catalogo-titulo", "catálogo", Some(catalogue_title_line(c)));
            title.value = Some(CardValue::Text(c.title()));
            let level = text_row("catalogo-nivel", "asignado por", Some(c.asignacion.label()));
            vec![title, level]
        }
        Err(why) => {
            let mut row = text_row(
                "catalogo-nivel",
                "sin catálogo",
                Some(no_catalogue_line(&why)),
            );
            row.value = Some(CardValue::Text(why));
            vec![row]
        }
    };
    Some(section("catalogo", "Catálogo del fabricante", rows))
}

/// The baked piece's values, each with its source or «sin especificación de fabricante», its
/// measures adaptable to the site, and the catalogue row it reads (D20, D22, F20-00c). The lines
/// are numbered as the inspector keys them.
fn baked_piece_section(piece: Option<&Entrada>) -> Option<CardSection> {
    let piece = piece?;
    let adaptable = adaptable_lines(piece);
    let (source, values) = match piece_lines(piece) {
        Some((line, values)) => (Some(line), values),
        None => (None, Vec::new()),
    };
    if source.is_none() && adaptable.is_empty() {
        return None;
    }
    let mut rows = piece_line_rows(values, "pieza-valor");
    rows.extend(piece_line_rows(adaptable, "pieza-forma"));
    if let Some(line) = source {
        let mut row = text_row("pieza-fuente", "fuente", Some(piece_source_line(&line)));
        row.value = Some(CardValue::Text(line));
        rows.push(row);
    }
    Some(section("pieza_horneada", "Pieza horneada", rows))
}

fn piece_line_rows(lines: Vec<PieceLine>, prefix: &str) -> Vec<CardRow> {
    lines
        .into_iter()
        .enumerate()
        .map(|(i, line)| text_row(&format!("{prefix}-{i}"), "pieza", Some(line.text)))
        .collect()
}

/// «Procedencia»: the files the project was read from, each with its app, format and date, and
/// what the origin did not bring for the object.
fn provenance_section(p: &Project, missing: &[String]) -> CardSection {
    let mut rows: Vec<CardRow> = p
        .fuentes
        .iter()
        .enumerate()
        .map(|(i, f)| CardRow {
            key: format!("procedencia-{i}"),
            label: f.archivo.clone(),
            text: delivery_line(f),
            value: Some(CardValue::Text(f.archivo.clone())),
            unit: None,
            source: None,
        })
        .collect();
    rows.extend(missing_row(missing));
    section("procedencia", "Procedencia", rows)
}

/// The object's review changes in the journal, newest first, as many as the inspector shows (D2:
/// who only when the journal says); or that there are none.
fn history_section(p: &Project, code: &str) -> CardSection {
    let entries = object_history(p, code, HISTORY_ROWS);
    let rows = if entries.is_empty() {
        vec![text_row(
            "historial-ninguno",
            "historial",
            Some(NO_HISTORY.to_string()),
        )]
    } else {
        entries
            .into_iter()
            .map(|e| {
                text_row(
                    &format!("historial-{}", e.revision),
                    "historial",
                    Some(history_line(e)),
                )
            })
            .collect()
    };
    section("historial", "Historial", rows)
}

/// The survey's density at the node with the longest side of the look in force (F21-04): points
/// per hectare, or `—` off the surface.
fn density_row(p: &Project, at: P2, ctx: &CardContext) -> Option<CardRow> {
    let max_edge_m = ctx.density_max_edge_m?;
    let terrain = p.terrain.as_ref()?;
    let density = survey_density_at(terrain, p.origin, max_edge_m, at);
    let source =
        format!("puntos del terreno en su hectárea; capa Densidad con lado máximo {max_edge_m} m");
    let mut row = figure_row(
        "inspector-densidad",
        "densidad levantamiento",
        density,
        0,
        "pts/ha",
        &source,
    );
    row.text = survey_density_text(density);
    Some(row)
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
fn node_geometry(
    p: &Project,
    n: &Node,
    piece: Option<&Entrada>,
    ctx: &CardContext,
) -> Vec<CardRow> {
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
    rows.push(elevation_row(
        "inspector-cota-terreno",
        "Cota terreno",
        n.cota_terreno(),
        &delivery,
    ));
    rows.extend(density_row(p, n.pos, ctx));
    rows.extend([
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
fn missing_row(missing: &[String]) -> Option<CardRow> {
    if missing.is_empty() {
        return None;
    }
    let list = missing.join(", ");
    Some(CardRow {
        key: "procedencia-sin-dato".into(),
        label: "sin dato en el origen".into(),
        text: format!("Sin dato en el origen: {list}"),
        value: Some(CardValue::Text(list)),
        unit: None,
        source: None,
    })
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
