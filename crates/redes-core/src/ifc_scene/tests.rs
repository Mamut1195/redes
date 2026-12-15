use super::*;
use crate::error::ErrorCode;
use crate::storage::MemoryStorage;

fn demo() -> Project {
    crate::demo::project().unwrap()
}

fn doc(p: &Project) -> (Json, IfcSummary) {
    let s = ifc_scene(p, &BlenderSceneRequest::default(), &MemoryStorage::new()).unwrap();
    (serde_json::from_str(&s.text).unwrap(), s.summary)
}

#[test]
fn the_same_project_gives_the_same_ifc_text() {
    let p = demo();
    let storage = MemoryStorage::new();
    let a = ifc_scene(&p, &BlenderSceneRequest::default(), &storage).unwrap();
    let b = ifc_scene(&p, &BlenderSceneRequest::default(), &storage).unwrap();
    assert_eq!(a.text, b.text);
    assert!(a.text.contains("\"schema\":\"redes.escena_ifc/1\""));
}

#[test]
fn the_objects_and_their_placement_are_the_blender_scene_ones() {
    let p = demo();
    let storage = MemoryStorage::new();
    let (d, _) = doc(&p);
    let scene = blender_scene_whole_terrain(&p, &BlenderSceneRequest::default(), &storage).unwrap();
    let scene: Json = serde_json::from_str(&scene.text).unwrap();
    assert_eq!(d["escena"], scene);
    assert_eq!(d["ifc"]["version"], "IFC4X3_ADD2");
}

#[test]
fn every_object_has_its_class_in_the_order_of_the_scene() {
    let p = demo();
    let (d, summary) = doc(&p);
    let objects = d["escena"]["objetos"].as_array().unwrap();
    let classes = d["ifc"]["clases"].as_array().unwrap();
    assert_eq!(classes.len(), objects.len());
    assert_eq!(objects.len(), p.nodes.len() + p.links.len());
    for (o, c) in objects.iter().zip(classes) {
        let family = o["familia"].as_str().unwrap();
        let subtype = o["propiedades"]["redes_subtipo"].as_str().unwrap();
        assert_eq!(
            c,
            &serde_json::to_value(ifc_class(family, subtype)).unwrap()
        );
    }
    let chambers = p
        .nodes
        .iter()
        .filter(|n| ifc_class(&n.family, &n.ty).entidad == "IfcDistributionChamberElement")
        .count();
    assert!(p.nodes.iter().any(|n| Family::Manhole.is(&n.family)));
    assert_eq!(summary.entidades["IfcDistributionChamberElement"], chambers);
    assert_eq!(
        summary.entidades.values().sum::<usize>(),
        objects.len(),
        "{summary:?}"
    );
}

#[test]
fn a_manhole_is_a_chamber_and_a_pipe_a_segment_with_its_subtype() {
    let manhole = ifc_class(Family::Manhole.key(), "inspeccion");
    assert_eq!(manhole.entidad, "IfcDistributionChamberElement");
    assert_eq!(manhole.tipo_predefinido, "MANHOLE");
    assert_eq!(manhole.tipo_objeto, None);
    assert_eq!(manhole.respaldo, None);
    let pipe = ifc_class(Family::SewerPipe.key(), "colector_sanitario");
    assert_eq!(pipe.entidad, "IfcPipeSegment");
    assert_eq!(pipe.tipo_predefinido, "USERDEFINED");
    assert_eq!(pipe.tipo_objeto.as_deref(), Some("colector_sanitario"));
    let bare = ifc_class(Family::WaterPipe.key(), "");
    assert_eq!(bare.tipo_objeto.as_deref(), Some(Family::WaterPipe.key()));
}

