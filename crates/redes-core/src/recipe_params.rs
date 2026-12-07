//! The vocabulary of a baking recipe (`redes.receta/1`, D14–D16): where each parameter comes
//! from and the names the manifest keeps of a baked piece. The breakdown and the baking both
//! read it, so it lives below them (F15-15b); reading a recipe and resolving its parameters is
//! [`crate::bake`]'s job.

use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value as Json;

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

/// Key of a [`ParamSource::Specification`] value that holds the source line of the whole piece.
pub const SPEC_SOURCE_KEY: &str = "fuente";
/// Manifest extra with the source line of a piece; `…<param>` has the source of each value.
pub const SPEC_EXTRA: &str = "horneado.especificacion";
/// Per-value source of a value the catalogue row gives.
pub const FROM_CATALOGUE: &str = "catálogo";
