//! The contract of one library element, `redes.biblioteca/1` (F25-01, D131, D135; docs/28 §5),
//! and its validator.
//!
//! An element is a folder `<family>/<name>/<MAJOR.MINOR>/` with its `elemento.json`, its `.glb`
//! and, if it wants, its source. Validating reads them through [`Fuentes`] and writes nothing.
//! What breaks the contract is an error (`E_BIB_*`): the element does not enter a layer. What
//! only keeps it out of the bill or slows the view is a warning (`W_DESPIECE_*`,
//! `W_BIB_TRIANGULOS`): it enters with the reason (docs/28 §7).
//!
//! An element may be hostile (F25-02): the paths it names stay in its folder, it brings only
//! files of the whitelist, nothing is read past its cap and nothing it brings is run ([`folder`]).
//! References to other elements (`componentes`, `uniones`) are checked here as far as the manifest
//! alone tells (`E_BIB_REFERENCIA`); resolving them through the layers is `library_assembly`'s
//! (F25-04).

mod folder;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value;

use crate::biblioteca::{MeshObject, mesh_objects_within};
use crate::breakdown::Component;
use crate::error::{ErrorCode, RedesError};
use crate::family_key::Family;
use crate::library_ref::{ElementRef, IDENTITY_PART_MAX_CHARS, REFERENCE_FORM, is_identity_part};
use crate::model::Dato;
use crate::sources::Fuentes;
use crate::user_piece::{NotCounted, Problem, parts_problems, rows_problems};
use folder::{ElementFolder, MESH_READ_LIMITS, read_capped};

pub use folder::{MAX_FOLDER_BYTES, MAX_MANIFEST_BYTES, MAX_MODEL_BYTES, SOURCE_FOLDER};

pub const ELEMENT_SCHEMA: &str = "redes.biblioteca/1";
pub const MANIFEST_FILE: &str = "elemento.json";
/// An element is modelled and measured in metres (docs/28 §5.2).
pub const ELEMENT_UNITS: &str = "m";
pub const MAX_LEVEL: u8 = 3;
/// A connection may stand this far outside the box of its `.glb` before the element is taken to
/// be in another unit (docs/28 §7).
pub const CONNECTION_BOX_TOLERANCE_M: f64 = 0.01;
const AXIS_LENGTH_TOLERANCE: f64 = 1e-3;

pub const TRIANGLES_WARNING: &str = "W_BIB_TRIANGULOS";

/// Warnings of the validator besides those of the breakdown (`W_DESPIECE_*`), as `redes esquema`
/// publishes them.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    TRIANGLES_WARNING,
    "biblioteca validar: la malla propia del elemento (sin sus componentes) pasa del tope de su nivel: 0 → 20 000, 1 → 60 000, 2 y 3 → 300 000 triángulos (D143); es válido igual, con el aviso",
    0,
)];

const TOOLS: &[&str] = &["blender", "solidcraft", "otro"];
const COUNT_UNITS: &[&str] = &["u", "m", "m2", "m3", "kg"];
const SOURCE_KINDS: &[&str] = &[
    "fabricante",
    "norma",
    "catalogo",
    DRAWING_SOURCE,
    "medido_del_modelo",
];
/// A sheet drawn, not sourced: it never adds up (D112 b).
const DRAWING_SOURCE: &str = "dibujo";
/// `pasamuro`: the pipe goes through a wall of civil works (a manhole, a tank, a plant unit), as
/// the official recipes draw it (F25-12).
const JOINT_KINDS: &[&str] = &["brida", "espiga", "campana", "rosca", "soldada", "pasamuro"];

const REQUIRED_FIELDS: &[&str] = &[
    "schema",
    "id",
    "version",
    "nivel",
    "nombre",
    "unidades",
    "origen",
    "licencia",
    "autor",
    "ficha",
    "triangulos",
];
const OPTIONAL_FIELDS: &[&str] = &[
    "familia_redes",
    "subtipo",
    "modelo",
    "modelo_simple",
    "parametros",
    "conexiones",
    "apoyo",
    "despiece",
    "no_se_cuenta",
    "componentes",
    "uniones",
];

