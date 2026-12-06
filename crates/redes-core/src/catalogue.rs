//! `redes.catalogo/1`: a manufacturer's pipe and fitting catalogue as declared data (D22, F20-00a).
//!
//! An agent following `skills/redes-catalogo` copies the data sheet the engineer chose; this module
//! only checks that every field of the contract is there and that the numbers are coherent, then
//! stores the catalogue in the project for one network and material. Nothing is derived, converted
//! or filled in: a value the sheet does not publish is declared as such (`no_publicado`) and an
//! absent field rejects the whole file, naming the field and the DN.

use crate::error::{ErrorCode, RedesError};
use crate::redes_err;
use std::collections::{BTreeMap, BTreeSet, HashSet};
use std::path::Path;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::families::Value as Attr;
use crate::model::{Dato, Fuente, Link, Node, Project};
use crate::zone::Member;

pub const CATALOGUE_SCHEMA: &str = "redes.catalogo/1";

/// Problems listed in an error message; the count says how many there are in all.
const EXAMPLES: usize = 8;

const REQUIRED_TOP: &[&str] = &[
    "fabricante",
    "linea",
    "norma",
    "material",
    "trazado",
    "unidad_dn",
    "fuente",
    "tubos",
    "accesorios",
];
const REQUIRED_SOURCE: &[&str] = &["documento", "edicion"];
/// `densidad` is optional; when present, all of it is (F15-11c).
const REQUIRED_DENSITY: &[&str] = &["valor", "unidad", "referencia"];
const REQUIRED_PIPE: &[&str] = &[
    "dn",
    "clase",
    "diametro_exterior_mm",
    "diametro_interior_mm",
    "espesor_mm",
    "sdr",
    "serie_s",
    "pn_bar",
    "longitud_m",
    "juntas",
    "deflexion_junta_grados",
    "radio_curvatura_min",
    "referencia",
];
const REQUIRED_FITTING: &[&str] = &["tipo", "bocas", "referencia"];
const REQUIRED_PORT: &[&str] = &["dn", "junta", "insercion_mm"];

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

impl BendRadius {
    fn number(self) -> Option<f64> {
        match self {
            BendRadius::Metres(v) => Some(v),
            BendRadius::TimesOutsideDiameter { times_od } => Some(times_od),
            BendRadius::Gap(_) => None,
        }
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
}

impl Catalogue {
    /// The source line of a value of this catalogue found at `reference` (table, page).
    fn source_line(&self, reference: &str) -> String {
        format!(
            "{}; {} ({}); {reference}",
            self.source_prefix(),
            self.source.document,
            self.source.edition
        )
    }

