//! Flexible or rigid routing (D22, F20-00d): `validar` reports a change of direction the
//! link's catalogue does not cover, and says why it cannot judge one instead of guessing.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};

use redes_core::catalogue::{Assignment, Network, import_catalogue};
use redes_core::model::Project;
use redes_core::validar::{Hallazgo, Severidad, validar};
use serde_json::{Value, json};

const E0: f64 = 760_000.0;
const N0: f64 = 9_796_000.0;
const PVC_CLASS: &str = "S 16 (0,80 MPa)";
const PEAD_CLASS: &str = "PE 100 SDR 11 (S 5, PN 16)";
const RULE: &str = "cambio_direccion";

fn demo(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos")
        .join(name)
}

fn scratch(name: &str) -> PathBuf {
    let dir = scratch_dir("trazado");
    dir.join(name)
}

fn project(objects: Vec<Value>, name: &str) -> Project {
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": name, "crs": "EPSG:32717" },
        "objetos": objects,
    });
    let path = scratch(&format!("{name}.plan.json"));
    std::fs::write(&path, plan.to_string()).unwrap();
    let mut p = Project::new(name, "EPSG:32717");
    let rep =
        redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &path).unwrap();
    assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
    p
}

fn fitting(code: &str, subtype: &str, e: f64, n: f64, material: &str) -> Value {
    json!({ "tipo": "nodo", "codigo": code, "familia": "comun.accesorio", "subtipo": subtype,
            "e": e, "n": n, "cota": 2500.0,
            "attrs": { "material": material, "diametro_nominal": 110.0 } })
}

fn pipe(code: &str, from: &str, to: &str, material: &str, class: &str, path: &[[f64; 2]]) -> Value {
    json!({ "tipo": "arco", "codigo": code, "familia": "agua.tuberia", "desde": from,
            "hasta": to, "diametro_mm": 110, "cota_solera_inicio": 2500.0,
            "cota_solera_fin": 2500.0, "vertices": path,
            "attrs": { "material": material, "clase_tuberia": class } })
}

/// A quarter circle of `radius` drawn as a polyline of 15° chords, from (E0, N0) turning left.
fn quarter_circle(radius: f64) -> Vec<[f64; 2]> {
    (0..=6)
        .map(|k| {
            let a = (k as f64 * 15.0).to_radians();
            [E0 + radius * a.sin(), N0 + radius * (1.0 - a.cos())]
        })
        .collect()
}

fn findings(p: &Project) -> Vec<Hallazgo> {
    let only = [RULE];
    validar(p, &Default::default(), Some(&only)).hallazgos
}