/// Own triangles an element of `level` may have before [`TRIANGLES_WARNING`] (D143): its own
/// mesh only, its components count in their own elements.
pub fn triangle_cap(level: u8) -> usize {
    match level {
        0 => 20_000,
        1 => 60_000,
        _ => 300_000,
    }
}

/// `elemento.json` as `redes.biblioteca/1` defines it (docs/28 §5.2).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElementManifest {
    pub schema: String,
    pub id: String,
    pub version: String,
    #[serde(rename = "nivel")]
    pub level: u8,
    #[serde(rename = "nombre")]
    pub name: String,
    #[serde(rename = "familia_redes", default)]
    pub redes_family: Option<String>,
    #[serde(rename = "subtipo", default)]
    pub subtype: Option<String>,
    #[serde(rename = "unidades")]
    pub units: String,
    #[serde(rename = "modelo", default)]
    pub model: Option<String>,
    #[serde(rename = "modelo_simple", default)]
    pub simple_model: Option<String>,
    #[serde(rename = "origen")]
    pub origin: Origin,
    #[serde(rename = "licencia")]
    pub licence: String,
    #[serde(rename = "autor")]
    pub author: String,
    #[serde(rename = "ficha")]
    pub sheet: Sheet,
    #[serde(rename = "parametros", default)]
    pub parameters: BTreeMap<String, Parameter>,
    #[serde(rename = "conexiones", default)]
    pub connections: Vec<Connection>,
    #[serde(rename = "apoyo", default)]
    pub support: Option<Support>,
    #[serde(rename = "despiece", default)]
    pub breakdown: Vec<ElementRow>,
    #[serde(rename = "no_se_cuenta", default)]
    pub not_counted: Vec<NotCounted>,
    #[serde(rename = "componentes", default)]
    pub components: Vec<ComponentRef>,
    #[serde(rename = "uniones", default)]
    pub joins: Vec<Join>,
    #[serde(rename = "triangulos")]
    pub triangles: usize,
}

/// The tool an element was made with; Redes does not tell them apart when using it (D127).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Origin {
    #[serde(rename = "herramienta")]
    pub tool: String,
    pub version: String,
    #[serde(rename = "fuente", default)]
    pub source: Option<String>,
}

/// What is counted of the element and where its data come from (docs/28 §5.3).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Sheet {
    pub material: String,
    #[serde(rename = "unidad_conteo")]
    pub count_unit: String,
    #[serde(rename = "se_cuenta")]
    pub counted: bool,
    #[serde(rename = "fuente", default)]
    pub source: Option<SheetSource>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SheetSource {
    #[serde(rename = "tipo")]
    pub kind: String,
    #[serde(rename = "cita", default)]
    pub citation: String,
}

/// A parameter a variant is asked by: a list of values or a range `[min, max, step]`.
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Parameter {
    #[serde(rename = "unidad")]
    pub unit: String,
    #[serde(rename = "valores", default)]
    pub values: Option<Vec<Value>>,
    #[serde(rename = "rango", default)]
    pub range: Option<[f64; 3]>,
}

/// A port the pipes meet, in the element's frame (generalises the `entrada`/`salida` anchors).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Connection {
    #[serde(rename = "nombre")]
    pub name: String,
    pub pos: [f64; 3],
    #[serde(rename = "eje")]
    pub axis: [f64; 3],
    #[serde(default)]
    pub dn_mm: Option<u32>,
    #[serde(rename = "union")]
    pub joint: String,
    #[serde(rename = "taladrado", default)]
    pub drilling: Option<String>,
}

/// The point that goes to the invert elevation (today's `solera` empty).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Support {
    #[serde(rename = "nombre")]
    pub name: String,
    pub pos: [f64; 3],
}

