use serde_json::json;

use super::*;
use crate::library_element::MANIFEST_FILE;
use crate::library_layers::LibraryRoots;
use crate::storage::MemoryStorage;

const BOLT: &str = "pernos/hexagonal-iso4017";
const VALVE: &str = "valvulas/compuerta-bridada";
const ROOM: &str = "salas/camara-prueba";

fn roots() -> LibraryRoots {
    LibraryRoots {
        official: Some(PathBuf::from("oficial")),
        company: None,
        user: Some(PathBuf::from("usuario")),
    }
}

/// A manifest of `redes.biblioteca/1` with what the resolver reads; the rest as little as the
/// contract asks.
fn element(id: &str, version: &str, level: u8, components: Value) -> Value {
    json!({
        "schema": "redes.biblioteca/1",
        "id": id,
        "version": version,
        "nivel": level,
        "nombre": id,
        "unidades": "m",
        "origen": { "herramienta": "blender", "version": "5.1" },
        "licencia": "CC-BY-4.0",
        "autor": "Redes",
        "ficha": { "material": "acero", "unidad_conteo": "u", "se_cuenta": true,
                   "fuente": { "tipo": "norma", "cita": "ISO 4017:2022, tabla 1" } },
        "componentes": components,
        "triangulos": 0
    })
}

fn bolt(version: &str) -> Value {
    let mut bolt = element(BOLT, version, 0, json!([]));
    bolt["parametros"] = json!({
        "rosca": { "unidad": "-", "valores": ["M12", "M16"] },
        "largo_mm": { "unidad": "mm", "rango": [30, 200, 5] }
    });
    bolt
}

/// The valve: eight bonnet bolts asked by major version and without layer.
fn valve() -> Value {
    let bolts: Vec<Value> = (0..8)
        .map(|i| {
            let angle = f64::from(i) * std::f64::consts::FRAC_PI_4;
            json!({ "pos": [0.1 * angle.cos(), 0.1 * angle.sin(), 0.2], "giro": [0, 0, 0, 1] })
        })
        .collect();
    let mut valve = element(
        VALVE,
        "1.0",
        1,
        json!([{ "parte": "pernos_bonete", "ref": "pernos/hexagonal-iso4017@1",
                 "parametros": { "rosca": "M16", "largo_mm": 60 },
                 "cantidad": 8, "instancias": bolts }]),
    );
    valve["conexiones"] = json!([
        { "nombre": "entrada", "pos": [-0.105, 0, 0], "eje": [-1, 0, 0], "dn_mm": 150, "union": "brida" },
        { "nombre": "salida", "pos": [0.105, 0, 0], "eje": [1, 0, 0], "dn_mm": 150, "union": "brida" }
    ]);
    valve
}

/// The test room: two valves, the second turned a quarter about Z, joined outlet to inlet.
fn room() -> Value {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let mut room = element(
        ROOM,
        "1.0",
        2,
        json!([
            { "parte": "valvula_1", "ref": "oficial/valvulas/compuerta-bridada@1.0", "cantidad": 1,
              "instancias": [{ "pos": [0, 0, 0], "giro": [0, 0, 0, 1] }] },
            { "parte": "valvula_2", "ref": "oficial/valvulas/compuerta-bridada@1.0", "cantidad": 1,
              "instancias": [{ "pos": [1, 0, 0], "giro": [0, 0, half, half] }] }
        ]),
    );
    room["uniones"] = json!([{ "a": "valvula_1.salida", "b": "valvula_2.entrada" }]);
    room
}

fn with(storage: MemoryStorage, root: &str, manifest: &Value) -> MemoryStorage {
    let mut folder = PathBuf::from(root);
    folder.extend(manifest["id"].as_str().unwrap().split('/'));
    folder.push(manifest["version"].as_str().unwrap());
    storage.with(
        folder.join(MANIFEST_FILE),
        serde_json::to_vec(manifest).unwrap(),
    )
}

/// The official layer with the bolt at 1.0 and 1.1, the valve and the room.
fn official() -> MemoryStorage {
    [bolt("1.0"), bolt("1.1"), valve(), room()]
        .iter()
        .fold(MemoryStorage::new(), |s, m| with(s, "oficial", m))
}

