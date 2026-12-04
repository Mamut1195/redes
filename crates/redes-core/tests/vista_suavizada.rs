//! «Vista suavizada» is presentation only (F21-05, D4): with it on, and every leaf of the terrain
//! smoothed for the GPU, heights, the profile, `validar`, quantities, exports, contours and the
//! «Densidad» layer are the same, byte for byte.

use redes_core::base::ReglasValidacion;
use redes_core::geom::P2;
use redes_core::model::Project;
use redes_core::terrain_contours::ContourSet;
use redes_core::terrain_quality::SparseMask;
use redes_core::terrain_smoothing;
use redes_core::validar::validar;
use redes_core::{cantidades, gltf, perfil};

/// Everything read from the project that is a number or an output.
fn outputs(p: &Project) -> Vec<String> {
    let t = p.terrain.as_ref().unwrap();
    let pyramid = t.ensure_pyramid();
    let mut heights = Vec::new();
    for j in 0..60 {
        for i in 0..60 {
            let at = P2::new(
                t.bbox.xmin + t.bbox.width() * (f64::from(i) + 0.37) / 60.0,
                t.bbox.ymin + t.bbox.height() * (f64::from(j) + 0.61) / 60.0,
            );
            heights.push(t.z_at(at).map(f64::to_bits));
        }
    }
    let codes: Vec<String> = p.links.iter().take(1).map(|l| l.code.clone()).collect();
    let profile = perfil::desde_tramos(p, &codes, 1.0).unwrap();
    let contours = ContourSet::new(t, 1.0).unwrap();
    let contour_tiles: Vec<String> = (0..pyramid.nodes().len() as u32)
        .map(|n| format!("{:?}", contours.tile(t, n)))
        .collect();
    let density = SparseMask::build(t, P2::new(p.origin.x, p.origin.y), 40.0, 4096);
    let dir = std::env::temp_dir().join(format!("redes-suavizado-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let (dxf, geojson) = (dir.join("red.dxf"), dir.join("red.geojson"));
    redes_core::export::export_dxf(p, &dxf).unwrap();
    redes_core::export::export_geojson(p, &geojson).unwrap();
    let glb = gltf::exportar_glb(p, Default::default()).unwrap();
    let out = vec![
        format!("{heights:?}"),
        format!("{profile:?}"),
        format!("{:?}", validar(p, &ReglasValidacion::default(), None)),
        format!("{:?}", cantidades::por_familia(p)),
        format!("{:?}", cantidades::longitudes(p)),
        format!("{:?}", cantidades::de_modelos(p)),
        contour_tiles.join("\n"),
        format!("{density:?}"),
        std::fs::read_to_string(&dxf).unwrap(),
        std::fs::read_to_string(&geojson).unwrap(),
        format!("{:?}", blake3::hash(&glb)),
    ];
    let _ = std::fs::remove_dir_all(&dir);
    out
}

#[test]
fn heights_profile_validation_quantities_exports_contours_and_density_do_not_change() {
    let mut p = redes_core::demo_cadena::cadena().unwrap();
    let before = outputs(&p);

    let mut look = p.effective_terrain_look();
    look.smoothing = true;
    p.terrain_look = Some(look);
    let t = p.terrain.as_ref().unwrap();
    let pyramid = t.ensure_pyramid();
    let mut smoothed = 0;
    for node in 0..pyramid.nodes().len() as u32 {
        if let Some(tile) = terrain_smoothing::smoothed_tile_chunks(
            t,
            pyramid,
            t.shading(),
            node,
            p.origin,
            u64::MAX,
        ) {
            assert!(tile.split_triangles > 0);
            smoothed += 1;
        }
    }
    assert!(smoothed > 0, "the 30 m demo terrain is smoothed");
    assert_eq!(
        outputs(&p),
        before,
        "smoothing changed a number or an output"
    );

    let dir = std::env::temp_dir().join(format!("redes-suavizado-io-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("cadena.redes");
    redes_core::project_io::save(&p, &path).unwrap();
    assert!(
        std::fs::read_to_string(&path)
            .unwrap()
            .contains("\"suavizado\": true")
    );
    let reopened = redes_core::project_io::load(&path).unwrap();
    assert!(reopened.effective_terrain_look().smoothing);
    assert_eq!(outputs(&reopened), before);
    let _ = std::fs::remove_dir_all(&dir);
}