/// A row of the element's own breakdown: a `redes.despiece/1` row plus `medir_del_modelo`
/// (docs/28 §9.3, counted from F25-08 on).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ElementRow {
    #[serde(rename = "componente")]
    pub name: String,
    #[serde(rename = "descripcion", default)]
    pub description: String,
    #[serde(rename = "cantidad", default)]
    pub quantity: Option<f64>,
    #[serde(rename = "unidad")]
    pub unit: String,
    #[serde(default)]
    pub material: Option<String>,
    #[serde(default)]
    pub dn_mm: Option<u32>,
    #[serde(rename = "clase", default)]
    pub class: Option<String>,
    #[serde(rename = "fuente", default)]
    pub source: Option<String>,
    #[serde(rename = "motivo", default)]
    pub reason: Option<String>,
    #[serde(rename = "densidad", default)]
    pub density: Option<Dato>,
    #[serde(rename = "medir_del_modelo", default)]
    pub measure_from_model: bool,
}

impl From<&ElementRow> for Component {
    fn from(r: &ElementRow) -> Component {
        Component {
            name: r.name.clone(),
            description: r.description.clone(),
            quantity: r.quantity,
            unit: r.unit.clone(),
            material: r.material.clone(),
            dn_mm: r.dn_mm,
            class: r.class.clone(),
            source: r.source.clone(),
            reason: r.reason.clone(),
            density: r.density.clone(),
        }
    }
}

/// Another element this one is built with, by reference (docs/28 §5.4).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ComponentRef {
    #[serde(rename = "parte")]
    pub part: String,
    #[serde(rename = "ref")]
    pub reference: String,
    #[serde(rename = "parametros", default)]
    pub parameters: BTreeMap<String, Value>,
    #[serde(rename = "cantidad")]
    pub quantity: u64,
    #[serde(rename = "instancias", default)]
    pub instances: Vec<Instance>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Instance {
    pub pos: [f64; 3],
    #[serde(rename = "giro")]
    pub rotation: [f64; 4],
}

/// Two components an assembly joins by their connections (`"VC-1.salida"`).
#[derive(Clone, Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Join {
    pub a: String,
    pub b: String,
}

/// A finding that keeps the element out of a layer, with the manifest field it is about.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementError {
    pub field: String,
    pub error: RedesError,
}

/// A finding the element enters with.
#[derive(Clone, Debug, PartialEq)]
pub struct ElementWarning {
    pub code: &'static str,
    pub field: String,
    pub message: String,
    /// The finding alone, without the file it is in: what a project may keep of it.
    pub text: String,
}

/// What validating an element found.
#[derive(Clone, Debug)]
pub struct ElementCheck {
    pub manifest_path: PathBuf,
    pub manifest: Option<ElementManifest>,
    pub errors: Vec<ElementError>,
    pub warnings: Vec<ElementWarning>,
    /// Triangles of its own `.glb`: 0 without one, `None` if it could not be read.
    pub measured_triangles: Option<usize>,
}

impl ElementCheck {
    /// `valido`, `con_avisos` or `invalido`.
    pub fn state(&self) -> &'static str {
        if !self.errors.is_empty() {
            "invalido"
        } else if !self.warnings.is_empty() {
            "con_avisos"
        } else {
            "valido"
        }
    }

    /// `valido`, `invalido` (a `W_DESPIECE_*`: it is not counted) or `ausente` (no rows).
    pub fn breakdown_state(&self) -> &'static str {
        if self
            .warnings
            .iter()
            .any(|w| w.code.starts_with("W_DESPIECE_"))
        {
            "invalido"
        } else if self
            .manifest
            .as_ref()
            .is_none_or(|m| m.breakdown.is_empty())
        {
            "ausente"
        } else {
            "valido"
        }
    }
}

/// Collects the findings of one manifest, each message naming the file and the field.
struct Findings<'a> {
    file: &'a Path,
    errors: Vec<ElementError>,
    warnings: Vec<ElementWarning>,
}

