//! Breakdown (despiece) of every baked piece and the bill of materials of a project (D24, F20-10,
//! F20-11).
//!
//! A recipe declares in its contract (`despiece` of `X.receta.json`) the components of its piece:
//! measured by the volume of their objects, counted by pieces, or known to be missing and why. The
//! Blender driver writes the rows next to the `.glb`; here they are checked against the contract,
//! kept in the manifest and added up for the whole project. Nothing is priced (D3) and nothing is
//! filled in: a component whose quantity no datum gives stays `—` with its reason. The bolting,
//! gasket and ring of each joint are the joint's, not its pieces' (D113): `joint_breakdown` counts
//! them once and they join the bill here.

use crate::error::RedesError;
use crate::redes_err;
use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::biblioteca::{Biblioteca, Entrada};
use crate::cantidades::{Weight, weight_of};
use crate::catalogue::{AssignedCatalogue, material_key};
use crate::families::Value;
use crate::joint_breakdown::{JointCount, project_joints};
use crate::model::{Link, Project, SIN_DATO};
use crate::pinned_element::{NO_BREAKDOWN, PinnedElement, PinnedRow};
use crate::recipe_params::{EXTRAS_PREFIX, FROM_CATALOGUE, ParamSource, SPEC_EXTRA};

pub const BREAKDOWN_SCHEMA: &str = "redes.despiece/1";
/// Name of the breakdown file next to `<key>.glb`.
pub const BREAKDOWN_SUFFIX: &str = ".despiece.json";
/// Recipe parameter with the laying length of a pipe segment.
pub const SEGMENT_LENGTH_PARAM: &str = "segment_length_m";
/// Link attribute with the pipe class, the design datum the bill groups by.
pub const PIPE_CLASS_ATTR: &str = "clase_tuberia";
/// The unit of a component measured by volume, the only one that is weighed.
const VOLUME_UNIT: &str = "m3";
/// Why a recipe's row may not carry a density: a recipe fixes shapes, not material data (D26).
pub const RECIPE_DENSITY: &str = "una receta no declara densidades: la da el catálogo del fabricante o el despiece de una pieza propia (D26)";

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
            Measure::Volume => Some(VOLUME_UNIT),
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
    /// The recipe's shapes behind the component's measure (D31): the row cites the standards
    /// that give them and says «fuente: receta» for the rest.
    #[serde(rename = "forma", default)]
    pub shape_params: Vec<String>,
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
    let lists_origins = params.values().any(|s| matches!(s, ParamSource::Origins));
    for (name, item) in contract {
        let measured = item.measure.unit().is_some();
        let cites_recipe = item
            .sources
            .contains(&SourceTerm::Named(SourceKind::Recipe));
        if lists_origins && measured && cites_recipe && item.shape_params.is_empty() {
            out.push(format!(
                "{name}: fuente receta sin forma (RD-M7c: nombra las formas que fijan su medida)"
            ));
        }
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
        out.extend(shape_list_problems(name, item, params));
    }
    out
}

/// What is wrong in a component's `forma`: each entry must be a shape of the recipe whose origin
/// the set lists, and the component must name the recipe among its sources.
fn shape_list_problems(
    name: &str,
    item: &ContractItem,
    params: &BTreeMap<String, ParamSource>,
) -> Vec<String> {
    if item.shape_params.is_empty() {
        return Vec::new();
    }
    let mut out = Vec::new();
    if !item
        .sources
        .contains(&SourceTerm::Named(SourceKind::Recipe))
    {
        out.push(format!("{name}: forma sin la fuente receta"));
    }
    if !params.values().any(|s| matches!(s, ParamSource::Origins)) {
        out.push(format!("{name}: forma sin parámetro origenes"));
    }
    for param in &item.shape_params {
        if !params.get(param).is_some_and(has_listed_origin) {
            out.push(format!(
                "{name}: forma «{param}» no es una forma de la receta con fuente o sin_fuente"
            ));
        }
    }
    out
}

/// Whether the set lists where this parameter's value comes from: a shape that is not a drawing
/// resolution, or an optional attribute the recipe's shape stands in for.
fn has_listed_origin(source: &ParamSource) -> bool {
    match source {
        ParamSource::Shape { drawing, .. } => !drawing,
        ParamSource::OptionalAttribute { when_missing, .. } => {
            matches!(**when_missing, ParamSource::Shape { drawing: false, .. })
        }
        _ => false,
    }
}

/// What a row says when the recipe fixes a measure no standard gives (D31).
pub const RECIPE_UNSOURCED_LABEL: &str = "fuente: receta";
/// Start of what a row says when standards give the recipe's measures: «receta según <docs>».
pub const RECIPE_CITED_LABEL: &str = "receta según ";
const SOURCE_JOINER: &str = " + ";

/// Rewrites the `receta` term of each row's source with what stands behind it (D31): the
/// standards that give the recipe's shapes of that component, and «fuente: receta» when one of
/// them has none (or the contract does not say which shapes). `origins` is the set's
/// [`ParamSource::Origins`] value: the same origin the inspector shows for each shape.
pub fn cite_recipe_shapes(
    rows: &mut [Component],
    contract: &Contract,
    origins: Option<&serde_json::Map<String, serde_json::Value>>,
) {
    for row in rows {
        let (Some(source), Some(item)) = (&row.source, contract.get(&row.name)) else {
            continue;
        };
        let terms: Vec<&str> = source.split(SOURCE_JOINER).collect();
        if !terms.contains(&"receta") {
            continue;
        }
        let label = recipe_label(&item.shape_params, origins);
        let mut cited: Vec<String> = terms
            .iter()
            .filter_map(|t| match *t {
                "receta" => label.clone(),
                other => Some(other.to_string()),
            })
            .collect();
        if cited.is_empty() {
            cited.push(RECIPE_UNSOURCED_LABEL.to_string());
        }
        row.source = Some(cited.join(SOURCE_JOINER));
    }
}

