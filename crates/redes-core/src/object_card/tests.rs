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
        let card = object_card(&p, None, &code, &CardContext::default()).unwrap();
        for r in card.sections.iter().flat_map(|s| &s.rows) {
            match &r.value {
                None => {
                    assert!(r.text.contains(SIN_DATO), "{code} {}: {r:?}", r.key);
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
    let card = object_card(&p, None, "tb-112", &CardContext::default()).unwrap();
    let from = p.node(l.from).unwrap().code.clone();
    let to = p.node(l.to).unwrap().code.clone();
    assert_eq!(card.kind, CardKind::Link);
    assert_eq!(card.from.as_deref(), Some(from.as_str()));
    assert_eq!(card.to.as_deref(), Some(to.as_str()));
    assert_eq!(card.row("inspector-desde").unwrap().text, from);
    assert_eq!(card.row("inspector-hasta").unwrap().text, to);
    let node = object_card(&p, None, &from, &CardContext::default()).unwrap();
    assert_eq!(
        (node.kind, node.from, node.to),
        (CardKind::Node, None, None)
    );
    assert!(object_card(&p, None, "NO-EXISTE", &CardContext::default()).is_none());
}

/// CA-02: a link without a declared DN has no figure and reads `—`; with one, its figure in mm.
#[test]
fn a_link_without_dn_reads_a_dash() {
    let mut p = chain();
    let card = object_card(&p, None, "TB-112", &CardContext::default()).unwrap();
    let dn = card.row("inspector-dn").unwrap();
    let declared = p.link_by_code("TB-112").unwrap().dn().unwrap();
    assert_eq!(dn.text, format!("DN {declared}"));
    assert_eq!(dn.value, Some(CardValue::Number(f64::from(declared))));
    assert_eq!(dn.unit.as_deref(), Some("mm"));
    let pipe = p.links.iter_mut().find(|l| l.code == "TB-112").unwrap();
    pipe.sin_dato.push(DIAMETRO_NOMINAL.into());
    let card = object_card(&p, None, "TB-112", &CardContext::default()).unwrap();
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
    let card = object_card(&p, None, "PZ-201", &CardContext::default()).unwrap();
    let latitude = card.row("inspector-latitud").unwrap();
    assert!(latitude.label.starts_with("Latitud ("), "{latitude:?}");
    assert_eq!(latitude.unit.as_deref(), Some("°"));
    assert!(card.row("inspector-longitud").is_some());
    p.crs = String::new();
    let card = object_card(&p, None, "PZ-201", &CardContext::default()).unwrap();
    assert!(card.row("inspector-latitud").is_none());
    assert!(card.row("inspector-longitud").is_none());
    p.crs = "EPSG:4326".into();
    let card = object_card(&p, None, "PZ-201", &CardContext::default()).unwrap();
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
    let card = object_card(&p, None, "PZ-201", &CardContext::default()).unwrap();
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
    let card = object_card(&p, None, "PZ-201", &CardContext::default()).unwrap();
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
    let card = object_card(&p, None, "AF-001", &CardContext::default()).unwrap();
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
    let card = object_card(&p, None, "AF-001", &CardContext::default()).unwrap();
    let weight = card.row("inspector-peso").unwrap();
    assert_eq!((&weight.value, &weight.source), (&None, &None));
    assert!(weight.text.starts_with(SIN_DATO), "{weight:?}");
    assert!(
        object_card(&p, None, "PZ-201", &CardContext::default())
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
    let card = object_card(&p, None, "TB-112", &CardContext::default()).unwrap();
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

/// CA-05: a node that asks for an element the project does not hold says «elemento no
/// encontrado» with what was asked; one that asks for none, that it has none.
#[test]
fn an_element_not_found_says_what_was_asked_and_none_says_so() {
    let mut p = chain();
    let card = object_card(&p, None, "VL-110", &CardContext::default()).unwrap();
    assert_eq!(card.element, None);
    let none = card.row("elemento-ninguno").unwrap();
    assert_eq!(none.text, NO_ELEMENT);
    assert!(card.row("elemento-no-encontrado").is_none());

    let asked = "oficial/valvulas/no-existe@1.0";
    p.node_by_code_mut("VL-110").unwrap().elemento = Some(crate::pinned_element::NodeElement {
        asked: asked.into(),
        pinned: None,
        parameters: BTreeMap::new(),
        source: String::new(),
        missing: None,
    });
    let card = object_card(&p, None, "VL-110", &CardContext::default()).unwrap();
    assert_eq!(
        card.element,
        Some(CardElement::NotFound {
            asked: asked.into(),
            source: String::new()
        })
    );
    let line = card.row("elemento-no-encontrado").unwrap();
    assert_eq!(line.text, format!("elemento no encontrado: {asked}"));
    assert_eq!(line.value, Some(CardValue::Text(asked.into())));
    let source = card.row("elemento-fuente").unwrap();
    assert_eq!((source.text.as_str(), &source.value), ("fuente: —", &None));
    assert!(card.row("elemento-ninguno").is_none());
}

/// CA-07: the catalogue section only while the project has a catalogue, and only for links and
/// pipe fittings.
#[test]
fn the_catalogue_section_needs_a_catalogue_in_the_project() {
    let mut p = chain();
    assert!(!p.catalogos.is_empty(), "the chain carries its catalogue");
    let catalogue = |p: &Project, code: &str| {
        object_card(p, None, code, &CardContext::default())
            .unwrap()
            .sections
            .iter()
            .any(|s| s.key == "catalogo")
    };
    assert!(catalogue(&p, "AX-001"));
    assert!(catalogue(&p, "TB-112"));
    assert!(!catalogue(&p, "PZ-201"), "a manhole is not a fitting");
    p.catalogos.clear();
    assert!(!catalogue(&p, "AX-001"));
    assert!(!catalogue(&p, "TB-112"));
}

/// CA-09: the history of an object as the inspector lists it, newest first and at most
/// `HISTORY_ROWS`; an object without review changes says so.
#[test]
fn the_history_is_the_inspectors() {
    let p = chain();
    let card = object_card(&p, None, "PZ-201", &CardContext::default()).unwrap();
    let history = card.sections.iter().find(|s| s.key == "historial").unwrap();
    let entries = object_history(&p, "PZ-201", HISTORY_ROWS);
    if entries.is_empty() {
        assert_eq!(history.rows[0].key, "historial-ninguno");
        assert_eq!(history.rows[0].text, NO_HISTORY);
    } else {
        let keys: Vec<String> = entries
            .iter()
            .map(|e| format!("historial-{}", e.revision))
            .collect();
        let shown: Vec<String> = history.rows.iter().map(|r| r.key.clone()).collect();
        assert_eq!(shown, keys);
    }
    let provenance = card
        .sections
        .iter()
        .find(|s| s.key == "procedencia")
        .unwrap();
    assert_eq!(
        provenance
            .rows
            .iter()
            .filter(|r| r.key.starts_with("procedencia-") && r.key != "procedencia-sin-dato")
            .count(),
        p.fuentes.len()
    );
}

/// Four survey points at the corners of a `side` metre square: two long triangles and no point
/// in the hectare at its centre.
fn four_corners(side: f64) -> crate::terrain::Terrain {
    let (e0, n0) = (500_000.0, 9_700_000.0);
    let points: Vec<String> = [(0.0, 0.0), (side, 0.0), (0.0, side), (side, side)]
        .iter()
        .enumerate()
        .map(|(i, (x, y))| {
            format!(
                r#"{{"numero":"{}","e":{:.3},"n":{:.3},"z":2400.0,"descripcion":"TN","clase":"terreno"}}"#,
                i + 1,
                e0 + x,
                n0 + y
            )
        })
        .collect();
    let json = format!(
        r#"{{"schema":"redes.topografia/1","nombre":"esquinas","crs":"EPSG:32717","datum_vertical":"egm2008","puntos":[{}],"quiebres":[],"contorno":[]}}"#,
        points.join(",")
    );
    let p = Project::new("esquinas", "EPSG:32717");
    crate::survey::survey_terrain(&p, &json, std::path::Path::new("esquinas.json"))
        .expect("the fixture imports")
        .0
}

/// CA-10: the survey's density at the node with the longest side the look gives, not the
/// default one; `—` off the surface; nothing while the context leaves it out.
#[test]
fn the_density_uses_the_longest_side_in_force() {
    let mut p = chain();
    p.terrain = Some(four_corners(600.0));
    p.origin = crate::geom::P2::new(500_000.0, 9_700_000.0);
    p.node_by_code_mut("PZ-201").unwrap().pos = crate::geom::P2::new(500_300.0, 9_700_300.0);
    let density = |side: Option<f64>, p: &Project| {
        let ctx = CardContext {
            density_max_edge_m: side,
            ..CardContext::default()
        };
        object_card(p, None, "PZ-201", &ctx)
            .unwrap()
            .row("inspector-densidad")
            .cloned()
    };
    assert!(density(None, &p).is_none());
    let long_side = density(Some(1000.0), &p).unwrap();
    assert_eq!(
        (long_side.text.as_str(), &long_side.value),
        (SIN_DATO, &None)
    );
    let short_side = density(Some(100.0), &p).unwrap();
    assert_eq!(short_side.text, "0 pts/ha");
    assert_eq!(short_side.value, Some(CardValue::Number(0.0)));
    assert_eq!(short_side.unit.as_deref(), Some("pts/ha"));
    assert!(short_side.source.unwrap().contains("lado máximo 100 m"));

    p.node_by_code_mut("PZ-201").unwrap().pos = crate::geom::P2::new(510_000.0, 9_710_000.0);
    let off = density(Some(100.0), &p).unwrap();
    assert_eq!((off.text.as_str(), &off.value), (SIN_DATO, &None));
}

/// CA-06: a component's quantity with its unit and source, and under a volume its weight with
/// the density's source, both as `cantidades --grupo despiece` rounds them; a quantity no datum
/// gives, `—` with why and no unit.
#[test]
fn a_breakdown_row_carries_its_quantity_and_weight() {
    let component = |quantity: Option<f64>, density: Option<Dato>| Component {
        name: "cuerpo".into(),
        description: "cuerpo de hormigón".into(),
        quantity,
        unit: "m3".into(),
        material: Some("hormigon".into()),
        dn_mm: None,
        class: None,
        source: Some("receta del aforador".into()),
        reason: quantity.is_none().then(|| "sin dimensiones".to_string()),
        density,
    };
    let rows = breakdown_rows(&component(
        Some(0.123_456_789),
        Some(datum(2.4, "t/m3", "memoria, tabla 3")),
    ));
    assert_eq!(rows[0].key, "despiece-cuerpo");
    assert_eq!(rows[0].value, Some(CardValue::Number(0.123_457)));
    assert_eq!(rows[0].unit.as_deref(), Some("m3"));
    assert_eq!(rows[0].source.as_deref(), Some("receta del aforador"));
    assert_eq!(rows[1].key, "despiece-peso-cuerpo");
    assert_eq!(rows[1].value, Some(CardValue::Number(0.296_296)));
    assert_eq!(rows[1].unit.as_deref(), Some("t"));
    assert_eq!(rows[1].source.as_deref(), Some("memoria, tabla 3"));

    let rows = breakdown_rows(&component(Some(0.5), None));
    assert_eq!((&rows[1].value, &rows[1].unit), (&None, &None));
    assert!(rows[1].text.contains(SIN_DATO), "{:?}", rows[1]);
    assert!(rows[1].source.is_some(), "why it weighs nothing");

    let rows = breakdown_rows(&component(None, None));
    assert_eq!(rows.len(), 1, "no volume, no weight");
    assert_eq!((&rows[0].value, &rows[0].unit), (&None, &None));
    assert_eq!(rows[0].source.as_deref(), Some("sin dimensiones"));
}

/// Revisar, ronda 1, observación 2: the card reads the family sheet and the topic sheets through
/// the storage port, so the sheets only a memory storage holds are the ones the card names, and
/// the disk (where that folder is not) is not read.
#[test]
fn the_card_reads_its_sheets_from_the_storage_it_is_given() {
    use crate::family_sheet::{INDEX_FILE, SHEETS_DIR};
    use crate::storage::MemoryStorage;
    let p = chain();
    let n = p
        .nodes
        .iter()
        .find(|n| !n.deleted && !n.attrs.is_empty())
        .expect("a node of the chain declares an attribute");
    let component = n.attrs.keys().next().unwrap();
    let dir = std::path::Path::new("en-memoria").join(SHEETS_DIR);
    let index = format!(
        r#"{{"schema": "redes.fichas/1",
            "fichas": [{{"archivo": "familia.md", "familia": "{family}", "subtipos": ["*"]}}],
            "temas": [{{"archivo": "tema.md", "familias": ["{family}"], "componentes": ["{component}"]}}]}}"#,
        family = n.family
    );
    let sheet = "| Familia | Subtipo | Estado |\n|---|---|---|\n";
    let storage = MemoryStorage::new()
        .with(dir.join(INDEX_FILE), index.into_bytes())
        .with(dir.join("familia.md"), sheet.as_bytes().to_vec())
        .with(dir.join("tema.md"), sheet.as_bytes().to_vec());
    let ctx = CardContext {
        sheets_dir: Some(dir.clone()),
        ..CardContext::default()
    };
    let rows = |card: ObjectCard| -> Vec<(String, Option<CardValue>)> {
        card.sections
            .into_iter()
            .filter(|s| s.key == "fichas")
            .flat_map(|s| s.rows)
            .map(|r| (r.key, r.value))
            .collect()
    };
    let path = |file: &str| Some(CardValue::Text(dir.join(file).display().to_string()));
    let in_memory = rows(object_card_in(&storage, &p, None, &n.code, &ctx).unwrap());
    assert_eq!(
        in_memory,
        [
            ("ficha-archivo".to_string(), path("familia.md")),
            ("ficha-tema-tema.md".to_string(), path("tema.md")),
        ],
        "{}",
        n.code
    );
    let on_disk = rows(object_card(&p, None, &n.code, &ctx).unwrap());
    assert_eq!(on_disk.len(), 1, "the disk has no such folder: {on_disk:?}");
    assert_ne!(on_disk[0], in_memory[0]);
}