impl<'a> Findings<'a> {
    fn new(file: &'a Path) -> Findings<'a> {
        Findings {
            file,
            errors: Vec::new(),
            warnings: Vec::new(),
        }
    }

    fn located(&self, field: &str, text: &str) -> String {
        if field.is_empty() {
            format!("{}: {text}", self.file.display())
        } else {
            format!("{}, campo «{field}»: {text}", self.file.display())
        }
    }

    fn error(&mut self, code: ErrorCode, field: &str, text: impl AsRef<str>) {
        let message = self.located(field, text.as_ref());
        self.errors.push(ElementError {
            field: field.to_string(),
            error: RedesError::new(code, message),
        });
    }

    fn invalid(&mut self, field: &str, text: impl AsRef<str>) {
        self.error(ErrorCode::LibraryElementInvalid, field, text);
    }

    fn warn(&mut self, code: &'static str, field: &str, text: impl AsRef<str>) {
        let message = self.located(field, text.as_ref());
        self.warnings.push(ElementWarning {
            code,
            field: field.to_string(),
            message,
            text: text.as_ref().to_string(),
        });
    }

    /// A breakdown problem, under the warning code it has for a user's piece.
    fn problem(&mut self, field: &str, problem: Problem) {
        self.warn(problem.code(), field, problem.text());
    }
}

/// Validates the element in `folder` (the one named `<family>/<name>/<MAJOR.MINOR>`), reading its
/// files through `sources` and writing nothing.
pub fn check_element(sources: &dyn Fuentes, folder: &Path) -> ElementCheck {
    let manifest_path = folder.join(MANIFEST_FILE);
    let mut found = Findings::new(&manifest_path);
    let mut manifest = None;
    let mut measured_triangles = None;
    if let Some(files) = ElementFolder::survey(sources, folder, &mut found) {
        manifest = read_manifest(sources, &files, &mut found);
        if let Some(element) = &manifest {
            check_fields(element, folder, &mut found);
            check_named_files(sources, &files, element, &mut found);
            let objects = model_objects(sources, &files, element, &mut found);
            check_against_model(element, objects.as_deref(), &mut found);
            measured_triangles = check_triangles(element, objects.as_deref(), &mut found);
        }
    }
    let Findings {
        errors, warnings, ..
    } = found;
    ElementCheck {
        manifest_path,
        manifest,
        errors,
        warnings,
        measured_triangles,
    }
}

fn read_manifest(
    sources: &dyn Fuentes,
    files: &ElementFolder,
    found: &mut Findings,
) -> Option<ElementManifest> {
    let path = files.confine(sources, "", MANIFEST_FILE, found)?;
    if !sources.existe(&path) {
        found.invalid("", format!("la carpeta no trae {MANIFEST_FILE}"));
        return None;
    }
    let bytes = read_capped(sources, &path, MAX_MANIFEST_BYTES, "", found)?;
    let Ok(text) = String::from_utf8(bytes) else {
        found.invalid("", "no es texto UTF-8");
        return None;
    };
    let raw: Value = match serde_json::from_str(text.trim_start_matches('\u{feff}')) {
        Ok(raw) => raw,
        Err(e) => {
            found.invalid("", format!("JSON ilegible: {e}"));
            return None;
        }
    };
    if !top_fields_hold(&raw, found) {
        return None;
    }
    serde_json::from_value(raw)
        .map_err(|e| found.invalid("", format!("no cumple {ELEMENT_SCHEMA}: {e}")))
        .ok()
}

/// The schema, the required fields and no field foreign to the contract, each named, before the
/// typed reading (which would stop at the first one).
fn top_fields_hold(raw: &Value, found: &mut Findings) -> bool {
    let Some(fields) = raw.as_object() else {
        found.invalid("", "no es un objeto JSON");
        return false;
    };
    match fields.get("schema").and_then(Value::as_str) {
        Some(ELEMENT_SCHEMA) => {}
        Some(other) => {
            found.invalid("schema", format!("{other} (se espera {ELEMENT_SCHEMA})"));
            return false;
        }
        None => {
            found.invalid("schema", format!("falta (se espera {ELEMENT_SCHEMA})"));
            return false;
        }
    }
    let before = found.errors.len();
    for field in REQUIRED_FIELDS.iter().filter(|f| !fields.contains_key(**f)) {
        found.invalid(field, "falta");
    }
    for field in fields.keys().filter(|k| {
        !REQUIRED_FIELDS.contains(&k.as_str()) && !OPTIONAL_FIELDS.contains(&k.as_str())
    }) {
        found.invalid(field, format!("campo ajeno a {ELEMENT_SCHEMA}"));
    }
    found.errors.len() == before
}

fn check_fields(element: &ElementManifest, folder: &Path, found: &mut Findings) {
    check_identity(element, folder, found);
    check_header(element, found);
    check_sheet(&element.sheet, found);
    check_parameters(&element.parameters, found);
    check_connections(&element.connections, found);
    if element.level == 0 && !element.components.is_empty() {
        found.invalid(
            "componentes",
            "una pieza base (nivel 0) no se arma con otros elementos",
        );
    }
    for (field, text) in component_problems(element) {
        found.error(ErrorCode::LibraryReference, &field, text);
    }
}

/// What is wrong with the components and joins of `element` that shows without opening any other
/// element, each with its field (F25-04; docs/28 §5.4). Resolving them is `library_assembly`'s.
pub(crate) fn component_problems(element: &ElementManifest) -> Vec<(String, String)> {
    let mut problems = Vec::new();
    for (i, c) in element.components.iter().enumerate() {
        let field = format!("componentes[{i}]");
        if ElementRef::parse(&c.reference).is_none() {
            problems.push((
                format!("{field}.ref"),
                format!("«{}» no es {REFERENCE_FORM}", c.reference),
            ));
        }
        if c.quantity == 0 {
            problems.push((
                format!("{field}.cantidad"),
                "0: un componente está al menos una vez".to_string(),
            ));
        }
        let drawn = c.instances.len() as u64;
        if drawn > 0 && drawn != c.quantity {
            problems.push((
                format!("{field}.instancias"),
                format!(
                    "{drawn} instancias y cantidad {}: si se dibuja, se dibuja cada una",
                    c.quantity
                ),
            ));
        }
        for (j, instance) in c.instances.iter().enumerate() {
            if let Some(why) = instance_problem(instance) {
                problems.push((format!("{field}.instancias[{j}]"), why));
            }
        }
    }
    for (i, join) in element.joins.iter().enumerate() {
        for (side, end) in [("a", &join.a), ("b", &join.b)] {
            if let Err(why) = joined_component(element, end) {
                problems.push((format!("uniones[{i}].{side}"), why));
            }
        }
    }
    problems
}

fn instance_problem(instance: &Instance) -> Option<String> {
    if instance.pos.iter().any(|v| !v.is_finite()) {
        return Some(format!("posición {:?} no finita", instance.pos));
    }
    let length = instance.rotation.iter().map(|v| v * v).sum::<f64>().sqrt();
    if !length.is_finite() || (length - 1.0).abs() > AXIS_LENGTH_TOLERANCE {
        return Some(format!(
            "giro {:?} de largo {length:.4}: se espera un cuaternión unitario [x, y, z, w]",
            instance.rotation
        ));
    }
    None
}

/// The component and the connection an end of a join names (`<parte>.<conexión>`): the part must
/// be exactly one component's.
pub(crate) fn joined_component<'a>(
    element: &'a ElementManifest,
    end: &'a str,
) -> Result<(usize, &'a str), String> {
    let Some((part, connection)) = end
        .split_once('.')
        .filter(|(p, c)| !p.is_empty() && !c.is_empty() && !c.contains('.'))
    else {
        return Err(format!("«{end}» no es <parte>.<conexión>"));
    };
    let mut named = element
        .components
        .iter()
        .enumerate()
        .filter(|(_, c)| c.part == part);
    match (named.next(), named.next()) {
        (Some((i, _)), None) => Ok((i, connection)),
        (None, _) => Err(format!("«{end}»: ningún componente es la parte «{part}»")),
        (Some(_), Some(_)) => Err(format!(
            "«{end}»: hay más de un componente con la parte «{part}»; la unión no sabe cuál"
        )),
    }
}

