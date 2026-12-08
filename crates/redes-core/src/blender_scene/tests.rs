use super::*;
use crate::glb::Vertice;
use crate::model::Dato;
use crate::storage::MemoryStorage;
use serde_json::{Value as Json, json};

fn demo() -> Project {
    crate::demo::project().unwrap()
}

fn scene(p: &Project, req: &BlenderSceneRequest, storage: &dyn Storage) -> (Json, SceneSummary) {
    let s = blender_scene(p, req, storage).unwrap();
    (serde_json::from_str(&s.text).unwrap(), s.summary)
}

fn object<'a>(doc: &'a Json, code: &str) -> &'a Json {
    doc["objetos"]
        .as_array()
        .unwrap()
        .iter()
        .find(|o| o["nombre"] == code)
        .unwrap_or_else(|| panic!("{code} not in the scene"))
}

fn first_manhole(p: &Project) -> Node {
    p.nodes
        .iter()
        .find(|n| crate::family_key::Family::Manhole.is(&n.family))
        .unwrap()
        .clone()
}

/// A 2 m cube with its base at z = 0, as a library `.glb`.
fn cube_glb() -> Vec<u8> {
    let corners = [
        [-1.0f32, -1.0, 0.0],
        [1.0, -1.0, 0.0],
        [1.0, 1.0, 0.0],
        [-1.0, 1.0, 0.0],
    ];
    let mut verts = Vec::new();
    for [a, b, c] in [[0, 1, 2], [0, 2, 3]] {
        for i in [a, b, c] {
            verts.push(Vertice {
                pos: corners[i],
                normal: [0.0, 0.0, 1.0],
                color: [0.6, 0.6, 0.6],
            });
        }
    }
    crate::glb::glb_desde_vertices(&BTreeMap::from([("cuerpo".to_string(), verts)])).unwrap()
}

fn library_with_cube() -> Biblioteca {
    serde_json::from_value(json!({
        "schema": "redes.biblioteca/1",
        "piezas": [{
            "id": "pozo-cubo",
            "familia": "saneamiento.pozo",
            "archivo": "horneado/cubo.glb",
            "escala": 1.0,
            "triangulos": 2,
            "dimensiones_m": [2.0, 2.0, 2.0],
            "bytes": 100
        }]
    }))
    .unwrap()
}

#[test]
fn the_same_project_gives_the_same_scene_text() {
    let p = demo();
    let storage = MemoryStorage::new();
    let a = blender_scene(&p, &BlenderSceneRequest::default(), &storage).unwrap();
    let b = blender_scene(&p, &BlenderSceneRequest::default(), &storage).unwrap();
    assert_eq!(a.text, b.text);
    assert!(a.text.starts_with("{\"schema\":\"redes.escena_blender/1\""));
}

#[test]
fn every_object_goes_to_a_network_a_family_and_a_review_state() {
    let mut p = demo();
    p.nodes[0].estado = crate::model::EstadoObjeto::Aprobado;
    let (doc, summary) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let live = p.nodes.iter().filter(|n| !n.deleted).count()
        + p.links.iter().filter(|l| !l.deleted).count();
    assert_eq!(summary.objetos, live);
    assert_eq!(doc["colecciones"]["red"], json!(["agua", "saneamiento"]));
    assert_eq!(
        doc["colecciones"]["estado"],
        json!(["aprobado", "pendiente"])
    );
    let families: BTreeSet<&str> = p.nodes.iter().map(|n| n.family.as_str()).collect();
    for family in families {
        assert!(
            doc["colecciones"]["familia"]
                .as_array()
                .unwrap()
                .contains(&json!(family)),
            "{family}"
        );
    }
    let approved = object(&doc, &p.nodes[0].code);
    assert_eq!(approved["estado"], "aprobado");
    assert_eq!(approved["propiedades"]["redes_estado"], "aprobado");
    let manhole = object(&doc, &first_manhole(&p).code);
    assert_eq!(manhole["red"], "saneamiento");
}

