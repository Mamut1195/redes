//! Parametric families baked by Blender (D14, D15, D16).
//!
//! A family recipe is a Blender script `X.py` plus its contract `X.receta.json`, which says where
//! each parameter comes from: a project attribute, the rim-to-invert height, or a fixed shape
//! value of the recipe. This module resolves the parameters of an object, refuses to fill in the
//! missing ones, and names the cached `.glb` after the recipe and the parameters, so the same
//! inputs never bake twice. Running Blender is the CLI's job (`redes biblioteca hornear`).

use crate::error::RedesError;
use crate::redes_err;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use serde::Deserialize;
use serde_json::Value as Json;

use crate::biblioteca::{self, Entrada};
use crate::catalogue::{self, Entry, FittingType, Gap, Measure, NO_MANUFACTURER_SPEC};
use crate::families::Value;
use crate::model::{COTA_SOLERA, COTA_TAPA, DIAMETRO_NOMINAL, Dato, Link, Node, Project};
use crate::zone::Member;

pub const RECIPE_SCHEMA: &str = "redes.receta/1";
pub const RECIPE_SUFFIX: &str = ".receta.json";
/// Shared Blender driver every recipe imports; it is part of the cache key.
pub const DRIVER_FILE: &str = "redes_bake.py";
/// Cache folder, relative to the library folder (next to `biblioteca.json`).
pub const CACHE_DIR: &str = "biblioteca/horneado";
const KEY_DOMAIN: &[u8] = b"redes.horneado/1";
const KEY_HEX_LEN: usize = 32;

/// Prefix of the `extras` the manifest keeps for a baked piece.
pub const EXTRAS_PREFIX: &str = "horneado.";
/// Recipe parameter that carries the DN of a pipe piece, recorded in its manifest entry.
pub const PIPE_DN_PARAM: &str = "dn_mm";

/// Where a recipe parameter comes from.
#[derive(Clone, Debug, PartialEq, Deserialize)]
#[serde(tag = "desde")]
pub enum ParamSource {
    /// An attribute of the object, as imported.
    #[serde(rename = "atributo")]
    Attribute {
        #[serde(rename = "clave")]
        key: String,
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
    },
    /// A measure the designer adapts to the site (D20): the object's attribute when the design
    /// gives it; without it, the recipe's shape or no value, and [`ParamSource::Origins`] says so.
    #[serde(rename = "atributo_opcional")]
    OptionalAttribute {
        #[serde(rename = "clave")]
        key: String,
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
        /// `forma` or `sin_dato`: never another datum of the object.
        #[serde(rename = "si_falta")]
        when_missing: Box<ParamSource>,
    },
    /// Where each [`ParamSource::OptionalAttribute`] of the set came from, by parameter:
    /// [`ORIGIN_DESIGN`], [`ORIGIN_RECIPE`] or [`ORIGIN_NONE`], for the manifest and the viewer.
    #[serde(rename = "origenes")]
    Origins,
    /// Rim elevation minus invert elevation; both must come from the source.
    #[serde(rename = "tapa_menos_solera")]
    RimMinusInvert {
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
    },
    /// Rim minus invert of an object that declares the attribute `clave` (a valve box, F20-04):
    /// only what the design asks to draw down to the ground needs the depth, so an object without
    /// it stays the same piece at any depth. Without the attribute or the rim the value is `null`
    /// and [`ParamSource::Origins`] says the design left it out.
    #[serde(rename = "tapa_menos_solera_si")]
    RimMinusInvertIfDeclared {
        #[serde(rename = "clave")]
        key: String,
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
    },
    /// An elevation attribute minus the object's invert, both from the source: structures draw
    /// their levels (crest, sill, bottom, water) in the frame the viewer places at the invert, and
    /// the same structure at another elevation is the same piece
    /// (docs/familias/F17-06-captacion.md).
    #[serde(rename = "menos_solera")]
    AttributeMinusInvert {
        #[serde(rename = "clave")]
        key: String,
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
    },
    /// The pipes that reach the object: name, direction and invert of each one, from the links
    /// that carry those data (docs/17, section F17-03). A pipe without them has no anchor.
    #[serde(rename = "conexiones")]
    Connections,
    /// The nominal diameter of a link (mm), when the source brought it.
    #[serde(rename = "dn")]
    NominalDiameter {
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
    },
    /// The bore a link is drawn with (m): its declared inner diameter or, without one, its DN,
    /// the same rule as [`Link::diametro_interior_m`], so the baked pipe and its axis agree.
    #[serde(rename = "diametro_interior_o_dn")]
    DrawingBore {
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
    },
    /// `agua` or `saneamiento`, from the object's family.
    #[serde(rename = "sistema")]
    System,
    /// The object's subtype, for a recipe that draws several (`subtipos`).
    #[serde(rename = "subtipo")]
    Subtype,
    /// The ports of a fitting in its own frame (docs/familias/F17-05): one per pipe that reaches
    /// it, with the direction relative to the reference port and the pipe's DN. The frame turns
    /// with the pipes, so equal fittings share one piece wherever they point.
    #[serde(rename = "puertos")]
    Ports {
        /// How many ports each subtype has; another count is missing data, not a guess.
        #[serde(rename = "por_subtipo")]
        count_by_subtype: BTreeMap<String, usize>,
        /// Angles are drawn to this step (degrees), so a bend of 44.97° shares the 45° piece.
        #[serde(rename = "paso_angulo_deg")]
        angle_step_deg: f64,
        /// Every pipe must declare its DN (the piece is drawn with it).
        #[serde(rename = "con_dn", default)]
        require_dn: bool,
        /// The piece is straight (a valve, a reducer): the far port is drawn on the run, so a
        /// pipe that leaves at an angle does not make another piece.
        #[serde(rename = "recto", default)]
        straight: bool,
        /// A straight piece that may end a line (an in-line valve): with one pipe, the far port
        /// is its free flange on the run. The pipe alone fixes the frame, so nothing is guessed.
        #[serde(rename = "extremo_libre", default)]
        free_far_end: bool,
        /// A three-port piece whose two pipes make a straight run (a tee short of its branch
        /// pipe): the branch is drawn as an open outlet at this azimuth of the frame. The plan
        /// does not say which side it faces, so the contract fixes it as a drawing convention.
        #[serde(rename = "ramal_libre_deg", default)]
        free_branch_deg: Option<f64>,
    },
    /// A drawing detail fixed by the recipe (cone height, segments…). Never becomes a `Dato`.
    #[serde(rename = "forma")]
    Shape {
        #[serde(rename = "valor")]
        value: Json,
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
        /// No source gives this value (council of 30/11 on F20-02): the set lists it in
        /// [`ParamSource::Origins`] as [`ORIGIN_RECIPE_UNSOURCED`], so the viewer shows it amber.
        #[serde(rename = "sin_fuente", default)]
        unsourced: bool,
        /// The document that gives this value (council of 01/12 on F20-04): the set lists it in
        /// [`ParamSource::Origins`] with [`ORIGIN_RECIPE_CITED`], so the viewer cites it.
        #[serde(rename = "fuente", default)]
        cited: Option<String>,
        /// The value is a table by this attribute of the object (the pipe's material), as the
        /// recipe looks it up: the object's key, or [`SHAPE_TABLE_OTHER`] when the table lacks it.
        #[serde(rename = "tabla_por", default)]
        table_by: Option<String>,
        /// Keys of that table no source gives (council of 30/11 on F20-03): only the objects that
        /// fall on one are listed as [`ORIGIN_RECIPE_UNSOURCED`].
        #[serde(rename = "sin_fuente_en", default)]
        unsourced_keys: Vec<String>,
        /// The document that gives each key of that table (council of 01/12 on F20-05): an
        /// object that falls on one is listed with [`ORIGIN_RECIPE_CITED`] and that document.
        #[serde(rename = "fuente_en", default)]
        cited_keys: BTreeMap<String, String>,
        /// A drawing resolution (segments around a circle, the water sheet), not a measure of
        /// the work: it needs no source and is never listed in [`ParamSource::Origins`].
        #[serde(rename = "dibujo", default)]
        drawing: bool,
    },
    /// A measure of the manufacturer's catalogue the network uses (D22, F20-00c): the row of the
    /// object's network, material, DN and class. Without a row, or when the row declares the
    /// value `no_publicado`/`no_aplica`, the recipe draws with its fallback and says so.
    #[serde(rename = "catalogo")]
    Catalogue {
        #[serde(rename = "campo")]
        field: CatalogueField,
        #[serde(rename = "unidad", default)]
        unit: Option<String>,
        /// Values the recipe can draw (a joint); another published value is treated as a gap.
        #[serde(rename = "valores", default)]
        drawable: Vec<String>,
        #[serde(rename = "sin_catalogo")]
        without_entry: Box<ParamSource>,
        #[serde(rename = "si_no_publica")]
        when_gap: Box<ParamSource>,
    },
    /// No value (`null`): the recipe draws without it, from the values it does have.
    #[serde(rename = "sin_dato")]
    NoValue,
    /// Where every catalogue parameter came from, for the manifest, the `.blend` and the viewer.
    #[serde(rename = "especificacion")]
    Specification,
}

impl ParamSource {
    /// Whether a set given by hand carries this value: data, not what the recipe fixes or works
    /// out. A catalogue value is given by hand when its fallback without a catalogue is data.
    fn is_given_by_hand(&self) -> bool {
        match self {
            ParamSource::Shape { .. }
            | ParamSource::NoValue
            | ParamSource::Specification
            | ParamSource::Origins => false,
            ParamSource::Catalogue { without_entry, .. } => without_entry.is_given_by_hand(),
            _ => true,
        }
    }

    /// Whether the value depends on where the object is: its depth, a level of its own or the
    /// pipes that reach it with their elevations.
    fn reads_the_site(&self) -> bool {
        matches!(
            self,
            ParamSource::RimMinusInvert { .. }
                | ParamSource::RimMinusInvertIfDeclared { .. }
                | ParamSource::AttributeMinusInvert { .. }
                | ParamSource::Connections
        )
    }
}

/// Origin of an optional attribute the design gives.
pub const ORIGIN_DESIGN: &str = "diseño";
/// Origin of an optional attribute the design leaves out and the recipe's shape stands in for.
pub const ORIGIN_RECIPE: &str = "forma de la receta";
/// Origin of an optional attribute the design leaves out and the recipe draws without.
pub const ORIGIN_NONE: &str = "sin dato del diseño";
/// Origin of a shape of the recipe that no source gives (`sin_fuente`), alone or standing in for
/// an optional attribute the design leaves out.
pub const ORIGIN_RECIPE_UNSOURCED: &str = "forma de la receta, sin fuente";
/// Origin of a depth the design gives as rim minus invert (council of 01/12 on F20-04, Q1).
pub const ORIGIN_RIM_MINUS_INVERT: &str = "tapa − solera (dato del diseño)";
/// Start of the origin of a shape of the recipe with its cited source: «… <document>».
pub const ORIGIN_RECIPE_CITED: &str = "forma de la receta, según ";

/// Whether an origin is a datum of the design or a shape a cited document gives: shown plain,
/// not amber.
pub fn origin_is_sourced(origin: &str) -> bool {
    origin == ORIGIN_DESIGN
        || origin == ORIGIN_RIM_MINUS_INVERT
        || origin.starts_with(ORIGIN_RECIPE_CITED)
}
/// Key a shape table by attribute falls back to when it lacks the object's (`build_pipe.py`).
pub const SHAPE_TABLE_OTHER: &str = "otro";
/// Manifest extra with the origins of a piece's optional attributes (JSON object by parameter).
pub const ORIGINS_EXTRA: &str = "horneado.origenes";

/// A field of a catalogue row a recipe can read.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Deserialize)]
pub enum CatalogueField {
    #[serde(rename = "diametro_exterior_mm")]
    OutsideDiameter,
    #[serde(rename = "diametro_interior_mm")]
    InsideDiameter,
    #[serde(rename = "espesor_mm")]
    Wall,
    #[serde(rename = "longitud_m")]
    Length,
    /// The pipe's joint, when the row lists only one.
    #[serde(rename = "junta")]
    Joint,
    #[serde(rename = "angulo_grados")]
    Angle,
    /// Insertion depth of each port of a fitting, by port name.
    #[serde(rename = "insercion_mm")]
    Insertion,
}

impl CatalogueField {
    /// The unit the catalogue writes the field in.
    fn unit(self) -> Option<&'static str> {
        match self {
            CatalogueField::OutsideDiameter
            | CatalogueField::InsideDiameter
            | CatalogueField::Wall
            | CatalogueField::Insertion => Some("mm"),
            CatalogueField::Length => Some("m"),
            CatalogueField::Joint | CatalogueField::Angle => None,
        }
    }

    /// Factor from the catalogue's unit to the recipe's; `None` if they cannot be converted.
    fn factor_to(self, unit: Option<&str>) -> Option<f64> {
        match (self.unit(), unit) {
            (Some("mm"), Some("m")) => Some(1e-3),
            (published, wanted) if published == wanted => Some(1.0),
            _ => None,
        }
    }
}

/// Key of a [`ParamSource::Specification`] value that holds the source line of the whole piece.
pub const SPEC_SOURCE_KEY: &str = "fuente";
/// Manifest extra with the source line of a piece; `…<param>` has the source of each value.
pub const SPEC_EXTRA: &str = "horneado.especificacion";
/// Per-value source of a value the catalogue row gives.
pub const FROM_CATALOGUE: &str = "catálogo";

/// What one catalogue field of the matched row gives: a value in the catalogue's unit, or why not.
#[derive(Clone, Debug, PartialEq)]
enum Published {
    Value(Json),
    Gap(String),
}

/// The catalogue row an object matches, as the recipe reads it, or why it matches none.
type Lookup = Result<CatalogueRow, String>;

#[derive(Clone, Debug, PartialEq)]
struct CatalogueRow {
    source_line: String,
    values: BTreeMap<CatalogueField, Published>,
}

impl CatalogueRow {
    fn of_pipe(entry: &Entry<catalogue::Pipe>) -> CatalogueRow {
        let pipe = entry.row;
        let measure = |m: Measure| match m {
            Measure::Value(v) => Published::Value(Json::from(v)),
            Measure::Gap(g) => Published::Gap(g.key().to_string()),
        };
        let joint = match pipe.joints.as_slice() {
            [one] => Published::Value(Json::from(one.key())),
            many => Published::Gap(format!(
                "varias juntas ({})",
                many.iter().map(|j| j.key()).collect::<Vec<_>>().join(", ")
            )),
        };
        let not_a_pipe_field = Published::Gap(Gap::NotApplicable.key().to_string());
        CatalogueRow {
            source_line: entry.source_line(),
            values: BTreeMap::from([
                (
                    CatalogueField::OutsideDiameter,
                    Published::Value(Json::from(pipe.outside_diameter_mm)),
                ),
                (
                    CatalogueField::InsideDiameter,
                    measure(pipe.inside_diameter_mm),
                ),
                (CatalogueField::Wall, measure(pipe.wall_mm)),
                (CatalogueField::Length, measure(pipe.length_m)),
                (CatalogueField::Joint, joint),
                (CatalogueField::Angle, not_a_pipe_field.clone()),
                (CatalogueField::Insertion, not_a_pipe_field),
            ]),
        }
    }

    /// A fitting row; `ports` are the fitting's ports in its frame, matched to the row's by DN.
    fn of_fitting(entry: &Entry<catalogue::Fitting>, ports: &[Port]) -> CatalogueRow {
        let fitting = entry.row;
        let mut unused: Vec<&catalogue::Port> = fitting.ports.iter().collect();
        let mut insertion = serde_json::Map::new();
        let mut gap = None;
        for q in ports {
            let at = unused
                .iter()
                .position(|r| q.dn_mm.is_some_and(|d| r.dn == f64::from(d)));
            match at.map(|i| unused.remove(i).insertion_mm) {
                Some(Measure::Value(v)) => {
                    insertion.insert(q.name.clone(), Json::from(v));
                }
                Some(Measure::Gap(g)) => gap = gap.or(Some(g.key().to_string())),
                None => gap = gap.or(Some(Gap::NotApplicable.key().to_string())),
            }
        }
        let not_a_fitting_field = Published::Gap(Gap::NotApplicable.key().to_string());
        let mut values = BTreeMap::from([
            (
                CatalogueField::Insertion,
                match gap {
                    Some(g) => Published::Gap(g),
                    None => Published::Value(Json::Object(insertion)),
                },
            ),
            (
                CatalogueField::Angle,
                fitting.angle_deg.map_or(not_a_fitting_field.clone(), |a| {
                    Published::Value(Json::from(a))
                }),
            ),
        ]);
        for field in [
            CatalogueField::OutsideDiameter,
            CatalogueField::InsideDiameter,
            CatalogueField::Wall,
            CatalogueField::Length,
            CatalogueField::Joint,
        ] {
            values.insert(field, not_a_fitting_field.clone());
        }
        CatalogueRow {
            source_line: entry.source_line(),
            values,
        }
    }

    /// The field in the recipe's unit, or the gap that sends the recipe to its fallback.
    fn read(&self, field: CatalogueField, unit: Option<&str>, drawable: &[String]) -> Published {
        let published = self
            .values
            .get(&field)
            .cloned()
            .unwrap_or_else(|| Published::Gap(Gap::NotApplicable.key().to_string()));
        let Published::Value(v) = published else {
            return published;
        };
        if let Some(text) = v.as_str()
            && !drawable.is_empty()
            && !drawable.iter().any(|d| d == text)
        {
            return Published::Gap(format!(
                "{} «{text}» que la receta no dibuja",
                field_label(field)
            ));
        }
        match field.factor_to(unit) {
            Some(k) => Published::Value(scaled(v, k)),
            None => Published::Gap(format!(
                "{} en {} y la receta lo pide en {}",
                field_label(field),
                field.unit().unwrap_or("—"),
                unit.unwrap_or("—")
            )),
        }
    }
}

fn field_label(field: CatalogueField) -> &'static str {
    match field {
        CatalogueField::OutsideDiameter => "diametro_exterior_mm",
        CatalogueField::InsideDiameter => "diametro_interior_mm",
        CatalogueField::Wall => "espesor_mm",
        CatalogueField::Length => "longitud_m",
        CatalogueField::Joint => "junta",
        CatalogueField::Angle => "angulo_grados",
        CatalogueField::Insertion => "insercion_mm",
    }
}

/// A number (or each number of an object) times `k`, rounded to the micrometre so 4.9 mm is
/// 0.0049 m and float noise never changes the key.
fn scaled(v: Json, k: f64) -> Json {
    match v {
        Json::Number(n) if k != 1.0 => n
            .as_f64()
            .map_or(Json::Number(n), |x| Json::from(round_to(x * k, 1e6))),
        Json::Object(map) => {
            Json::Object(map.into_iter().map(|(n, x)| (n, scaled(x, k))).collect())
        }
        other => other,
    }
}

/// The catalogue row of a link: the catalogue assigned to it (F20-00e), its DN and class.
fn link_lookup(p: &Project, link: &Link) -> Lookup {
    let network = catalogue::network_of_link(link)?;
    let material = text_attr(link.get("material")).ok_or("el tramo no declara su material")?;
    let dn = link.dn().ok_or("el tramo no declara su DN")?;
    let class = text_attr(link.get("clase_tuberia"));
    let assigned = catalogue::assigned_catalogue(p, network, &Member::of_link(link), material)?;
    let entry = catalogue::pipe_entry(assigned, dn, class)?;
    Ok(CatalogueRow::of_pipe(&entry))
}

/// The catalogue row of a fitting: the network of its pipes, its material, kind and port DNs, and
/// for an elbow the angle it is drawn with (to the recipe's step).
fn node_lookup(
    p: &Project,
    node: &Node,
    angle_step_deg: Option<f64>,
    rule: PortFrameRule,
) -> Lookup {
    let frame = port_frame(p, node, rule)?;
    let network = catalogue::network_of_node(p, node)?;
    let material = text_attr(node.get("material")).ok_or("el accesorio no declara su material")?;
    let dns = frame
        .ports
        .iter()
        .map(|q| q.dn_mm)
        .collect::<Option<Vec<u32>>>()
        .ok_or("algún tramo del accesorio no declara su DN")?;
    let angle = (node.ty == FittingType::Codo.key())
        .then(|| frame.ports.get(1))
        .flatten()
        .map(|q| drawn_angle(q.azimuth_deg, angle_step_deg.unwrap_or(0.0)).abs());
    let assigned = catalogue::assigned_catalogue(p, network, &Member::of_node(node), material)?;
    let entry = catalogue::fitting_entry(assigned, &node.ty, &dns, angle)?;
    Ok(CatalogueRow::of_fitting(&entry, &frame.ports))
}