/// `id` and `version` are the folder's: `<family>/<name>/<MAJOR.MINOR>`.
fn check_identity(element: &ElementManifest, folder: &Path, found: &mut Findings) {
    match element.id.split_once('/') {
        Some((family, name)) if is_identity_part(family) && is_identity_part(name) => {}
        _ => found.invalid(
            "id",
            format!(
                "«{}» no es <familia>/<nombre> en minúsculas, cifras y guiones, de hasta {IDENTITY_PART_MAX_CHARS} caracteres cada uno",
                element.id
            ),
        ),
    }
    if !is_version(&element.version) {
        found.invalid(
            "version",
            format!("«{}» no es MAYOR.MENOR (D140)", element.version),
        );
    }
    let [family, name, version] = folder_identity(folder);
    if element.id != format!("{family}/{name}") {
        found.invalid(
            "id",
            format!("«{}» y la carpeta dice «{family}/{name}»", element.id),
        );
    }
    if element.version != version {
        found.invalid(
            "version",
            format!("«{}» y la carpeta dice «{version}»", element.version),
        );
    }
}

/// The last three folders of `folder`: family, name and version.
fn folder_identity(folder: &Path) -> [String; 3] {
    let mut parts: Vec<String> = folder
        .iter()
        .rev()
        .take(3)
        .map(|p| p.to_string_lossy().into_owned())
        .collect();
    parts.resize(3, String::new());
    [parts[2].clone(), parts[1].clone(), parts[0].clone()]
}

