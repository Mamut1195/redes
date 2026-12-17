use super::*;
use crate::model::{COTA_TAPA, DIAMETRO_NOMINAL};

fn chain() -> Project {
    crate::demo_cadena::cadena().unwrap()
}

fn datum(valor: f64, unidad: &str, fuente: &str) -> Dato {
    Dato {
        valor,
        unidad: unidad.into(),
        fuente: fuente.into(),
    }
}

/// ING (D4): over every object of the chain, a figure carries its source and a missing value
/// reads `—` with no figure behind it.
#[test]
fn every_figure_of_the_chain_has_its_source_and_a_missing_one_reads_a_dash() {
    let p = chain();
    let codes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.code.clone())
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .map(|l| l.code.clone()),
        );
    for code in codes {
        let card = object_card(&p, None, &code).unwrap();
        for r in card.sections.iter().flat_map(|s| &s.rows) {
            match &r.value {
                None => {
                    assert!(r.text.starts_with(SIN_DATO), "{code} {}: {r:?}", r.key);
                    assert_eq!(r.unit, None, "{code} {}", r.key);
                }
                Some(CardValue::Number(x)) => {
                    assert!(x.is_finite(), "{code} {}", r.key);
                    assert!(
                        r.source.as_deref().is_some_and(|s| !s.trim().is_empty()),
                        "{code} {}: a figure without source",
                        r.key
                    );
                }
                Some(CardValue::Text(_)) => assert_ne!(r.text, SIN_DATO, "{code} {}", r.key),
            }
        }
    }
}

/// CA-01: a link's ends are the codes of its nodes, in the header and in «Desde» and «Hasta».
#[test]
fn a_link_names_its_ends() {
    let p = chain();
    let l = p.link_by_code("TB-112").unwrap();
    let card = object_card(&p, None, "tb-112").unwrap();
    let from = p.node(l.from).unwrap().code.clone();
    let to = p.node(l.to).unwrap().code.clone();
    assert_eq!(card.kind, CardKind::Link);
    assert_eq!(card.from.as_deref(), Some(from.as_str()));
    assert_eq!(card.to.as_deref(), Some(to.as_str()));
    assert_eq!(card.row("inspector-desde").unwrap().text, from);
    assert_eq!(card.row("inspector-hasta").unwrap().text, to);
    let node = object_card(&p, None, &from).unwrap();
    assert_eq!(
        (node.kind, node.from, node.to),
        (CardKind::Node, None, None)
    );
    assert!(object_card(&p, None, "NO-EXISTE").is_none());
}

/// CA-02: a link without a declared DN has no figure and reads `—`; with one, its figure in mm.
#[test]
fn a_link_without_dn_reads_a_dash() {
    let mut p = chain();
    let card = object_card(&p, None, "TB-112").unwrap();
    let dn = card.row("inspector-dn").unwrap();
    let declared = p.link_by_code("TB-112").unwrap().dn().unwrap();
    assert_eq!(dn.text, format!("DN {declared}"));
    assert_eq!(dn.value, Some(CardValue::Number(f64::from(declared))));
    assert_eq!(dn.unit.as_deref(), Some("mm"));
    let pipe = p.links.iter_mut().find(|l| l.code == "TB-112").unwrap();
    pipe.sin_dato.push(DIAMETRO_NOMINAL.into());
    let card = object_card(&p, None, "TB-112").unwrap();
    let dn = card.row("inspector-dn").unwrap();
    assert_eq!(
        (dn.text.as_str(), &dn.value, &dn.source),
        (SIN_DATO, &None, &None)
    );
}

/// CA-03: latitude and longitude only when the project's CRS gives them, never guessed.
#[test]
fn latitude_and_longitude_only_with_a_readable_crs() {
    let mut p = chain();
    let card = object_card(&p, None, "PZ-201").unwrap();
    let latitude = card.row("inspector-latitud").unwrap();
    assert!(latitude.label.starts_with("Latitud ("), "{latitude:?}");
    assert_eq!(latitude.unit.as_deref(), Some("°"));
    assert!(card.row("inspector-longitud").is_some());
    p.crs = String::new();
    let card = object_card(&p, None, "PZ-201").unwrap();
    assert!(card.row("inspector-latitud").is_none());
    assert!(card.row("inspector-longitud").is_none());
    p.crs = "EPSG:4326".into();
    let card = object_card(&p, None, "PZ-201").unwrap();
    assert!(
        card.row("inspector-latitud").is_none(),
        "geographic: no project CRS"
    );
}

