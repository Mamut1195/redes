//! The project as IFC 4.3 for Bonsai (F19-02, D77): the core writes what the model holds as JSON
//! text and `tools/blender/export_ifc.py` turns it into a `.ifc` with IfcOpenShell inside Blender
//! without a window.
//!
//! The objects, their placement, their baked pieces or parametric fallback and every property
//! with its source come from the Blender scene text ([`blender_scene`], D75), so nothing is placed
//! twice. This module only adds what IFC asks for: the IFC entity of each object (by family and
//! subtype, [`ifc_class`]), the systems, and the georeferencing of the project CRS with the local
//! origin as the map conversion. Nothing is computed or filled in: a family without an IFC 4.3
//! class is an `IfcBuildingElementProxy` that says so.
//!
//! For 4D (F19-03, D79) the objects whose delivery declares a construction stage (the common
//! attribute `etapa`) are grouped by it, one `IfcGroup` per stage with its declared name, so the
//! schedule is built in Bonsai. An object without one is in no stage: Redes does not plan.

use std::collections::BTreeMap;

use serde::Serialize;
use serde_json::Value as Json;

use crate::base::VerticalDatum;
use crate::base::catalogue::Network;
use crate::blender_scene::{BlenderSceneRequest, SceneSummary, blender_scene_whole_terrain};
use crate::crs::Crs;
use crate::error::RedesError;
use crate::families::Value;
use crate::family_key::Family;
use crate::model::{ElementId, Project};
use crate::redes_err;
use crate::storage::Storage;

/// Schema of the text `export_ifc.py` reads.
pub const IFC_SCENE_SCHEMA: &str = "redes.escena_ifc/1";
/// The script that writes the `.ifc`, next to the piece recipes in `tools/blender/`.
pub const IFC_SCRIPT: &str = "export_ifc.py";
/// Its contract: like `build_scene.escena.json`, not a piece recipe (D75).
pub const IFC_CONTRACT: &str = "export_ifc.escena.json";
/// The IFC release written: IFC 4.3 ADD2, the one with infrastructure and georeferencing.
pub const IFC_RELEASE: &str = "IFC4X3_ADD2";
/// The entity of an object whose family has no IFC 4.3 class (D77).
pub const PROXY_ENTITY: &str = "IfcBuildingElementProxy";
/// The common attribute that names an object's construction stage (F19-03).
pub const STAGE_KEY: &str = "etapa";
/// The entity of a construction stage (D79).
pub const STAGE_ENTITY: &str = "IfcGroup";

const USER_DEFINED: &str = "USERDEFINED";

/// The IFC class of an object: its entity and predefined type.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct IfcClass {
    pub entidad: &'static str,
    pub tipo_predefinido: &'static str,
    /// `ObjectType` when the predefined type is `USERDEFINED`: the subtype, else the family.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tipo_objeto: Option<String>,
    /// Why the object is a proxy, when it is.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub respaldo: Option<String>,
}

/// The IFC text and what it holds.
pub struct IfcScene {
    pub text: String,
    pub summary: IfcSummary,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize)]
pub struct IfcSummary {
    pub escena: SceneSummary,
    /// Objects per IFC entity.
    pub entidades: BTreeMap<String, usize>,
    /// Objects written as `IfcBuildingElementProxy` because their family has no IFC 4.3 class.
    pub respaldo_ifc: usize,
    pub sistemas: Vec<String>,
    pub crs: String,
    /// Objects per declared construction stage.
    pub etapas: BTreeMap<String, usize>,
    /// Objects whose delivery declares no stage, or one that cannot be read: in no group.
    pub sin_etapa: usize,
    /// Objects whose `etapa` cannot be read as a stage, in code order (D146).
    pub etapa_ilegible: Vec<UnreadableStage>,
}

/// An object whose declared `etapa` is neither a text nor a whole number (a decimal with a
/// fraction, a boolean): it goes out in no stage group, and the value read is said as it is.
#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct UnreadableStage {
    /// `nodo` or `tramo`.
    pub clase: &'static str,
    pub codigo: String,
    pub valor: String,
    #[serde(skip)]
    pub id: ElementId,
}

/// The warning of an object whose stage cannot be read (D146).
pub const UNREADABLE_STAGE_WARNING: &str = "W_IFC_ETAPA_ILEGIBLE";

/// Warning codes of the IFC export, for `redes esquema`.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    UNREADABLE_STAGE_WARNING,
    "exportar ifc: la etapa (attrs.etapa) de un objeto no es texto ni un entero (un decimal con fracción, un booleano): el objeto se exporta fuera de todo grupo de etapa, sin redondear ni adivinar; uno por objeto, con su código y el valor leído, y data.resumen.etapa_ilegible los lista (D146)",
    0,
)];

