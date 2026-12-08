use super::*;
use crate::families::Value;
use crate::model::{DECLARED_LENGTH_KEY, Dato, LENGTH_KEY};

/// The pairs (group code, value) of the ENTITIES section.
fn entity_pairs(dxf: &str) -> Vec<(&str, &str)> {
    let start = dxf.find("2\nENTITIES\n").expect("entities");
    let lines: Vec<&str> = dxf[start..].lines().collect();
    lines.chunks(2).map(|c| (c[0].trim(), c[1])).collect()
}

/// The value of group `code` of every entity of kind `kind`, with the entity's layer.
fn values_of<'a>(dxf: &'a str, kind: &str, code: &str) -> Vec<(&'a str, &'a str)> {
    let (mut current, mut layer) = ("", "");
    let mut out = Vec::new();
    for (c, v) in entity_pairs(dxf) {
        match c {
            "0" => current = v,
            "8" => layer = v,
            _ if current == kind && c == code => out.push((layer, v)),
            _ => {}
        }
    }
    out
}

fn chain_collector() -> (Project, Vec<String>) {
    let p = crate::demo_cadena::cadena().unwrap();
    let run = collector_of(&p, "CL-305").unwrap();
    (p, run)
}

fn draw(p: &Project, runs: &[Vec<String>]) -> (String, ProfilesWritten) {
    let req = ProfileExport {
        runs,
        scales: ProfileScales::default(),
        spacing_m: ProfileScales::default().default_spacing(),
        step_m: 5.0,
    };
    profiles_text(p, &req).unwrap()
}

fn row<'a>(rows: &'a [Row], title: &str) -> &'a Row {
    rows.iter().find(|r| r.title == title).expect(title)
}

#[test]
fn the_table_reads_the_same_heights_as_redes_perfil() {
    let (p, run) = chain_collector();
    let perfil = desde_tramos(&p, &run, 5.0).unwrap();
    let rows = table_rows(&p, &perfil);
    for (title, value) in [
        (
            "Cota terreno",
            &(|z: &PozoPerfil| z.terreno) as &dyn Fn(&PozoPerfil) -> Option<f64>,
        ),
        ("Cota tapa", &|z: &PozoPerfil| z.tapa),
        ("Cota solera", &|z: &PozoPerfil| z.solera),
        ("Profundidad", &|z: &PozoPerfil| z.profundidad),
    ] {
        let cells: Vec<&String> = row(&rows, title).cells.iter().map(|(_, t)| t).collect();
        let expected: Vec<String> = perfil.pozos.iter().map(|z| height(value(z))).collect();
        assert_eq!(cells, expected.iter().collect::<Vec<_>>(), "{title}");
    }
    assert!(
        row(&rows, "Cota solera")
            .cells
            .iter()
            .all(|(_, t)| t != MISSING),
        "the chain declares its manholes' bottoms"
    );
    let chainages: Vec<f64> = row(&rows, "Abscisa")
        .cells
        .iter()
        .map(|(s, _)| *s)
        .collect();
    let expected: Vec<f64> = perfil.pozos.iter().map(|z| z.abscisa).collect();
    assert_eq!(chainages, expected);
    assert_eq!(chainage(1045.204), "1+045.20");
    assert_eq!(chainage(12.5), "0+012.50");
}

