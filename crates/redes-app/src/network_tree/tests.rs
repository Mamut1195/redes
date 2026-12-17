use super::*;
use redes_core::api;
use rune::{Env, Runtime};
use std::time::Instant;

fn runtime(st: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        st,
        crate::view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    settle(&mut rt);
    rt
}

/// Frames with the window's poll, which follows the selection in the tree.
fn settle(rt: &mut Runtime<State>) {
    for _ in 0..4 {
        rt.update(|s, tx| {
            s.follow_selection_in_tree(tx);
        });
        rt.frame(1.0 / 60.0);
    }
    rt.frame(1.0);
}

fn chain() -> State {
    State::open(api::demos::cadena().unwrap(), None, None)
}

/// Scrolls the tree to the row of `key`, as the user would, and clicks it.
fn click(rt: &mut Runtime<State>, key: &str) {
    let wanted = key.to_string();
    rt.update(move |_, tx| tx.scroll_into_view(wanted));
    settle(rt);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    settle(rt);
}

fn count_of(model: &TreeModel<Entry>, id: &str) -> usize {
    match model.get(id) {
        Some(Entry::Network { count, .. } | Entry::Family { count, .. }) => *count,
        _ => panic!("{id} is a network or a family"),
    }
}

/// F18-15: every object of the chain is in the tree, under its network and its family, and each
/// network and family says how many it holds.
#[test]
fn the_tree_holds_every_object_under_its_network_and_family() {
    let st = chain();
    let model = &st.tree.model;
    let networks: Vec<&str> = model.children(None).collect();
    assert_eq!(
        networks,
        [
            "red-capa-agua",
            "red-capa-alcantarillado",
            "red-capa-comunes"
        ]
    );
    let mut objects = 0;
    for network in &networks {
        let families: Vec<&str> = model.children(Some(network)).collect();
        let in_families: usize = families.iter().map(|f| count_of(model, f)).sum();
        assert_eq!(count_of(model, network), in_families, "{network}");
        for family in families {
            let codes: Vec<&str> = model.children(Some(family)).collect();
            assert_eq!(codes.len(), count_of(model, family), "{family}");
            objects += codes.len();
        }
    }
    assert_eq!(objects, st.project.count());
    assert_eq!(model.parent("PZ-302"), Some("familia-saneamiento.pozo"));
    assert!(model.is_expanded("red-capa-alcantarillado"));
    assert!(!model.is_expanded("familia-saneamiento.pozo"));
}

/// Paridad CLI–app (ticket 02, D-1 (a)): the network the core names for each object of the chain,
/// `agua`, `saneamiento` or `comun`, is the layer the tree puts it under.
#[test]
fn the_network_the_core_names_is_the_layer_of_the_tree() {
    let st = chain();
    let model = &st.tree.model;
    let nodes = st.project.nodes.iter().filter(|n| !n.deleted);
    let links = st.project.links.iter().filter(|l| !l.deleted);
    let objects = nodes
        .map(|n| (&n.code, &n.family))
        .chain(links.map(|l| (&l.code, &l.family)));
    let mut by_name: BTreeMap<&str, usize> = BTreeMap::new();
    for (code, family) in objects {
        let name = NetworkLayer::of(family).key();
        let named = NetworkLayer::from_key(name).expect("a layer of the tree");
        let in_tree = model.parent(code).and_then(|f| model.parent(f));
        assert_eq!(in_tree, Some(network_id(named).as_str()), "{code} ({name})");
        *by_name.entry(name).or_default() += 1;
    }
    assert_eq!(
        by_name.keys().copied().collect::<Vec<_>>(),
        ["agua", "comun", "saneamiento"]
    );
}

