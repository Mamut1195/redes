//! «Paridad CLI–app», ticket 08: what `objeto lista`, `proyecto info` and `perfil --colector` read
//! of the chain is what the window shows of it: the codes of each network are those the tree puts
//! under that network (CA-18), the layer counts are those of the «Capas» list and the grid nodes
//! those of «de ellos, nodos de malla» (CA-19), and the collector drawn is the profile strip's run
//! for the same selection (CA-20). The binary's own contract is `redes-cli`'s
//! `tests/lista_info_perfil.rs`.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, escena::NetworkLayer};
use rune::{Env, Runtime};
use serde_json::Value as Json;

use crate::cli_equals_app::redes_binary;
use crate::{State, view};

const SEWER_LINK: &str = "CL-303";
const MANHOLE: &str = "PZ-304";

/// The chain demo saved to a scratch folder, and the window opened on it.
fn chain_opened(name: &str) -> (PathBuf, State) {
    let path = crate::scratch::scratch_dir(name).join("cadena.redes");
    api::guardar(&api::demos::cadena().unwrap(), &path).unwrap();
    let st = State::open(api::abrir(&path).unwrap(), Some(path.clone()), None);
    (path, st)
}

/// `redes -p project args…`, which must succeed: its envelope.
fn redes(project: &Path, args: &[&str]) -> Json {
    let out = Command::new(redes_binary())
        .arg("-p")
        .arg(project)
        .args(args)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "redes {args:?}: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

fn runtime(st: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        st,
        view,
        (1280.0, 1400.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    rt
}

/// The text the window writes under `key`.
fn text_under(rt: &Runtime<State>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_else(|| panic!("{key} has a text"))
}

/// The tree's node of each network layer.
fn tree_node(network: NetworkLayer) -> &'static str {
    match network {
        NetworkLayer::Water => "red-capa-agua",
        NetworkLayer::Sewer => "red-capa-alcantarillado",
        NetworkLayer::Shared => "red-capa-comunes",
    }
}

/// CA-18: the codes `objeto lista --red X` lists are, for each network, the objects the app's
/// tree puts under it.
#[test]
fn ca18_the_codes_of_each_network_are_those_of_the_tree() {
    let (path, st) = chain_opened("lista-arbol");
    let model = &st.tree.model;
    for network in NetworkLayer::ALL {
        let in_tree: BTreeSet<String> = model
            .children(Some(tree_node(network)))
            .flat_map(|family| model.children(Some(family)))
            .map(str::to_string)
            .collect();
        let listed = redes(&path, &["objeto", "lista", "--red", network.key()]);
        let listed: BTreeSet<String> = listed["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .map(|i| i["codigo"].as_str().unwrap().to_string())
            .collect();
        assert!(!in_tree.is_empty(), "{}", network.key());
        assert_eq!(listed, in_tree, "{}", network.key());
    }
}

/// CA-19: `capas` says what the «Capas» list counts, and `terreno.nodos_malla` what the inspector
/// writes under «de ellos, nodos de malla» with nothing selected.
#[test]
fn ca19_the_layer_counts_and_the_grid_nodes_are_those_of_the_window() {
    let (path, mut st) = chain_opened("info-capas");
    st.sel = None;
    st.rebuild();
    let rt = runtime(st);
    let data = &redes(&path, &["proyecto", "info"])["data"];
    for (network, key) in [
        (NetworkLayer::Water, "capa-agua-cuenta"),
        (NetworkLayer::Sewer, "capa-alcantarillado-cuenta"),
        (NetworkLayer::Shared, "capa-comunes-cuenta"),
    ] {
        let counted = data["capas"][network.key()].as_u64().unwrap();
        assert_eq!(counted.to_string(), text_under(&rt, key), "{key}");
    }
    let tree = rt.accessibility_json();
    let row = find(&tree, "terreno-nodos-malla").expect("the inspector's grid-node row");
    let mut leaves = Vec::new();
    leaf_names(row, &mut leaves);
    let grid = data["terreno"]["nodos_malla"]
        .as_u64()
        .expect("the chain is on a grid");
    assert!(leaves.contains(&grid.to_string()), "{leaves:?} vs {grid}");
}

fn find<'a>(node: &'a Json, key: &str) -> Option<&'a Json> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

fn leaf_names(node: &Json, out: &mut Vec<String>) {
    let children = node["children"].as_array().map_or(&[][..], Vec::as_slice);
    if children.is_empty() {
        out.push(node["name"].as_str().unwrap_or_default().to_string());
    }
    for c in children {
        leaf_names(c, out);
    }
}

/// CA-20: `perfil --colector` draws, for a link and for a manhole, the links the profile strip
/// shows when that object is selected.
#[test]
fn ca20_the_collector_profile_is_the_strip_s() {
    let (path, mut st) = chain_opened("perfil-tira");
    for code in [SEWER_LINK, MANHOLE] {
        st.sel = Some(code.to_string());
        st.refresh_profile();
        let strip: Vec<String> = st
            .profile
            .profile()
            .unwrap_or_else(|| panic!("the strip shows a profile for {code}"))
            .tramos
            .iter()
            .map(|t| t.codigo.clone())
            .collect();
        let drawn = redes(&path, &["perfil", "--colector", code]);
        let drawn: Vec<String> = drawn["data"]["perfil"]["tramos"]
            .as_array()
            .unwrap()
            .iter()
            .map(|t| t["codigo"].as_str().unwrap().to_string())
            .collect();
        assert!(strip.len() > 1, "{code}: {strip:?}");
        assert_eq!(drawn, strip, "{code}");
    }
}