fn text_attr(v: Option<&Value>) -> Option<&str> {
    match v {
        Some(Value::Text(t)) if !t.trim().is_empty() => Some(t.as_str()),
        _ => None,
    }
}

#[derive(Clone, Debug, Deserialize)]
pub struct Recipe {
    pub schema: String,
    #[serde(rename = "familia")]
    pub family: String,
    #[serde(rename = "subtipo", default)]
    pub subtype: Option<String>,
    /// More families the recipe draws: one pipe recipe serves water and sewer links.
    #[serde(rename = "otras_familias", default)]
    pub other_families: Vec<String>,
    /// Subtypes one recipe draws when they share their data (gate, butterfly and check valves).
    #[serde(rename = "subtipos", default)]
    pub subtypes: Vec<String>,
    #[serde(rename = "colocacion", default)]
    pub placement: Placement,
    #[serde(rename = "parametros")]
    pub params: BTreeMap<String, ParamSource>,
    /// Python modules next to the script that it imports (`plant_units.py`…). They shape the
    /// geometry as much as the script does, so they are part of the cache key.
    #[serde(rename = "modulos", default)]
    pub modules: Vec<String>,
    /// The components of the piece and how each is quantified (D24); every recipe declares it.
    #[serde(rename = "despiece")]
    pub breakdown: crate::breakdown::Contract,
}

/// How the viewer turns and lifts a baked piece onto its object.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
pub enum Placement {
    /// Turned by the object's `giro`, sat on its invert (the manhole, F17-03).
    #[default]
    #[serde(rename = "objeto")]
    Object,
    /// Turned like its ports' frame and sat on the reference pipe's invert: a fitting on a line.
    #[serde(rename = "puertos")]
    Ports,
    /// Turned like its ports' frame and sat on the object's invert: a hydrant on its branch.
    #[serde(rename = "puertos_en_objeto")]
    PortsOnObject,
}

impl Placement {
    fn extra_value(self) -> Option<&'static str> {
        match self {
            Placement::Object => None,
            Placement::Ports => Some("puertos"),
            Placement::PortsOnObject => Some("puertos_en_objeto"),
        }
    }
}

/// Manifest extra that tells the viewer how to place a piece (absent: [`Placement::Object`]).
pub const PLACEMENT_EXTRA: &str = "horneado.colocacion";

/// Manifest extra with how the port frame of a piece on a line was chosen (F20-13), so the viewer
/// turns it the same way: [`FRAME_HAND_FREE`], or absent for a frame by flow.
pub const FRAME_EXTRA: &str = "horneado.marco";
pub const FRAME_HAND_FREE: &str = "bocas_sin_mano";
/// Manifest extra of a piece that does not depend on its site and lives in the shared library
/// too (F20-13): [`SHARED_VALUE`].
pub const SHARED_EXTRA: &str = "horneado.biblioteca";
pub const SHARED_VALUE: &str = "compartida";
/// Name of a port of a bent piece: its place in the frame, not the way the water runs.
pub const NEUTRAL_PORT: &str = "boca";

/// How the ports of a piece are named and which one is the reference.
///
/// By flow, the reference is the inlet of the run and the ports say whether the water comes in or
/// goes out (`entrada__1`, `salida__2`): a check valve or a reducer needs it. A bent piece on a line
/// (an elbow, a tee) is a catalogue piece that looks the same whichever way the water runs
/// (F20-13): its ports are named by their place (`boca__1`…) and the reference is the end of the
/// run that turns it to the left, so a left and a right 45° elbow are one piece turned. The angle
/// is never changed: a 45° and a 90° elbow stay two pieces.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum PortFrameRule {
    #[default]
    ByFlow,
    HandFree,
}

impl PortFrameRule {
    fn extra_value(self) -> Option<&'static str> {
        match self {
            PortFrameRule::HandFree => Some(FRAME_HAND_FREE),
            PortFrameRule::ByFlow => None,
        }
    }

    /// The rule a manifest entry records; a piece without it was framed by flow.
    pub fn of_piece(piece: &Entrada) -> PortFrameRule {
        match piece.extras.get(FRAME_EXTRA).map(String::as_str) {
            Some(FRAME_HAND_FREE) => PortFrameRule::HandFree,
            _ => PortFrameRule::ByFlow,
        }
    }
}

/// One set of recipe parameters, by recipe name. Sorted, so its JSON is canonical.
pub type ParamSet = BTreeMap<String, Json>;

/// A recipe read from disk with the bytes that decide its geometry.
#[derive(Clone, Debug)]
pub struct LoadedRecipe {
    pub recipe: Recipe,
    pub name: String,
    pub script: PathBuf,
    script_bytes: Vec<u8>,
    driver_bytes: Vec<u8>,
    module_bytes: Vec<Vec<u8>>,
}

impl LoadedRecipe {
    /// Reads `X.receta.json`, its script `X.py` and the shared driver next to them.
    pub fn load(contract: &Path) -> Result<LoadedRecipe, RedesError> {
        LoadedRecipe::load_with(contract, &|path: &Path| {
            std::fs::read(path).map_err(|e| RedesError::io_at(path, &e))
        })
    }

    /// [`LoadedRecipe::load`] with the files read by `read`: the channel reads them through its
    /// `Fuentes` port (F15-14e).
    pub(crate) fn load_with(
        contract: &Path,
        read: &dyn Fn(&Path) -> Result<Vec<u8>, RedesError>,
    ) -> Result<LoadedRecipe, RedesError> {
        let file_name = contract
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or_default();
        let Some(name) = file_name.strip_suffix(RECIPE_SUFFIX) else {
            return Err(redes_err!(
                RecipeInvalid,
                "{} no termina en {RECIPE_SUFFIX}",
                contract.display()
            ));
        };
        let text = String::from_utf8_lossy(&read(contract)?).into_owned();
        let recipe: Recipe = serde_json::from_str(text.trim_start_matches('\u{feff}'))
            .map_err(|e| redes_err!(RecipeInvalid, "{e}"))?;
        if recipe.schema != RECIPE_SCHEMA {
            return Err(redes_err!(
                RecipeInvalid,
                "esquema {} (se espera {RECIPE_SCHEMA})",
                recipe.schema
            ));
        }
        let problems = crate::breakdown::contract_problems(&recipe.breakdown, &recipe.params);
        if !problems.is_empty() {
            return Err(redes_err!(
                RecipeInvalid,
                "despiece: {}",
                problems.join("; ")
            ));
        }
        let problems = optional_attribute_problems(&recipe.params);
        if !problems.is_empty() {
            return Err(redes_err!(RecipeInvalid, "{}", problems.join("; ")));
        }
        let dir = contract.parent().unwrap_or(Path::new("."));
        let script = dir.join(format!("{name}.py"));
        let module_bytes = recipe
            .modules
            .iter()
            .map(|m| read(&dir.join(m)))
            .collect::<Result<Vec<_>, _>>()?;
        Ok(LoadedRecipe {
            script_bytes: read(&script)?,
            driver_bytes: read(&dir.join(DRIVER_FILE))?,
            module_bytes,
            script,
            name: name.to_string(),
            recipe,
        })
    }

    pub fn key(&self, params: &ParamSet) -> String {
        let mut sources = vec![self.script_bytes.as_slice()];
        sources.extend(self.module_bytes.iter().map(Vec::as_slice));
        key_of_sources(&self.driver_bytes, &sources, params)
    }

    /// Manifest id of a baked piece: readable family prefix plus the start of the key.
    pub fn piece_id(&self, key: &str) -> String {
        format!("{}-{}", self.id_prefix(), &key[..12])
    }

    /// Prefix shared by every piece this recipe bakes, to find the stale ones.
    pub fn id_prefix(&self) -> String {
        match &self.recipe.subtype {
            Some(s) => format!("{}.{s}", self.recipe.family),
            None => self.recipe.family.clone(),
        }
    }
}

impl Recipe {
    /// Whether the recipe draws this object.
    pub fn applies_to(&self, node: &Node) -> bool {
        !node.deleted && self.draws(&node.family, &node.ty)
    }

    /// Whether the recipe draws this link.
    pub fn applies_to_link(&self, link: &Link) -> bool {
        !link.deleted && self.draws(&link.family, &link.ty)
    }

    fn draws(&self, family: &str, ty: &str) -> bool {
        (family == self.family || self.other_families.iter().any(|f| f == family))
            && self.subtype.as_deref().is_none_or(|s| ty == s)
            && (self.subtypes.is_empty() || self.subtypes.iter().any(|s| s == ty))
    }

    /// Parameters of an object, or the project data it lacks (D16: nothing is filled in).
    pub fn params_for_node(&self, p: &Project, node: &Node) -> Result<ParamSet, Vec<String>> {
        let lookup = self.reads_catalogue().then(|| self.node_lookup(p, node));
        let rule = self.port_frame_rule();
        let on_a_line = self.placement == Placement::Ports;
        self.resolve(lookup.as_ref(), |source| match source {
            ParamSource::Attribute { key, unit } => attribute(
                node.falta(key),
                node.get(key),
                node.datos.get(key),
                unit.as_deref(),
            )
            .map(|v| {
                if on_a_line {
                    as_written_by_any_project(key, v)
                } else {
                    v
                }
            })
            .ok_or_else(|| key.clone()),
            ParamSource::RimMinusInvert { .. } => rim_minus_invert(node),
            ParamSource::RimMinusInvertIfDeclared { key, .. } => {
                attribute(node.falta(key), node.get(key), node.datos.get(key), None)
                    .ok_or_else(|| key.clone())
                    .and_then(|_| rim_minus_invert(node))
            }
            ParamSource::AttributeMinusInvert { key, unit } => {
                attribute_minus_invert(node, key, unit.as_deref())
            }
            ParamSource::Connections => Ok(node_connections(p, node).to_json()),
            ParamSource::Subtype => Ok(Json::from(node.ty.clone())),
            ParamSource::Ports {
                count_by_subtype,
                angle_step_deg,
                require_dn,
                straight,
                free_far_end,
                free_branch_deg,
            } => {
                let wanted = count_by_subtype.get(&node.ty).copied();
                let step = (!*straight).then_some(*angle_step_deg);
                let free_end = *straight && *free_far_end;
                ports_param(
                    p,
                    node,
                    PortsWanted {
                        count: wanted,
                        step_deg: step,
                        require_dn: *require_dn,
                        free_far_end: free_end,
                        free_branch_deg: *free_branch_deg,
                    },
                    rule,
                )
                .map_err(|why| format!("{PORTS_MISSING} ({why})"))
            }
            ParamSource::NominalDiameter { .. } | ParamSource::DrawingBore { .. } => {
                Err(DIAMETRO_NOMINAL.to_string())
            }
            ParamSource::System => Ok(Json::from(system_of(&node.family))),
            ParamSource::Shape { .. }
            | ParamSource::OptionalAttribute { .. }
            | ParamSource::Origins
            | ParamSource::Catalogue { .. }
            | ParamSource::NoValue
            | ParamSource::Specification => Err(FALLBACK_NOT_A_DATUM.to_string()),
        })
    }

    /// Parameters of a link, or the data it lacks (D16: nothing is filled in).
    pub fn params_for_link(&self, p: &Project, link: &Link) -> Result<ParamSet, Vec<String>> {
        let lookup = self.reads_catalogue().then(|| link_lookup(p, link));
        self.resolve(lookup.as_ref(), |source| match source {
            ParamSource::Attribute { key, unit } => attribute(
                link.falta(key),
                link.get(key),
                link.datos.get(key),
                unit.as_deref(),
            )
            .ok_or_else(|| key.clone()),
            ParamSource::NominalDiameter { .. } => link
                .dn()
                .map(Json::from)
                .ok_or_else(|| DIAMETRO_NOMINAL.to_string()),
            ParamSource::DrawingBore { .. } => drawing_bore(link),
            ParamSource::System => Ok(Json::from(system_of(&link.family))),
            ParamSource::RimMinusInvert { .. } | ParamSource::RimMinusInvertIfDeclared { .. } => {
                Err(COTA_TAPA.to_string())
            }
            ParamSource::AttributeMinusInvert { .. } => Err(COTA_SOLERA.to_string()),
            ParamSource::Connections => Ok(Connections::default().to_json()),
            ParamSource::Subtype => Ok(Json::from(link.ty.clone())),
            ParamSource::Ports { .. } => Err(PORTS_MISSING.to_string()),
            ParamSource::Shape { .. }
            | ParamSource::OptionalAttribute { .. }
            | ParamSource::Origins
            | ParamSource::Catalogue { .. }
            | ParamSource::NoValue
            | ParamSource::Specification => Err(FALLBACK_NOT_A_DATUM.to_string()),
        })
    }

    /// Whether the recipe reads the manufacturer's catalogue (D22).
    pub fn reads_catalogue(&self) -> bool {
        self.params.values().any(|s| {
            matches!(
                s,
                ParamSource::Catalogue { .. } | ParamSource::Specification
            )
        })
    }

    /// The source line of the catalogue row a link is drawn with, or why it has none (then it
    /// is drawn «sin especificación de fabricante»). `None` if the recipe reads no catalogue.
    pub fn catalogue_source_for_link(
        &self,
        p: &Project,
        link: &Link,
    ) -> Option<Result<String, String>> {
        self.reads_catalogue()
            .then(|| link_lookup(p, link).map(|row| row.source_line))
    }

    /// [`Recipe::catalogue_source_for_link`] for an object (a fitting).
    pub fn catalogue_source_for_node(
        &self,
        p: &Project,
        node: &Node,
    ) -> Option<Result<String, String>> {
        self.reads_catalogue()
            .then(|| self.node_lookup(p, node).map(|row| row.source_line))
    }

    /// The source line a resolved set carries in its `especificacion` parameter.
    pub fn source_line<'a>(&self, set: &'a ParamSet) -> Option<&'a str> {
        self.params
            .iter()
            .filter(|(_, s)| matches!(s, ParamSource::Specification))
            .find_map(|(name, _)| set.get(name)?.get(SPEC_SOURCE_KEY)?.as_str())
    }

    fn node_lookup(&self, p: &Project, node: &Node) -> Lookup {
        let step = self.params.values().find_map(|s| match s {
            ParamSource::Ports { angle_step_deg, .. } => Some(*angle_step_deg),
            _ => None,
        });
        node_lookup(p, node, step, self.port_frame_rule())
    }

    /// How this recipe names and frames the ports of its pieces (F20-13).
    pub fn port_frame_rule(&self) -> PortFrameRule {
        let bent = self.params.values().any(|s| {
            matches!(
                s,
                ParamSource::Ports {
                    straight: false,
                    ..
                }
            )
        });
        if self.placement == Placement::Ports && bent {
            PortFrameRule::HandFree
        } else {
            PortFrameRule::ByFlow
        }
    }

    /// Whether a set of this recipe is the same piece in any project (F20-13): a piece on a line
    /// that reads nothing of its site (no depth, level or pipe of its own). A valve with a box
    /// reads its depth, so it stays in its project.
    pub fn is_shared(&self, set: &ParamSet) -> bool {
        self.placement == Placement::Ports
            && self.params.iter().all(|(name, source)| {
                !source.reads_the_site() || set.get(name).is_none_or(Json::is_null)
            })
    }

    /// Whether the recipe draws anchors for the pipes, so a missing one is worth reporting.
    pub fn uses_connections(&self) -> bool {
        self.params
            .values()
            .any(|s| matches!(s, ParamSource::Connections))
    }

    /// Parameters given by hand, by recipe name; shape values still come from the recipe.
    pub fn params_from_given(&self, given: &ParamSet) -> Result<ParamSet, Vec<String>> {
        let mut unknown: Vec<String> = given
            .keys()
            .filter(|k| self.params.get(*k).is_none_or(|s| !s.is_given_by_hand()))
            .map(|k| format!("{k} (no es un parámetro de dato de la receta)"))
            .collect();
        // A set given by hand has no catalogue row: it is drawn «sin especificación de
        // fabricante», with the data given standing in for the object's.
        let by_hand: Lookup = Err("parámetros dados a mano".into());
        let resolved = self.resolve_named(Some(&by_hand), |name, _| {
            given.get(name).cloned().ok_or_else(|| name.to_string())
        });
        match resolved {
            Ok(set) if unknown.is_empty() => Ok(set),
            Ok(_) => Err(unknown),
            Err(missing) => {
                unknown.extend(missing);
                Err(unknown)
            }
        }
    }

    fn resolve(
        &self,
        lookup: Option<&Lookup>,
        mut data: impl FnMut(&ParamSource) -> Result<Json, String>,
    ) -> Result<ParamSet, Vec<String>> {
        self.resolve_named(lookup, |_, source| data(source))
    }

    /// Every parameter, or the data the object lacks. `lookup` is the object's catalogue row (or
    /// why it has none); without one (`None`, parameters by hand) catalogue values are data.
    fn resolve_named(
        &self,
        lookup: Option<&Lookup>,
        mut data: impl FnMut(&str, &ParamSource) -> Result<Json, String>,
    ) -> Result<ParamSet, Vec<String>> {
        let mut set = ParamSet::new();
        let mut missing = Vec::new();
        let mut sources: BTreeMap<String, String> = BTreeMap::new();
        let mut origins = serde_json::Map::new();
        for (name, source) in &self.params {
            let value = match (source, lookup) {
                (ParamSource::Specification | ParamSource::Origins, _) => continue,
                (
                    ParamSource::OptionalAttribute {
                        key,
                        unit,
                        when_missing,
                    },
                    _,
                ) => {
                    let given = ParamSource::Attribute {
                        key: key.clone(),
                        unit: unit.clone(),
                    };
                    let (value, origin) = match data(name, &given) {
                        Ok(v) => (Ok(v), ORIGIN_DESIGN.to_string()),
                        Err(_) => site_fallback(key, when_missing),
                    };
                    origins.insert(name.clone(), Json::from(origin));
                    value
                }
                (ParamSource::RimMinusInvertIfDeclared { .. }, _) => {
                    let (value, origin) = match data(name, source) {
                        Ok(depth) => (depth, ORIGIN_RIM_MINUS_INVERT),
                        Err(_) => (Json::Null, ORIGIN_NONE),
                    };
                    origins.insert(name.clone(), Json::from(origin));
                    Ok(value)
                }
                (
                    ParamSource::Catalogue {
                        field,
                        unit,
                        drawable,
                        without_entry,
                        when_gap,
                    },
                    Some(lookup),
                ) => {
                    let (value, source) = catalogue_value(
                        lookup,
                        *field,
                        unit.as_deref(),
                        drawable,
                        without_entry,
                        when_gap,
                        |fallback| fixed_value(fallback).unwrap_or_else(|| data(name, fallback)),
                    );
                    let fallback = match lookup {
                        Err(_) => Some(&**without_entry),
                        Ok(_) if source != FROM_CATALOGUE => Some(&**when_gap),
                        Ok(_) => None,
                    };
                    if let Some(origin) = fallback.and_then(|f| self.shape_origin(f, &mut data)) {
                        origins.insert(name.clone(), Json::from(origin));
                    }
                    sources.insert(name.clone(), source);
                    value
                }
                (other, _) => {
                    if let Some(origin) = self.shape_origin(other, &mut data) {
                        origins.insert(name.clone(), Json::from(origin));
                    }
                    fixed_value(other).unwrap_or_else(|| data(name, other))
                }
            };
            match value {
                Ok(v) => {
                    set.insert(name.clone(), v);
                }
                Err(lacking) => missing.push(lacking),
            }
        }
        for (name, source) in &self.params {
            if matches!(source, ParamSource::Origins) {
                set.insert(name.clone(), Json::Object(origins.clone()));
                continue;
            }
            if !matches!(source, ParamSource::Specification) {
                continue;
            }
            let value = match lookup {
                Some(lookup) => Ok(specification(lookup, &sources)),
                None => data(name, source),
            };
            match value {
                Ok(v) => {
                    set.insert(name.clone(), v);
                }
                Err(lacking) => missing.push(lacking),
            }
        }
        missing.sort();
        missing.dedup();
        if missing.is_empty() {
            Ok(set)
        } else {
            Err(missing)
        }
    }

    /// What the inspector says of a shape for this object: without a source (amber), or the
    /// document that gives it, for the whole shape or for the key of its table the object falls on.
    fn shape_origin(
        &self,
        source: &ParamSource,
        data: &mut impl FnMut(&str, &ParamSource) -> Result<Json, String>,
    ) -> Option<String> {
        if is_unsourced_shape(source) {
            return Some(ORIGIN_RECIPE_UNSOURCED.to_string());
        }
        if let Some(cited) = cited_source(source) {
            return Some(format!("{ORIGIN_RECIPE_CITED}{cited}"));
        }
        let ParamSource::Shape {
            unsourced_keys,
            cited_keys,
            ..
        } = source
        else {
            return None;
        };
        let key = self.table_key_of_object(source, data)?;
        if unsourced_keys.contains(&key) {
            return Some(ORIGIN_RECIPE_UNSOURCED.to_string());
        }
        cited_keys
            .get(&key)
            .map(|cited| format!("{ORIGIN_RECIPE_CITED}{cited}"))
    }

    /// The key of a shape table by an attribute this object falls on: its own, or
    /// [`SHAPE_TABLE_OTHER`] when the table lacks it. The attribute is read through the parameter
    /// that carries it, so a set given by hand works too.
    fn table_key_of_object(
        &self,
        source: &ParamSource,
        data: &mut impl FnMut(&str, &ParamSource) -> Result<Json, String>,
    ) -> Option<String> {
        let ParamSource::Shape {
            value: Json::Object(table),
            table_by: Some(by),
            ..
        } = source
        else {
            return None;
        };
        let carrier = self
            .params
            .iter()
            .find(|(_, s)| matches!(s, ParamSource::Attribute { key, .. } if key == by));
        let given = carrier
            .and_then(|(name, s)| data(name, s).ok())
            .and_then(|v| v.as_str().map(crate::catalogue::material_key))?;
        Some(if table.contains_key(&given) {
            given
        } else {
            SHAPE_TABLE_OTHER.to_string()
        })
    }

    /// Recipe units that disagree with the family registry (`unidad` vs the attribute's unit).
    pub fn unit_mismatches(&self) -> Vec<String> {
        let mut out = Vec::new();
        for family in std::iter::once(&self.family).chain(&self.other_families) {
            let Some(def) = crate::families::family(family) else {
                out.push(format!("familia desconocida: {family}"));
                continue;
            };
            for (name, source) in &self.params {
                unit_mismatch(def, family, name, source, &mut out);
            }
        }
        out
    }
}

