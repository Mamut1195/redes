//! The **whole chain** demo: intake in a ravine → conveyance → water treatment plant → reservoir
//! → distribution, and the sewers down to their plant and outfall.
//!
//! The terrain is real (F17-09): a Copernicus GLO-30 crop next to Guamote (Chimborazo) that
//! enters through the `redes.topografia/1` contract as an agent following the skill writes it
//! (`demo/topografia/`, docs/familias/F17-09-ejemplo-real.md). The network is made up: every
//! level is derived from the TIN under the object, so it is demo data, not a design.

use std::collections::BTreeMap;
use std::path::Path;

use crate::demo::demo_node;
use crate::error::RedesError;
use crate::families::Value;
use crate::geom::{P2, P3};
use crate::model::{
    DeclaredHeightReference, ElementId, EstadoObjeto, EstadoProyecto, Fuente, HeightReference,
    Link, Node, Project,
};
use crate::redes_err;
use crate::terrain::{Terrain, VerticalDatum};

/// The Copernicus GLO-30 crop the chain sits on, as an agent writes it with the skill.
const SURVEY_PATH: &str = "demo/topografia/guamote-glo30.topografia.json";
const SURVEY: &str = include_str!("../../../demo/topografia/guamote-glo30.topografia.json");
/// The demo is rebuilt identically every time, so its sources carry the day it was made.
const DEMO_DATE: &str = "2026-11-28";

/// Source of the demo numbers that a real project would bring from its design (F17-03).
pub const DEMO_SOURCE: &str = "demo: dato de ejemplo, no de un diseño";

/// Depth from the top of a structure to its invert when the family declares no floor.
const DEFAULT_DEPTH_M: f64 = 1.8;
/// Axis of a buried water main under the ground. Water pipes declare axis heights, as a pressure
/// design (EPANET, a Civil 3D pressure network) gives them (D27); demo data, not a design.
const MAIN_AXIS_DEPTH_M: f64 = 1.2;
/// A buried main gets a vertex at least this often, so it follows the 30 m grid of the DEM.
const MAIN_VERTEX_SPACING_M: f64 = 15.0;

/// A point in UTM 17S (E, N), metres.
type Utm = (f64, f64);

fn utm(at: Utm) -> P2 {
    P2::new(at.0, at.1)
}

fn round_cm(z: f64) -> f64 {
    (z * 100.0).round() / 100.0
}

/// Ground height of the demo terrain. Every object of the demo lies on the crop.
fn ground(p: &Project, at: P2) -> Result<f64, RedesError> {
    p.terrain.as_ref().and_then(|t| t.z_at(at)).ok_or_else(|| {
        redes_err!(
            TopoGeometry,
            "demo: ({}, {}) cae fuera del terreno de la demo",
            at.x,
            at.y
        )
    })
}

/// The demo node with `code`, or `E_STATE_NOT_FOUND` naming it.
fn demo_node_by_code<'a>(p: &'a mut Project, code: &str) -> Result<&'a mut Node, RedesError> {
    p.node_by_code_mut(code)
        .ok_or_else(|| redes_err!(StateNotFound, "demo: falta {code}"))
}

/// The crop enters like any survey: validated and triangulated by the product (D18).
fn demo_terrain(p: &Project) -> Result<Terrain, RedesError> {
    let (terrain, _) = crate::survey::survey_terrain(p, SURVEY, Path::new(SURVEY_PATH))
        .map_err(|e| e.context(SURVEY_PATH))?;
    Ok(terrain)
}

/// A structure placed on the ground: its top is `top_above_ground_m` over the terrain at its
/// plan position and its `levels` are given from that top (negative: below it).
struct Structure<'a> {
    family: &'a str,
    ty: &'a str,
    code: &'a str,
    at: Utm,
    top_above_ground_m: f64,
    dims: &'a [(&'a str, f64)],
    levels: &'a [(&'a str, f64)],
}

fn place(p: &mut Project, s: Structure) -> Result<ElementId, RedesError> {
    let z_terrain = round_cm(ground(p, utm(s.at))?);
    let top = round_cm(z_terrain + s.top_above_ground_m);
    let mut attrs: BTreeMap<String, Value> = s
        .dims
        .iter()
        .map(|(k, v)| ((*k).to_string(), Value::Num(*v)))
        .collect();
    for (k, below_top) in s.levels {
        attrs.insert((*k).to_string(), Value::Num(round_cm(top + below_top)));
    }
    p.add_node(Node {
        id: ElementId::new(0, 0),
        family: s.family.into(),
        ty: s.ty.into(),
        code: s.code.into(),
        pos: utm(s.at),
        z_terrain,
        z_rim: top,
        z_invert: round_cm(top - DEFAULT_DEPTH_M),
        attrs,
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        modelo: None,
        deleted: false,
        sin_dato: Vec::new(),
    })
    .map_err(|e| e.context(s.code))
}

/// Height of the plant's sheds, their roof over the ground.
const SHED_HEIGHT_M: f64 = 3.0;

/// A building or ground tank stands on the ground, not 1.8 m under its top.
fn stand_on_ground(p: &mut Project, code: &str) -> Result<(), RedesError> {
    let n = demo_node_by_code(p, code)?;
    n.z_invert = n.z_terrain;
    Ok(())
}

/// Where a pipe meets a node: at a level below the node's top, or buried like a main.
#[derive(Clone, Copy)]
enum Level {
    BelowTop(f64),
    Buried,
}

#[derive(Clone, Copy)]
struct End {
    node: ElementId,
    level: Level,
}

fn below_top(node: ElementId, metres: f64) -> End {
    End {
        node,
        level: Level::BelowTop(metres),
    }
}

fn buried(node: ElementId) -> End {
    End {
        node,
        level: Level::Buried,
    }
}

fn end_point(p: &Project, end: End) -> Result<P3, RedesError> {
    let n = demo_node(p, end.node)?;
    let z = match end.level {
        Level::BelowTop(metres) => n.z_rim + metres,
        Level::Buried => ground(p, n.pos)? - MAIN_AXIS_DEPTH_M,
    };
    Ok(P3::new(n.pos.x, n.pos.y, round_cm(z)))
}