fn resolve_in(
    storage: &MemoryStorage,
    reference: &str,
    parameters: Parameters,
) -> Result<Assembly, AssemblyError> {
    let library = Library::load(storage, &roots()).unwrap();
    resolve_assembly(
        storage,
        &library,
        &ElementRef::parse(reference).unwrap(),
        &parameters,
    )
}

fn refused(storage: &MemoryStorage, reference: &str) -> AssemblyError {
    resolve_in(storage, reference, Parameters::new()).unwrap_err()
}

fn key(layer: Layer, id: &str, version: &str) -> ElementKey {
    ElementKey {
        layer,
        id: id.to_string(),
        version: Version::parse(version).unwrap(),
    }
}

fn near(a: [f64; 3], b: [f64; 3]) -> bool {
    (0..3).all(|i| (a[i] - b[i]).abs() < 1e-12)
}

#[test]
fn a_room_with_two_valves_and_sixteen_bolts_resolves_the_same_twice() {
    let storage = official();
    let first = resolve_in(
        &storage,
        "oficial/salas/camara-prueba@1.0",
        Parameters::new(),
    )
    .unwrap();
    let second = resolve_in(&storage, "salas/camara-prueba@1", Parameters::new()).unwrap();
    assert_eq!(first.root, second.root);
    assert_eq!(first.placed(), second.placed());
    assert_eq!(first.instances(), 18);
    assert_eq!(first.depth(), 2);
    let used: Vec<String> = first.elements.keys().map(ToString::to_string).collect();
    assert_eq!(
        used,
        [
            "oficial/pernos/hexagonal-iso4017@1.1",
            "oficial/salas/camara-prueba@1.0",
            "oficial/valvulas/compuerta-bridada@1.0",
        ]
    );
    let bolt = &first.elements[&key(Layer::Official, BOLT, "1.1")];
    assert_eq!(bolt.fingerprint.len(), 64);
    assert_eq!(
        bolt.fingerprint, second.elements[&bolt.key].fingerprint,
        "the same bytes give the same fingerprint"
    );
    let placed = first.placed();
    assert_eq!(placed.len(), 18);
    let bolts: Vec<&PlacedInstance> = placed.iter().filter(|p| p.level == 0).collect();
    let names: Vec<&str> = bolts.iter().map(|p| p.subpiece.as_str()).collect();
    let expected: Vec<String> = (1..=16).map(|i| format!("pernos_bonete/{i}")).collect();
    assert_eq!(names, expected, "the index runs over the flattened tree");
    assert_eq!(placed[0].subpiece, "valvula_1/1");
    assert_eq!(placed[9].subpiece, "valvula_2/1");
    assert_eq!(
        route_text(&placed[17].route),
        "valvula_2 1 › pernos_bonete 8"
    );
}

#[test]
fn the_transformations_are_composed_down_the_tree() {
    let assembly = resolve_in(
        &official(),
        "oficial/salas/camara-prueba@1.0",
        Parameters::new(),
    )
    .unwrap();
    let placed = assembly.placed();
    // The first bolt of each valve is at (0.1, 0, 0.2) in its valve; the second valve sits at
    // x = 1 turned a quarter about Z, so its first bolt is at (1, 0.1, 0.2) in the room.
    assert!(near(placed[1].transform.pos, [0.1, 0.0, 0.2]));
    assert!(near(placed[10].transform.pos, [1.0, 0.1, 0.2]));
    let turned = placed[10].transform.apply([1.0, 0.0, 0.0]);
    assert!(near(turned, [1.0, 1.1, 0.2]), "{turned:?}");
    // The third bolt is at (0, 0.1, 0.2) in its valve: a quarter turn takes it to (-0.1, 0).
    assert!(near(placed[12].transform.pos, [0.9, 0.0, 0.2]));
}

