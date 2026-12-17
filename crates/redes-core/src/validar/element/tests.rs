use super::*;
use crate::base::ReglasValidacion;
use crate::library_placement::tests::{
    VALVE, flanged_valve_over_a_deep_invert, line_through_valve,
};
use crate::piece_inputs::fallback_drawing_notes;
use crate::validar::{REDES_REFERENCE, Severidad, rules_file_label, validar};

fn support_report(p: &Project, rules: &ReglasValidacion) -> super::super::Informe {
    validar(p, rules, Some(&[SUPPORT]))
}

fn counts(report: &super::super::Informe) -> (usize, usize) {
    let row = &report.resumen[0];
    assert_eq!(row.regla, SUPPORT);
    (row.evaluados, row.incumplen)
}

fn valve_notes(p: &Project, rules: &ReglasValidacion) -> Vec<String> {
    drawing_notes(p, p.node_by_code("VL-111").unwrap(), rules)
}

/// The support of the valve as far from the axis as the mouths: the two heights agree.
fn support_on_the_axis(p: &mut Project) {
    p.elementos.get_mut(VALVE).unwrap().support = Some([0.0, 0.0, -0.5]);
}

/// CA-03 (D149, D-1 (a)): a support that would sit the element 0.50 m lower than its mouths on the
/// axis is a warning with the measure, the user's threshold, its unit and its source; it is told,
/// never corrected.
#[test]
fn ca03_a_support_off_the_axis_is_a_warning_with_its_threshold_and_source() {
    let p = flanged_valve_over_a_deep_invert();
    let before = serde_json::to_string(&p).unwrap();
    let report = support_report(&p, &ReglasValidacion::default());
    assert_eq!(counts(&report), (1, 1));
    let [h] = report.hallazgos.as_slice() else {
        panic!("{:?}", report.hallazgos)
    };
    assert_eq!(h.regla, SUPPORT);
    assert_eq!(h.severidad, Severidad::Aviso);
    assert_eq!(h.objetos[0], "VL-111");
    assert!((h.medido.unwrap() - 0.50).abs() < 1e-3, "{h:?}");
    assert_eq!(h.umbral, Some(0.01));
    assert_eq!(h.unidad, "m");
    assert_eq!(h.threshold_source, REDES_REFERENCE);
    assert!(h.mensaje.contains("no se corrige"), "{}", h.mensaje);
    assert!(h.mensaje.contains("TB-1 y TB-2"), "{}", h.mensaje);
    assert_eq!(
        serde_json::to_string(&p).unwrap(),
        before,
        "never corrected"
    );
}

/// CA-03: a support that agrees with the axis complies.
#[test]
fn ca03_a_support_on_the_axis_complies() {
    let mut p = flanged_valve_over_a_deep_invert();
    support_on_the_axis(&mut p);
    let report = support_report(&p, &ReglasValidacion::default());
    assert_eq!(counts(&report), (1, 0));
    assert!(report.hallazgos.is_empty(), "{:?}", report.hallazgos);
}

/// ING: the threshold is the user's: at exactly the measured difference it complies, just under it
/// it does not, and a wider one with its file names the file.
#[test]
fn ca03_the_threshold_is_the_users_and_names_its_file() {
    let p = flanged_valve_over_a_deep_invert();
    let measured = element_placement(&p, p.node_by_code("VL-111").unwrap())
        .unwrap()
        .support_offset_m
        .unwrap()
        .abs();
    let mut rules = ReglasValidacion {
        elemento_apoyo_tolerancia_m: measured,
        ..ReglasValidacion::default()
    };
    assert_eq!(
        counts(&support_report(&p, &rules)),
        (1, 0),
        "equal complies"
    );
    rules.elemento_apoyo_tolerancia_m = measured - 1e-6;
    assert_eq!(counts(&support_report(&p, &rules)), (1, 1), "over it fails");

    rules.elemento_apoyo_tolerancia_m = 0.3;
    let file = rules_file_label("dibujo.json");
    rules
        .sources
        .insert(SUPPORT_TOLERANCE.to_string(), file.clone());
    let report = support_report(&p, &rules);
    assert_eq!(report.hallazgos[0].umbral, Some(0.3));
    assert_eq!(report.hallazgos[0].threshold_source, file);
    rules.elemento_apoyo_tolerancia_m = 0.6;
    assert_eq!(
        counts(&support_report(&p, &rules)),
        (1, 0),
        "0.6 m covers 0.50 m"
    );
}

/// Without a support, or without met pipes, there are not two heights: the rule does not evaluate
/// the node.
#[test]
fn without_support_or_met_pipes_the_rule_does_not_evaluate_the_node() {
    let mut p = flanged_valve_over_a_deep_invert();
    p.elementos.get_mut(VALVE).unwrap().support = None;
    assert_eq!(
        counts(&support_report(&p, &ReglasValidacion::default())),
        (0, 0)
    );
    let p = line_through_valve(0.0);
    assert_eq!(
        counts(&support_report(&p, &ReglasValidacion::default())),
        (0, 0)
    );
}

