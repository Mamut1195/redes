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

fn shown(rt: &Runtime<State>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_else(|| panic!("{key} shown"))
}

/// F18-18d: the title says the same vertical exaggeration open and folded: it said ×3 open and
/// ×10 folded.
#[test]
fn the_exaggeration_is_the_same_open_and_folded() {
    let mut rt = runtime_on("PZ-302");
    let open = shown(&rt, EXAGGERATION_KEY);
    press(&mut rt, FOLD_KEY);
    assert!(rt.state.profile.folded);
    assert_eq!(shown(&rt, EXAGGERATION_KEY), open);
}

/// F18-18d: at 1280 × 800 the summary is cut short, and the scale was at its end; now it reads
/// whole, inside the strip, ahead of the cut.
#[test]
fn the_exaggeration_reads_whole_at_1280() {
    let rt = runtime_on("PZ-302");
    assert!(shown(&rt, EXAGGERATION_KEY).starts_with("vertical ×"));
    let [ex, _, ew, _] = rt.presented(EXAGGERATION_KEY).expect("the scale drawn").0;
    let [sx, _, _, _] = rt.presented(SUMMARY_KEY).expect("the summary drawn").0;
    assert!(
        ew > 40.0 && ex + ew <= sx,
        "scale {ex}+{ew}, summary at {sx}"
    );
}

/// F18-18e: the selected pipe reads apart from the failing ones around it: a band over its run
/// and its code over it, not only the accent the amber glow drowned.
#[test]
fn the_selected_pipe_reads_apart_from_the_findings() {
    let mut rt = runtime_on("CL-307");
    rt.update(|s, _| s.validar());
    rt.frame(1.0);
    assert!(crate::network_tree::failing_codes(&rt.state).contains("CL-307"));
    let (run, _) = rt
        .presented(&link_key("CL-307"))
        .expect("CL-307 in the profile");
    let (band, _) = rt.presented(SELECTED_BAND_KEY).expect("the band");
    assert!(
        (band[0] - run[0]).abs() < 0.5 && (band[2] - run[2]).abs() < 0.5,
        "the band over the run: {band:?} against {run:?}"
    );
    let (chip, _) = rt.find(SELECTED_LINK_KEY).expect("the code over it");
    assert!((run[0]..=run[0] + run[2]).contains(&chip));
    let failing_and_shown: Vec<String> = crate::network_tree::failing_codes(&rt.state)
        .into_iter()
        .filter(|c| c != "CL-307" && rt.find(&link_key(c)).is_some())
        .collect();
    assert!(!failing_and_shown.is_empty(), "other failing pipes around");
    assert_eq!(
        rt.elements()
            .into_iter()
            .filter(|e| e.key.as_deref() == Some(SELECTED_BAND_KEY))
            .count(),
        1,
        "only the selection has a band"
    );
}

/// F18-18c: the table of the run's manholes and pipes drops from the strip's header.
#[test]
fn the_table_of_the_profile_drops_from_its_header() {
    let mut rt = runtime_on("PZ-302");
    assert!(
        rt.find(&crate::profile_table::manhole_row_key("PZ-302"))
            .is_none()
    );
    press(&mut rt, crate::profile_table::KEY);
    let pf = rt.state.profile.profile().expect("a profile");
    let pozos: Vec<String> = pf.pozos.iter().map(|p| p.codigo.clone()).collect();
    let tramos: Vec<String> = pf.tramos.iter().map(|t| t.codigo.clone()).collect();
    let keys: Vec<String> = rt.elements().into_iter().filter_map(|e| e.key).collect();
    for code in &pozos {
        let key = crate::profile_table::manhole_row_key(code);
        assert!(keys.contains(&key), "{key}");
    }
    for code in &tramos {
        let key = crate::profile_table::link_row_key(code);
        assert!(keys.contains(&key), "{key}");
    }
}

/// F18-18c: the table fits its drop; at 470 wide it ran past the popover's 320 and its last
/// columns lay over the card, and unbounded its rows ran down over the profile instead of
/// scrolling.
#[test]
fn the_table_of_the_profile_fits_inside_its_drop() {
    let mut rt = runtime_on("PZ-302");
    press(&mut rt, crate::profile_table::KEY);
    let content = format!("{}-content", crate::profile_table::PANEL_KEY);
    let [px, py, pw, ph] = rt.presented(&content).expect("the drop").0;
    let [tx, ty, tw, th] = rt
        .presented(crate::profile_table::BODY_KEY)
        .expect("the table")
        .0;
    assert!(
        tx >= px && tx + tw <= px + pw + 0.5,
        "table {tx}+{tw} out of the drop {px}+{pw}"
    );
    assert!(
        ty >= py && ty + th <= py + ph + 0.5,
        "table {ty}+{th} out of the drop {py}+{ph}"
    );
    assert!(th > 200.0, "the table shows its rows, {th} tall");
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
