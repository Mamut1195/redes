//! The level of detail is presentation only (F21-12): quantities, the breakdown and the exports
//! are the same whatever level the 3D view draws, and the meshes it reduces stay untouched.

use std::sync::Arc;

use redes_core::biblioteca::{Biblioteca, Entrada};
use redes_core::breakdown::{Component, project_bill};
use redes_core::cantidades;
use redes_core::gltf::{self, Vertice};
use redes_core::model::Project;
use redes_core::scene_lod::{Focus, SceneDetail};
use redes_core::scene3d::{self, LodMemory, PlacedModel, PlanOptions, Scene};
use redes_core::view::{Camera, Layers};

/// The F21-11 ladder: triangle budget and tolerance per level.
const LADDER: [(usize, f64); 7] = [
    (100_000, 4.0),
    (200_000, 3.0),
    (400_000, 2.5),
    (600_000, 2.0),
    (1_000_000, 1.5),
    (1_500_000, 1.25),
    (2_000_000, 1.0),
];

/// A heavy piece (a ring of quads) with its breakdown, assigned to the first node.
fn with_a_baked_piece(mut p: Project) -> (Project, Biblioteca, Arc<Vec<Vertice>>) {
    let mut mesh = Vec::new();
    let vertex = |a: f32, z: f32| Vertice {
        pos: [a.cos() * 2.0, a.sin() * 2.0, z],
        normal: [0.0, 0.0, 1.0],
        color: [0.6, 0.6, 0.6],
    };
    for k in 0..400 {
        let (a0, a1) = (k as f32 * 0.0157, (k + 1) as f32 * 0.0157);
        for (lo, hi) in [(0.0, 1.0), (1.0, 2.0), (2.0, 3.0)] {
            mesh.extend([
                vertex(a0, lo),
                vertex(a1, lo),
                vertex(a1, hi),
                vertex(a0, lo),
                vertex(a1, hi),
                vertex(a0, hi),
            ]);
        }
    }
    let node = &mut p.nodes[0];
    node.modelo = Some("camara".into());
    let piece = Entrada {
        id: "camara".into(),
        familia: node.family.clone(),
        subtipo: Some(node.ty.clone()),
        dn_mm: None,
        archivo: "biblioteca/camara.glb".into(),
        escala: 1.0,
        triangulos: mesh.len() / 3,
        dimensiones_m: [4.0, 4.0, 3.0],
        bytes: 0,
        volumen_m3: Some(1.5),
        area_m2: Some(30.0),
        cerrada: Some(true),
        anclas: Default::default(),
        extras: Default::default(),
        despiece: vec![Component {
            name: "cuerpo".into(),
            description: "anillo de hormigón".into(),
            quantity: Some(1.5),
            unit: "m3".into(),
            material: Some("hormigon".into()),
            dn_mm: None,
            class: None,
            source: Some("receta".into()),
            reason: None,
            density: None,
        }],
        sin_despiece: None,
        licencia: None,
        autor: None,
    };
    let bib = Biblioteca {
        schema: "redes.biblioteca/1".into(),
        piezas: vec![piece],
    };
    (p, bib, Arc::new(mesh))
}

/// Everything the app reads from the project to count and to export.
fn outputs(p: &Project, bib: &Biblioteca) -> Vec<String> {
    let dir = std::env::temp_dir().join(format!("redes-detalle-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (dxf, geojson) = (dir.join("red.dxf"), dir.join("red.geojson"));
    redes_core::export::export_dxf(p, &dxf).unwrap();
    redes_core::export::export_geojson(p, &geojson).unwrap();
    let glb = gltf::exportar_glb(p, Default::default()).unwrap();
    let out = vec![
        format!("{:?}", cantidades::por_familia(p)),
        format!("{:?}", cantidades::longitudes(p)),
        format!("{:?}", cantidades::de_modelos(p)),
        format!("{:?}", cantidades::pesos(p)),
        format!("{:?}", project_bill(p, Some(bib))),
        std::fs::read_to_string(&dxf).unwrap(),
        std::fs::read_to_string(&geojson).unwrap(),
        format!("{:?}", blake3::hash(&glb)),
    ];
    let _ = std::fs::remove_dir_all(&dir);
    out
}

/// Draws the project at every level of the ladder, from far and near, with the pivot on the piece:
/// what is counted and exported before and after is the same, byte for byte.
#[test]
fn quantities_breakdown_and_exports_do_not_change_with_the_level() {
    let (p, bib, mesh) = with_a_baked_piece(redes_core::demo_cadena::cadena().unwrap());
    let before = outputs(&p, &bib);
    let mesh_before = mesh.as_ref().clone();
    let node = &p.nodes[0];
    let local = [
        node.pos.x - p.origin.x,
        node.pos.y - p.origin.y,
        node.z_invert,
    ];
    let model = PlacedModel {
        position: local.map(|v| v as f32),
        mesh: Arc::clone(&mesh),
        reduced: None,
        rotation_deg: 30.0,
        replaces: Some(node.id),
    };
    let scene = Scene::build(
        &p,
        Layers::default(),
        &[model],
        &mut Default::default(),
        scene3d::GPU_BUDGET,
    );
    let mut levels_seen = [false; 3];
    for (budget, tolerance) in LADDER {
        for distance in [8.0, 80.0, 800.0, 8_000.0] {
            let cam = Camera {
                target: local,
                distance,
                viewport: [1280.0, 800.0],
                ..Camera::default()
            };
            let options = PlanOptions {
                detail: SceneDetail::of_level(budget, tolerance),
                focus: Some(Focus {
                    point: local,
                    eye_distance: distance,
                }),
            };
            let plan = scene3d::plan_with(
                &scene,
                &cam.matriz(1.6, 1.0),
                scene3d::px_per_metre(&cam),
                &options,
                &mut LodMemory::default(),
            );
            for (lod, n) in plan.objects_per_lod.iter().enumerate() {
                levels_seen[lod] |= *n > 0;
            }
        }
    }
    assert_eq!(levels_seen, [true; 3], "every level was drawn");
    assert_eq!(*mesh, mesh_before, "the baked mesh is not touched");
    assert_eq!(outputs(&p, &bib), before);
}