#[test]
fn subtypes_pick_the_predefined_type_ifc_names() {
    let cases = [
        (Family::Fitting, "codo", "IfcPipeFitting", "BEND"),
        (Family::Fitting, "tee", "IfcPipeFitting", "JUNCTION"),
        (Family::Fitting, "reduccion", "IfcPipeFitting", "TRANSITION"),
        (Family::Fitting, "collarin", "IfcPipeFitting", "USERDEFINED"),
        (Family::Valve, "retencion", "IfcValve", "CHECK"),
        (Family::Valve, "aire", "IfcValve", "AIRRELEASE"),
        (Family::Valve, "mariposa", "IfcValve", "USERDEFINED"),
        (Family::Cock, "corporacion", "IfcValve", "STOPCOCK"),
        (
            Family::MeterBox,
            "medidor",
            "IfcDistributionChamberElement",
            "METERCHAMBER",
        ),
        (
            Family::ConductionChamber,
            "valvulas",
            "IfcDistributionChamberElement",
            "VALVECHAMBER",
        ),
        (
            Family::GreaseTrap,
            "separador_aceites",
            "IfcInterceptor",
            "OIL",
        ),
        (
            Family::GreaseTrap,
            "prefabricada_hdpe",
            "IfcInterceptor",
            "GREASE",
        ),
        (Family::WaterTank, "elevado", "IfcTank", "STORAGE"),
        (Family::Meter, "woltman", "IfcFlowMeter", "WATERMETER"),
        (
            Family::Hydrant,
            "columna",
            "IfcFireSuppressionTerminal",
            "FIREHYDRANT",
        ),
        (
            Family::StormInlet,
            "calzada",
            "IfcWasteTerminal",
            "GULLYSUMP",
        ),
        (Family::Filter, "lento_arena", "IfcFilter", "WATERFILTER"),
    ];
    for (family, subtype, entity, predefined) in cases {
        let c = ifc_class(family.key(), subtype);
        assert_eq!(
            (c.entidad, c.tipo_predefinido),
            (entity, predefined),
            "{family:?} {subtype}"
        );
        assert_eq!(c.tipo_objeto.is_some(), predefined == "USERDEFINED");
    }
}

#[test]
fn a_family_without_an_ifc_class_is_a_proxy_that_says_why() {
    let c = ifc_class(Family::Outfall.key(), "emisario_muro");
    assert_eq!(c.entidad, PROXY_ENTITY);
    assert_eq!(c.tipo_predefinido, "USERDEFINED");
    assert_eq!(c.tipo_objeto.as_deref(), Some("emisario_muro"));
    assert!(c.respaldo.unwrap().contains("saneamiento.descarga"));
    let unknown = ifc_class("otra.cosa", "");
    assert_eq!(unknown.entidad, PROXY_ENTITY);
    assert!(unknown.respaldo.unwrap().contains("registro"));
}

#[test]
fn every_family_of_the_registry_has_a_class() {
    let mut proxies = 0;
    for f in Family::all() {
        let c = ifc_class(f.key(), "");
        assert!(c.entidad.starts_with("Ifc"), "{f:?}");
        proxies += usize::from(c.respaldo.is_some());
    }
    // 22 up to F20-07b; the trickling filter (D87 e) has no IFC 4.3 class either.
    assert_eq!(proxies, 23, "the proxies of D77");
}

#[test]
fn the_georeference_is_the_project_crs_with_the_origin_as_map_conversion() {
    let p = demo();
    let (d, summary) = doc(&p);
    let g = &d["ifc"]["georreferencia"];
    assert_eq!(g["nombre"], "EPSG:32717");
    assert_eq!(g["epsg"], 32717);
    assert_eq!(g["datum_geodesico"], "WGS 84");
    assert_eq!(g["este"].as_f64().unwrap(), p.origin.x);
    assert_eq!(g["norte"].as_f64().unwrap(), p.origin.y);
    assert_eq!(g["este_texto"], format!("{}", p.origin.x));
    assert_eq!(summary.crs, "EPSG:32717");
    assert_eq!(d["ifc"]["proyecto"]["id"], p.id.as_str());
}

#[test]
fn the_vertical_datum_goes_only_when_declared() {
    let mut p = demo();
    p.vertical_datum = VerticalDatum::Undeclared;
    let (d, _) = doc(&p);
    assert!(d["ifc"]["georreferencia"].get("datum_vertical").is_none());
    p.vertical_datum = VerticalDatum::Egm2008;
    let (d, _) = doc(&p);
    assert_eq!(
        d["ifc"]["georreferencia"]["datum_vertical"],
        VerticalDatum::Egm2008.label()
    );
}

#[test]
fn a_crs_without_epsg_is_named_and_declared_in_full() {
    let mut p = demo();
    p.crs = "+proj=tmerc +lat_0=0 +lon_0=-78.5 +k=1.0004584 +x_0=500000 +y_0=10000000 +datum=WGS84 +units=m".into();
    let (d, _) = doc(&p);
    let g = &d["ifc"]["georreferencia"];
    assert_eq!(g["epsg"], Json::Null);
    assert_eq!(g["descripcion"], p.crs.as_str());
}

#[test]
fn an_unreadable_crs_is_not_assumed() {
    let mut p = demo();
    p.crs = "no es un crs".into();
    let e = ifc_scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new())
        .err()
        .unwrap();
    assert_eq!(e.code(), ErrorCode::Crs);
}