#[test]
fn composing_turns_and_moves_in_order() {
    let half = std::f64::consts::FRAC_1_SQRT_2;
    let quarter_z = Transform {
        pos: [1.0, 2.0, 3.0],
        rotation: [0.0, 0.0, half, half],
    };
    let quarter_x = Transform {
        pos: [0.0, 1.0, 0.0],
        rotation: [half, 0.0, 0.0, half],
    };
    let both = quarter_z.compose(&quarter_x);
    let point = [0.0, 1.0, 0.0];
    assert!(near(
        both.apply(point),
        quarter_z.apply(quarter_x.apply(point))
    ));
    assert!(near(both.pos, [0.0, 2.0, 3.0]));
    assert!(near(quarter_x.apply([0.0, 1.0, 0.0]), [0.0, 1.0, 1.0]));
    assert!(near(Transform::IDENTITY.compose(&both).pos, both.pos));
    let unit = Transform::of_instance(&crate::library_element::Instance {
        pos: [0.0; 3],
        rotation: [0.0, 0.0, 0.0, 1.0005],
    });
    assert_eq!(unit.rotation, [0.0, 0.0, 0.0, 1.0]);
}

#[test]
fn a_major_asks_for_the_highest_minor_and_the_closest_layer_wins() {
    let storage = with(official(), "usuario", &bolt("1.0"));
    let assembly = resolve_in(
        &storage,
        "oficial/valvulas/compuerta-bridada@1.0",
        Parameters::new(),
    )
    .unwrap();
    let bolt = &assembly.root.components[0].node.key;
    assert_eq!(bolt.to_string(), "usuario/pernos/hexagonal-iso4017@1.0");
    let warned: Vec<&str> = assembly.warnings.iter().map(|w| w.code).collect();
    assert_eq!(warned, ["W_ELEMENTO_SOMBREADO"]);
    let official_only = resolve_in(
        &official(),
        "oficial/valvulas/compuerta-bridada@1.0",
        Parameters::new(),
    )
    .unwrap();
    assert_eq!(
        official_only.root.components[0].node.key,
        key(Layer::Official, BOLT, "1.1")
    );
    assert!(official_only.warnings.is_empty());
}