struct Pipe<'a> {
    family: &'a str,
    ty: &'a str,
    code: &'a str,
    dn: u32,
    material: &'a str,
}

/// A gravity pipe: a straight grade from one end to the other.
fn gravity_pipe(p: &mut Project, pipe: Pipe, from: End, to: End) -> Result<ElementId, RedesError> {
    let (a, b) = (end_point(p, from)?, end_point(p, to)?);
    let middle = P3::new(
        (a.x + b.x) * 0.5,
        (a.y + b.y) * 0.5,
        round_cm((a.z + b.z) * 0.5),
    );
    add_pipe(p, pipe, from.node, to.node, vec![a, middle, b])
}

/// A pressure main: buried under the ground all along its straight run in plan.
fn buried_main(p: &mut Project, pipe: Pipe, from: End, to: End) -> Result<ElementId, RedesError> {
    let (a, b) = (end_point(p, from)?, end_point(p, to)?);
    let (start, end) = (a.p2(), b.p2());
    let steps = (start.dist(end) / MAIN_VERTEX_SPACING_M).ceil().max(1.0) as usize;
    let mut path = vec![a];
    for s in 1..steps {
        let q = start.lerp(end, s as f64 / steps as f64);
        path.push(P3::new(
            q.x,
            q.y,
            round_cm(ground(p, q)? - MAIN_AXIS_DEPTH_M),
        ));
    }
    path.push(b);
    add_pipe(p, pipe, from.node, to.node, path)
}

fn add_pipe(
    p: &mut Project,
    pipe: Pipe,
    from: ElementId,
    to: ElementId,
    path: Vec<P3>,
) -> Result<ElementId, RedesError> {
    let reference = declared_reference(pipe.family);
    let (start_invert, end_invert) = declared_inverts(reference, &path);
    p.add_link(Link {
        id: ElementId::new(0, 0),
        family: pipe.family.into(),
        ty: pipe.ty.into(),
        code: pipe.code.into(),
        from,
        to,
        path,
        d_mm: pipe.dn,
        attrs: BTreeMap::from([
            ("diametro_nominal".to_string(), Value::Num(pipe.dn as f64)),
            (
                "material".to_string(),
                Value::Text(pipe.material.to_string()),
            ),
            (
                "espesor_pared".to_string(),
                Value::Num(demo_pipe_wall_m(pipe.material, pipe.dn)),
            ),
        ]),
        datos: BTreeMap::new(),
        estado: EstadoObjeto::Pendiente,
        observaciones: Vec::new(),
        cota_solera_inicio: start_invert,
        cota_solera_fin: end_invert,
        deleted: false,
        sin_dato: Vec::new(),
        modelo: None,
        height_reference: Some(DeclaredHeightReference::new(reference, DEMO_SOURCE)),
    })
    .map_err(|e| e.context(pipe.code))
}

/// A sewer declares the invert at each end, as a plan with `cota_solera_inicio/fin` does: the
/// first and last heights of its path (F18-03c). A path on the axis declares no invert (D27).
fn declared_inverts(reference: HeightReference, path: &[P3]) -> (Option<f64>, Option<f64>) {
    match (reference, path.first(), path.last()) {
        (HeightReference::Solera, Some(a), Some(b)) => (Some(a.z), Some(b.z)),
        _ => (None, None),
    }
}

/// Water pipes declare the height of their axis and sewers that of their invert, each as its
/// design program gives it (D27).
fn declared_reference(family: &str) -> HeightReference {
    if family.starts_with("agua.") {
        HeightReference::Eje
    } else {
        HeightReference::Solera
    }
}

fn water<'a>(ty: &'a str, code: &'a str, dn: u32) -> Pipe<'a> {
    Pipe {
        family: "agua.tuberia",
        ty,
        code,
        dn,
        material: "PVC",
    }
}

fn sewer<'a>(ty: &'a str, code: &'a str, dn: u32) -> Pipe<'a> {
    Pipe {
        family: "saneamiento.tuberia",
        ty,
        code,
        dn,
        material: "hormigon",
    }
}

/// Wall thickness of a demo pipe, so the pipe recipe can bake it (F17-04: a design datum). PVC
/// near SDR 41 on the DN, concrete about a twelfth of the DN plus 2 cm, to the tenth of a mm.
fn demo_pipe_wall_m(material: &str, dn: u32) -> f64 {
    let dn_m = dn as f64 / 1000.0;
    let wall = if material == "hormigon" {
        dn_m / 12.0 + 0.02
    } else {
        dn_m / 41.0
    };
    (wall * 1e4).round() / 1e4
}

/// Wall thickness and material of a demo manhole, so the manhole recipe can bake it (D17: they
/// are design data). Both are attributes of the manhole family, where a delivery declares them
/// and the inspector and the drawing read them (F18-03f): as a `Dato` the inspector showed the
/// wall as imported data, `—` as attribute and a presentation wall at once.
fn declare_demo_manhole_wall(p: &mut Project, code: &str) -> Result<(), RedesError> {
    let n = demo_node_by_code(p, code)?;
    n.attrs.insert("espesor_pared".into(), Value::Num(0.15));
    n.attrs
        .insert("material".into(), Value::Text("hormigon".into()));
    Ok(())
}

/// The intake numbers the recipes take as design data (F17-06) and the demo plan lacks: window
/// height, wall and slab thickness, in metres like their family attributes.
const DEMO_INTAKE_DATA: &[(&str, &[(&str, f64)])] = &[
    ("BC-001", &[("altura_ventana", 0.5), ("espesor_muro", 0.3)]),
    ("DZ-001", &[("espesor_muro", 0.25)]),
    ("CA-001", &[("espesor_muro", 0.2), ("espesor_losa", 0.2)]),
    ("CA-002", &[("espesor_muro", 0.2), ("espesor_losa", 0.2)]),
];

fn declare_demo_intake_data(p: &mut Project) -> Result<(), RedesError> {
    for (code, data) in DEMO_INTAKE_DATA {
        let n = demo_node_by_code(p, code)?;
        for (key, value) in *data {
            n.attrs.insert((*key).into(), Value::Num(*value));
        }
        n.attrs
            .insert("material".into(), Value::Text("hormigon".into()));
    }
    Ok(())
}

