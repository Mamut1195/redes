//! The manufacturer's catalogue as the project stores it (`redes.catalogo/1`, D22): the data
//! only. Reading, checking and assigning a catalogue live in [`crate::catalogue`] (F15-15b).

use serde::{Deserialize, Serialize};

/// Which network a catalogue is assigned to: the family categories of the project.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Network {
    Agua,
    Saneamiento,
}

impl Network {
    pub fn key(self) -> &'static str {
        match self {
            Network::Agua => "agua",
            Network::Saneamiento => "saneamiento",
        }
    }

    pub fn parse(s: &str) -> Option<Network> {
        match s {
            "agua" => Some(Network::Agua),
            "saneamiento" => Some(Network::Saneamiento),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum Material {
    #[serde(rename = "pvc")]
    Pvc,
    #[serde(rename = "pead")]
    Hdpe,
    #[serde(rename = "hierro_ductil")]
    DuctileIron,
    #[serde(rename = "hormigon")]
    Concrete,
    #[serde(rename = "prfv")]
    Grp,
    #[serde(rename = "acero")]
    Steel,
    #[serde(rename = "polipropileno")]
    Polypropylene,
}

impl Material {
    pub fn key(self) -> &'static str {
        match self {
            Material::Pvc => "pvc",
            Material::Hdpe => "pead",
            Material::DuctileIron => "hierro_ductil",
            Material::Concrete => "hormigon",
            Material::Grp => "prfv",
            Material::Steel => "acero",
            Material::Polypropylene => "polipropileno",
        }
    }
}

/// How a system of this line changes direction (D22, F20-00d), as the sheet or the engineer says:
/// a flexible pipe (PEAD) bends with its minimum bending radius and needs no elbow; a rigid one
/// (PVC, ductile iron, concrete) turns with a catalogue fitting or within its joint deflection.
/// Declared, never deduced from the material.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Routing {
    #[serde(rename = "flexible")]
    Flexible,
    #[serde(rename = "rigido")]
    Rigid,
}

impl Routing {
    pub fn key(self) -> &'static str {
        match self {
            Routing::Flexible => "flexible",
            Routing::Rigid => "rigido",
        }
    }

    /// How a message names the system: «flexible», «rígido».
    pub fn label(self) -> &'static str {
        match self {
            Routing::Flexible => "flexible",
            Routing::Rigid => "rígido",
        }
    }
}

/// The unit the catalogue writes its nominal diameters in (measures are always in mm or m).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DnUnit {
    #[serde(rename = "mm")]
    Millimetres,
    #[serde(rename = "pulgadas")]
    Inches,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Joint {
    /// Spigot and socket with a rubber ring.
    #[serde(rename = "elastomerica")]
    Elastomeric,
    /// Spigot and socket with solvent cement.
    #[serde(rename = "cementada")]
    SolventCement,
    #[serde(rename = "termofusion")]
    ButtFusion,
    #[serde(rename = "electrofusion")]
    Electrofusion,
    #[serde(rename = "brida")]
    Flange,
    #[serde(rename = "mecanica")]
    Mechanical,
    #[serde(rename = "roscada")]
    Threaded,
}

impl Joint {
    pub fn key(self) -> &'static str {
        match self {
            Joint::Elastomeric => "elastomerica",
            Joint::SolventCement => "cementada",
            Joint::ButtFusion => "termofusion",
            Joint::Electrofusion => "electrofusion",
            Joint::Flange => "brida",
            Joint::Mechanical => "mecanica",
            Joint::Threaded => "roscada",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FittingType {
    Codo,
    Tee,
    Yee,
    Cruz,
    Reduccion,
    Union,
    Tapon,
    Adaptador,
}

impl FittingType {
    pub fn key(self) -> &'static str {
        match self {
            FittingType::Codo => "codo",
            FittingType::Tee => "tee",
            FittingType::Yee => "yee",
            FittingType::Cruz => "cruz",
            FittingType::Reduccion => "reduccion",
            FittingType::Union => "union",
            FittingType::Tapon => "tapon",
            FittingType::Adaptador => "adaptador",
        }
    }

    /// The kind a subtype names (`codo`, `tee`…), if it is one.
    pub fn parse(key: &str) -> Option<FittingType> {
        serde_json::from_value(serde_json::Value::String(key.to_string())).ok()
    }

    /// How many ports the fitting has by its very kind; a tee with two is a typo, not a datum.
    pub fn port_count(self) -> usize {
        match self {
            FittingType::Tapon => 1,
            FittingType::Codo
            | FittingType::Reduccion
            | FittingType::Union
            | FittingType::Adaptador => 2,
            FittingType::Tee | FittingType::Yee => 3,
            FittingType::Cruz => 4,
        }
    }
}

/// A value the data sheet does not give, declared instead of made up.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Gap {
    /// The manufacturer does not publish it.
    #[serde(rename = "no_publicado")]
    NotPublished,
    /// It does not exist for this pipe or joint (e.g. joint deflection of a fused joint).
    #[serde(rename = "no_aplica")]
    NotApplicable,
}

