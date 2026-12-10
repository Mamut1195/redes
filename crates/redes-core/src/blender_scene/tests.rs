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
        "schema": "redes.biblioteca.proyecto/1",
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
    assert_eq!(at[2], round_to(n.z_invert - height_origin(&doc), 1e4));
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
    assert_eq!(
        o["ubicacion"][2],
        round_to(at.base_m - height_origin(&doc), 1e4)
    );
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
    assert_eq!(names[..3], ["iso", "planta", "foco"]);
    assert!(
        names[3..]
            .iter()
            .all(|n| n.starts_with(WORKS_CAMERA_PREFIX))
    );
    let plan = &doc["camaras"][1];
    assert_eq!(plan["ortografica"], true);
    assert_eq!(plan["posicion"][0], plan["objetivo"][0]);
    assert!(plan["posicion"][2].as_f64() > plan["objetivo"][2].as_f64());
    assert_eq!(doc["luz"]["tipo"], "sol");
    assert_eq!(doc["render"]["camara"], "iso");
    assert_eq!(doc["render"]["resolucion"], json!(RENDER_SIZE));
}

fn camera<'a>(doc: &'a Json, name: &str) -> &'a Json {
    doc["camaras"]
        .as_array()
        .unwrap()
        .iter()
        .find(|c| c["nombre"] == name)
        .unwrap_or_else(|| panic!("no camera {name}"))
}

fn xyz(v: &Json) -> [f64; 3] {
    [0, 1, 2].map(|k| v[k].as_f64().unwrap())
}

/// Where a point falls in the picture of a perspective camera, as a share of the half width and
/// the half height: inside the render when both are within ±1.
fn in_picture(cam: &Json, q: [f64; 3]) -> [f64; 2] {
    let pos = xyz(&cam["posicion"]);
    let forward = unit([0, 1, 2].map(|k| xyz(&cam["objetivo"])[k] - pos[k]));
    let right = unit(cross(forward, [0.0, 0.0, 1.0]));
    let up = cross(right, forward);
    let rel = [0, 1, 2].map(|k| q[k] - pos[k]);
    let depth = dot(rel, forward);
    let [tan_x, tan_y] = half_view_tangents(cam["lente_mm"].as_f64().unwrap());
    [
        dot(rel, right) / depth / tan_x,
        dot(rel, up) / depth / tan_y,
    ]
}

/// The demo with its terrain stretched ten times around the network: a survey much larger than
/// what is reviewed.
fn demo_on_a_wide_survey() -> Project {
    let mut p = demo();
    let [ce, cn] = {
        let live: Vec<&Node> = p.nodes.iter().filter(|n| !n.deleted).collect();
        let k = live.len() as f64;
        [
            live.iter().map(|n| n.pos.x).sum::<f64>() / k,
            live.iter().map(|n| n.pos.y).sum::<f64>() / k,
        ]
    };
    for q in &mut p.terrain.as_mut().unwrap().points {
        q.e = ce + (q.e - ce) * 10.0;
        q.n = cn + (q.n - cn) * 10.0;
    }
    p
}

#[test]
fn the_iso_camera_frames_the_network_not_the_terrain() {
    let p = demo_on_a_wide_survey();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let iso = camera(&doc, "iso");
    let z0 = height_origin(&doc);
    let mut widest: f64 = 0.0;
    for n in p.nodes.iter().filter(|n| !n.deleted) {
        let q = [n.pos.x - p.origin.x, n.pos.y - p.origin.y, n.z_invert - z0];
        let [x, y] = in_picture(iso, q);
        assert!(x.abs() <= 1.0 && y.abs() <= 1.0, "{} out: {x} {y}", n.code);
        widest = widest.max(x.abs()).max(y.abs());
    }
    assert!(widest > 0.6, "the network fills the picture: {widest}");
    let t = p.terrain.as_ref().unwrap();
    let outside = t.points.iter().any(|s| {
        let [x, y] = in_picture(iso, [s.e - p.origin.x, s.n - p.origin.y, s.z - z0]);
        x.abs() > 1.0 || y.abs() > 1.0
    });
    assert!(outside, "the iso camera frames the survey, not the network");
}