#[test]
fn the_length_and_slope_of_the_table_are_only_the_declared_ones() {
    let (mut p, run) = chain_collector();
    for l in p.links.iter_mut().filter(|l| run.contains(&l.code)) {
        l.attrs.remove("pendiente");
        l.datos.remove("pendiente");
        l.attrs.remove(LENGTH_KEY);
        l.datos.remove(LENGTH_KEY);
        l.datos.remove(DECLARED_LENGTH_KEY);
    }
    let perfil = desde_tramos(&p, &run, 0.0).unwrap();
    assert!(perfil.tramos.iter().any(|t| t.pendiente.is_some()));
    let rows = table_rows(&p, &perfil);
    for title in ["Longitud", "Pendiente"] {
        assert!(
            row(&rows, title).cells.iter().all(|(_, t)| t == MISSING),
            "{title}: nothing measured nor derived fills it"
        );
    }
    let link = p.links.iter_mut().find(|l| l.code == run[0]).unwrap();
    link.attrs.insert("pendiente".into(), Value::Num(0.012));
    link.datos.insert(
        DECLARED_LENGTH_KEY.into(),
        Dato {
            valor: 45.2,
            unidad: "m".into(),
            fuente: "plano".into(),
        },
    );
    let rows = table_rows(&p, &perfil);
    assert_eq!(row(&rows, "Longitud").cells[0].1, "45.20 m");
    assert_eq!(row(&rows, "Pendiente").cells[0].1, "1.20 %");
    assert_eq!(row(&rows, "DN").cells[0].1, "DN200");
}

#[test]
fn heights_are_drawn_exaggerated_and_everything_lies_at_z_zero() {
    let (p, run) = chain_collector();
    let (dxf, w) = draw(&p, std::slice::from_ref(&run));
    for z in ["30", "31"] {
        for kind in ["TEXT", "VERTEX", "POLYLINE"] {
            assert!(
                values_of(&dxf, kind, z).iter().all(|(_, v)| *v == "0.0"),
                "{kind} off Z = 0"
            );
        }
    }
    let perfil = desde_tramos(&p, &run, 5.0).unwrap();
    let rim = perfil.pozos[0].tapa.unwrap();
    let ys: Vec<f64> = values_of(&dxf, "VERTEX", "20")
        .into_iter()
        .filter(|(layer, _)| *layer == "SAN_PERFIL_POZO")
        .map(|(_, v)| v.parse().unwrap())
        .collect();
    assert!(
        ys.iter().any(|y| (y - rim * 10.0).abs() < 1e-3),
        "the rim at {rim} × 10 in {ys:?}"
    );
    for layer in [
        PROFILE_GROUND_LAYER,
        PROFILE_GRID_LAYER,
        PROFILE_TABLE_LAYER,
        PROFILE_TITLE_LAYER,
        "SAN_PERFIL_TUBO",
        "SAN_PERFIL_POZO",
        "SAN_PERFIL_ROTULOS",
    ] {
        assert!(
            w.layers.iter().any(|l| l == layer),
            "{layer} in {:?}",
            w.layers
        );
        assert!(dxf.contains(&format!("0\nLAYER\n2\n{layer}\n")));
    }
    let styles = values_of(&dxf, "TEXT", "7");
    assert_eq!(styles.len(), w.labels);
    assert!(styles.iter().all(|(_, s)| *s == PROFILE_TEXT_STYLE));
    assert!(dxf.contains(&format!("0\nSTYLE\n2\n{PROFILE_TEXT_STYLE}\n")));
    let titles: Vec<&str> = values_of(&dxf, "TEXT", "1")
        .into_iter()
        .filter(|(layer, _)| *layer == PROFILE_TITLE_LAYER)
        .map(|(_, t)| t)
        .collect();
    assert!(
        titles
            .iter()
            .any(|t| t.contains("H 1:1000 V 1:100") && t.contains("\\U+00D710")),
        "{titles:?}"
    );
}

#[test]
fn the_ground_line_follows_the_terrain() {
    let (p, run) = chain_collector();
    let (dxf, _) = draw(&p, std::slice::from_ref(&run));
    let perfil = desde_tramos(&p, &run, 5.0).unwrap();
    let ground = values_of(&dxf, "VERTEX", "20")
        .into_iter()
        .filter(|(layer, _)| *layer == PROFILE_GROUND_LAYER)
        .count();
    let known = perfil.rasante.iter().filter(|r| r.z.is_some()).count();
    assert!(known > perfil.pozos.len(), "sampled between manholes");
    assert_eq!(ground, known);
}