/// The recipe's share of a row's source; `None` when the design gives every shape listed.
fn recipe_label(
    shape_params: &[String],
    origins: Option<&serde_json::Map<String, serde_json::Value>>,
) -> Option<String> {
    let mut documents: Vec<String> = Vec::new();
    let mut unsourced = shape_params.is_empty();
    for param in shape_params {
        let origin = origins
            .and_then(|o| o.get(param))
            .and_then(serde_json::Value::as_str);
        match origin {
            Some(o) if o == crate::recipe_params::ORIGIN_RECIPE_UNSOURCED => unsourced = true,
            Some(o) => {
                let cited = o.strip_prefix(crate::recipe_params::ORIGIN_RECIPE_CITED);
                for document in cited.into_iter().flat_map(citations) {
                    if !documents.contains(&document) {
                        documents.push(document);
                    }
                }
            }
            None => unsourced = true,
        }
    }
    let mut parts = Vec::new();
    if !documents.is_empty() {
        parts.push(format!("{RECIPE_CITED_LABEL}{}", documents.join("; ")));
    }
    if unsourced {
        parts.push(RECIPE_UNSOURCED_LABEL.to_string());
    }
    (!parts.is_empty()).then(|| parts.join(SOURCE_JOINER))
}

/// The documents of a shape's source, without what each says: «doc, §x: what; doc2: what» gives
/// «doc, §x» and «doc2».
fn citations(source: &str) -> impl Iterator<Item = String> + '_ {
    source
        .split("; ")
        .map(|c| c.split_once(": ").map_or(c, |(document, _)| document))
        .map(|c| c.trim().to_string())
        .filter(|c| !c.is_empty())
}

pub use crate::biblioteca::Component;

impl Component {
    /// The weight of a volume row with a known quantity, or why it has none; `None` for a row
    /// that is not a volume (pieces) or whose volume no datum gives.
    pub fn weight(&self) -> Option<Result<Weight, &'static str>> {
        let volume = self.quantity.filter(|_| self.unit == VOLUME_UNIT)?;
        Some(weight_of(volume, self.density.as_ref()))
    }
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
pub fn read_piece_breakdown(
    bytes: &[u8],
    contract: &Contract,
) -> Result<Vec<Component>, RedesError> {
    let text = std::str::from_utf8(bytes).map_err(|e| redes_err!(BreakdownInvalid, "{e}"))?;
    let doc: PieceBreakdown = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| redes_err!(BreakdownInvalid, "{e}"))?;
    if doc.schema != BREAKDOWN_SCHEMA {
        return Err(redes_err!(
            BreakdownInvalid,
            "esquema {} (se espera {BREAKDOWN_SCHEMA})",
            doc.schema
        ));
    }
    let problems = breakdown_problems(&doc.components, contract);
    if problems.is_empty() {
        Ok(doc.components)
    } else {
        Err(redes_err!(BreakdownInvalid, "{}", problems.join("; ")))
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
        if row.density.is_some() {
            out.push(format!("{}: {RECIPE_DENSITY}", row.name));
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
            // An optional component the recipe could not draw because the design does not say
            // whether the piece has it (precast rings): `—` with the contract's reason.
            (_, None) if item.optional && row.reason.is_some() && item.reason == row.reason => {}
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

/// The rows of one object of the project: its piece's breakdown, and for a pipe run the segment
/// times the pipes of the link.
pub fn node_rows(piece: &Entrada) -> Vec<Component> {
    piece.despiece.clone()
}

/// The breakdown of a pipe run: each row of its segment times the pipes the link takes, with the
/// link's class (a design datum the shared segment does not carry). Without the catalogue's pipe
/// length the count is not known and every row is `—` with the reason.
pub fn link_rows(link: &Link, piece: &Entrada) -> Vec<Component> {
    let count = pipes_in_run(link, piece);
    let class = text_attr(link.get(PIPE_CLASS_ATTR));
    piece
        .despiece
        .iter()
        .map(|row| {
            let mut out = row.clone();
            if out.class.is_none() {
                out.class = class.clone();
            }
            match &count {
                Ok(n) => out.quantity = row.quantity.map(|q| q * f64::from(*n)),
                Err(why) => {
                    out.quantity = None;
                    out.reason = Some(why.clone());
                }
            }
            out
        })
        .collect()
}

/// How many commercial pipes a link takes: its length (along the slope when its elevations are
/// data) over the catalogue's pipe length, rounded up. Without the catalogue's length, why not.
pub fn pipes_in_run(link: &Link, piece: &Entrada) -> Result<u32, String> {
    let source = piece
        .extras
        .get(&format!("{SPEC_EXTRA}.{SEGMENT_LENGTH_PARAM}"))
        .map(String::as_str);
    if source != Some(FROM_CATALOGUE) {
        return Err(
            "sin longitud de tubo del catálogo del fabricante: el número de tubos no consta"
                .to_string(),
        );
    }
    let laying = piece
        .extras
        .get(&format!("{EXTRAS_PREFIX}{SEGMENT_LENGTH_PARAM}"))
        .and_then(|v| v.parse::<f64>().ok())
        .filter(|v| v.is_finite() && *v > 0.0)
        .ok_or("la pieza no declara su longitud de tubo")?;
    let (_, length) = crate::cantidades::LengthMeasure::of(link);
    // A run that is a whole number of pipes long is not one pipe more by float noise.
    let pipes = (length / laying - 1e-9).ceil().max(1.0);
    Ok(pipes as u32)
}

fn text_attr(v: Option<&Value>) -> Option<String> {
    match v {
        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.clone()),
        _ => None,
    }
}

/// The breakdown of one object of the project, or why it has none.
pub fn object_breakdown(
    p: &Project,
    bib: Option<&Biblioteca>,
    code: &str,
) -> Option<Result<Vec<Component>, String>> {
    if let Some(n) = p.nodes.iter().find(|n| !n.deleted && n.code == code) {
        if let Some(row) = element_not_found(p, n) {
            return Some(Ok(vec![row]));
        }
        if let Some((_, pinned)) = crate::library_placement::pinned_element_of(p, n) {
            return Some(pinned_rows(pinned));
        }
        return Some(piece_of(bib, n.modelo.as_deref()).map(|piece| {
            let catalogue = crate::catalogue::catalogue_of_node(p, n);
            weighed_by_catalogue(node_rows(piece), piece, catalogue.ok())
        }));
    }
    let l = p.links.iter().find(|l| !l.deleted && l.code == code)?;
    Some(piece_of(bib, l.modelo.as_deref()).map(|piece| {
        let catalogue = crate::catalogue::catalogue_of_link(p, l);
        weighed_by_catalogue(link_rows(l, piece), piece, catalogue.ok())
    }))
}

/// The rows a node counts for its pinned element: those of the element's own breakdown, with
/// their sources and densities, as a piece of the project's library counted them (F25-06,
/// D-2 (a)); or why it is drawn and not counted. Its levels below are F25-07.
fn pinned_rows(pinned: &PinnedElement) -> Result<Vec<Component>, String> {
    let sheet = &pinned.sheet;
    if sheet.despiece.is_empty() {
        return Err(sheet
            .sin_despiece
            .clone()
            .unwrap_or_else(|| NO_BREAKDOWN.to_string()));
    }
    Ok(sheet.despiece.iter().map(component_of).collect())
}

fn component_of(row: &PinnedRow) -> Component {
    Component {
        name: row.name.clone(),
        description: row.description.clone(),
        quantity: row.quantity,
        unit: row.unit.clone(),
        material: row.material.clone(),
        dn_mm: row.dn_mm,
        class: row.class.clone(),
        source: row.source.clone(),
        reason: row.reason.clone(),
        density: row.density.as_ref().map(|d| crate::model::Dato {
            valor: d.valor,
            unidad: d.unidad.clone(),
            fuente: d.fuente.clone(),
        }),
    }
}

/// Component of the bill line of a node whose library element was not found.
pub const ELEMENT_NOT_FOUND_COMPONENT: &str = "elemento";

/// A node whose library element was not found counts as one line «sin dato» that never sums
/// (docs/28 §8.4, D112 b): what it is made of is not known.
fn element_not_found(p: &Project, n: &crate::model::Node) -> Option<Component> {
    let asked = n.elemento.as_ref()?;
    if crate::library_placement::pinned_element_of(p, n).is_some() {
        return None;
    }
    Some(Component {
        name: ELEMENT_NOT_FOUND_COMPONENT.into(),
        description: format!("elemento no encontrado: {}", asked.asked),
        quantity: None,
        unit: "u".into(),
        material: None,
        dn_mm: None,
        class: None,
        source: None,
        reason: Some(format!(
            "el elemento «{}» {}: se dibuja la pieza de respaldo",
            asked.asked,
            asked
                .missing
                .as_deref()
                .unwrap_or("no está fijado en el proyecto")
        )),
        density: None,
    })
}

/// The rows of a piece drawn from its object's catalogue, with the catalogue's density on the
/// components of the catalogue's material (F15-11c): the manufacturer's datum goes before the one
/// a breakdown declares (D40 precedence). A piece the catalogue did not draw keeps its own rows.
fn weighed_by_catalogue(
    mut rows: Vec<Component>,
    piece: &Entrada,
    catalogue: Option<&AssignedCatalogue>,
) -> Vec<Component> {
    let Some(catalogue) = catalogue.filter(|c| drawn_from(piece, c)) else {
        return rows;
    };
    let Some(density) = catalogue.density_datum() else {
        return rows;
    };
    let material = catalogue.material().key();
    for row in &mut rows {
        if row.material.as_deref().map(material_key).as_deref() == Some(material) {
            row.density = Some(density.clone());
        }
    }
    rows
}

/// Whether the piece was baked from this catalogue: its source line is one of the catalogue's.
fn drawn_from(piece: &Entrada, catalogue: &AssignedCatalogue) -> bool {
    let prefix = format!("{};", catalogue.catalogo.source_prefix());
    piece
        .extras
        .get(SPEC_EXTRA)
        .is_some_and(|line| line.starts_with(&prefix))
}

fn piece_of<'a>(bib: Option<&'a Biblioteca>, modelo: Option<&str>) -> Result<&'a Entrada, String> {
    let id = modelo.ok_or("sin pieza horneada: se dibuja la pieza de respaldo")?;
    let piece = bib
        .and_then(|b| b.piezas.iter().find(|x| x.id == id))
        .ok_or_else(|| format!("la pieza {id} no está en la biblioteca del proyecto"))?;
    if piece.despiece.is_empty() {
        return Err(piece
            .sin_despiece
            .clone()
            .unwrap_or_else(|| format!("la pieza {id} no trae despiece: hornéela de nuevo")));
    }
    Ok(piece)
}