/// Makes a demo treatment unit bakeable by its plant recipe (F17-07): its invert is its declared
/// floor (`floor_key`, as a plan import reads `cota_fondo`), its wall thickness and material are
/// declared, and `extra` adds the other design data the recipe asks for. Each number is an
/// attribute of the unit's family in the registry's unit, where a delivery declares it and the
/// inspector shows it (F18-03g): as a `Dato` it showed as imported data and `—` as attribute.
fn declare_demo_plant_unit(
    p: &mut Project,
    code: &str,
    floor_key: &str,
    wall_thickness_m: f64,
    extra: &[(&str, Value)],
) -> Result<(), RedesError> {
    let n = demo_node_by_code(p, code)?;
    n.attrs
        .insert("espesor_pared".into(), Value::Num(wall_thickness_m));
    for (key, value) in extra {
        n.attrs.insert((*key).into(), value.clone());
    }
    n.z_invert = n
        .num(floor_key)
        .ok_or_else(|| redes_err!(StateNotFound, "demo: {code} sin {floor_key}"))?;
    n.attrs
        .insert("material".into(), Value::Text("hormigon".into()));
    Ok(())
}

/// The treatment units of both plants, with what their recipes need (F17-07).
fn declare_demo_plant_units(p: &mut Project) -> Result<(), RedesError> {
    declare_demo_plant_unit(p, "MZ-001", "cota_fondo", 0.20, &[])?;
    declare_demo_plant_unit(p, "FL-001", "cota_fondo", 0.25, &[])?;
    declare_demo_plant_unit(p, "SD-001", "cota_fondo", 0.30, &[])?;
    declare_demo_plant_unit(p, "FI-001", "cota_fondo", 0.30, &[])?;
    demo_node_by_code(p, "FI-001")?
        .attrs
        .insert("tipo_lecho".into(), Value::Text("arena".into()));
    // The contact tank was a 4 m circle the registry has no attribute for; its subtype is a
    // baffled rectangular tank (largo, numero_bafles, altura_util), about the same 50 m3.
    let contact = demo_node_by_code(p, "TQ-001")?;
    contact.attrs.remove("diametro_interior");
    let contact_floor = round_cm(contact.z_rim - 2.8);
    declare_demo_plant_unit(
        p,
        "TQ-001",
        "cota_piso",
        0.20,
        &[
            ("cota_piso", Value::Num(contact_floor)),
            ("largo", Value::Num(6.0)),
            ("ancho", Value::Num(3.0)),
            ("altura_util", Value::Num(2.8)),
            ("numero_bafles", Value::Int(4)),
        ],
    )?;
    declare_demo_plant_unit(
        p,
        "LS-001",
        "cota_fondo",
        0.20,
        &[("diametro_dren", Value::Num(100.0))],
    )?;
    declare_demo_plant_unit(
        p,
        "RJ-002",
        "cota_umbral",
        0.20,
        &[("espesor_barra", Value::Num(10.0))],
    )?;
    declare_demo_plant_unit(p, "DZ-002", "cota_fondo", 0.25, &[])?;
    declare_demo_chain_structures(p)?;
    declare_demo_plant_unit(p, "RX-001", "cota_fondo", 0.30, &[])?;
    declare_demo_plant_unit(
        p,
        "SE-001",
        "cota_fondo",
        0.30,
        &[("altura_util", Value::Num(3.0))],
    )
}

/// The row W = 1 ft (0.305 m) of the standard Parshall table, in metres: D, C, B, G, E, N and K.
/// The demo declares the row as it is published, never worked out.
const DEMO_PARSHALL_ROW: &[(&str, f64)] = &[
    ("ancho_entrada", 0.845),
    ("ancho_salida", 0.61),
    ("longitud_convergente", 1.343),
    ("longitud_divergente", 0.915),
    ("altura_muro", 0.915),
    ("depresion_garganta", 0.229),
    ("desnivel_salida", 0.076),
];

/// The design data the recipes of the chain's last nine objects draw with (F20-08b): sizes,
/// thicknesses and materials a real design would bring, as attributes of their families.
fn declare_demo_chain_structures(p: &mut Project) -> Result<(), RedesError> {
    declare_demo_plant_unit(
        p,
        "RJ-001",
        "cota_umbral",
        0.20,
        &[("espesor_barra", Value::Num(10.0))],
    )?;
    declare_demo_valve_material(p, "VL-002")?;

    declare_demo_plant_unit(p, "AF-001", "cota_umbral", 0.15, &[])?;
    let flume = demo_node_by_code(p, "AF-001")?;
    for (key, value) in DEMO_PARSHALL_ROW {
        flume.attrs.insert((*key).into(), Value::Num(*value));
    }

    declare_demo_data(
        p,
        "DI-001",
        &[
            ("largo", 3.0),
            ("ancho", 2.0),
            ("espesor_losa", 0.15),
            ("diametro_tanque", 1.1),
            ("altura_tanque", 1.4),
        ],
        &[("material", "hormigon"), ("material_tanque", "polietileno")],
    )?;
    stand_on_ground(p, "DI-001")?;

    for code in ["CS-001", "CS-002"] {
        declare_demo_data(
            p,
            code,
            &[("espesor_pared", 0.15), ("espesor_losa", 0.15)],
            &[("material", "hormigon")],
        )?;
    }
    declare_demo_data(
        p,
        "TQ-002",
        &[("espesor_pared", 0.25), ("espesor_losa", 0.20)],
        &[("material", "hormigon")],
    )?;
    declare_demo_data(
        p,
        "DS-001",
        &[
            ("ancho_cabezal", 1.6),
            ("altura_muro", 1.2),
            ("espesor_cabezal", 0.25),
            ("longitud_zampeado", 1.5),
            ("espesor_zampeado", 0.2),
        ],
        &[
            ("material", "hormigon"),
            ("tipo_descarga", "emisario"),
            ("cuerpo_receptor", "río"),
        ],
    )?;
    // The outfall's invert is the end of the emissary, on the ground of the bank.
    stand_on_ground(p, "DS-001")
}