impl Gap {
    pub fn key(self) -> &'static str {
        match self {
            Gap::NotPublished => "no_publicado",
            Gap::NotApplicable => "no_aplica",
        }
    }
}

/// A measure as the data sheet gives it: a number in the unit of the field name, or a gap.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum Measure {
    Value(f64),
    Gap(Gap),
}

impl Measure {
    pub fn value(self) -> Option<f64> {
        match self {
            Measure::Value(v) => Some(v),
            Measure::Gap(_) => None,
        }
    }
}

/// The units a density is copied in; any other is refused, never converted by guess.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum DensityUnit {
    #[serde(rename = "t/m3")]
    TonnesPerCubicMetre,
    #[serde(rename = "kg/m3")]
    KilogramsPerCubicMetre,
}

impl DensityUnit {
    pub fn key(self) -> &'static str {
        match self {
            DensityUnit::TonnesPerCubicMetre => "t/m3",
            DensityUnit::KilogramsPerCubicMetre => "kg/m3",
        }
    }
}

/// The density of the line's material as the sheet publishes it (F15-11c, D26): optional, since
/// nothing is drawn with it; without it the weight of the line's components is `—`.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct MaterialDensity {
    #[serde(rename = "valor")]
    pub value: f64,
    #[serde(rename = "unidad")]
    pub unit: DensityUnit,
    /// Where in the source document the sheet gives it (table, page).
    #[serde(rename = "referencia")]
    pub reference: String,
}

/// Minimum bending radius: metres, or the multiple of the outside diameter that many polyethylene
/// sheets publish (kept as published: multiplying is the recipe's job, not the import's).
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(untagged)]
pub enum BendRadius {
    Metres(f64),
    TimesOutsideDiameter {
        #[serde(rename = "veces_de")]
        times_od: f64,
    },
    Gap(Gap),
}

/// The units a sourced value of a joint or a flange is copied in (D106): lengths in millimetres,
/// counts in units. Each field admits one of them; nothing is converted.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourcedUnit {
    #[serde(rename = "mm")]
    Millimetres,
    #[serde(rename = "u")]
    Units,
}

impl SourcedUnit {
    pub fn key(self) -> &'static str {
        match self {
            SourcedUnit::Millimetres => "mm",
            SourcedUnit::Units => "u",
        }
    }
}

/// An optional joint or flange datum as the sheet or the user's flange standard gives it (D106,
/// D116): its value, its unit and where in the document it is. Absent when the source is silent.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourcedValue {
    #[serde(rename = "valor")]
    pub value: f64,
    #[serde(rename = "unidad")]
    pub unit: SourcedUnit,
    #[serde(rename = "referencia")]
    pub reference: String,
    /// The material of the part (ring, gasket, bolt) when the source names it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub material: Option<String>,
}

/// One drilling of a flange for one DN (D106, D116): from the manufacturer's sheet or from the
/// flange standard the user brings as a catalogue of its own, never from a table of the app.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Flange {
    pub dn: f64,
    /// Standard and class of the drilling as the source writes it («EN 1092-1 PN 10»).
    #[serde(rename = "taladrado")]
    pub drilling: String,
    /// Where in the source document the row is (table, page).
    #[serde(rename = "referencia")]
    pub reference: String,
    #[serde(
        rename = "numero_pernos",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub bolt_count: Option<SourcedValue>,
    #[serde(
        rename = "diametro_pernos",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub bolt_diameter: Option<SourcedValue>,
    #[serde(
        rename = "largo_pernos",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub bolt_length: Option<SourcedValue>,
    #[serde(
        rename = "tuercas_por_perno",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub nuts_per_bolt: Option<SourcedValue>,
    #[serde(
        rename = "arandelas_por_perno",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub washers_per_bolt: Option<SourcedValue>,
    #[serde(
        rename = "circulo_pernos",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub bolt_circle: Option<SourcedValue>,
    #[serde(
        rename = "diametro_agujeros",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub hole_diameter: Option<SourcedValue>,
    #[serde(
        rename = "diametro_brida",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub flange_diameter: Option<SourcedValue>,
    /// Gasket thickness, with its material when the source gives it.
    #[serde(rename = "empaque", default, skip_serializing_if = "Option::is_none")]
    pub gasket: Option<SourcedValue>,
    /// Face-to-face length of a flanged valve of this DN and drilling.
    #[serde(
        rename = "cara_a_cara",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub face_to_face: Option<SourcedValue>,
}

