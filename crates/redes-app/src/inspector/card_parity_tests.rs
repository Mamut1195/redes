//! «Paridad CLI–app», ticket 04: the card `redes objeto ver` publishes (`api::inspector::
//! object_card`) says, row by row, what the inspector shows under the same key. Each row's text
//! is compared with the text under its key in the accessibility tree `--tree` writes, on the same
//! project: the geometry of a node and of a link, the imported data, the weight, the flume's
//! function, the attributes and what the origin did not bring.

use super::*;
use rune::{Env, Runtime};
use serde_json::Value as Json;
use std::path::PathBuf;

fn repo() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The versioned chain as the app opens it, changed in memory first, with `code` selected.
fn chain_selecting(code: &str, change: impl FnOnce(&mut Project)) -> State {
    let path = repo().join("demo/cadena-completa.redes");
    let mut p = api::abrir(&path).unwrap();
    change(&mut p);
    let mut st = State::open(p, Some(path), None);
    st.sel = Some(code.to_string());
    st.rebuild();
    st
}

fn card_alone(s: &State, _cx: &mut rune::Cx<State>) -> El {
    card(s)
}

fn tree_of(st: State) -> Json {
    let mut rt = Runtime::new(
        st,
        card_alone,
        (1280.0, 6000.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    rt.accessibility_json()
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

/// The text of a keyed element as the inspector wrote it (see `value_keys_tests`): a label is its
/// own name; a row is what follows its label, the number and its unit joined again.
fn written(node: &Json) -> String {
    let mut leaves = Vec::new();
    leaf_names(node, &mut leaves);
    match leaves.as_slice() {
        [only] => only.clone(),
        [_label, values @ ..] => values
            .iter()
            .filter(|v| !v.is_empty())
            .cloned()
            .collect::<Vec<_>>()
            .join(" "),
        [] => String::new(),
    }
}

/// Every row of the card of the selected object is under its key in the inspector, with the
/// same text; returns the card's keys, for the caller to check what it expects among them.
fn assert_card_is_the_inspector(st: State) -> Vec<String> {
    let code = st.sel.clone().unwrap();
    let bib = st.bib.as_ref().map(|(_, b)| &**b);
    let card = api::inspector::object_card(&st.project, bib, &code).expect("the object's card");
    let tree = tree_of(st);
    let mut keys = Vec::new();
    for r in card.sections.iter().flat_map(|s| &s.rows) {
        let shown = find(&tree, &r.key)
            .map(written)
            .unwrap_or_else(|| panic!("{code}: {} is not in the inspector", r.key));
        // The heading «Atributos (N de M declarados)» is painted in capitals.
        let same = if r.key == ATTRIBUTES_SUMMARY {
            shown == r.text.to_uppercase()
        } else {
            shown == r.text
        };
        assert!(
            same,
            "{code} {}: card {:?}, inspector {shown:?}",
            r.key, r.text
        );
        keys.push(r.key.clone());
    }
    keys
}

fn has(keys: &[String], key: &str) -> bool {
    keys.iter().any(|k| k == key)
}

/// CA-01, CA-02: TB-112, its ends, DN, heights, lengths, height reference and fields.
#[test]
fn the_card_of_a_pipe_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("TB-112", |_| {}));
    for key in [
        "inspector-desde",
        "inspector-hasta",
        "inspector-dn",
        "inspector-cota-inicial",
        "inspector-cota-final",
        "longitud-longitud_planta",
        "inspector-longitud-nota",
        "tramo-referencia_z",
        "tramo-vertices",
        ATTRIBUTES_SUMMARY,
    ] {
        assert!(has(&keys, key), "{key} in {keys:?}");
    }
}

/// CA-02: a pipe without its DN nor the reference of its heights: `—` and why it is a line.
#[test]
fn the_card_of_a_pipe_with_missing_data_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("TB-112", |p| {
        let pipe = p.links.iter_mut().find(|l| l.code == "TB-112").unwrap();
        pipe.sin_dato.push("diametro_nominal".into());
        pipe.height_reference = None;
    }));
    assert!(has(&keys, "inspector-dibujo"), "{keys:?}");
    assert!(has(&keys, "procedencia-sin-dato"), "{keys:?}");
}

/// CA-03: a manhole's coordinates, latitude and longitude, elevations, measures and diameter;
/// and VL-111, drawn with its baked piece.
#[test]
fn the_card_of_a_node_is_its_inspector() {
    for code in ["PZ-201", "VL-111"] {
        let keys = assert_card_is_the_inspector(chain_selecting(code, |_| {}));
        for key in [
            "inspector-este",
            "inspector-latitud",
            "inspector-longitud",
            "inspector-cota-solera",
            "inspector-medida-altura",
            "inspector-medida-caja_pieza",
            "inspector-diametro-interior",
        ] {
            assert!(has(&keys, key), "{code}: {key} in {keys:?}");
        }
    }
}

/// CA-08: a flume with imported data, a weight from its declared density, no declared function
/// and a rim the origin did not bring.
#[test]
fn the_card_of_a_flume_with_data_is_its_inspector() {
    let keys = assert_card_is_the_inspector(chain_selecting("AF-001", |p| {
        let flume = p.node_by_code_mut("AF-001").unwrap();
        flume.attrs.remove("funcion");
        flume.sin_dato.push("cota_tapa".into());
        for (key, valor, unidad) in [
            ("volumen_m3", 12.5, "m3"),
            ("densidad", 2.4, "t/m3"),
            ("caudal_diseno", 12.0, "L/s"),
        ] {
            flume.datos.insert(
                key.into(),
                api::Dato {
                    valor,
                    unidad: unidad.into(),
                    fuente: "SWMM (red.inp)".into(),
                },
            );
        }
    }));
    for key in [
        "aforador-funcion",
        "dato-caudal_diseno",
        "inspector-peso",
        "procedencia-sin-dato",
    ] {
        assert!(has(&keys, key), "{key} in {keys:?}");
    }
}
