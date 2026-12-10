//! The breakdown of the joints (F24-25b, D112, D113, D117): the bolting and gasket of each flanged
//! joint counted once with its source, `—` without one, a discrepancy when the faces differ, the
//! ring at a fitting's socket, and `validar` saying what is missing.

mod comun;
use comun::scratch_dir;

use std::path::{Path, PathBuf};

use redes_core::breakdown::{BillRow, project_bill};
use redes_core::catalogue::{Assignment, Network, import_catalogue_text};
use redes_core::joint_breakdown::{JointCount, project_joints};
use redes_core::model::Project;
use redes_core::validar::{Hallazgo, Severidad, validar};
use serde_json::{Value, json};

const E0: f64 = 760_000.0;
const N0: f64 = 9_796_000.0;
const PN10: &str = "EN 1092-1 PN 10";
const PN16: &str = "EN 1092-1 PN 16";

fn tempfile(name: &str, v: &Value) -> PathBuf {
    let path = scratch_dir("despiece_uniones").join(name);
    std::fs::write(&path, v.to_string()).unwrap();
    path
}

fn import(objects: Vec<Value>) -> Project {
    let plan = json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "uniones", "crs": "EPSG:32717" },
        "objetos": objects,
    });
    let mut p = Project::new("uniones", "EPSG:32717");
    let path = tempfile("plan.json", &plan);
    let rep =
        redes_core::ingest::import_plan(&mut p, &redes_core::sources::FuentesDisco, &path).unwrap();
    assert!(rep.descartados.is_empty(), "{:?}", rep.descartados);
    p
}

fn adapter(code: &str, i: f64, extra: Value) -> Value {
    let mut attrs = json!({ "material": "hierro_ductil", "diametro_nominal": 150.0,
        "longitud_cara_a_cara": 0.2, "diametro_brida": 285.0, "taladrado": PN10 });
    attrs
        .as_object_mut()
        .unwrap()
        .extend(extra.as_object().unwrap().clone());
    json!({ "tipo": "nodo", "codigo": code, "familia": "comun.accesorio",
            "subtipo": "adaptador_brida_espiga", "e": E0 + 10.0 * i, "n": N0, "cota": 2500.0,
            "attrs": attrs })
}

fn flanged_link(code: &str, from: &str, to: &str, drilling: &str) -> Value {
    json!({ "tipo": "arco", "codigo": code, "familia": "agua.tuberia", "desde": from,
            "hasta": to, "diametro_mm": 150,
            "attrs": { "material": "hierro_ductil", "tipo_junta": "bridada", "taladrado": drilling } })
}

/// A gate valve between two flange adapters, joined by two flanged spools: four flanged joints.
fn valve_between_adapters(second_drilling: &str, adapter_extra: Value) -> Project {
    import(vec![
        adapter("AB-01", 0.0, adapter_extra.clone()),
        json!({ "tipo": "nodo", "codigo": "VL-01", "familia": "agua.valvula", "subtipo": "compuerta",
                "e": E0 + 10.0, "n": N0, "cota": 2500.0,
                "attrs": { "material": "hierro_ductil", "diametro_nominal": 150.0, "taladrado": PN10 } }),
        adapter("AB-02", 2.0, adapter_extra),
        flanged_link("TB-01", "AB-01", "VL-01", PN10),
        flanged_link("TB-02", "VL-01", "AB-02", second_drilling),
    ])
}

