//! `asignar_elemento` through the channel (F25-06, D136): with layers in memory, all or nothing,
//! one journal entry with the full reference and the fingerprint, trees nobody uses taken out.

use super::*;
use crate::session::Efecto;

/// Everything a refused command must leave as it was: the saved document, revision and journal
/// included.
fn snapshot(p: &Project) -> String {
    serde_json::to_string(p).unwrap()
}

const VALVE_11: &str = "oficial/valvulas/compuerta-bridada@1.1";
const VALVE_FAMILY: &str = "agua.valvula";

/// The gate valve at `version`, with its bolts.
fn valve_at(version: &str) -> Value {
    let mut manifest = valve(true);
    manifest["version"] = json!(version);
    manifest["nombre"] = json!(format!(
        "Válvula de compuerta bridada DN 150 PN 10, {version}"
    ));
    manifest
}

/// The official layer with the valve at `@1.0` and `@1.1`.
fn two_versions() -> FuentesMemoria {
    with_element(layers(true), "oficial", &valve_at("1.1"), valve_model())
}

/// A plan with `valves` in a row between two chambers, each asking for [`VALVE`].
fn plan_with_valves(valves: &[&str]) -> String {
    let mut objects = vec![
        json!({ "tipo": "nodo", "codigo": "CA-1", "familia": "agua.camara",
        "e": 759990.0, "n": 9796000.0, "cota": 2499.0 }),
    ];
    for (i, code) in valves.iter().enumerate() {
        objects.push(
            json!({ "tipo": "nodo", "codigo": code, "familia": VALVE_FAMILY,
            "subtipo": "compuerta", "e": 760000.0 + 10.0 * i as f64, "n": 9796000.0,
            "cota_eje": 2500.0, "attrs": { "diametro_nominal": 150 },
            "elemento": { "ref": VALVE, "parametros": { "dn_mm": 150, "pn": 10 },
                          "fuente": format!("Civil 3D, parte {code}") } }),
        );
    }
    objects.push(
        json!({ "tipo": "nodo", "codigo": "CA-2", "familia": "agua.camara",
        "e": 760000.0 + 10.0 * valves.len() as f64, "n": 9796000.0, "cota": 2499.0 }),
    );
    let codes: Vec<String> = objects
        .iter()
        .map(|o| o["codigo"].as_str().unwrap().to_string())
        .collect();
    for (i, pair) in codes.windows(2).enumerate() {
        let (e0, e1) = (759990.0 + 10.0 * i as f64, 760000.0 + 10.0 * i as f64);
        objects.push(json!({ "tipo": "arco", "codigo": format!("TB-{}", i + 1),
            "familia": "agua.tuberia", "desde": pair[0], "hasta": pair[1], "diametro_mm": 150,
            "referencia_z": "eje",
            "vertices": [[e0, 9796000.0, 2500.0], [e1, 9796000.0, 2500.0]] }));
    }
    json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "Válvulas", "crs": "EPSG:32717", "fuente_app": "Civil 3D" },
        "objetos": objects
    })
    .to_string()
}

/// The project of [`plan_with_valves`] with every valve pinned to [`VALVE`].
fn valves_at_10(valves: &[&str]) -> Project {
    import(layers(true), &plan_with_valves(valves)).0
}

fn by_code(elemento: &str, codes: &[&str]) -> Comando {
    Comando::AsignarElemento {
        elemento: elemento.into(),
        codigos: codes.iter().map(|c| c.to_string()).collect(),
        familia: None,
        subtipo: None,
        huella: None,
    }
}

fn by_family(elemento: &str, familia: &str) -> Comando {
    Comando::AsignarElemento {
        elemento: elemento.into(),
        codigos: Vec::new(),
        familia: Some(familia.into()),
        subtipo: None,
        huella: None,
    }
}

fn assign(
    p: &mut Project,
    sources: &FuentesMemoria,
    comando: Comando,
) -> Result<Efecto, RedesError> {
    aplicar_con_bibliotecas(p, comando, sources, &roots())
}

fn pinned_reference(p: &Project, code: &str) -> Option<String> {
    p.node_by_code(code)?.elemento.as_ref()?.pinned.clone()
}

