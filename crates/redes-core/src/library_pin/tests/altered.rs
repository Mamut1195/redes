//! `W_ELEMENTO_ALTERADO` (F25-06, CA-10, D-1 (a)): the fingerprints of the pinned trees against
//! what each layer's index writes down, reading the index alone.

use super::*;
use crate::base::Fingerprint;
use crate::library_layers::{INDEX_FILE, INDEX_SCHEMA};

/// The fingerprint of `manifest` as [`with_element`] writes it.
fn fingerprint_of(manifest: &Value) -> String {
    Fingerprint::of(&serde_json::to_vec(manifest).unwrap()).blake3
}

fn bolt_manifest() -> Value {
    let mut bolt = bolt();
    bolt["parametros"]["rosca"]["valores"] = json!(["M12", "M16"]);
    bolt
}

/// `sources` with the index of the layer at `root` listing `elements` with their fingerprints.
fn with_index(sources: FuentesMemoria, root: &str, elements: &[(&Value, &str)]) -> FuentesMemoria {
    let entries: Vec<Value> = elements
        .iter()
        .map(|(manifest, fingerprint)| {
            let id = manifest["id"].as_str().unwrap();
            let version = manifest["version"].as_str().unwrap();
            json!({
                "id": id,
                "version": version,
                "nivel": manifest["nivel"],
                "huella": fingerprint,
                "ruta": format!("{id}/{version}"),
            })
        })
        .collect();
    let index = json!({ "schema": INDEX_SCHEMA, "elementos": entries });
    sources.con(
        Path::new(root).join(INDEX_FILE),
        serde_json::to_vec(&index).unwrap(),
    )
}

/// The official layer of [`layers`] indexed with these fingerprints for the valve and its bolt.
fn indexed(valve_print: &str, bolt_print: &str) -> Counted {
    Counted::new(with_index(
        layers(true),
        "oficial",
        &[(&valve(true), valve_print), (&bolt_manifest(), bolt_print)],
    ))
}

fn index_reads(sources: &Counted) -> usize {
    let opened = sources.opened.lock().unwrap();
    opened
        .iter()
        .filter(|(path, _)| path.ends_with(INDEX_FILE))
        .map(|(_, n)| *n)
        .sum()
}

fn nothing_opened(sources: &Counted) -> bool {
    sources.opened.lock().unwrap().is_empty()
}

#[test]
fn ca10_an_index_with_another_fingerprint_for_the_pinned_valve_warns_with_both_and_the_node() {
    let (p, _) = pinned_project();
    let pinned = p.elementos[VALVE].fingerprint().to_string();
    let altered = "f".repeat(64);
    let sources = indexed(&altered, &fingerprint_of(&bolt_manifest()));
    let before = serde_json::to_string(&p).unwrap();

    let found = altered_elements(&p, &sources, &roots());

    assert_eq!(
        found,
        vec![AlteredElement {
            reference: VALVE.to_string(),
            nodes: vec!["VL-111".to_string()],
            pinned: pinned.clone(),
            in_layer: altered.clone(),
        }]
    );
    let warning = found[0].warning();
    assert_eq!(warning.code, ELEMENT_ALTERED_WARNING);
    for part in [VALVE, "VL-111", pinned.as_str(), altered.as_str()] {
        assert!(
            warning.message.contains(part),
            "{part}: {}",
            warning.message
        );
    }
    assert_eq!(
        serde_json::to_string(&p).unwrap(),
        before,
        "nothing changes"
    );
    assert!(
        sources.manifest_reads().is_empty(),
        "REN: no manifest opened: {:?}",
        sources.manifest_reads()
    );
    assert_eq!(index_reads(&sources), 1, "one layer, its index read once");
}

#[test]
fn ca10_an_element_below_the_root_of_the_tree_is_compared_too() {
    let (p, _) = pinned_project();
    let altered = "e".repeat(64);
    let sources = indexed(&p.elementos[VALVE].fingerprint().to_string(), &altered);

    let found = altered_elements(&p, &sources, &roots());

    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].reference, BOLT);
    assert_eq!(found[0].nodes, vec!["VL-111".to_string()]);
    assert_eq!(found[0].in_layer, altered);
}