/// Demo numbers, in metres like the family attributes they are, and text attributes of one object.
fn declare_demo_data(
    p: &mut Project,
    code: &str,
    metres: &[(&str, f64)],
    texts: &[(&str, &str)],
) -> Result<(), RedesError> {
    let n = demo_node_by_code(p, code)?;
    for (key, value) in metres {
        n.attrs.insert((*key).into(), Value::Num(*value));
    }
    for (key, value) in texts {
        n.attrs.insert((*key).into(), Value::Text((*value).into()));
    }
    Ok(())
}

/// Body material of a demo valve, so the valve recipes can bake it (F17-05: it is design data).
fn declare_demo_valve_material(p: &mut Project, code: &str) -> Result<(), RedesError> {
    demo_node_by_code(p, code)?
        .attrs
        .insert("material".into(), Value::Text("hierro_ductil".into()));
    Ok(())
}

/// The whole chain project (about 90 objects) on the real terrain of the crop.
pub fn cadena() -> Result<Project, RedesError> {
    let mut p = Project::new("Cadena completa · San Bartolo", "EPSG:32717");
    p.estado = EstadoProyecto::EnRevision;
    p.vertical_datum = VerticalDatum::Egm2008;
    p.terrain = Some(demo_terrain(&p)?);
    p.center_origin();
    p.fuentes = vec![
        Fuente {
            app: "Redes".into(),
            archivo: "cadena-demo.json".into(),
            formato: "plan".into(),
            importado_en: DEMO_DATE.into(),
            ..Default::default()
        },
        Fuente {
            app: "Copernicus GLO-30".into(),
            archivo: SURVEY_PATH.into(),
            formato: "topografia".into(),
            importado_en: DEMO_DATE.into(),
            ..Default::default()
        },
    ];

    intake_and_conveyance(&mut p)?;
    water_treatment_plant(&mut p)?;
    reservoir_and_distribution(&mut p)?;
    sewers_and_wastewater_plant(&mut p)?;
    declare_demo_plant_units(&mut p)?;
    Ok(p)
}

/// Intake in the eastern ravine and conveyance along its south bank down to the plant.
fn intake_and_conveyance(p: &mut Project) -> Result<(), RedesError> {
    let works = place_intake_works(p)?;
    gravity_pipe(
        p,
        water("agua_cruda", "TB-001", 200),
        below_top(works.intake, -0.8),
        below_top(works.desander, -0.6),
    )?;
    gravity_pipe(
        p,
        water("agua_cruda", "TB-002", 200),
        below_top(works.desander, -0.8),
        below_top(works.load_chamber, -0.4),
    )?;
    buried_main(
        p,
        water("conduccion", "TB-003", 250),
        below_top(works.load_chamber, -0.6),
        buried(works.air_valve),
    )?;
    buried_main(
        p,
        water("conduccion", "TB-004", 250),
        buried(works.air_valve),
        buried(works.purge_valve),
    )?;
    buried_main(
        p,
        water("conduccion", "TB-005", 250),
        buried(works.purge_valve),
        below_top(works.break_chamber, -0.4),
    )?;
    declare_demo_intake_data(p)
}

/// The structures from the intake to the break chamber, upstream to downstream.
struct IntakeWorks {
    intake: ElementId,
    desander: ElementId,
    load_chamber: ElementId,
    air_valve: ElementId,
    purge_valve: ElementId,
    break_chamber: ElementId,
}

fn place_intake_works(p: &mut Project) -> Result<IntakeWorks, RedesError> {
    let intake = place(
        p,
        Structure {
            family: "agua.bocatoma",
            ty: "barraje_fijo",
            code: "BC-001",
            at: (757_945.0, 9_786_510.0),
            // The weir crest stands its own height over the ravine bed.
            top_above_ground_m: 1.4,
            dims: &[
                ("largo_barraje", 8.0),
                ("altura_barraje", 1.4),
                ("ancho_ventana", 1.2),
            ],
            levels: &[
                ("cota_cresta", 0.0),
                ("cota_umbral", -0.8),
                ("cota_fondo", -1.8),
            ],
        },
    )?;
    place(
        p,
        Structure {
            family: "comun.reja",
            ty: "gruesos_manual",
            code: "RJ-001",
            at: (757_930.0, 9_786_503.0),
            top_above_ground_m: 0.3,
            dims: &[
                ("ancho", 1.2),
                ("altura", 1.0),
                ("inclinacion", 70.0),
                ("abertura", 40.0),
            ],
            levels: &[("cota_umbral", -0.4)],
        },
    )?;
    let desander = place(
        p,
        Structure {
            family: "comun.desarenador",
            ty: "longitudinal",
            code: "DZ-001",
            at: (757_905.0, 9_786_480.0),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 9.0),
                ("ancho", 3.0),
                ("altura_util", 1.6),
                ("tirante", 1.0),
                ("diametro_purga", 200.0),
                ("tipo_limpieza", 0.0),
            ],
            levels: &[("cota_fondo", -1.6), ("cota_agua", -0.6)],
        },
    )?;
    let load_chamber = place(
        p,
        Structure {
            family: "agua.camara",
            ty: "carga",
            code: "CA-001",
            at: (757_870.0, 9_786_455.0),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 3.0),
                ("ancho", 2.6),
                ("altura_util", 2.0),
                ("longitud_vertedero", 1.6),
            ],
            levels: &[
                ("cota_fondo", -2.0),
                ("cota_tapa", 0.0),
                ("cota_agua", -0.4),
                ("cota_cresta", -0.4),
            ],
        },
    )?;
    let air_valve = place(
        p,
        Structure {
            family: "agua.valvula",
            ty: "aire",
            code: "VL-001",
            at: (757_700.0, 9_786_420.0),
            top_above_ground_m: 0.0,
            dims: &[("diametro_nominal", 100.0)],
            levels: &[],
        },
    )?;
    declare_demo_valve_material(p, "VL-001")?;
    let purge_valve = place(
        p,
        Structure {
            family: "agua.valvula",
            ty: "purga",
            code: "VL-002",
            at: (757_520.0, 9_786_400.0),
            top_above_ground_m: 0.0,
            dims: &[("diametro_nominal", 100.0)],
            levels: &[],
        },
    )?;
    let break_chamber = place(
        p,
        Structure {
            family: "agua.camara",
            ty: "quiebre",
            code: "CA-002",
            at: (757_400.0, 9_786_395.0),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 3.0),
                ("ancho", 2.6),
                ("altura_util", 1.8),
                ("altura_caida", 1.2),
            ],
            levels: &[
                ("cota_fondo", -1.8),
                ("cota_tapa", 0.0),
                ("cota_agua", -0.4),
            ],
        },
    )?;
    Ok(IntakeWorks {
        intake,
        desander,
        load_chamber,
        air_valve,
        purge_valve,
        break_chamber,
    })
}