/// DAT: every node with a reference has its tree, and every tree is used by some node.
fn assert_trees_match_nodes(p: &Project) {
    let used: std::collections::BTreeSet<&str> = p
        .nodes
        .iter()
        .filter_map(|n| n.elemento.as_ref()?.pinned.as_deref())
        .collect();
    let kept: std::collections::BTreeSet<&str> = p.elementos.keys().map(String::as_str).collect();
    assert_eq!(used, kept, "the trees are the ones the nodes use");
}

#[test]
fn ca11_the_reference_the_node_already_has_changes_no_node_and_journals_nothing() {
    let mut p = valves_at_10(&["VL-111"]);
    let before = snapshot(&p);
    let effect = assign(&mut p, &two_versions(), by_code(VALVE, &["VL-111"])).unwrap();
    assert_eq!(effect.aplicados, Some(0));
    assert!(effect.codigos.is_empty(), "{:?}", effect.codigos);
    assert_eq!(effect.referencia.as_deref(), Some(VALVE));
    assert_eq!(snapshot(&p), before, "no revision, no entry, no change");
}

#[test]
fn ca12_a_tree_another_node_still_uses_stays_and_leaves_with_its_last_node() {
    let mut p = valves_at_10(&["VL-111", "VL-112"]);
    let sources = two_versions();
    assign(&mut p, &sources, by_code(VALVE_11, &["VL-111"])).unwrap();
    assert!(p.elementos.contains_key(VALVE), "VL-112 still uses @1.0");
    assert!(p.elementos.contains_key(VALVE_11));
    assert_trees_match_nodes(&p);
    assign(&mut p, &sources, by_code(VALVE_11, &["VL-112"])).unwrap();
    assert!(
        !p.elementos.contains_key(VALVE),
        "nobody uses @1.0 any more"
    );
    assert_eq!(pinned_reference(&p, "VL-112").as_deref(), Some(VALVE_11));
    assert_trees_match_nodes(&p);
}

/// Each refused request of CA-07 and CA-08 with the code it gives and what its message names.
fn refused_requests() -> Vec<(Comando, ErrorCode, &'static str)> {
    let both = Comando::AsignarElemento {
        elemento: VALVE_11.into(),
        codigos: vec!["VL-111".into()],
        familia: Some(VALVE_FAMILY.into()),
        subtipo: None,
        huella: None,
    };
    let subtype_alone = Comando::AsignarElemento {
        elemento: VALVE_11.into(),
        codigos: Vec::new(),
        familia: None,
        subtipo: Some("compuerta".into()),
        huella: None,
    };
    let other_fingerprint = Comando::AsignarElemento {
        elemento: VALVE_11.into(),
        codigos: vec!["VL-111".into()],
        familia: None,
        subtipo: None,
        huella: Some("0".repeat(64)),
    };
    use ErrorCode::*;
    vec![
        (
            by_code("no-es-una-referencia", &["VL-111"]),
            LibraryReference,
            "no-es-una-referencia",
        ),
        (
            by_code("oficial/valvulas/inexistente@1.0", &["VL-111"]),
            LibraryReference,
            "inexistente",
        ),
        (
            by_code("oficial/valvulas/compuerta-bridada@1", &["VL-111"]),
            LibraryReference,
            "@1",
        ),
        (
            by_code("oficial/valvulas/rota@1.0", &["VL-111"]),
            LibraryElementInvalid,
            "rota",
        ),
        (by_code(VALVE_11, &["VL-113"]), LibraryReference, "VL-113"),
        (by_code(VALVE_11, &["CA-1"]), ArgInvalid, "CA-1"),
        (
            by_code(VALVE_11, &["NO-EXISTE"]),
            StateNotFound,
            "NO-EXISTE",
        ),
        (
            by_code(VALVE_11, &["VL-111", "NO-EXISTE"]),
            StateNotFound,
            "NO-EXISTE",
        ),
        (by_code(VALVE_11, &["TB-1"]), ArgInvalid, "TB-1"),
        (
            by_family(VALVE_11, "agua.bomba"),
            StateNotFound,
            "agua.bomba",
        ),
        (both, ArgInvalid, ""),
        (by_code(VALVE_11, &[]), ArgInvalid, ""),
        (subtype_alone, ArgInvalid, ""),
        (other_fingerprint, LibraryVersionPublished, "0000"),
    ]
}