fn is_version(text: &str) -> bool {
    let number = |t: &str| !t.is_empty() && t.chars().all(|c| c.is_ascii_digit());
    text.split_once('.')
        .is_some_and(|(major, minor)| number(major) && number(minor))
}

fn check_header(element: &ElementManifest, found: &mut Findings) {
    if element.level > MAX_LEVEL {
        found.invalid(
            "nivel",
            format!(
                "{} (0 pieza base, 1 equipo, 2 sala, 3 instalación)",
                element.level
            ),
        );
    }
    for (field, text) in [
        ("nombre", &element.name),
        ("licencia", &element.licence),
        ("autor", &element.author),
        ("origen.version", &element.origin.version),
    ] {
        if text.trim().is_empty() {
            found.invalid(field, "vacío");
        }
    }
    if !TOOLS.contains(&element.origin.tool.as_str()) {
        found.invalid(
            "origen.herramienta",
            format!("«{}» (se admite {})", element.origin.tool, TOOLS.join(", ")),
        );
    }
    check_family(element, found);
    if element.units != ELEMENT_UNITS {
        found.error(
            ErrorCode::LibraryUnits,
            "unidades",
            format!(
                "«{}»: el elemento se modela y se mide en metros («{ELEMENT_UNITS}»)",
                element.units
            ),
        );
    }
}

fn check_family(element: &ElementManifest, found: &mut Findings) {
    match (&element.redes_family, &element.subtype) {
        (Some(family), _) if Family::of(family).is_none() => found.invalid(
            "familia_redes",
            format!("«{family}» no es una familia de Redes"),
        ),
        (None, Some(_)) => found.invalid("subtipo", "sin familia_redes"),
        _ => {}
    }
}