/// The plant's line of units runs west down the step between the two ravines.
const PLANT_AXIS_N: f64 = 9_786_365.0;

/// Water treatment plant: its units in a row, downstream to the west.
fn water_treatment_plant(p: &mut Project) -> Result<(), RedesError> {
    let units = place_plant_units(p)?;
    place_plant_annexes(p)?;
    let break_chamber = demo_node_by_code(p, "CA-002")?.id;
    buried_main(
        p,
        water("aduccion", "TB-006", 250),
        below_top(break_chamber, -0.6),
        below_top(units.flume, -0.2),
    )?;
    for (code, ty, from, to) in [
        (
            "TB-007",
            "aduccion",
            below_top(units.flume, -0.2),
            below_top(units.mixer, -0.4),
        ),
        (
            "TB-008",
            "aduccion",
            below_top(units.mixer, -0.8),
            below_top(units.flocculator, -0.6),
        ),
        (
            "TB-009",
            "aduccion",
            below_top(units.flocculator, -0.8),
            below_top(units.settler, -0.6),
        ),
        (
            "TB-010",
            "aduccion",
            below_top(units.settler, -0.8),
            below_top(units.filter, -0.6),
        ),
        (
            "TB-011",
            "conduccion",
            below_top(units.filter, -0.7),
            below_top(units.disinfection, -0.6),
        ),
        (
            "TB-012",
            "conduccion",
            below_top(units.disinfection, -0.7),
            below_top(units.contact, -0.6),
        ),
    ] {
        gravity_pipe(p, water(ty, code, 250), from, to)?;
    }
    Ok(())
}

/// The plant's units in the order the water goes through them.
struct PlantUnits {
    flume: ElementId,
    mixer: ElementId,
    flocculator: ElementId,
    settler: ElementId,
    filter: ElementId,
    disinfection: ElementId,
    contact: ElementId,
}

fn place_plant_units(p: &mut Project) -> Result<PlantUnits, RedesError> {
    let flume = place(
        p,
        Structure {
            family: "comun.aforador",
            ty: "parshall",
            code: "AF-001",
            at: (757_110.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("ancho_canal", 1.6),
                ("ancho_garganta", 0.305),
                ("longitud_garganta", 0.61),
            ],
            // The crest sits the table's wall height (E) under the top of the flume.
            levels: &[("cota_umbral", -0.92)],
        },
    )?;
    let mixer = place(
        p,
        Structure {
            family: "agua.mezcla",
            ty: "resalto_hidraulico",
            code: "MZ-001",
            at: (757_100.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 3.0),
                ("ancho", 2.4),
                ("altura_util", 1.6),
                ("altura_caida", 0.5),
                ("longitud_resalto", 2.0),
            ],
            levels: &[("cota_fondo", -1.8)],
        },
    )?;
    let flocculator = place(
        p,
        Structure {
            family: "agua.floculador",
            ty: "pantallas_horizontales",
            code: "FL-001",
            at: (757_082.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 9.0),
                ("ancho", 5.0),
                ("altura_util", 2.8),
                ("numero_camaras", 3.0),
                ("numero_pantallas", 6.0),
                ("separacion_pantallas", 0.8),
            ],
            levels: &[("cota_fondo", -2.8)],
        },
    )?;
    let settler = place(
        p,
        Structure {
            family: "agua.sedimentador",
            ty: "convencional",
            code: "SD-001",
            at: (757_062.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 11.0),
                ("ancho", 6.0),
                ("altura_util", 3.0),
                ("tirante", 2.4),
                ("diametro_purga", 200.0),
            ],
            levels: &[("cota_fondo", -3.0), ("cota_agua", -0.6)],
        },
    )?;
    let filter = place(
        p,
        Structure {
            family: "agua.filtro",
            ty: "rapido_gravedad",
            code: "FI-001",
            at: (757_040.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 8.0),
                ("ancho", 6.0),
                ("altura_total", 3.2),
                ("altura_lecho", 0.9),
                ("altura_borde_libre", 0.5),
                ("numero_celdas", 3.0),
            ],
            levels: &[("cota_fondo", -3.2)],
        },
    )?;
    let disinfection = place(
        p,
        Structure {
            family: "agua.desinfeccion",
            ty: "hipoclorito_sodio",
            code: "DI-001",
            at: (757_024.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("diametro_conexion", 200.0),
                ("capacidad_tanque", 1.2),
                ("numero_bombas", 2.0),
            ],
            levels: &[],
        },
    )?;
    let contact = place(
        p,
        Structure {
            family: "agua.tanque",
            ty: "contacto",
            code: "TQ-001",
            at: (757_010.0, PLANT_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[("diametro_interior", 4.0), ("volumen_util", 50.0)],
            levels: &[],
        },
    )?;
    Ok(PlantUnits {
        flume,
        mixer,
        flocculator,
        settler,
        filter,
        disinfection,
        contact,
    })
}

