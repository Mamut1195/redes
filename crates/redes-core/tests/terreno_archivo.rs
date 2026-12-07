//! The large terrain on disk and its levels of detail (F21-06).

use std::path::PathBuf;

use redes_core::demo_terrain::{self, BENCH_SEED, SITE_CRS};
use redes_core::model::Project;
use redes_core::terrain::{Terrain, VerticalDatum};
use redes_core::view::{Camera, Layers, Opciones, build_opts};

fn temp_dir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The bench site with `links` of the comb network over a survey of `points` points.
fn bench_project(points: usize, links: usize, dir: &std::path::Path) -> Project {
    let plan = dir.join("red.json");
    std::fs::write(&plan, demo_terrain::bench_network_plan(links)).unwrap();
    let mut p = Project::new("Banco terreno", SITE_CRS);
    redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &plan)
        .expect("imports the network");
    let input = demo_terrain::bench_survey(points, BENCH_SEED).tin_input();
    p.terrain = Some(
        Terrain::triangulate("banco", VerticalDatum::Egm2008, input)
            .expect("the bench breaklines do not cross"),
    );
    p
}

/// What reads the surface, as text: heights, a profile and the validation report.
fn surface_answers(p: &Project) -> (Vec<Option<u64>>, String, String) {
    let t = p.terrain.as_ref().unwrap();
    let heights = demo_terrain::query_points(5_000, BENCH_SEED)
        .iter()
        .map(|q| t.z_at(*q).map(f64::to_bits))
        .collect();
    let profile =
        redes_core::perfil::desde_tramos(p, &demo_terrain::row_link_codes(1), 1.0).unwrap();
    let report = redes_core::validar::validar(p, &Default::default(), None);
    (
        heights,
        serde_json::to_string(&profile).unwrap(),
        serde_json::to_string(&report).unwrap(),
    )
}

/// D21: `z_at`, the profile and `validar` read the full surface. Building the pyramid and
/// drawing a level of detail changes none of them.
#[test]
fn levels_of_detail_do_not_change_heights_profile_or_validation() {
    let dir = temp_dir("lod-cotas");
    let p = bench_project(60_000, 600, &dir);
    let before = surface_answers(&p);
    let t = p.terrain.as_ref().unwrap();
    assert!(t.pyramid().is_none());
    let display = t.ensure_pyramid().display_terrain(t, 20_000);
    assert!(display.tris.len() < t.tris.len(), "the painter draws less");
    let mut cam = Camera {
        viewport: [742.0, 714.0],
        ..Camera::default()
    };
    cam.fit(&p);
    let scene = build_opts(
        &p,
        Some(&display),
        &cam,
        Layers::default(),
        None,
        &Opciones::default(),
    );
    assert!(scene.tri_count > 0);
    assert_eq!(surface_answers(&p), before);
}

/// 1 M points with breaklines, the survey record and the pyramid: saved and opened again, all of
/// it comes back, and the pyramid comes from its cache instead of being rebuilt.
#[test]
fn a_one_million_point_terrain_saves_and_opens_whole() {
    let dir = temp_dir("terreno-1m");
    let path = dir.join("banco.redes");
    let mut p = bench_project(1_000_000, 400, &dir);
    let survey = demo_terrain::bench_survey(1_000_000, BENCH_SEED);
    let t = p.terrain.as_mut().unwrap();
    let mut points = redes_core::terrain::SurveyPoints::with_capacity(survey.points.len());
    for (i, (q, kind)) in survey.points.iter().zip(&survey.kinds).enumerate() {
        points.push(redes_core::terrain::SurveyPoint {
            number: &(i + 1).to_string(),
            e: q.e,
            n: q.n,
            z: q.z,
            description: kind.description(),
            class: kind.class(),
        });
    }
    t.survey = Some(redes_core::terrain::Survey {
        source: "banco".into(),
        points,
        ..Default::default()
    });
    t.ensure_pyramid();
    redes_core::project_io::save(&p, &path).unwrap();
    let json_bytes = std::fs::metadata(&path).unwrap().len();
    assert!(
        json_bytes < 20 << 20,
        "the .redes is the network, not the points: {json_bytes} B"
    );

    let q = redes_core::project_io::load(&path).unwrap();
    let (a, b) = (p.terrain.as_ref().unwrap(), q.terrain.as_ref().unwrap());
    assert!(a.points.len() > 990_000);
    assert_eq!(a.points, b.points);
    assert_eq!(a.tris, b.tris);
    assert_eq!(a.constraints, b.constraints);
    assert_eq!(a.survey, b.survey);
    assert_eq!(
        b.pyramid(),
        a.pyramid(),
        "the pyramid comes back from its cache"
    );
    for probe in demo_terrain::query_points(2_000, 5) {
        assert_eq!(a.z_at(probe), b.z_at(probe));
    }
    let _ = std::fs::remove_dir_all(&dir);
}
