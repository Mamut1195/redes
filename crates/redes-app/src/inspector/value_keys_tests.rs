//! «Paridad CLI–app», ticket 03 (CA-24 base, CA-25): every value the inspector shows carries a
//! stable key a `--script`, the `--tree` and the PARIDAD guard find it by, and the text under that
//! key in the accessibility tree (what `--tree` writes) is the one the inspector writes.
//!
//! A row of the geometry paints its number and its unit apart (`split_unit`): the tree holds the
//! row as a keyed group of three labels, and the text is the number and the unit put back
//! together with one space, or the number alone when the unit is empty. Nothing of Rune changes.

use super::*;
use rune::{Env, Runtime};
use serde_json::Value as Json;
use std::path::PathBuf;

const VALVE: &str = "VL-111";

fn repo() -> PathBuf {
    std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// The versioned chain as the app opens it (its library too, for the baked piece), with two
/// review changes of VL-111 in its journal, and `code` selected or nothing. Nothing is written.
fn chain_selecting(code: Option<&str>) -> State {
    chain_changed_selecting(code, |_| {})
}

/// [`chain_selecting`] with the project changed in memory first.
fn chain_changed_selecting(code: Option<&str>, change: impl FnOnce(&mut Project)) -> State {
    let path = repo().join("demo/cadena-completa.redes");
    let mut p = api::abrir(&path).unwrap();
    change(&mut p);
    p.commit(api::Comando::AprobarObjeto {
        codigo: VALVE.into(),
        cerrar_todas: None,
    });
    p.commit(api::Comando::ReabrirObjeto {
        codigo: VALVE.into(),
    });
    let mut st = State::open(p, Some(path), None);
    st.sel = code.map(str::to_string);
    st.rebuild();
    st
}

fn card_alone(s: &State, _cx: &mut rune::Cx<State>) -> El {
    card(s)
}

/// The card laid out as `--tree` lays it, and its accessibility tree.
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

fn children(node: &Json) -> &[Json] {
    node["children"].as_array().map_or(&[], Vec::as_slice)
}

fn leaf_names(node: &Json, out: &mut Vec<String>) {
    if children(node).is_empty() {
        out.push(node["name"].as_str().unwrap_or_default().to_string());
    }
    for c in children(node) {
        leaf_names(c, out);
    }
}

/// The text of a keyed element as the inspector wrote it: a label is its own name; a row is what
/// follows its label, the number and its unit joined again as `split_unit` parted them.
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

fn written_under(tree: &Json, key: &str) -> String {
    written(find(tree, key).unwrap_or_else(|| panic!("{key} in the tree")))
}

fn keys(node: &Json, out: &mut Vec<String>) {
    if let Some(k) = node["key"].as_str() {
        out.push(k.to_string());
    }
    for c in children(node) {
        keys(c, out);
    }
}

/// What the card shows that is not a value of the object or the project: headings, the
/// observations' panel (outside the sheet, spec) and the help line with nothing selected.
const PRESENTATION: &[&str] = &[
    "Observaciones",
    "Sin observaciones",
    "Texto de la observación o del cierre",
    "Elemento",
    "Despiece",
    "Pieza horneada",
    "Catálogo del fabricante",
    "PROCEDENCIA",
    "HISTORIAL",
    "Proyecto",
    "PROYECTO",
    "Nada seleccionado. Gire con el botón izquierdo, desplace con el derecho, acerque con la rueda.",
];

/// The texts of the card under no key that are not the label of the keyed value beside them,
/// nor presentation, nor `title` (the project's name over its rows).
fn unkeyed_values(tree: &Json, title: &str) -> Vec<String> {
    fn walk(node: &Json, title: &str, out: &mut Vec<String>) {
        let kids = children(node);
        for (i, c) in kids.iter().enumerate() {
            if c["key"].is_string() {
                continue;
            }
            if !children(c).is_empty() {
                walk(c, title, out);
                continue;
            }
            let name = c["name"].as_str().unwrap_or_default();
            let labels_a_keyed_value = kids.get(i + 1).is_some_and(|n| n["key"].is_string());
            if !name.is_empty()
                && !labels_a_keyed_value
                && name != title
                && !PRESENTATION.contains(&name)
            {
                out.push(name.to_string());
            }
        }
    }
    let mut out = Vec::new();
    walk(
        find(tree, CARD_SCROLL_KEY).expect("the card's body"),
        title,
        &mut out,
    );
    out
}

fn assert_every_value_keyed(tree: &Json, title: &str, what: &str) {
    let unkeyed = unkeyed_values(tree, title);
    assert!(
        unkeyed.is_empty(),
        "{what}: values without a key {unkeyed:?}"
    );
    let mut all = Vec::new();
    keys(find(tree, CARD_SCROLL_KEY).unwrap(), &mut all);
    let mut seen = std::collections::BTreeSet::new();
    let repeated: Vec<&String> = all.iter().filter(|k| !seen.insert(k.as_str())).collect();
    assert!(repeated.is_empty(), "{what}: keys shared {repeated:?}");
}

fn assert_written(tree: &Json, expected: &[(String, String)], what: &str) {
    for (key, text) in expected {
        assert_eq!(&written_under(tree, key), text, "{what}: {key}");
    }
}

fn piece_of<'a>(s: &'a State, modelo: Option<&str>) -> Option<&'a api::biblioteca::Entrada> {
    let id = modelo?;
    let (_, bib) = s.bib.as_ref()?;
    bib.piezas.iter().find(|x| x.id == id)
}