/// F18-15: an object's row wears its review state, and a triangle once a validation finds it
/// failing; approving it changes its colour without closing what was open.
#[test]
fn a_row_wears_its_state_and_the_failures_of_the_last_validation() {
    let mut st = chain();
    let failing = |st: &State, code: &str| match st.tree.model.get(code) {
        Some(Entry::Object { failing, .. }) => *failing,
        _ => panic!("{code} is an object"),
    };
    assert!(!failing(&st, "CL-307"));
    st.validar();
    st.refresh_tree();
    assert!(failing(&st, "CL-307"), "CL-307 fails its cover");
    assert!(!failing(&st, "PZ-302"));
    st.tree.model.set_expanded("familia-saneamiento.pozo", true);
    st.aprobar("PZ-302");
    st.refresh_tree();
    assert!(matches!(
        st.tree.model.get("PZ-302"),
        Some(Entry::Object {
            state: EstadoObjeto::Aprobado,
            ..
        })
    ));
    assert!(st.tree.model.is_expanded("familia-saneamiento.pozo"));
    assert!(
        failing(&st, "CL-307"),
        "the findings stay with the new tree"
    );
}

/// The drawn rect of the element keyed `key`.
fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
    rt.presented(key).unwrap_or_else(|| panic!("{key} drawn")).0
}

/// F18-15: choosing a row selects the object and frames it as the search does; an object
/// selected elsewhere is revealed, its family opened, its row whole in view and no row cut at the
/// top of the tree.
#[test]
fn the_selection_goes_from_the_tree_to_the_view_and_back() {
    let mut rt = runtime(chain());
    click(&mut rt, "familia-saneamiento.pozo");
    assert!(rt.state.tree.model.is_expanded("familia-saneamiento.pozo"));
    assert_eq!(rt.state.sel, None, "a family is not an object");
    click(&mut rt, "PZ-202");
    assert_eq!(rt.state.sel.as_deref(), Some("PZ-202"));
    assert!(
        rt.state.opts.foco.is_some(),
        "framed for review, as a search result"
    );

    rt.update(|s, _| s.choose_search_result("TB-012"));
    settle(&mut rt);
    let model = &rt.state.tree.model;
    assert!(model.is_selected("TB-012"));
    assert!(!model.is_selected("PZ-202"));
    let site = rect(&rt, "red-sitio");
    let row = rect(&rt, "TB-012");
    assert!(
        row[1] >= site[1] - 0.5 && row[1] + row[3] <= site[1] + site[3] + 0.5,
        "TB-012 at {row:?} inside the tree at {site:?}"
    );
    let first_shown = (0..model.visible_len())
        .filter_map(|i| model.visible_id(i))
        .filter_map(|id| rt.presented(id).map(|(r, _)| r))
        .filter(|r| r[1] + r[3] > site[1] + 0.5 && r[1] < site[1] + site[3])
        .map(|r| r[1])
        .fold(f32::MAX, f32::min);
    assert!(
        (first_shown - site[1]).abs() < 0.5,
        "the top row starts at the tree's top: {first_shown} against {}",
        site[1]
    );
}

fn shown_in_the_tree(rt: &Runtime<State>, key: &str) -> bool {
    let site = rect(rt, "red-sitio");
    rt.presented(key)
        .is_some_and(|(r, _)| r[1] >= site[1] - 0.5 && r[1] + r[3] <= site[1] + site[3] + 0.5)
}

/// F18-15b: an object selected elsewhere is revealed with its family (and its network, when they
/// fit) still in view above it: PZ-302 was the last row, under a list of codes without a name.
/// Fourteenth of its family, it goes in the middle with its network and family pinned over it.
#[test]
fn a_revealed_object_keeps_its_family_in_view() {
    let mut rt = runtime(chain());
    rt.update(|s, _| s.sel = Some("PZ-201".into()));
    settle(&mut rt);
    assert!(shown_in_the_tree(&rt, "PZ-201"), "the object in view");
    assert!(shown_in_the_tree(&rt, "familia-saneamiento.pozo"));
    assert!(rt.find("arbol-ruta").is_none(), "nothing to pin");

    rt.update(|s, _| s.sel = Some("PZ-302".into()));
    settle(&mut rt);
    for code in ["PZ-301", "PZ-302", "PZ-303"] {
        assert!(shown_in_the_tree(&rt, code), "{code} around the middle");
    }
    let path = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("arbol-ruta"))
        .and_then(|e| e.text)
        .expect("its network and family pinned over the tree");
    assert_eq!(path, "Alcantarillado › Pozo");
}