#[test]
fn ca07_ca08_each_refused_request_gives_its_code_and_leaves_the_project_identical() {
    let mut p = valves_at_10(&["VL-111", "VL-112", "VL-113"]);
    let out_of_range = p
        .node_by_code_mut("VL-113")
        .unwrap()
        .elemento
        .as_mut()
        .unwrap();
    out_of_range.parameters.insert("pn".into(), json!(25));
    let mut broken = valve(false);
    broken["id"] = json!("valvulas/rota");
    broken["triangulos"] = json!(13);
    let sources = with_element(two_versions(), "oficial", &broken, valve_model());
    let before = snapshot(&p);
    for (comando, code, named) in refused_requests() {
        let mut q = p.clone();
        let err = assign(&mut q, &sources, comando.clone()).unwrap_err();
        assert_eq!(err.code(), code, "{comando:?}: {err}");
        assert!(err.message().contains(named), "{comando:?}: {err}");
        assert_eq!(snapshot(&q), before, "{comando:?} touched the project");
    }
    assert_eq!(pinned_reference(&p, "VL-111").as_deref(), Some(VALVE));
}

#[test]
fn ca01_by_code_moves_vl111_to_the_new_version_keeping_its_parameters_and_source() {
    let mut p = valves_at_10(&["VL-111"]);
    let node_before = p.node_by_code("VL-111").unwrap().clone();
    let (revision, entries) = (p.revision, p.journal.len());
    let effect = assign(&mut p, &two_versions(), by_code(VALVE_11, &["vl-111"])).unwrap();
    let tree = &p.elementos[VALVE_11];
    assert_eq!(effect.aplicados, Some(1));
    assert_eq!(effect.codigos, vec!["VL-111".to_string()]);
    assert_eq!(effect.referencia.as_deref(), Some(VALVE_11));
    assert_eq!(effect.huella.as_deref(), Some(tree.fingerprint()));
    let node = p.node_by_code("VL-111").unwrap();
    let element = node.elemento.as_ref().unwrap();
    let element_before = node_before.elemento.as_ref().unwrap();
    assert_eq!(element.pinned.as_deref(), Some(VALVE_11));
    assert_eq!(element.asked, VALVE_11);
    assert_eq!(element.parameters, element_before.parameters);
    assert_eq!(element.source, element_before.source);
    assert_eq!(
        node.datos, node_before.datos,
        "ING: no datum of the node is written"
    );
    assert_eq!(node.modelo, node_before.modelo);
    let levels: Vec<(&str, u8)> = tree
        .tree
        .iter()
        .map(|e| (e.reference.as_str(), e.level))
        .collect();
    assert_eq!(levels[0], (VALVE_11, 1));
    assert_eq!(levels.len(), 2, "the valve and its bolt: {levels:?}");
    assert!(tree.tree.iter().all(|e| e.fingerprint.len() == 64));
    assert!(
        !tree.copies.pending.is_empty(),
        "its copies wait for the save"
    );
    assert!(!p.elementos.contains_key(VALVE));
    assert_trees_match_nodes(&p);
    assert_eq!(p.revision, revision + 1);
    assert_eq!(p.journal.len(), entries + 1);
    assert_eq!(
        p.journal.last().unwrap().command,
        Comando::AsignarElemento {
            elemento: VALVE_11.into(),
            codigos: vec!["VL-111".into()],
            familia: None,
            subtipo: None,
            huella: Some(tree.fingerprint().to_string()),
        }
    );
}

#[test]
fn the_journal_keeps_the_full_reference_with_the_layer_that_won() {
    let mut p = valves_at_10(&["VL-111"]);
    assign(
        &mut p,
        &two_versions(),
        by_code("valvulas/compuerta-bridada@1.1", &["VL-111", "vl-111"]),
    )
    .unwrap();
    let Comando::AsignarElemento {
        elemento, codigos, ..
    } = &p.journal.last().unwrap().command
    else {
        panic!("not an asignar_elemento entry");
    };
    assert_eq!(elemento, VALVE_11);
    assert_eq!(codigos, &vec!["VL-111".to_string()], "canonical, each once");
    let element = p.node_by_code("VL-111").unwrap().elemento.clone().unwrap();
    assert_eq!(
        element.asked, "valvulas/compuerta-bridada@1.1",
        "pedida: what was asked"
    );
    assert_eq!(element.pinned.as_deref(), Some(VALVE_11));
}