/// One line of the bill: a component of one material, DN and class, summed over the objects.
#[derive(Clone, Debug, PartialEq)]
pub struct BillRow {
    pub name: String,
    pub description: String,
    pub material: Option<String>,
    pub dn_mm: Option<u32>,
    pub class: Option<String>,
    pub unit: String,
    /// `None`: the objects of this line do not give the quantity (see `reasons`).
    pub quantity: Option<f64>,
    pub objects: usize,
    pub sources: BTreeSet<String>,
    pub reasons: BTreeSet<String>,
    /// The weight of a volume line; `None` for a line of pieces or of unknown volume.
    pub weight: Option<LineWeight>,
}

/// The weight of a bill line (D26): the sum of its rows' weights when every row has a declared
/// density, else `—` with the reasons. A line is never weighed in part.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct LineWeight {
    pub tonnes: Option<f64>,
    /// Each density used, «valor unidad (fuente)».
    pub densities: BTreeSet<String>,
    pub reasons: BTreeSet<String>,
}

impl LineWeight {
    fn add(&mut self, row: &Component, weight: Result<Weight, &'static str>) {
        match weight {
            Ok(w) => {
                if let Some(total) = self.tonnes.as_mut() {
                    *total += w.tonnes;
                }
                if let Some(d) = &row.density {
                    self.densities
                        .insert(format!("{} {} ({})", d.valor, d.unidad, d.fuente));
                }
            }
            Err(why) => {
                self.tonnes = None;
                self.reasons.insert(why.to_string());
            }
        }
    }
}

/// The bill of materials of a project and the objects left out of it, with why.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bill {
    pub rows: Vec<BillRow>,
    /// Code and rows of every object with a breakdown, so a reader can check the sums.
    pub objects: Vec<(String, Vec<Component>)>,
    pub without_breakdown: Vec<(String, String)>,
    /// The joints between pieces and pipes, each counted once (D113): their bolting, gasket or
    /// ring, whether or not the pieces are baked.
    pub joints: Vec<JointCount>,
}

