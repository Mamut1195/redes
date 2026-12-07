//! D27 (RD-I2): a pressure link declares what its heights stand for (axis, invert or crown). The
//! heights stay as declared; the pipe solid is placed from that reference with the declared bore,
//! a missing reference or diameter leaves a line at the declared height, and a rule that reads
//! inverts never takes an axis for one.

use redes_core::base::ReglasValidacion;
use redes_core::model::{HeightReference, LineReason, Link, PipeDrawing, Project};
use redes_core::validar::{Severidad, validar};

/// Two water nodes 40 m apart per pipe, with the axis height of a pressure network (`cota_eje`)
/// and the ground 102 m; every pipe has DN 315 and DI 300 mm unless said otherwise.
fn project(pipes: &str) -> (Project, redes_core::ingest::ImportReport) {
    let mut nodes = String::new();
    for (k, x) in [
        0.0, 40.0, 100.0, 140.0, 200.0, 240.0, 300.0, 340.0, 400.0, 440.0, 500.0, 540.0,
    ]
    .iter()
    .enumerate()
    {
        nodes.push_str(&format!(
            r#"{{ "tipo": "nodo", "codigo": "N{k}", "familia": "comun.accesorio", "subtipo": "union",
                 "e": {}, "n": 9782000.0, "cota_eje": 100.0, "cota_terreno": 102.0 }},"#,
            761000.0 + x
        ));
    }
    let plan = format!(
        r#"{{ "schema": "redes.plan/1",
             "proyecto": {{ "nombre": "d27", "crs": "EPSG:32717", "fuente_app": "EPANET" }},
             "objetos": [ {nodes} {pipes} ] }}"#
    );
    static N: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let k = N.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let path = std::env::temp_dir().join(format!("redes-d27-{}-{k}.json", std::process::id()));
    std::fs::write(&path, plan).unwrap();
    let mut p = Project::new("d27", "EPSG:32717");
    let rep = redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &path)
        .expect("imports");
    let _ = std::fs::remove_file(&path);
    p.origin = redes_core::geom::P2::new(761000.0, 9782000.0);
    (p, rep)
}

fn pipe(code: &str, from: usize, to: usize, extra: &str) -> String {
    format!(
        r#"{{ "tipo": "arco", "codigo": "{code}", "familia": "agua.tuberia", "subtipo": "conduccion",
             "desde": "N{from}", "hasta": "N{to}", "diametro_mm": 315, "diametro_interior_mm": 300.0
             {extra} }}"#
    )
}

fn link<'a>(p: &'a Project, code: &str) -> &'a Link {
    p.link_by_code(code).unwrap_or_else(|| panic!("{code}"))
}

/// Height of the drawn axis halfway along the link: what the painter, the GPU scene and glTF draw.
fn drawn_axis_height(p: &Project, code: &str) -> f64 {
    let axis = redes_core::pipe_layout::drawn_axis_local(p, link(p, code), &Default::default());
    axis[axis.len() / 2][2]
}

const WITH_Z: &str =
    r#", "vertices": [[761100.0, 9782000.0, 100.0], [761140.0, 9782000.0, 100.0]]"#;

