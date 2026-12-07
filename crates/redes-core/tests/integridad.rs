//! Network integrity in `validar` (F20-12): one fixture per defect, each reported with the place
//! to go to, and nothing repaired (D6).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};

use redes_core::base::ReglasValidacion;
use redes_core::catalogue::{Assignment, Network, import_catalogue};
use redes_core::model::Project;
use redes_core::validar::{Hallazgo, Severidad, validar};
use serde_json::{Value, json};

const E0: f64 = 760_000.0;
const N0: f64 = 9_796_000.0;
const TOLERANCE: f64 = 0.05;

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("redes-integridad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    // Tests run in parallel and several write the same catalogue: each call gets its own file.
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    dir.join(format!("{}-{name}", CALLS.fetch_add(1, Ordering::Relaxed)))
}

fn project(objects: Vec<Value>, name: &str) -> Project {
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": name, "crs": "EPSG:32717" },
        "objetos": objects,
    });
    let path = scratch(&format!("{name}.plan.json"));
    std::fs::write(&path, plan.to_string()).unwrap();
    let mut p = Project::new(name, "EPSG:32717");
    let rep =
        redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &path).unwrap();
    assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
    p
}

fn rules() -> ReglasValidacion {
    ReglasValidacion {
        tolerancia_posicion_m: Some(TOLERANCE),
        ..Default::default()
    }
}

fn findings(p: &Project, rule: &str) -> Vec<Hallazgo> {
    let only = [rule];
    validar(p, &rules(), Some(&only)).hallazgos
}

fn node(code: &str, family: &str, subtype: &str, e: f64, n: f64) -> Value {
    json!({ "tipo": "nodo", "codigo": code, "familia": family, "subtipo": subtype,
            "e": e, "n": n, "cota": 2500.0 })
}

fn piece(code: &str, family: &str, subtype: &str, e: f64, n: f64, attrs: Value) -> Value {
    let mut v = node(code, family, subtype, e, n);
    v["attrs"] = attrs;
    v
}

fn manhole(code: &str, e: f64, n: f64) -> Value {
    let mut v = node(code, "saneamiento.pozo", "inspeccion", e, n);
    v["diametro"] = json!(1.2);
    v
}

fn pipe(code: &str, family: &str, from: &str, to: &str, path: Value, attrs: Value) -> Value {
    json!({ "tipo": "arco", "codigo": code, "familia": family, "desde": from, "hasta": to,
            "diametro_mm": 110, "cota_solera_inicio": 2500.0, "cota_solera_fin": 2500.0,
            "vertices": path, "attrs": attrs })
}

fn pvc() -> Value {
    json!({ "material": "PVC", "clase_tuberia": "S 16 (0,80 MPa)", "diametro_nominal": 110.0 })
}

fn at(h: &Hallazgo) -> [f64; 2] {
    h.ubicacion.expect("navigable: with a place")
}

#[test]
fn a_pipe_end_away_from_its_node_is_a_loose_end() {
    let p = project(
        vec![
            manhole("PZ-1", E0, N0),
            manhole("PZ-2", E0 + 20.0, N0),
            pipe(
                "CL-1",
                "saneamiento.tuberia",
                "PZ-1",
                "PZ-2",
                // Starts inside PZ-1 (radius 0.6 m), ends 3 m short of PZ-2.
                json!([[E0 + 0.5, N0], [E0 + 17.0, N0]]),
                json!({}),
            ),
        ],
        "suelto",
    );
    let found = findings(&p, "extremo_suelto");
    assert_eq!(found.len(), 1, "{found:?}");
    let h = &found[0];
    assert_eq!(h.objetos, ["CL-1", "PZ-2"]);
    assert_eq!(at(h), [E0 + 17.0, N0]);
    assert!((h.medido.unwrap() - 2.4).abs() < 1e-9, "{h:?}");
    assert_eq!(h.umbral, Some(TOLERANCE));
}