/// The dosing and laboratory sheds and the sludge drying bed beside the units.
fn place_plant_annexes(p: &mut Project) -> Result<(), RedesError> {
    for (code, ty, at, dims) in [
        (
            "CS-001",
            "dosificacion",
            (757_082.0, PLANT_AXIS_N + 14.0),
            [("largo", 5.0), ("ancho", 4.0), ("altura", 3.0)],
        ),
        (
            "CS-002",
            "laboratorio",
            (757_052.0, PLANT_AXIS_N + 16.0),
            [("largo", 6.0), ("ancho", 4.5), ("altura", 3.0)],
        ),
    ] {
        place(
            p,
            Structure {
                family: "comun.caseta",
                ty,
                code,
                at,
                top_above_ground_m: SHED_HEIGHT_M,
                dims: &dims,
                levels: &[("cota_piso", -SHED_HEIGHT_M)],
            },
        )?;
        stand_on_ground(p, code)?;
    }
    place(
        p,
        Structure {
            family: "comun.lecho_secado",
            ty: "arena_grava",
            code: "LS-001",
            at: (757_046.0, PLANT_AXIS_N - 22.0),
            top_above_ground_m: 0.0,
            dims: &[
                ("largo", 12.0),
                ("ancho", 8.0),
                ("altura_muro", 1.0),
                ("numero_celdas", 3.0),
                ("pendiente_fondo", 0.01),
                ("espesor_arena", 0.3),
                ("espesor_grava", 0.25),
            ],
            levels: &[("cota_fondo", 0.0)],
        },
    )?;
    Ok(())
}

/// Columns of the town blocks, east to west, and their rows, south to north.
const TOWN_COLUMNS_E: [f64; 4] = [756_120.0, 756_000.0, 755_880.0, 755_760.0];
const TOWN_ROWS_N: [f64; 3] = [9_786_080.0, 9_786_200.0, 9_786_320.0];
/// Each block's manhole stands this far south of its valve, off the main's line.
const MANHOLE_OFFSET_S_M: f64 = 8.0;

/// Reservoir above the town and the distribution grid along its streets.
fn reservoir_and_distribution(p: &mut Project) -> Result<(), RedesError> {
    let reservoir = place(
        p,
        Structure {
            family: "agua.tanque",
            ty: "apoyado_cilindrico",
            code: "TQ-002",
            at: (756_820.0, 9_786_340.0),
            top_above_ground_m: 4.0,
            dims: &[("diametro_interior", 10.0), ("volumen_util", 400.0)],
            levels: &[("cota_rebose", -0.4)],
        },
    )?;
    stand_on_ground(p, "TQ-002")?;
    let contact = demo_node_by_code(p, "TQ-001")?.id;
    buried_main(
        p,
        water("conduccion", "TB-013", 250),
        below_top(contact, -0.6),
        below_top(reservoir, -0.2),
    )?;

    // Six streets of blocks walked in a serpentine from the reservoir, a valve at each block.
    let mut previous = buried(reservoir);
    let mut n = 0;
    for (row, &north) in TOWN_ROWS_N.iter().enumerate() {
        let mut columns = TOWN_COLUMNS_E.to_vec();
        if row % 2 == 1 {
            columns.reverse();
        }
        for (col, &east) in columns.iter().enumerate() {
            n += 1;
            let manhole = format!("PZ-2{n:02}");
            place(
                p,
                Structure {
                    family: "saneamiento.pozo",
                    ty: "inspeccion",
                    code: &manhole,
                    at: (east, north - MANHOLE_OFFSET_S_M),
                    top_above_ground_m: 0.05,
                    dims: &[("diametro_interior", 1.2)],
                    levels: &[],
                },
            )?;
            declare_demo_manhole_wall(p, &manhole)?;
            let valve_code = format!("VL-1{n:02}");
            let valve = place(
                p,
                Structure {
                    family: "agua.valvula",
                    ty: "compuerta",
                    code: &valve_code,
                    at: (east, north),
                    top_above_ground_m: 0.0,
                    dims: &[("diametro_nominal", 150.0)],
                    levels: &[],
                },
            )?;
            declare_demo_valve_material(p, &valve_code)?;
            let ty = if col == 0 {
                "distribucion_primaria"
            } else {
                "distribucion_secundaria"
            };
            buried_main(
                p,
                water(ty, &format!("TB-1{n:02}"), 150),
                previous,
                buried(valve),
            )?;
            previous = buried(valve);
        }
    }
    declare_end_of_line(p, &format!("VL-1{n:02}"))
}

/// The last valve of the serpentine closes the line on purpose (F17-08): its free flange is
/// declared, as a plan would, so `validar` does not report it as a free port (F20-12).
fn declare_end_of_line(p: &mut Project, code: &str) -> Result<(), RedesError> {
    demo_node_by_code(p, code)?
        .attrs
        .insert(crate::validar::FREE_END.into(), Value::Bool(true));
    Ok(())
}

/// The trunk sewer runs north through the town, between the blocks and the plant's road.
const TRUNK_E: f64 = 756_200.0;
const TRUNK_FIRST_N: f64 = 9_786_150.0;
const TRUNK_SPACING_M: f64 = 110.0;
/// The wastewater plant's line of units runs west on the terrace above the river.
const WASTEWATER_AXIS_N: f64 = 9_786_975.0;

/// Town sewers down to the wastewater plant on the river terrace, and its outfall.
fn sewers_and_wastewater_plant(p: &mut Project) -> Result<(), RedesError> {
    let trunk_end = town_trunk_sewer(p)?;
    let plant = place_wastewater_units(p)?;
    for (code, ty, dn, from, to) in [
        (
            "CL-307",
            "colector_sanitario",
            250,
            below_top(trunk_end, -1.55),
            below_top(plant.screen, -0.8),
        ),
        (
            "CL-308",
            "colector_sanitario",
            250,
            below_top(plant.screen, -0.8),
            below_top(plant.grit, -0.8),
        ),
        (
            "CL-309",
            "colector_sanitario",
            250,
            below_top(plant.grit, -1.0),
            below_top(plant.reactor, -0.8),
        ),
        (
            "CL-310",
            "colector_sanitario",
            250,
            below_top(plant.reactor, -1.0),
            below_top(plant.clarifier, -0.6),
        ),
        (
            "CL-311",
            "emisario",
            300,
            below_top(plant.clarifier, -0.8),
            below_top(plant.pond, -0.6),
        ),
        (
            "CL-312",
            "emisario",
            300,
            below_top(plant.pond, -1.4),
            below_top(plant.outfall, 0.0),
        ),
    ] {
        gravity_pipe(p, sewer(ty, code, dn), from, to)?;
    }
    Ok(())
}

