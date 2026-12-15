use std::path::{Path, PathBuf};

use serde_json::{Value, json};

use super::*;
use crate::base::{Comando, ImportedFile, SourceCrs};
use crate::library_element::tests::{bolt, bolt_mesh, cube, glb, object};
use crate::library_layers::LibraryRoots;
use crate::session::{aplicar_con, aplicar_con_bibliotecas};
use crate::sources::FuentesMemoria;
use crate::storage::MemoryStorage;

const VALVE: &str = "oficial/valvulas/compuerta-bridada@1.0";
const BOLT: &str = "oficial/pernos/hexagonal-iso4017@1.0";

fn roots() -> LibraryRoots {
    LibraryRoots {
        official: Some(PathBuf::from("oficial")),
        company: None,
        user: Some(PathBuf::from("usuario")),
    }
}

/// The gate valve of docs/28 §5.5 with its body as the model and, if `with_bolts`, its eight
/// bonnet bolts by reference.
fn valve(with_bolts: bool) -> Value {
    let mut valve = json!({
        "schema": "redes.biblioteca/1",
        "id": "valvulas/compuerta-bridada",
        "version": "1.0",
        "nivel": 1,
        "nombre": "Válvula de compuerta bridada DN 150 PN 10",
        "familia_redes": "agua.valvula",
        "subtipo": "compuerta",
        "unidades": "m",
        "modelo": "modelo.glb",
        "origen": { "herramienta": "solidcraft", "version": "0.60.0" },
        "licencia": "CC-BY-4.0",
        "autor": "Redes",
        "ficha": { "material": "fundicion_gg25", "unidad_conteo": "u", "se_cuenta": true,
                   "fuente": { "tipo": "norma", "cita": "EN 558-1 serie 14" } },
        "parametros": { "dn_mm": { "unidad": "mm", "valores": [150] },
                        "pn": { "unidad": "bar", "valores": [10, 16] } },
        "conexiones": [
            { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida" },
            { "nombre": "salida", "pos": [0.105, 0, 0], "eje": [1, 0, 0], "dn_mm": 150, "union": "brida" }
        ],
        "despiece": [
            { "componente": "cuerpo", "descripcion": "cuerpo", "cantidad": 1, "unidad": "u",
              "material": "fundicion_gg25", "fuente": "dibujo" }
        ],
        "triangulos": 12
    });
    if with_bolts {
        valve["componentes"] = json!([{ "parte": "pernos_bonete", "ref": BOLT,
            "parametros": { "rosca": "M16", "largo_mm": 60 }, "cantidad": 8 }]);
    }
    valve
}

fn folder_of(layer: &str, manifest: &Value) -> PathBuf {
    let mut folder = PathBuf::from(layer);
    folder.extend(manifest["id"].as_str().unwrap().split('/'));
    folder.push(manifest["version"].as_str().unwrap());
    folder
}

fn with_element(
    sources: FuentesMemoria,
    layer: &str,
    manifest: &Value,
    model: Vec<u8>,
) -> FuentesMemoria {
    let folder = folder_of(layer, manifest);
    sources
        .con(
            folder.join(MANIFEST_FILE),
            serde_json::to_vec(manifest).unwrap(),
        )
        .con(folder.join("modelo.glb"), model)
}

fn valve_model() -> Vec<u8> {
    glb(&[object(
        "cuerpo",
        Some("cuerpo"),
        cube([-0.105, -0.1, -0.1], [0.105, 0.1, 0.3]),
    )])
}

/// A plan with VL-111 between two chambers asking for `reference` with `parameters`.
fn plan(reference: &str, parameters: Value) -> String {
    json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "Válvula", "crs": "EPSG:32717", "fuente_app": "Civil 3D" },
        "objetos": [
            { "tipo": "nodo", "codigo": "CA-1", "familia": "agua.camara", "e": 759990.0, "n": 9796000.0, "cota": 2499.0 },
            { "tipo": "nodo", "codigo": "VL-111", "familia": "agua.valvula", "subtipo": "compuerta",
              "e": 760000.0, "n": 9796000.0, "cota_eje": 2500.0, "attrs": { "diametro_nominal": 150 },
              "elemento": { "ref": reference, "parametros": parameters,
                            "fuente": "Civil 3D, Pressure Network «Red alta», parte VC-150" } },
            { "tipo": "nodo", "codigo": "CA-2", "familia": "agua.camara", "e": 760010.0, "n": 9796000.0, "cota": 2499.0 },
            { "tipo": "arco", "codigo": "TB-1", "familia": "agua.tuberia", "desde": "CA-1", "hasta": "VL-111",
              "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[759990.0, 9796000.0, 2500.0], [760000.0, 9796000.0, 2500.0]] },
            { "tipo": "arco", "codigo": "TB-2", "familia": "agua.tuberia", "desde": "VL-111", "hasta": "CA-2",
              "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[760000.0, 9796000.0, 2500.0], [760010.0, 9796000.0, 2500.0]] }
        ]
    })
    .to_string()
}

