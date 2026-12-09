use super::*;
use redes_core::api::escena::pase3d::{GPU_BUDGET, Scene as Scene3d};
use redes_core::api::{self, Comando};
use rune::{Env, Mods, Runtime};

fn chain() -> State {
    State::open(api::demos::cadena().unwrap(), None, None)
}

fn window(st: State) -> Runtime<State> {
    let spec = crate::app_spec();
    let mut rt = Runtime::new(
        st,
        spec.view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.on_key = spec.on_key;
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(1.0 / 60.0);
}

fn ctrl() -> Mods {
    Mods {
        ctrl: true,
        cmd: true,
        ..Mods::default()
    }
}

fn codes(hits: &[Hit]) -> Vec<&str> {
    hits.iter().map(|h| h.code.as_str()).collect()
}

/// Two manholes and a pipe of the chain under a remark.
fn chain_with_remarks() -> (State, Vec<String>) {
    let mut st = chain();
    let manholes = st
        .project
        .nodes
        .iter()
        .filter(|n| Family::Manhole.is(&n.family))
        .map(|n| n.code.clone());
    let pipe = st.project.links.iter().map(|l| l.code.clone());
    let observed: Vec<String> = manholes.take(2).chain(pipe.take(1)).collect();
    for code in &observed {
        st.apply(Comando::Observar {
            codigo: code.clone(),
            texto: "revisar".into(),
            ubicacion: None,
        })
        .unwrap();
    }
    (st, observed)
}

#[test]
fn a_code_prefix_lists_the_codes_that_start_with_it_in_natural_order() {
    let st = chain();
    let hits = search(&st.project, "PZ-2");
    let found = codes(&hits);
    assert!(found.contains(&"PZ-203"), "{found:?}");
    assert!(found.iter().all(|c| c.starts_with("PZ-2")), "{found:?}");
    let mut sorted = found.clone();
    sorted.sort_by(|a, b| rune_kit::natural_cmp(a, b));
    assert_eq!(found, sorted);
    assert_eq!(codes(&search(&st.project, "pz-2")), found, "any case");
    assert!(search(&st.project, "ZZ-9").is_empty());
}

#[test]
fn a_family_name_lists_its_objects_after_the_codes() {
    let st = chain();
    let hits = search(&st.project, "pozo");
    assert!(!hits.is_empty());
    assert!(hits.iter().all(|h| h.family_label == "Pozo"), "{hits:?}");
    let manholes = st
        .project
        .nodes
        .iter()
        .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
        .count();
    assert_eq!(hits.len(), manholes.min(MAX_RESULTS));
    let water = search(&st.project, "agua");
    assert!(!water.is_empty());
    assert!(
        water
            .iter()
            .all(|h| h.network == "Agua potable" || h.family_label.to_lowercase().contains("agua"))
    );
}

#[test]
fn the_list_never_passes_its_cap() {
    let st = State::open(api::demos::ciudad().unwrap(), None, None);
    assert!(st.project.count() > MAX_RESULTS);
    assert_eq!(search(&st.project, "").len(), MAX_RESULTS);
}

/// `Ctrl K` opens the search, typing filters it and Enter selects the first result and frames it
/// with the review view (F18-22): finite distance, the object on the canvas.
#[test]
fn choosing_a_result_selects_it_and_frames_it_for_review() {
    let mut rt = window(chain());
    press(&mut rt, Key::Command('k'), ctrl());
    assert!(rt.state.search.is_open());
    press(&mut rt, Key::Text("PZ-2".into()), Mods::default());
    assert_eq!(rt.state.search.search().text, "PZ-2");
    let first = search(&rt.state.project, "PZ-2")[0].code.clone();
    assert!(
        rt.find(&format!("buscar-option-{first}")).is_some(),
        "the list shows {first}"
    );
    press(&mut rt, Key::Enter, Mods::default());
    assert!(!rt.state.search.is_open());
    assert_eq!(rt.state.sel.as_deref(), Some(first.as_str()));
    let id = rt.state.project.node_by_code(&first).map(|n| n.id);
    assert_eq!(rt.state.opts.foco, id, "framed as Foco frames");
    let d = rt.state.cam.distance;
    assert!(d.is_finite() && d < 1_000.0, "{d}");
    let object = rt.state.object_points(&first);
    crate::review_view::tests::on_canvas(&rt.state, &object).unwrap();
}

/// F18-21c: after choosing with Enter, no control keeps the keyboard (it went to the family
/// picker): the keys go back to the view, and an arrow turns it.
#[test]
fn after_choosing_a_result_the_keys_go_back_to_the_view() {
    let mut rt = window(chain());
    press(&mut rt, Key::Command('k'), ctrl());
    press(&mut rt, Key::Text("PZ-2".into()), Mods::default());
    press(&mut rt, Key::Enter, Mods::default());
    for _ in 0..30 {
        rt.frame(1.0 / 60.0);
    }
    let focused: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|e| e.focused)
        .map(|e| e.key.unwrap_or(e.path))
        .collect();
    assert!(focused.is_empty(), "focus stayed on {focused:?}");
    let azimuth = rt.state.cam.azimuth;
    press(&mut rt, Key::Right, Mods::default());
    assert_ne!(rt.state.cam.azimuth, azimuth, "the arrow reached the view");
}