    /// «catálogo fabricante · línea»: how every source line of this catalogue starts.
    pub fn source_prefix(&self) -> String {
        format!("catálogo {} · {}", self.manufacturer, self.line)
    }
}

/// A catalogue that declares its network serves only that one (consejo de F20-13, Q3).
pub fn check_declared_network(catalogue: &Catalogue, network: Network) -> Result<(), RedesError> {
    match catalogue.network {
        Some(declared) if declared != network => Err(redes_err!(
            CatalogueNetwork,
            "el catálogo declara \"red\": \"{}\" y se pidió --red {}",
            declared.key(),
            network.key()
        )),
        _ => Ok(()),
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

impl Assignment {
    /// How the inspector says where the catalogue of an object comes from.
    pub fn label(&self) -> String {
        match self {
            Assignment::Red => "red y material".into(),
            Assignment::Zona { zona } => format!("zona «{zona}»"),
            Assignment::Tramos { .. } => "tramo".into(),
        }
    }

    fn names_code(&self, code: &str) -> bool {
        match self {
            Assignment::Tramos { codigos } => codigos
                .iter()
                .any(|c| c.trim().eq_ignore_ascii_case(code.trim())),
            _ => false,
        }
    }
}

/// A catalogue of the project with what the delivery assigned it to.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct AssignedCatalogue {
    pub red: Network,
    pub asignacion: Assignment,
    pub archivo: String,
    pub catalogo: Catalogue,
}

impl AssignedCatalogue {
    pub fn material(&self) -> Material {
        self.catalogo.material
    }

    /// «Fabricante · línea», the name the inspector gives the catalogue.
    pub fn title(&self) -> String {
        format!("{} · {}", self.catalogo.manufacturer, self.catalogo.line)
    }

    /// The material density the sheet publishes, as a datum whose source is the sheet (D26).
    pub fn density_datum(&self) -> Option<Dato> {
        let d = self.catalogo.density.as_ref()?;
        Some(Dato {
            valor: d.value,
            unidad: d.unit.key().to_string(),
            fuente: self.catalogo.source_line(&d.reference),
        })
    }
}

/// What the import read, for the CLI envelope.
#[derive(Clone, Debug, Serialize)]
pub struct CatalogueReport {
    pub fabricante: String,
    pub linea: String,
    pub norma: String,
    pub material: &'static str,
    pub trazado: &'static str,
    pub red: &'static str,
    pub tubos: usize,
    pub accesorios: usize,
    pub dn: Vec<f64>,
    pub asignacion: Assignment,
    /// Field → how many rows declare it `no_publicado` or `no_aplica`: shown as `—`, never filled.
    pub sin_dato: BTreeMap<&'static str, usize>,
    pub reemplaza: bool,
    pub avisos: Vec<String>,
    /// The material density the sheet gives, when it gives one (F15-11c).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub densidad: Option<MaterialDensity>,
}

/// Reads and validates a `redes.catalogo/1` file and assigns it in the project as the delivery
/// says: to `network` for its material, to a zone of the plan, or to some links (F20-00e). It
/// replaces the catalogue assigned to the same thing; links named again leave their old one.
pub fn import_catalogue(
    p: &mut Project,
    path: &Path,
    network: Network,
    assignment: Assignment,
) -> Result<CatalogueReport, RedesError> {
    let text = std::fs::read_to_string(path).map_err(|e| RedesError::io(&e))?;
    import_catalogue_text(p, &text, path, network, assignment)
}

/// [`import_catalogue`] of a catalogue already read: `origin` only names it in the project and
/// the report (F15-08: no file is opened).
pub fn import_catalogue_text(
    p: &mut Project,
    text: &str,
    origin: &Path,
    network: Network,
    assignment: Assignment,
) -> Result<CatalogueReport, RedesError> {
    let catalogue = parse_catalogue(text)?;
    check_declared_network(&catalogue, network)?;
    check_assignment(p, network, &assignment, catalogue.material)?;
    let mut report = report_of(&catalogue, network, &assignment);
    let replaced = p.catalogos.iter().position(|c| {
        c.red == network && c.material() == catalogue.material && c.asignacion == assignment
    });
    if let Some(i) = replaced {
        let old = p.catalogos.remove(i);
        report.reemplaza = true;
        report.avisos.push(format!(
            "reemplaza el catálogo de {} {} que la red de {} usaba por {} ({}, {})",
            old.catalogo.material.key(),
            old.catalogo.manufacturer,
            network.key(),
            old.asignacion.label(),
            old.catalogo.line,
            old.archivo
        ));
    }
    if let Assignment::Tramos { codigos } = &assignment {
        report
            .avisos
            .extend(release_codes(&mut p.catalogos, network, codigos));
    }
    p.fuentes.push(Fuente {
        app: catalogue.manufacturer.clone(),
        archivo: origin.display().to_string(),
        formato: "catalogo".into(),
        importado_en: crate::ingest::today(),
        ..Default::default()
    });
    p.catalogos.push(AssignedCatalogue {
        red: network,
        asignacion: assignment,
        archivo: origin.display().to_string(),
        catalogo: catalogue,
    });
    p.catalogos.sort_by(|a, b| {
        (a.red, &a.asignacion, a.material()).cmp(&(b.red, &b.asignacion, b.material()))
    });
    p.commit(crate::base::Comando::ImportarCatalogo {
        archivo: crate::base::ImportedFile::at(origin.display().to_string()),
        red: network.key().to_string(),
    });
    Ok(report)
}

/// A link has one catalogue of its own: naming it again takes it from the one it had.
fn release_codes(
    catalogues: &mut Vec<AssignedCatalogue>,
    network: Network,
    codes: &[String],
) -> Vec<String> {
    let mut notices = Vec::new();
    for c in catalogues.iter_mut().filter(|c| c.red == network) {
        let Assignment::Tramos { codigos } = &mut c.asignacion else {
            continue;
        };
        let before = codigos.len();
        codigos.retain(|old| {
            !codes
                .iter()
                .any(|new| new.trim().eq_ignore_ascii_case(old.trim()))
        });
        if codigos.len() < before {
            notices.push(format!(
                "{} tramo(s) dejan el catálogo {} que tenían asignado",
                before - codigos.len(),
                c.catalogo.manufacturer
            ));
        }
    }
    catalogues
        .retain(|c| !matches!(&c.asignacion, Assignment::Tramos { codigos } if codigos.is_empty()));
    notices
}

/// The zone must be one the plan declared, and every link named must exist in this network and
/// declare the catalogue's material: an assignment that does not fit is refused, not adjusted.
fn check_assignment(
    p: &Project,
    network: Network,
    assignment: &Assignment,
    material: Material,
) -> Result<(), RedesError> {
    match assignment {
        Assignment::Red => Ok(()),
        Assignment::Zona { zona } => {
            if p.zonas.iter().any(|z| z.name == *zona) {
                return Ok(());
            }
            let declared: Vec<&str> = p.zonas.iter().map(|z| z.name.as_str()).collect();
            Err(redes_err!(
                CatalogueAssignment,
                "la zona «{zona}» no está declarada en el plan (zonas: {})",
                if declared.is_empty() {
                    "ninguna".to_string()
                } else {
                    declared.join(", ")
                }
            ))
        }
        Assignment::Tramos { codigos } => {
            if codigos.is_empty() {
                return Err(redes_err!(
                    CatalogueAssignment,
                    "`--tramos` sin ningún código"
                ));
            }
            let problems: Vec<String> = codigos
                .iter()
                .filter_map(|code| code_defect(p, network, code, material))
                .collect();
            if problems.is_empty() {
                Ok(())
            } else {
                Err(listed(
                    ErrorCode::CatalogueAssignment,
                    "tramo(s) que no se pueden asignar",
                    &problems,
                ))
            }
        }
    }
}

fn code_defect(p: &Project, network: Network, code: &str, material: Material) -> Option<String> {
    let (declared, object_network) = if let Some(link) = p.link_by_code(code) {
        (text_attr(link.get("material")), network_of_link(link).ok())
    } else if let Some(node) = p.node_by_code(code) {
        (
            text_attr(node.get("material")),
            network_of_node(p, node).ok(),
        )
    } else {
        return Some(format!("{code} no existe en el proyecto"));
    };
    if object_network != Some(network) {
        return Some(format!("{code} no es de la red de {}", network.key()));
    }
    match declared {
        None => Some(format!("{code} no declara su material")),
        Some(m) if material_key(m) != material.key() => Some(format!(
            "{code} declara material «{m}» y el catálogo es de {}",
            material.key()
        )),
        Some(_) => None,
    }
}

/// The catalogue a `redes.catalogo/1` text describes, or the first reason it cannot be used.
pub fn parse_catalogue(text: &str) -> Result<Catalogue, RedesError> {
    let raw: Value = serde_json::from_str(text).map_err(|e| redes_err!(FormatParse, "{e}"))?;
    check_schema(&raw)?;
    let missing = missing_fields(&raw);
    if !missing.is_empty() {
        return Err(listed(
            ErrorCode::CatalogueMissing,
            "dato(s) del catálogo",
            &missing,
        ));
    }
    let catalogue: Catalogue = serde_json::from_value(raw).map_err(|e| {
        let msg = e.to_string();
        if msg.contains("unknown field") {
            redes_err!(
                FormatField,
                "campo que no es del contrato {CATALOGUE_SCHEMA}: {msg}"
            )
        } else if msg.contains("unknown variant") || msg.contains("did not match any variant") {
            redes_err!(
                CatalogueValue,
                "valor no admitido por el contrato {CATALOGUE_SCHEMA}: {msg}"
            )
        } else {
            redes_err!(FormatParse, "{msg}")
        }
    })?;
    let incoherent = incoherent_values(&catalogue);
    if !incoherent.is_empty() {
        return Err(listed(
            ErrorCode::CatalogueValue,
            "valor(es) incoherente(s)",
            &incoherent,
        ));
    }
    if let Some(dup) = duplicated_row(&catalogue) {
        return Err(redes_err!(
            CatalogueDuplicate,
            "el tubo DN {} clase «{}» aparece dos veces: una fila por DN y clase",
            fmt_num(dup.dn),
            dup.class
        ));
    }
    Ok(catalogue)
}

fn check_schema(raw: &Value) -> Result<(), RedesError> {
    match raw.get("schema").and_then(Value::as_str) {
        Some(CATALOGUE_SCHEMA) => Ok(()),
        Some(s) if s.starts_with("redes.catalogo/") => Err(redes_err!(
            FormatVersion,
            "el catálogo es `{s}` y esta app solo importa `{CATALOGUE_SCHEMA}`"
        )),
        Some(s) => Err(redes_err!(
            FormatUnsupported,
            "`{s}` no es un catálogo; se espera `\"schema\": \"{CATALOGUE_SCHEMA}\"`"
        )),
        None => Err(redes_err!(
            FormatUnsupported,
            "falta `\"schema\": \"{CATALOGUE_SCHEMA}\"`"
        )),
    }
}

/// Every required field that is absent, `null` or an empty text or list, with where it is.
fn missing_fields(raw: &Value) -> Vec<String> {
    let mut out = Vec::new();
    absent_keys(raw, REQUIRED_TOP, "", &mut out);
    if let Some(source) = raw.get("fuente").filter(|v| v.is_object()) {
        absent_keys(source, REQUIRED_SOURCE, "fuente.", &mut out);
    }
    if let Some(density) = raw.get("densidad").filter(|v| v.is_object()) {
        absent_keys(density, REQUIRED_DENSITY, "densidad.", &mut out);
    }
    for (i, pipe) in list(raw, "tubos").iter().enumerate() {
        let at = format!("tubos[{i}] ({})", pipe_label(pipe));
        let before = out.len();
        absent_keys(pipe, REQUIRED_PIPE, "", &mut out);
        if publishes_neither_wall_nor_bore(pipe) {
            out.push(
                "`espesor_mm` y `diametro_interior_mm` declarados sin dato: la ficha publica al menos uno de los dos"
                    .into(),
            );
        }
        locate(&mut out, before, &at);
    }
    for (i, fitting) in list(raw, "accesorios").iter().enumerate() {
        let at = format!("accesorios[{i}] ({})", fitting_label(fitting));
        let before = out.len();
        absent_keys(fitting, REQUIRED_FITTING, "", &mut out);
        let is_elbow = fitting.get("tipo").and_then(Value::as_str) == Some("codo");
        if is_elbow && is_absent(fitting.get("angulo_grados")) {
            out.push("falta `angulo_grados` (un codo sin ángulo no se dibuja)".into());
        }
        for (k, port) in list(fitting, "bocas").iter().enumerate() {
            let before_port = out.len();
            absent_keys(port, REQUIRED_PORT, "", &mut out);
            locate(&mut out, before_port, &format!("bocas[{k}]"));
        }
        locate(&mut out, before, &at);
    }
    out
}

/// F20-00e: without the wall nor the bore the pipe cannot be drawn from the sheet at all, so at
/// least one of them is mandatory; either alone may be a declared gap.
fn publishes_neither_wall_nor_bore(pipe: &Value) -> bool {
    let declared_gap = |key: &str| {
        pipe.get(key).and_then(Value::as_str).is_some_and(|s| {
            [Gap::NotPublished, Gap::NotApplicable]
                .iter()
                .any(|g| g.key() == s)
        })
    };
    declared_gap("espesor_mm") && declared_gap("diametro_interior_mm")
}

fn absent_keys(obj: &Value, keys: &[&str], prefix: &str, out: &mut Vec<String>) {
    for key in keys {
        if is_absent(obj.get(*key)) {
            out.push(format!("falta `{prefix}{key}`"));
        }
    }
}

fn is_absent(v: Option<&Value>) -> bool {
    match v {
        None | Some(Value::Null) => true,
        Some(Value::String(s)) => s.trim().is_empty(),
        _ => false,
    }
}

fn locate(out: &mut [String], from: usize, at: &str) {
    for item in &mut out[from..] {
        *item = format!("{at}: {item}");
    }
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key)
        .and_then(Value::as_array)
        .map_or(&[], Vec::as_slice)
}

fn pipe_label(pipe: &Value) -> String {
    let dn = pipe.get("dn").map_or("DN ?".into(), |d| format!("DN {d}"));
    match pipe.get("clase").and_then(Value::as_str) {
        Some(c) if !c.trim().is_empty() => format!("{dn}, {c}"),
        _ => dn,
    }
}

fn fitting_label(fitting: &Value) -> String {
    let kind = fitting.get("tipo").and_then(Value::as_str).unwrap_or("?");
    let dns: Vec<String> = list(fitting, "bocas")
        .iter()
        .filter_map(|b| b.get("dn").map(|d| d.to_string()))
        .collect();
    if dns.is_empty() {
        kind.to_string()
    } else {
        format!("{kind} DN {}", dns.join("×"))
    }
}

/// Numbers that cannot describe a real pipe: not positive, or an inside diameter that does not
/// fit in the outside one. Reported, never corrected (D6).
fn incoherent_values(c: &Catalogue) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(d) = &c.density
        && !(d.value.is_finite() && d.value > 0.0)
    {
        out.push(format!("`densidad.valor` = {} no es positivo", d.value));
    }
    for (i, pipe) in c.pipes.iter().enumerate() {
        let at = format!("tubos[{i}] (DN {}, {})", fmt_num(pipe.dn), pipe.class);
        let numbers = [
            ("dn", Some(pipe.dn)),
            ("diametro_exterior_mm", Some(pipe.outside_diameter_mm)),
            ("diametro_interior_mm", pipe.inside_diameter_mm.value()),
            ("espesor_mm", pipe.wall_mm.value()),
            ("sdr", pipe.sdr.value()),
            ("serie_s", pipe.series_s.value()),
            ("pn_bar", pipe.pn_bar.value()),
            ("longitud_m", pipe.length_m.value()),
            ("radio_curvatura_min", pipe.min_bend_radius.number()),
        ];
        for (field, v) in numbers {
            if let Some(v) = v
                && !(v.is_finite() && v > 0.0)
            {
                out.push(format!("{at}: `{field}` = {v} no es positivo"));
            }
        }
        if let Some(d) = pipe.joint_deflection_deg.value()
            && !(d.is_finite() && (0.0..90.0).contains(&d))
        {
            out.push(format!(
                "{at}: `deflexion_junta_grados` = {d} fuera de [0, 90)"
            ));
        }
        let od = pipe.outside_diameter_mm;
        if let Some(id) = pipe.inside_diameter_mm.value()
            && id >= od
        {
            out.push(format!(
                "{at}: diámetro interior {id} mm no cabe en el exterior {od} mm"
            ));
        }
        if let Some(e) = pipe.wall_mm.value()
            && 2.0 * e >= od
        {
            out.push(format!(
                "{at}: espesor {e} mm no cabe en el diámetro exterior {od} mm"
            ));
        }
        if pipe.joints.is_empty() {
            out.push(format!("{at}: `juntas` vacía"));
        }
    }
    for (i, f) in c.fittings.iter().enumerate() {
        let at = format!("accesorios[{i}] ({})", f.kind.key());
        if f.ports.len() != f.kind.port_count() {
            out.push(format!(
                "{at}: tiene {} boca(s) y un {} tiene {}",
                f.ports.len(),
                f.kind.key(),
                f.kind.port_count()
            ));
        }
        if let Some(a) = f.angle_deg
            && !(a.is_finite() && a > 0.0 && a <= 180.0)
        {
            out.push(format!("{at}: `angulo_grados` = {a} fuera de (0, 180]"));
        }
        for (k, port) in f.ports.iter().enumerate() {
            let numbers = [
                ("dn", Some(port.dn)),
                ("insercion_mm", port.insertion_mm.value()),
            ];
            for (field, v) in numbers {
                if let Some(v) = v
                    && !(v.is_finite() && v > 0.0)
                {
                    out.push(format!("{at}, bocas[{k}]: `{field}` = {v} no es positivo"));
                }
            }
        }
    }
    out
}