#[test]
fn ca05_the_journal_entry_pins_the_same_elsewhere_and_is_refused_when_the_bytes_changed() {
    let mut p = valves_at_10(&["VL-111"]);
    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let entry = p.journal.last().unwrap().command.clone();
    let fingerprint = p.elementos[VALVE_11].fingerprint().to_string();

    let mut other = valves_at_10(&["VL-111"]);
    assign(&mut other, &two_versions(), entry.clone()).unwrap();
    assert_eq!(
        pinned_reference(&other, "VL-111").as_deref(),
        Some(VALVE_11)
    );
    assert_eq!(other.elementos[VALVE_11].fingerprint(), fingerprint);
    assert_eq!(other.journal.last().unwrap().command, entry);

    let mut altered = valve_at("1.1");
    altered["autor"] = json!("otro");
    let changed = with_element(layers(true), "oficial", &altered, valve_model());
    let mut third = valves_at_10(&["VL-111"]);
    let before = snapshot(&third);
    let err = assign(&mut third, &changed, entry).unwrap_err();
    assert_eq!(err.code(), ErrorCode::LibraryVersionPublished, "{err}");
    let now = blake3::hash(&serde_json::to_vec(&altered).unwrap())
        .to_hex()
        .to_string();
    assert!(
        err.message().contains(&fingerprint) && err.message().contains(&now),
        "both fingerprints: {err}"
    );
    assert_eq!(snapshot(&third), before);
}

#[test]
fn ca06_by_family_three_valves_change_the_tree_is_built_once_and_no_codes_are_journalled() {
    let codes = ["VL-111", "VL-112", "VL-113"];
    let mut p = valves_at_10(&codes);
    let three = Counted::new(two_versions());
    let effect =
        aplicar_con_bibliotecas(&mut p, by_family(VALVE_11, VALVE_FAMILY), &three, &roots())
            .unwrap();
    assert_eq!(effect.aplicados, Some(3));
    assert_eq!(effect.codigos, codes.map(String::from).to_vec());
    for code in codes {
        assert_eq!(
            pinned_reference(&p, code).as_deref(),
            Some(VALVE_11),
            "{code}"
        );
    }
    assert_trees_match_nodes(&p);
    let Comando::AsignarElemento {
        codigos, familia, ..
    } = &p.journal.last().unwrap().command
    else {
        panic!("not an asignar_elemento entry");
    };
    assert!(codigos.is_empty());
    assert_eq!(familia.as_deref(), Some(VALVE_FAMILY));

    let mut alone = valves_at_10(&["VL-111"]);
    let one = Counted::new(two_versions());
    aplicar_con_bibliotecas(&mut alone, by_code(VALVE_11, &["VL-111"]), &one, &roots()).unwrap();
    assert_eq!(
        three.manifest_reads(),
        one.manifest_reads(),
        "as many manifest reads for three valves as for one"
    );
}

#[test]
fn without_layers_only_a_reference_with_its_layer_the_project_pinned_is_taken() {
    let mut p = valves_at_10(&["VL-111", "VL-112"]);
    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let none = FuentesMemoria::new();
    let mut q = p.clone();
    let effect = aplicar_con(&mut q, by_code(VALVE_11, &["VL-112"]), &none).unwrap();
    assert_eq!(effect.aplicados, Some(1));
    assert_eq!(pinned_reference(&q, "VL-112").as_deref(), Some(VALVE_11));
    assert!(!q.elementos.contains_key(VALVE));
    let mut r = p.clone();
    let no_layer_on = LibraryRoots::default();
    aplicar_con_bibliotecas(&mut r, by_code(VALVE_11, &["VL-112"]), &none, &no_layer_on).unwrap();
    assert_eq!(
        snapshot(&r),
        snapshot(&q),
        "no layer turned on is no layers"
    );
    let before = snapshot(&p);
    for asked in [
        "valvulas/compuerta-bridada@1.1",
        "oficial/valvulas/compuerta-bridada@1.2",
    ] {
        let mut s = p.clone();
        let err = aplicar_con(&mut s, by_code(asked, &["VL-112"]), &none).unwrap_err();
        assert_eq!(err.code(), ErrorCode::LibraryReference, "{asked}: {err}");
        assert_eq!(snapshot(&s), before, "{asked}");
    }
}

