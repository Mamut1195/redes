use super::*;
use rune::{Env, Runtime};

fn runtime_on(code: &str) -> Runtime<State> {
    let mut st = State::open(api::demos::cadena().unwrap(), None, None);
    st.sel = Some(code.to_string());
    st.rebuild();
    let mut rt = Runtime::new(
        st,
        crate::view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0);
}

fn title(rt: &Runtime<State>) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("perfil-titulo"))
        .and_then(|e| e.text)
        .unwrap_or_default()
}

/// F18-18: with PZ-302 selected the strip under the view draws the collector PZ-301 → DS-001
/// with PZ-302 marked where it is along it. The prototype ended it at a CR-001 the chain does
/// not have.
#[test]
fn the_profile_of_the_selection_is_always_under_the_view() {
    let rt = runtime_on("PZ-302");
    assert_eq!(title(&rt), "Colector PZ-301 → DS-001");
    let pf = rt.state.profile.profile().expect("a profile");
    assert!(pf.pozos.iter().any(|p| p.codigo == "PZ-302"));
    let (marked, _) = rt.find("perfil-seleccion").expect("the selection marked");
    let (manhole, _) = rt
        .find(&manhole_key("PZ-302"))
        .expect("PZ-302 in the profile");
    assert!((marked - manhole).abs() < 1.0, "{marked} against {manhole}");
    let (strip, _) = rt.presented(KEY).expect("the strip");
    let (view, _) = rt.presented(crate::VIEW_KEY).expect("the view");
    assert!(strip[1] >= view[1] + view[3] - 0.5, "under the view");
}

/// F18-18: a click on a pipe of the profile selects it, and the profile stays the same run.
#[test]
fn a_click_on_the_profile_selects() {
    let mut rt = runtime_on("PZ-302");
    press(&mut rt, &link_key("CL-307"));
    assert_eq!(rt.state.sel.as_deref(), Some("CL-307"));
    assert_eq!(title(&rt), "Colector PZ-301 → DS-001");
    assert!(
        rt.find("perfil-seleccion").is_none(),
        "no manhole marked now"
    );
}

/// F18-18: what the last validation found failing is marked, and named in the legend.
#[test]
fn the_findings_are_marked_in_the_profile() {
    let mut rt = runtime_on("PZ-302");
    assert!(rt.find("perfil-leyenda-hallazgo").is_none());
    rt.update(|s, _| s.validar());
    rt.frame(1.0);
    assert!(crate::network_tree::failing_codes(&rt.state).contains("CL-307"));
    assert!(rt.find("perfil-leyenda-hallazgo").is_some());
}

/// F18-18: folded, the strip keeps its header and the view takes the rest; it opens again.
#[test]
fn the_profile_folds_and_the_view_grows() {
    let mut rt = runtime_on("PZ-302");
    let (open_view, _) = rt.presented(crate::VIEW_KEY).expect("the view");
    press(&mut rt, FOLD_KEY);
    assert!(rt.state.profile.folded);
    assert!(rt.find("perfil-dibujo").is_none(), "only the header");
    let (folded_view, _) = rt.presented(crate::VIEW_KEY).expect("the view");
    assert!(
        (folded_view[3] - open_view[3] - (OPEN_H - FOLDED_H)).abs() < 1.0,
        "{folded_view:?} against {open_view:?}"
    );
    press(&mut rt, FOLD_KEY);
    assert!(rt.find("perfil-dibujo").is_some());
}

/// Without a selection, or with one outside any run, the strip says so and draws nothing.
#[test]
fn without_a_run_the_strip_says_why() {
    let mut st = State::open(api::demos::cadena().unwrap(), None, None);
    st.rebuild();
    assert!(st.profile.profile().is_none());
    st.sel = Some("CL-307".into());
    st.rebuild();
    assert!(st.profile.profile().is_some());
    st.sel = None;
    st.rebuild();
    assert!(st.profile.profile().is_none());
}