fn duplicated_row(c: &Catalogue) -> Option<&Pipe> {
    let mut seen = HashSet::new();
    c.pipes
        .iter()
        .find(|p| !seen.insert((p.dn.to_bits(), p.class.trim().to_lowercase())))
}

fn listed(code: ErrorCode, what: &str, items: &[String]) -> RedesError {
    let shown: Vec<&str> = items.iter().take(EXAMPLES).map(String::as_str).collect();
    let rest = items.len().saturating_sub(EXAMPLES);
    let tail = if rest > 0 {
        format!("; y {rest} más")
    } else {
        String::new()
    };
    RedesError::new(
        code,
        format!("{} {what}: {}{tail}", items.len(), shown.join("; ")),
    )
}

fn report_of(c: &Catalogue, network: Network, assignment: &Assignment) -> CatalogueReport {
    let mut gaps: BTreeMap<&'static str, usize> = BTreeMap::new();
    for pipe in &c.pipes {
        let declared = [
            ("diametro_interior_mm", pipe.inside_diameter_mm.value()),
            ("espesor_mm", pipe.wall_mm.value()),
            ("sdr", pipe.sdr.value()),
            ("serie_s", pipe.series_s.value()),
            ("pn_bar", pipe.pn_bar.value()),
            ("longitud_m", pipe.length_m.value()),
            ("deflexion_junta_grados", pipe.joint_deflection_deg.value()),
            ("radio_curvatura_min", pipe.min_bend_radius.number()),
        ];
        for (field, v) in declared {
            if v.is_none() {
                *gaps.entry(field).or_insert(0) += 1;
            }
        }
    }
    for f in &c.fittings {
        for port in &f.ports {
            if port.insertion_mm.value().is_none() {
                *gaps.entry("insercion_mm").or_insert(0) += 1;
            }
        }
    }
    let mut dn: Vec<f64> = c.pipes.iter().map(|p| p.dn).collect();
    dn.sort_by(f64::total_cmp);
    dn.dedup();
    let avisos = gaps
        .iter()
        .map(|(field, n)| {
            format!("`{field}` sin dato del fabricante en {n} fila(s): se mostrará —")
        })
        .collect();
    CatalogueReport {
        fabricante: c.manufacturer.clone(),
        linea: c.line.clone(),
        norma: c.standard.clone(),
        material: c.material.key(),
        trazado: c.routing.key(),
        red: network.key(),
        tubos: c.pipes.len(),
        accesorios: c.fittings.len(),
        dn,
        asignacion: assignment.clone(),
        sin_dato: gaps,
        reemplaza: false,
        avisos,
        densidad: c.density.clone(),
    }
}