#[test]
fn escape_closes_the_search_and_ctrl_k_toggles_it() {
    let mut rt = window(chain());
    press(&mut rt, Key::Text("k".into()), ctrl());
    assert!(rt.state.search.is_open());
    press(&mut rt, Key::Escape, Mods::default());
    assert!(!rt.state.search.is_open());
    press(&mut rt, Key::Command('k'), ctrl());
    press(&mut rt, Key::Command('k'), ctrl());
    assert!(!rt.state.search.is_open());
    let before = rt.state.sel.clone();
    press(&mut rt, Key::Text("k".into()), Mods::default());
    assert!(!rt.state.search.is_open(), "a plain k is not the chord");
    assert_eq!(rt.state.sel, before);
}

/// The «observados» filter leaves only the observed objects in the painter's scene and in the 3D
/// pass, and the legend says so.
#[test]
fn the_observed_filter_leaves_only_those_in_view() {
    let (mut st, observed) = chain_with_remarks();
    let all_prims = st.scene.prims.len();
    st.set_filter(ReviewFilter {
        state: Some(EstadoObjeto::Observado),
        family: None,
    });
    assert!(st.scene.prims.len() < all_prims);
    assert!(
        st.scene.etiquetas.iter().all(|e| observed
            .iter()
            .any(|c| e.texto.starts_with(&format!("{c} ")))),
        "{:?}",
        st.scene
            .etiquetas
            .iter()
            .map(|e| &e.texto)
            .collect::<Vec<_>>()
    );
    assert_eq!(shown_count(&st.project, st.layers.filter).0, observed.len());
    let gpu_objects = |layers| {
        let mut pieces = Default::default();
        Scene3d::build(&st.project, layers, &[], &mut pieces, GPU_BUDGET)
            .objects
            .len()
    };
    let observed_nodes = 2;
    assert_eq!(gpu_objects(st.layers), observed_nodes);
    assert!(gpu_objects(Default::default()) > observed_nodes);
    let rt = window(st);
    let legend = rt.find("leyenda-filtro");
    assert!(legend.is_some(), "the legend says the filter is on");
}

/// F18-21b: turning a filter on frames what it leaves in view, closer than the whole network, and
/// «Encuadrar» with a filter on does the same; without a filter it frames the whole network.
#[test]
fn a_filter_frames_what_it_leaves_in_view() {
    let (st, observed) = chain_with_remarks();
    let mut rt = window(st);
    // «Encuadrar» is on the «Vista» tab: open it first, so the canvas the framing fills is the one
    // the button frames in.
    crate::ribbon::testing::find(&mut rt, "btn-encuadrar").expect("the Encuadrar button");
    rt.state.fit();
    let whole = rt.state.cam.distance;
    rt.state.set_filter(ReviewFilter {
        state: Some(EstadoObjeto::Observado),
        family: None,
    });
    let framed = rt.state.cam.distance;
    assert!(framed < whole * 0.8, "{framed} m against {whole} m");
    let in_view = |st: &mut State| {
        for code in &observed {
            let points = st.object_points(code);
            crate::review_view::tests::on_canvas(st, &points)
                .unwrap_or_else(|e| panic!("{code}: {e}"));
        }
    };
    in_view(&mut rt.state);
    rt.state.cam.target = [0.0; 3];
    rt.state.cam.distance = whole * 3.0;
    let (x, y) =
        crate::ribbon::testing::find(&mut rt, "btn-encuadrar").expect("the Encuadrar button");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!((rt.state.cam.distance - framed).abs() < 1e-6 * framed);
    in_view(&mut rt.state);
    rt.state.set_filter(ReviewFilter::default());
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!((rt.state.cam.distance - whole).abs() < 1e-6 * whole);
}