fn check_sheet(sheet: &Sheet, found: &mut Findings) {
    if sheet.material.trim().is_empty() {
        found.invalid("ficha.material", "vacío");
    }
    if !COUNT_UNITS.contains(&sheet.count_unit.as_str()) {
        found.invalid(
            "ficha.unidad_conteo",
            format!(
                "«{}» (se admite {})",
                sheet.count_unit,
                COUNT_UNITS.join(", ")
            ),
        );
    }
    let Some(source) = &sheet.source else {
        found.problem(
            "ficha.fuente",
            Problem::Invalid("la ficha no dice de dónde salen sus datos: no se cuenta".into()),
        );
        return;
    };
    if !SOURCE_KINDS.contains(&source.kind.as_str()) {
        found.invalid(
            "ficha.fuente.tipo",
            format!("«{}» (se admite {})", source.kind, SOURCE_KINDS.join(", ")),
        );
    }
    if source.citation.trim().is_empty() {
        found.problem(
            "ficha.fuente.cita",
            Problem::Invalid(
                "sin cita (norma y cláusula, ficha del fabricante…): no se cuenta".into(),
            ),
        );
    }
    if source.kind == DRAWING_SOURCE && sheet.counted {
        found.problem(
            "ficha.se_cuenta",
            Problem::Quantity(
                "una ficha de dibujo no da una cantidad que sume (D112 b): se_cuenta debe ser false"
                    .into(),
            ),
        );
    }
}

fn check_parameters(parameters: &BTreeMap<String, Parameter>, found: &mut Findings) {
    for (name, parameter) in parameters {
        let field = format!("parametros.{name}");
        if parameter.unit.trim().is_empty() {
            found.invalid(&field, "sin unidad");
        }
        match (&parameter.values, parameter.range) {
            (Some(values), None) if !values.is_empty() => {}
            (Some(_), None) => found.invalid(&field, "valores vacío"),
            (None, Some([min, max, step])) => {
                let finite = min.is_finite() && max.is_finite() && step.is_finite();
                if !finite || min >= max || step <= 0.0 {
                    found.invalid(
                        &field,
                        format!(
                            "rango [{min}, {max}, {step}]: se espera mínimo < máximo y paso > 0"
                        ),
                    );
                }
            }
            _ => found.invalid(&field, "lleva valores o rango, uno de los dos"),
        }
    }
}

fn check_connections(connections: &[Connection], found: &mut Findings) {
    let mut names = BTreeSet::new();
    for (i, c) in connections.iter().enumerate() {
        let field = format!("conexiones[{i}]");
        let mut wrong = |text: String| found.error(ErrorCode::LibraryConnection, &field, text);
        if c.name.trim().is_empty() {
            wrong("sin nombre".into());
        } else if !names.insert(c.name.as_str()) {
            wrong(format!("nombre «{}» repetido", c.name));
        }
        let length = c.axis.iter().map(|v| v * v).sum::<f64>().sqrt();
        if !length.is_finite() || (length - 1.0).abs() > AXIS_LENGTH_TOLERANCE {
            wrong(format!(
                "«{}»: eje {:?} de largo {length:.4}, se espera unitario",
                c.name, c.axis
            ));
        }
        if c.dn_mm.is_none_or(|dn| dn == 0) {
            wrong(format!(
                "«{}»: sin dn_mm (una conexión une un tubo)",
                c.name
            ));
        }
        if !JOINT_KINDS.contains(&c.joint.as_str()) {
            wrong(format!(
                "«{}»: unión «{}» (se admite {})",
                c.name,
                c.joint,
                JOINT_KINDS.join(", ")
            ));
        }
    }
}

/// The files the manifest names besides its model are there.
fn check_named_files(
    sources: &dyn Fuentes,
    files: &ElementFolder,
    element: &ElementManifest,
    found: &mut Findings,
) {
    for (field, file) in [
        ("modelo_simple", &element.simple_model),
        ("origen.fuente", &element.origin.source),
    ] {
        if let Some(file) = file
            && let Some(path) = files.confine(sources, field, file, found)
            && !sources.existe(&path)
        {
            found.invalid(
                field,
                format!("«{file}» no está en la carpeta del elemento"),
            );
        }
    }
}