fn fmt_num(v: f64) -> String {
    if v.fract() == 0.0 {
        format!("{v:.0}")
    } else {
        v.to_string()
    }
}

/// How a piece drawn without a catalogue entry is labelled, wherever its source is shown (D22).
pub const NO_MANUFACTURER_SPEC: &str = "sin especificación de fabricante";

/// The key a material written by hand stands for: «PVC» and «Hierro dúctil» are `pvc` and
/// `hierro_ductil`. Nothing else is assumed: «PE» or «HDPE» are not `pead`.
pub fn material_key(text: &str) -> String {
    let plain: String = text
        .trim()
        .to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' | 'ä' => 'a',
            'é' | 'è' | 'ë' => 'e',
            'í' | 'ì' | 'ï' => 'i',
            'ó' | 'ò' | 'ö' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            '-' => ' ',
            other => other,
        })
        .collect();
    plain.split_whitespace().collect::<Vec<_>>().join("_")
}

fn same_class(a: &str, b: &str) -> bool {
    a.trim().to_lowercase() == b.trim().to_lowercase()
}

/// One row of the project's catalogue that an object of the network matches, with its catalogue.
/// The row's type names its table, so a pipe lookup cannot hand back a fitting (F15-10b).
#[derive(Debug)]
pub struct Entry<'a, R> {
    pub catalogue: &'a AssignedCatalogue,
    pub row: &'a R,
}