fn assign(p: &mut Project, file: &Path) {
    import_catalogue(
        p,
        &redes_core::sources::FuentesDisco,
        file,
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
}

/// The PVC demo catalogue with a joint deflection declared for the fixture (the real sheet does
/// not publish one).
fn pvc_with_deflection(degrees: f64) -> PathBuf {
    let mut v: Value = serde_json::from_str(
        &std::fs::read_to_string(demo("pvc-plastigama-presion-ec.catalogo.json")).unwrap(),
    )
    .unwrap();
    for row in v["tubos"].as_array_mut().unwrap() {
        row["deflexion_junta_grados"] = json!(degrees);
    }
    let path = scratch(&format!("pvc-deflexion-{degrees}.catalogo.json"));
    std::fs::write(&path, v.to_string()).unwrap();
    path
}

fn pead_curve(radius: f64) -> Project {
    let path = quarter_circle(radius);
    let [e1, n1] = *path.last().unwrap();
    let mut p = project(
        vec![
            fitting("U1", "union", E0, N0, "PEAD"),
            fitting("U2", "union", e1, n1, "PEAD"),
            pipe("TB-01", "U1", "U2", "PEAD", PEAD_CLASS, &path),
        ],
        &format!("pead-{radius}"),
    );
    assign(&mut p, &demo("pead-pavco-ntp-iso-4427.catalogo.json"));
    p
}

#[test]
fn a_flexible_pipe_bends_without_elbows_within_its_radius() {
    // PEAD DN 110 SDR 11: 25 times the outside diameter of 110 mm = 2.75 m.
    assert!(
        findings(&pead_curve(5.0)).is_empty(),
        "{:?}",
        findings(&pead_curve(5.0))
    );
    let tight = findings(&pead_curve(2.0));
    assert_eq!(tight.len(), 1, "one finding for the curve: {tight:?}");
    assert!(
        tight[0].mensaje.contains("peor de 5 vértices"),
        "{}",
        tight[0].mensaje
    );
    for h in &tight {
        assert_eq!(h.severidad, Severidad::Aviso, "{h:?}");
        assert_eq!(h.objetos, ["TB-01"]);
        assert!((h.medido.unwrap() - 2.0).abs() < 1e-6, "{h:?}");
        assert!((h.umbral.unwrap() - 2.75).abs() < 1e-9, "{h:?}");
        assert_eq!(h.unidad, "m");
        assert!(h.mensaje.contains("25 veces"), "{}", h.mensaje);
        assert!(h.ubicacion.is_some());
    }
}

/// F20-14: the catalogue's `trazado` decides how the baked pipe is laid; without a catalogue
/// nothing says the pipe bends, so it keeps the straight segments of a rigid one.
#[test]
fn only_a_flexible_catalogue_lays_the_baked_pipe_along_its_drawn_path() {
    use redes_core::pipe_layout::{PipePieces, bends_with_path};
    let flexible = pead_curve(5.0);
    let tb = flexible.link_by_code("TB-01").unwrap();
    assert!(bends_with_path(&flexible, tb));
    let rigid = pvc_turn("union", 30.0, &pvc_with_deflection(2.0));
    assert!(!bends_with_path(
        &rigid,
        rigid.link_by_code("TB-01").unwrap()
    ));
    let mut bare = flexible.clone();
    bare.catalogos.clear();
    assert!(!bends_with_path(&bare, bare.link_by_code("TB-01").unwrap()));

    let axis: Vec<[f64; 3]> = tb.path.iter().map(|q| [q.x - E0, q.y - N0, q.z]).collect();
    let segment = std::sync::Arc::new(redes_core::pipe_layout::PipeSegment {
        full: Default::default(),
        barrel: Default::default(),
        laying_length_m: 12.0,
        barrel_end_m: 11.9,
        radius_m: 0.06,
        span_m: (0.0, 12.1),
    });
    let mut pipes = PipePieces::default();
    pipes.insert(&flexible, tb, segment.clone());
    let along = pipes.lay(tb.id, &axis, &segment);
    assert_eq!(along.len(), 6, "one barrel per 15° chord of the curve");
    let mut chords = PipePieces::default();
    chords.insert(&bare, tb, segment.clone());
    assert_eq!(chords.lay(tb.id, &axis, &segment).len(), 1, "one chord");
}

/// Two PVC links meeting at a fitting at `turn_deg` to the left.
fn pvc_turn(subtype: &str, turn_deg: f64, catalogue: &Path) -> Project {
    let a = turn_deg.to_radians();
    let end = [E0 + 10.0 + 10.0 * a.cos(), N0 + 10.0 * a.sin()];
    let mut p = project(
        vec![
            fitting("U1", "union", E0, N0, "PVC"),
            fitting("AX-01", subtype, E0 + 10.0, N0, "PVC"),
            fitting("U2", "union", end[0], end[1], "PVC"),
            pipe(
                "TB-01",
                "U1",
                "AX-01",
                "PVC",
                PVC_CLASS,
                &[[E0, N0], [E0 + 10.0, N0]],
            ),
            pipe(
                "TB-02",
                "AX-01",
                "U2",
                "PVC",
                PVC_CLASS,
                &[[E0 + 10.0, N0], end],
            ),
        ],
        &format!("pvc-{subtype}-{turn_deg}"),
    );
    assign(&mut p, catalogue);
    p
}

#[test]
fn a_rigid_pipe_turning_more_than_its_joint_without_an_elbow_is_reported() {
    let found = findings(&pvc_turn("union", 30.0, &pvc_with_deflection(2.0)));
    assert_eq!(found.len(), 1, "{found:?}");
    let h = &found[0];
    assert_eq!(h.objetos, ["AX-01", "TB-01", "TB-02"]);
    assert!((h.medido.unwrap() - 30.0).abs() < 1e-6);
    assert_eq!(h.umbral, Some(2.0));
    assert_eq!(h.unidad, "°");
    assert_eq!(h.ubicacion, Some([E0 + 10.0, N0]));
    assert!(h.mensaje.contains("rígido"), "{}", h.mensaje);

    assert!(
        findings(&pvc_turn("union", 1.5, &pvc_with_deflection(2.0))).is_empty(),
        "within the joint deflection"
    );
}

#[test]
fn a_rigid_turn_inside_a_link_is_judged_like_one_at_a_fitting() {
    let mut p = project(
        vec![
            fitting("U1", "union", E0, N0, "PVC"),
            fitting("U2", "union", E0 + 20.0, N0 + 5.773502691896258, "PVC"),
            pipe(
                "TB-01",
                "U1",
                "U2",
                "PVC",
                PVC_CLASS,
                &[
                    [E0, N0],
                    [E0 + 10.0, N0],
                    [E0 + 20.0, N0 + 5.773502691896258],
                ],
            ),
        ],
        "pvc-vertice",
    );
    assign(&mut p, &pvc_with_deflection(2.0));
    let found = findings(&p);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].objetos, ["TB-01"]);
    assert!((found[0].medido.unwrap() - 30.0).abs() < 1e-6);
}