#[test]
fn each_network_with_objects_is_a_distribution_system() {
    let p = demo();
    let (d, summary) = doc(&p);
    let s = &d["ifc"]["sistemas"];
    assert_eq!(s["agua"]["tipo_predefinido"], "WATERSUPPLY");
    assert_eq!(s["saneamiento"]["tipo_predefinido"], "SEWAGE");
    assert_eq!(summary.sistemas, ["agua", "saneamiento"]);
}

#[test]
fn a_network_without_objects_has_no_system() {
    let mut p = demo();
    for l in p.links.iter_mut() {
        l.deleted = !Family::SewerPipe.is(&l.family);
    }
    for n in p.nodes.iter_mut() {
        n.deleted = !Family::Manhole.is(&n.family);
    }
    let (d, summary) = doc(&p);
    assert!(d["ifc"]["sistemas"].get("agua").is_none(), "{summary:?}");
    assert_eq!(summary.sistemas, ["saneamiento"]);
}

fn declare_stage(attrs: &mut BTreeMap<String, Value>, stage: Value) {
    attrs.insert(STAGE_KEY.into(), stage);
}

#[test]
fn objects_are_grouped_by_their_declared_stage() {
    let mut p = demo();
    let first = Value::Text("Etapa 1 colectores".into());
    declare_stage(&mut p.nodes[0].attrs, first.clone());
    declare_stage(&mut p.nodes[1].attrs, first);
    declare_stage(&mut p.links[0].attrs, Value::Text(" Etapa 2 ".into()));
    let (d, summary) = doc(&p);
    let objects = d["escena"]["objetos"].as_array().unwrap();
    let stages = d["ifc"]["etapas"].as_array().unwrap();
    assert_eq!(stages.len(), 2, "{stages:?}");
    assert_eq!(stages[0]["nombre"], "Etapa 1 colectores");
    assert_eq!(stages[0]["entidad"], "IfcGroup");
    assert_eq!(stages[1]["nombre"], "Etapa 2");
    let member = |s: &Json, k: usize| &objects[s["miembros"][k].as_u64().unwrap() as usize];
    let names = |s: &Json| -> Vec<String> {
        (0..s["miembros"].as_array().unwrap().len())
            .map(|k| member(s, k)["nombre"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        names(&stages[0]),
        [p.nodes[0].code.clone(), p.nodes[1].code.clone()]
    );
    assert_eq!(names(&stages[1]), [p.links[0].code.clone()]);
    assert_eq!(member(&stages[1], 0)["propiedades"]["redes_clase"], "tramo");
    assert_eq!(summary.etapas["Etapa 1 colectores"], 2);
    assert_eq!(summary.etapas["Etapa 2"], 1);
    assert_eq!(summary.sin_etapa, objects.len() - 3);
}

#[test]
fn without_a_declared_stage_there_is_no_group() {
    let p = demo();
    let (d, summary) = doc(&p);
    assert_eq!(d["ifc"]["etapas"], serde_json::json!([]));
    assert!(summary.etapas.is_empty());
    assert_eq!(summary.sin_etapa, p.nodes.len() + p.links.len());
}

#[test]
fn a_stage_is_never_invented() {
    let mut p = demo();
    declare_stage(&mut p.nodes[0].attrs, Value::Text("   ".into()));
    declare_stage(&mut p.nodes[1].attrs, Value::Bool(true));
    declare_stage(&mut p.nodes[2].attrs, Value::Int(3));
    p.links[0].deleted = true;
    declare_stage(&mut p.links[0].attrs, Value::Text("Etapa borrada".into()));
    let (_, summary) = doc(&p);
    assert_eq!(
        summary.etapas.keys().collect::<Vec<_>>(),
        ["3"],
        "{summary:?}"
    );
    assert_eq!(summary.sin_etapa, p.nodes.len() + p.links.len() - 2);
}

#[test]
fn a_whole_decimal_stage_counts_like_an_integer() {
    let mut p = demo();
    declare_stage(&mut p.nodes[0].attrs, Value::Num(3.0));
    declare_stage(&mut p.nodes[1].attrs, Value::Int(3));
    declare_stage(&mut p.nodes[2].attrs, Value::Num(3.5));
    declare_stage(&mut p.links[0].attrs, Value::Num(1e20));
    let (_, summary) = doc(&p);
    assert_eq!(
        summary.etapas.keys().collect::<Vec<_>>(),
        ["3"],
        "{summary:?}"
    );
    assert_eq!(summary.etapas["3"], 2);
    assert_eq!(summary.sin_etapa, p.nodes.len() + p.links.len() - 2);
}
