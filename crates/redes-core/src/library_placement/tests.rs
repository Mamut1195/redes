use std::path::Path;

use super::*;
use crate::base::SourceCrs;
use crate::ingest::import_plan_text;
use crate::pinned_element::{NodeElement, PinnedSheet, PinnedTreeElement};
use crate::sources::FuentesMemoria;

pub(crate) const VALVE: &str = "oficial/valvulas/compuerta-bridada@1.0";

/// A gate valve VL-111 between two chambers on a DN 150 line that runs `azimuth_deg` from CA-1
/// through the valve to CA-2, with the axis at 2500 m.
pub(crate) fn line_through_valve(azimuth_deg: f64) -> Project {
    let (s, c) = azimuth_deg.to_radians().sin_cos();
    let at = |d: f64| (760_000.0 + d * c, 9_796_000.0 + d * s);
    let (a, v, b) = (at(-10.0), at(0.0), at(10.0));
    let plan = serde_json::json!({
        "schema": "redes.plan/1",
        "proyecto": { "nombre": "Válvula", "crs": "EPSG:32717", "fuente_app": "Civil 3D" },
        "objetos": [
            { "tipo": "nodo", "codigo": "CA-1", "familia": "agua.camara", "e": a.0, "n": a.1, "cota": 2499.0 },
            { "tipo": "nodo", "codigo": "VL-111", "familia": "agua.valvula", "subtipo": "compuerta",
              "e": v.0, "n": v.1, "cota_eje": 2500.0,
              "attrs": { "diametro_nominal": 150 } },
            { "tipo": "nodo", "codigo": "CA-2", "familia": "agua.camara", "e": b.0, "n": b.1, "cota": 2499.0 },
            { "tipo": "arco", "codigo": "TB-1", "familia": "agua.tuberia", "desde": "CA-1", "hasta": "VL-111",
              "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[a.0, a.1, 2500.0], [v.0, v.1, 2500.0]] },
            { "tipo": "arco", "codigo": "TB-2", "familia": "agua.tuberia", "desde": "VL-111", "hasta": "CA-2",
              "diametro_mm": 150, "referencia_z": "eje",
              "vertices": [[v.0, v.1, 2500.0], [b.0, b.1, 2500.0]] }
        ]
    });
    let mut p = Project::new("Válvula", "EPSG:32717");
    import_plan_text(
        &mut p,
        &FuentesMemoria::new(),
        &plan.to_string(),
        Path::new("plan.json"),
        &SourceCrs::default(),
    )
    .unwrap();
    p
}

fn connection(name: &str, x: f64, dn_mm: u32) -> PinnedConnection {
    PinnedConnection {
        name: name.into(),
        pos: [x, 0.0, 0.0],
        axis: [x.signum(), 0.0, 0.0],
        dn_mm: Some(dn_mm),
        joint: "brida".into(),
    }
}

fn valve(connections: Vec<PinnedConnection>) -> PinnedElement {
    PinnedElement {
        name: "Válvula de compuerta".into(),
        level: 1,
        redes_family: Some("agua.valvula".into()),
        subtype: Some("compuerta".into()),
        licence: "CC-BY-4.0".into(),
        author: "Redes".into(),
        model: Some("biblioteca/elementos/0123456789abcdef/modelo.glb".into()),
        sheet: PinnedSheet::default(),
        connections,
        support: None,
        tree: vec![PinnedTreeElement {
            reference: VALVE.into(),
            level: 1,
            fingerprint: "0123456789abcdef0123".into(),
            files: Vec::new(),
        }],
        copies: Default::default(),
    }
}

fn pin(p: &mut Project, element: PinnedElement) {
    p.elementos.insert(VALVE.into(), element);
    p.node_by_code_mut("VL-111").unwrap().elemento = Some(NodeElement {
        asked: VALVE.into(),
        pinned: Some(VALVE.into()),
        ..NodeElement::default()
    });
}

fn placed(p: &Project) -> ElementPlacement {
    element_placement(p, p.node_by_code("VL-111").unwrap()).unwrap()
}

#[test]
fn the_valve_turns_to_its_pipes_and_each_pipe_meets_its_mouth() {
    for azimuth in [0.0, 30.0, 90.0, 200.0] {
        let mut p = line_through_valve(azimuth);
        let paths: Vec<_> = p.links.iter().map(|l| l.path.clone()).collect();
        pin(
            &mut p,
            valve(vec![
                connection("entrada", -0.105, 150),
                connection("salida", 0.105, 150),
            ]),
        );
        let at = placed(&p);
        assert!(
            normalised(at.rotation_deg - azimuth).abs() < 1e-6,
            "{azimuth}: {}",
            at.rotation_deg
        );
        assert_eq!(
            at.met,
            vec![
                ("entrada".to_string(), "TB-1".to_string()),
                ("salida".to_string(), "TB-2".to_string())
            ],
            "the water goes in at the inlet"
        );
        assert!(at.free_connections.is_empty() && at.unmet_links.is_empty());
        assert_eq!(at.anchors["entrada__TB-1"], [-0.105, 0.0, 0.0]);
        assert!((at.base_m - 2500.0).abs() < 1e-9, "on the pipes' axis");
        let after: Vec<_> = p.links.iter().map(|l| l.path.clone()).collect();
        assert_eq!(after, paths, "no vertex of the design moves (D46 P1)");
    }
}

#[test]
fn a_pipe_of_another_dn_meets_no_connection_and_a_mouth_stays_free() {
    let mut p = line_through_valve(0.0);
    pin(
        &mut p,
        valve(vec![
            connection("entrada", -0.105, 150),
            connection("salida", 0.105, 200),
        ]),
    );
    let at = placed(&p);
    assert_eq!(at.unmet_links, vec!["TB-2".to_string()]);
    assert_eq!(at.free_connections, vec!["salida".to_string()]);
}

/// A connection whose mouth sits `z` above the element's origin.
fn raised(name: &str, x: f64, z: f64, dn_mm: u32) -> PinnedConnection {
    PinnedConnection {
        pos: [x, 0.0, z],
        ..connection(name, x, dn_mm)
    }
}

/// The valve of the chain demo (D149): mouths 0.10 m above its origin, its support at the origin,
/// and the node's invert 0.6 m under the drawn axis of its pipes (2500 m).
pub(crate) fn flanged_valve_over_a_deep_invert() -> Project {
    let mut p = line_through_valve(0.0);
    p.node_by_code_mut("VL-111").unwrap().z_invert = 2499.4;
    let mut element = valve(vec![
        raised("entrada", -0.14, 0.10, 150),
        raised("salida", 0.14, 0.10, 150),
    ]);
    element.support = Some([0.0, 0.0, 0.0]);
    pin(&mut p, element);
    p
}

/// CA-01 (D149): with its connections met by its pipes the element puts its mouths on their drawn
/// axis, whatever its support asks; the support's height is only told as the difference.
#[test]
fn ca01_met_pipes_put_the_mouths_on_their_axis_and_the_support_is_only_told() {
    let p = flanged_valve_over_a_deep_invert();
    let before = serde_json::to_string(&p).unwrap();
    let at = placed(&p);
    for (anchor, mouth) in [("entrada__TB-1", -0.14), ("salida__TB-2", 0.14)] {
        let a = at.anchors[anchor];
        assert_eq!(a, [mouth, 0.0, 0.10], "{anchor} keeps its name and mouth");
        let height = at.base_m + f64::from(a[2]);
        assert!(
            (height - 2500.0).abs() < 1e-3,
            "{anchor} on the axis of its pipe: {height}"
        );
    }
    assert_eq!(at.anchors[ANCLA_SOLERA], [0.0, 0.0, 0.0]);
    assert_eq!(
        at.placed_by,
        PlacedBy::PipeAxes(vec!["TB-1".into(), "TB-2".into()])
    );
    let offset = at.support_offset_m.expect("support and pipes: two heights");
    assert!(
        (offset - (2499.4 - 2499.9)).abs() < 1e-9,
        "the support would sit it 0.50 m lower: {offset}"
    );
    assert_eq!(
        serde_json::to_string(&p).unwrap(),
        before,
        "no vertex nor height of the project changes (D46 P1)"
    );
}

/// CA-02: with no connection met by a pipe the support goes to the node's invert; without support
/// either, the origin does.
#[test]
fn ca02_without_met_pipes_the_support_goes_to_the_invert_and_names_its_anchor() {
    let mut p = line_through_valve(0.0);
    let mut element = valve(vec![raised("entrada", -0.105, 0.10, 200)]);
    element.support = Some([0.0, 0.0, -0.4]);
    pin(&mut p, element);
    let node = p.node_by_code("VL-111").unwrap();
    let at = placed(&p);
    assert!(at.met.is_empty(), "no pipe of its DN: {:?}", at.met);
    assert!((at.base_m - (node.z_invert + 0.4)).abs() < 1e-9);
    assert_eq!(at.anchors[ANCLA_SOLERA], [0.0, 0.0, -0.4]);
    assert_eq!(at.placed_by, PlacedBy::Support);
    assert_eq!(at.support_offset_m, None);

    p.elementos.get_mut(VALVE).unwrap().support = None;
    let node = p.node_by_code("VL-111").unwrap();
    let at = placed(&p);
    assert!((at.base_m - node.z_invert).abs() < 1e-9);
    assert_eq!(at.placed_by, PlacedBy::Invert);
    assert!(!at.anchors.contains_key(ANCLA_SOLERA));
    assert_eq!(at.support_offset_m, None);
}

/// FIA (D149): mouths whose pipes run at different axes sit on the average; a pipe without a
/// drawn height at the node does not enter it, nor gives a NaN.
#[test]
fn mouths_on_different_axes_sit_on_the_average_and_a_pipe_without_height_is_left_out() {
    let mut p = flanged_valve_over_a_deep_invert();
    let tb2 = p.links.iter_mut().find(|l| l.code == "TB-2").unwrap();
    for q in &mut tb2.path {
        q.z = 2500.2;
    }
    let at = placed(&p);
    assert!(
        (at.base_m - (2500.1 - 0.10)).abs() < 1e-9,
        "the average of both axes: {}",
        at.base_m
    );

    let tb2 = p.links.iter_mut().find(|l| l.code == "TB-2").unwrap();
    tb2.sin_dato.push(crate::model::COTA_SOLERA.into());
    let at = placed(&p);
    assert!(at.base_m.is_finite());
    assert!(
        (at.base_m - (2500.0 - 0.10)).abs() < 1e-9,
        "only TB-1 gives a height: {}",
        at.base_m
    );
    assert_eq!(at.placed_by, PlacedBy::PipeAxes(vec!["TB-1".into()]));

    let tb2 = p.links.iter_mut().find(|l| l.code == "TB-2").unwrap();
    tb2.sin_dato.retain(|k| k != crate::model::COTA_SOLERA);
    let salida = &mut p.elementos.get_mut(VALVE).unwrap().connections[1];
    salida.pos[2] = f64::NAN;
    let at = placed(&p);
    assert!(
        (at.base_m - (2500.0 - 0.10)).abs() < 1e-9,
        "a mouth without height gives none: {}",
        at.base_m
    );
    assert_eq!(at.placed_by, PlacedBy::PipeAxes(vec!["TB-1".into()]));
}

#[test]
fn only_a_pinned_element_with_a_model_is_drawn_and_its_piece_is_shared() {
    let mut p = line_through_valve(0.0);
    let node = p.node_by_code("VL-111").unwrap().clone();
    assert_eq!(element_placement(&p, &node), None);
    assert_eq!(drawn_piece_id(&p, &node), None);
    pin(&mut p, valve(vec![connection("entrada", -0.105, 150)]));
    let node = p.node_by_code("VL-111").unwrap();
    assert_eq!(
        drawn_piece_id(&p, node).as_deref(),
        Some("elemento:oficial/valvulas/compuerta-bridada@1.0")
    );
    let pieces = element_pieces(&p, Path::new("proyecto"));
    assert_eq!(pieces.len(), 1);
    assert!(draws_element(&pieces[0]));
    assert!(
        Path::new(&pieces[0].archivo)
            .ends_with("proyecto/biblioteca/elementos/0123456789abcdef/modelo.glb")
    );
    p.elementos.get_mut(VALVE).unwrap().model = None;
    let node = p.node_by_code("VL-111").unwrap();
    assert_eq!(drawn_piece_id(&p, node), None, "without mesh: the fallback");
    assert!(element_pieces(&p, Path::new("proyecto")).is_empty());
}
