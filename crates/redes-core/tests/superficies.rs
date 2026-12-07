//! Several surfaces (F21-07): a survey goes into the surface it names, the first one is the
//! reference, and `--agregar` joins a survey's points to a surface's own and triangulates the
//! union again.

use std::path::PathBuf;

use redes_core::geom::P2;
use redes_core::model::Project;
use redes_core::surfaces::SurfaceImport;
use redes_core::survey::import_survey_into;
use serde_json::{Value, json};

const E0: f64 = 760_000.0;
const N0: f64 = 9_780_000.0;

/// A plane survey of `cols` × 4 points from column `first`, numbered `<prefix>-<k>`.
fn survey(name: &str, prefix: &str, first: usize, cols: usize, z: f64) -> Value {
    let mut puntos = Vec::new();
    for i in first..first + cols {
        for j in 0..4 {
            puntos.push(json!({
                "numero": format!("{prefix}-{i}-{j}"),
                "e": E0 + i as f64 * 10.0, "n": N0 + j as f64 * 10.0, "z": z,
                "descripcion": "TN", "clase": "terreno"
            }));
        }
    }
    json!({
        "schema": "redes.topografia/1", "nombre": name, "crs": "EPSG:32717",
        "datum_vertical": "egm2008", "puntos": puntos
    })
}

/// Tests run in parallel: every file gets its own name.
fn write(name: &str, doc: &Value) -> PathBuf {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    let path = std::env::temp_dir().join(format!(
        "redes-superficie-{name}-{}-{k}.topografia.json",
        std::process::id()
    ));
    std::fs::write(&path, doc.to_string()).unwrap();
    path
}

fn import(
    p: &mut Project,
    doc: &Value,
    surface: Option<&str>,
    add: bool,
) -> Result<usize, redes_core::error::RedesError> {
    let path = write(doc["nombre"].as_str().unwrap(), doc);
    let asked = SurfaceImport {
        name: surface.map(str::to_string),
        add,
        ..SurfaceImport::default()
    };
    let r = import_survey_into(
        p,
        &redes_core::sources::FuentesDisco,
        &path,
        &Default::default(),
        &Default::default(),
        &asked,
    );
    let _ = std::fs::remove_file(&path);
    r.map(|rep| rep.puntos)
}

fn project() -> Project {
    let mut p = Project::new("superficies", "EPSG:32717");
    p.vertical_datum = redes_core::terrain::VerticalDatum::Egm2008;
    p
}

#[test]
fn each_survey_goes_to_its_surface_and_the_first_is_the_reference() {
    let mut p = project();
    import(
        &mut p,
        &survey("lev", "A", 0, 4, 100.0),
        Some("existente"),
        false,
    )
    .unwrap();
    import(
        &mut p,
        &survey("diseño", "B", 0, 4, 95.0),
        Some("proyectada"),
        false,
    )
    .unwrap();
    assert_eq!(p.surface_names(), ["existente", "proyectada"]);
    let mid = P2::new(E0 + 15.0, N0 + 15.0);
    assert_eq!(p.terrain.as_ref().unwrap().z_at(mid), Some(100.0));
    assert_eq!(p.surface("proyectada").unwrap().z_at(mid), Some(95.0));
    let sources: Vec<_> = p.fuentes.iter().map(|f| f.superficie.clone()).collect();
    assert_eq!(
        sources,
        [
            Some("existente".to_string()),
            Some("proyectada".to_string())
        ]
    );
    // Without a name the import replaces the reference and keeps its name.
    import(&mut p, &survey("otra", "C", 0, 4, 101.0), None, false).unwrap();
    assert_eq!(p.surface_names(), ["existente", "proyectada"]);
    assert_eq!(p.terrain.as_ref().unwrap().z_at(mid), Some(101.0));
}

#[test]
fn adding_joins_the_points_and_triangulates_the_union() {
    let mut p = project();
    import(
        &mut p,
        &survey("oeste", "A", 0, 3, 100.0),
        Some("existente"),
        false,
    )
    .unwrap();
    let before = p.terrain.as_ref().unwrap().bbox;
    let joined = import(
        &mut p,
        &survey("este", "B", 3, 3, 100.0),
        Some("existente"),
        true,
    );
    assert_eq!(joined, Ok(24));
    let t = p.terrain.as_ref().unwrap();
    assert_eq!(t.points.len(), 24);
    assert!(t.bbox.xmax > before.xmax);
    assert_eq!(t.z_at(P2::new(E0 + 25.0, N0 + 15.0)), Some(100.0));
    assert_eq!(t.survey.as_ref().unwrap().points.len(), 24);
    assert_eq!(p.surface_count(), 1);
}

#[test]
fn adding_with_a_repeated_point_number_changes_nothing() {
    let mut p = project();
    import(
        &mut p,
        &survey("oeste", "A", 0, 3, 100.0),
        Some("existente"),
        false,
    )
    .unwrap();
    let revision = p.revision;
    let e = import(
        &mut p,
        &survey("este", "A", 2, 3, 100.0),
        Some("existente"),
        true,
    )
    .unwrap_err();
    assert!(e.to_string().starts_with("E_TOPO_PUNTO"), "{e}");
    assert_eq!(p.revision, revision);
    assert_eq!(p.terrain.as_ref().unwrap().points.len(), 12);
}

#[test]
fn adding_to_a_surface_without_its_survey_or_with_two_contours_fails() {
    let mut p = project();
    let plane = (0..4)
        .map(|k| {
            redes_core::terrain::SurfacePoint::new(
                E0 + (k % 2) as f64 * 30.0,
                N0 + (k / 2) as f64 * 30.0,
                100.0,
            )
        })
        .collect();
    let mut built = redes_core::terrain::Terrain::build("existente", plane);
    built.vertical_datum = redes_core::terrain::VerticalDatum::Egm2008;
    p.put_surface(built);
    let e = import(&mut p, &survey("este", "B", 3, 3, 100.0), None, true).unwrap_err();
    assert!(e.to_string().starts_with("E_SUPERFICIE_AGREGAR"), "{e}");

    let ringed = |prefix: &str, first: usize| {
        let mut doc = survey("con contorno", prefix, first, 3, 100.0);
        let ring = [(0, 0), (2, 0), (2, 3), (0, 3)]
            .map(|(i, j)| json!(format!("{prefix}-{}-{j}", first + i)));
        doc["contorno"] = json!(ring);
        doc
    };
    let mut q = project();
    import(&mut q, &ringed("A", 0), Some("existente"), false).unwrap();
    let e = import(&mut q, &ringed("B", 3), Some("existente"), true).unwrap_err();
    assert!(
        e.to_string().starts_with("E_SUPERFICIE_AGREGAR") && e.to_string().contains("contorno"),
        "{e}"
    );
}