#[derive(Serialize)]
struct IfcDoc {
    schema: &'static str,
    ifc: IfcPart,
    escena: Json,
}

#[derive(Serialize)]
struct IfcPart {
    version: &'static str,
    proyecto: ProjectId,
    georreferencia: Georeference,
    /// One per object of `escena.objetos`, in the same order.
    clases: Vec<IfcClass>,
    sistemas: BTreeMap<String, SystemSpec>,
    /// One group per declared stage, in name order.
    etapas: Vec<StageGroup>,
}

/// A construction stage as declared: its name and its members, as indices of `escena.objetos`.
#[derive(Serialize)]
struct StageGroup {
    nombre: String,
    entidad: &'static str,
    miembros: Vec<usize>,
}

#[derive(Serialize)]
struct ProjectId {
    nombre: String,
    /// The seed of every `GlobalId`, so two exports of the project keep their identities.
    id: String,
}

/// `IfcProjectedCRS` and `IfcMapConversion`: local coordinates plus the origin are the CRS ones.
#[derive(Serialize)]
struct Georeference {
    nombre: String,
    descripcion: String,
    datum_geodesico: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    datum_vertical: Option<String>,
    epsg: Option<u32>,
    /// E and N of the local origin, in `f64` and as text so no digit is lost.
    este: f64,
    norte: f64,
    este_texto: String,
    norte_texto: String,
}

#[derive(Serialize)]
struct SystemSpec {
    nombre: String,
    tipo_predefinido: &'static str,
}

/// The project as `export_ifc.py` reads it. The same project and library give the same text.
/// A CRS Redes cannot read is `E_CRS`: the georeference is never assumed (D25).
pub fn ifc_scene(
    p: &Project,
    req: &BlenderSceneRequest,
    storage: &dyn Storage,
) -> Result<IfcScene, RedesError> {
    let scene = blender_scene_whole_terrain(p, req, storage)?;
    let escena: Json = serde_json::from_str(&scene.text)
        .map_err(|e| redes_err!(Internal, "escena para IFC: {e}"))?;
    let clases = object_classes(&escena);
    let sistemas = systems(&escena);
    let georreferencia = georeference(p)?;
    let (etapas, etapa_ilegible) = stage_groups(p, &escena);
    let staged: usize = etapas.iter().map(|g| g.miembros.len()).sum();
    let summary = IfcSummary {
        escena: scene.summary,
        entidades: count_entities(&clases),
        respaldo_ifc: clases.iter().filter(|c| c.respaldo.is_some()).count(),
        sistemas: sistemas.keys().cloned().collect(),
        crs: georreferencia.nombre.clone(),
        etapas: etapas
            .iter()
            .map(|g| (g.nombre.clone(), g.miembros.len()))
            .collect(),
        sin_etapa: clases.len() - staged,
        etapa_ilegible,
    };
    let doc = IfcDoc {
        schema: IFC_SCENE_SCHEMA,
        ifc: IfcPart {
            version: IFC_RELEASE,
            proyecto: ProjectId {
                nombre: p.name.clone(),
                id: p.id.clone(),
            },
            georreferencia,
            clases,
            sistemas,
            etapas,
        },
        escena,
    };
    let text = serde_json::to_string(&doc).map_err(|e| redes_err!(Internal, "IFC: {e}"))?;
    Ok(IfcScene { text, summary })
}

fn scene_objects(escena: &Json) -> &[Json] {
    escena["objetos"].as_array().map_or(&[], Vec::as_slice)
}

fn object_classes(escena: &Json) -> Vec<IfcClass> {
    scene_objects(escena)
        .iter()
        .map(|o| {
            let family = o["familia"].as_str().unwrap_or_default();
            let subtype = o["propiedades"]["redes_subtipo"]
                .as_str()
                .unwrap_or_default();
            ifc_class(family, subtype)
        })
        .collect()
}

fn count_entities(classes: &[IfcClass]) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for c in classes {
        *out.entry(c.entidad.to_string()).or_insert(0) += 1;
    }
    out
}

/// One `IfcDistributionSystem` per network that has objects; a common object goes to none (D67).
fn systems(escena: &Json) -> BTreeMap<String, SystemSpec> {
    let mut out = BTreeMap::new();
    for network in [Network::Agua, Network::Saneamiento] {
        let present = scene_objects(escena)
            .iter()
            .any(|o| o["red"].as_str() == Some(network.key()));
        if present {
            out.insert(network.key().to_string(), system_of(network));
        }
    }
    out
}

fn system_of(network: Network) -> SystemSpec {
    match network {
        Network::Agua => SystemSpec {
            nombre: "Red de agua potable".into(),
            tipo_predefinido: "WATERSUPPLY",
        },
        Network::Saneamiento => SystemSpec {
            nombre: "Red de alcantarillado".into(),
            tipo_predefinido: "SEWAGE",
        },
    }
}