fn layers(with_bolts: bool) -> FuentesMemoria {
    let mut bolt = bolt();
    bolt["parametros"]["rosca"]["valores"] = json!(["M12", "M16"]);
    let sources = with_element(
        FuentesMemoria::new(),
        "oficial",
        &valve(with_bolts),
        valve_model(),
    );
    let bolt_mesh = glb(&bolt_mesh());
    with_element(sources, "oficial", &bolt, bolt_mesh)
}

fn import(sources: FuentesMemoria, text: &str) -> (Project, crate::session::Efecto) {
    let sources = sources.con("plan.json", text.as_bytes().to_vec());
    let mut p = Project::new("Válvula", "EPSG:32717");
    let comando = Comando::ImportarPlan {
        archivo: ImportedFile::at("plan.json"),
        crs: SourceCrs::default(),
        sin_terrazas: false,
    };
    let effect = aplicar_con_bibliotecas(&mut p, comando, &sources, &roots()).unwrap();
    (p, effect)
}

fn report(effect: &crate::session::Efecto) -> &crate::ingest::ImportReport {
    match effect.informe.as_ref() {
        Some(crate::session::InformeImportacion::Plan(rep)) => rep,
        other => panic!("not a plan report: {other:?}"),
    }
}

#[test]
fn the_plan_pins_the_valve_with_its_tree_and_keeps_a_copy_for_the_save() {
    let (p, effect) = import(
        layers(true),
        &plan(VALVE, json!({ "dn_mm": 150, "pn": 10 })),
    );
    let rep = report(&effect);
    assert_eq!(
        (rep.elementos_fijados, rep.elementos_no_encontrados),
        (1, 0)
    );
    let asked = p.node_by_code("VL-111").unwrap().elemento.clone().unwrap();
    assert_eq!(asked.pinned.as_deref(), Some(VALVE));
    assert_eq!(asked.parameters["pn"], json!(10));
    assert!(asked.source.starts_with("Civil 3D, Pressure Network"));
    let pinned = &p.elementos[VALVE];
    let references: Vec<&str> = pinned.tree.iter().map(|e| e.reference.as_str()).collect();
    assert_eq!(
        references,
        vec![VALVE, BOLT],
        "the pinned one first, then its tree"
    );
    assert_eq!(pinned.connections.len(), 2);
    assert_eq!(pinned.licence, "CC-BY-4.0");
    let model = pinned.model.as_deref().unwrap();
    assert!(model.starts_with("biblioteca/elementos/") && model.ends_with("/modelo.glb"));
    assert_eq!(pinned.copies.pending[model], valve_model());
    for file in pinned.tree.iter().flat_map(|e| &e.files) {
        let bytes = &pinned.copies.pending[&file.path];
        assert_eq!(file.blake3, blake3::hash(bytes).to_hex().to_string());
    }
    let ports =
        crate::library_placement::element_placement(&p, p.node_by_code("VL-111").unwrap()).unwrap();
    assert!(ports.unmet_links.is_empty() && ports.free_connections.is_empty());
}

#[test]
fn a_missing_element_warns_keeps_the_fallback_and_the_import_goes_on() {
    let (p, effect) = import(
        layers(false),
        &plan("oficial/bombas/inexistente@1.0", json!({})),
    );
    let rep = report(&effect);
    assert_eq!(
        (rep.elementos_fijados, rep.elementos_no_encontrados),
        (0, 1)
    );
    assert!(
        rep.element_warnings
            .iter()
            .any(|(code, msg)| *code == ELEMENT_NOT_FOUND_WARNING && msg.contains("VL-111")),
        "{:?}",
        rep.element_warnings
    );
    let n = p.node_by_code("VL-111").unwrap();
    let asked = n.elemento.as_ref().unwrap();
    assert_eq!(asked.pinned, None);
    assert!(asked.missing.is_some());
    assert!(p.elementos.is_empty());
    assert_eq!(crate::library_placement::drawn_piece_id(&p, n), None);
    let bill = crate::breakdown::project_bill(&p, None);
    let line = bill
        .rows
        .iter()
        .find(|r| r.name == crate::breakdown::ELEMENT_NOT_FOUND_COMPONENT)
        .unwrap();
    assert_eq!(
        (line.quantity, line.objects),
        (None, 1),
        "«sin dato», never summed"
    );
}

#[test]
fn a_parameter_out_of_range_a_major_version_or_no_layers_keep_the_fallback() {
    let out_of_range = import(layers(false), &plan(VALVE, json!({ "pn": 25 }))).0;
    let major = import(
        layers(false),
        &plan("oficial/valvulas/compuerta-bridada@1", json!({})),
    )
    .0;
    for p in [out_of_range, major] {
        let asked = p.node_by_code("VL-111").unwrap().elemento.clone().unwrap();
        assert_eq!(asked.pinned, None, "{asked:?}");
        assert!(p.elementos.is_empty());
    }
    let sources = layers(false).con("plan.json", plan(VALVE, json!({})).into_bytes());
    let mut p = Project::new("Válvula", "EPSG:32717");
    let comando = Comando::ImportarPlan {
        archivo: ImportedFile::at("plan.json"),
        crs: SourceCrs::default(),
        sin_terrazas: false,
    };
    aplicar_con(&mut p, comando, &sources).unwrap();
    let asked = p.node_by_code("VL-111").unwrap().elemento.clone().unwrap();
    assert!(asked.missing.unwrap().contains("ninguna capa"));
}