#[test]
fn a_free_port_is_reported_unless_the_plan_declares_a_free_end() {
    let mut free_end = piece(
        "VL-2",
        "agua.valvula",
        "compuerta",
        E0 + 30.0,
        N0,
        json!({ "diametro_nominal": 110.0 }),
    );
    free_end["extremo_libre"] = json!(true);
    let p = project(
        vec![
            piece("AX-1", "comun.accesorio", "tee", E0, N0, pvc()),
            node("ND-1", "agua.arqueta", "medidor", E0 - 10.0, N0),
            node("ND-2", "agua.arqueta", "medidor", E0 + 10.0, N0),
            piece(
                "VL-1",
                "agua.valvula",
                "compuerta",
                E0 + 20.0,
                N0,
                json!({ "diametro_nominal": 110.0 }),
            ),
            free_end,
            pipe(
                "TB-1",
                "agua.tuberia",
                "ND-1",
                "AX-1",
                json!([[E0 - 10.0, N0], [E0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-2",
                "agua.tuberia",
                "AX-1",
                "ND-2",
                json!([[E0, N0], [E0 + 10.0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-3",
                "agua.tuberia",
                "ND-2",
                "VL-1",
                json!([[E0 + 10.0, N0], [E0 + 20.0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-4",
                "agua.tuberia",
                "ND-2",
                "VL-2",
                json!([[E0 + 10.0, N0], [E0 + 30.0, N0]]),
                pvc(),
            ),
        ],
        "puertos",
    );
    let found = findings(&p, "puerto_libre");
    let codes: Vec<&str> = found.iter().map(|h| h.objetos[0].as_str()).collect();
    assert_eq!(codes, ["AX-1", "VL-1"], "{found:?}");
    assert!(
        found[0].mensaje.contains("2 de 3 bocas"),
        "{}",
        found[0].mensaje
    );
    assert_eq!(at(&found[0]), [E0, N0]);
}

#[test]
fn a_pipe_reaching_a_port_of_another_dn_or_material_without_a_reducer_is_reported() {
    let line = |code: &str, from: &str, to: &str, a: f64, b: f64, attrs: Value| {
        let mut v = pipe(
            code,
            "agua.tuberia",
            from,
            to,
            json!([[a, N0], [b, N0]]),
            attrs,
        );
        if code == "TB-2" {
            v["diametro_mm"] = json!(160);
        }
        v
    };
    let p = project(
        vec![
            node("ND-1", "agua.arqueta", "medidor", E0 - 10.0, N0),
            piece("AX-1", "comun.accesorio", "union", E0, N0, pvc()),
            node("ND-2", "agua.arqueta", "medidor", E0 + 10.0, N0),
            piece("AX-2", "comun.accesorio", "reduccion", E0 + 20.0, N0, pvc()),
            node("ND-3", "agua.arqueta", "medidor", E0 + 30.0, N0),
            line(
                "TB-1",
                "ND-1",
                "AX-1",
                E0 - 10.0,
                E0,
                json!({ "material": "PEAD" }),
            ),
            line("TB-2", "AX-1", "ND-2", E0, E0 + 10.0, pvc()),
            line("TB-3", "ND-2", "AX-2", E0 + 10.0, E0 + 20.0, pvc()),
            line("TB-4", "AX-2", "ND-3", E0 + 20.0, E0 + 30.0, pvc()),
        ],
        "uniones",
    );
    let found: Vec<Hallazgo> = findings(&p, "union_incompatible")
        .into_iter()
        .filter(|h| h.severidad != Severidad::NoEvaluable)
        .collect();
    let pairs: Vec<&[String]> = found.iter().map(|h| h.objetos.as_slice()).collect();
    assert_eq!(pairs, [["TB-1", "AX-1"], ["TB-2", "AX-1"]], "{found:?}");
    assert!(
        found[0].mensaje.contains("material «PEAD»"),
        "{}",
        found[0].mensaje
    );
    assert!(found[1].mensaje.contains("DN 160"), "{}", found[1].mensaje);
    assert_eq!(at(&found[1]), [E0, N0]);
}

#[test]
fn a_valve_body_of_another_material_and_an_air_valve_on_a_wider_main_are_not_mismatches() {
    let iron = |dn: f64| json!({ "diametro_nominal": dn, "material": "hierro_ductil" });
    let p = project(
        vec![
            node("ND-1", "agua.arqueta", "medidor", E0, N0),
            piece(
                "VL-1",
                "agua.valvula",
                "compuerta",
                E0 + 10.0,
                N0,
                iron(110.0),
            ),
            piece("VL-2", "agua.valvula", "aire", E0 + 20.0, N0, iron(50.0)),
            node("ND-2", "agua.arqueta", "medidor", E0 + 30.0, N0),
            pipe(
                "TB-1",
                "agua.tuberia",
                "ND-1",
                "VL-1",
                json!([[E0, N0], [E0 + 10.0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-2",
                "agua.tuberia",
                "VL-1",
                "VL-2",
                json!([[E0 + 10.0, N0], [E0 + 20.0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-3",
                "agua.tuberia",
                "VL-2",
                "ND-2",
                json!([[E0 + 20.0, N0], [E0 + 30.0, N0]]),
                pvc(),
            ),
        ],
        "valvulas",
    );
    let found: Vec<Hallazgo> = findings(&p, "union_incompatible")
        .into_iter()
        .filter(|h| h.severidad != Severidad::NoEvaluable)
        .collect();
    assert!(found.is_empty(), "{found:?}");
}

fn pvc_catalogue() -> PathBuf {
    let mut v: Value = serde_json::from_str(
        &std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR"))
                .join("../../demo/catalogos/pvc-plastigama-presion-ec.catalogo.json"),
        )
        .unwrap(),
    )
    .unwrap();
    // Test data: the real sheet does not publish a joint deflection.
    for row in v["tubos"].as_array_mut().unwrap() {
        row["deflexion_junta_grados"] = json!(2.0);
    }
    let path = scratch("pvc-2.catalogo.json");
    std::fs::write(&path, v.to_string()).unwrap();
    path
}

#[test]
fn a_change_of_slope_is_judged_like_a_turn_in_plan() {
    let drop = 10.0 * 10f64.to_radians().tan();
    let mut link = pipe(
        "TB-1",
        "agua.tuberia",
        "ND-1",
        "ND-2",
        json!([
            [E0, N0, 2500.0],
            [E0 + 10.0, N0, 2500.0],
            [E0 + 20.0, N0, 2500.0 - drop]
        ]),
        pvc(),
    );
    link["cota_solera_fin"] = json!(2500.0 - drop);
    let mut p = project(
        vec![
            node("ND-1", "agua.arqueta", "medidor", E0, N0),
            node("ND-2", "agua.arqueta", "medidor", E0 + 20.0, N0),
            link,
        ],
        "vertical",
    );
    import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &pvc_catalogue(),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    let found = findings(&p, "cambio_direccion");
    assert_eq!(found.len(), 1, "{found:?}");
    let h = &found[0];
    assert_eq!(h.objetos, ["TB-1"]);
    assert!((h.medido.unwrap() - 10.0).abs() < 1e-6, "{h:?}");
    assert!(h.mensaje.contains("vertical 10.0°"), "{}", h.mensaje);
    assert_eq!(at(h), [E0 + 10.0, N0]);
}

#[test]
fn a_turn_at_a_valve_is_judged_and_one_inside_a_manhole_is_not() {
    let a = 30f64.to_radians();
    let end = [E0 + 10.0 + 10.0 * a.cos(), N0 + 10.0 * a.sin()];
    let mut p = project(
        vec![
            node("ND-1", "agua.arqueta", "medidor", E0, N0),
            piece(
                "VL-1",
                "agua.valvula",
                "compuerta",
                E0 + 10.0,
                N0,
                json!({ "diametro_nominal": 110.0, "material": "PVC" }),
            ),
            node("ND-2", "agua.arqueta", "medidor", end[0], end[1]),
            pipe(
                "TB-1",
                "agua.tuberia",
                "ND-1",
                "VL-1",
                json!([[E0, N0], [E0 + 10.0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-2",
                "agua.tuberia",
                "VL-1",
                "ND-2",
                json!([[E0 + 10.0, N0], end]),
                pvc(),
            ),
            manhole("PZ-1", E0, N0 + 50.0),
            manhole("PZ-2", E0 + 10.0, N0 + 50.0),
            manhole("PZ-3", end[0], end[1] + 50.0),
            pipe(
                "CL-1",
                "saneamiento.tuberia",
                "PZ-1",
                "PZ-2",
                json!([[E0, N0 + 50.0], [E0 + 10.0, N0 + 50.0]]),
                json!({ "material": "PVC", "clase_tuberia": "S 16 (0,80 MPa)" }),
            ),
            pipe(
                "CL-2",
                "saneamiento.tuberia",
                "PZ-2",
                "PZ-3",
                json!([[E0 + 10.0, N0 + 50.0], [end[0], end[1] + 50.0]]),
                json!({ "material": "PVC", "clase_tuberia": "S 16 (0,80 MPa)" }),
            ),
        ],
        "valvula",
    );
    import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &pvc_catalogue(),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    import_catalogue(
        &mut p,
        &redes_core::sources::FuentesDisco,
        &pvc_catalogue(),
        Network::Saneamiento,
        Assignment::Red,
    )
    .unwrap();
    let found = findings(&p, "cambio_direccion");
    assert_eq!(found.len(), 1, "only the valve: {found:?}");
    assert_eq!(found[0].objetos, ["VL-1", "TB-1", "TB-2"]);
    assert_eq!(at(&found[0]), [E0 + 10.0, N0]);
}

#[test]
fn two_objects_with_one_code_or_one_family_at_one_place_are_duplicates() {
    let mut p = project(
        vec![
            manhole("PZ-1", E0, N0),
            manhole("PZ-2", E0 + 0.01, N0),
            manhole("PZ-3", E0 + 20.0, N0),
        ],
        "duplicados",
    );
    let mut copy = p.node_by_code("PZ-3").unwrap().clone();
    copy.pos.y += 30.0;
    p.nodes.push(copy);
    let found = findings(&p, "duplicado");
    let objects: Vec<&[String]> = found.iter().map(|h| h.objetos.as_slice()).collect();
    assert_eq!(
        objects,
        [
            vec!["PZ-1".to_string(), "PZ-2".to_string()],
            vec!["PZ-3".to_string()]
        ],
        "{found:?}"
    );
    assert_eq!(at(&found[0]), [E0, N0]);
}

#[test]
fn a_piece_inside_another_that_no_pipe_joins_is_reported() {
    let p = project(
        vec![
            manhole("PZ-1", E0, N0),
            piece(
                "VL-1",
                "agua.valvula",
                "compuerta",
                E0 + 0.3,
                N0,
                json!({ "diametro_nominal": 110.0 }),
            ),
            manhole("PZ-2", E0 + 20.0, N0),
        ],
        "solapes",
    );
    let found = findings(&p, "piezas_solapadas");
    assert_eq!(found.len(), 1, "{found:?}");
    assert_eq!(found[0].objetos, ["VL-1", "PZ-1"]);
    assert_eq!(at(&found[0]), [E0 + 0.3, N0]);
}

#[test]
fn two_pipes_of_one_network_crossing_without_a_node_are_reported() {
    let p = project(
        vec![
            node("ND-1", "agua.arqueta", "medidor", E0, N0),
            node("ND-2", "agua.arqueta", "medidor", E0 + 20.0, N0),
            node("ND-3", "agua.arqueta", "medidor", E0 + 10.0, N0 - 10.0),
            node("ND-4", "agua.arqueta", "medidor", E0 + 10.0, N0 + 10.0),
            pipe(
                "TB-1",
                "agua.tuberia",
                "ND-1",
                "ND-2",
                json!([[E0, N0], [E0 + 20.0, N0]]),
                pvc(),
            ),
            pipe(
                "TB-2",
                "agua.tuberia",
                "ND-3",
                "ND-4",
                json!([[E0 + 10.0, N0 - 10.0], [E0 + 10.0, N0 + 10.0]]),
                pvc(),
            ),
            pipe(
                "TB-3",
                "agua.tuberia",
                "ND-2",
                "ND-4",
                json!([[E0 + 20.0, N0], [E0 + 10.0, N0 + 10.0]]),
                pvc(),
            ),
        ],
        "cruces",
    );
    let found = findings(&p, "cruce_sin_nodo");
    assert_eq!(found.len(), 1, "joined pipes do not cross: {found:?}");
    assert_eq!(found[0].objetos, ["TB-1", "TB-2"]);
    let [e, n] = at(&found[0]);
    assert!((e - (E0 + 10.0)).abs() < 1e-6 && (n - N0).abs() < 1e-6);
}

#[test]
fn without_the_project_tolerance_the_rules_that_need_it_say_so_once() {
    let p = project(
        vec![manhole("PZ-1", E0, N0), manhole("PZ-2", E0 + 20.0, N0)],
        "sin-tolerancia",
    );
    let report = validar(&p, &ReglasValidacion::default(), None);
    for rule in [
        "extremo_suelto",
        "piezas_solapadas",
        "cruce_sin_nodo",
        "duplicado",
    ] {
        let of_rule: Vec<&Hallazgo> = report
            .hallazgos
            .iter()
            .filter(|h| h.regla == rule)
            .collect();
        assert_eq!(of_rule.len(), 1, "{rule}: {of_rule:?}");
        assert_eq!(of_rule[0].severidad, Severidad::NoEvaluable);
        assert!(
            of_rule[0]
                .falta
                .as_deref()
                .unwrap()
                .contains("tolerancia_posicion_m"),
            "{:?}",
            of_rule[0]
        );
    }
}

/// The demo chain joins: no integrity finding at 1 cm (its end-of-line valve VL-112 declares
/// `extremo_libre`, as F17-08 drew it).
#[test]
fn the_demo_chain_has_no_integrity_defect() {
    let p = redes_core::demo_cadena::cadena().unwrap();
    let rules = ReglasValidacion {
        tolerancia_posicion_m: Some(0.01),
        ..Default::default()
    };
    let only = [
        "extremo_suelto",
        "puerto_libre",
        "union_incompatible",
        "duplicado",
        "piezas_solapadas",
        "cruce_sin_nodo",
    ];
    let report = validar(&p, &rules, Some(&only));
    assert_eq!(report.incumplen(), 0, "{:?}", report.hallazgos);
}

#[test]
fn the_piece_table_says_what_the_recipes_say() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../tools/blender");
    let mut seen = Vec::new();
    for entry in std::fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if !path.to_string_lossy().ends_with(".receta.json") {
            continue;
        }
        let recipe: Value = serde_json::from_str(&std::fs::read_to_string(&path).unwrap()).unwrap();
        let family = recipe["familia"].as_str().unwrap();
        let subtypes: Vec<String> = match (&recipe["subtipo"], &recipe["subtipos"]) {
            (Value::String(s), _) => vec![s.clone()],
            (_, Value::Array(v)) => v.iter().map(|s| s.as_str().unwrap().to_string()).collect(),
            _ => continue,
        };
        let params = recipe["parametros"].as_object().unwrap();
        let ports = params.values().find(|v| v["desde"] == "puertos");
        let any_turn = params.values().any(|v| v["desde"] == "conexiones");
        for subtype in subtypes {
            let piece = redes_core::pieces::piece_of(family, &subtype);
            if let Some(ports) = ports {
                let count = ports["por_subtipo"][&subtype].as_u64().unwrap() as usize;
                let straight = ports["recto"].as_bool().unwrap_or(false);
                match piece {
                    Some(redes_core::pieces::Piece::Ports {
                        count: c,
                        straight: s,
                        ..
                    }) => assert_eq!((c, s), (count, straight), "{family}:{subtype}"),
                    other => panic!("{family}:{subtype} has ports, table says {other:?}"),
                }
                seen.push((family.to_string(), subtype));
            } else if any_turn {
                assert_eq!(
                    piece,
                    Some(redes_core::pieces::Piece::AnyTurn),
                    "{family}:{subtype}"
                );
                seen.push((family.to_string(), subtype));
            }
        }
    }
    // Every structure and valve of the table has its recipe; fittings without one (yee, cruz,
    // tapón, unión, adaptador) count their ports by their catalogue kind.
    for (family, subtype) in redes_core::pieces::described() {
        if !redes_core::family_key::Family::Fitting.is(&family) {
            assert!(
                seen.contains(&(family.clone(), subtype.clone())),
                "{family}:{subtype} has no recipe"
            );
        }
    }
}