fn unit_mismatch(
    def: &crate::families::FamilyDef,
    family: &str,
    name: &str,
    source: &ParamSource,
    out: &mut Vec<String>,
) {
    let (declared, expected) = match source {
        ParamSource::Attribute { key, unit }
        | ParamSource::AttributeMinusInvert { key, unit }
        | ParamSource::OptionalAttribute { key, unit, .. } => match def.attr(key) {
            Some(a) => (unit.as_deref().unwrap_or(""), a.unit.symbol()),
            None => {
                out.push(format!(
                    "{name}: la familia {family} no tiene el atributo {key}"
                ));
                return;
            }
        },
        ParamSource::RimMinusInvert { unit } | ParamSource::DrawingBore { unit } => {
            (unit.as_deref().unwrap_or(""), "m")
        }
        ParamSource::RimMinusInvertIfDeclared { key, unit } => {
            if def.attr(key).is_none() {
                out.push(format!(
                    "{name}: la familia {family} no tiene el atributo {key}"
                ));
                return;
            }
            (unit.as_deref().unwrap_or(""), "m")
        }
        ParamSource::NominalDiameter { unit } => (unit.as_deref().unwrap_or(""), "mm"),
        ParamSource::Catalogue {
            field,
            unit,
            without_entry,
            when_gap,
            ..
        } => {
            if field.factor_to(unit.as_deref()).is_none() {
                out.push(format!(
                    "{name}: unidad «{}», el catálogo da {} en «{}»",
                    unit.as_deref().unwrap_or(""),
                    field_label(*field),
                    field.unit().unwrap_or("")
                ));
            }
            unit_mismatch(def, family, name, without_entry, out);
            unit_mismatch(def, family, name, when_gap, out);
            return;
        }
        ParamSource::Connections
        | ParamSource::System
        | ParamSource::Subtype
        | ParamSource::Ports { .. }
        | ParamSource::Shape { .. }
        | ParamSource::NoValue
        | ParamSource::Specification
        | ParamSource::Origins => return,
    };
    if declared != expected {
        out.push(format!(
            "{name}: unidad «{declared}», la familia {family} usa «{expected}»"
        ));
    }
}

/// An optional attribute falls back only to a shape or to no value, and its origin must reach the
/// viewer: a recipe with one needs exactly one `origenes` parameter.
fn optional_attribute_problems(params: &BTreeMap<String, ParamSource>) -> Vec<String> {
    let mut out = Vec::new();
    for (name, source) in params {
        if let ParamSource::OptionalAttribute { when_missing, .. } = source
            && !matches!(
                **when_missing,
                ParamSource::Shape { .. } | ParamSource::NoValue
            )
        {
            out.push(format!("{name}: si_falta debe ser forma o sin_dato"));
        }
    }
    let optional = params.values().any(|s| {
        matches!(
            s,
            ParamSource::OptionalAttribute { .. } | ParamSource::RimMinusInvertIfDeclared { .. }
        ) || is_unsourced_shape(s)
            || has_table_provenance(s)
            || cited_source(s).is_some()
    });
    for (name, source) in params {
        for shape in shapes_of(source) {
            out.extend(shape_provenance_problem(shape).map(|p| format!("{name}: {p}")));
        }
    }
    let origins = params
        .values()
        .filter(|s| matches!(s, ParamSource::Origins))
        .count();
    if optional != (origins == 1) {
        out.push(format!(
            "{origins} parámetros origenes; se espera uno si hay atributo_opcional o forma sin_fuente y ninguno si no"
        ));
    }
    out
}

/// What stands in for an optional attribute the design leaves out, and its origin. A fallback
/// that is not a shape nor `sin_dato` would be another datum: it is reported as the missing key.
fn site_fallback(key: &str, when_missing: &ParamSource) -> (Result<Json, String>, String) {
    match when_missing {
        ParamSource::Shape {
            value,
            unsourced: true,
            ..
        } => (Ok(value.clone()), ORIGIN_RECIPE_UNSOURCED.to_string()),
        ParamSource::Shape { value, .. } => {
            let origin = cited_source(when_missing).map_or(ORIGIN_RECIPE.to_string(), |c| {
                format!("{ORIGIN_RECIPE_CITED}{c}")
            });
            (Ok(value.clone()), origin)
        }
        ParamSource::NoValue => (Ok(Json::Null), ORIGIN_NONE.to_string()),
        _ => (Err(key.to_string()), ORIGIN_NONE.to_string()),
    }
}

/// The shapes a parameter may draw with: its own, or the fallback of an optional attribute or of
/// a catalogue value.
fn shapes_of(source: &ParamSource) -> Vec<&ParamSource> {
    match source {
        ParamSource::Shape { .. } => vec![source],
        ParamSource::OptionalAttribute { when_missing, .. } => shapes_of(when_missing),
        ParamSource::Catalogue {
            without_entry,
            when_gap,
            ..
        } => [shapes_of(without_entry), shapes_of(when_gap)].concat(),
        _ => Vec::new(),
    }
}

/// Council of 01/12 on F20-05: every shape says where it comes from, so a value is never shown
/// plain without a document. It is a drawing resolution (`dibujo`), has no source (`sin_fuente`)
/// or cites one (`fuente`); a table by attribute may instead say it of each key.
fn shape_provenance_problem(shape: &ParamSource) -> Option<String> {
    let ParamSource::Shape {
        value,
        unsourced,
        table_by,
        unsourced_keys,
        cited_keys,
        drawing,
        ..
    } = shape
    else {
        return None;
    };
    let whole = [*unsourced, cited_source(shape).is_some(), *drawing]
        .iter()
        .filter(|f| **f)
        .count();
    if whole > 1 {
        return Some("una forma lleva solo una de sin_fuente, fuente o dibujo".into());
    }
    let by_key = !unsourced_keys.is_empty() || !cited_keys.is_empty();
    if by_key && table_by.is_none() {
        return Some("sin_fuente_en y fuente_en solo valen en una tabla_por".into());
    }
    if whole == 1 {
        return by_key
            .then(|| "una forma entera con fuente no lleva fuente_en ni sin_fuente_en".into());
    }
    let keys: Vec<&String> = match (value, table_by) {
        (Json::Object(table), Some(_)) => table.keys().collect(),
        _ => return Some("forma sin sin_fuente, fuente ni dibujo".into()),
    };
    let unsaid: Vec<&str> = keys
        .into_iter()
        .filter(|k| unsourced_keys.contains(k) == cited_keys.contains_key(*k))
        .map(String::as_str)
        .collect();
    (!unsaid.is_empty()).then(|| {
        format!(
            "claves de la tabla sin sin_fuente_en ni fuente_en (o con las dos): {}",
            unsaid.join(", ")
        )
    })
}

fn is_unsourced_shape(source: &ParamSource) -> bool {
    matches!(
        source,
        ParamSource::Shape {
            unsourced: true,
            ..
        }
    )
}

fn cited_source(source: &ParamSource) -> Option<&str> {
    match source {
        ParamSource::Shape {
            cited: Some(cited), ..
        } if !cited.trim().is_empty() => Some(cited),
        _ => None,
    }
}

/// A shape table that says the source of its keys, alone or as a catalogue fallback.
fn has_table_provenance(source: &ParamSource) -> bool {
    match source {
        ParamSource::Shape {
            unsourced_keys,
            cited_keys,
            ..
        } => !unsourced_keys.is_empty() || !cited_keys.is_empty(),
        ParamSource::Catalogue {
            without_entry,
            when_gap,
            ..
        } => has_table_provenance(without_entry) || has_table_provenance(when_gap),
        _ => false,
    }
}

/// The origins of a baked piece's optional attributes, by parameter, as its manifest keeps them.
pub fn piece_origins(piece: &Entrada) -> Vec<(String, String)> {
    let Some(text) = piece.extras.get(ORIGINS_EXTRA) else {
        return Vec::new();
    };
    let Ok(Json::Object(map)) = serde_json::from_str::<Json>(text) else {
        return Vec::new();
    };
    map.into_iter()
        .filter_map(|(k, v)| Some((k, v.as_str()?.to_string())))
        .collect()
}

/// The value of a source the recipe itself fixes, whatever the object.
fn fixed_value(source: &ParamSource) -> Option<Result<Json, String>> {
    match source {
        ParamSource::Shape { value, .. } => Some(Ok(value.clone())),
        ParamSource::NoValue => Some(Ok(Json::Null)),
        _ => None,
    }
}

/// A catalogue parameter and where it came from: the row's value, or the recipe's fallback when
/// there is no row or the row declares a gap. Both are said, never mixed silently (D22).
fn catalogue_value(
    lookup: &Lookup,
    field: CatalogueField,
    unit: Option<&str>,
    drawable: &[String],
    without_entry: &ParamSource,
    when_gap: &ParamSource,
    mut fallback: impl FnMut(&ParamSource) -> Result<Json, String>,
) -> (Result<Json, String>, String) {
    match lookup {
        Ok(row) => match row.read(field, unit, drawable) {
            Published::Value(v) => (Ok(v), FROM_CATALOGUE.to_string()),
            Published::Gap(why) => (
                fallback(when_gap),
                format!("{why} en el catálogo: {}", fallback_label(when_gap)),
            ),
        },
        Err(_) => (fallback(without_entry), fallback_label(without_entry)),
    }
}

/// A fallback without value is shown `—` and the recipe draws without it; any other draws a
/// generic proportion of the recipe or a datum of the object. Neither is the manufacturer's.
fn fallback_label(source: &ParamSource) -> String {
    match source {
        ParamSource::NoValue => format!("{} · {NO_MANUFACTURER_SPEC}", crate::model::SIN_DATO),
        _ => NO_MANUFACTURER_SPEC.to_string(),
    }
}

/// The `especificacion` parameter: the source line of the piece and the source of each
/// catalogue value. The reason an object has no row stays out: it is not part of the piece.
fn specification(lookup: &Lookup, sources: &BTreeMap<String, String>) -> Json {
    let line = match lookup {
        Ok(row) => row.source_line.clone(),
        Err(_) => NO_MANUFACTURER_SPEC.to_string(),
    };
    let mut out = serde_json::Map::new();
    out.insert(SPEC_SOURCE_KEY.to_string(), Json::from(line));
    for (name, source) in sources {
        out.insert(name.clone(), Json::from(source.clone()));
    }
    Json::Object(out)
}

/// The source of a baked piece as its manifest entry keeps it: the line and, by parameter, where
/// each catalogue value came from. `None` for a piece whose recipe reads no catalogue.
pub fn piece_source(piece: &Entrada) -> Option<(String, Vec<(String, String)>)> {
    let line = piece.extras.get(SPEC_EXTRA)?.clone();
    let prefix = format!("{SPEC_EXTRA}.");
    let values = piece
        .extras
        .iter()
        .filter_map(|(k, v)| {
            k.strip_prefix(&prefix)
                .map(|name| (name.to_string(), v.clone()))
        })
        .collect();
    Some((line, values))
}

/// An attribute of the object or, if it has none, a `Dato` with that key in the recipe's unit:
/// a number that arrives with its source is as good as an imported attribute.
fn attribute(
    missing: bool,
    value: Option<&Value>,
    datum: Option<&Dato>,
    unit: Option<&str>,
) -> Option<Json> {
    if missing {
        return None;
    }
    let Some(value) = value else {
        return datum
            .filter(|d| d.valor.is_finite() && unit.is_none_or(|u| d.unidad == u))
            .map(|d| Json::from(d.valor));
    };
    match value {
        Value::Num(v) if v.is_finite() => Some(Json::from(*v)),
        Value::Num(_) => None,
        Value::Int(v) => Some(Json::from(*v)),
        Value::Bool(v) => Some(Json::from(*v)),
        Value::Text(v) if v.trim().is_empty() => None,
        Value::Text(v) => Some(Json::from(v.clone())),
    }
}

/// An attribute of a piece on a line as any project would write it (F20-13): «PVC» and «pvc» are
/// the material `pvc`, and a DN of 110 is 110.0 whether the plan wrote it whole or not, so two
/// projects with the same catalogue piece give it the same key.
fn as_written_by_any_project(key: &str, value: Json) -> Json {
    match value {
        Json::String(text) if key == "material" => {
            Json::from(crate::catalogue::material_key(&text))
        }
        Json::Number(n) if !n.is_f64() => Json::from(n.as_f64().unwrap_or_default()),
        other => other,
    }
}

fn drawing_bore(link: &Link) -> Result<Json, String> {
    let declared = link
        .num("diametro_interior")
        .filter(|d| d.is_finite() && *d > 0.0 && !link.falta("diametro_interior"));
    match (declared, link.dn()) {
        // Declared in mm (family registry); rounded like the depth so the key carries no noise.
        (Some(mm), _) => Ok(Json::from(round_to(mm / 1000.0, 1e6))),
        (None, Some(dn)) => Ok(Json::from(round_to(dn as f64 / 1000.0, 1e6))),
        (None, None) => Err(DIAMETRO_NOMINAL.to_string()),
    }
}

/// `agua` or `saneamiento`: the first part of the family key.
fn system_of(family: &str) -> &str {
    family.split('.').next().unwrap_or(family)
}

fn rim_minus_invert(node: &Node) -> Result<Json, String> {
    match (node.cota_tapa(), node.cota_solera()) {
        // Rounded to the micrometre: 2491.63 - 2490.0 is 1.6300000000001091 in f64, and that
        // noise would give the same manhole another key and other bytes than a typed 1.63.
        (Some(rim), Some(invert)) => Ok(Json::from(round_to(rim - invert, 1e6))),
        (None, _) => Err(COTA_TAPA.to_string()),
        (Some(_), None) => Err(COTA_SOLERA.to_string()),
    }
}

fn attribute_minus_invert(node: &Node, key: &str, unit: Option<&str>) -> Result<Json, String> {
    let level = attribute(node.falta(key), node.get(key), node.datos.get(key), unit)
        .and_then(|v| v.as_f64())
        .ok_or_else(|| key.to_string())?;
    let invert = node.cota_solera().ok_or_else(|| COTA_SOLERA.to_string())?;
    // Rounded like the derived depth, so float noise never gives the same structure another key.
    Ok(Json::from(round_to(level - invert, 1e6)))
}

/// The pipes of an object as recipe data: the ones with the data for an anchor and the others,
/// with why they have none.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Connections {
    pub anchored: Vec<Connection>,
    pub unanchored: Vec<Unanchored>,
}

/// One pipe end at the object, in the object's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct Connection {
    /// `salida__<code>` for a pipe that starts at the object, `entrada__<code>` for one that ends
    /// there. It names the empty in the `.glb`.
    pub name: String,
    /// Direction from the object to the pipe, counter-clockwise from +X (east), in degrees, minus
    /// the object's `giro` if it declares one.
    pub azimuth_deg: f64,
    /// Pipe invert at the object minus the object's invert (m).
    pub invert_rise_m: f64,
    pub dn_mm: Option<u32>,
}

/// A pipe that reaches the object without the data to place its anchor.
#[derive(Clone, Debug, PartialEq)]
pub struct Unanchored {
    pub link: Option<String>,
    pub reason: String,
}

impl Connections {
    /// Canonical JSON: sorted by name, rounded like the derived depth so float noise never
    /// changes the key.
    pub fn to_json(&self) -> Json {
        let mut sorted = self.anchored.clone();
        sorted.sort_by(|a, b| a.name.cmp(&b.name));
        Json::Array(
            sorted
                .iter()
                .map(|c| {
                    serde_json::json!({
                        "name": c.name,
                        "azimuth_deg": round_to(c.azimuth_deg, 1e6),
                        "invert_rise_m": round_to(c.invert_rise_m, 1e6),
                        "dn_mm": c.dn_mm,
                    })
                })
                .collect(),
        )
    }
}

/// Pipes that reach a node and, for each one, its anchor data or why it has none. Nothing is
/// guessed: the invert must be the link's declared one (or its datum path), the direction comes
/// from the drawn path, and the node's own invert must be a datum.
pub fn node_connections(p: &Project, node: &Node) -> Connections {
    let mut out = Connections::default();
    let links: Vec<&Link> = p.tramos_de(node.id).collect();
    if links.is_empty() {
        out.unanchored.push(Unanchored {
            link: None,
            reason: "sin tramos conectados".into(),
        });
        return out;
    }
    let Some(invert) = node.cota_solera() else {
        for l in links {
            out.unanchored.push(Unanchored {
                link: Some(l.code.clone()),
                reason: "el pozo no trae cota de solera".into(),
            });
        }
        return out;
    };
    let giro = node.num("giro").filter(|g| g.is_finite()).unwrap_or(0.0);
    for l in links {
        match connection_of(p, l, node, invert, giro) {
            Ok(c) => out.anchored.push(c),
            Err(reason) => out.unanchored.push(Unanchored {
                link: Some(l.code.clone()),
                reason,
            }),
        }
    }
    out
}