/// A row of a catalogue table, as its source line cites it.
pub trait TableRow {
    fn reference(&self) -> &str;
}

impl TableRow for Pipe {
    fn reference(&self) -> &str {
        &self.reference
    }
}

impl TableRow for Fitting {
    fn reference(&self) -> &str {
        &self.reference
    }
}

impl<R: TableRow> Entry<'_, R> {
    pub fn reference(&self) -> &str {
        self.row.reference()
    }

    /// The source line of every value taken from this row: catalogue, document and table/page.
    pub fn source_line(&self) -> String {
        self.catalogue.catalogo.source_line(self.reference())
    }
}

fn system_of(family: &str) -> &str {
    family.split('.').next().unwrap_or(family)
}

fn text_attr(v: Option<&Attr>) -> Option<&str> {
    match v {
        Some(Attr::Text(t)) if !t.trim().is_empty() => Some(t.as_str()),
        _ => None,
    }
}

/// The network of a link: its family's category.
pub fn network_of_link(link: &Link) -> Result<Network, String> {
    Network::parse(system_of(&link.family))
        .ok_or_else(|| format!("la familia {} no es de agua ni de saneamiento", link.family))
}

/// The network of a fitting: the one all its pipes belong to.
pub fn network_of_node(p: &Project, node: &Node) -> Result<Network, String> {
    let systems: BTreeSet<&str> = p.tramos_de(node.id).map(|l| system_of(&l.family)).collect();
    match systems.iter().collect::<Vec<_>>().as_slice() {
        [one] => Network::parse(one),
        _ => None,
    }
    .ok_or_else(|| "sus tramos no son de una sola red (agua o saneamiento)".into())
}