/// CA-03: a missing rim stays missing: `—`, no figure, no source.
#[test]
fn a_missing_elevation_is_never_filled() {
    let mut p = chain();
    p.node_by_code_mut("PZ-201")
        .unwrap()
        .sin_dato
        .push(COTA_TAPA.into());
    let card = object_card(&p, None, "PZ-201").unwrap();
    let rim = card.row("inspector-cota-tapa").unwrap();
    assert_eq!((rim.text.as_str(), &rim.value), (SIN_DATO, &None));
    let missing = card.row("procedencia-sin-dato").unwrap();
    assert_eq!(missing.text, "Sin dato en el origen: cota_tapa");
    let rim_attribute = card.row("attr-cota_tapa").unwrap();
    assert_eq!(rim_attribute.value, None);
}

/// CA-08: the attributes in the inspector's order, declared first, under «N de M declarados».
#[test]
fn the_attributes_go_declared_first_under_their_count() {
    let p = chain();
    let n = p.node_by_code("PZ-201").unwrap();
    let card = object_card(&p, None, "PZ-201").unwrap();
    let attributes = node_attributes(&p, n);
    let section = card.sections.iter().find(|s| s.key == "atributos").unwrap();
    let declared = attributes.iter().filter(|r| r.value.is_some()).count();
    assert!(declared > 0 && declared < attributes.len());
    assert_eq!(
        section.rows[0].text,
        format!("Atributos ({declared} de {} declarados)", attributes.len())
    );
    let keys: Vec<&str> = section.rows[1..].iter().map(|r| r.key.as_str()).collect();
    let expected: Vec<String> = attributes
        .iter()
        .map(|r| format!("attr-{}", r.key))
        .collect();
    assert_eq!(keys, expected);
    let first_missing = section.rows[1..].iter().position(|r| r.value.is_none());
    assert_eq!(first_missing, Some(declared));
    let solera = card.row("attr-cota_solera").unwrap();
    assert_eq!(solera.value, n.cota_solera().map(CardValue::Number));
    assert_eq!(solera.unit.as_deref(), Some("m"));
}

/// CA-08: imported data with their own unit and source, the weight with the density's source or
/// `—` and why, and a flume's undeclared function `—`.
#[test]
fn imported_data_weight_and_the_flume_function() {
    let mut p = chain();
    let flume = p.node_by_code_mut("AF-001").unwrap();
    flume.attrs.remove("funcion");
    flume.datos = BTreeMap::from([
        (
            "volumen_m3".to_string(),
            datum(12.5, "m3", "SWMM (red.inp)"),
        ),
        ("densidad".to_string(), datum(2.4, "t/m3", "memoria")),
        (
            "numero_bombas".to_string(),
            datum(2.0, "", "SWMM (red.inp)"),
        ),
    ]);
    let card = object_card(&p, None, "AF-001").unwrap();
    let volume = card.row("dato-volumen_m3").unwrap();
    assert_eq!(volume.value, Some(CardValue::Number(12.5)));
    assert_eq!(volume.unit.as_deref(), Some("m3"));
    assert_eq!(volume.source.as_deref(), Some("SWMM (red.inp)"));
    assert_eq!(card.row("dato-numero_bombas").unwrap().unit, None);
    let weight = card.row("inspector-peso").unwrap();
    assert_eq!(weight.value, Some(CardValue::Number(30.0)));
    assert_eq!(weight.unit.as_deref(), Some("t"));
    assert_eq!(weight.source.as_deref(), Some("memoria"));
    let function = card.row("aforador-funcion").unwrap();
    assert_eq!((function.text.as_str(), &function.value), (SIN_DATO, &None));

    p.node_by_code_mut("AF-001")
        .unwrap()
        .datos
        .remove("densidad");
    let card = object_card(&p, None, "AF-001").unwrap();
    let weight = card.row("inspector-peso").unwrap();
    assert_eq!((&weight.value, &weight.source), (&None, &None));
    assert!(weight.text.starts_with(SIN_DATO), "{weight:?}");
    assert!(
        object_card(&p, None, "PZ-201")
            .unwrap()
            .row("aforador-funcion")
            .is_none()
    );
}

/// The lengths carry the figure their text shows, and the pipe its own fields.
#[test]
fn the_lengths_and_fields_of_a_link_carry_their_figures() {
    let p = chain();
    let l = p.link_by_code("TB-112").unwrap();
    let card = object_card(&p, None, "TB-112").unwrap();
    let plan = card.row("longitud-longitud_planta").unwrap();
    assert_eq!(plan.text, format!("{:.2} m", l.length_2d()));
    let Some(CardValue::Number(shown)) = plan.value else {
        panic!("{plan:?}")
    };
    assert_eq!(format!("{shown:.2} m"), plan.text);
    let vertices = card.row("tramo-vertices").unwrap();
    assert_eq!(vertices.value, Some(CardValue::Number(l.path.len() as f64)));
    assert!(card.row("tramo-referencia_z").is_some());
    assert!(
        card.row("inspector-longitud-nota")
            .unwrap()
            .text
            .contains("sin factor de escala")
    );
}