/// The user's flange standard (D116). Test data: the SolidCraft pilot's figures
/// (skills/redes-modelado/references/solidcraft.md), not a table of the app.
fn flange_standard() -> String {
    let sourced = |valor: f64, unidad: &str, referencia: &str| json!({ "valor": valor, "unidad": unidad, "referencia": referencia });
    json!({
        "schema": "redes.catalogo/1",
        "fabricante": "Norma de bridas del usuario (dato de prueba)",
        "linea": "Taladrado PN 10 (dato de prueba)",
        "norma": "EN 1092-1",
        "material": "hierro_ductil",
        "trazado": "rigido",
        "unidad_dn": "mm",
        "fuente": { "documento": "dato de prueba: piloto SolidCraft (F24-30)", "edicion": "09/12" },
        "tubos": [],
        "accesorios": [],
        "bridas": [{
            "dn": 150,
            "taladrado": PN10,
            "referencia": "dato de prueba, brida DN 150 del piloto",
            "numero_pernos": sourced(8.0, "u", "dato de prueba: 8×M20 del piloto"),
            "diametro_pernos": { "valor": 20, "unidad": "mm", "referencia": "dato de prueba: M20 del piloto", "material": "acero" },
            "largo_pernos": sourced(80.0, "mm", "dato de prueba: BOM del piloto, M20x80"),
            "tuercas_por_perno": sourced(1.0, "u", "dato de prueba: una tuerca por perno"),
            "arandelas_por_perno": sourced(2.0, "u", "dato de prueba: dos arandelas por perno"),
            "empaque": { "valor": 3, "unidad": "mm", "referencia": "dato de prueba: empaque del piloto", "material": "EPDM" },
        }],
    })
    .to_string()
}

fn with_standard(p: &mut Project) {
    import_catalogue_text(
        p,
        &flange_standard(),
        Path::new("bridas.catalogo.json"),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
}

fn line<'a>(rows: &'a [BillRow], name: &str) -> &'a BillRow {
    rows.iter()
        .find(|r| r.name == name)
        .unwrap_or_else(|| panic!("no bill line «{name}»: {rows:?}"))
}

fn joint<'a>(joints: &'a [JointCount], id: &str) -> &'a JointCount {
    joints
        .iter()
        .find(|j| j.id == id)
        .unwrap_or_else(|| panic!("no joint {id}: {joints:?}"))
}

fn findings(p: &Project, rule: &str) -> Vec<Hallazgo> {
    validar(p, &Default::default(), Some(&[rule])).hallazgos
}

const JOINTS: [&str; 4] = [
    "AB-01 ↔ TB-01",
    "VL-01 ↔ TB-01",
    "VL-01 ↔ TB-02",
    "AB-02 ↔ TB-02",
];

/// A per-object sum would count the valve's bolts with each adapter's: each joint counts its 8
/// bolts once, with the standard's reference, and the bill adds the joints, not the pieces.
#[test]
fn each_flanged_joint_counts_its_bolts_once_with_their_source() {
    let mut p = valve_between_adapters(PN10, json!({}));
    with_standard(&mut p);
    let joints = project_joints(&p);
    assert_eq!(joints.len(), 4, "{joints:?}");
    for id in JOINTS {
        let j = joint(&joints, id);
        let bolts = j.rows.iter().find(|r| r.name == "pernos").unwrap();
        assert_eq!(bolts.quantity, Some(8.0), "{id}");
        assert_eq!(bolts.description, "perno de brida ⌀20 mm × 80 mm");
        assert_eq!(bolts.class.as_deref(), Some(PN10));
        assert!(
            bolts
                .source
                .as_deref()
                .unwrap()
                .ends_with("dato de prueba: 8×M20 del piloto"),
            "{bolts:?}"
        );
        assert!(j.missing.is_empty(), "{id}: {:?}", j.missing);
    }
    let bill = project_bill(&p, None);
    let bolts = line(&bill.rows, "pernos");
    assert_eq!((bolts.quantity, bolts.objects), (Some(32.0), 4));
    assert_eq!(bolts.material.as_deref(), Some("acero"));
    assert_eq!(line(&bill.rows, "tuercas").quantity, Some(32.0));
    assert_eq!(line(&bill.rows, "arandelas").quantity, Some(64.0));
    let gasket = line(&bill.rows, "empaque");
    assert_eq!(
        (gasket.quantity, gasket.material.as_deref()),
        (Some(4.0), Some("EPDM"))
    );
    assert_eq!(
        bill.rows.iter().filter(|r| r.name == "pernos").count(),
        1,
        "one line for one bolt spec"
    );
    assert!(findings(&p, "pieza_sin_especificacion").is_empty());
}

