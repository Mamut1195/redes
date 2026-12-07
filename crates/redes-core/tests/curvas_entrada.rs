//! F21-08: contours as input. The fixture is the contours of a made-up site exported from Civil 3D
//! and the `redes.topografia/1` the ingestion skill writes from them
//! (`crates/redes-cli/tests/fixtures/curvas_civil3d/`).

use std::path::{Path, PathBuf};

use redes_core::geom::P2;
use redes_core::model::Project;
use redes_core::surfaces::SurfaceImport;
use redes_core::survey::import_survey_into;
use redes_core::terrain::Terrain;
use redes_core::terrain_terraces::count_flat;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../redes-cli/tests/fixtures/curvas_civil3d/curvas_civil3d.topografia.json")
}

fn import(flip_terraces: bool) -> (Project, redes_core::survey::SurveyReport) {
    let mut p = Project::new("curvas", "EPSG:32717");
    let asked = SurfaceImport {
        flip_terraces,
        ..SurfaceImport::default()
    };
    let report = import_survey_into(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &fixture(),
        &Default::default(),
        &Default::default(),
        &asked,
    )
    .expect("the fixture imports");
    (p, report)
}

fn terrain(p: &Project) -> &Terrain {
    p.terrain.as_ref().expect("a terrain")
}

/// The site the generator drew the contours from (`generar_curvas.py`), to see which TIN
/// follows the ground between contours.
fn site_z(e: f64, n: f64) -> f64 {
    let (x, y) = (e - 761_000.0, n - 9_797_000.0);
    let s = 0.12;
    let side = s * (-x + (x - 100.0).hypot(8.0) - (x - 300.0).hypot(8.0));
    2520.0 + side + 0.05 * y
}

#[test]
fn contours_alone_leave_false_terraces_and_the_report_says_where() {
    let (p, report) = import(false);
    let flat = count_flat(terrain(&p));
    assert!(
        flat > 100,
        "only {flat} flat triangles: the fixture lost its bends"
    );
    assert_eq!(report.calidad.terraces.total, flat);
    assert_eq!(report.calidad.terraces.locations.len(), 10);
    assert!(report.sin_terrazas.is_none());
    assert!(p.fuentes.iter().all(|f| f.triangulation.is_none()));
}

#[test]
fn without_terraces_the_tin_keeps_every_surveyed_height_and_follows_the_ground() {
    let (plain, _) = import(false);
    let (flipped, report) = import(true);
    let (before, after) = (terrain(&plain), terrain(&flipped));
    let flips = report.sin_terrazas.expect("the flips are reported");
    assert_eq!(flips.flat_before, count_flat(before));
    assert_eq!(flips.flat_after, count_flat(after));
    assert!(
        flips.flat_before > 100 && flips.flat_after <= 10,
        "{flips:?}: the flips should remove almost every terrace"
    );
    assert_eq!(report.calidad.terraces.total, flips.flat_after);
    // What stays has no other height to lean on: the lowest and the highest contour (nothing was
    // drawn below or above them) and slivers of collinear points along the hull.
    let (lowest, highest) = after.z_range();
    for left in &report.calidad.terraces.locations {
        let extreme = left.z == Some(lowest) || left.z == Some(highest);
        assert!(
            extreme || left.value < 0.01,
            "a terrace left inside: {left:?}"
        );
    }
    assert_eq!(before.points, after.points);
    assert_eq!(before.constraints, after.constraints);
    let signed_area = |t: &Terrain, tri: &[u32; 3]| {
        let [a, b, c] = tri.map(|i| t.points[i as usize]);
        ((b.e - a.e) * (c.n - a.n) - (c.e - a.e) * (b.n - a.n)) * 0.5
    };
    assert!(
        after.tris.iter().all(|tri| signed_area(after, tri) > 0.0),
        "a flip folded a triangle over"
    );
    let total = |t: &Terrain| t.tris.iter().map(|tri| signed_area(t, tri)).sum::<f64>();
    assert!((total(before) - total(after)).abs() < 1e-6 * total(before));
    let mut reindexed = after.clone();
    reindexed.reindexar();
    for tri in &after.tris {
        let [a, b, c] = tri.map(|i| after.points[i as usize]);
        let centroid = P2::new((a.e + b.e + c.e) / 3.0, (a.n + b.n + c.n) / 3.0);
        assert_eq!(
            after.z_at(centroid),
            reindexed.z_at(centroid),
            "the height index is stale"
        );
    }
    let survey = after.survey.as_ref().unwrap();
    for q in survey.points.iter() {
        assert_eq!(
            after.z_at(P2::new(q.e, q.n)),
            Some(q.z),
            "point {}",
            q.number
        );
    }
    let source = flipped.fuentes.last().unwrap();
    assert!(
        source
            .triangulation
            .as_deref()
            .is_some_and(|s| s.starts_with("sin terrazas (--sin-terrazas)")),
        "{source:?}"
    );
    // Between the contours the flipped TIN is closer to the ground the contours were drawn from.
    let error = |t: &Terrain| {
        let mut worst = 0.0f64;
        for tri in &t.tris {
            let [a, b, c] = tri.map(|i| t.points[i as usize]);
            let (e, n) = ((a.e + b.e + c.e) / 3.0, (a.n + b.n + c.n) / 3.0);
            let z = t.z_at(P2::new(e, n)).unwrap();
            worst = worst.max((z - site_z(e, n)).abs());
        }
        worst
    };
    assert!(
        error(after) < error(before),
        "{} vs {}",
        error(after),
        error(before)
    );
}