/// The objects of each declared stage, and those whose stage cannot be read. The scene names each
/// object by its class and code.
fn stage_groups(p: &Project, escena: &Json) -> (Vec<StageGroup>, Vec<UnreadableStage>) {
    let nodes = p.nodes.iter().filter(|n| !n.deleted);
    let links = p.links.iter().filter(|l| !l.deleted);
    let objects = nodes
        .map(|n| ("nodo", n.code.as_str(), n.id, n.get(STAGE_KEY)))
        .chain(links.map(|l| ("tramo", l.code.as_str(), l.id, l.get(STAGE_KEY))));
    let mut declared: BTreeMap<(&str, &str), String> = BTreeMap::new();
    let mut unreadable = Vec::new();
    for (clase, codigo, id, value) in objects {
        match stage_of(value) {
            StageRead::Stage(stage) => {
                declared.insert((clase, codigo), stage);
            }
            StageRead::NoStage => {}
            StageRead::Unreadable(valor) => unreadable.push(UnreadableStage {
                clase,
                codigo: codigo.to_string(),
                valor,
                id,
            }),
        }
    }
    unreadable.sort_by(|a, b| a.codigo.cmp(&b.codigo));
    (stage_members(escena, &declared), unreadable)
}

/// One group per declared stage with the indices of its objects in the scene.
fn stage_members(escena: &Json, declared: &BTreeMap<(&str, &str), String>) -> Vec<StageGroup> {
    let mut members: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (i, o) in scene_objects(escena).iter().enumerate() {
        let class = o["propiedades"]["redes_clase"].as_str().unwrap_or_default();
        let code = o["nombre"].as_str().unwrap_or_default();
        if let Some(stage) = declared.get(&(class, code)) {
            members.entry(stage.clone()).or_default().push(i);
        }
    }
    members
        .into_iter()
        .map(|(nombre, miembros)| StageGroup {
            nombre,
            entidad: STAGE_ENTITY,
            miembros,
        })
        .collect()
}

/// How an object's `etapa` reads.
enum StageRead {
    Stage(String),
    /// Absent or blank.
    NoStage,
    /// Neither a text nor a whole number, with the value read (D146).
    Unreadable(String),
}

/// The stage as declared: a text, or a whole number written as one. Absent or blank is no stage;
/// a boolean or a decimal with a fraction is unreadable, never rounded. A decimal with no
/// fraction (`3.0`) is the same stage as `3`: the DXF round trip turns one into the other, and the
/// stage must not appear or vanish with it (D145).
fn stage_of(value: Option<&Value>) -> StageRead {
    let Some(value) = value else {
        return StageRead::NoStage;
    };
    let name = match value {
        Value::Text(t) => t.trim().to_string(),
        Value::Int(i) => i.to_string(),
        Value::Num(n) => match whole_number(*n) {
            Some(i) => i.to_string(),
            None => return StageRead::Unreadable(format!("{n}")),
        },
        Value::Bool(b) => return StageRead::Unreadable(b.to_string()),
    };
    if name.is_empty() {
        StageRead::NoStage
    } else {
        StageRead::Stage(name)
    }
}

/// The integer a decimal stands for, when it has no fraction and fits an `i64`.
fn whole_number(n: f64) -> Option<i64> {
    const I64_LIMIT: f64 = 9_223_372_036_854_775_808.0; // 2^63
    (n.fract() == 0.0 && (-I64_LIMIT..I64_LIMIT).contains(&n)).then_some(n as i64)
}

fn georeference(p: &Project) -> Result<Georeference, RedesError> {
    let crs = Crs::parse_projected(&p.crs)?;
    let epsg = crs.epsg();
    let (nombre, descripcion) = match epsg {
        Some(_) => (crs.id.clone(), crs.name.clone()),
        None => (crs.name.clone(), crs.id.clone()),
    };
    let datum_vertical = match p.vertical_datum {
        VerticalDatum::Undeclared => None,
        declared => Some(declared.label().to_string()),
    };
    Ok(Georeference {
        nombre,
        descripcion,
        datum_geodesico: crs.datum.name(),
        datum_vertical,
        epsg,
        este: p.origin.x,
        norte: p.origin.y,
        este_texto: format!("{}", p.origin.x),
        norte_texto: format!("{}", p.origin.y),
    })
}

/// The IFC 4.3 class of an object of `family` and `subtype` (D77). A family without its own
/// class, or one the registry does not know, is an `IfcBuildingElementProxy` that says why.
pub fn ifc_class(family: &str, subtype: &str) -> IfcClass {
    let Some(f) = Family::of(family) else {
        return proxy(family, subtype, "familia que no está en el registro");
    };
    let Some((entity, predefined)) = entity_of(f, subtype) else {
        return proxy(
            family,
            subtype,
            "IFC 4.3 no tiene una clase para esta familia",
        );
    };
    let tipo_objeto = (predefined == USER_DEFINED).then(|| object_type(family, subtype));
    IfcClass {
        entidad: entity,
        tipo_predefinido: predefined,
        tipo_objeto,
        respaldo: None,
    }
}