#[test]
fn a_catalogue_elbow_at_the_drawn_angle_covers_the_turn() {
    let pvc = pvc_with_deflection(2.0);
    assert!(findings(&pvc_turn("codo", 45.0, &pvc)).is_empty());
    assert!(
        findings(&pvc_turn("codo", 44.7, &pvc)).is_empty(),
        "drawn to whole degrees"
    );
    let thirty = findings(&pvc_turn("codo", 30.0, &pvc));
    assert_eq!(
        thirty.len(),
        1,
        "the catalogue has no 30° elbow: {thirty:?}"
    );
    assert!(
        thirty[0].mensaje.contains("no tiene codo de 30°"),
        "{}",
        thirty[0].mensaje
    );
}

/// The PVC demo catalogue with its joint deflection declared as a gap.
fn pvc_with_deflection_gap(gap: &str) -> PathBuf {
    let mut v: Value = serde_json::from_str(
        &std::fs::read_to_string(demo("pvc-plastigama-presion-ec.catalogo.json")).unwrap(),
    )
    .unwrap();
    for row in v["tubos"].as_array_mut().unwrap() {
        row["deflexion_junta_grados"] = json!(gap);
    }
    let path = scratch(&format!("pvc-deflexion-{gap}.catalogo.json"));
    std::fs::write(&path, v.to_string()).unwrap();
    path
}

#[test]
fn an_elbow_plus_the_joint_deflection_covering_the_turn_is_an_informative_notice() {
    // User's decision (29/11): 47° with the 45° elbow and 2° of joint deflection is accepted.
    let found = findings(&pvc_turn("codo", 47.0, &pvc_with_deflection(2.0)));
    assert_eq!(found.len(), 1, "{found:?}");
    let h = &found[0];
    assert_eq!(h.severidad, Severidad::Informativo, "{h:?}");
    assert_eq!(h.objetos, ["AX-01", "TB-01", "TB-02"]);
    assert!((h.medido.unwrap() - 2.0).abs() < 1e-6, "{h:?}");
    assert_eq!(h.umbral, Some(2.0));
    assert!(h.mensaje.contains("codo de 45°"), "{}", h.mensaje);
    assert!(h.mensaje.contains("no es incumplimiento"), "{}", h.mensaje);
    let only = [RULE];
    let report = validar(
        &pvc_turn("codo", 47.0, &pvc_with_deflection(2.0)),
        &Default::default(),
        Some(&only),
    );
    assert_eq!(report.incumplen(), 0, "{:?}", report.resumen);
    assert_eq!(report.informativos(), 1, "{:?}", report.resumen);
}