/// DAT: rules saved without the new key read its reference; a negative or non-finite one is
/// refused.
#[test]
fn saved_rules_without_the_key_read_the_reference_and_a_bad_one_is_refused() {
    let mut saved = serde_json::to_value(ReglasValidacion::default()).unwrap();
    saved
        .as_object_mut()
        .unwrap()
        .remove(SUPPORT_TOLERANCE)
        .expect("the key is saved");
    let read: ReglasValidacion = serde_json::from_value(saved).unwrap();
    assert_eq!(read.elemento_apoyo_tolerancia_m, 0.01);
    assert!(ReglasValidacion::claves().contains(&SUPPORT_TOLERANCE.to_string()));
    for bad in [-0.01, f64::NAN, f64::INFINITY] {
        let rules = ReglasValidacion {
            elemento_apoyo_tolerancia_m: bad,
            ..ReglasValidacion::default()
        };
        let refused = rules.comprobar().unwrap_err();
        assert!(refused.contains(SUPPORT_TOLERANCE), "{refused}");
    }
}

/// Observation 4 of the review (r1-adv-7): `-0.0` is no threshold ≥ 0 either: it is refused, so
/// no report says `"umbral": -0.0`; `0.0` is a threshold.
#[test]
fn obs4_a_negative_zero_threshold_is_refused() {
    let rules = |tolerance: f64| ReglasValidacion {
        elemento_apoyo_tolerancia_m: tolerance,
        ..ReglasValidacion::default()
    };
    let refused = rules(-0.0).comprobar().unwrap_err();
    assert!(refused.contains(SUPPORT_TOLERANCE), "{refused}");
    assert!(rules(0.0).comprobar().is_ok());
}

/// CA-04 (core): the notes of a pinned element say where it sits and, over the threshold, the
/// discrepancy of its support; never those of the fallback piece.
#[test]
fn ca04_the_notes_of_a_pinned_element_say_how_it_sits_and_its_discrepancy() {
    let p = flanged_valve_over_a_deep_invert();
    let notes = valve_notes(&p, &ReglasValidacion::default());
    assert!(
        notes
            .iter()
            .any(|n| n.contains("eje dibujado de TB-1 y TB-2")),
        "{notes:?}"
    );
    let discrepancy: Vec<&String> = notes.iter().filter(|n| n.contains("apoyo")).collect();
    assert_eq!(discrepancy.len(), 1, "{notes:?}");
    assert!(discrepancy[0].contains("0.500 m"), "{notes:?}");
    assert!(discrepancy[0].contains("0.010 m"), "{notes:?}");
    assert!(discrepancy[0].contains(REDES_REFERENCE), "{notes:?}");
    assert!(discrepancy[0].contains("no se corrige"), "{notes:?}");
    assert!(
        !notes
            .iter()
            .any(|n| n.contains("centrado en el eje dibujado")),
        "{notes:?}"
    );
    let node = p.node_by_code("VL-111").unwrap();
    for fallback in fallback_drawing_notes(&p, node) {
        assert!(!notes.contains(&fallback), "{fallback} in {notes:?}");
    }

    let wide = ReglasValidacion {
        elemento_apoyo_tolerancia_m: 0.6,
        ..ReglasValidacion::default()
    };
    let notes = valve_notes(&p, &wide);
    assert_eq!(notes.len(), 1, "on the axis, no discrepancy: {notes:?}");
}

/// CA-04 (core): an element on its support, or on the invert, says so; a node without a pinned
/// element keeps the notes of its fallback piece.
#[test]
fn ca04_support_invert_and_fallback_notes() {
    let mut p = line_through_valve(0.0);
    let node = p.node_by_code("VL-111").unwrap().clone();
    assert_eq!(
        drawing_notes(&p, &node, &ReglasValidacion::default()),
        fallback_drawing_notes(&p, &node)
    );

    p = flanged_valve_over_a_deep_invert();
    for mouth in &mut p.elementos.get_mut(VALVE).unwrap().connections {
        mouth.dn_mm = Some(200);
    }
    let notes = valve_notes(&p, &ReglasValidacion::default());
    assert!(
        notes.iter().any(|n| n.contains("sobre su apoyo")),
        "{notes:?}"
    );
    p.elementos.get_mut(VALVE).unwrap().support = None;
    let notes = valve_notes(&p, &ReglasValidacion::default());
    assert!(
        notes.iter().any(|n| n.contains("solera del nodo")),
        "{notes:?}"
    );
}