#[test]
fn a_node_without_an_element_gets_one_with_no_parameters_and_an_empty_source() {
    let (mut p, _) = pinned_project();
    let node = p.node_by_code_mut("VL-111").unwrap();
    let datos = node.datos.clone();
    node.elemento = None;
    p.elementos.clear();
    assign(&mut p, &two_versions(), by_code(VALVE_11, &["VL-111"])).unwrap();
    let node = p.node_by_code("VL-111").unwrap();
    let element = node.elemento.as_ref().unwrap();
    assert_eq!(element.pinned.as_deref(), Some(VALVE_11));
    assert!(element.parameters.is_empty());
    assert_eq!(element.source, "");
    assert_eq!(node.datos, datos);
    assert_trees_match_nodes(&p);
}

fn with_fingerprint(elemento: &str, huella: &str) -> Comando {
    Comando::AsignarElemento {
        elemento: elemento.into(),
        codigos: vec!["VL-111".into()],
        familia: None,
        subtipo: None,
        huella: Some(huella.into()),
    }
}

/// Revisar, observación 1: a node of another family and a link are refused each with its own way
/// out (the targets' hint stays the CLI's, for both or neither).
#[test]
fn obs1_another_family_and_a_link_are_refused_with_their_own_hint() {
    let mut p = valves_at_10(&["VL-111"]);
    let err = assign(&mut p, &two_versions(), by_code(VALVE_11, &["CA-1"])).unwrap_err();
    assert_eq!(err.code(), ErrorCode::ArgInvalid, "{err}");
    assert!(
        err.hint().is_some_and(|h| h.contains("misma familia")),
        "{:?}",
        err.hint()
    );
    let err = assign(&mut p, &two_versions(), by_code(VALVE_11, &["TB-1"])).unwrap_err();
    assert!(
        err.hint().is_some_and(|h| h.contains("hornear")),
        "{:?}",
        err.hint()
    );
    let err = assign(&mut p, &two_versions(), by_code(VALVE_11, &[])).unwrap_err();
    assert_eq!(err.hint(), None, "the CLI says how to name the nodes");
}

/// Revisar, observación 1: a fingerprint is hex, so the right one in capitals pins and journals
/// it as the layer writes it; one that differs from the tree the project already pinned says so,
/// not «la capa trae».
#[test]
fn obs1_a_fingerprint_in_capitals_pins_and_a_mismatch_names_what_it_was_compared_with() {
    let p = valves_at_10(&["VL-111"]);
    let mut by_layer = p.clone();
    assign(
        &mut by_layer,
        &two_versions(),
        by_code(VALVE_11, &["VL-111"]),
    )
    .unwrap();
    let fingerprint = by_layer.elementos[VALVE_11].fingerprint().to_string();

    let mut upper = p.clone();
    let asked = with_fingerprint(VALVE_11, &fingerprint.to_uppercase());
    assign(&mut upper, &two_versions(), asked).unwrap();
    assert_eq!(
        pinned_reference(&upper, "VL-111").as_deref(),
        Some(VALVE_11)
    );
    assert!(matches!(
        &upper.journal.last().unwrap().command,
        Comando::AsignarElemento { huella: Some(h), .. } if *h == fingerprint
    ));

    let mut kept = p.clone();
    let err = assign(
        &mut kept,
        &two_versions(),
        with_fingerprint(VALVE, &"0".repeat(64)),
    )
    .unwrap_err();
    assert_eq!(err.code(), ErrorCode::LibraryVersionPublished, "{err}");
    assert!(
        err.message().contains("el proyecto la fijó con")
            && !err.message().contains("la capa trae"),
        "{err}"
    );
    let mut new = p.clone();
    let err = assign(
        &mut new,
        &two_versions(),
        with_fingerprint(VALVE_11, &"0".repeat(64)),
    )
    .unwrap_err();
    assert!(err.message().contains("la capa trae"), "{err}");
}

/// Undoing and saving the element a node was given (F25-06, ticket 03).
mod undo_and_save;