#[test]
fn a_difference_from_the_elbow_larger_than_the_joint_deflection_is_reported() {
    let found = findings(&pvc_turn("codo", 50.0, &pvc_with_deflection(2.0)));
    assert_eq!(found.len(), 1, "{found:?}");
    let h = &found[0];
    assert_eq!(h.severidad, Severidad::Aviso, "{h:?}");
    assert!((h.medido.unwrap() - 5.0).abs() < 1e-6, "{h:?}");
    assert_eq!(h.umbral, Some(2.0));
    assert!(h.mensaje.contains("codo de 45°"), "{}", h.mensaje);

    // `no_aplica`: the joint does not deflect, so even 1° off the elbow is not covered.
    let rigid_joint = findings(&pvc_turn(
        "codo",
        46.0,
        &pvc_with_deflection_gap("no_aplica"),
    ));
    assert_eq!(rigid_joint.len(), 1, "{rigid_joint:?}");
    assert_eq!(rigid_joint[0].severidad, Severidad::Aviso);
    assert_eq!(rigid_joint[0].umbral, Some(0.0));

    // `no_publicado`: the leftover cannot be judged, and says why.
    let unpublished = findings(&pvc_turn(
        "codo",
        47.0,
        &pvc_with_deflection_gap("no_publicado"),
    ));
    assert_eq!(unpublished.len(), 1, "{unpublished:?}");
    assert_eq!(unpublished[0].severidad, Severidad::NoEvaluable);
    let why = unpublished[0].falta.as_deref().unwrap();
    assert!(
        why.contains("2.0° que separan el giro del codo de 45°")
            && why.contains("deflexión de junta no publicada"),
        "{why}"
    );
}

#[test]
fn without_the_catalogue_value_or_the_catalogue_the_turn_is_not_evaluable() {
    let unpublished = findings(&pvc_turn(
        "union",
        30.0,
        &demo("pvc-plastigama-presion-ec.catalogo.json"),
    ));
    assert_eq!(unpublished.len(), 1, "{unpublished:?}");
    assert_eq!(unpublished[0].severidad, Severidad::NoEvaluable);
    assert!(
        unpublished[0]
            .falta
            .as_deref()
            .unwrap()
            .contains("deflexión de junta no publicada"),
        "{:?}",
        unpublished[0]
    );

    let mut bare = pvc_turn("union", 30.0, &pvc_with_deflection(2.0));
    bare.catalogos.clear();
    let found = findings(&bare);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].severidad, Severidad::NoEvaluable);
    assert!(found[0].falta.as_deref().unwrap().contains("sin catálogo"));
}

/// Two PVC links meeting at a gate valve, a straight piece, at `turn_deg` to the left.
fn pvc_valve_turn(turn_deg: f64, catalogue: &Path) -> Project {
    let a = turn_deg.to_radians();
    let end = [E0 + 10.0 + 10.0 * a.cos(), N0 + 10.0 * a.sin()];
    let valve = json!({ "tipo": "nodo", "codigo": "VL-01", "familia": "agua.valvula",
            "subtipo": "compuerta", "e": E0 + 10.0, "n": N0, "cota": 2500.0,
            "attrs": { "material": "PVC", "diametro_nominal": 110.0 } });
    let mut p = project(
        vec![
            fitting("U1", "union", E0, N0, "PVC"),
            valve,
            fitting("U2", "union", end[0], end[1], "PVC"),
            pipe(
                "TB-01",
                "U1",
                "VL-01",
                "PVC",
                PVC_CLASS,
                &[[E0, N0], [E0 + 10.0, N0]],
            ),
            pipe(
                "TB-02",
                "VL-01",
                "U2",
                "PVC",
                PVC_CLASS,
                &[[E0 + 10.0, N0], end],
            ),
        ],
        &format!("pvc-valvula-{turn_deg}"),
    );
    assign(&mut p, catalogue);
    p
}