#[test]
fn a_cycle_is_refused_naming_its_elements() {
    let a = element(
        "equipos/a",
        "1.0",
        1,
        json!([{ "parte": "b", "ref": "equipos/b@1.0", "cantidad": 1 }]),
    );
    let b = element(
        "equipos/b",
        "1.0",
        1,
        json!([{ "parte": "a", "ref": "equipos/a@1", "cantidad": 1 }]),
    );
    let storage = with(with(MemoryStorage::new(), "oficial", &a), "oficial", &b);
    let e = refused(&storage, "equipos/a@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryCycle, "{e:?}");
    let message = e.error.to_string();
    assert!(message.contains("oficial/equipos/a@1.0"), "{message}");
    assert!(message.contains("oficial/equipos/b@1.0"), "{message}");
    assert_eq!(e.field, "componentes[0].ref");
    let own = element(
        "equipos/c",
        "1.0",
        1,
        json!([{ "parte": "c", "ref": "equipos/c@1.0", "cantidad": 1 }]),
    );
    let storage = with(MemoryStorage::new(), "oficial", &own);
    assert_eq!(
        refused(&storage, "equipos/c@1.0").error.code(),
        ErrorCode::LibraryCycle
    );
}

#[test]
fn a_component_of_a_higher_level_is_a_reference_error() {
    let mut low = valve();
    low["componentes"] = json!([{ "parte": "sala", "ref": "oficial/salas/camara-prueba@1.0",
                                  "cantidad": 1 }]);
    low["id"] = json!("valvulas/baja");
    let storage = with(official(), "oficial", &low);
    let e = refused(&storage, "valvulas/baja@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryReference, "{e:?}");
    assert_eq!(e.field, "componentes[0].ref");
    let message = e.error.to_string();
    assert!(message.contains("camara-prueba"), "{message}");
    assert!(message.contains("valvulas/baja"), "{message}");
}

#[test]
fn a_component_of_the_same_level_is_admitted() {
    let mut pump = element(
        "bombas/con-motor",
        "1.0",
        1,
        json!([{ "parte": "valvula", "ref": "oficial/valvulas/compuerta-bridada@1.0", "cantidad": 1 }]),
    );
    pump["nombre"] = json!("bomba");
    let storage = with(official(), "oficial", &pump);
    let assembly = resolve_in(&storage, "bombas/con-motor@1.0", Parameters::new()).unwrap();
    assert_eq!(assembly.instances(), 9);
    assert!(assembly.placed().is_empty(), "counted, not drawn");
}

/// The valve with its bolts asked with `parameters`.
fn valve_asking(parameters: Value) -> MemoryStorage {
    let mut asking = valve();
    asking["componentes"][0]["parametros"] = parameters;
    with(official(), "oficial", &asking)
}

#[test]
fn a_parameter_out_of_its_values_or_range_is_a_reference_error() {
    for (parameters, name) in [
        (json!({ "rosca": "M30", "largo_mm": 60 }), "rosca"),
        (json!({ "rosca": "M16", "largo_mm": 62 }), "largo_mm"),
        (json!({ "rosca": "M16", "largo_mm": 205 }), "largo_mm"),
        (json!({ "rosca": "M16", "largo_mm": 25 }), "largo_mm"),
        (json!({ "rosca": "M16", "largo_mm": "60" }), "largo_mm"),
        (json!({ "color": "rojo" }), "color"),
    ] {
        let e = refused(
            &valve_asking(parameters.clone()),
            "valvulas/compuerta-bridada@1.0",
        );
        assert_eq!(e.error.code(), ErrorCode::LibraryReference, "{parameters}");
        assert_eq!(
            e.field,
            format!("componentes[0].parametros.{name}"),
            "{parameters}"
        );
    }
    for parameters in [
        json!({ "rosca": "M12", "largo_mm": 30 }),
        json!({ "rosca": "M16", "largo_mm": 200.0 }),
        json!({ "largo_mm": 35 }),
    ] {
        let storage = valve_asking(parameters.clone());
        assert!(
            resolve_in(
                &storage,
                "valvulas/compuerta-bridada@1.0",
                Parameters::new()
            )
            .is_ok(),
            "{parameters}"
        );
    }
}

#[test]
fn the_parameters_asked_of_the_root_are_checked_too() {
    let storage = official();
    let asked = |value: Value| -> Parameters { [("largo_mm".to_string(), value)].into() };
    let e = resolve_in(&storage, "pernos/hexagonal-iso4017@1.1", asked(json!(61))).unwrap_err();
    assert_eq!(e.error.code(), ErrorCode::LibraryReference);
    assert_eq!(e.field, "parametros.largo_mm");
    let ok = resolve_in(&storage, "pernos/hexagonal-iso4017@1.1", asked(json!(65))).unwrap();
    assert_eq!(ok.root.parameters["largo_mm"], json!(65));
}

#[test]
fn a_reference_to_what_is_not_there_is_a_reference_error() {
    let mut asking = valve();
    asking["componentes"][0]["ref"] = json!("pernos/hexagonal-iso4017@2");
    let storage = with(official(), "oficial", &asking);
    let e = refused(&storage, "valvulas/compuerta-bridada@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryReference);
    assert_eq!(e.field, "componentes[0].ref");
    assert!(e.file.is_some());
    let e = refused(&official(), "empresa/valvulas/compuerta-bridada@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryReference);
    assert_eq!(e.field, "ref");
}

#[test]
fn a_join_to_a_connection_that_is_not_there_is_a_reference_error() {
    let mut joined = room();
    joined["uniones"] = json!([{ "a": "valvula_1.salida", "b": "valvula_2.lateral" }]);
    let storage = with(official(), "oficial", &joined);
    let e = refused(&storage, "salas/camara-prueba@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryReference);
    assert_eq!(e.field, "uniones[0].b");
    assert!(e.error.to_string().contains("entrada, salida"), "{e:?}");
}

/// A room of `level` with one component: `quantity` of `what`, not drawn.
fn holding(id: &str, level: u8, what: &str, quantity: u64) -> Value {
    element(
        id,
        "1.0",
        level,
        json!([{ "parte": "carga", "ref": what, "cantidad": quantity }]),
    )
}

#[test]
fn more_than_a_million_resolved_instances_is_too_large() {
    let at = |quantity: u64, what: &str| {
        let storage = with(
            official(),
            "oficial",
            &holding("salas/carga", 2, what, quantity),
        );
        resolve_in(&storage, "salas/carga@1.0", Parameters::new())
    };
    let bolts = "oficial/pernos/hexagonal-iso4017@1.1";
    assert_eq!(at(1_000_000, bolts).unwrap().instances(), 1_000_000);
    let e = at(1_000_001, bolts).unwrap_err();
    assert_eq!(e.error.code(), ErrorCode::LibraryAssemblyTooLarge);
    // Each valve is itself and its eight bolts: the quantities multiply down the tree.
    let valves = "oficial/valvulas/compuerta-bridada@1.0";
    assert_eq!(at(111_111, valves).unwrap().instances(), 999_999);
    let e = at(111_112, valves).unwrap_err();
    assert_eq!(e.error.code(), ErrorCode::LibraryAssemblyTooLarge);
    let e = at(u64::MAX, valves).unwrap_err();
    assert_eq!(e.error.code(), ErrorCode::LibraryAssemblyTooLarge);
}

/// A chain of `links` level-1 elements, each holding the next; the last holds nothing.
fn chain(links: usize) -> MemoryStorage {
    (0..links).fold(MemoryStorage::new(), |storage, i| {
        let id = format!("cadena/e{i}");
        let manifest = if i + 1 < links {
            holding(&id, 1, &format!("cadena/e{}@1.0", i + 1), 1)
        } else {
            element(&id, "1.0", 1, json!([]))
        };
        with(storage, "oficial", &manifest)
    })
}

#[test]
fn more_than_six_levels_of_references_is_too_large() {
    let deepest = resolve_in(&chain(7), "cadena/e0@1.0", Parameters::new()).unwrap();
    assert_eq!(deepest.depth(), MAX_ASSEMBLY_DEPTH);
    let e = refused(&chain(8), "cadena/e0@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryAssemblyTooLarge, "{e:?}");
    // Cut on entering the seventh level, naming the chain, before reading any deeper: an
    // endless chain never runs out of stack.
    let message = e.error.to_string();
    assert!(message.contains("cadena/e0@1.0» › «"), "{message}");
    assert!(message.contains("cadena/e7"), "{message}");
    // Read from below first, the same element is too deep when it hangs lower.
    let deep = resolve_in(&chain(8), "cadena/e1@1.0", Parameters::new()).unwrap();
    assert_eq!(deep.depth(), MAX_ASSEMBLY_DEPTH);
}

#[test]
fn an_element_read_below_is_measured_again_where_it_hangs() {
    let mut storage = chain(7);
    let top = element(
        "cadena/arriba",
        "1.0",
        1,
        json!([
            { "parte": "corta", "ref": "cadena/e6@1.0", "cantidad": 1 },
            { "parte": "larga", "ref": "cadena/e0@1.0", "cantidad": 1 }
        ]),
    );
    storage = with(storage, "oficial", &top);
    let e = refused(&storage, "cadena/arriba@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryAssemblyTooLarge, "{e:?}");
    assert!(e.error.to_string().contains("cadena/e5"), "{e:?}");
}

#[test]
fn a_manifest_that_is_not_the_contract_or_not_its_folder_is_refused() {
    let storage = official().with(
        PathBuf::from("oficial/valvulas/rota/1.0").join(MANIFEST_FILE),
        b"{\"schema\": \"redes.biblioteca/1\", \"nivel\": 1}".to_vec(),
    );
    let e = refused(&storage, "valvulas/rota@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryElementInvalid);
    let mut elsewhere = valve();
    elsewhere["id"] = json!("valvulas/otra");
    let storage = official().with(
        PathBuf::from("oficial/valvulas/movida/1.0").join(MANIFEST_FILE),
        serde_json::to_vec(&elsewhere).unwrap(),
    );
    let e = refused(&storage, "valvulas/movida@1.0");
    assert_eq!(e.error.code(), ErrorCode::LibraryElementInvalid);
}