fn connection_of(
    p: &Project,
    l: &Link,
    node: &Node,
    invert: f64,
    giro: f64,
) -> Result<Connection, String> {
    let starts_here = l.from == node.id;
    // The opening meets the pipe as it is drawn (D27): its declared invert, or its declared axis
    // or crown moved by the drawing bore. Drawing geometry, never a datum.
    let pipe_invert = drawn_invert_at(p, l, starts_here)?;
    let neighbour = if starts_here {
        l.path.iter().skip(1).find(|q| q.p2().dist(node.pos) > 1e-6)
    } else {
        l.path
            .iter()
            .rev()
            .skip(1)
            .find(|q| q.p2().dist(node.pos) > 1e-6)
    }
    .ok_or_else(|| "el trazado del tramo no sale del pozo".to_string())?;
    let azimuth = (neighbour.y - node.pos.y)
        .atan2(neighbour.x - node.pos.x)
        .to_degrees()
        - giro;
    let kind = if starts_here { "salida" } else { "entrada" };
    Ok(Connection {
        name: format!("{kind}__{}", l.code),
        azimuth_deg: normalise_degrees(azimuth),
        invert_rise_m: pipe_invert - invert,
        dn_mm: l.dn(),
    })
}

fn normalise_degrees(a: f64) -> f64 {
    let wrapped = a.rem_euclid(360.0);
    if wrapped > 180.0 {
        wrapped - 360.0
    } else {
        wrapped
    }
}

/// Name of the missing datum when a fitting's pipes do not give its ports.
pub const PORTS_MISSING: &str = "conexiones";

/// What the set lacks when a recipe's catalogue fallback is a source only the recipe resolves
/// (`origenes`, `especificacion`, another `catalogo`…): the recipe JSON allows it, so it is
/// reported instead of panicking (F15-10b).
pub const FALLBACK_NOT_A_DATUM: &str = "receta: el respaldo de un valor de catálogo (sin_catalogo o si_no_publica) no es un dato del objeto ni una forma";

/// A fitting's ports in its own frame: the reference port points to -X (azimuth 180°), so the
/// run goes along +X. Turning the piece by `rotation_deg` puts every port on its pipe.
#[derive(Clone, Debug, PartialEq)]
pub struct PortFrame {
    /// World azimuth the frame is turned by (degrees, counter-clockwise from +X).
    pub rotation_deg: f64,
    /// Invert of the reference pipe at the object (m).
    pub reference_invert_m: f64,
    /// The reference port first, then the others by azimuth.
    pub ports: Vec<Port>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Port {
    /// `entrada__<n>` for a pipe that ends at the fitting, `salida__<n>` for one that starts there;
    /// it names the anchor. The number is the port's place in the frame, not the pipe's code, so
    /// the piece is shared.
    pub name: String,
    pub link: String,
    /// Direction to the pipe in the frame (degrees), unrounded.
    pub azimuth_deg: f64,
    pub dn_mm: Option<u32>,
}

struct PipeEnd<'a> {
    link: &'a Link,
    incoming: bool,
    azimuth_deg: f64,
    invert_m: f64,
}

/// The invert a fitting is sat on at one end of a pipe: the declared invert, or the declared axis or
/// crown moved by the drawing bore, as the pipe solid is placed (D27). Drawing only: no datum.
fn drawn_invert_at(p: &Project, l: &Link, starts_here: bool) -> Result<f64, &'static str> {
    let declared = if starts_here {
        l.cota_solera_inicio
    } else {
        l.cota_solera_fin
    };
    let height = declared
        .or_else(|| {
            l.cotas_trazado()
                .map(|(a, b)| if starts_here { a } else { b })
        })
        .filter(|z| z.is_finite())
        .ok_or("el tramo no trae cota en este extremo")?;
    match l.height_reference() {
        Some(crate::model::HeightReference::Solera) => Ok(height),
        None => Err("el tramo no declara la referencia de sus cotas (D27)"),
        Some(_) if l.drawn_as_line() => Err("el tramo no trae diámetro con que dibujarlo"),
        Some(_) => {
            let bore = crate::pipe_layout::drawing_bore_m(p, l);
            Ok(height + l.axis_rise_m(bore) - bore * 0.5)
        }
    }
}

/// The ports of a fitting from the pipes that reach it, or why they cannot be placed. Nothing
/// is guessed: each pipe needs its drawn direction and its invert at the fitting.
pub fn node_port_frame(p: &Project, node: &Node) -> Result<PortFrame, String> {
    port_frame(p, node, PortFrameRule::default())
}

/// [`node_port_frame`] as a recipe or a baked piece frames it (F20-13): with neutral port names
/// and, for a bent piece, the reference that turns it to the left.
pub fn port_frame(p: &Project, node: &Node, rule: PortFrameRule) -> Result<PortFrame, String> {
    let mut links: Vec<&Link> = p.tramos_de(node.id).collect();
    if links.is_empty() {
        return Err("sin tramos conectados".into());
    }
    links.sort_by(|a, b| a.code.cmp(&b.code));
    let ends = links
        .into_iter()
        .map(|l| pipe_end(p, l, node).map_err(|why| format!("{}: {why}", l.code)))
        .collect::<Result<Vec<_>, _>>()?;
    let by_flow = reference_end(&ends);
    let hand_free = rule == PortFrameRule::HandFree;
    let reference = if hand_free {
        hand_free_reference(&ends, by_flow)
    } else {
        by_flow
    };
    Ok(frame_from(&ends, reference, hand_free))
}

fn frame_from(ends: &[PipeEnd], reference: usize, neutral_names: bool) -> PortFrame {
    let reference = &ends[reference];
    let rotation = normalise_degrees(reference.azimuth_deg - 180.0);
    let mut others: Vec<(f64, &PipeEnd)> = ends
        .iter()
        .filter(|e| !std::ptr::eq(*e, reference))
        .map(|e| (normalise_degrees(e.azimuth_deg - rotation), e))
        .collect();
    others.sort_by(|a, b| a.0.total_cmp(&b.0));
    let ordered = std::iter::once((180.0, reference)).chain(others);
    let ports = ordered
        .enumerate()
        .map(|(i, (azimuth_deg, e))| Port {
            name: port_name(neutral_names, e.incoming, i + 1),
            link: e.link.code.clone(),
            azimuth_deg,
            dn_mm: e.link.dn(),
        })
        .collect();
    PortFrame {
        rotation_deg: rotation,
        reference_invert_m: reference.invert_m,
        ports,
    }
}

fn port_name(neutral: bool, incoming: bool, place: usize) -> String {
    let kind = match (neutral, incoming) {
        (true, _) => NEUTRAL_PORT,
        (false, true) => "entrada",
        (false, false) => "salida",
    };
    format!("{kind}__{place}")
}

/// The port the frame starts from: one of the straightest pair of pipes (the run of a tee), the
/// incoming one if only one of the pair comes in, else the first by code.
fn reference_end(ends: &[PipeEnd]) -> usize {
    match straightest_pair(ends) {
        Some((i, j)) if !ends[i].incoming && ends[j].incoming => j,
        Some((i, _)) => i,
        None => 0,
    }
}

fn straightest_pair(ends: &[PipeEnd]) -> Option<(usize, usize)> {
    let mut best: Option<(f64, usize, usize)> = None;
    for i in 0..ends.len() {
        for j in i + 1..ends.len() {
            let spread = normalise_degrees(ends[i].azimuth_deg - ends[j].azimuth_deg).abs();
            if best.is_none_or(|(s, _, _)| spread > s + 1e-9) {
                best = Some((spread, i, j));
            }
        }
    }
    best.map(|(_, i, j)| (i, j))
}

/// Of the two ends of the run, the one from which the other ports lie furthest to the left
/// (counter-clockwise): a right turn seen from its other end is a left turn, so both hands of a
/// bend are one piece turned about Z. The DN of each port takes part, so a port of another DN keeps
/// its side. Equal both ways (a straight run), the reference by flow stays.
fn hand_free_reference(ends: &[PipeEnd], by_flow: usize) -> usize {
    let Some((i, j)) = straightest_pair(ends) else {
        return by_flow;
    };
    let layout = |reference: usize| -> Vec<(i64, u32)> {
        frame_from(ends, reference, true)
            .ports
            .iter()
            .skip(1)
            .map(|q| ((q.azimuth_deg * 1e6).round() as i64, q.dn_mm.unwrap_or(0)))
            .collect()
    };
    match layout(i).cmp(&layout(j)) {
        std::cmp::Ordering::Greater => i,
        std::cmp::Ordering::Less => j,
        std::cmp::Ordering::Equal => by_flow,
    }
}

fn pipe_end<'a>(p: &Project, l: &'a Link, node: &Node) -> Result<PipeEnd<'a>, String> {
    let starts_here = l.from == node.id;
    let invert = drawn_invert_at(p, l, starts_here)?;
    let mut path = l.path.iter();
    let neighbour = if starts_here {
        path.find(|q| q.p2().dist(node.pos) > 1e-6)
    } else {
        path.rev().find(|q| q.p2().dist(node.pos) > 1e-6)
    }
    .ok_or("el trazado del tramo no sale del objeto")?;
    Ok(PipeEnd {
        link: l,
        incoming: !starts_here,
        azimuth_deg: (neighbour.y - node.pos.y)
            .atan2(neighbour.x - node.pos.x)
            .to_degrees(),
        invert_m: invert,
    })
}

/// What a recipe's `puertos` parameter asks of the pipes of a piece.
struct PortsWanted {
    /// How many ports the object's subtype has; `None` when the recipe does not say.
    count: Option<usize>,
    step_deg: Option<f64>,
    require_dn: bool,
    free_far_end: bool,
    free_branch_deg: Option<f64>,
}

/// The `puertos` parameter: the ports of the frame with their angles drawn to the recipe's step.
fn ports_param(
    p: &Project,
    node: &Node,
    wanted: PortsWanted,
    rule: PortFrameRule,
) -> Result<Json, String> {
    let Some(count) = wanted.count else {
        return Err(format!(
            "la receta no dice cuántas bocas tiene «{}»",
            node.ty
        ));
    };
    let frame = port_frame(p, node, rule)?;
    let ends_a_line = wanted.free_far_end && count == 2 && frame.ports.len() == 1;
    let open_branch = wanted
        .free_branch_deg
        .filter(|_| count == 3 && runs_straight(&frame, wanted.step_deg));
    if frame.ports.len() != count && !ends_a_line && open_branch.is_none() {
        return Err(format!(
            "{} tramos conectados; la pieza tiene {count} bocas",
            frame.ports.len()
        ));
    }
    if wanted.require_dn
        && let Some(port) = frame.ports.iter().find(|q| q.dn_mm.is_none())
    {
        return Err(format!("{}: el tramo no trae DN", port.link));
    }
    let mut ports: Vec<Json> = frame
        .ports
        .iter()
        .enumerate()
        .map(|(i, q)| {
            let azimuth = match wanted.step_deg {
                Some(step) => drawn_angle(q.azimuth_deg, step),
                None if i == 0 => 180.0,
                None => 0.0,
            };
            serde_json::json!({
                "name": q.name,
                "azimuth_deg": azimuth,
                "dn_mm": q.dn_mm,
            })
        })
        .collect();
    if ends_a_line {
        ports.push(free_flange(&frame.ports[0]));
    }
    if let Some(azimuth) = open_branch {
        ports.push(open_outlet(azimuth));
    }
    Ok(Json::Array(ports))
}

/// Two pipes on one straight run, drawn to the recipe's step: only then is the missing port the
/// branch, not one end of the run.
fn runs_straight(frame: &PortFrame, step_deg: Option<f64>) -> bool {
    let [_, far] = frame.ports.as_slice() else {
        return false;
    };
    drawn_angle(far.azimuth_deg, step_deg.unwrap_or(0.0)) == 0.0
}

/// The branch of a tee without a pipe: an open outlet, with no pipe and so no DN.
fn open_outlet(azimuth_deg: f64) -> Json {
    serde_json::json!({
        "name": "libre__3",
        "azimuth_deg": azimuth_deg,
        "dn_mm": null,
        "free": true,
    })
}

/// The far port of a straight piece that ends a line: on the run, without a pipe (so without DN),
/// and named as the end the flow has on the other side, so a check valve still opens the right way.
fn free_flange(reference: &Port) -> Json {
    let name = port_name(false, !reference.name.starts_with("entrada"), 2);
    serde_json::json!({
        "name": name,
        "azimuth_deg": 0.0,
        "dn_mm": null,
    })
}

fn drawn_angle(a: f64, step_deg: f64) -> f64 {
    let stepped = if step_deg > 0.0 {
        (a / step_deg).round() * step_deg
    } else {
        a
    };
    round_to(normalise_degrees(stepped), 1e6)
}

/// Where a library piece goes on an object: its turn about Z and the elevation of its z = 0.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ModelPlacement {
    pub rotation_deg: f64,
    pub base_m: f64,
}

/// Placement of a piece on an object. A piece baked in its ports' frame turns with the pipes,
/// framed the way it was baked; if the pipes no longer give a frame, it is placed like any other.
pub fn model_placement(p: &Project, node: &Node, piece: &Entrada) -> ModelPlacement {
    let by_object = ModelPlacement {
        rotation_deg: node.num("giro").filter(|g| g.is_finite()).unwrap_or(0.0),
        base_m: biblioteca::cota_base_modelo(node, &piece.anclas),
    };
    let mode = piece.extras.get(PLACEMENT_EXTRA).map(String::as_str);
    let on_pipe = mode == Placement::Ports.extra_value();
    if !on_pipe && mode != Placement::PortsOnObject.extra_value() {
        return by_object;
    }
    let Ok(frame) = port_frame(p, node, PortFrameRule::of_piece(piece)) else {
        return by_object;
    };
    let invert_anchor = piece
        .anclas
        .get(biblioteca::ANCLA_SOLERA)
        .map_or(0.0, |a| a[2] as f64);
    ModelPlacement {
        rotation_deg: frame.rotation_deg,
        base_m: if on_pipe {
            frame.reference_invert_m - invert_anchor
        } else {
            by_object.base_m
        },
    }
}

/// The anchors of a piece on an object, its port anchors named after the pipe each one meets
/// (`boca__<tramo>`), so the pipe is drawn from the mouth of its port however the piece was
/// framed (F20-13). A piece without ports keeps its anchors as baked.
pub fn piece_anchors(p: &Project, node: &Node, piece: &Entrada) -> BTreeMap<String, [f32; 3]> {
    let rule = PortFrameRule::of_piece(piece);
    if rule != PortFrameRule::HandFree {
        return piece.anclas.clone();
    }
    let Ok(frame) = port_frame(p, node, rule) else {
        return piece.anclas.clone();
    };
    let mut anchors = piece.anclas.clone();
    for q in &frame.ports {
        if let Some(at) = anchors.remove(&q.name) {
            anchors.insert(format!("{NEUTRAL_PORT}__{}", q.link), at);
        }
    }
    anchors
}

/// Where a baked piece comes from, as the inspector says it (F20-13): the shared library or the
/// project's own, with the start of its key. `None` for a piece no recipe baked. A shared piece
/// drawn without a catalogue row says «sin catálogo» (consejo de F20-13, B2).
pub fn piece_library_line(piece: &Entrada) -> Option<String> {
    let key = piece.extras.get(&format!("{EXTRAS_PREFIX}clave"))?;
    let shared = piece.extras.get(SHARED_EXTRA).map(String::as_str) == Some(SHARED_VALUE);
    let library = match (shared, drawn_from_catalogue(piece)) {
        (true, true) => "compartida (catálogo, DN y ángulo; sin datos del sitio)",
        (true, false) => "compartida (sin catálogo: material, DN y ángulo; sin datos del sitio)",
        (false, _) => "del proyecto",
    };
    Some(format!(
        "biblioteca {library} · clave {}",
        &key[..key.len().min(12)]
    ))
}

/// Whether a baked piece took its measures from a catalogue row: a valve reads none, and a piece
/// whose `especificacion` is the fallback has none.
fn drawn_from_catalogue(piece: &Entrada) -> bool {
    piece
        .extras
        .get(SPEC_EXTRA)
        .is_some_and(|line| line != NO_MANUFACTURER_SPEC)
}

/// Cache key of a bake: the driver, the recipe script and the canonical parameters.
///
/// Line endings are normalised so a checkout with CRLF names the same `.glb` as one with LF.
/// The Blender version is left out on purpose: the cache must be readable without Blender, and
/// the recipes are pinned to one Blender release (docs/17, section F17-02).
pub fn bake_key(driver: &[u8], script: &[u8], params: &ParamSet) -> String {
    key_of_sources(driver, &[script], params)
}

/// [`bake_key`] of a script and the modules it imports, in the recipe's order. A recipe without
/// modules keeps the key it had before modules existed.
fn key_of_sources(driver: &[u8], sources: &[&[u8]], params: &ParamSet) -> String {
    let canonical = canonical_json(params).into_bytes();
    let mut hasher = blake3::Hasher::new();
    hasher.update(KEY_DOMAIN);
    let mut parts = vec![lf_only(driver)];
    parts.extend(sources.iter().map(|s| lf_only(s)));
    parts.push(canonical);
    for part in parts {
        hasher.update(&(part.len() as u64).to_le_bytes());
        hasher.update(&part);
    }
    hasher.finalize().to_hex()[..KEY_HEX_LEN].to_string()
}

/// The compact JSON of a parameter set, keys in order: what `serde_json::to_vec` writes for it,
/// built from `Json`'s infallible `Display`.
fn canonical_json(params: &ParamSet) -> String {
    let fields: Vec<String> = params
        .iter()
        .map(|(k, v)| format!("{}:{v}", Json::String(k.clone())))
        .collect();
    format!("{{{}}}", fields.join(","))
}

fn lf_only(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len());
    for (i, b) in bytes.iter().enumerate() {
        if !(*b == b'\r' && bytes.get(i + 1) == Some(&b'\n')) {
            out.push(*b);
        }
    }
    out
}

/// Cached `.glb` of a key inside a library folder.
pub fn cached_glb(library_dir: &Path, key: &str) -> PathBuf {
    library_dir.join(CACHE_DIR).join(format!("{key}.glb"))
}

/// Breakdown the recipe wrote next to a cached piece (D24).
pub fn cached_breakdown(library_dir: &Path, key: &str) -> PathBuf {
    library_dir
        .join(CACHE_DIR)
        .join(format!("{key}{}", crate::breakdown::BREAKDOWN_SUFFIX))
}

/// Review scene saved next to a cached piece. Not deterministic (Blender stores timestamps),
/// so it never takes part in the key or in byte comparisons.
pub fn cached_blend(library_dir: &Path, key: &str) -> PathBuf {
    library_dir.join(CACHE_DIR).join(format!("{key}.blend"))
}

/// Path of a cached piece relative to the manifest, with `/` on every platform.
pub fn cached_glb_relative(key: &str) -> String {
    format!("{CACHE_DIR}/{key}.glb")
}

/// What the manifest records about a bake: recipe, key and every parameter used.
pub fn bake_extras(recipe_name: &str, key: &str, params: &ParamSet) -> BTreeMap<String, String> {
    let mut out = BTreeMap::from([
        (format!("{EXTRAS_PREFIX}receta"), recipe_name.to_string()),
        (format!("{EXTRAS_PREFIX}clave"), key.to_string()),
    ]);
    for (name, value) in params {
        let text = match value {
            Json::String(s) => s.clone(),
            other => other.to_string(),
        };
        out.insert(format!("{EXTRAS_PREFIX}{name}"), text);
    }
    out
}