/// Without a flange source the lines are `—` with how many joints have them, never a number,
/// and `validar` names what is missing once per piece (D112 b, c).
#[test]
fn without_a_flange_source_the_lines_are_a_dash_and_validar_names_the_gap() {
    let p = valve_between_adapters(PN10, json!({}));
    let bill = project_bill(&p, None);
    for name in ["pernos", "tuercas", "arandelas", "empaque"] {
        let l = line(&bill.rows, name);
        assert_eq!((l.quantity, l.objects), (None, 4), "{name}");
        assert!(
            l.reasons
                .iter()
                .any(|r| r.contains("ningún catálogo ni norma de bridas")),
            "{l:?}"
        );
    }
    let found = findings(&p, "pieza_sin_especificacion");
    let pieces: Vec<&str> = found.iter().map(|h| h.objetos[0].as_str()).collect();
    assert_eq!(
        pieces,
        ["AB-01", "AB-02", "VL-01"],
        "one per piece: {found:?}"
    );
    for h in &found {
        assert_eq!(h.severidad, Severidad::Informativo);
        assert_eq!(
            h.falta.as_deref(),
            Some("bridas[DN 150, EN 1092-1 PN 10] (catálogo o norma de bridas)")
        );
    }
}

/// A joint whose pipe does not declare its drilling and whose piece does not either: the flange
/// is not looked up, and `validar` asks the plan for it.
#[test]
fn a_joint_without_drilling_asks_the_plan_for_it() {
    let mut p = import(vec![
        json!({ "tipo": "nodo", "codigo": "VL-01", "familia": "agua.valvula", "subtipo": "compuerta",
                "e": E0, "n": N0, "cota": 2500.0,
                "attrs": { "material": "hierro_ductil", "diametro_nominal": 150.0 } }),
        json!({ "tipo": "nodo", "codigo": "VL-02", "familia": "agua.valvula", "subtipo": "compuerta",
                "e": E0 + 10.0, "n": N0, "cota": 2500.0,
                "attrs": { "material": "hierro_ductil", "diametro_nominal": 150.0 } }),
        json!({ "tipo": "arco", "codigo": "TB-01", "familia": "agua.tuberia", "desde": "VL-01",
                "hasta": "VL-02", "diametro_mm": 150, "attrs": { "material": "hierro_ductil" } }),
    ]);
    with_standard(&mut p);
    let found = findings(&p, "pieza_sin_especificacion");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(
        found
            .iter()
            .all(|h| h.falta.as_deref() == Some("taladrado (plan)"))
    );
}

/// PN 10 against PN 16 is a discrepancy: those joints say `—` and `validar` marks them; the
/// others are still counted (D117).
#[test]
fn faces_pn_10_and_pn_16_are_a_discrepancy_not_a_count() {
    let mut p = valve_between_adapters(PN16, json!({}));
    with_standard(&mut p);
    let joints = project_joints(&p);
    for id in ["VL-01 ↔ TB-02", "AB-02 ↔ TB-02"] {
        let j = joint(&joints, id);
        assert!(j.mismatch.as_deref().unwrap().contains(PN16), "{j:?}");
        assert!(j.rows.iter().all(|r| r.quantity.is_none()), "{j:?}");
    }
    assert!(joint(&joints, "VL-01 ↔ TB-01").mismatch.is_none());
    let bill = project_bill(&p, None);
    let counted = bill
        .rows
        .iter()
        .find(|r| r.name == "pernos" && r.quantity.is_some())
        .unwrap();
    assert_eq!((counted.quantity, counted.objects), (Some(16.0), 2));
    let found = findings(&p, "brida_discrepante");
    assert_eq!(found.len(), 2, "{found:?}");
    assert!(found.iter().all(|h| h.severidad == Severidad::Aviso));
    assert_eq!(found[0].objetos, ["AB-02", "TB-02"]);
}

/// Without a catalogue row, the plan's bolt count is the next source (D139); the spec it does
/// not give is still asked for.
#[test]
fn the_plans_bolt_count_comes_after_the_catalogue() {
    let p = valve_between_adapters(PN10, json!({ "numero_pernos": 8 }));
    let joints = project_joints(&p);
    let j = joint(&joints, "AB-01 ↔ TB-01");
    let bolts = j.rows.iter().find(|r| r.name == "pernos").unwrap();
    assert_eq!(bolts.quantity, Some(8.0));
    assert_eq!(bolts.source.as_deref(), Some("plan, AB-01: numero_pernos"));
    assert!(j.missing.contains(&"diametro_pernos".to_string()), "{j:?}");
    let valve = joint(&joints, "VL-01 ↔ TB-01");
    assert_eq!(
        valve.rows[0].quantity, None,
        "the valve's plan gives no count"
    );
}