/// The catalogue of a link: the one the delivery assigned to it, else to its zone, else to its
/// network for its material (F20-00e). Never chosen by the app: without one, the reason.
pub fn catalogue_of_link<'a>(p: &'a Project, link: &Link) -> Result<&'a AssignedCatalogue, String> {
    let network = network_of_link(link)?;
    let material = text_attr(link.get("material")).ok_or("el tramo no declara su material")?;
    assigned_catalogue(p, network, &Member::of_link(link), material)
}

/// Inner diameter (mm) the link's catalogue row publishes for its DN and class (D22), if any.
pub fn catalogue_inside_diameter_mm(p: &Project, link: &Link) -> Option<f64> {
    let catalogue = catalogue_of_link(p, link).ok()?;
    let entry = pipe_entry(catalogue, link.dn()?, text_attr(link.get("clase_tuberia"))).ok()?;
    entry.row.inside_diameter_mm.value().filter(|d| *d > 0.0)
}

/// [`catalogue_of_link`] for a fitting, in the network of its pipes.
pub fn catalogue_of_node<'a>(p: &'a Project, node: &Node) -> Result<&'a AssignedCatalogue, String> {
    let network = network_of_node(p, node)?;
    let material = text_attr(node.get("material")).ok_or("el accesorio no declara su material")?;
    assigned_catalogue(p, network, &Member::of_node(node), material)
}