fn findings(p: &Project, rule: &str) -> Vec<crate::validar::Hallazgo> {
    let rules = crate::base::ReglasValidacion::default();
    crate::validar::validar(p, &rules, Some(&[rule]))
        .hallazgos
        .into_iter()
        .filter(|h| h.regla == rule)
        .collect()
}

#[test]
fn validar_tells_a_missing_element_a_free_connection_and_a_clashing_parameter() {
    let (pinned, _) = import(layers(false), &plan(VALVE, json!({ "dn_mm": 150 })));
    for rule in [
        "elemento_sin_biblioteca",
        "elemento_conexion",
        "elemento_parametro",
    ] {
        assert!(findings(&pinned, rule).is_empty(), "{rule}");
    }
    let (missing, _) = import(layers(false), &plan(VALVE, json!({ "dn_mm": 200 })));
    let clash = findings(&missing, "elemento_parametro");
    assert_eq!(clash.len(), 1, "200 against the node's 150");
    assert!(
        clash[0].mensaje.contains("diametro_nominal = 150"),
        "{}",
        clash[0].mensaje
    );
    assert_eq!(findings(&missing, "elemento_sin_biblioteca").len(), 1);
    let mut one_pipe = pinned.clone();
    for l in one_pipe.links.iter_mut().filter(|l| l.code == "TB-2") {
        l.deleted = true;
    }
    let free = findings(&one_pipe, "elemento_conexion");
    assert_eq!(free.len(), 1);
    assert!(free[0].mensaje.contains("salida"), "{}", free[0].mensaje);
}

#[test]
fn an_element_that_does_not_pass_its_check_is_not_pinned() {
    let mut broken = valve(false);
    broken["triangulos"] = json!(13);
    let sources = with_element(FuentesMemoria::new(), "oficial", &broken, valve_model());
    let (p, _) = import(sources, &plan(VALVE, json!({})));
    let asked = p.node_by_code("VL-111").unwrap().elemento.clone().unwrap();
    assert!(asked.missing.unwrap().contains("biblioteca validar"));
}

#[test]
fn the_save_writes_the_copies_and_the_project_opens_and_saves_elsewhere_without_layers() {
    let (p, _) = import(layers(true), &plan(VALVE, json!({ "dn_mm": 150 })));
    let storage = MemoryStorage::new();
    crate::project_io::save_in(&storage, &p, Path::new("obra/red.redes")).unwrap();
    let pinned = &p.elementos[VALVE];
    let model = pinned.model.clone().unwrap();
    assert_eq!(
        storage.get(&Path::new("obra").join(&model)),
        Some(valve_model())
    );
    let opened = crate::project_io::load_from(&storage, Path::new("obra/red.redes")).unwrap();
    assert_eq!(opened.elementos, p.elementos);
    assert_eq!(
        opened.node_by_code("VL-111").unwrap().elemento,
        p.node_by_code("VL-111").unwrap().elemento
    );
    crate::project_io::save_in(&storage, &opened, Path::new("copia/red.redes")).unwrap();
    for file in pinned.tree.iter().flat_map(|e| &e.files) {
        assert!(
            storage.get(&Path::new("copia").join(&file.path)).is_some(),
            "{}",
            file.path
        );
    }
}

/// CA-10 with pinned elements (D147): a save refused because the `.redes` moved on writes no
/// element copy, not even into a folder that has none yet.
#[test]
fn ca10_a_refused_save_writes_no_element_copy() {
    let (p, _) = import(layers(true), &plan(VALVE, json!({ "dn_mm": 150 })));
    let storage = MemoryStorage::new();
    let path = Path::new("obra/red.redes");
    let mut newer = Project::new("Válvula", "EPSG:32717");
    newer.revision = p.revision + 1;
    crate::project_io::save_in(&storage, &newer, path).unwrap();
    let before: Vec<(PathBuf, Vec<u8>)> = storage
        .paths()
        .into_iter()
        .map(|q| {
            let bytes = storage.get(&q).unwrap();
            (q, bytes)
        })
        .collect();
    let err = crate::project_io::save_if_unchanged(&storage, &p, path, p.revision).unwrap_err();
    assert_eq!(
        err.code(),
        crate::error::ErrorCode::ProjectChangedOnDisk,
        "{err}"
    );
    let after: Vec<(PathBuf, Vec<u8>)> = storage
        .paths()
        .into_iter()
        .map(|q| {
            let bytes = storage.get(&q).unwrap();
            (q, bytes)
        })
        .collect();
    assert_eq!(after, before);
}