/// Manifest entry of a baked piece, measured from its `.glb` like an imported one, with the
/// breakdown the recipe wrote next to it, checked against the recipe's contract (D24).
pub fn baked_entry(
    loaded: &LoadedRecipe,
    key: &str,
    params: &ParamSet,
    glb: &[u8],
    breakdown: &[u8],
) -> Result<Entrada, RedesError> {
    let mut despiece = crate::breakdown::read_piece_breakdown(breakdown, &loaded.recipe.breakdown)?;
    let origins = loaded
        .recipe
        .params
        .iter()
        .find(|(_, s)| matches!(s, ParamSource::Origins))
        .and_then(|(name, _)| params.get(name));
    crate::breakdown::cite_recipe_shapes(
        &mut despiece,
        &loaded.recipe.breakdown,
        origins.and_then(Json::as_object),
    );
    let model = biblioteca::leer_glb(glb).map_err(|e| redes_err!(GlbInvalid, "{e}"))?;
    let measured = biblioteca::cantidades_glb(glb).ok();
    let mut extras = model.extras;
    extras.extend(bake_extras(&loaded.name, key, params));
    if let Some(mode) = loaded.recipe.placement.extra_value() {
        extras.insert(PLACEMENT_EXTRA.to_string(), mode.to_string());
    }
    if let Some(frame) = loaded.recipe.port_frame_rule().extra_value() {
        extras.insert(FRAME_EXTRA.to_string(), frame.to_string());
    }
    if loaded.recipe.is_shared(params) {
        extras.insert(SHARED_EXTRA.to_string(), SHARED_VALUE.to_string());
    }
    extras.extend(specification_extras(&loaded.recipe, params));
    if let Some(origins) = origins {
        extras.insert(ORIGINS_EXTRA.to_string(), origins.to_string());
    }
    let baked_subtype = loaded
        .recipe
        .params
        .iter()
        .find(|(_, s)| matches!(s, ParamSource::Subtype))
        .and_then(|(name, _)| params.get(name))
        .and_then(|v| v.as_str())
        .map(str::to_string);
    Ok(Entrada {
        id: loaded.piece_id(key),
        familia: loaded.recipe.family.clone(),
        subtipo: loaded.recipe.subtype.clone().or(baked_subtype),
        // A pipe piece is one DN; a manhole has none (each pipe's DN goes in its anchor).
        dn_mm: params
            .get(PIPE_DN_PARAM)
            .and_then(Json::as_u64)
            .map(|d| d as u32)
            .or_else(|| baked_dn_mm(&loaded.recipe, params)),
        archivo: cached_glb_relative(key),
        escala: 1.0,
        triangulos: model.triangulos,
        dimensiones_m: model.bbox.dimensiones().map(|d| round_to(d, 1e3)),
        bytes: glb.len(),
        volumen_m3: measured.as_ref().map(|c| round_to(c.volumen_m3.abs(), 1e4)),
        area_m2: measured.as_ref().map(|c| round_to(c.area_m2, 1e3)),
        cerrada: measured.as_ref().map(|c| c.cerrada()),
        anclas: biblioteca::anclas_de_glb(glb).unwrap_or_default(),
        extras,
        despiece,
        sin_despiece: None,
        // The recipes live in this MIT repository.
        licencia: Some("MIT".into()),
        autor: Some(format!("receta:{}", loaded.name)),
    })
}

/// The `especificacion` parameter as manifest extras: [`SPEC_EXTRA`] with the piece's source
/// line and `SPEC_EXTRA.<param>` with each value's, so the viewer reads them without JSON.
fn specification_extras(recipe: &Recipe, params: &ParamSet) -> BTreeMap<String, String> {
    let mut out = BTreeMap::new();
    let specs = recipe
        .params
        .iter()
        .filter(|(_, s)| matches!(s, ParamSource::Specification))
        .filter_map(|(name, _)| params.get(name)?.as_object());
    for spec in specs {
        for (k, v) in spec {
            let text = v.as_str().map_or_else(|| v.to_string(), str::to_string);
            let key = if k == SPEC_SOURCE_KEY {
                SPEC_EXTRA.to_string()
            } else {
                format!("{SPEC_EXTRA}.{k}")
            };
            out.insert(key, text);
        }
    }
    out
}

/// The piece's DN when the recipe draws it from the object's `diametro_nominal` (a manhole has
/// none: its pipes carry theirs).
fn baked_dn_mm(recipe: &Recipe, params: &ParamSet) -> Option<u32> {
    recipe
        .params
        .iter()
        .find(|(_, s)| matches!(s, ParamSource::Attribute { key, .. } if key == crate::model::DIAMETRO_NOMINAL))
        .and_then(|(name, _)| params.get(name))
        .and_then(Json::as_f64)
        .filter(|d| d.is_finite() && *d > 0.0)
        .map(|d| d.round() as u32)
}