/// CA-10, D150 (D-1 (a)): a turn at a valve the catalogue cannot judge (no joint deflection
/// published, or no catalogue) is a notice on the valve and its two pipes against «runs straight
/// on», with its own source, and still says what was missing; 0.5° is not a turn.
#[test]
fn ca10_a_valve_turn_the_catalogue_cannot_judge_is_a_notice_with_its_own_source() {
    let unpublished = pvc_valve_turn(30.0, &demo("pvc-plastigama-presion-ec.catalogo.json"));
    let mut bare = pvc_valve_turn(30.0, &pvc_with_deflection(2.0));
    bare.catalogos.clear();
    for (p, missing) in [
        (&unpublished, "deflexión de junta no publicada"),
        (&bare, "sin catálogo"),
    ] {
        let found = findings(p);
        assert_eq!(found.len(), 1, "{found:?}");
        let h = &found[0];
        assert_eq!(h.severidad, Severidad::Aviso, "{h:?}");
        assert_eq!(h.objetos, ["VL-01", "TB-01", "TB-02"]);
        assert!((h.medido.unwrap() - 30.0).abs() < 1e-6, "{h:?}");
        assert_eq!(h.umbral, Some(0.5));
        assert_eq!(h.unidad, "°");
        assert_eq!(h.ubicacion, Some([E0 + 10.0, N0]));
        assert_eq!(h.threshold_source, redes_core::validar::STRAIGHT_PIECE_TURN);
        assert!(h.mensaje.contains(missing), "{}", h.mensaje);
        assert!(h.mensaje.contains("pieza recta"), "{}", h.mensaje);
        let only = [RULE];
        let report = validar(p, &Default::default(), Some(&only));
        assert_eq!(report.incumplen(), 1, "{:?}", report.resumen);
        assert_eq!(report.no_evaluables(), 0, "{:?}", report.resumen);
        let kinks = redes_core::routing::straight_piece_kinks(p);
        assert_eq!(kinks.len(), 1);
        assert_eq!(kinks[0].codes(), ["VL-01", "TB-01", "TB-02"]);
    }
    let straight_on = pvc_valve_turn(0.5, &demo("pvc-plastigama-presion-ec.catalogo.json"));
    assert!(findings(&straight_on).is_empty(), "0.5° runs straight on");
    assert!(redes_core::routing::straight_piece_kinks(&straight_on).is_empty());
}

/// CA-11: what the catalogue judges stays as it was: at a valve whose catalogue publishes its
/// joint deflection the turn is the catalogue's notice or nothing; a turn inside a link, or at a
/// fitting that is not a bend, without the value stays «no evaluable».
#[test]
fn ca11_a_turn_the_catalogue_judges_or_away_from_a_valve_keeps_todays_finding() {
    let judged = findings(&pvc_valve_turn(30.0, &pvc_with_deflection(2.0)));
    assert_eq!(judged.len(), 1, "{judged:?}");
    assert_eq!(judged[0].severidad, Severidad::Aviso);
    assert_eq!(
        judged[0].umbral,
        Some(2.0),
        "the catalogue's joint deflection"
    );
    assert_eq!(
        judged[0].threshold_source,
        redes_core::validar::CATALOGUE_LIMIT
    );
    assert!(
        judged[0].mensaje.contains("rígido"),
        "{}",
        judged[0].mensaje
    );
    let within = pvc_valve_turn(1.5, &pvc_with_deflection(2.0));
    assert!(findings(&within).is_empty(), "within the joint deflection");
    assert!(redes_core::routing::straight_piece_kinks(&within).is_empty());

    let at_a_union = findings(&pvc_turn(
        "union",
        30.0,
        &demo("pvc-plastigama-presion-ec.catalogo.json"),
    ));
    assert_eq!(at_a_union.len(), 1, "{at_a_union:?}");
    assert_eq!(at_a_union[0].severidad, Severidad::NoEvaluable);

    let mut in_a_link = project(
        vec![
            fitting("U1", "union", E0, N0, "PVC"),
            fitting("U2", "union", E0 + 20.0, N0 + 5.773502691896258, "PVC"),
            pipe(
                "TB-01",
                "U1",
                "U2",
                "PVC",
                PVC_CLASS,
                &[
                    [E0, N0],
                    [E0 + 10.0, N0],
                    [E0 + 20.0, N0 + 5.773502691896258],
                ],
            ),
        ],
        "pvc-vertice-sin-catalogo",
    );
    assign(&mut in_a_link, &pvc_with_deflection(2.0));
    in_a_link.catalogos.clear();
    let found = findings(&in_a_link);
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].severidad, Severidad::NoEvaluable);
    assert_eq!(found[0].objetos, ["TB-01"]);
}