/// F18-21b: what a filter leaves in view is named however far it is, by the painter and by the
/// 3D pass: two observed manholes 1.7 km apart were pixels without a name.
#[test]
fn what_a_filter_leaves_is_named_from_afar() {
    let (mut st, observed) = chain_with_remarks();
    st.set_filter(ReviewFilter {
        state: Some(EstadoObjeto::Observado),
        family: None,
    });
    st.cam.distance = 5_000.0;
    st.rebuild();
    let gpu = api::escena::etiquetas(&st.project, &st.cam, st.layers, None);
    let manholes: Vec<&String> = observed
        .iter()
        .filter(|c| st.project.node_by_code(c).is_some())
        .collect();
    assert_eq!(manholes.len(), 2);
    for code in manholes {
        let named = |labels: &[api::escena::Etiqueta]| {
            labels
                .iter()
                .any(|e| e.texto.starts_with(&format!("{code} ")))
        };
        assert!(named(&st.scene.etiquetas), "{code} by the painter");
        assert!(named(&gpu), "{code} by the 3D pass");
    }
}

/// A click on an object the filter hides selects nothing; choosing it in the search takes the
/// filter off so it is seen.
#[test]
fn a_hidden_object_is_not_picked_and_choosing_it_takes_the_filter_off() {
    let (mut st, observed) = chain_with_remarks();
    let hidden = st
        .project
        .nodes
        .iter()
        .find(|n| !observed.contains(&n.code))
        .map(|n| n.code.clone())
        .unwrap();
    st.set_filter(ReviewFilter {
        state: Some(EstadoObjeto::Observado),
        family: None,
    });
    assert!(!st.filter_admits(&hidden));
    assert!(st.filter_admits(&observed[0]));
    st.choose_search_result(&hidden);
    assert!(!st.layers.filter.is_active());
    assert_eq!(st.sel.as_deref(), Some(hidden.as_str()));
    assert!(st.aviso.as_deref().unwrap_or("").contains("Filtro quitado"));
}

#[test]
fn a_family_filter_keeps_that_family_only() {
    let mut st = chain();
    st.set_filter(ReviewFilter {
        state: None,
        family: Some(Family::Manhole),
    });
    let manholes = st
        .project
        .nodes
        .iter()
        .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
        .count();
    assert_eq!(shown_count(&st.project, st.layers.filter).0, manholes);
    assert!(
        families_present(&st.project)
            .iter()
            .any(|(f, n)| *f == Family::Manhole && *n == manholes)
    );
    assert_eq!(filter_text(st.layers.filter), "Pozo");
}

#[test]
fn the_filter_options_of_a_capture_are_read_and_checked() {
    let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    let filter = filter_from_args(&args(&[
        "--filtro-estado",
        "observado",
        "--filtro-familia",
        "saneamiento.pozo",
    ]))
    .unwrap();
    assert_eq!(filter.state, Some(EstadoObjeto::Observado));
    assert_eq!(filter.family, Some(Family::Manhole));
    assert!(
        !filter_from_args(&args(&["--snap", "x.png"]))
            .unwrap()
            .is_active()
    );
    let err = filter_from_args(&args(&["--filtro-estado", "listo"])).unwrap_err();
    assert!(err.contains("pendiente, aprobado u observado"), "{err}");
    let err = filter_from_args(&args(&["--filtro-familia", "nada"])).unwrap_err();
    assert!(err.contains("no es una familia"), "{err}");
    let err = filter_from_args(&args(&["--filtro-estado"])).unwrap_err();
    assert!(err.contains("necesita un valor"), "{err}");
}

#[test]
fn the_nodes_chip_hides_the_nodes() {
    let mut rt = window(chain());
    let prims = rt.state.scene.prims.len();
    let (x, y) = crate::ribbon::testing::find(&mut rt, "btn-nodos").expect("the Nodos chip");
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    assert!(!rt.state.layers.nodos);
    assert_eq!(rt.state.scene.etiquetas.len(), 0);
    assert!(rt.state.scene.prims.len() < prims);
}