/// The catalogue an object of `network` declaring `material` is drawn with: its own assignment
/// (a material that differs is reported, not overridden), else its zone's, else the network's.
pub fn assigned_catalogue<'a>(
    p: &'a Project,
    network: Network,
    member: &Member,
    material: &str,
) -> Result<&'a AssignedCatalogue, String> {
    let key = material_key(material);
    let in_network = || p.catalogos.iter().filter(move |c| c.red == network);
    if let Some(own) = in_network().find(|c| c.asignacion.names_code(member.code)) {
        if own.material().key() != key {
            return Err(format!(
                "{} declara material «{material}» y la entrega le asigna el catálogo de {} {}: no se corrige",
                member.code,
                own.material().key(),
                own.catalogo.manufacturer
            ));
        }
        return in_millimetres(own);
    }
    let zones: Vec<&str> = p
        .zonas
        .iter()
        .filter(|z| z.contains(member))
        .map(|z| z.name.as_str())
        .collect();
    let zonal: Vec<&AssignedCatalogue> = in_network()
        .filter(|c| c.material().key() == key)
        .filter(|c| matches!(&c.asignacion, Assignment::Zona { zona } if zones.contains(&zona.as_str())))
        .collect();
    match zonal.as_slice() {
        [one] => return in_millimetres(one),
        [] => {}
        many => {
            let names: Vec<String> = many.iter().map(|c| c.asignacion.label()).collect();
            return Err(format!(
                "{} está en varias zonas con catálogo de {key} ({}): la entrega debe decir cuál",
                member.code,
                names.join(", ")
            ));
        }
    }
    let whole = in_network().find(|c| c.asignacion == Assignment::Red && c.material().key() == key);
    match whole {
        Some(c) => in_millimetres(c),
        None => Err(format!(
            "el proyecto no tiene catálogo de {} para el material «{material}»",
            network.key()
        )),
    }
}