#[test]
fn the_origin_is_kept_and_positions_are_local() {
    let p = demo();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    assert_eq!(doc["origen"], json!([p.origin.x, p.origin.y]));
    assert_eq!(
        doc["propiedades"]["redes_origen_e"],
        format!("{}", p.origin.x)
    );
    let n = first_manhole(&p);
    let at = &object(&doc, &n.code)["ubicacion"];
    assert_eq!(at[0], round_to(n.pos.x - p.origin.x, 1e4));
    assert_eq!(at[1], round_to(n.pos.y - p.origin.y, 1e4));
    assert_eq!(at[2], round_to(n.z_invert, 1e4));
    let t = p.terrain.as_ref().unwrap();
    let vertices = doc["terreno"]["vertices"].as_array().unwrap();
    assert_eq!(vertices.len(), t.points.len() * 3);
    assert_eq!(vertices[0], round_to(t.points[0].e - p.origin.x, 1e3));
    assert_eq!(
        doc["terreno"]["triangulos"].as_array().unwrap().len(),
        t.tris.len() * 3
    );
}

#[test]
fn properties_carry_each_value_with_its_source() {
    let mut p = demo();
    let n = first_manhole(&p);
    let i = p.nodes.iter().position(|m| m.id == n.id).unwrap();
    p.nodes[i].datos.insert(
        "caudal".into(),
        Dato {
            valor: 12.5,
            unidad: "l/s".into(),
            fuente: "SWMM".into(),
        },
    );
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let props = &object(&doc, &n.code)["propiedades"];
    assert_eq!(props["redes_codigo"], n.code);
    assert_eq!(props["redes_familia"], n.family);
    assert_eq!(props["redes_dato_caudal"], "12.5 l/s");
    assert_eq!(props["redes_dato_caudal_fuente"], "SWMM");
    let elevation = &props["redes_atributo_cota_solera"];
    assert_eq!(
        elevation,
        &json!(crate::object_sheet::elevation(n.z_invert))
    );
    assert!(props["redes_atributo_cota_solera_fuente"].is_string());
    let link = &p.links[0];
    let props = &object(&doc, &link.code)["propiedades"];
    assert!(
        props["redes_tramo_longitud_planta"]
            .as_str()
            .unwrap()
            .ends_with(" m")
    );
    assert_eq!(
        props["redes_tramo_longitud_planta_fuente"],
        crate::object_sheet::FROM_DECLARED_VERTICES_PLAN
    );
}

#[test]
fn an_object_without_a_baked_piece_says_it_is_the_fallback() {
    let p = demo();
    let (doc, summary) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    assert_eq!(summary.horneados, 0);
    assert_eq!(summary.respaldo, summary.objetos);
    let n = first_manhole(&p);
    let o = object(&doc, &n.code);
    assert_eq!(o["dibujo"]["tipo"], "malla");
    assert_eq!(o["propiedades"]["redes_dibujo"], FALLBACK_DRAWING);
    assert_eq!(o["propiedades"]["redes_respaldo"], NO_MODEL);
    let pipe = object(&doc, &p.links[0].code);
    assert_eq!(pipe["dibujo"]["tipo"], "malla");
    assert_eq!(pipe["dibujo"]["vertices"].as_array().unwrap().len() % 9, 0);
}