#[test]
fn the_terrain_is_cut_around_the_network() {
    let p = demo_on_a_wide_survey();
    let (doc, summary) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let t = p.terrain.as_ref().unwrap();
    assert!(summary.triangulos_terreno > 0);
    assert!(summary.triangulos_terreno < t.tris.len());
    let terrain = &doc["terreno"];
    assert_eq!(
        terrain["propiedades"]["redes_triangulos_superficie"],
        t.tris.len().to_string()
    );
    let vertices: Vec<f64> = terrain["vertices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_f64().unwrap())
        .collect();
    let tris: Vec<usize> = terrain["triangulos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_u64().unwrap() as usize)
        .collect();
    assert_eq!(tris.len(), summary.triangulos_terreno * 3);
    let whole =
        blender_scene_whole_terrain(&p, &BlenderSceneRequest::default(), &MemoryStorage::new())
            .unwrap();
    assert_eq!(
        whole.summary.triangulos_terreno,
        t.tris.len(),
        "the IFC keeps the survey"
    );
    assert!(tris.iter().all(|&i| i * 3 + 2 < vertices.len()));
    let live: Vec<&Node> = p.nodes.iter().filter(|n| !n.deleted).collect();
    let (lo, hi) = [0usize, 1]
        .iter()
        .fold(([0.0; 2], [0.0; 2]), |(mut lo, mut hi), &k| {
            let along = |n: &&Node| {
                if k == 0 {
                    n.pos.x - p.origin.x
                } else {
                    n.pos.y - p.origin.y
                }
            };
            lo[k] = live.iter().map(along).fold(f64::INFINITY, f64::min);
            hi[k] = live.iter().map(along).fold(f64::NEG_INFINITY, f64::max);
            (lo, hi)
        });
    let reach = (hi[0] - lo[0]).max(hi[1] - lo[1]) * 2.0 + 200.0;
    for tri in tris.chunks(3) {
        let near = tri.iter().any(|&i| {
            let q = [vertices[i * 3], vertices[i * 3 + 1]];
            (0..2).all(|k| q[k] > lo[k] - reach && q[k] < hi[k] + reach)
        });
        assert!(near, "a kept triangle far from the network");
    }
}

#[test]
fn every_link_has_a_review_line_a_few_pixels_wide_in_every_camera() {
    let p = demo();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let review = &doc["revision"];
    let lines = review["ejes"].as_array().unwrap();
    let live: Vec<&Link> = p.links.iter().filter(|l| !l.deleted).collect();
    assert_eq!(lines.len(), live.len());
    for (line, l) in lines.iter().zip(&live) {
        assert_eq!(line["codigo"], l.code);
        assert_eq!(line["red"], object(&doc, &l.code)["red"]);
        assert!(
            review["colores"]
                .get(line["red"].as_str().unwrap())
                .is_some()
        );
        let first = &line["puntos"][0];
        assert_eq!(first, &object(&doc, &l.code)["ubicacion"]);
        assert!(line["puntos"].as_array().unwrap().len() >= 2);
    }
    let iso = camera(&doc, "iso");
    let distance = {
        let [a, b] = [xyz(&iso["posicion"]), xyz(&iso["objetivo"])];
        dot(
            [0, 1, 2].map(|k| a[k] - b[k]),
            [0, 1, 2].map(|k| a[k] - b[k]),
        )
        .sqrt()
    };
    let pixel = 2.0 * distance * half_view_tangents(ISO_LENS_MM)[0] / RENDER_SIZE[0] as f64;
    let radius = iso["radio_eje_m"].as_f64().unwrap();
    assert!(
        (radius - pixel * REVIEW_LINE_PIXELS / 2.0).abs() < 1e-3,
        "{radius} {pixel}"
    );
    let plan = camera(&doc, "planta");
    let plan_pixel = plan["escala_orto"].as_f64().unwrap() / RENDER_SIZE[0] as f64;
    assert!((plan["radio_eje_m"].as_f64().unwrap() - plan_pixel * 2.0).abs() < 1e-3);
    let foco = camera(&doc, "foco");
    assert!(foco["radio_eje_m"].as_f64().unwrap() < radius / 10.0);
}

#[test]
fn every_works_gets_its_camera_and_every_camera_its_frame() {
    let p = demo();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let works: Vec<String> = p
        .nodes
        .iter()
        .filter(|n| !n.deleted && PlanSymbol::of(&n.family) == PlanSymbol::PlantUnit)
        .map(|n| format!("{WORKS_CAMERA_PREFIX}{}", n.code))
        .collect();
    assert!(!works.is_empty(), "the demo has works");
    let cams = doc["camaras"].as_array().unwrap();
    let names: Vec<String> = cams[3..]
        .iter()
        .map(|c| c["nombre"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(names, works);
    for (i, c) in cams.iter().enumerate() {
        assert_eq!(c["fotograma"], i + 1);
        assert_eq!(c["sensor_mm"], SENSOR_WIDTH_MM);
    }
    assert_eq!(doc["render"]["fotogramas"], cams.len());
    let first = &cams[3];
    let code = first["nombre"]
        .as_str()
        .unwrap()
        .trim_start_matches(WORKS_CAMERA_PREFIX);
    let at = &object(&doc, code)["ubicacion"];
    assert_eq!(first["objetivo"][0], round_to(at[0].as_f64().unwrap(), 1e3));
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

fn height_origin(doc: &Json) -> f64 {
    doc["coordenadas_locales"]["origen"][2].as_f64().unwrap()
}

/// F19-01c (D95): the scene's heights start at the whole metre under the network, said in the
/// scene, its properties and its notice; the data keep the true heights.
#[test]
fn the_scene_takes_away_a_declared_height_origin() {
    let p = demo();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let z0 = height_origin(&doc);
    assert!(z0 > 1000.0, "the demo is in the mountains: {z0}");
    assert_eq!(z0, z0.floor());
    let lowest = doc["objetos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["ubicacion"][2].as_f64().unwrap())
        .fold(f64::INFINITY, f64::min);
    assert!(
        (0.0..10.0).contains(&lowest),
        "the lowest object at {lowest}"
    );
    let local = &doc["coordenadas_locales"];
    assert_eq!(local["origen"], json!([p.origin.x, p.origin.y, z0]));
    assert!(
        local["aviso"]
            .as_str()
            .unwrap()
            .contains(&format!("cota − {z0} m"))
    );
    assert!(local["rotulo"].as_str().unwrap().len() <= 63);
    assert_eq!(doc["propiedades"]["redes_origen_z"], format!("{z0}"));
    assert_eq!(doc["propiedades"]["redes_coordenadas"], local["aviso"]);
    let n = first_manhole(&p);
    assert_eq!(
        object(&doc, &n.code)["propiedades"]["redes_atributo_cota_solera"],
        json!(crate::object_sheet::elevation(n.z_invert)),
        "the data keep the true height"
    );
    let zs = doc["terreno"]["vertices"].as_array().unwrap();
    let t = p.terrain.as_ref().unwrap();
    assert_eq!(zs[2], round_to(round_to(t.points[0].z, 1e3) - z0, 1e4));
}

/// F19-01c: the `.blend` opens on the network: the view looks at the centre of its box from the
/// iso direction, with a 50 mm lens, clipped from 0.1 m to past one and a half diagonals.
#[test]
fn the_view_opens_on_the_network_and_clips_to_its_size() {
    let p = demo();
    let (doc, _) = scene(&p, &BlenderSceneRequest::default(), &MemoryStorage::new());
    let view = &doc["vista"];
    assert_eq!(view["objetivo"], camera(&doc, "iso")["objetivo"]);
    assert_eq!(view["lente_mm"], 50.0);
    assert_eq!(view["recorte_inicio"], 0.1);
    let target = xyz(&view["objetivo"]);
    let back = [0, 1, 2].map(|k| xyz(&view["posicion"])[k] - target[k]);
    let distance = dot(back, back).sqrt();
    assert!((dot(unit(back), unit(ISO_DIRECTION)) - 1.0).abs() < 1e-6);
    let at = |o: &Json| xyz(&o["ubicacion"]);
    let objects: Vec<[f64; 3]> = doc["objetos"].as_array().unwrap().iter().map(at).collect();
    let span = |k: usize| {
        let v = objects.iter().map(|q| q[k]);
        v.clone().fold(f64::NEG_INFINITY, f64::max) - v.fold(f64::INFINITY, f64::min)
    };
    let diagonal = (span(0).powi(2) + span(1).powi(2) + span(2).powi(2)).sqrt();
    let clip_end = view["recorte_fin"].as_f64().unwrap();
    assert!(
        clip_end >= distance + 1.5 * diagonal,
        "{clip_end} vs {distance} + 1.5 × {diagonal}"
    );
    assert!(distance > 0.5 * diagonal, "{distance} holds {diagonal}");
    assert!(target[2].abs() < 500.0, "near Z = 0: {}", target[2]);
}

/// D95 does not reach the IFC: its scene keeps absolute heights and carries no local origin.
#[test]
fn the_ifc_scene_keeps_absolute_heights() {
    let p = demo();
    let s = blender_scene_whole_terrain(&p, &BlenderSceneRequest::default(), &MemoryStorage::new())
        .unwrap();
    assert!(s.local.is_none());
    let doc: Json = serde_json::from_str(&s.text).unwrap();
    assert!(doc.get("coordenadas_locales").is_none() && doc.get("vista").is_none());
    assert!(doc["propiedades"].get("redes_origen_z").is_none());
    let n = first_manhole(&p);
    assert_eq!(
        object(&doc, &n.code)["ubicacion"][2],
        round_to(n.z_invert, 1e4)
    );
}