fn proxy(family: &str, subtype: &str, why: &str) -> IfcClass {
    IfcClass {
        entidad: PROXY_ENTITY,
        tipo_predefinido: USER_DEFINED,
        tipo_objeto: Some(object_type(family, subtype)),
        respaldo: Some(format!("{family}: {why}; se exporta como {PROXY_ENTITY}")),
    }
}

fn object_type(family: &str, subtype: &str) -> String {
    if subtype.trim().is_empty() {
        family.to_string()
    } else {
        subtype.to_string()
    }
}

/// The entity and predefined type of a family; `None`: IFC 4.3 has no class for it.
fn entity_of(f: Family, subtype: &str) -> Option<(&'static str, &'static str)> {
    use Family as F;
    let class = match f {
        F::SewerPipe
        | F::WaterPipe
        | F::SewerConnection
        | F::WaterConnection
        | F::Channel
        | F::InvertedSiphon => ("IfcPipeSegment", USER_DEFINED),
        F::Fitting => ("IfcPipeFitting", fitting_type(subtype)),
        F::Manhole => ("IfcDistributionChamberElement", "MANHOLE"),
        F::InspectionBox => ("IfcDistributionChamberElement", "INSPECTIONCHAMBER"),
        F::Chamber | F::MeterBox | F::ConductionChamber => {
            ("IfcDistributionChamberElement", chamber_type(subtype))
        }
        F::Valve | F::Cock => ("IfcValve", valve_type(subtype)),
        F::WaterTank => ("IfcTank", "STORAGE"),
        F::Meter => ("IfcFlowMeter", "WATERMETER"),
        F::FlowGauge => ("IfcFlowMeter", USER_DEFINED),
        F::Hydrant => ("IfcFireSuppressionTerminal", "FIREHYDRANT"),
        F::StormInlet => ("IfcWasteTerminal", "GULLYSUMP"),
        F::GreaseTrap => ("IfcInterceptor", grease_trap_type(subtype)),
        F::GritTrap => ("IfcInterceptor", USER_DEFINED),
        F::Filter => ("IfcFilter", "WATERFILTER"),
        F::Screen => ("IfcFilter", "STRAINER"),
        F::ReceivingBody => ("IfcGeographicElement", USER_DEFINED),
        F::Crossing if subtype == "alcantarilla_vial" => ("IfcPipeSegment", "CULVERT"),
        F::Outfall
        | F::Catchment
        | F::Intake
        | F::TreatmentPlant
        | F::SewerPumping
        | F::WaterPumping
        | F::Cover
        | F::Ladder
        | F::ThrustBlock
        | F::Crossing
        | F::Benchmark
        | F::RapidMix
        | F::Flocculator
        | F::WaterSettler
        | F::SewageSettler
        | F::Reactor
        | F::Lagoon
        | F::TricklingFilter
        | F::GritChamber
        | F::Disinfection
        | F::Gate
        | F::DryingBed
        | F::Shed => return None,
    };
    Some(class)
}

fn fitting_type(subtype: &str) -> &'static str {
    match subtype {
        "codo" | "curva" => "BEND",
        "tee" | "cruz" => "JUNCTION",
        "reduccion" | "ampliacion" => "TRANSITION",
        "union" | "brida" | "junta_desmontaje" | "adaptador_brida_espiga" => "CONNECTOR",
        "tapon" => "OBSTRUCTION",
        _ => USER_DEFINED,
    }
}

fn chamber_type(subtype: &str) -> &'static str {
    match subtype {
        "medidor" | "medicion" => "METERCHAMBER",
        "valvula" | "valvulas" => "VALVECHAMBER",
        "inspeccion" | "inspeccion_rectangular" => "INSPECTIONCHAMBER",
        _ => USER_DEFINED,
    }
}

fn valve_type(subtype: &str) -> &'static str {
    match subtype {
        "compuerta" => "ISOLATING",
        "retencion" => "CHECK",
        "aire" => "AIRRELEASE",
        "reduccion_presion" => "PRESSUREREDUCING",
        "alivio" => "PRESSURERELIEF",
        "reguladora_caudal" => "REGULATING",
        "corporacion" | "banqueta" => "STOPCOCK",
        _ => USER_DEFINED,
    }
}

fn grease_trap_type(subtype: &str) -> &'static str {
    match subtype {
        "separador_aceites" => "OIL",
        _ => "GREASE",
    }
}

#[cfg(test)]
mod tests;