/// The mesh objects of the element's own `.glb`: none without a model (a level 2 or 3 that only
/// assembles others), `None` when it is missing or cannot be read.
fn model_objects(
    sources: &dyn Fuentes,
    files: &ElementFolder,
    element: &ElementManifest,
    found: &mut Findings,
) -> Option<Vec<MeshObject>> {
    let Some(model) = &element.model else {
        if element.level <= 1 {
            found.invalid("modelo", "falta: una pieza base o un equipo trae su malla");
            return None;
        }
        return Some(Vec::new());
    };
    let path = files.confine(sources, "modelo", model, found)?;
    if !sources.existe(&path) {
        found.invalid(
            "modelo",
            format!("«{model}» no está en la carpeta del elemento"),
        );
        return None;
    }
    let bytes = read_capped(sources, &path, MAX_MODEL_BYTES, "modelo", found)?;
    match mesh_objects_within(&bytes, MESH_READ_LIMITS) {
        Ok(objects) => Some(objects),
        Err(e) => {
            let code = match e.code() {
                ErrorCode::LibraryElementTooLarge => ErrorCode::LibraryElementTooLarge,
                _ => ErrorCode::LibraryElementInvalid,
            };
            found.error(code, "modelo", format!("«{model}»: {e}"));
            None
        }
    }
}

fn check_against_model(
    element: &ElementManifest,
    objects: Option<&[MeshObject]>,
    found: &mut Findings,
) {
    if let Some(objects) = objects {
        check_connections_in_box(&element.connections, objects, found);
    }
    let rows: Vec<Component> = element.breakdown.iter().map(Component::from).collect();
    let mut problems = Vec::new();
    if !rows.is_empty() {
        problems.extend(rows_problems(&rows, &element.not_counted));
    }
    if let Some(objects) = objects.filter(|o| !o.is_empty()) {
        let referenced: BTreeSet<&str> =
            element.components.iter().map(|c| c.part.as_str()).collect();
        problems.extend(parts_problems(
            &rows,
            &element.not_counted,
            &referenced,
            objects,
        ));
    }
    for p in problems {
        found.problem("despiece", p);
    }
}

/// A connection more than [`CONNECTION_BOX_TOLERANCE_M`] outside the box of the mesh: the model
/// and its manifest are not in the same unit (or the same frame).
fn check_connections_in_box(
    connections: &[Connection],
    objects: &[MeshObject],
    found: &mut Findings,
) {
    let Some([lo, hi]) =
        objects
            .iter()
            .filter_map(|o| o.bounds)
            .reduce(|[a_lo, a_hi], [b_lo, b_hi]| {
                [
                    std::array::from_fn(|i| a_lo[i].min(b_lo[i])),
                    std::array::from_fn(|i| a_hi[i].max(b_hi[i])),
                ]
            })
    else {
        return;
    };
    let t = CONNECTION_BOX_TOLERANCE_M;
    for c in connections {
        let outside = (0..3).any(|i| c.pos[i] < lo[i] - t || c.pos[i] > hi[i] + t);
        if outside {
            found.error(
                ErrorCode::LibraryUnits,
                "conexiones",
                format!(
                    "«{}» en {:?} queda a más de {} cm de la caja del modelo ({lo:?} a {hi:?}): ¿el modelo o las conexiones están en otra unidad?",
                    c.name,
                    c.pos,
                    t * 100.0
                ),
            );
        }
    }
}

/// The triangles declared are the ones measured; above the level's cap only warns (D143).
fn check_triangles(
    element: &ElementManifest,
    objects: Option<&[MeshObject]>,
    found: &mut Findings,
) -> Option<usize> {
    let measured: usize = objects?.iter().map(|o| o.triangles).sum();
    if measured != element.triangles {
        found.invalid(
            "triangulos",
            format!("declara {} y el modelo tiene {measured}", element.triangles),
        );
    }
    let cap = triangle_cap(element.level);
    if measured > cap {
        found.warn(
            TRIANGLES_WARNING,
            "triangulos",
            format!(
                "{measured} triángulos propios pasan del tope de nivel {} ({cap}, D143): se dibuja con su versión simplificada",
                element.level
            ),
        );
    }
    Some(measured)
}

#[cfg(test)]
pub(crate) mod tests;