#[test]
fn each_reference_places_the_pipe_at_its_own_height() {
    let pipes = [
        pipe("TE", 0, 1, r#", "referencia_z": "eje""#),
        pipe(
            "TS",
            2,
            3,
            &format!(r#", "referencia_z": "solera" {WITH_Z}"#),
        ),
        pipe(
            "TC",
            4,
            5,
            &format!(r#", "referencia_z": "clave" {WITH_Z}"#)
                .replace("1100.0", "1200.0")
                .replace("1140.0", "1240.0"),
        ),
    ]
    .join(",");
    let (p, rep) = project(&pipes);
    assert_eq!(rep.arcos, 3, "{rep:?}");
    for (code, reference, axis) in [
        ("TE", HeightReference::Eje, 100.0),
        ("TS", HeightReference::Solera, 100.15),
        ("TC", HeightReference::Clave, 99.85),
    ] {
        let l = link(&p, code);
        assert_eq!(l.height_reference(), Some(reference), "{code}");
        assert_eq!(
            l.drawing(),
            PipeDrawing::Solid,
            "{code}: drawn, not «sin dato»"
        );
        assert_eq!(
            l.cotas_trazado(),
            Some((100.0, 100.0)),
            "{code}: never converted"
        );
        let z = drawn_axis_height(&p, code);
        assert!(
            (z - axis).abs() < 1e-9,
            "{code}: axis at {z}, expected {axis}"
        );
    }
    assert_eq!(
        link(&p, "TE").height_reference.as_ref().unwrap().source,
        "EPANET",
        "the reference keeps who declared it"
    );
}

/// The EPANET case: a pipe between two `cota_eje` with no Z of its own runs on that axis.
#[test]
fn a_pipe_between_two_axis_heights_runs_on_that_axis() {
    let (p, _) = project(&pipe("TI", 0, 1, ""));
    let l = link(&p, "TI");
    assert_eq!(l.height_reference(), Some(HeightReference::Eje));
    assert_eq!(l.drawing(), PipeDrawing::Solid);
    assert!((drawn_axis_height(&p, "TI") - 100.0).abs() < 1e-9);
    assert!(
        l.height_reference
            .as_ref()
            .unwrap()
            .source
            .contains("cota_eje"),
        "{:?}",
        l.height_reference
    );
}

#[test]
fn without_reference_or_diameter_the_declared_height_is_a_line() {
    let no_reference = pipe(
        "TN",
        0,
        1,
        &WITH_Z
            .replace("1100.0", "1000.0")
            .replace("1140.0", "1040.0"),
    );
    let no_diameter = r#"{ "tipo": "arco", "codigo": "TD", "familia": "agua.tuberia", "subtipo": "conduccion",
             "desde": "N2", "hasta": "N3", "referencia_z": "eje" }"#;
    let (p, rep) = project(&format!("{no_reference},{no_diameter}"));
    assert_eq!(rep.arcos, 2, "{rep:?}");
    let tn = link(&p, "TN");
    assert_eq!(tn.height_reference(), None);
    assert_eq!(tn.drawing(), PipeDrawing::Line(LineReason::NoReference));
    assert_eq!(tn.cotas_trazado(), Some((100.0, 100.0)), "heights are kept");
    assert!((drawn_axis_height(&p, "TN") - 100.0).abs() < 1e-9);
    assert!(
        rep.avisos
            .iter()
            .any(|a| a.contains("TN") && a.contains("referencia_z")),
        "{:?}",
        rep.avisos
    );
    let td = link(&p, "TD");
    assert_eq!(
        td.drawing(),
        PipeDrawing::Line(LineReason::NoDiameter(HeightReference::Eje))
    );
    assert_eq!(td.line_reason(), Some("sin diámetro: eje como línea"));
    assert!((drawn_axis_height(&p, "TD") - 100.0).abs() < 1e-9);
}

/// D27: `recubrimiento` reads inverts; an axis height is not one and is not converted.
#[test]
fn cover_is_not_evaluated_on_an_axis_height() {
    let pipes = [
        pipe("TE", 0, 1, r#", "referencia_z": "eje""#),
        pipe("TN", 2, 3, WITH_Z),
    ]
    .join(",");
    let (p, _) = project(&pipes);
    let report = validar(&p, &ReglasValidacion::default(), Some(&["recubrimiento"]));
    for (code, why) in [("TE", "eje"), ("TN", "no declaran su referencia")] {
        let found: Vec<_> = report
            .hallazgos
            .iter()
            .filter(|h| h.objetos.first().map(String::as_str) == Some(code))
            .collect();
        assert_eq!(found.len(), 1, "{code}: {found:?}");
        assert_eq!(found[0].severidad, Severidad::NoEvaluable, "{code}");
        let falta = found[0].falta.as_deref().unwrap_or_default();
        assert!(
            falta.contains("cota_solera") && falta.contains(why),
            "{code}: {falta}"
        );
    }
}

#[test]
fn a_reference_that_contradicts_or_is_unknown_is_discarded() {
    let pipes = [
        pipe(
            "TX",
            0,
            1,
            r#", "referencia_z": "eje", "cota_solera_inicio": 99.85, "cota_solera_fin": 99.85"#,
        ),
        pipe("TY", 2, 3, r#", "referencia_z": "lomo""#),
    ]
    .join(",");
    let (p, rep) = project(&pipes);
    assert_eq!(rep.arcos, 0, "{rep:?}");
    assert!(p.link_by_code("TX").is_none());
    assert!(
        rep.descartados
            .iter()
            .any(|d| d.contains("TX") && d.contains("no se convierte")),
        "{:?}",
        rep.descartados
    );
    assert!(
        rep.descartados
            .iter()
            .any(|d| d.contains("TY") && d.contains("eje, solera ni clave")),
        "{:?}",
        rep.descartados
    );
}