#[test]
fn a_baked_piece_is_placed_like_the_viewer_places_it() {
    let mut p = demo();
    let n = first_manhole(&p);
    let i = p.nodes.iter().position(|m| m.id == n.id).unwrap();
    p.nodes[i].modelo = Some("pozo-cubo".into());
    let library = library_with_cube();
    let folder = Path::new("proyecto");
    let storage = MemoryStorage::new().with("proyecto/horneado/cubo.glb", cube_glb());
    let req = BlenderSceneRequest {
        library: Some((&library, folder)),
        focus: None,
    };
    let (doc, summary) = scene(&p, &req, &storage);
    assert_eq!(summary.horneados, 1);
    assert_eq!(summary.foco.as_deref(), Some(n.code.as_str()));
    let o = object(&doc, &n.code);
    assert_eq!(o["dibujo"], json!({"tipo": "pieza", "pieza": "pozo-cubo"}));
    let at = model_placement(&p, &p.nodes[i], &library.piezas[0]);
    assert_eq!(o["ubicacion"][2], round_to(at.base_m, 1e4));
    assert_eq!(o["giro_deg"], round_to(at.rotation_deg, 1e6));
    assert_eq!(o["propiedades"]["redes_dibujo"], "pieza horneada pozo-cubo");
    assert!(o["propiedades"].get("redes_respaldo").is_none());
    let glb = doc["piezas"]["pozo-cubo"]["glb"].as_str().unwrap();
    assert_eq!(Path::new(glb), folder.join("horneado/cubo.glb"));
    let foco = doc["camaras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["nombre"] == "foco");
    assert_eq!(foco.unwrap()["objetivo"][0], o["ubicacion"][0]);
}

#[test]
fn a_piece_whose_file_is_missing_falls_back_and_says_so() {
    let mut p = demo();
    let n = first_manhole(&p);
    let i = p.nodes.iter().position(|m| m.id == n.id).unwrap();
    p.nodes[i].modelo = Some("pozo-cubo".into());
    let library = library_with_cube();
    let req = BlenderSceneRequest {
        library: Some((&library, Path::new("proyecto"))),
        focus: None,
    };
    let (doc, summary) = scene(&p, &req, &MemoryStorage::new());
    assert_eq!(summary.horneados, 0);
    let o = object(&doc, &n.code);
    assert_eq!(o["dibujo"]["tipo"], "malla");
    assert_eq!(
        o["propiedades"]["redes_respaldo"],
        "falta el archivo horneado/cubo.glb de la pieza pozo-cubo"
    );
    assert!(doc["piezas"].as_object().unwrap().is_empty());

    p.nodes[i].modelo = Some("otra".into());
    let (doc, _) = scene(&p, &req, &MemoryStorage::new());
    assert_eq!(
        object(&doc, &n.code)["propiedades"]["redes_respaldo"],
        "la pieza otra no está en la biblioteca del proyecto"
    );
}

#[test]
fn a_pipe_segment_that_cannot_be_laid_falls_back() {
    let mut p = demo();
    p.links[0].modelo = Some("pozo-cubo".into());
    let library = library_with_cube();
    let storage = MemoryStorage::new().with("proyecto/horneado/cubo.glb", cube_glb());
    let req = BlenderSceneRequest {
        library: Some((&library, Path::new("proyecto"))),
        focus: None,
    };
    let (doc, _) = scene(&p, &req, &storage);
    let why = object(&doc, &p.links[0].code)["propiedades"]["redes_respaldo"]
        .as_str()
        .unwrap()
        .to_string();
    assert!(
        why.starts_with("la pieza pozo-cubo no se puede tender como tubo"),
        "{why}"
    );
}

#[test]
fn the_scene_has_iso_plan_and_focus_cameras_a_sun_and_its_render() {
    let p = demo();
    let code = p.links[2].code.clone();
    let req = BlenderSceneRequest {
        library: None,
        focus: Some(&code),
    };
    let (doc, summary) = scene(&p, &req, &MemoryStorage::new());
    assert_eq!(summary.foco.as_deref(), Some(code.as_str()));
    let names: Vec<&str> = doc["camaras"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["nombre"].as_str().unwrap())
        .collect();
    assert_eq!(names, ["iso", "planta", "foco"]);
    let plan = &doc["camaras"][1];
    assert_eq!(plan["ortografica"], true);
    assert_eq!(plan["posicion"][0], plan["objetivo"][0]);
    assert!(plan["posicion"][2].as_f64() > plan["objetivo"][2].as_f64());
    assert_eq!(doc["luz"]["tipo"], "sol");
    assert_eq!(doc["render"]["camara"], "iso");
    assert_eq!(doc["render"]["resolucion"], json!(RENDER_SIZE));
}

#[test]
fn a_focus_that_names_no_object_is_refused() {
    let p = demo();
    let req = BlenderSceneRequest {
        library: None,
        focus: Some("NO-EXISTE"),
    };
    let err = blender_scene(&p, &req, &MemoryStorage::new())
        .err()
        .unwrap();
    assert_eq!(err.code(), crate::error::ErrorCode::ArgInvalid, "{err}");
}

#[test]
fn a_material_is_the_declared_one_or_none() {
    let p = demo();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    for o in doc["objetos"].as_array().unwrap() {
        let code = o["nombre"].as_str().unwrap();
        let declared = p
            .nodes
            .iter()
            .find(|n| n.code == code)
            .map(|n| n.get("material"))
            .or_else(|| {
                p.links
                    .iter()
                    .find(|l| l.code == code)
                    .map(|l| l.get("material"))
            })
            .unwrap()
            .and_then(|v| v.as_str())
            .unwrap_or(NO_MATERIAL);
        assert_eq!(o["material"], declared, "{code}");
        assert!(
            doc["materiales"]
                .as_array()
                .unwrap()
                .contains(&o["material"])
        );
    }
}