/// Component, description, material, DN, class, unit and whether the quantity is known: two
/// recipes may name different things alike (the barrel of a pipe and of a manhole are `cuerpo`).
type BillKey = (
    String,
    String,
    Option<String>,
    Option<u32>,
    Option<String>,
    String,
    bool,
);

/// Adds up the breakdown of every object of the project by component, material, DN and class.
/// Known and unknown quantities never mix: a line is a sum of numbers or a `—` with its reasons.
pub fn project_bill(p: &Project, bib: Option<&Biblioteca>) -> Bill {
    let mut bill = Bill::default();
    let codes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.code.clone())
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .map(|l| l.code.clone()),
        );
    for code in codes {
        match object_breakdown(p, bib, &code) {
            Some(Ok(rows)) => bill.objects.push((code, rows)),
            Some(Err(why)) => bill.without_breakdown.push((code, why)),
            None => {}
        }
    }
    bill.joints = project_joints(p);
    let mut lines: BTreeMap<BillKey, BillRow> = BTreeMap::new();
    let object_rows = bill.objects.iter().flat_map(|(_, rows)| rows);
    let joint_rows = bill.joints.iter().flat_map(|j| &j.rows);
    for row in object_rows.chain(joint_rows) {
        add_to_line(&mut lines, row);
    }
    bill.rows = lines.into_values().collect();
    bill
}

/// Adds one row to its bill line: known and unknown quantities never mix.
fn add_to_line(lines: &mut BTreeMap<BillKey, BillRow>, row: &Component) {
    let key = (
        row.name.clone(),
        row.description.clone(),
        row.material.clone(),
        row.dn_mm,
        row.class.clone(),
        row.unit.clone(),
        row.quantity.is_some(),
    );
    let line = lines.entry(key).or_insert_with(|| BillRow {
        name: row.name.clone(),
        description: row.description.clone(),
        material: row.material.clone(),
        dn_mm: row.dn_mm,
        class: row.class.clone(),
        unit: row.unit.clone(),
        quantity: row.quantity.map(|_| 0.0),
        objects: 0,
        sources: BTreeSet::new(),
        reasons: BTreeSet::new(),
        weight: None,
    });
    line.objects += 1;
    if let Some(weight) = row.weight() {
        line.weight
            .get_or_insert_with(|| LineWeight {
                tonnes: Some(0.0),
                ..LineWeight::default()
            })
            .add(row, weight);
    }
    if let (Some(total), Some(q)) = (line.quantity.as_mut(), row.quantity) {
        *total += q;
    }
    line.sources.extend(row.source.clone());
    line.reasons.extend(row.reason.clone());
}

/// CSV for Excel (with BOM, `;` separated): one line per bill line, `—` for a quantity no datum
/// gives. No prices (D3).
pub fn bill_csv(bill: &Bill) -> String {
    let mut s = String::from(
        "\u{feff}componente;descripcion;material;dn_mm;clase;unidad;cantidad;objetos;fuente;motivo;peso_t;densidad;motivo_peso\n",
    );
    let cell = |v: Option<&str>| v.unwrap_or(SIN_DATO).replace(';', ",");
    for r in &bill.rows {
        let (weight, densities, weight_reasons) = match &r.weight {
            Some(w) => (
                quantity_text(w.tonnes),
                joined(&w.densities),
                joined(&w.reasons),
            ),
            None => Default::default(),
        };
        s.push_str(&format!(
            "{};{};{};{};{};{};{};{};{};{};{weight};{densities};{weight_reasons}\n",
            r.name,
            cell(Some(&r.description)),
            cell(r.material.as_deref()),
            r.dn_mm.map_or(SIN_DATO.to_string(), |d| d.to_string()),
            cell(r.class.as_deref()),
            r.unit,
            quantity_text(r.quantity),
            r.objects,
            joined(&r.sources),
            joined(&r.reasons),
        ));
    }
    s
}

/// A quantity as the bill shows it: whole pieces without decimals, volumes to the litre, and a
/// part smaller than that with three significant digits, so a nonzero volume never reads «0.000»
/// (council of 01/12 on F20-15).
pub fn quantity_text(q: Option<f64>) -> String {
    match q {
        None => SIN_DATO.to_string(),
        Some(v) if (v - v.round()).abs() < 1e-9 => format!("{}", v.round() as i64),
        Some(v) if v.abs() >= 0.1 => format!("{v:.3}"),
        Some(v) => {
            let decimals = (2 - v.abs().log10().floor() as i32).clamp(3, 12) as usize;
            let text = format!("{v:.decimals$}");
            text.trim_end_matches('0').to_string()
        }
    }
}