impl Flange {
    /// Every sourced field with its contract key, for checks that treat them alike.
    pub fn sourced_fields(&self) -> [(&'static str, Option<&SourcedValue>); 10] {
        [
            ("numero_pernos", self.bolt_count.as_ref()),
            ("diametro_pernos", self.bolt_diameter.as_ref()),
            ("largo_pernos", self.bolt_length.as_ref()),
            ("tuercas_por_perno", self.nuts_per_bolt.as_ref()),
            ("arandelas_por_perno", self.washers_per_bolt.as_ref()),
            ("circulo_pernos", self.bolt_circle.as_ref()),
            ("diametro_agujeros", self.hole_diameter.as_ref()),
            ("diametro_brida", self.flange_diameter.as_ref()),
            ("empaque", self.gasket.as_ref()),
            ("cara_a_cara", self.face_to_face.as_ref()),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CatalogueSource {
    #[serde(rename = "documento")]
    pub document: String,
    #[serde(rename = "edicion")]
    pub edition: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pipe {
    pub dn: f64,
    #[serde(rename = "clase")]
    pub class: String,
    #[serde(rename = "diametro_exterior_mm")]
    pub outside_diameter_mm: f64,
    #[serde(rename = "diametro_interior_mm")]
    pub inside_diameter_mm: Measure,
    #[serde(rename = "espesor_mm")]
    pub wall_mm: Measure,
    pub sdr: Measure,
    #[serde(rename = "serie_s")]
    pub series_s: Measure,
    pub pn_bar: Measure,
    #[serde(rename = "longitud_m")]
    pub length_m: Measure,
    #[serde(rename = "juntas")]
    pub joints: Vec<Joint>,
    #[serde(rename = "deflexion_junta_grados")]
    pub joint_deflection_deg: Measure,
    #[serde(rename = "radio_curvatura_min")]
    pub min_bend_radius: BendRadius,
    /// Where in the source document this row is (table, page).
    #[serde(rename = "referencia")]
    pub reference: String,
    /// Spigot insertion depth into the socket (D106).
    #[serde(rename = "insercion", default, skip_serializing_if = "Option::is_none")]
    pub socket_insertion: Option<SourcedValue>,
    /// Outside diameter of the socket (D106).
    #[serde(rename = "campana", default, skip_serializing_if = "Option::is_none")]
    pub socket_outside_diameter: Option<SourcedValue>,
    /// Cross-section of the sealing ring, with its material when the sheet gives it (D106).
    #[serde(rename = "anillo", default, skip_serializing_if = "Option::is_none")]
    pub ring_section: Option<SourcedValue>,
}

impl Pipe {
    /// Every sourced joint field with its contract key.
    pub fn sourced_fields(&self) -> [(&'static str, Option<&SourcedValue>); 3] {
        [
            ("insercion", self.socket_insertion.as_ref()),
            ("campana", self.socket_outside_diameter.as_ref()),
            ("anillo", self.ring_section.as_ref()),
        ]
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Port {
    pub dn: f64,
    pub junta: Joint,
    #[serde(rename = "insercion_mm")]
    pub insertion_mm: Measure,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Fitting {
    #[serde(rename = "tipo")]
    pub kind: FittingType,
    /// Deflection angle; required for an elbow, optional otherwise.
    #[serde(
        rename = "angulo_grados",
        default,
        skip_serializing_if = "Option::is_none"
    )]
    pub angle_deg: Option<f64>,
    #[serde(rename = "bocas")]
    pub ports: Vec<Port>,
    #[serde(rename = "referencia")]
    pub reference: String,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Catalogue {
    pub schema: String,
    #[serde(rename = "fabricante")]
    pub manufacturer: String,
    #[serde(rename = "linea")]
    pub line: String,
    #[serde(rename = "norma")]
    pub standard: String,
    pub material: Material,
    #[serde(rename = "trazado")]
    pub routing: Routing,
    #[serde(rename = "unidad_dn")]
    pub dn_unit: DnUnit,
    #[serde(rename = "fuente")]
    pub source: CatalogueSource,
    #[serde(rename = "tubos")]
    pub pipes: Vec<Pipe>,
    #[serde(rename = "accesorios")]
    pub fittings: Vec<Fitting>,
    /// The network the sheet says the line is for, when it says so; declared, never deduced.
    #[serde(rename = "red", default, skip_serializing_if = "Option::is_none")]
    pub network: Option<Network>,
    #[serde(rename = "densidad", default, skip_serializing_if = "Option::is_none")]
    pub density: Option<MaterialDensity>,
    /// Flange drillings, one row per DN and drilling (D106, D116).
    #[serde(rename = "bridas", default, skip_serializing_if = "Vec::is_empty")]
    pub flanges: Vec<Flange>,
}

impl Catalogue {
    /// A file with flange rows and no pipe nor fitting: the user's flange standard (D116). It sits
    /// beside the line's catalogue instead of replacing it, and no pipe or fitting is looked up
    /// in it.
    pub fn is_flange_table(&self) -> bool {
        self.pipes.is_empty() && self.fittings.is_empty() && !self.flanges.is_empty()
    }
}

/// What a catalogue is assigned to, as the delivery says (F20-00e). A link takes the catalogue
/// of its own assignment, else its zone's, else its network's for its material.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(tag = "nivel", rename_all = "snake_case")]
pub enum Assignment {
    Red,
    Zona {
        zona: String,
    },
    /// Codes of links and of the fittings on them (one code space, D11).
    Tramos {
        codigos: Vec<String>,
    },
}

/// A catalogue of the project with what the delivery assigned it to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssignedCatalogue {
    pub red: Network,
    pub asignacion: Assignment,
    pub archivo: String,
    pub catalogo: Catalogue,
}