fn round_to(v: f64, scale: f64) -> f64 {
    (v * scale).round() / scale
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::families::Value;

    fn repo_recipe() -> LoadedRecipe {
        let contract = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/blender/build_manhole.receta.json");
        LoadedRecipe::load(&contract).expect("the manhole recipe loads")
    }

    fn demo() -> Project {
        crate::demo::project().unwrap()
    }

    fn manhole() -> Node {
        let mut n = demo()
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.pozo" && n.ty == "inspeccion")
            .expect("demo manhole")
            .clone();
        n.attrs.insert("diametro_interior".into(), Value::Num(1.2));
        n.attrs.insert("espesor_pared".into(), Value::Num(0.15));
        n.attrs
            .insert("material".into(), Value::Text("hormigon".into()));
        n.sin_dato.clear();
        n
    }

    #[test]
    fn manhole_params_come_from_the_object_and_the_recipe() {
        let r = repo_recipe();
        let n = manhole();
        let set = r
            .recipe
            .params_for_node(&demo(), &n)
            .expect("complete manhole");
        assert_eq!(set["inner_diameter_m"], Json::from(1.2));
        assert_eq!(
            set["depth_m"],
            Json::from(round_to(n.z_rim - n.z_invert, 1e6))
        );
        assert_eq!(set["body_material"], Json::from("hormigon"));
        assert_eq!(set["segments"], Json::from(48), "shape value of the recipe");
        assert_eq!(set.len(), r.recipe.params.len());
    }

    /// F20-02 (D20): a measure adaptable to the site comes from the design when it gives it and,
    /// without it, from the recipe's shape or no value; the set says which, for the viewer.
    #[test]
    fn an_optional_attribute_uses_the_design_or_says_it_is_the_recipe_shape() {
        let r = repo_recipe();
        let mut n = manhole();
        for key in [
            "sistema_constructivo",
            "tipo_cono",
            "diametro_tapa",
            "tipo_tapa",
            "material_escalones",
        ] {
            n.attrs.remove(key);
        }
        let set = r.recipe.params_for_node(&demo(), &n).unwrap();
        assert_eq!(set["construction_system"], Json::Null);
        assert_eq!(set["cone_type"], Json::from("excentrico"));
        assert_eq!(set["cover_diameter_mm"], Json::from(600));
        assert_eq!(set["cover_class"], Json::Null);
        // Council of 30/11: the step material is a product fact (D22), never the recipe's.
        assert_eq!(set["step_material"], Json::Null);
        // Council of 30/11 on F20-03: no declared pipe-to-manhole joint, no breakdown row.
        assert_eq!(set["connection_seal"], Json::Null);
        assert_eq!(set["channel_depth_ratio"], Json::from(0.75));
        assert_eq!(set["bench_slope"], Json::from(0.05));
        let origins = &set["origins"];
        for (param, origin) in [
            ("construction_system", ORIGIN_NONE),
            ("cone_type", ORIGIN_RECIPE_UNSOURCED),
            ("cover_class", ORIGIN_NONE),
            ("step_material", ORIGIN_NONE),
            ("connection_seal", ORIGIN_NONE),
            ("precast_base_height_m", ORIGIN_RECIPE_UNSOURCED),
            ("channel_depth_ratio", ORIGIN_RECIPE_UNSOURCED),
            ("bench_slope", ORIGIN_RECIPE_UNSOURCED),
            ("top_slab_projection_m", ORIGIN_RECIPE_UNSOURCED),
            ("frame_seat_m", ORIGIN_RECIPE_UNSOURCED),
        ] {
            assert_eq!(origins[param], Json::from(origin), "{param}");
        }
        // Council of 01/12 on F20-05: a shape with its source cites it, as a whole shape or as the
        // fallback of an optional attribute.
        for param in ["step_spacing_m", "cover_diameter_mm"] {
            assert!(
                origins[param]
                    .as_str()
                    .is_some_and(|o| o.starts_with(ORIGIN_RECIPE_CITED)),
                "{param}: {origins}"
            );
        }

        n.attrs.insert(
            "sistema_constructivo".into(),
            Value::Text("prefabricado".into()),
        );
        n.attrs
            .insert("tipo_cono".into(), Value::Text("concentrico".into()));
        n.attrs.insert("diametro_tapa".into(), Value::Num(700.0));
        n.attrs.insert("altura_base".into(), Value::Num(1.2));
        n.attrs.insert("relacion_canal".into(), Value::Num(0.5));
        n.attrs
            .insert("pendiente_banqueta".into(), Value::Num(0.04));
        let given = r.recipe.params_for_node(&demo(), &n).unwrap();
        assert_eq!(given["construction_system"], Json::from("prefabricado"));
        assert_eq!(given["cone_type"], Json::from("concentrico"));
        assert_eq!(given["cover_diameter_mm"], Json::from(700.0));
        assert_eq!(given["precast_base_height_m"], Json::from(1.2));
        assert_eq!(given["channel_depth_ratio"], Json::from(0.5));
        assert_eq!(given["bench_slope"], Json::from(0.04));
        assert_eq!(given["origins"]["bench_slope"], Json::from(ORIGIN_DESIGN));
        assert_eq!(given["origins"]["cone_type"], Json::from(ORIGIN_DESIGN));
        assert_eq!(given["origins"]["cover_class"], Json::from(ORIGIN_NONE));
        assert_ne!(r.key(&set), r.key(&given));

        // A datum the design declares missing is not taken from the attribute either.
        n.sin_dato.push("tipo_cono".into());
        let declared_missing = r.recipe.params_for_node(&demo(), &n).unwrap();
        assert_eq!(declared_missing["cone_type"], Json::from("excentrico"));
        assert_eq!(
            declared_missing["origins"]["cone_type"],
            Json::from(ORIGIN_RECIPE_UNSOURCED)
        );
    }

    #[test]
    fn an_optional_attribute_falls_back_only_to_a_shape_and_reports_its_origin() {
        let shape = ParamSource::Shape {
            value: Json::from(1),
            unit: None,
            unsourced: false,
            cited: Some("documento".into()),
            table_by: None,
            unsourced_keys: Vec::new(),
            cited_keys: BTreeMap::new(),
            drawing: false,
        };
        let optional = |when_missing: ParamSource| ParamSource::OptionalAttribute {
            key: "k".into(),
            unit: None,
            when_missing: Box::new(when_missing),
        };
        let fine = BTreeMap::from([
            ("a".to_string(), optional(shape.clone())),
            ("b".to_string(), optional(ParamSource::NoValue)),
            ("o".to_string(), ParamSource::Origins),
        ]);
        assert!(optional_attribute_problems(&fine).is_empty());
        let datum = BTreeMap::from([
            ("a".to_string(), optional(ParamSource::System)),
            ("o".to_string(), ParamSource::Origins),
        ]);
        assert_eq!(
            optional_attribute_problems(&datum),
            vec!["a: si_falta debe ser forma o sin_dato"]
        );
        let silent = BTreeMap::from([("a".to_string(), optional(shape.clone()))]);
        assert_eq!(optional_attribute_problems(&silent).len(), 1);
        let stray = BTreeMap::from([("o".to_string(), ParamSource::Origins)]);
        assert_eq!(optional_attribute_problems(&stray).len(), 1);
        let unsourced = ParamSource::Shape {
            value: Json::from(1),
            unit: None,
            unsourced: true,
            cited: None,
            table_by: None,
            unsourced_keys: Vec::new(),
            cited_keys: BTreeMap::new(),
            drawing: false,
        };
        let unsourced_silent = BTreeMap::from([("s".to_string(), unsourced.clone())]);
        assert_eq!(optional_attribute_problems(&unsourced_silent).len(), 1);
        let unsourced_said = BTreeMap::from([
            ("s".to_string(), unsourced),
            ("o".to_string(), ParamSource::Origins),
        ]);
        assert!(optional_attribute_problems(&unsourced_said).is_empty());
        assert!(optional_attribute_problems(&BTreeMap::new()).is_empty());
        assert_eq!(
            site_fallback("k", &ParamSource::System),
            (Err("k".to_string()), ORIGIN_NONE.to_string())
        );
    }

    /// Council of 01/12 on F20-05: a shape is a drawing resolution, has no source or cites one,
    /// and a table by attribute may say it of each key; a bare shape does not load.
    #[test]
    fn every_shape_says_where_it_comes_from() {
        let shape = |json: Json| -> ParamSource { serde_json::from_value(json).unwrap() };
        let problem = |s: ParamSource| shape_provenance_problem(&s);
        assert!(problem(shape(serde_json::json!({"desde": "forma", "valor": 1}))).is_some());
        for fine in [
            serde_json::json!({"desde": "forma", "valor": 1, "dibujo": true}),
            serde_json::json!({"desde": "forma", "valor": 1, "sin_fuente": true}),
            serde_json::json!({"desde": "forma", "valor": 1, "fuente": "doc"}),
            serde_json::json!({"desde": "forma", "valor": {"a": 1, "otro": 2}, "tabla_por": "material",
                "sin_fuente_en": ["otro"], "fuente_en": {"a": "doc"}}),
        ] {
            assert_eq!(problem(shape(fine.clone())), None, "{fine}");
        }
        for wrong in [
            serde_json::json!({"desde": "forma", "valor": 1, "dibujo": true, "fuente": "doc"}),
            serde_json::json!({"desde": "forma", "valor": {"a": 1, "otro": 2}, "tabla_por": "material",
                "sin_fuente_en": ["otro"]}),
            serde_json::json!({"desde": "forma", "valor": {"a": 1, "otro": 2}, "tabla_por": "material",
                "sin_fuente_en": ["a", "otro"], "fuente_en": {"a": "doc"}}),
            serde_json::json!({"desde": "forma", "valor": 1, "fuente_en": {"a": "doc"}}),
        ] {
            assert!(problem(shape(wrong.clone())).is_some(), "{wrong}");
        }
        let bare_fallback = BTreeMap::from([
            (
                "a".to_string(),
                shape(
                    serde_json::json!({"desde": "atributo_opcional", "clave": "k",
                    "si_falta": {"desde": "forma", "valor": 600}}),
                ),
            ),
            ("o".to_string(), ParamSource::Origins),
        ]);
        assert_eq!(optional_attribute_problems(&bare_fallback).len(), 1);
        let cited_fallback =
            shape(serde_json::json!({"desde": "forma", "valor": 600, "fuente": "doc"}));
        assert_eq!(
            site_fallback("k", &cited_fallback).1,
            format!("{ORIGIN_RECIPE_CITED}doc")
        );
    }

    #[test]
    fn a_baked_manhole_keeps_the_origins_of_its_adaptable_measures() {
        let r = repo_recipe();
        let set = r.recipe.params_for_node(&demo(), &manhole()).unwrap();
        let mut piece: Entrada = serde_json::from_value(serde_json::json!({
            "id": "x", "familia": "saneamiento.pozo", "archivo": "x.glb",
            "escala": 1.0, "triangulos": 1, "dimensiones_m": [1.0, 1.0, 1.0], "bytes": 1,
        }))
        .unwrap();
        assert!(piece_origins(&piece).is_empty());
        piece
            .extras
            .insert(ORIGINS_EXTRA.into(), set["origins"].to_string());
        let origins = piece_origins(&piece);
        // 9 optional attributes, 11 shapes without a source (councils of 30/11 on F20-02 and
        // F20-03: the pipe-to-manhole joint is counted, not drawn, so it has no shape) and 11
        // shapes that cite their document (council of 01/12 on F20-05).
        assert_eq!(origins.len(), 31, "{origins:?}");
        assert!(origins.contains(&("cone_type".to_string(), ORIGIN_RECIPE_UNSOURCED.to_string())));
        piece.extras.insert(ORIGINS_EXTRA.into(), "[]".into());
        assert!(piece_origins(&piece).is_empty());
    }

    #[test]
    fn a_derived_depth_carries_no_float_noise() {
        let r = repo_recipe();
        let mut n = manhole();
        n.z_rim = 2491.63;
        n.z_invert = 2490.0;
        let set = r.recipe.params_for_node(&demo(), &n).unwrap();
        assert_eq!(set["depth_m"], Json::from(1.63));
    }

    #[test]
    fn a_missing_datum_is_reported_not_filled_in() {
        let r = repo_recipe();
        let mut n = manhole();
        n.attrs.remove("espesor_pared");
        n.sin_dato.push(COTA_TAPA.into());
        let missing = r
            .recipe
            .params_for_node(&demo(), &n)
            .expect_err("incomplete manhole");
        assert_eq!(
            missing,
            vec!["cota_tapa".to_string(), "espesor_pared".to_string()]
        );
    }

    #[test]
    fn the_recipe_units_agree_with_the_family_registry() {
        assert_eq!(repo_recipe().recipe.unit_mismatches(), Vec::<String>::new());
    }

    #[test]
    fn the_key_follows_params_and_recipe_but_not_key_order_or_line_endings() {
        let r = repo_recipe();
        let set = r.recipe.params_for_node(&demo(), &manhole()).unwrap();
        let key = r.key(&set);
        assert_eq!(key.len(), KEY_HEX_LEN);
        assert_eq!(key, r.key(&set.clone()), "deterministic");

        let mut deeper = set.clone();
        deeper.insert("depth_m".into(), Json::from(9.0));
        assert_ne!(key, r.key(&deeper), "another depth is another piece");

        let script = std::fs::read(&r.script).unwrap();
        let mut edited = script.clone();
        edited.extend_from_slice(b"\n# edited\n");
        assert_ne!(
            bake_key(&r.driver_bytes, &script, &set),
            bake_key(&r.driver_bytes, &edited, &set),
            "a recipe edit invalidates the cache"
        );
        let crlf: Vec<u8> = String::from_utf8(script.clone())
            .unwrap()
            .replace('\n', "\r\n")
            .into_bytes();
        assert_eq!(
            bake_key(&r.driver_bytes, &script, &set),
            bake_key(&r.driver_bytes, &crlf, &set)
        );
    }

    #[test]
    fn given_params_must_be_data_params_and_complete() {
        let r = repo_recipe();
        let full = r.recipe.params_for_node(&demo(), &manhole()).unwrap();
        let data: ParamSet = full
            .iter()
            .filter(|(k, _)| {
                r.recipe.params[*k].is_given_by_hand()
                    && !matches!(r.recipe.params[*k], ParamSource::OptionalAttribute { .. })
            })
            .map(|(k, v)| (k.clone(), v.clone()))
            .collect();
        assert_eq!(r.recipe.params_from_given(&data).unwrap(), full);

        let mut with_shape = data.clone();
        with_shape.insert("segments".into(), Json::from(8));
        assert!(r.recipe.params_from_given(&with_shape).is_err());

        let mut short = data;
        short.remove("depth_m");
        assert_eq!(
            r.recipe.params_from_given(&short).unwrap_err(),
            vec!["depth_m".to_string()]
        );
    }

    #[test]
    fn every_manhole_of_the_chain_demo_has_the_data_to_bake() {
        let r = repo_recipe();
        let p = crate::demo_cadena::cadena().unwrap();
        let manholes: Vec<&Node> = p.nodes.iter().filter(|n| r.recipe.applies_to(n)).collect();
        assert!(manholes.len() >= 10, "{}", manholes.len());
        for n in manholes {
            let set = r.recipe.params_for_node(&p, n).unwrap_or_else(|m| {
                panic!("{}: missing {m:?}", n.code);
            });
            assert_eq!(set["wall_thickness_m"], Json::from(0.15), "{}", n.code);
            assert_eq!(
                n.datos["espesor_pared"].fuente,
                crate::demo_cadena::DEMO_SOURCE,
                "the thickness says it is demo data"
            );
        }
    }

    #[test]
    fn a_datum_in_another_unit_is_not_taken_as_the_attribute() {
        let r = repo_recipe();
        let mut n = manhole();
        n.attrs.remove("espesor_pared");
        n.datos.insert(
            "espesor_pared".into(),
            crate::model::Dato {
                valor: 150.0,
                unidad: "mm".into(),
                fuente: "Civil 3D".into(),
            },
        );
        assert_eq!(
            r.recipe.params_for_node(&demo(), &n).unwrap_err(),
            vec!["espesor_pared".to_string()]
        );
    }

    #[test]
    fn pipes_become_anchors_with_their_invert_and_direction() {
        let p = crate::demo_cadena::cadena().unwrap();
        let middle = p.node_by_code("PZ-302").expect("sewer manhole");
        let c = node_connections(&p, middle);
        assert!(c.unanchored.is_empty(), "{:?}", c.unanchored);
        let names: Vec<&str> = c.anchored.iter().map(|a| a.name.as_str()).collect();
        assert_eq!(names, vec!["entrada__CL-302", "salida__CL-303"]);
        for a in &c.anchored {
            // The demo pipes reach the manholes 1.5 m under the ground; the inverts are 1.75 m.
            assert!((a.invert_rise_m - 0.25).abs() < 1e-6, "{a:?}");
            assert_eq!(a.dn_mm, Some(200));
        }
        let outlet = &c.anchored[1];
        let next = p.node_by_code("PZ-303").unwrap();
        let expected = (next.pos.y - middle.pos.y)
            .atan2(next.pos.x - middle.pos.x)
            .to_degrees();
        assert!((outlet.azimuth_deg - expected).abs() < 1e-6, "{outlet:?}");
        let inlet = &c.anchored[0];
        let back = if expected > 0.0 {
            expected - 180.0
        } else {
            expected + 180.0
        };
        assert!((inlet.azimuth_deg - back).abs() < 1e-6, "{inlet:?}");
    }

    #[test]
    fn a_pipe_without_invert_has_no_anchor_and_says_why() {
        let mut p = crate::demo_cadena::cadena().unwrap();
        let id = p.node_by_code("PZ-302").unwrap().id;
        for l in p.links.iter_mut().filter(|l| l.to == id) {
            l.sin_dato.push(COTA_SOLERA.into());
        }
        let c = node_connections(&p, p.node_by_code("PZ-302").unwrap());
        assert_eq!(c.anchored.len(), 1);
        assert_eq!(c.unanchored[0].link.as_deref(), Some("CL-302"));
        let lonely = node_connections(&p, p.node_by_code("PZ-201").unwrap());
        assert!(lonely.anchored.is_empty());
        assert_eq!(lonely.unanchored[0].reason, "sin tramos conectados");
    }

    fn pipe_recipe() -> LoadedRecipe {
        let contract = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/blender/build_pipe.receta.json");
        LoadedRecipe::load(&contract).expect("the pipe recipe loads")
    }

    #[test]
    fn pipe_params_come_from_the_link_and_serve_water_and_sewer() {
        let r = pipe_recipe();
        assert_eq!(r.recipe.unit_mismatches(), Vec::<String>::new());
        let p = crate::demo_cadena::cadena().unwrap();
        let sewer = p.link_by_code("CL-303").unwrap();
        assert!(r.recipe.applies_to_link(sewer));
        let set = r
            .recipe
            .params_for_link(&p, sewer)
            .expect("complete demo pipe");
        assert_eq!(set["dn_mm"], Json::from(200));
        assert_eq!(set["inner_diameter_m"], Json::from(0.2));
        assert_eq!(set["pipe_material"], Json::from("hormigon"));
        assert_eq!(set["system"], Json::from("saneamiento"));
        assert_eq!(
            set["wall_thickness_m"],
            Json::from(sewer.datos["espesor_pared"].valor)
        );
        let water = p.link_by_code("TB-003").unwrap();
        assert!(r.recipe.applies_to_link(water), "otras_familias");
        let water_set = r.recipe.params_for_link(&p, water).unwrap();
        assert_eq!(water_set["system"], Json::from("agua"));
        assert_ne!(r.key(&set), r.key(&water_set));
        assert!(!r.recipe.applies_to(p.node_by_code("PZ-302").unwrap()));
    }

    #[test]
    fn a_pipe_is_baked_with_its_declared_bore_and_never_without_its_data() {
        let r = pipe_recipe();
        let p = crate::demo_cadena::cadena().unwrap();
        let mut l = p.link_by_code("CL-303").unwrap().clone();
        l.attrs
            .insert("diametro_interior".into(), Value::Num(196.4));
        let set = r.recipe.params_for_link(&p, &l).unwrap();
        assert_eq!(
            set["inner_diameter_m"],
            Json::from(0.1964),
            "declared, in mm"
        );

        l.datos.remove("espesor_pared");
        l.sin_dato.push(DIAMETRO_NOMINAL.into());
        l.d_mm = 0;
        l.attrs.remove("diametro_interior");
        assert_eq!(
            r.recipe.params_for_link(&p, &l).unwrap_err(),
            vec![DIAMETRO_NOMINAL.to_string(), "espesor_pared".to_string()]
        );
    }

    #[test]
    fn a_baked_pipe_piece_records_its_dn() {
        let r = pipe_recipe();
        let p = crate::demo_cadena::cadena().unwrap();
        let set = r
            .recipe
            .params_for_link(&p, p.link_by_code("CL-303").unwrap())
            .unwrap();
        let glb = crate::gltf::glb_desde_vertices(&BTreeMap::from([(
            "modelo".to_string(),
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
                .map(|pos| crate::gltf::Vertice {
                    pos,
                    normal: [0.0, 0.0, 1.0],
                    color: [0.5, 0.5, 0.5],
                })
                .into_iter()
                .collect(),
        )]))
        .unwrap();
        let entry = baked_entry(&r, &r.key(&set), &set, &glb, &pipe_breakdown()).unwrap();
        assert_eq!(entry.dn_mm, Some(200));
        assert_eq!(entry.familia, "saneamiento.tuberia");
    }

    #[test]
    fn a_module_the_recipe_imports_is_part_of_the_key() {
        let contract = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../tools/blender/build_plant_sedimentator.receta.json");
        let r = LoadedRecipe::load(&contract).expect("the sedimentator recipe loads");
        assert_eq!(r.module_bytes.len(), 1, "plant_units.py");
        let set = ParamSet::from([("length_m".to_string(), Json::from(11.0))]);
        let mut edited = r.clone();
        edited.module_bytes[0].extend_from_slice(b"\n# edited\n");
        assert_ne!(
            r.key(&set),
            edited.key(&set),
            "a module edit invalidates the cache"
        );
        let mut without = r.clone();
        without.module_bytes.clear();
        assert_eq!(
            without.key(&set),
            bake_key(&r.driver_bytes, &r.script_bytes, &set),
            "a recipe without modules keeps its old key"
        );
    }

    fn recipe(name: &str) -> LoadedRecipe {
        let contract = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join(format!("../../tools/blender/{name}.receta.json"));
        LoadedRecipe::load(&contract).unwrap_or_else(|e| panic!("{name}: {e}"))
    }

    const FITTING_RECIPES: [&str; 6] = [
        "build_elbow",
        "build_tee",
        "build_reducer",
        "build_valve",
        "build_air_valve",
        "build_hydrant",
    ];

    fn node_at(family: &str, ty: &str, code: &str, x: f64, y: f64) -> Node {
        Node {
            id: crate::model::ElementId::new(0, 0),
            family: family.into(),
            ty: ty.into(),
            code: code.into(),
            pos: crate::geom::P2::new(758_000.0 + x, 9_797_000.0 + y),
            z_terrain: 2500.0,
            z_rim: 2500.0,
            z_invert: 2498.8,
            attrs: BTreeMap::new(),
            datos: BTreeMap::new(),
            estado: crate::model::EstadoObjeto::Pendiente,
            observaciones: Vec::new(),
            modelo: None,
            deleted: false,
            sin_dato: Vec::new(),
        }
    }

    /// A fitting at the origin and one pipe per `(code, towards the fitting, azimuth, DN)`,
    /// 10 m long, with its invert 2498.8 at the fitting.
    fn fitting(family: &str, ty: &str, pipes: &[(&str, bool, f64, u32)]) -> (Project, Node) {
        let mut p = Project::new("F17-05", "EPSG:32717");
        let mut centre = node_at(family, ty, "AX-1", 0.0, 0.0);
        centre
            .attrs
            .insert("diametro_nominal".into(), Value::Int(200));
        centre
            .attrs
            .insert("material".into(), Value::Text("PVC".into()));
        let centre_id = p.add_node(centre).unwrap();
        for (i, (code, incoming, azimuth, dn)) in pipes.iter().enumerate() {
            let (dx, dy) = (
                10.0 * azimuth.to_radians().cos(),
                10.0 * azimuth.to_radians().sin(),
            );
            let far = p
                .add_node(node_at(
                    "agua.arqueta",
                    "medidor",
                    &format!("AQ-{i}"),
                    dx,
                    dy,
                ))
                .unwrap();
            let at = |x: f64, y: f64| crate::geom::P3::new(758_000.0 + x, 9_797_000.0 + y, 2498.8);
            let (from, to, path) = if *incoming {
                (far, centre_id, vec![at(dx, dy), at(0.0, 0.0)])
            } else {
                (centre_id, far, vec![at(0.0, 0.0), at(dx, dy)])
            };
            p.add_link(Link {
                id: crate::model::ElementId::new(0, 0),
                family: "agua.tuberia".into(),
                ty: "conduccion".into(),
                code: code.to_string(),
                from,
                to,
                path,
                d_mm: *dn,
                attrs: BTreeMap::new(),
                datos: BTreeMap::new(),
                estado: crate::model::EstadoObjeto::Pendiente,
                observaciones: Vec::new(),
                cota_solera_inicio: None,
                cota_solera_fin: None,
                modelo: None,
                deleted: false,
                sin_dato: Vec::new(),
                height_reference: Some(crate::model::DeclaredHeightReference::new(
                    crate::model::HeightReference::Solera,
                    "prueba",
                )),
            })
            .unwrap();
        }
        let n = p.node(centre_id).unwrap().clone();
        (p, n)
    }

    #[test]
    fn the_fitting_recipes_load_and_agree_with_the_registry() {
        for name in FITTING_RECIPES {
            let r = recipe(name);
            assert_eq!(r.recipe.unit_mismatches(), Vec::<String>::new(), "{name}");
            assert_eq!(r.module_bytes.len(), 1, "{name} imports redes_mallas.py");
            assert_ne!(r.recipe.placement, Placement::Object, "{name}");
        }
    }

    /// F20-04 (council of 30/11): a shape of the fitting, valve and hydrant recipes is amber
    /// unless its ficha cites a source for it (docs/familias/fichas/comun.accesorio.md,
    /// agua.valvula.md, agua.hidrante.md); segments only set how smooth the mesh is.
    #[test]
    fn every_shape_of_the_fittings_without_a_source_is_amber() {
        let sourced: &[(&str, &[&str])] = &[
            ("build_elbow", &[]),
            ("build_tee", &[]),
            ("build_reducer", &[]),
            (
                "build_valve",
                &[
                    "box_barrel_height_m",
                    "box_barrel_od_m",
                    "box_barrel_id_m",
                    "box_lid_thickness_m",
                    "guide_pipe_od_m",
                    "guide_pipe_material",
                    "operating_nut_m",
                    "operator_material",
                ],
            ),
            ("build_air_valve", &["saddle_material"]),
            (
                "build_purge_valve",
                &["tee_material", "nut_m", "operator_material"],
            ),
            (
                "build_hydrant",
                &["outlet_dn_mm", "buried_material", "paint_material"],
            ),
        ];
        let mesh_resolution = ["segments", "steps_per_quarter"];
        for (name, with_source) in sourced {
            let r = recipe(name);
            for (param, source) in &r.recipe.params {
                let ParamSource::Shape { unsourced, .. } = source else {
                    continue;
                };
                let amber = !with_source.contains(&param.as_str())
                    && !mesh_resolution.contains(&param.as_str());
                assert_eq!(*unsourced, amber, "{name}: {param}");
            }
        }
    }

    #[test]
    fn an_elbow_turns_with_its_pipes_and_equal_elbows_share_one_piece() {
        let r = recipe("build_elbow");
        // Heading east then north, and heading north then west: both a 90° left turn.
        let (p1, east) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, 90.0, 200)],
        );
        let (p2, north) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-7", true, -90.0, 200), ("TB-8", false, 180.0, 200)],
        );
        let a = r.recipe.params_for_node(&p1, &east).unwrap();
        let b = r.recipe.params_for_node(&p2, &north).unwrap();
        assert_eq!(
            a["ports"], b["ports"],
            "codes and heading are not in the piece"
        );
        assert_eq!(r.key(&a), r.key(&b));
        assert_eq!(a["ports"][0]["name"], "boca__1");
        assert_eq!(a["ports"][1]["azimuth_deg"], Json::from(90.0));

        let f1 = node_port_frame(&p1, &east).unwrap();
        let f2 = node_port_frame(&p2, &north).unwrap();
        assert!(f1.rotation_deg.abs() < 1e-9, "{f1:?}");
        assert!((f2.rotation_deg - 90.0).abs() < 1e-9, "{f2:?}");
        assert_eq!(f2.ports[1].link, "TB-8");
        assert!((f1.reference_invert_m - 2498.8).abs() < 1e-9);
    }

    #[test]
    fn a_bend_is_drawn_to_the_recipe_step() {
        let r = recipe("build_elbow");
        let (p, n) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, 44.7, 200)],
        );
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(set["ports"][1]["azimuth_deg"], Json::from(45.0));
    }

    #[test]
    fn the_reference_of_a_tee_is_on_its_run_whatever_the_codes() {
        let r = recipe("build_tee");
        // The branch sorts first by code; the run is TB-5 (in) and TB-6 (out).
        let (p, mut n) = fitting(
            "comun.accesorio",
            "tee",
            &[
                ("TB-0", false, 90.0, 100),
                ("TB-5", true, 180.0, 200),
                ("TB-6", false, 0.0, 200),
            ],
        );
        n.attrs.insert("dn_ramal".into(), Value::Int(100));
        let frame = node_port_frame(&p, &n).unwrap();
        let links: Vec<&str> = frame.ports.iter().map(|q| q.link.as_str()).collect();
        assert_eq!(links, ["TB-5", "TB-6", "TB-0"]);
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        let names: Vec<&str> = set["ports"]
            .as_array()
            .unwrap()
            .iter()
            .map(|q| q["name"].as_str().unwrap())
            .collect();
        assert_eq!(names, ["boca__1", "boca__2", "boca__3"]);
        assert_eq!(set["ports"][2]["dn_mm"], Json::from(100));
    }

    #[test]
    fn a_tee_short_of_its_branch_pipe_bakes_with_an_open_outlet() {
        let r = recipe("build_tee");
        let (p, mut n) = fitting(
            "comun.accesorio",
            "tee",
            &[("TB-1", true, 180.0, 110), ("TB-2", false, 0.3, 110)],
        );
        n.attrs.insert("dn_ramal".into(), Value::Int(110));
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(
            set["ports"],
            serde_json::json!([
                { "name": "boca__1", "azimuth_deg": 180.0, "dn_mm": 110 },
                { "name": "boca__2", "azimuth_deg": 0.0, "dn_mm": 110 },
                { "name": "libre__3", "azimuth_deg": 90.0, "dn_mm": null, "free": true },
            ])
        );

        // Two pipes at a right angle: the missing port may be either end of the run.
        let (p, mut n) = fitting(
            "comun.accesorio",
            "tee",
            &[("TB-1", true, 180.0, 110), ("TB-2", false, 90.0, 110)],
        );
        n.attrs.insert("dn_ramal".into(), Value::Int(110));
        let missing = r.recipe.params_for_node(&p, &n).unwrap_err();
        assert!(missing[0].starts_with(PORTS_MISSING), "{missing:?}");
    }

    #[test]
    fn a_fitting_without_its_pipes_keeps_the_fallback_and_says_why() {
        let elbow = recipe("build_elbow");
        let (p, n) = fitting("comun.accesorio", "codo", &[("TB-1", true, 180.0, 200)]);
        assert!(elbow.recipe.applies_to(&n));
        let missing = elbow.recipe.params_for_node(&p, &n).unwrap_err();
        assert_eq!(
            missing,
            vec!["conexiones (1 tramos conectados; la pieza tiene 2 bocas)".to_string()]
        );

        let r = recipe("build_valve");
        let (mut p, n) = fitting(
            "agua.valvula",
            "compuerta",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, 0.0, 200)],
        );
        assert!(r.recipe.params_for_node(&p, &n).is_ok());
        for l in p.links.iter_mut() {
            l.sin_dato.push(COTA_SOLERA.into());
        }
        let missing = r.recipe.params_for_node(&p, &n).unwrap_err();
        assert!(
            missing[0].contains("TB-1: el tramo no trae cota"),
            "{missing:?}"
        );
    }

    #[test]
    fn one_valve_recipe_draws_the_subtypes_it_lists_and_names_them() {
        let r = recipe("build_valve");
        for (ty, drawn) in [
            ("compuerta", true),
            ("mariposa", true),
            ("retencion", true),
            ("aire", false),
            ("purga", false),
        ] {
            let n = node_at("agua.valvula", ty, "VL-1", 0.0, 0.0);
            assert_eq!(r.recipe.applies_to(&n), drawn, "{ty}");
        }
        let (p, mut n) = fitting(
            "agua.valvula",
            "mariposa",
            &[("TB-1", true, 180.0, 150), ("TB-2", false, 0.0, 150)],
        );
        n.attrs
            .insert("material".into(), Value::Text("hierro_ductil".into()));
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(set["subtype"], Json::from("mariposa"));
    }

    /// F20-04: the box depth is read only for a valve whose design declares its box, so buried
    /// valves without one stay one piece at any depth; the inspector says where each came from.
    #[test]
    fn a_valve_box_reads_the_depth_only_when_the_design_declares_it() {
        let r = recipe("build_valve");
        let pipes = [("TB-1", true, 180.0, 150), ("TB-2", false, 0.0, 150)];
        let (p, shallow) = fitting("agua.valvula", "compuerta", &pipes);
        let (_, mut deep) = fitting("agua.valvula", "compuerta", &pipes);
        deep.z_rim += 0.7;
        let a = r.recipe.params_for_node(&p, &shallow).unwrap();
        let b = r.recipe.params_for_node(&p, &deep).unwrap();
        assert_eq!(a["box_depth_m"], Json::Null);
        assert_eq!(
            r.key(&a),
            r.key(&b),
            "without a box the depth is not in the piece"
        );
        assert_eq!(a["origins"]["valve_box"], Json::from(ORIGIN_NONE));
        assert_eq!(a["origins"]["box_depth_m"], Json::from(ORIGIN_NONE));

        let mut boxed = shallow.clone();
        boxed
            .attrs
            .insert("caja_valvula".into(), Value::Text("hierro_fundido".into()));
        let set = r.recipe.params_for_node(&p, &boxed).unwrap();
        assert_eq!(set["valve_box"], Json::from("hierro_fundido"));
        assert_eq!(set["box_depth_m"], Json::from(1.2));
        assert_eq!(
            set["origins"]["box_depth_m"],
            Json::from(ORIGIN_RIM_MINUS_INVERT)
        );

        boxed.sin_dato.push(COTA_TAPA.into());
        let set = r.recipe.params_for_node(&p, &boxed).unwrap();
        assert_eq!(
            set["box_depth_m"],
            Json::Null,
            "a box without a rim is not drawn"
        );
        assert_eq!(set["origins"]["box_depth_m"], Json::from(ORIGIN_NONE));
    }

    /// F20-07 (fichas comun.reja, saneamiento.reactor, saneamiento.sedimentador,
    /// saneamiento.laguna): no read source gives the materials of the wastewater units, so they
    /// are `sin_dato`; the bar depth and the inlet height are the design's when it declares them,
    /// and the inlet height falls back on the 0,20 m that RAS and OS.090 give; the anaerobic pond
    /// is drawn by the pond recipe, and its ground band only draws.
    #[test]
    fn the_wastewater_units_have_no_invented_material_and_cite_the_inlet_height() {
        let cases: [(&str, &[&str]); 4] = [
            ("build_plant_screen", &["channel_material", "bar_material"]),
            (
                "build_plant_grit_chamber",
                &["gate_material", "drain_material"],
            ),
            (
                "build_plant_uasb",
                &["hood_material", "launder_material", "inlet_material"],
            ),
            (
                "build_plant_clarifier",
                &["launder_material", "metal_material", "drain_material"],
            ),
        ];
        for (name, without_value) in cases {
            let r = recipe(name);
            for param in without_value {
                assert_eq!(
                    r.recipe.params[*param],
                    ParamSource::NoValue,
                    "{name}: {param}"
                );
            }
            assert_eq!(r.recipe.unit_mismatches(), Vec::<String>::new(), "{name}");
        }
        for (name, param, key, cited) in [
            (
                "build_plant_screen",
                "bar_depth_m",
                "profundidad_barra",
                false,
            ),
            (
                "build_plant_uasb",
                "inlet_clearance_m",
                "altura_alimentacion",
                true,
            ),
        ] {
            let ParamSource::OptionalAttribute {
                key: read,
                when_missing,
                ..
            } = &recipe(name).recipe.params[param]
            else {
                panic!("{name}: {param} is not an optional attribute");
            };
            assert_eq!(read, key);
            assert_eq!(
                cited_source(when_missing).is_some(),
                cited,
                "{name}: {param}"
            );
            assert_eq!(is_unsourced_shape(when_missing), !cited, "{name}: {param}");
            let origin_without_attribute = origin_when_design_lacks(name, param, key);
            assert_eq!(
                origin_without_attribute.starts_with(ORIGIN_RECIPE_CITED)
                    && origin_without_attribute.contains("E.4.7.7.4"),
                cited,
                "{name}: {origin_without_attribute}"
            );
            assert_eq!(
                origin_without_attribute == ORIGIN_RECIPE_UNSOURCED,
                !cited,
                "{name}: {origin_without_attribute}"
            );
        }
        let pond = recipe("build_pond");
        assert!(pond.recipe.subtypes.iter().any(|s| s == "anaerobia"));
        assert!(matches!(
            pond.recipe.params["bed_thickness_m"],
            ParamSource::Shape { drawing: true, .. }
        ));
        // Council of 01/12 on F20-07: the ground band under the pond only draws, so no row of the
        // pond's breakdown has a quantity it could feed.
        assert!(pond.recipe.breakdown.values().all(|c| matches!(
            c.measure,
            crate::breakdown::Measure::Missing | crate::breakdown::Measure::NotCounted
        )));
    }

    /// The origin the inspector shows for `param` of the recipe `name` when the object lacks the
    /// optional attribute `key` and has every other datum.
    fn origin_when_design_lacks(name: &str, param: &str, key: &str) -> String {
        let set = recipe(name)
            .recipe
            .resolve(None, |source| match source {
                ParamSource::Attribute { key: read, .. } if read == key => Err(read.clone()),
                _ => Ok(Json::from(1.0)),
            })
            .unwrap();
        set["origins"][param]
            .as_str()
            .unwrap_or_default()
            .to_string()
    }

    /// F20-06: in the drinking-water plant recipes every shape no read source gives is amber, the
    /// materials no source gives are `sin_dato`, and the end gap of the flocculator baffles and
    /// the filter gravel are the design's when it declares them.
    #[test]
    fn the_water_plant_shapes_without_a_source_are_amber_and_unknown_materials_have_no_value() {
        let cases: [(&str, &[&str], &[&str]); 8] = [
            ("build_plant_mixer", &[], &[]),
            ("build_parshall_flume", &[], &[]),
            ("build_plant_flocculator", &[], &["baffle_material"]),
            (
                "build_plant_sedimentator",
                &["diffuser_offset_m"],
                &["diffuser_material", "launder_material", "drain_material"],
            ),
            (
                "build_plant_filter",
                &["gravel_material"],
                &["false_floor_material", "trough_material"],
            ),
            ("build_plant_contact_tank", &[], &[]),
            ("build_disinfection", &[], &["pump_material"]),
            (
                "build_plant_drying_bed",
                &["gravel_material", "sand_material"],
                &["drain_material"],
            ),
        ];
        let mesh_resolution = ["segments"];
        for (name, sourced, without_value) in cases {
            let r = recipe(name);
            for (param, source) in &r.recipe.params {
                match source {
                    ParamSource::Shape { unsourced, .. } => {
                        let amber = !sourced.contains(&param.as_str())
                            && !mesh_resolution.contains(&param.as_str());
                        assert_eq!(*unsourced, amber, "{name}: {param}");
                    }
                    ParamSource::NoValue => {
                        assert!(without_value.contains(&param.as_str()), "{name}: {param}")
                    }
                    _ => {}
                }
            }
            for param in without_value {
                assert_eq!(
                    r.recipe.params[*param],
                    ParamSource::NoValue,
                    "{name}: {param}"
                );
            }
            assert!(
                optional_attribute_problems(&r.recipe.params).is_empty(),
                "{name}"
            );
        }
        for (name, param, key) in [
            ("build_plant_flocculator", "baffle_gap_m", "paso_pantalla"),
            ("build_plant_filter", "gravel_depth_m", "espesor_grava"),
        ] {
            let r = recipe(name);
            let ParamSource::OptionalAttribute {
                key: read,
                when_missing,
                ..
            } = &r.recipe.params[param]
            else {
                panic!("{name}: {param} is not an optional attribute");
            };
            assert_eq!(read, key);
            assert!(is_unsourced_shape(when_missing), "{name}: {param}");
            assert_eq!(r.recipe.unit_mismatches(), Vec::<String>::new(), "{name}");
        }
        assert!(
            cited_source(&recipe("build_plant_sedimentator").recipe.params["diffuser_offset_m"])
                .is_some_and(|c| c.contains("C.S.1"))
        );
        // Council of 01/12 on F20-06 (Q2): the drying-bed layers cite the sources that name
        // them, not the subtype's name.
        let drying_bed = recipe("build_plant_drying_bed");
        for layer in ["gravel_material", "sand_material"] {
            let cited = cited_source(&drying_bed.recipe.params[layer]).unwrap_or_default();
            assert!(
                cited.contains("E.4.10.7.3") && cited.contains("OS.090"),
                "{layer}: {cited}"
            );
        }
    }

    /// Council of 01/12 on F20-04 (Q2): the valve box and the 6" guide pipe are drawn with AyA's
    /// minimums and EMCALI's guide pipe, cited in the recipe and named in the origins; the guide
    /// pipe wall stays amber.
    #[test]
    fn the_valve_box_shapes_cite_their_source_and_the_wall_stays_amber() {
        let r = recipe("build_valve");
        let pipes = [("TB-1", true, 180.0, 150), ("TB-2", false, 0.0, 150)];
        let (p, n) = fitting("agua.valvula", "compuerta", &pipes);
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        let origin = |k: &str| set["origins"][k].as_str().unwrap_or_default().to_string();
        for (param, cited) in [
            ("box_barrel_height_m", "AyA"),
            ("box_barrel_od_m", "AyA"),
            ("box_barrel_id_m", "AyA"),
            ("box_lid_thickness_m", "AyA"),
            ("operating_nut_m", "AyA"),
            ("guide_pipe_od_m", "EMCALI"),
            ("guide_pipe_material", "EMCALI"),
        ] {
            let o = origin(param);
            assert!(o.starts_with(ORIGIN_RECIPE_CITED), "{param}: {o}");
            assert!(o.contains(cited), "{param}: {o}");
            assert!(origin_is_sourced(&o), "{param}");
        }
        assert_eq!(origin("guide_pipe_wall_m"), ORIGIN_RECIPE_UNSOURCED);
        assert!(!origin_is_sourced(ORIGIN_RECIPE_UNSOURCED));
        assert!(origin_is_sourced(ORIGIN_RIM_MINUS_INVERT));

        let both = BTreeMap::from([
            (
                "s".to_string(),
                serde_json::from_value::<ParamSource>(serde_json::json!({
                    "desde": "forma", "valor": 1, "sin_fuente": true, "fuente": "X"
                }))
                .unwrap(),
            ),
            ("o".to_string(), ParamSource::Origins),
        ]);
        assert_eq!(optional_attribute_problems(&both).len(), 1);
    }

    #[test]
    fn a_valve_that_ends_a_line_bakes_with_a_free_far_flange() {
        let valve = recipe("build_valve");
        let (p, n) = fitting("agua.valvula", "compuerta", &[("TB-1", true, 90.0, 150)]);
        let set = valve.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(
            set["ports"],
            serde_json::json!([
                { "name": "entrada__1", "azimuth_deg": 180.0, "dn_mm": 150 },
                { "name": "salida__2", "azimuth_deg": 0.0, "dn_mm": null },
            ])
        );
        let (p, n) = fitting("agua.valvula", "retencion", &[("TB-1", false, 0.0, 150)]);
        let set = valve.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(
            set["ports"][1]["name"],
            Json::from("entrada__2"),
            "flow comes from the free end"
        );

        // A reducer has no free end: which side gets which DN would be a guess.
        let reducer = recipe("build_reducer");
        let (p, mut n) = fitting("comun.accesorio", "reduccion", &[("TB-1", true, 0.0, 200)]);
        n.attrs.insert("dn_salida".into(), Value::Int(150));
        let missing = reducer.recipe.params_for_node(&p, &n).unwrap_err();
        assert!(missing[0].starts_with(PORTS_MISSING), "{missing:?}");
    }

    #[test]
    fn an_air_valve_needs_the_dn_of_the_main_it_sits_on() {
        let r = recipe("build_air_valve");
        let (mut p, n) = fitting(
            "agua.valvula",
            "aire",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, 0.0, 200)],
        );
        assert!(r.recipe.params_for_node(&p, &n).is_ok());
        p.links[0]
            .sin_dato
            .push(crate::model::DIAMETRO_NOMINAL.into());
        let missing = r.recipe.params_for_node(&p, &n).unwrap_err();
        assert!(missing[0].contains("el tramo no trae DN"), "{missing:?}");
    }

    #[test]
    fn a_port_framed_piece_turns_with_its_pipes_and_sits_on_the_pipe_invert() {
        let (p, mut n) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, -90.0, 200), ("TB-2", false, 180.0, 200)],
        );
        // The object's own elevations disagree with its pipes: the piece follows the pipes.
        n.z_invert = 2497.0;
        n.attrs.insert("giro".into(), Value::Num(33.0));
        let mut piece = Entrada {
            id: "comun.accesorio.codo-x".into(),
            familia: "comun.accesorio".into(),
            subtipo: Some("codo".into()),
            dn_mm: Some(200),
            archivo: String::new(),
            escala: 1.0,
            triangulos: 0,
            dimensiones_m: [0.0; 3],
            bytes: 0,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            anclas: BTreeMap::from([(biblioteca::ANCLA_SOLERA.to_string(), [0.0f32, 0.0, 0.0])]),
            extras: BTreeMap::new(),
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        };
        let by_object = model_placement(&p, &n, &piece);
        assert_eq!(by_object.rotation_deg, 33.0, "no frame extra: the giro");
        assert!((by_object.base_m - 2497.0).abs() < 1e-9);

        piece
            .extras
            .insert(PLACEMENT_EXTRA.into(), "puertos".into());
        let on_pipe = model_placement(&p, &n, &piece);
        assert!((on_pipe.rotation_deg - 90.0).abs() < 1e-9, "{on_pipe:?}");
        assert!((on_pipe.base_m - 2498.8).abs() < 1e-9, "{on_pipe:?}");

        piece
            .extras
            .insert(PLACEMENT_EXTRA.into(), "puertos_en_objeto".into());
        let on_object = model_placement(&p, &n, &piece);
        assert!((on_object.rotation_deg - 90.0).abs() < 1e-9);
        assert!((on_object.base_m - 2497.0).abs() < 1e-9);
    }

    fn baked_elbow(rule: PortFrameRule) -> Entrada {
        let mut extras = BTreeMap::from([(PLACEMENT_EXTRA.to_string(), "puertos".to_string())]);
        if let Some(frame) = rule.extra_value() {
            extras.insert(FRAME_EXTRA.into(), frame.into());
        }
        Entrada {
            id: "comun.accesorio.codo-x".into(),
            familia: "comun.accesorio".into(),
            subtipo: Some("codo".into()),
            dn_mm: Some(200),
            archivo: String::new(),
            escala: 1.0,
            triangulos: 0,
            dimensiones_m: [0.0; 3],
            bytes: 0,
            volumen_m3: None,
            area_m2: None,
            cerrada: None,
            anclas: BTreeMap::from([
                (biblioteca::ANCLA_SOLERA.to_string(), [0.0f32, 0.0, 0.0]),
                ("boca__1".to_string(), [-0.3f32, 0.0, 0.1]),
                ("boca__2".to_string(), [0.0f32, 0.3, 0.1]),
            ]),
            extras,
            despiece: Vec::new(),
            sin_despiece: None,
            licencia: None,
            autor: None,
        }
    }

    /// F20-13: a left and a right elbow of the same angle are one piece; the right one is the
    /// left one turned, framed from its other end, and each port meets its own pipe.
    #[test]
    fn a_left_and_a_right_elbow_are_one_piece_turned() {
        let r = recipe("build_elbow");
        assert_eq!(r.recipe.port_frame_rule(), PortFrameRule::HandFree);
        let (p_left, left) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, 90.0, 200)],
        );
        let (p_right, right) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, -90.0, 200)],
        );
        let a = r.recipe.params_for_node(&p_left, &left).unwrap();
        let b = r.recipe.params_for_node(&p_right, &right).unwrap();
        assert_eq!(a["ports"], b["ports"]);
        assert_eq!(r.key(&a), r.key(&b), "the hand is not in the piece");
        assert_eq!(b["ports"][1]["azimuth_deg"], Json::from(90.0));

        let (p_45, at_45) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, -45.0, 200)],
        );
        let c = r.recipe.params_for_node(&p_45, &at_45).unwrap();
        assert_ne!(r.key(&a), r.key(&c), "the angle is: a piece is never bent");

        let piece = baked_elbow(PortFrameRule::HandFree);
        let turned = model_placement(&p_right, &right, &piece);
        assert!((turned.rotation_deg - 90.0).abs() < 1e-9, "{turned:?}");
        let by_flow = model_placement(&p_right, &right, &baked_elbow(PortFrameRule::ByFlow));
        assert!(by_flow.rotation_deg.abs() < 1e-9, "{by_flow:?}");
        let anchors = piece_anchors(&p_right, &right, &piece);
        assert_eq!(
            anchors["boca__TB-2"],
            [-0.3, 0.0, 0.1],
            "the reference port"
        );
        assert_eq!(anchors["boca__TB-1"], [0.0, 0.3, 0.1]);
        assert!(!anchors.contains_key("boca__1"));
    }

    /// F20-13: the inspector says whether a piece comes from the shared library or the project's.
    #[test]
    fn a_piece_says_which_library_it_comes_from() {
        let mut piece = baked_elbow(PortFrameRule::HandFree);
        assert_eq!(piece_library_line(&piece), None, "not baked by a recipe");
        piece.extras.insert(
            format!("{EXTRAS_PREFIX}clave"),
            "239c4c5b8ab8a1b92c4c59c57cd10821".into(),
        );
        assert_eq!(
            piece_library_line(&piece).unwrap(),
            "biblioteca del proyecto · clave 239c4c5b8ab8"
        );
        piece
            .extras
            .insert(SHARED_EXTRA.into(), SHARED_VALUE.into());
        piece.extras.insert(
            SPEC_EXTRA.into(),
            "catálogo Plastigama · Presión E/C; ficha (2021); pág. 2".into(),
        );
        assert!(
            piece_library_line(&piece)
                .unwrap()
                .starts_with("biblioteca compartida (catálogo,")
        );
    }

    /// Consejo de F20-13 (B2): a shared piece drawn without a catalogue row does not say
    /// «catálogo».
    #[test]
    fn a_shared_piece_without_a_catalogue_row_says_so() {
        let mut piece = baked_elbow(PortFrameRule::HandFree);
        piece.extras.insert(
            format!("{EXTRAS_PREFIX}clave"),
            "239c4c5b8ab8a1b92c4c59c57cd10821".into(),
        );
        piece
            .extras
            .insert(SHARED_EXTRA.into(), SHARED_VALUE.into());
        for spec in [None, Some(NO_MANUFACTURER_SPEC)] {
            match spec {
                Some(line) => piece.extras.insert(SPEC_EXTRA.into(), line.into()),
                None => piece.extras.remove(SPEC_EXTRA),
            };
            let line = piece_library_line(&piece).unwrap();
            assert!(
                line.starts_with("biblioteca compartida (sin catálogo"),
                "{spec:?}: {line}"
            );
        }
    }

    /// F20-13: «PVC» or «pvc», 200 or 200.0, a tee whose branch comes in or goes out to either
    /// side: the same catalogue piece in any project.
    #[test]
    fn a_piece_on_a_line_is_the_same_however_a_project_writes_it() {
        let r = recipe("build_tee");
        let (p1, mut n1) = fitting(
            "comun.accesorio",
            "tee",
            &[
                ("TB-1", true, 180.0, 200),
                ("TB-2", false, 0.0, 200),
                ("TB-3", false, 90.0, 100),
            ],
        );
        n1.attrs.insert("dn_ramal".into(), Value::Int(100));
        let (p2, mut n2) = fitting(
            "comun.accesorio",
            "tee",
            &[
                ("CL-7", false, 0.0, 200),
                ("CL-8", true, -90.0, 100),
                ("CL-9", true, 180.0, 200),
            ],
        );
        n2.attrs
            .insert("diametro_nominal".into(), Value::Num(200.0));
        n2.attrs
            .insert("material".into(), Value::Text("pvc".into()));
        n2.attrs.insert("dn_ramal".into(), Value::Num(100.0));
        let a = r.recipe.params_for_node(&p1, &n1).unwrap();
        let b = r.recipe.params_for_node(&p2, &n2).unwrap();
        assert_eq!(a["material"], Json::from("pvc"));
        assert_eq!(a["dn_mm"], Json::from(200.0));
        assert_eq!(a, b);
        assert_eq!(r.key(&a), r.key(&b));
    }

    /// F20-13: only a piece on a line that reads nothing of its site goes to the shared library;
    /// a valve with its box reads its depth and a manhole its pipes, so they stay in the project.
    #[test]
    fn only_pieces_that_read_nothing_of_their_site_are_shared() {
        let elbow = recipe("build_elbow");
        let (p, n) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 200), ("TB-2", false, 90.0, 200)],
        );
        assert!(
            elbow
                .recipe
                .is_shared(&elbow.recipe.params_for_node(&p, &n).unwrap())
        );

        let valve = recipe("build_valve");
        let (p, mut n) = fitting(
            "agua.valvula",
            "compuerta",
            &[("TB-1", true, 180.0, 150), ("TB-2", false, 0.0, 150)],
        );
        assert!(
            valve
                .recipe
                .is_shared(&valve.recipe.params_for_node(&p, &n).unwrap())
        );
        n.attrs
            .insert("caja_valvula".into(), Value::Text("hierro_fundido".into()));
        let boxed = valve.recipe.params_for_node(&p, &n).unwrap();
        assert!(!boxed["box_depth_m"].is_null());
        assert!(!valve.recipe.is_shared(&boxed), "the box reads the depth");

        let manhole = repo_recipe();
        let set = manhole
            .recipe
            .params_for_node(&demo(), &self::manhole())
            .unwrap();
        assert!(!manhole.recipe.is_shared(&set));
    }

    /// The chain demo's in-line valves share one piece, even where the pipe turns at the valve;
    /// the one that ends the line (VL-112, one pipe) gets its own, with a free far flange.
    #[test]
    fn the_chain_demo_valves_bake_to_few_pieces() {
        let p = crate::demo_cadena::cadena().unwrap();
        let gate = recipe("build_valve");
        let mut keys = std::collections::BTreeSet::new();
        let mut lacking = Vec::new();
        for n in p.nodes.iter().filter(|n| gate.recipe.applies_to(n)) {
            match gate.recipe.params_for_node(&p, n) {
                Ok(set) => {
                    keys.insert(gate.key(&set));
                }
                Err(m) => lacking.push((n.code.clone(), m)),
            }
        }
        assert!(lacking.is_empty(), "{lacking:?}");
        assert_eq!(
            keys.len(),
            2,
            "eleven in-line valves and the end of the line"
        );
        let air = recipe("build_air_valve");
        let vl001 = p.node_by_code("VL-001").unwrap();
        assert!(air.recipe.params_for_node(&p, vl001).is_ok());
    }

    #[test]
    fn editing_the_shared_mesh_module_invalidates_the_fitting_pieces() {
        let r = recipe("build_elbow");
        let set = ParamSet::from([("dn_mm".to_string(), Json::from(200))]);
        let mut edited = r.clone();
        edited.module_bytes[0].extend_from_slice(b"\n# edited\n");
        assert_ne!(
            r.key(&set),
            edited.key(&set),
            "redes_mallas.py is in the key"
        );
    }

    fn demo_catalogue(file: &str) -> catalogue::Catalogue {
        let path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../../demo/catalogos")
            .join(file);
        catalogue::parse_catalogue(&std::fs::read_to_string(path).unwrap()).unwrap()
    }

    const PVC_CATALOGUE: &str = "pvc-plastigama-presion-ec.catalogo.json";
    const HDPE_CATALOGUE: &str = "pead-pavco-ntp-iso-4427.catalogo.json";

    use crate::catalogue::{Assignment, Network};

    fn assign(p: &mut Project, network: Network, c: catalogue::Catalogue) {
        p.catalogos
            .retain(|a| !(a.red == network && a.material() == c.material));
        p.catalogos.push(catalogue::AssignedCatalogue {
            red: network,
            asignacion: Assignment::Red,
            archivo: "catalogo.json".into(),
            catalogo: c,
        });
    }

    /// The chain demo's water pipe TB-003 as `material` DN `dn` of class `class`.
    fn water_pipe(p: &Project, material: &str, dn: u32, class: Option<&str>) -> Link {
        let mut l = p.link_by_code("TB-003").unwrap().clone();
        l.d_mm = dn;
        l.attrs
            .insert("diametro_nominal".into(), Value::Num(f64::from(dn)));
        l.attrs
            .insert("material".into(), Value::Text(material.into()));
        match class {
            Some(c) => l
                .attrs
                .insert("clase_tuberia".into(), Value::Text(c.into())),
            None => l.attrs.remove("clase_tuberia"),
        };
        l
    }

    const PVC_CLASS: &str = "S 16 (0,80 MPa)";

    /// F20-03: the pipe recipe draws every joint of the catalogue that couples or flanges plain
    /// ends, so the row's joint reaches the piece instead of the recipe's shape table.
    #[test]
    fn a_coupled_or_flanged_joint_of_the_catalogue_reaches_the_pipe() {
        use crate::catalogue::Joint;
        let r = pipe_recipe();
        let mut p = crate::demo_cadena::cadena().unwrap();
        let l = water_pipe(&p, "PVC", 110, Some(PVC_CLASS));
        for (joint, drawn) in [
            (Joint::Electrofusion, "electrofusion"),
            (Joint::Mechanical, "mecanica"),
            (Joint::Flange, "brida"),
        ] {
            let mut c = demo_catalogue(PVC_CATALOGUE);
            c.pipes
                .iter_mut()
                .find(|q| q.dn == 110.0 && q.class == PVC_CLASS)
                .unwrap()
                .joints = vec![joint];
            assign(&mut p, Network::Agua, c);
            let set = r.recipe.params_for_link(&p, &l).unwrap();
            assert_eq!(set["joint_type"], Json::from(drawn));
            assert_eq!(
                set["specification"]["joint_type"],
                Json::from(FROM_CATALOGUE)
            );
        }
    }

    #[test]
    fn two_catalogues_give_the_same_pipe_two_pieces_with_their_measures() {
        let r = pipe_recipe();
        let mut p = crate::demo_cadena::cadena().unwrap();
        assign(&mut p, Network::Agua, demo_catalogue(PVC_CATALOGUE));
        let l = water_pipe(&p, "PVC", 110, Some(PVC_CLASS));
        let first = r.recipe.params_for_link(&p, &l).unwrap();
        assert_eq!(first["outside_diameter_m"], Json::from(0.11));
        assert_eq!(first["inner_diameter_m"], Json::from(0.1032));
        assert_eq!(first["wall_thickness_m"], Json::from(0.0034));
        assert_eq!(first["segment_length_m"], Json::from(6.0));
        assert_eq!(first["joint_type"], Json::from("cementada"));
        let spec = &first["specification"];
        let line = spec[SPEC_SOURCE_KEY].as_str().unwrap();
        assert!(line.starts_with("catálogo Plastigama"), "{line}");
        assert!(line.contains("Rev.: 2021-11-07"), "the edition: {line}");
        assert!(line.contains("pág. 2"), "the row's table and page: {line}");
        for name in [
            "outside_diameter_m",
            "inner_diameter_m",
            "wall_thickness_m",
            "segment_length_m",
            "joint_type",
        ] {
            assert_eq!(spec[name], Json::from(FROM_CATALOGUE), "{name}");
        }

        let mut other = demo_catalogue(PVC_CATALOGUE);
        other.manufacturer = "Otro fabricante".into();
        let row = other
            .pipes
            .iter_mut()
            .find(|q| q.dn == 110.0 && q.class == PVC_CLASS)
            .unwrap();
        row.inside_diameter_mm = Measure::Value(102.4);
        row.wall_mm = Measure::Value(3.8);
        assign(&mut p, Network::Agua, other);
        let second = r.recipe.params_for_link(&p, &l).unwrap();
        assert_eq!(second["inner_diameter_m"], Json::from(0.1024));
        assert_eq!(second["wall_thickness_m"], Json::from(0.0038));
        assert!(
            second["specification"][SPEC_SOURCE_KEY]
                .as_str()
                .unwrap()
                .starts_with("catálogo Otro fabricante")
        );
        assert_ne!(
            r.key(&first),
            r.key(&second),
            "another catalogue, another piece"
        );
    }

    /// F15-10b: the recipe JSON lets a catalogue fallback be a source only the recipe resolves;
    /// without a catalogue row it reached the object's data and panicked.
    #[test]
    fn a_catalogue_fallback_that_is_not_a_datum_is_reported_not_a_panic() {
        let mut r = pipe_recipe();
        let p = crate::demo_cadena::cadena().unwrap();
        let l = water_pipe(&p, "PVC", 110, Some(PVC_CLASS));
        let node = p.nodes.iter().find(|n| !n.deleted).unwrap();
        for fallback in [ParamSource::Origins, ParamSource::Specification] {
            r.recipe.params.insert(
                "odd_m".into(),
                ParamSource::Catalogue {
                    field: CatalogueField::Wall,
                    unit: None,
                    drawable: Vec::new(),
                    without_entry: Box::new(fallback.clone()),
                    when_gap: Box::new(fallback),
                },
            );
            let lacking = r.recipe.params_for_link(&p, &l).unwrap_err();
            assert!(lacking.contains(&FALLBACK_NOT_A_DATUM.to_string()));
            let lacking = r.recipe.params_for_node(&p, node).unwrap_err();
            assert!(lacking.contains(&FALLBACK_NOT_A_DATUM.to_string()));
        }
    }

    #[test]
    fn without_a_catalogue_the_pipe_is_drawn_and_labelled_without_manufacturer_spec() {
        let r = pipe_recipe();
        let p = crate::demo_cadena::cadena().unwrap();
        let l = water_pipe(&p, "PVC", 110, Some(PVC_CLASS));
        let set = r.recipe.params_for_link(&p, &l).unwrap();
        assert_eq!(set["outside_diameter_m"], Json::Null);
        assert_eq!(
            set["inner_diameter_m"],
            Json::from(0.11),
            "the DN, as in F17-04"
        );
        assert_eq!(
            set["wall_thickness_m"],
            Json::from(l.datos["espesor_pared"].valor)
        );
        assert!(set["segment_length_m"].is_object(), "the shape table");
        let spec = &set["specification"];
        assert_eq!(spec[SPEC_SOURCE_KEY], Json::from(NO_MANUFACTURER_SPEC));
        assert_eq!(spec["wall_thickness_m"], Json::from(NO_MANUFACTURER_SPEC));
        assert_eq!(
            spec["outside_diameter_m"],
            Json::from(format!("— · {NO_MANUFACTURER_SPEC}"))
        );
        assert_eq!(r.recipe.source_line(&set), Some(NO_MANUFACTURER_SPEC));
        let why = r.recipe.catalogue_source_for_link(&p, &l).unwrap();
        assert!(why.unwrap_err().contains("no tiene catálogo de agua"));

        let entry = baked_entry(&r, &r.key(&set), &set, &tiny_glb(), &pipe_breakdown()).unwrap();
        assert_eq!(entry.extras[SPEC_EXTRA], NO_MANUFACTURER_SPEC);
        let (line, values) = piece_source(&entry).unwrap();
        assert_eq!(line, NO_MANUFACTURER_SPEC);
        assert!(
            values
                .iter()
                .any(|(k, v)| k == "wall_thickness_m" && v == NO_MANUFACTURER_SPEC),
            "{values:?}"
        );
    }

    /// Council of 30/11 on F20-03: the shape's PEAD length (bars of 6 or 12 m, small DNs in coils)
    /// has no source, so a PEAD pipe drawn with it is amber; PVC (6 m), PRFV (6 m) and concrete
    /// (2.44 m, ASTM C76M) cite theirs (council of 01/12 on F20-05).
    #[test]
    fn only_the_unsourced_lengths_of_the_shape_table_are_amber() {
        let r = pipe_recipe();
        let mut p = crate::demo_cadena::cadena().unwrap();
        let length_origin = |p: &Project, l: &Link| {
            let set = r.recipe.params_for_link(p, l).unwrap();
            set["origins"].get("segment_length_m").cloned()
        };
        let amber = Some(Json::from(ORIGIN_RECIPE_UNSOURCED));
        assert_eq!(length_origin(&p, &water_pipe(&p, "PEAD", 110, None)), amber);
        assert_eq!(length_origin(&p, &water_pipe(&p, "Gres", 200, None)), amber);
        // Council of 01/12 on F20-05: the other lengths cite the catalogue that gives them.
        for (material, dn, cited) in [
            ("PVC", 110, "Plastigama"),
            ("PRFV", 300, "Flowtite"),
            ("Hormigón", 600, "ASTM C76M"),
        ] {
            let origin = length_origin(&p, &water_pipe(&p, material, dn, None));
            let origin = origin.and_then(|o| o.as_str().map(str::to_string));
            assert!(
                origin
                    .as_deref()
                    .is_some_and(|o| { o.starts_with(ORIGIN_RECIPE_CITED) && o.contains(cited) }),
                "{material}: {origin:?}"
            );
        }
        let concrete = r
            .recipe
            .params_for_link(&p, &water_pipe(&p, "Hormigón", 600, None))
            .unwrap();
        assert_eq!(concrete["segment_length_m"]["hormigon"], Json::from(2.44));
        // The catalogue that does not publish the length falls back on the same table.
        assign(&mut p, Network::Agua, demo_catalogue(HDPE_CATALOGUE));
        let gap = water_pipe(&p, "PEAD", 110, Some("PE 100 SDR 11 (S 5, PN 16)"));
        assert_eq!(length_origin(&p, &gap), amber);
    }

    #[test]
    fn a_pipe_matches_its_network_material_dn_and_class_or_says_why_not() {
        let r = pipe_recipe();
        let mut p = crate::demo_cadena::cadena().unwrap();
        assign(&mut p, Network::Agua, demo_catalogue(PVC_CATALOGUE));
        let why = |l: &Link| {
            r.recipe
                .catalogue_source_for_link(&p, l)
                .unwrap()
                .unwrap_err()
        };
        assert!(why(&water_pipe(&p, "PVC", 110, None)).contains("clase"));
        assert!(why(&water_pipe(&p, "PVC", 110, Some("S 99"))).contains("clase «S 99»"));
        assert!(why(&water_pipe(&p, "PVC", 200, Some(PVC_CLASS))).contains("DN 200"));
        assert!(why(&water_pipe(&p, "PEAD", 110, Some(PVC_CLASS))).contains("«PEAD»"));
        let mut sewer = water_pipe(&p, "PVC", 110, Some(PVC_CLASS));
        sewer.family = "saneamiento.tuberia".into();
        assert!(
            why(&sewer).contains("saneamiento"),
            "one catalogue per network"
        );
        let matched = water_pipe(&p, "pvc", 110, Some(" s 16 (0,80 mpa) "));
        assert!(
            r.recipe
                .catalogue_source_for_link(&p, &matched)
                .unwrap()
                .is_ok(),
            "material and class are compared as written, without case or edge spaces"
        );
    }

    /// D22, F20-00c: a value the row declares `no_publicado` is not invented. A bore the outside
    /// diameter and the wall already give stays `—`; the laying length and a joint the row does
    /// not settle fall back to the recipe's shape tables, each one labelled.
    #[test]
    fn a_declared_gap_falls_back_value_by_value_and_says_so() {
        let r = pipe_recipe();
        let mut p = crate::demo_cadena::cadena().unwrap();
        assign(&mut p, Network::Agua, demo_catalogue(HDPE_CATALOGUE));
        let l = water_pipe(&p, "PEAD", 110, Some("PE 100 SDR 11 (S 5, PN 16)"));
        let set = r.recipe.params_for_link(&p, &l).unwrap();
        assert_eq!(set["outside_diameter_m"], Json::from(0.11));
        assert_eq!(set["wall_thickness_m"], Json::from(0.01));
        assert_eq!(
            set["inner_diameter_m"],
            Json::Null,
            "not derived from OD and wall"
        );
        assert!(set["segment_length_m"].is_object(), "the shape table");
        assert!(set["joint_type"].is_object(), "the shape table");
        let spec = &set["specification"];
        assert!(
            spec[SPEC_SOURCE_KEY]
                .as_str()
                .unwrap()
                .starts_with("catálogo")
        );
        assert_eq!(spec["outside_diameter_m"], Json::from(FROM_CATALOGUE));
        assert_eq!(
            spec["inner_diameter_m"],
            Json::from(format!(
                "no_publicado en el catálogo: — · {NO_MANUFACTURER_SPEC}"
            ))
        );
        assert_eq!(
            spec["segment_length_m"],
            Json::from(format!(
                "no_publicado en el catálogo: {NO_MANUFACTURER_SPEC}"
            ))
        );
        let joint = spec["joint_type"].as_str().unwrap();
        assert!(
            joint.starts_with("varias juntas (termofusion, electrofusion"),
            "{joint}"
        );
        assert!(joint.ends_with(NO_MANUFACTURER_SPEC), "{joint}");
    }

    #[test]
    fn a_joint_the_recipe_cannot_draw_is_a_gap_not_a_guess() {
        let r = pipe_recipe();
        let mut p = crate::demo_cadena::cadena().unwrap();
        let mut c = demo_catalogue(PVC_CATALOGUE);
        for row in &mut c.pipes {
            row.joints = vec![catalogue::Joint::Threaded];
        }
        assign(&mut p, Network::Agua, c);
        let set = r
            .recipe
            .params_for_link(&p, &water_pipe(&p, "PVC", 110, Some(PVC_CLASS)))
            .unwrap();
        assert!(set["joint_type"].is_object(), "the shape table");
        assert!(
            set["specification"]["joint_type"]
                .as_str()
                .unwrap()
                .starts_with("junta «roscada» que la receta no dibuja"),
            "{}",
            set["specification"]
        );
    }

    #[test]
    fn an_elbow_takes_its_angle_and_ports_from_the_catalogue_elbow_of_its_pipes() {
        let r = recipe("build_elbow");
        let (mut p, n) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 110), ("TB-2", false, 44.7, 110)],
        );
        let alone = r.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(
            alone["specification"][SPEC_SOURCE_KEY],
            Json::from(NO_MANUFACTURER_SPEC)
        );
        assert_eq!(alone["angle_deg"], Json::Null);

        assign(&mut p, Network::Agua, demo_catalogue(PVC_CATALOGUE));
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(set["angle_deg"], Json::from(45.0));
        let line = set["specification"][SPEC_SOURCE_KEY].as_str().unwrap();
        assert!(line.contains("«Codo E/C 45°»"), "{line}");
        assert_eq!(set["insertion_m"], Json::Null, "no_publicado: not invented");
        assert!(
            set["specification"]["insertion_m"]
                .as_str()
                .unwrap()
                .starts_with("no_publicado en el catálogo"),
        );
        assert_ne!(r.key(&alone), r.key(&set));

        // A 30° bend has no catalogue elbow: drawn generic, and said so.
        let (mut p, n) = fitting(
            "comun.accesorio",
            "codo",
            &[("TB-1", true, 180.0, 110), ("TB-2", false, 30.0, 110)],
        );
        assign(&mut p, Network::Agua, demo_catalogue(PVC_CATALOGUE));
        let why = r.recipe.catalogue_source_for_node(&p, &n).unwrap();
        assert!(why.unwrap_err().contains("codo de 30°"));
    }

    #[test]
    fn a_published_insertion_reaches_every_port_by_name() {
        let r = recipe("build_tee");
        let (mut p, mut n) = fitting(
            "comun.accesorio",
            "tee",
            &[
                ("TB-0", false, 90.0, 63),
                ("TB-5", true, 180.0, 110),
                ("TB-6", false, 0.0, 110),
            ],
        );
        n.attrs.insert("dn_ramal".into(), Value::Int(63));
        let mut c = demo_catalogue(PVC_CATALOGUE);
        c.fittings.push(catalogue::Fitting {
            kind: FittingType::Tee,
            angle_deg: None,
            ports: [110.0, 110.0, 63.0]
                .map(|dn| catalogue::Port {
                    dn,
                    junta: catalogue::Joint::SolventCement,
                    insertion_mm: Measure::Value(if dn == 63.0 { 38.0 } else { 61.0 }),
                })
                .to_vec(),
            reference: "pág. 9, tee reducida".into(),
        });
        assign(&mut p, Network::Agua, c);
        let set = r.recipe.params_for_node(&p, &n).unwrap();
        assert_eq!(
            set["insertion_m"],
            serde_json::json!({ "boca__1": 0.061, "boca__2": 0.061, "boca__3": 0.038 })
        );
        assert_eq!(
            set["specification"]["insertion_m"],
            Json::from(FROM_CATALOGUE)
        );
    }

    #[test]
    fn a_hand_given_set_is_drawn_without_manufacturer_spec() {
        let r = pipe_recipe();
        let given = ParamSet::from([
            ("dn_mm".to_string(), Json::from(200)),
            ("inner_diameter_m".to_string(), Json::from(0.2)),
            ("wall_thickness_m".to_string(), Json::from(0.0049)),
            ("pipe_material".to_string(), Json::from("PVC")),
            ("system".to_string(), Json::from("saneamiento")),
        ]);
        let set = r.recipe.params_from_given(&given).unwrap();
        assert_eq!(r.recipe.source_line(&set), Some(NO_MANUFACTURER_SPEC));
        let mut claims_a_catalogue = given.clone();
        claims_a_catalogue.insert("outside_diameter_m".into(), Json::from(0.21));
        assert!(r.recipe.params_from_given(&claims_a_catalogue).is_err());
    }

    /// The breakdown `build_pipe.py` writes for one PVC segment with a rubber ring.
    fn pipe_breakdown() -> Vec<u8> {
        let row = |name: &str, material: &str| {
            serde_json::json!({
                "componente": name, "descripcion": name, "cantidad": 1, "unidad": "u",
                "material": material, "dn_mm": 200, "clase": null,
                "fuente": "receta (sin especificación de fabricante)", "motivo": null,
            })
        };
        serde_json::to_vec(&serde_json::json!({
            "schema": crate::breakdown::BREAKDOWN_SCHEMA,
            "receta": "build_pipe",
            "componentes": [row("cuerpo", "PVC"), row("campana", "PVC"), row("junta", "caucho")],
        }))
        .unwrap()
    }

    fn tiny_glb() -> Vec<u8> {
        crate::gltf::glb_desde_vertices(&BTreeMap::from([(
            "modelo".to_string(),
            [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0]]
                .map(|pos| crate::gltf::Vertice {
                    pos,
                    normal: [0.0, 0.0, 1.0],
                    color: [0.5, 0.5, 0.5],
                })
                .into_iter()
                .collect(),
        )]))
        .unwrap()
    }

    #[test]
    fn a_contract_must_be_named_after_its_script() {
        let err = LoadedRecipe::load(Path::new("tools/blender/build_manhole.json")).unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::RecipeInvalid, "{err}");
    }
}