/// The trunk sewer's manholes and pipes, upstream first. Returns its last manhole.
fn town_trunk_sewer(p: &mut Project) -> Result<ElementId, RedesError> {
    let mut previous: Option<ElementId> = None;
    for k in 0..6 {
        let code = format!("PZ-3{:02}", k + 1);
        let manhole = place(
            p,
            Structure {
                family: "saneamiento.pozo",
                ty: "inspeccion",
                code: &code,
                at: (TRUNK_E, TRUNK_FIRST_N + k as f64 * TRUNK_SPACING_M),
                top_above_ground_m: 0.05,
                dims: &[("diametro_interior", 1.2)],
                levels: &[],
            },
        )?;
        declare_demo_manhole_wall(p, &code)?;
        if let Some(upstream) = previous {
            gravity_pipe(
                p,
                sewer("colector_sanitario", &format!("CL-3{:02}", k + 1), 200),
                below_top(upstream, -1.55),
                below_top(manhole, -1.55),
            )?;
        }
        previous = Some(manhole);
    }
    previous.ok_or_else(|| redes_err!(StateNotFound, "demo: el troncal no tiene pozos"))
}

/// The wastewater plant's units in the order the water goes through them, and the outfall.
struct WastewaterUnits {
    screen: ElementId,
    grit: ElementId,
    reactor: ElementId,
    clarifier: ElementId,
    pond: ElementId,
    outfall: ElementId,
}