#[test]
fn every_catalogue_declares_whether_its_system_is_flexible_or_rigid() {
    let text = std::fs::read_to_string(demo("pead-pavco-ntp-iso-4427.catalogo.json")).unwrap();
    let pead = redes_core::catalogue::parse_catalogue(&text).unwrap();
    assert_eq!(pead.routing, redes_core::catalogue::Routing::Flexible);
    let mut v: Value = serde_json::from_str(&text).unwrap();
    v.as_object_mut().unwrap().remove("trazado");
    let err = redes_core::catalogue::parse_catalogue(&v.to_string()).unwrap_err();
    assert!(
        err.to_string().starts_with("E_CATALOGO_FALTA") && err.to_string().contains("`trazado`"),
        "{err}"
    );
    v["trazado"] = json!("semirrigido");
    let err = redes_core::catalogue::parse_catalogue(&v.to_string()).unwrap_err();
    assert!(err.to_string().starts_with("E_CATALOGO_VALOR"), "{err}");
}

/// `U1 —TB-01→ VL-01 (compuerta) —TB-02→ U2` without a catalogue: TB-01 runs 10 m east into the
/// valve and TB-02 is given by `second` (its object), so each case shapes the turn at the valve.
fn valve_without_catalogue(second: Value, u2: [f64; 2], name: &str) -> Project {
    let valve = json!({ "tipo": "nodo", "codigo": "VL-01", "familia": "agua.valvula",
            "subtipo": "compuerta", "e": E0 + 10.0, "n": N0, "cota": 2500.0,
            "attrs": { "material": "PVC", "diametro_nominal": 110.0 } });
    project(
        vec![
            fitting("U1", "union", E0, N0, "PVC"),
            valve,
            fitting("U2", "union", u2[0], u2[1], "PVC"),
            pipe(
                "TB-01",
                "U1",
                "VL-01",
                "PVC",
                PVC_CLASS,
                &[[E0, N0], [E0 + 10.0, N0]],
            ),
            second,
        ],
        name,
    )
}

/// ADV-T1-02 (D150): a valve where the pipes run straight on in plan and only the slope breaks
/// still has its notice and its note, but no pipe comes in from the side: both run along the
/// body of the valve, so neither message nor note says «de costado» and the view marks no pipe.
#[test]
fn ca10_a_valve_where_only_the_slope_breaks_has_no_pipe_from_the_side() {
    let mut second = pipe(
        "TB-02",
        "VL-01",
        "U2",
        "PVC",
        PVC_CLASS,
        &[[E0 + 10.0, N0], [E0 + 20.0, N0]],
    );
    second["cota_solera_fin"] = json!(2499.0);
    let p = valve_without_catalogue(second, [E0 + 20.0, N0], "valvula-quiebre-de-pendiente");

    let found = findings(&p);
    assert_eq!(found.len(), 1, "{found:?}");
    let h = &found[0];
    assert_eq!(h.severidad, Severidad::Aviso, "{h:?}");
    assert_eq!(h.objetos, ["VL-01", "TB-01", "TB-02"]);
    assert!(h.mensaje.contains("quiebre de pendiente"), "{}", h.mensaje);
    assert!(!h.mensaje.contains("de costado"), "{}", h.mensaje);

    let kinks = redes_core::routing::straight_piece_kinks(&p);
    assert_eq!(kinks.len(), 1);
    assert!(
        kinks[0].side_links.is_empty(),
        "no pipe from the side: {}",
        kinks[0].side_text()
    );
    let valve = p.node_by_code("VL-01").expect("the valve");
    let notes = redes_core::api::escena::drawing_notes(&p, valve, &Default::default());
    assert!(
        notes.contains(
            &"quiebre de pendiente entre los tramos TB-01 y TB-02, que van por el eje de la \
              válvula: la válvula es recta y el diseño no trae codo (D150)"
                .to_string()
        ),
        "{notes:?}"
    );
    assert!(!notes.iter().any(|n| n.contains("de costado")), "{notes:?}");
    assert!(
        redes_core::routing::SidePipeMarks::of(&p, |_| true).is_empty(),
        "no amber mark"
    );
}