/// F18-15c: a capture with `--seleccion` shows the object's row on its first frame, whose poll
/// only scrolls: the family opened on that poll and the scroll waited for a frame `--snap` never
/// drew.
#[test]
fn a_capture_shows_the_revealed_row_on_its_first_frame() {
    let mut st = chain();
    let args: Vec<String> = ["--snap", "x.png", "--seleccion", "PZ-302"]
        .iter()
        .map(|a| a.to_string())
        .collect();
    crate::snapshot_scenes::select_requested(&mut st, &args).unwrap();
    let mut rt = Runtime::new(
        st,
        crate::view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.update(|s, tx| {
        s.follow_selection_in_tree(tx);
    });
    rt.frame(0.0);
    assert!(
        shown_in_the_tree(&rt, "PZ-302"),
        "the row on the first frame"
    );
}

#[test]
fn the_reveal_shows_the_network_then_the_family_then_the_object_in_the_middle() {
    let room = 8.0 * ROW_H;
    assert_eq!(
        reveal_top(3, 5, 9, room),
        3,
        "network, family and object fit"
    );
    assert_eq!(
        reveal_top(3, 5, 12, room),
        5,
        "the family and the object fit"
    );
    assert_eq!(reveal_top(3, 5, 40, room), 37, "the object in the middle");
}

/// The project of the 20k-link bench (`redes-app --banco-terreno`), without terrain.
fn bench_network() -> State {
    let plan = api::demos::bench_network_plan(20_000);
    let mut p = Project::new("Banco 20k", api::demos::SITE_CRS);
    let sources = api::FuentesMemoria::new().con("red-20k.json", plan);
    api::aplicar_con(
        &mut p,
        api::Comando::ImportarPlan {
            archivo: api::ImportedFile::at("red-20k.json"),
            crs: Default::default(),
            sin_terrazas: false,
        },
        &sources,
    )
    .unwrap();
    State::open(p, None, None)
}

/// F18-15: with the 20k links of the bench the tree is built once per change of the project and
/// draws only the rows on screen. The figures go to the test's output (docs/21).
#[test]
fn the_tree_of_twenty_thousand_links_stays_fluid() {
    let mut st = bench_network();
    let objects = st.project.count();
    assert!(objects > 20_000, "{objects} objects");
    st.tree.built_from = None;
    let t0 = Instant::now();
    st.refresh_tree();
    let build_ms = t0.elapsed().as_secs_f64() * 1e3;
    let model = &st.tree.model;
    let networks: Vec<&str> = model.children(None).collect();
    let families: usize = networks
        .iter()
        .map(|n| model.children(Some(n)).count())
        .sum();
    assert_eq!(
        model.len(),
        objects + networks.len() + families,
        "objects, networks and families"
    );
    let first = st.project.links[st.project.links.len() / 4].code.clone();
    let code = st.project.links[st.project.links.len() / 2].code.clone();
    st.sel = Some(first.clone());
    let mut rt = runtime(st);
    assert!(rt.state.tree.model.is_selected(&first));
    let t0 = Instant::now();
    let chosen = code.clone();
    rt.update(move |s, tx| {
        s.sel = Some(chosen);
        s.follow_selection_in_tree(tx);
    });
    rt.frame(1.0 / 60.0);
    let frame_ms = t0.elapsed().as_secs_f64() * 1e3;
    rt.update(|s, tx| {
        s.follow_selection_in_tree(tx);
    });
    rt.frame(1.0 / 60.0);
    assert!(rt.state.tree.model.is_selected(&code));
    assert!(rt.find(&code).is_some(), "the selected row is drawn");
    let rows_drawn = (0..rt.state.tree.model.visible_len())
        .filter_map(|i| rt.state.tree.model.visible_id(i))
        .filter(|id| rt.presented(id).is_some())
        .count();
    eprintln!(
        "árbol 20k: {objects} objetos, armado {build_ms:.1} ms, cuadro {frame_ms:.1} ms, {rows_drawn} filas dibujadas"
    );
    assert!(rows_drawn < 60, "{rows_drawn} rows drawn of {objects}");
    assert!(build_ms < 5_000.0, "built in {build_ms:.0} ms");
}