fn in_millimetres(c: &AssignedCatalogue) -> Result<&AssignedCatalogue, String> {
    if c.catalogo.dn_unit != DnUnit::Millimetres {
        return Err(format!(
            "el catálogo de {} da el DN en pulgadas y el objeto en mm: no se convierte",
            c.catalogo.manufacturer
        ));
    }
    Ok(c)
}

/// The pipe row of the link's catalogue with its DN and class (D22).
pub fn pipe_entry<'a>(
    catalogue: &'a AssignedCatalogue,
    dn_mm: u32,
    class: Option<&str>,
) -> Result<Entry<'a, Pipe>, String> {
    let Some(class) = class.filter(|c| !c.trim().is_empty()) else {
        return Err("el tramo no declara su clase (clase_tuberia)".into());
    };
    catalogue
        .catalogo
        .pipes
        .iter()
        .find(|row| row.dn == f64::from(dn_mm) && same_class(&row.class, class))
        .map(|row| Entry { catalogue, row })
        .ok_or_else(|| {
            format!(
                "el catálogo de {} no tiene DN {dn_mm} clase «{class}»",
                catalogue.catalogo.manufacturer
            )
        })
}

/// The fitting row of the fitting's catalogue of this kind and port DNs; an elbow must also have
/// the angle it is drawn with (D22).
pub fn fitting_entry<'a>(
    catalogue: &'a AssignedCatalogue,
    kind: &str,
    port_dns: &[u32],
    angle_deg: Option<f64>,
) -> Result<Entry<'a, Fitting>, String> {
    let mut wanted: Vec<f64> = port_dns.iter().map(|d| f64::from(*d)).collect();
    wanted.sort_by(f64::total_cmp);
    let angle_matches = |f: &Fitting| match (f.angle_deg, angle_deg) {
        (Some(a), Some(b)) => (a - b).abs() < ANGLE_TOLERANCE_DEG,
        (_, None) => true,
        (None, Some(_)) => false,
    };
    catalogue
        .catalogo
        .fittings
        .iter()
        .find(|f| {
            let mut dns: Vec<f64> = f.ports.iter().map(|q| q.dn).collect();
            dns.sort_by(f64::total_cmp);
            f.kind.key() == kind && dns == wanted && angle_matches(f)
        })
        .map(|row| Entry { catalogue, row })
        .ok_or_else(|| {
            let dns: Vec<String> = port_dns.iter().map(u32::to_string).collect();
            let angle = angle_deg.map_or(String::new(), |a| format!(" de {}°", fmt_num(a)));
            format!(
                "el catálogo de {} no tiene {kind}{angle} DN {}",
                catalogue.catalogo.manufacturer,
                dns.join("×")
            )
        })
}

/// An elbow drawn at 45.0° is the catalogue's 45° elbow; the drawn angle is already stepped.
const ANGLE_TOLERANCE_DEG: f64 = 0.5;