/// A camera over the whole project from high above: every pipe is a line of the painter.
fn from_high_above(p: &Project) -> redes_core::view::Camera {
    let b = p.bbox();
    let size = (b.xmax - b.xmin).max(b.ymax - b.ymin);
    let (z_min, z_max) = p.z_range();
    redes_core::view::Camera {
        viewport: [742.0, 714.0],
        target: [
            (b.xmin + b.xmax) * 0.5 - p.origin.x,
            (b.ymin + b.ymax) * 0.5 - p.origin.y,
            (z_min + z_max) * 0.5,
        ],
        distance: 3.0 * size + 30.0,
        elevation: 88.0,
        ..Default::default()
    }
}

/// ADV-T1-04 (CA-12): TB-02 reaches the valve from the side with its last vertex repeated at the
/// valve; the amber goes on the last stretch with a length (3 m), the one that is seen, never on
/// the stretch of 0 m between the repeated vertices, on the GPU and in the painter alike.
#[test]
fn ca12_with_a_vertex_repeated_at_the_valve_the_amber_goes_on_the_stretch_that_is_seen() {
    use redes_core::routing::SIDE_PIPE_AMBER;
    use redes_core::view::{Layers, Prim};
    let u2 = [E0 + 13.0, N0 + 3.0];
    let second = pipe(
        "TB-02",
        "U2",
        "VL-01",
        "PVC",
        PVC_CLASS,
        &[u2, [E0 + 10.0, N0 + 3.0], [E0 + 10.0, N0], [E0 + 10.0, N0]],
    );
    let p = valve_without_catalogue(second, u2, "valvula-vertice-repetido");
    let kinks = redes_core::routing::straight_piece_kinks(&p);
    assert_eq!(kinks.len(), 1);
    assert_eq!(kinks[0].side_text(), "TB-02");

    let layers = Layers {
        terreno: false,
        ..Layers::default()
    };
    let scene = redes_core::scene3d::Scene::build(
        &p,
        layers,
        &[],
        &mut redes_core::mallas::CachePiezas::default(),
        redes_core::scene3d::GPU_BUDGET,
    );
    let amber: Vec<f64> = scene
        .near_runs
        .iter()
        .filter(|r| r.colour.color == SIDE_PIPE_AMBER)
        .map(|r| {
            let (dx, dy, dz) = (r.to.x - r.from.x, r.to.y - r.from.y, r.to.z - r.from.z);
            (dx * dx + dy * dy + dz * dz).sqrt()
        })
        .collect();
    assert_eq!(amber.len(), 1, "one amber stretch on the GPU: {amber:?}");
    assert!((amber[0] - 3.0).abs() < 0.05, "the 3 m stretch: {amber:?}");

    let drawing = redes_core::view::build(&p, &from_high_above(&p), layers, None);
    let lines: Vec<f32> = drawing
        .prims
        .iter()
        .filter_map(|pr| match pr {
            Prim::Line { a, b, color, .. } if [color[0], color[1], color[2]] == SIDE_PIPE_AMBER => {
                Some((b[0] - a[0]).hypot(b[1] - a[1]))
            }
            _ => None,
        })
        .collect();
    assert_eq!(lines.len(), 1, "one amber line in the painter: {lines:?}");
    assert!(lines[0] > 1.0, "a line that is seen: {lines:?} px");
}