/// The keys and texts of the baked piece's lines, as `piece_lines` and `adaptable_lines` give them.
fn piece_rows(s: &State, modelo: Option<&str>) -> Vec<(String, String)> {
    let piece = piece_of(s, modelo).expect("the object is drawn with a library piece");
    let values = api::inspector::piece_lines(piece).map_or_else(Vec::new, |(_, v)| v);
    let adaptable = api::inspector::adaptable_lines(piece);
    assert!(
        !values.is_empty() || !adaptable.is_empty(),
        "the piece says its measures"
    );
    let numbered = |prefix: &str, lines: Vec<api::inspector::PieceLine>| {
        lines
            .into_iter()
            .enumerate()
            .map(|(i, l)| (format!("{prefix}-{i}"), l.text))
            .collect::<Vec<_>>()
    };
    let mut rows = numbered(PIECE_VALUE, values);
    rows.extend(numbered(PIECE_SHAPE, adaptable));
    rows
}

fn history_rows_of(p: &Project, code: &str) -> Vec<(String, String)> {
    api::inspector::object_history(p, code, api::inspector::HISTORY_ROWS)
        .into_iter()
        .map(|e| {
            (
                format!("{HISTORY_ENTRY}-{}", e.revision),
                api::inspector::history_line(e),
            )
        })
        .collect()
}

fn attributes_summary(rows: &[SheetRow]) -> (String, String) {
    let declared = rows.iter().filter(|r| r.value.is_some()).count();
    (
        ATTRIBUTES_SUMMARY.into(),
        format!("Atributos ({declared} de {} declarados)", rows.len()).to_uppercase(),
    )
}

fn pair(key: &str, text: String) -> (String, String) {
    (key.to_string(), text)
}

/// CA-24 (base): VL-111 with its library piece and two review changes.
#[test]
fn ca24_every_value_of_the_valve_has_a_key_and_its_text() {
    let st = chain_selecting(Some(VALVE));
    let n = st.project.node_by_code(VALVE).unwrap().clone();
    let mut expected = vec![
        pair("inspector-este", format!("{:.3} m", n.pos.x)),
        pair("inspector-norte", format!("{:.3} m", n.pos.y)),
        pair("inspector-cota-terreno", elevation(n.cota_terreno())),
        pair("inspector-cota-tapa", elevation(n.cota_tapa())),
        pair("inspector-cota-solera", elevation(n.cota_solera())),
        pair("inspector-diametro-interior", inner_diameter_text(&n)),
    ];
    let piece = piece_of(&st, n.modelo.as_deref());
    let measures = api::inspector::node_measures(&n, piece);
    assert_eq!(measures.len(), 2, "the height and the piece's box");
    expected.extend(
        measures
            .iter()
            .map(|r| (format!("{MEASURE}-{}", r.key), r.value_text())),
    );
    expected.extend(piece_rows(&st, n.modelo.as_deref()));
    let history = history_rows_of(&st.project, VALVE);
    assert_eq!(history.len(), 2, "approved, then reopened");
    expected.extend(history);
    expected.push(attributes_summary(&api::inspector::node_attributes(
        &st.project,
        &n,
    )));

    let tree = tree_of(st);
    assert_written(&tree, &expected, VALVE);
    assert_every_value_keyed(&tree, "", VALVE);
}