#[test]
fn the_same_fingerprints_in_the_index_warn_nothing() {
    let (p, _) = pinned_project();
    let sources = indexed(
        &fingerprint_of(&valve(true)),
        &fingerprint_of(&bolt_manifest()),
    );
    assert_eq!(
        p.elementos[VALVE].fingerprint(),
        fingerprint_of(&valve(true))
    );
    assert!(altered_elements(&p, &sources, &roots()).is_empty());
}

#[test]
fn fia_a_layer_without_index_or_with_an_unreadable_one_warns_nothing_and_opens_no_manifest() {
    let (p, _) = pinned_project();
    let without = Counted::new(layers(true));
    assert!(altered_elements(&p, &without, &roots()).is_empty());
    assert!(without.manifest_reads().is_empty());

    let unreadable =
        Counted::new(layers(true).con("oficial/indice.json", b"{ no es json".to_vec()));
    assert!(altered_elements(&p, &unreadable, &roots()).is_empty());
    assert!(unreadable.manifest_reads().is_empty());
}

#[test]
fn fia_a_reference_the_layer_no_longer_indexes_warns_nothing() {
    let (p, _) = pinned_project();
    // The valve's folder is gone from the layer and its index lists the bolt alone.
    let only_the_bolt = with_element(
        FuentesMemoria::new(),
        "oficial",
        &bolt_manifest(),
        glb(&bolt_mesh()),
    );
    let sources = Counted::new(with_index(
        only_the_bolt,
        "oficial",
        &[(&bolt_manifest(), &fingerprint_of(&bolt_manifest()))],
    ));
    assert!(altered_elements(&p, &sources, &roots()).is_empty());

    // The valve's folder is there, but the index does not list it: the index tells nothing of it.
    let unlisted = Counted::new(with_index(
        layers(true),
        "oficial",
        &[(&bolt_manifest(), &fingerprint_of(&bolt_manifest()))],
    ));
    assert!(altered_elements(&p, &unlisted, &roots()).is_empty());
}

#[test]
fn fia_an_index_that_names_a_folder_no_longer_in_the_layer_warns_nothing() {
    let (p, _) = pinned_project();
    // The valve's folder is gone, and the stale index still lists it with another fingerprint.
    let only_the_bolt = with_element(
        FuentesMemoria::new(),
        "oficial",
        &bolt_manifest(),
        glb(&bolt_mesh()),
    );
    let sources = Counted::new(with_index(
        only_the_bolt,
        "oficial",
        &[
            (&valve(true), &"f".repeat(64)),
            (&bolt_manifest(), &fingerprint_of(&bolt_manifest())),
        ],
    ));
    assert!(altered_elements(&p, &sources, &roots()).is_empty());
    assert!(sources.manifest_reads().is_empty(), "no manifest opened");
}

#[test]
fn without_layers_or_without_pinned_trees_nothing_is_read() {
    let (p, _) = pinned_project();
    let sources = indexed(&"f".repeat(64), &"e".repeat(64));
    assert!(altered_elements(&p, &sources, &LibraryRoots::default()).is_empty());
    assert!(nothing_opened(&sources), "no layer, nothing read");

    let mut without_trees = p.clone();
    without_trees.elementos.clear();
    let sources = indexed(&"f".repeat(64), &"e".repeat(64));
    assert!(altered_elements(&without_trees, &sources, &roots()).is_empty());
    assert!(nothing_opened(&sources), "no pinned tree, nothing read");
}

#[test]
fn only_the_layer_of_the_reference_is_read_and_another_layers_index_does_not_count() {
    let (p, _) = pinned_project();
    let sources = Counted::new(with_index(
        layers(true),
        "usuario",
        &[(&valve(true), &"f".repeat(64))],
    ));
    assert!(altered_elements(&p, &sources, &roots()).is_empty());
    let opened = sources.opened.lock().unwrap();
    assert!(
        opened.keys().all(|path| path.starts_with("oficial")),
        "only the official layer, the one of its references: {opened:?}"
    );
}