fn joined(set: &BTreeSet<String>) -> String {
    set.iter()
        .map(|s| s.replace(';', ","))
        .collect::<Vec<_>>()
        .join(" | ")
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::Dato;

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
            density: None,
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

    /// F20-02: precast rings are counted when the design says the manhole is precast, and are `—`
    /// with the contract's reason when it does not say; a reason of its own is not accepted.
    #[test]
    fn an_optional_counted_component_may_be_missing_only_with_the_contract_reason() {
        let mut contract = manhole_contract();
        contract.insert(
            "anillos".into(),
            item(
                serde_json::json!({"medida": "piezas", "descripcion": "anillos",
                "fuente": ["receta"], "opcional": true, "motivo": "no consta"}),
            ),
        );
        let counted = [
            row("losa_fondo", Some(0.45), "m3"),
            row("tapa", Some(1.0), "u"),
            row("anillos", Some(2.0), "u"),
        ];
        assert!(breakdown_problems(&counted, &contract).is_empty());
        let undeclared = [
            row("losa_fondo", Some(0.45), "m3"),
            row("tapa", Some(1.0), "u"),
            row("anillos", None, "u"),
        ];
        assert!(breakdown_problems(&undeclared, &contract).is_empty());
        let other_reason = [
            row("losa_fondo", Some(0.45), "m3"),
            row("tapa", Some(1.0), "u"),
            Component {
                reason: Some("otra".into()),
                ..row("anillos", None, "u")
            },
        ];
        assert_eq!(
            breakdown_problems(&other_reason, &contract),
            vec!["anillos: cantidad None"]
        );
        let mut required = contract.clone();
        required.get_mut("anillos").unwrap().optional = false;
        assert_eq!(
            breakdown_problems(&undeclared, &required),
            vec!["anillos: cantidad None"]
        );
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

    fn pipe_piece(length_source: &str, length: &str) -> Entrada {
        let mut piece: Entrada = serde_json::from_value(serde_json::json!({
            "id": "saneamiento.tuberia-abc", "familia": "saneamiento.tuberia", "archivo": "x.glb",
            "escala": 1.0, "triangulos": 1, "dimensiones_m": [6.0, 0.2, 0.2], "bytes": 1,
        }))
        .unwrap();
        piece.extras.insert(
            format!("{SPEC_EXTRA}.{SEGMENT_LENGTH_PARAM}"),
            length_source.into(),
        );
        piece.extras.insert(
            format!("{EXTRAS_PREFIX}{SEGMENT_LENGTH_PARAM}"),
            length.into(),
        );
        piece.despiece = vec![
            row("cuerpo", Some(1.0), "u"),
            Component {
                material: Some("caucho".into()),
                ..row("junta", Some(1.0), "u")
            },
        ];
        piece
    }

    fn straight_link(length: f64) -> Link {
        let p = crate::demo_cadena::cadena().unwrap();
        let mut l = p.links.iter().find(|l| !l.deleted).unwrap().clone();
        let start = l.path[0];
        let mut end = start;
        end.x += length;
        end.z = start.z;
        l.path = vec![start, end];
        l.attrs
            .insert(PIPE_CLASS_ATTR.into(), Value::Text("PN10".into()));
        l
    }

    #[test]
    fn a_run_takes_its_length_over_the_catalogue_pipe_length_rounded_up() {
        let piece = pipe_piece(FROM_CATALOGUE, "6.0");
        assert_eq!(pipes_in_run(&straight_link(30.0), &piece), Ok(5));
        assert_eq!(pipes_in_run(&straight_link(30.5), &piece), Ok(6));
        assert_eq!(pipes_in_run(&straight_link(2.0), &piece), Ok(1));
        let rows = link_rows(&straight_link(30.5), &piece);
        assert_eq!(
            rows.iter().map(|r| r.quantity).collect::<Vec<_>>(),
            vec![Some(6.0), Some(6.0)]
        );
        assert!(rows.iter().all(|r| r.class.as_deref() == Some("PN10")));
    }

    #[test]
    fn without_the_catalogue_pipe_length_the_count_is_unknown_and_says_why() {
        let piece = pipe_piece("sin especificación de fabricante", r#"{"pvc":6.0}"#);
        let why = pipes_in_run(&straight_link(30.0), &piece).unwrap_err();
        assert!(why.contains("el número de tubos no consta"), "{why}");
        let rows = link_rows(&straight_link(30.0), &piece);
        assert!(
            rows.iter()
                .all(|r| r.quantity.is_none() && r.reason.as_deref() == Some(why.as_str()))
        );
        let unreadable = pipe_piece(FROM_CATALOGUE, "0");
        assert!(pipes_in_run(&straight_link(30.0), &unreadable).is_err());
    }

    fn manhole_piece() -> Entrada {
        let mut piece = pipe_piece(FROM_CATALOGUE, "6.0");
        piece.id = "saneamiento.pozo.inspeccion-abc".into();
        piece.familia = "saneamiento.pozo".into();
        piece.despiece = vec![
            row("losa_fondo", Some(0.25), "m3"),
            row("tapa", Some(1.0), "u"),
            row("anillos", None, "u"),
            // Named like the pipe barrel, in the same material and unit: only the description tells them apart.
            Component {
                description: "cuerpo del pozo".into(),
                ..row("cuerpo", Some(1.0), "u")
            },
        ];
        piece
    }

    #[test]
    fn the_bill_of_the_chain_is_the_sum_of_its_pieces() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let manhole = manhole_piece();
        let pipe = pipe_piece(FROM_CATALOGUE, "6.0");
        let nodes: Vec<usize> = (0..p.nodes.len())
            .filter(|&i| !p.nodes[i].deleted)
            .take(3)
            .collect();
        for &i in &nodes {
            p.nodes[i].modelo = Some(manhole.id.clone());
        }
        let links: Vec<usize> = (0..p.links.len())
            .filter(|&i| !p.links[i].deleted)
            .take(4)
            .collect();
        for &i in &links {
            p.links[i].modelo = Some(pipe.id.clone());
        }
        // One more run of the same pipe drawn without the catalogue: its count is unknown.
        let mut generic = pipe_piece("sin especificación de fabricante", "{}");
        generic.id = "saneamiento.tuberia-generica".into();
        let unknown_run = (0..p.links.len())
            .filter(|&i| !p.links[i].deleted)
            .nth(4)
            .unwrap();
        p.links[unknown_run].modelo = Some(generic.id.clone());
        let bib = Biblioteca {
            schema: "redes.biblioteca.proyecto/1".into(),
            piezas: vec![manhole, pipe.clone(), generic],
        };
        let bill = project_bill(&p, Some(&bib));

        assert_eq!(bill.objects.len(), nodes.len() + links.len() + 1);
        let live = p.nodes.iter().filter(|n| !n.deleted).count()
            + p.links.iter().filter(|l| !l.deleted).count();
        assert_eq!(bill.objects.len() + bill.without_breakdown.len(), live);
        assert!(
            bill.without_breakdown
                .iter()
                .all(|(_, why)| why.contains("sin pieza horneada"))
        );

        let slab = bill.rows.iter().find(|r| r.name == "losa_fondo").unwrap();
        assert!((slab.quantity.unwrap() - 0.75).abs() < 1e-9);
        assert_eq!(slab.objects, 3);
        let rings = bill.rows.iter().find(|r| r.name == "anillos").unwrap();
        assert_eq!((rings.quantity, rings.objects), (None, 3));
        assert_eq!(rings.reasons, BTreeSet::from(["no consta".to_string()]));
        let barrel_lines: Vec<&BillRow> = bill
            .rows
            .iter()
            .filter(|r| r.name == "cuerpo" && r.description == "cuerpo")
            .collect();
        assert_eq!(
            barrel_lines.len(),
            2,
            "a known and an unknown count never share a line"
        );
        assert!(
            barrel_lines
                .iter()
                .any(|r| r.quantity.is_none() && r.objects == 1)
        );

        // Every line adds up the rows of its objects and joints (D113); nothing is lost or
        // counted twice.
        let mut listed = 0;
        for line in &bill.rows {
            let rows: Vec<&Component> = bill
                .objects
                .iter()
                .flat_map(|(_, rows)| rows)
                .chain(bill.joints.iter().flat_map(|j| &j.rows))
                .filter(|r| {
                    r.name == line.name
                        && r.description == line.description
                        && r.material == line.material
                        && r.dn_mm == line.dn_mm
                        && r.class == line.class
                        && r.quantity.is_some() == line.quantity.is_some()
                })
                .collect();
            assert_eq!(rows.len(), line.objects, "{}", line.name);
            listed += rows.len();
            if let Some(q) = line.quantity {
                let summed: f64 = rows.iter().filter_map(|r| r.quantity).sum();
                assert!((q - summed).abs() < 1e-9, "{}: {q} vs {summed}", line.name);
            }
        }
        let rows_of_objects: usize = bill.objects.iter().map(|(_, rows)| rows.len()).sum();
        let rows_of_joints: usize = bill.joints.iter().map(|j| j.rows.len()).sum();
        assert!(rows_of_joints > 0, "the chain's valves have flanged joints");
        assert_eq!(listed, rows_of_objects + rows_of_joints);
        let pipes: f64 = links
            .iter()
            .map(|&i| f64::from(pipes_in_run(&p.links[i], &pipe).unwrap()))
            .sum();
        let barrels: f64 = bill
            .rows
            .iter()
            .filter(|r| r.name == "cuerpo" && r.description == "cuerpo")
            .filter_map(|r| r.quantity)
            .sum();
        assert!((barrels - pipes).abs() < 1e-9, "{barrels} vs {pipes}");

        let csv = bill_csv(&bill);
        assert!(csv.starts_with('\u{feff}'));
        assert!(
            csv.lines()
                .next()
                .unwrap()
                .ends_with("objetos;fuente;motivo;peso_t;densidad;motivo_peso")
        );
        assert!(
            csv.lines()
                .any(|l| l.starts_with("anillos;") && l.contains(";u;—;3;")),
            "{csv}"
        );
        assert!(!csv.to_lowercase().contains("precio"));
    }

    fn pvc_catalogue(density: Option<crate::catalogue::MaterialDensity>) -> AssignedCatalogue {
        let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../demo/catalogos/pvc-plastigama-presion-ec.catalogo.json");
        let mut catalogo =
            crate::catalogue::parse_catalogue(&std::fs::read_to_string(path).unwrap()).unwrap();
        catalogo.density = density;
        AssignedCatalogue {
            red: crate::catalogue::Network::Agua,
            asignacion: crate::catalogue::Assignment::Red,
            archivo: "pvc.catalogo.json".into(),
            catalogo,
        }
    }

    fn test_density() -> crate::catalogue::MaterialDensity {
        crate::catalogue::MaterialDensity {
            value: 1400.0,
            unit: crate::catalogue::DensityUnit::KilogramsPerCubicMetre,
            reference: "ficha de prueba, p. 2".into(),
        }
    }

    /// TB-003 of the chain as a PVC run of 30.5 m drawn with a piece baked from `catalogue`.
    fn pvc_run(catalogue: AssignedCatalogue) -> (Project, Biblioteca, String) {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let mut piece = pipe_piece(FROM_CATALOGUE, "6.0");
        piece.extras.insert(
            SPEC_EXTRA.into(),
            format!("{}; ficha; tabla 1", catalogue.catalogo.source_prefix()),
        );
        piece.despiece = vec![
            Component {
                material: Some("PVC".into()),
                ..row("pared", Some(0.01), "m3")
            },
            Component {
                material: Some("caucho".into()),
                ..row("junta", Some(0.001), "m3")
            },
            Component {
                material: Some("PVC".into()),
                ..row("cuerpo", Some(1.0), "u")
            },
        ];
        p.catalogos = vec![catalogue];
        let code = "TB-003".to_string();
        let start = p.link_by_code(&code).unwrap().path[0];
        let l = p.links.iter_mut().find(|l| l.code == code).unwrap();
        l.attrs.insert("material".into(), Value::Text("PVC".into()));
        let mut end = start;
        end.x += 30.5;
        l.path = vec![start, end];
        l.sin_dato.clear();
        l.modelo = Some(piece.id.clone());
        let bib = Biblioteca {
            schema: "redes.biblioteca.proyecto/1".into(),
            piezas: vec![piece],
        };
        (p, bib, code)
    }

    /// F15-11c: a component of the catalogue's material is weighed with the catalogue's density
    /// and names the catalogue; another material, or a catalogue without density, stays `—`.
    #[test]
    fn a_component_of_the_catalogue_material_is_weighed_with_the_catalogue_density() {
        let (p, bib, code) = pvc_run(pvc_catalogue(Some(test_density())));
        let rows = object_breakdown(&p, Some(&bib), &code).unwrap().unwrap();
        let wall = rows.iter().find(|r| r.name == "pared").unwrap();
        let density = wall.density.as_ref().unwrap();
        assert!(
            density.fuente.starts_with("catálogo Plastigama")
                && density.fuente.ends_with("ficha de prueba, p. 2"),
            "{density:?}"
        );
        let w = wall.weight().unwrap().unwrap();
        assert!(
            (w.tonnes - 0.06 * 1.4).abs() < 1e-9,
            "6 pipes × 0.01 m³: {w:?}"
        );
        let joint = rows.iter().find(|r| r.name == "junta").unwrap();
        assert_eq!(
            joint.weight(),
            Some(Err(crate::cantidades::NO_DECLARED_DENSITY))
        );
        let barrel = rows.iter().find(|r| r.name == "cuerpo").unwrap();
        assert!(barrel.density.is_some() && barrel.weight().is_none());

        let bill = project_bill(&p, Some(&bib));
        let line = bill.rows.iter().find(|r| r.name == "pared").unwrap();
        let weight = line.weight.as_ref().unwrap();
        assert!((weight.tonnes.unwrap() - 0.084).abs() < 1e-9);
        assert_eq!(weight.densities.len(), 1);
        assert!(
            weight
                .densities
                .iter()
                .all(|d| d.starts_with("1400 kg/m3 (catálogo"))
        );
        let joints = bill.rows.iter().find(|r| r.name == "junta").unwrap();
        assert_eq!(joints.weight.as_ref().unwrap().tonnes, None);
        let csv = bill_csv(&bill);
        assert!(
            csv.lines()
                .any(|l| l.starts_with("pared;") && l.contains(";0.084;1400 kg/m3 (catálogo")),
            "{csv}"
        );
        assert!(
            csv.lines().any(|l| l.starts_with("junta;")
                && l.ends_with(";—;;sin densidad declarada con fuente (D26)")),
            "{csv}"
        );

        let (p, bib, code) = pvc_run(pvc_catalogue(None));
        let rows = object_breakdown(&p, Some(&bib), &code).unwrap().unwrap();
        assert!(rows.iter().all(|r| r.density.is_none()));
        let wall = rows.iter().find(|r| r.name == "pared").unwrap();
        assert_eq!(
            wall.weight(),
            Some(Err(crate::cantidades::NO_DECLARED_DENSITY))
        );
    }

    /// A piece baked without the catalogue, or from another one, does not take its density.
    #[test]
    fn a_piece_not_drawn_from_the_catalogue_keeps_its_own_density() {
        let (p, mut bib, code) = pvc_run(pvc_catalogue(Some(test_density())));
        let own = Dato {
            valor: 1.38,
            unidad: "t/m3".into(),
            fuente: "ficha propia".into(),
        };
        let piece = &mut bib.piezas[0];
        piece.despiece[0].density = Some(own.clone());
        piece
            .extras
            .insert(SPEC_EXTRA.into(), "catálogo Otro · línea; ficha; t".into());
        let rows = object_breakdown(&p, Some(&bib), &code).unwrap().unwrap();
        assert_eq!(rows[0].density.as_ref(), Some(&own));
        bib.piezas[0].extras.remove(SPEC_EXTRA);
        let rows = object_breakdown(&p, Some(&bib), &code).unwrap().unwrap();
        assert_eq!(rows[0].density.as_ref(), Some(&own));
        assert!(rows[1].density.is_none());
        // Drawn from the catalogue, the manufacturer's datum goes first (D40).
        bib.piezas[0].extras.insert(
            SPEC_EXTRA.into(),
            format!("{}; x", p.catalogos[0].catalogo.source_prefix()),
        );
        let rows = object_breakdown(&p, Some(&bib), &code).unwrap().unwrap();
        assert!(
            rows[0]
                .density
                .as_ref()
                .unwrap()
                .fuente
                .starts_with("catálogo Plastigama")
        );
    }

    #[test]
    fn a_recipe_row_with_a_density_is_refused() {
        let mut slab = row("losa_fondo", Some(0.45), "m3");
        slab.density = Some(Dato {
            valor: 2.4,
            unidad: "t/m3".into(),
            fuente: "receta".into(),
        });
        let rows = [slab, row("tapa", Some(1.0), "u"), row("anillos", None, "u")];
        assert_eq!(
            breakdown_problems(&rows, &manhole_contract()),
            vec![format!("losa_fondo: {RECIPE_DENSITY}")]
        );
    }

    #[test]
    fn a_piece_without_breakdown_or_missing_from_the_library_is_said() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let code = p.nodes[0].code.clone();
        p.nodes[0].modelo = Some("no-existe".into());
        let why = object_breakdown(&p, None, &code).unwrap().unwrap_err();
        assert!(why.contains("no está en la biblioteca"), "{why}");
        let mut bare = manhole_piece();
        bare.id = "no-existe".into();
        bare.despiece.clear();
        let bib = Biblioteca {
            schema: "redes.biblioteca.proyecto/1".into(),
            piezas: vec![bare],
        };
        let why = object_breakdown(&p, Some(&bib), &code)
            .unwrap()
            .unwrap_err();
        assert!(why.contains("no trae despiece"), "{why}");
        assert!(object_breakdown(&p, Some(&bib), "NO-EXISTE").is_none());
    }

    #[test]
    fn quantities_read_whole_pieces_without_decimals() {
        assert_eq!(quantity_text(Some(17.0)), "17");
        assert_eq!(quantity_text(Some(0.4523)), "0.452");
        assert_eq!(quantity_text(None), SIN_DATO);
    }

    /// Council of 01/12 on F20-15: the stem of the example valve (76 cm³) read «0.000 m³».
    #[test]
    fn a_small_nonzero_volume_never_reads_as_zero() {
        assert_eq!(quantity_text(Some(0.000076)), "0.000076");
        assert_eq!(quantity_text(Some(0.00616)), "0.00616");
        assert_eq!(quantity_text(Some(0.0001234567)), "0.000123");
        assert_eq!(quantity_text(Some(0.0744)), "0.0744");
        assert_eq!(quantity_text(Some(0.4523)), "0.452");
        assert_eq!(quantity_text(Some(2.5)), "2.500");
    }

    fn shape(json: serde_json::Value) -> ParamSource {
        serde_json::from_value(json).unwrap()
    }

    fn shaped_params() -> BTreeMap<String, ParamSource> {
        BTreeMap::from([
            ("origins".to_string(), ParamSource::Origins),
            (
                "cited_m".to_string(),
                shape(serde_json::json!({"desde": "forma", "valor": 0.2, "fuente": "doc"})),
            ),
            (
                "bare_m".to_string(),
                shape(serde_json::json!({"desde": "forma", "valor": 0.1, "sin_fuente": true})),
            ),
            (
                "optional_mm".to_string(),
                shape(
                    serde_json::json!({"desde": "atributo_opcional", "clave": "x",
                    "si_falta": {"desde": "forma", "valor": 600, "sin_fuente": true}}),
                ),
            ),
            (
                "segments".to_string(),
                shape(serde_json::json!({"desde": "forma", "valor": 48, "dibujo": true})),
            ),
            (
                "depth_m".to_string(),
                shape(serde_json::json!({"desde": "tapa_menos_solera"})),
            ),
        ])
    }

    /// D31 (RD-M7): `forma` names shapes whose origin the set lists, on a component the recipe
    /// quantifies.
    #[test]
    fn a_shape_list_names_only_sourced_shapes_of_a_recipe_component() {
        let params = shaped_params();
        let good = Contract::from([(
            "tapa".to_string(),
            item(
                serde_json::json!({"medida": "piezas", "descripcion": "tapa",
                "fuente": ["diseño", "receta"], "forma": ["cited_m", "bare_m", "optional_mm"]}),
            ),
        )]);
        assert!(contract_problems(&good, &params).is_empty());
        let bad = Contract::from([(
            "tapa".to_string(),
            item(
                serde_json::json!({"medida": "piezas", "descripcion": "tapa",
                "fuente": ["diseño"], "forma": ["segments", "depth_m", "nada"]}),
            ),
        )]);
        assert_eq!(
            contract_problems(&bad, &params),
            vec![
                "tapa: forma sin la fuente receta",
                "tapa: forma «segments» no es una forma de la receta con fuente o sin_fuente",
                "tapa: forma «depth_m» no es una forma de la receta con fuente o sin_fuente",
                "tapa: forma «nada» no es una forma de la receta con fuente o sin_fuente",
            ]
        );
        let mut without_origins = params.clone();
        without_origins.remove("origins");
        assert_eq!(
            contract_problems(&good, &without_origins),
            vec!["tapa: forma sin parámetro origenes"]
        );
    }

    /// RD-M7c: a recipe that lists where its shapes come from names them on every component it
    /// measures; one without `forma` would read «fuente: receta» even when its shapes are cited.
    #[test]
    fn a_measured_recipe_component_without_its_shapes_is_refused() {
        let params = shaped_params();
        let unnamed = Contract::from([
            (
                "tapa".to_string(),
                item(
                    serde_json::json!({"medida": "piezas", "descripcion": "tapa",
                    "fuente": ["diseño", "receta"]}),
                ),
            ),
            (
                "agua".to_string(),
                item(
                    serde_json::json!({"medida": "no_se_cuenta", "descripcion": "agua",
                    "fuente": ["receta"], "motivo": "no es material"}),
                ),
            ),
        ]);
        assert_eq!(
            contract_problems(&unnamed, &params),
            vec!["tapa: fuente receta sin forma (RD-M7c: nombra las formas que fijan su medida)"]
        );
        let mut without_origins = params.clone();
        without_origins.remove("origins");
        assert!(contract_problems(&unnamed, &without_origins).is_empty());
    }

    fn origins(pairs: &[(&str, &str)]) -> serde_json::Map<String, serde_json::Value> {
        pairs
            .iter()
            .map(|(k, v)| (k.to_string(), serde_json::Value::from(*v)))
            .collect()
    }

    fn sourced_row(name: &str, source: &str) -> Component {
        let mut r = row(name, Some(1.0), "u");
        r.source = Some(source.into());
        r
    }

    fn cited(rows: Vec<Component>, contract: &Contract, o: &[(&str, &str)]) -> Vec<String> {
        let mut rows = rows;
        cite_recipe_shapes(&mut rows, contract, Some(&origins(o)));
        rows.into_iter().map(|r| r.source.unwrap()).collect()
    }

    /// D31 (RD-M7): a measure of the recipe with a standard reads «receta según» its documents
    /// (without what each says); one without reads «fuente: receta»; the design stays the design.
    #[test]
    fn a_row_cites_the_standards_of_its_shapes_and_says_fuente_receta_for_the_rest() {
        use crate::bake::{ORIGIN_DESIGN, ORIGIN_RECIPE_CITED, ORIGIN_RECIPE_UNSOURCED};
        let contract = Contract::from([
            (
                "tapa".to_string(),
                item(
                    serde_json::json!({"medida": "piezas", "descripcion": "tapa",
                    "fuente": ["diseño", "receta"], "forma": ["a_m", "b_m"]}),
                ),
            ),
            (
                "marco".to_string(),
                item(
                    serde_json::json!({"medida": "piezas", "descripcion": "marco",
                    "fuente": ["receta"]}),
                ),
            ),
        ]);
        let norm_a = format!("{ORIGIN_RECIPE_CITED}Norma A, §5.2: abertura; Norma B, p. 1: tapa");
        let other = format!("{ORIGIN_RECIPE_CITED}Norma A, §5.2: otra cosa");
        assert_eq!(
            cited(
                vec![sourced_row("tapa", "diseño + receta")],
                &contract,
                &[("a_m", &norm_a), ("b_m", &other)]
            ),
            vec!["diseño + receta según Norma A, §5.2; Norma B, p. 1"]
        );
        assert_eq!(
            cited(
                vec![sourced_row("tapa", "diseño + receta")],
                &contract,
                &[("a_m", &norm_a), ("b_m", ORIGIN_RECIPE_UNSOURCED)]
            ),
            vec!["diseño + receta según Norma A, §5.2; Norma B, p. 1 + fuente: receta"]
        );
        assert_eq!(
            cited(
                vec![sourced_row("tapa", "diseño + receta")],
                &contract,
                &[("a_m", ORIGIN_DESIGN), ("b_m", ORIGIN_DESIGN)]
            ),
            vec!["diseño"]
        );
        // A shape the set does not list is not taken as cited.
        assert_eq!(
            cited(
                vec![sourced_row("tapa", "receta")],
                &contract,
                &[("a_m", &norm_a)]
            ),
            vec!["receta según Norma A, §5.2; Norma B, p. 1 + fuente: receta"]
        );
        // Without a list of shapes the recipe's measures have no standard.
        assert_eq!(
            cited(vec![sourced_row("marco", "receta")], &contract, &[]),
            vec![RECIPE_UNSOURCED_LABEL]
        );
        // Only the bare `receta` term: the catalogue's and the design's stay as they are.
        assert_eq!(
            cited(
                vec![sourced_row("marco", "diseño + receta (sin catálogo)")],
                &contract,
                &[]
            ),
            vec!["diseño + receta (sin catálogo)"]
        );
        let mut missing = row("tapa", None, "u");
        missing.source = None;
        let mut rows = vec![missing];
        cite_recipe_shapes(&mut rows, &contract, None);
        assert_eq!(rows[0].source, None);
    }
}