/// CA-24 (base): TB-112, its ends, DN and elevations, and its baked pipe.
#[test]
fn ca24_every_value_of_the_pipe_has_a_key_and_its_text() {
    let st = chain_selecting(Some("TB-112"));
    let p = &st.project;
    let l = p.link_by_code("TB-112").unwrap().clone();
    let (start, end) = l.cotas_trazado().expect("the pipe has heights");
    let mut expected = vec![
        pair("inspector-desde", p.node(l.from).unwrap().code.clone()),
        pair("inspector-hasta", p.node(l.to).unwrap().code.clone()),
        pair("inspector-dn", format!("DN {}", l.dn().unwrap())),
        pair("inspector-cota-inicial", elevation(Some(start))),
        pair("inspector-cota-final", elevation(Some(end))),
    ];
    expected.extend(piece_rows(&st, l.modelo.as_deref()));
    expected.push(attributes_summary(&api::inspector::link_attributes(p, &l)));
    let tree = tree_of(st);
    assert_written(&tree, &expected, "TB-112");
    assert_every_value_keyed(&tree, "", "TB-112");
}

/// CA-24 (base): a pipe drawn as a line (TB-112 without the reference of its heights) says why
/// under its key.
#[test]
fn ca24_why_a_pipe_is_a_line_has_a_key() {
    let code = "TB-112";
    let st = chain_changed_selecting(Some(code), |p| {
        let pipe = p.links.iter_mut().find(|l| l.code == code).unwrap();
        pipe.height_reference = None;
    });
    let reason = st.project.link_by_code(code).unwrap().line_reason();
    let reason = reason.expect("drawn as a line").to_string();
    let tree = tree_of(st);
    assert_eq!(written_under(&tree, "inspector-dibujo"), reason);
    assert_every_value_keyed(&tree, "", code);
}

/// CA-24 (base): with nothing selected, the project's and the terrain's rows.
#[test]
fn ca24_every_value_of_the_project_has_a_key_and_its_text() {
    let st = chain_selecting(None);
    let p = &st.project;
    let t = p.terrain.as_ref().expect("the chain lies on its crop");
    let counts = api::inspector::terrain_counts(t);
    let mut expected = vec![
        pair("proyecto-nombre", p.name.clone()),
        pair("proyecto-crs", crs_label(p).to_string()),
        pair("proyecto-datum-red", p.vertical_datum.label().to_string()),
        pair(
            "proyecto-datum-terreno",
            t.vertical_datum.label().to_string(),
        ),
        pair("terreno-puntos", counts.points.to_string()),
        pair(
            "terreno-nodos-malla",
            counts.grid_nodes.expect("the crop is a grid").to_string(),
        ),
        pair("proyecto-estado", p.estado.key().to_string()),
        pair("proyecto-objetos", p.count().to_string()),
    ];
    let provenance = api::inspector::provenance_rows(p);
    assert!(!provenance.is_empty());
    expected.extend(
        provenance
            .iter()
            .enumerate()
            .map(|(i, r)| (format!("{PROJECT_PROVENANCE}-{i}"), r.value_text())),
    );
    let title = p.name.clone();
    let tree = tree_of(st);
    assert_written(&tree, &expected, "sin selección");
    assert_every_value_keyed(&tree, &title, "sin selección");
}

/// A node with no review change says so under a key of its own.
#[test]
fn a_node_without_history_says_so_under_a_key() {
    let tree = tree_of(chain_selecting(Some("TB-112")));
    assert_eq!(
        written_under(&tree, HISTORY_NONE),
        api::inspector::NO_HISTORY
    );
}

/// How the guard reads a row back: `split_unit` parts a value so that joining its number and unit
/// with one space (or the number alone) gives it whole.
#[test]
fn a_value_parted_for_painting_reads_back_whole() {
    for value in [
        "3029.890 m",
        "-78.6997932 °",
        "0.32 × 0.32 × 0.48 m",
        "DN 150",
        "VL-111",
        "—",
        "-",
        "150 mm",
    ] {
        let (number, unit) = split_unit(value);
        let whole = if unit.is_empty() {
            number
        } else {
            format!("{number} {unit}")
        };
        assert_eq!(whole, value);
    }
}