fn place_wastewater_units(p: &mut Project) -> Result<WastewaterUnits, RedesError> {
    let screen = place(
        p,
        Structure {
            family: "comun.reja",
            ty: "gruesos_mecanica",
            code: "RJ-002",
            at: (756_330.0, WASTEWATER_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("ancho", 1.6),
                ("altura", 1.2),
                ("abertura", 25.0),
                ("inclinacion", 75.0),
            ],
            levels: &[("cota_umbral", -0.8)],
        },
    )?;
    let grit = place(
        p,
        Structure {
            family: "comun.desarenador",
            ty: "dos_naves",
            code: "DZ-002",
            at: (756_315.0, WASTEWATER_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 10.0),
                ("ancho", 5.0),
                ("altura_util", 1.8),
                ("tirante", 1.2),
                ("diametro_purga", 200.0),
                ("numero_naves", 2.0),
                ("numero_compuertas", 2.0),
            ],
            levels: &[("cota_fondo", -1.8), ("cota_agua", -0.6)],
        },
    )?;
    let reactor = place(
        p,
        Structure {
            family: "saneamiento.reactor",
            ty: "uasb",
            code: "RX-001",
            at: (756_290.0, WASTEWATER_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 12.0),
                ("ancho", 8.0),
                ("altura_util", 4.5),
                ("tirante", 4.0),
                ("numero_camaras", 2.0),
                ("numero_difusores", 6.0),
            ],
            levels: &[("cota_fondo", -4.6), ("cota_agua", -0.6)],
        },
    )?;
    let clarifier = place(
        p,
        Structure {
            family: "saneamiento.sedimentador",
            ty: "secundario",
            code: "SE-001",
            at: (756_262.0, WASTEWATER_AXIS_N),
            top_above_ground_m: 0.3,
            dims: &[
                ("diametro_interior", 9.0),
                ("tirante", 2.6),
                ("diametro_purga", 200.0),
            ],
            levels: &[
                ("cota_cresta", -0.4),
                ("cota_agua", -0.4),
                ("cota_fondo", -3.0),
            ],
        },
    )?;
    let pond = place(
        p,
        Structure {
            family: "saneamiento.laguna",
            ty: "maduracion",
            code: "LG-001",
            at: (756_215.0, WASTEWATER_AXIS_N + 10.0),
            top_above_ground_m: 0.3,
            dims: &[
                ("largo", 40.0),
                ("ancho", 24.0),
                ("profundidad", 1.6),
                ("talud", 2.5),
                ("ancho_corona", 3.0),
                ("numero_celdas", 2.0),
            ],
            levels: &[("cota_fondo", -1.8), ("cota_agua", -0.4)],
        },
    )?;
    // The headwall on the river bank is sewer works (council of 30/11, Q5); the river is not an
    // object of the chain.
    let outfall = place(
        p,
        Structure {
            family: "saneamiento.descarga",
            ty: "emisario_muro",
            code: "DS-001",
            at: (756_020.0, 9_787_060.0),
            top_above_ground_m: 0.0,
            dims: &[("diametro", 300.0)],
            levels: &[("cota_entrega", 0.0)],
        },
    )?;
    Ok(WastewaterUnits {
        screen,
        grit,
        reactor,
        clarifier,
        pond,
        outfall,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_demo_manhole_declares_its_wall_as_an_attribute_and_draws_no_presentation_wall() {
        let p = cadena().unwrap();
        let manhole = p.node_by_code("PZ-203").unwrap();
        assert!(crate::family_key::Family::Manhole.is(&manhole.family));
        assert_eq!(manhole.num("espesor_pared"), Some(0.15));
        assert!(!manhole.datos.contains_key("espesor_pared"));
        let notes = crate::piece_inputs::fallback_drawing_notes(&p, manhole);
        assert!(
            notes.iter().all(|n| !n.contains("espesor de pared")),
            "{notes:?}"
        );
        let rows = crate::object_sheet::node_attributes(&p, manhole);
        let wall = rows.iter().find(|r| r.key == "espesor_pared").unwrap();
        assert_eq!(wall.value.as_deref(), Some("0.15 m"));
    }

    #[test]
    fn a_demo_sewer_declares_the_inverts_of_its_ends_and_a_water_main_none() {
        let p = cadena().unwrap();
        let sewer = p.link_by_code("CL-302").unwrap();
        let (start, end) = sewer.cotas_trazado().unwrap();
        assert_eq!(sewer.cota_solera_inicio, Some(start));
        assert_eq!(sewer.cota_solera_fin, Some(end));
        let rows = crate::object_sheet::link_fields(&p, sewer);
        let invert = rows.iter().find(|r| r.key == "cota_solera_inicio").unwrap();
        assert_eq!(invert.value, Some(crate::object_sheet::elevation(start)));
        let water = p
            .links
            .iter()
            .find(|l| l.height_reference() == Some(HeightReference::Eje))
            .unwrap();
        assert_eq!(
            (water.cota_solera_inicio, water.cota_solera_fin),
            (None, None)
        );
        let axis = [P3::new(0.0, 0.0, 10.0), P3::new(1.0, 0.0, 9.0)];
        assert_eq!(
            declared_inverts(HeightReference::Solera, &axis),
            (Some(10.0), Some(9.0))
        );
        assert_eq!(declared_inverts(HeightReference::Eje, &axis), (None, None));
        assert_eq!(declared_inverts(HeightReference::Solera, &[]), (None, None));
    }

    #[test]
    fn no_value_of_the_chain_demo_is_a_datum_that_its_family_lists_as_attribute() {
        let p = cadena().unwrap();
        let listed = |family: &str, key: &str| {
            crate::families::family(family).is_some_and(|f| f.attrs.iter().any(|a| a.key == key))
        };
        let objects = p
            .nodes
            .iter()
            .map(|n| (&n.code, &n.family, &n.datos))
            .chain(p.links.iter().map(|l| (&l.code, &l.family, &l.datos)));
        for (code, family, datos) in objects {
            for key in datos.keys() {
                assert!(
                    !listed(family, key),
                    "{code}: {key} is an attribute of {family}"
                );
            }
        }
        let sewer = p.link_by_code("CL-302").unwrap();
        assert_eq!(sewer.num("espesor_pared"), Some(0.0367));
        let contact = p.node_by_code("TQ-001").unwrap();
        assert_eq!(contact.get("numero_bafles"), Some(&Value::Int(4)));
        assert_eq!(contact.num("cota_piso"), Some(contact.z_invert));
        let flume = p.node_by_code("AF-001").unwrap();
        assert_eq!(flume.num("longitud_convergente"), Some(1.343));
    }

    #[test]
    fn la_cadena_cubre_las_etapas() {
        let p = cadena().unwrap();
        let mut familias: Vec<&str> = p.nodes.iter().map(|n| n.family.as_str()).collect();
        familias.sort();
        familias.dedup();
        for esperada in [
            "agua.bocatoma",
            "comun.desarenador",
            "agua.camara",
            "agua.mezcla",
            "agua.floculador",
            "agua.sedimentador",
            "agua.filtro",
            "agua.desinfeccion",
            "agua.tanque",
            "saneamiento.pozo",
            "saneamiento.reactor",
            "saneamiento.laguna",
        ] {
            assert!(
                familias.contains(&esperada),
                "falta {esperada} en la cadena"
            );
        }
        assert!(p.count() > 45, "la cadena debe tener una red completa");
    }

    #[test]
    fn el_agua_baja_de_la_captacion_a_la_descarga() {
        let p = cadena().unwrap();
        let captacion = p
            .nodes
            .iter()
            .find(|n| n.family == "agua.bocatoma")
            .unwrap();
        let descarga = p
            .nodes
            .iter()
            .find(|n| n.family == "saneamiento.descarga")
            .unwrap();
        assert!(
            captacion.z_terrain - descarga.z_terrain > 200.0,
            "the ravine is well above the river: {} -> {}",
            captacion.z_terrain,
            descarga.z_terrain
        );
    }

    #[test]
    fn the_chain_sits_on_the_copernicus_crop_in_egm2008() {
        let p = cadena().unwrap();
        let t = p.terrain.as_ref().unwrap();
        assert_eq!(t.vertical_datum, VerticalDatum::Egm2008);
        assert_eq!(p.vertical_datum, VerticalDatum::Egm2008);
        assert_eq!(
            t.survey.as_ref().unwrap().grid.as_ref().unwrap().nodes_used,
            8400
        );
        assert_eq!((p.origin.x, p.origin.y), (756_900.0, 9_786_450.0));
    }

    /// F17-09: nothing of the network floats off the terrain or stands away from its ground.
    #[test]
    fn every_object_stands_on_the_ground_the_terrain_gives_it() {
        let p = cadena().unwrap();
        let t = p.terrain.as_ref().unwrap();
        for n in &p.nodes {
            let z = t
                .z_at(n.pos)
                .unwrap_or_else(|| panic!("{} is off the terrain", n.code));
            assert!(
                (n.z_terrain - z).abs() <= 0.005 + 1e-9,
                "{}: {} vs {z}",
                n.code,
                n.z_terrain
            );
            let top = n.z_rim - n.z_terrain;
            assert!(
                (0.0..=4.0 + 1e-9).contains(&top),
                "{}: top {top} over the ground",
                n.code
            );
        }
        for l in &p.links {
            for q in &l.path {
                assert!(t.z_at(q.p2()).is_some(), "{} leaves the terrain", l.code);
            }
        }
    }

    fn is_gravity(l: &Link) -> bool {
        l.family == "saneamiento.tuberia" || matches!(l.ty.as_str(), "agua_cruda" | "aduccion")
    }

    #[test]
    fn gravity_lines_run_downhill() {
        let p = cadena().unwrap();
        let gravity: Vec<&Link> = p
            .links
            .iter()
            .filter(|l| is_gravity(l) && l.path.len() == 3)
            .collect();
        assert!(gravity.len() >= 15, "{}", gravity.len());
        for l in gravity {
            let (a, b) = (l.path[0].z, l.path[2].z);
            assert!(a > b, "{}: {a} -> {b}", l.code);
        }
    }

    #[test]
    fn buried_mains_keep_their_cover_along_the_ground() {
        let p = cadena().unwrap();
        let t = p.terrain.as_ref().unwrap();
        let mains: Vec<&Link> = p.links.iter().filter(|l| l.path.len() > 3).collect();
        assert!(mains.len() >= 10, "{}", mains.len());
        for l in mains {
            for q in &l.path[1..l.path.len() - 1] {
                let depth = t.z_at(q.p2()).unwrap() - q.z;
                assert!(
                    (depth - MAIN_AXIS_DEPTH_M).abs() < 0.006,
                    "{}: {depth}",
                    l.code
                );
            }
        }
    }
}
