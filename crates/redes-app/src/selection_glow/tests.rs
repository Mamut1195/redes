use super::*;
use redes_core::api::validar::{Hallazgo, Informe};
use rune::{Env, Runtime};

fn finding(severidad: Severidad, code: &str) -> Hallazgo {
    Hallazgo {
        regla: "profundidad_pozo".into(),
        severidad,
        objetos: vec![code.into()],
        medido: None,
        umbral: None,
        unidad: String::new(),
        mensaje: String::new(),
        falta: None,
        ubicacion: None,
        abscisa: None,
        threshold_source: String::new(),
    }
}

/// The demo chain with `code` selected and the camera on it, as `--seleccion` leaves it.
fn selected(code: &str) -> State {
    let mut st = State::open(redes_core::api::demos::cadena().unwrap(), None, None);
    let args: Vec<String> = ["--seleccion", code]
        .iter()
        .map(|s| s.to_string())
        .collect();
    crate::snapshot_scenes::select_requested(&mut st, &args).unwrap();
    assert_eq!(st.sel.as_deref(), Some(code));
    st
}

#[test]
fn the_light_takes_the_gravest_finding_of_the_selected_object() {
    let mut st = selected("PZ-302");
    assert_eq!(tone(&st), Tone::Selection);
    let report = |hallazgos| Informe {
        hallazgos,
        resumen: Vec::new(),
    };
    st.validacion.informe = Some(report(vec![finding(Severidad::Grave, "PZ-303")]));
    assert_eq!(tone(&st), Tone::Selection, "another object's finding");
    st.validacion.informe = Some(report(vec![
        finding(Severidad::Informativo, "PZ-302"),
        finding(Severidad::Aviso, "PZ-302"),
    ]));
    assert_eq!(tone(&st), Tone::Warning);
    st.validacion.informe = Some(report(vec![
        finding(Severidad::Aviso, "PZ-302"),
        finding(Severidad::Grave, "PZ-302"),
    ]));
    assert_eq!(tone(&st), Tone::Severe);
    st.sel = None;
    assert_eq!(tone(&st), Tone::Selection);
}

/// F18-20: the middle of CL-307 lies off the view of its finding; its glow goes on the ring.
#[test]
fn a_long_pipe_glows_at_its_finding_s_ring() {
    let mut st = State::open(redes_core::api::demos::cadena().unwrap(), None, None);
    let capture: Vec<String> = [
        "--scene",
        "validar",
        "--objeto",
        "CL-307",
        "--seleccion",
        "CL-307",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    crate::validacion::escena(&mut st, &crate::validacion::Shot::from_args(&capture));
    crate::snapshot_scenes::select_requested(&mut st, &capture).unwrap();
    let ring = crate::validacion::marker_centre(&st).expect("the ring is drawn");
    assert_eq!(on_canvas(&st), Some(ring));
    assert_eq!(tone(&st), Tone::Warning, "its finding is a warning");
}

#[test]
fn a_pipe_s_light_hangs_halfway_along_it_in_plan() {
    let path = [
        P3::new(0.0, 0.0, 10.0),
        P3::new(30.0, 0.0, 9.0),
        P3::new(30.0, 10.0, 8.0),
    ];
    let m = middle_of(&path).expect("a middle");
    assert_eq!([m.x, m.y], [20.0, 0.0]);
    assert!((m.z - (10.0 - 2.0 / 3.0)).abs() < 1e-9);
    assert_eq!(middle_of(&path[..1]), Some(path[0]));
    assert_eq!(middle_of(&[]), None);
}

/// F18-20: the selection glows on the view, and the frame's warm light hangs over the glow's
/// middle in device pixels.
#[test]
fn the_selection_glows_on_the_view_and_the_light_hangs_over_it() {
    let st = selected("PZ-302");
    let [x, y] = on_canvas(&st).expect("the selection is in the clear part of the view");
    assert_eq!(glow(&st).len(), 2, "halo and ring");
    let mut nothing = selected("PZ-302");
    nothing.sel = None;
    assert!(glow(&nothing).is_empty());

    let mut rt = Runtime::new(
        st,
        crate::view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    let (view, _) = rt.presented(crate::VIEW_KEY).expect("the view");
    let lamp = lamp(&rt, 2.0).expect("the glow is laid out");
    assert_eq!(lamp.tone, Tone::Selection);
    let (cx, cy) = (view[0] + x, view[1] + y);
    assert!(
        (lamp.at[0] - cx * 2.0).abs() < 2.0 && (lamp.at[1] - cy * 2.0).abs() < 2.0,
        "light at {:?}, selection at ({cx}, {cy}) points",
        lamp.at
    );
}