#[test]
fn every_main_is_drawn_once_and_profiles_go_side_by_side() {
    for p in [
        crate::demo_cadena::cadena().unwrap(),
        crate::demo_city::ciudad().unwrap(),
    ] {
        let runs = collectors(&p, &ExportScope::default()).unwrap();
        let drawn: Vec<&String> = runs.iter().flatten().collect();
        let unique: BTreeSet<&String> = drawn.iter().copied().collect();
        assert_eq!(drawn.len(), unique.len(), "a link in two profiles");
        let mains = p.links.iter().filter(|l| {
            !l.deleted
                && l.path.len() >= 2
                && !Family::SewerConnection.is(&l.family)
                && !Family::WaterConnection.is(&l.family)
        });
        assert_eq!(unique.len(), mains.count());
        for run in &runs {
            desde_tramos(&p, run, 0.0).expect("each run is consecutive");
        }
        let (_, w) = draw(&p, &runs);
        assert_eq!(w.profiles.len(), runs.len());
        let spacing = ProfileScales::default().default_spacing();
        for pair in w.profiles.windows(2) {
            assert!(pair[1].origin_x >= pair[0].origin_x + pair[0].length_m + spacing);
        }
    }
}

#[test]
fn service_connections_get_no_profile() {
    let (mut p, run) = chain_collector();
    let last = run.last().unwrap().clone();
    let link = p.links.iter_mut().find(|l| l.code == last).unwrap();
    link.family = Family::SewerConnection.key().to_string();
    let runs = collectors(&p, &ExportScope::default()).unwrap();
    assert!(runs.iter().flatten().all(|c| *c != last));
}

#[test]
fn a_link_left_out_by_the_scope_cuts_the_collector() {
    let (mut p, run) = chain_collector();
    let middle = run[run.len() / 2].clone();
    for l in p.links.iter_mut() {
        l.estado = if l.code == middle {
            crate::model::EstadoObjeto::Pendiente
        } else {
            crate::model::EstadoObjeto::Aprobado
        };
    }
    let approved = ExportScope {
        only_approved: true,
        network: None,
    };
    let runs = collectors(&p, &approved).unwrap();
    assert!(runs.iter().flatten().all(|c| *c != middle));
    let pieces: Vec<&Vec<String>> = runs
        .iter()
        .filter(|r| r.iter().any(|c| run.contains(c)))
        .collect();
    assert_eq!(pieces.len(), 2, "{pieces:?}");
}

#[test]
fn what_cannot_be_drawn_is_refused() {
    let (p, run) = chain_collector();
    assert_eq!(
        collector_of(&p, "NO-EXISTE").unwrap_err().code(),
        ErrorCode::StateNotFound
    );
    let flat = ProfileExport {
        runs: std::slice::from_ref(&run),
        scales: ProfileScales {
            horizontal: 1000.0,
            vertical: 0.0,
        },
        spacing_m: 10.0,
        step_m: 0.0,
    };
    assert_eq!(
        profiles_text(&p, &flat).unwrap_err().code(),
        ErrorCode::ArgInvalid
    );
    let broken = vec![vec![run[0].clone(), run[2].clone()]];
    let req = ProfileExport {
        runs: &broken,
        ..flat
    };
    let req = ProfileExport {
        scales: ProfileScales::default(),
        ..req
    };
    assert_eq!(
        profiles_text(&p, &req).unwrap_err().code(),
        ErrorCode::TopoNotConsecutive
    );
}

#[test]
fn the_grid_step_is_a_round_centimetre_of_paper() {
    let step = |v: f64| {
        ProfileScales {
            horizontal: 1000.0,
            vertical: v,
        }
        .grid_step()
    };
    assert_eq!(step(100.0), 1.0);
    assert_eq!(step(200.0), 2.0);
    assert_eq!(step(50.0), 0.5);
    assert_eq!(step(250.0), 5.0);
    assert_eq!(ProfileScales::default().exaggeration(), 10.0);
    assert_eq!(ProfileScales::default().text_height(), 2.0);
}