/// An air valve's flange is between its saddle and its body: one joint inside the piece.
#[test]
fn an_air_valve_counts_the_flange_on_its_saddle_once() {
    let mut p = import(vec![
        adapter("AB-01", 0.0, json!({})),
        json!({ "tipo": "nodo", "codigo": "VL-01", "familia": "agua.valvula", "subtipo": "aire",
                "e": E0 + 10.0, "n": N0, "cota": 2500.0,
                "attrs": { "material": "hierro_ductil", "diametro_nominal": 150.0, "taladrado": PN10 } }),
        adapter("AB-02", 2.0, json!({})),
        flanged_link("TB-01", "AB-01", "VL-01", PN10),
        flanged_link("TB-02", "VL-01", "AB-02", PN10),
    ]);
    with_standard(&mut p);
    let joints = project_joints(&p);
    let inside: Vec<&JointCount> = joints.iter().filter(|j| j.node == "VL-01").collect();
    assert_eq!(inside.len(), 1, "{joints:?}");
    assert_eq!(inside[0].link, None);
    assert_eq!(inside[0].rows[0].quantity, Some(8.0));
}

fn pvc_with_rings(ring: Option<Value>) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos/pvc-plastigama-presion-ec.catalogo.json");
    let mut v: Value = serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    for row in v["tubos"].as_array_mut().unwrap() {
        if row["dn"] == 110 {
            row["juntas"] = json!(["elastomerica"]);
            if let Some(ring) = &ring {
                row["anillo"] = ring.clone();
            }
        }
    }
    v.to_string()
}

fn elbow_between_pipes(ring: Option<Value>) -> Project {
    let node = |code: &str, i: f64, family: &str, ty: &str| {
        json!({ "tipo": "nodo", "codigo": code, "familia": family, "subtipo": ty,
                "e": E0 + 10.0 * i, "n": N0 + 10.0 * i * i, "cota": 2500.0,
                "attrs": { "material": "PVC", "diametro_nominal": 110.0, "angulo": 45.0,
                           "radio_curvatura": 0.2, "longitud_cara_a_cara": 0.1 } })
    };
    let link = |code: &str, from: &str, to: &str| {
        json!({ "tipo": "arco", "codigo": code, "familia": "agua.tuberia", "desde": from,
                "hasta": to, "diametro_mm": 110,
                "attrs": { "material": "PVC", "clase_tuberia": "S 16 (0,80 MPa)" } })
    };
    let mut p = import(vec![
        node("U1", 0.0, "comun.accesorio", "union"),
        node("CD-01", 1.0, "comun.accesorio", "codo"),
        node("U2", 2.0, "comun.accesorio", "union"),
        link("TB-01", "U1", "CD-01"),
        link("TB-02", "CD-01", "U2"),
    ]);
    import_catalogue_text(
        &mut p,
        &pvc_with_rings(ring),
        Path::new("pvc.catalogo.json"),
        Network::Agua,
        Assignment::Red,
    )
    .unwrap();
    p
}

/// The ring at each socket of a fitting is its joint's: one per joint with the catalogue's
/// section and source; without the section, `—` and the field named.
#[test]
fn each_socket_counts_its_ring_from_the_pipe_row() {
    let ring = json!({ "valor": 8.5, "unidad": "mm", "referencia": "dato de prueba: anillo", "material": "EPDM" });
    let p = elbow_between_pipes(Some(ring));
    let joints = project_joints(&p);
    let elbow: Vec<&JointCount> = joints.iter().filter(|j| j.node == "CD-01").collect();
    assert_eq!(elbow.len(), 2, "{joints:?}");
    for j in elbow {
        assert_eq!(j.rows.len(), 1);
        assert_eq!(j.rows[0].name, "anillo");
        assert_eq!(j.rows[0].quantity, Some(1.0));
        assert_eq!(j.rows[0].material.as_deref(), Some("EPDM"));
    }
    let bare = elbow_between_pipes(None);
    let found = findings(&bare, "pieza_sin_especificacion");
    let elbow = found.iter().find(|h| h.objetos[0] == "CD-01").unwrap();
    assert_eq!(elbow.falta.as_deref(), Some("anillo"));
}
