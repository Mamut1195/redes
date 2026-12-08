//! The window changes the project only through the session, like the CLI (F15-14c, docs/25 §1.2
//! and §3.1): the same commands leave the same project, and the reference surface and the
//! terrain's look are undone like the review (D46 P7).

use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Comando, Project};
use rune::{Env, Runtime};

use crate::{State, view};

fn runtime(st: State) -> Runtime<State> {
    let mut rt = Runtime::new(
        st,
        view,
        (1280.0, 1400.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt
}

fn press(rt: &mut Runtime<State>, key: &str) {
    // A pause between presses: several in a row count as a multi-click.
    rt.frame(1.0);
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} mounted"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
}

fn tempdir(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("redes-app-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

/// The water chain with its proposed surface: a realistic project with two surfaces.
fn chain_with_two_surfaces() -> Project {
    let mut p = api::demos::cadena().unwrap();
    api::demos::add_proposed_surface(&mut p).unwrap();
    p
}

fn saved_at(p: &Project, dir: &Path) -> PathBuf {
    let path = dir.join("p.redes");
    api::guardar(p, &path).unwrap();
    path
}

/// The CLI built beside this test (`cargo test --workspace` builds it first).
fn redes_binary() -> PathBuf {
    // Cargo's newer build-dir layout puts test binaries deeper than `target/<profile>/deps`
    // (the CI failed with `target/debug/build/redes-app/<hash>/`), so look in every ancestor.
    let exe = std::env::current_exe().unwrap();
    let name = format!("redes{}", std::env::consts::EXE_SUFFIX);
    exe.ancestors()
        .skip(1)
        .map(|dir| dir.join(&name))
        .find(|bin| bin.is_file())
        .unwrap_or_else(|| {
            panic!(
                "{name} not found above {}: build the CLI first (cargo build -p redes-cli; cargo test --workspace does it)",
                exe.display()
            )
        })
}

/// Runs the CLI, which must succeed, and returns its envelope.
fn redes(args: &[&str]) -> serde_json::Value {
    let out = Command::new(redes_binary()).args(args).output().unwrap();
    assert!(
        out.status.success(),
        "redes {args:?}: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// The saved document without the moments things happened, the only thing two runs may differ in.
fn without_dates(mut v: serde_json::Value) -> serde_json::Value {
    fn strip(v: &mut serde_json::Value) {
        match v {
            serde_json::Value::Object(map) => {
                map.retain(|k, _| !matches!(k.as_str(), "cuando" | "fecha_utc" | "cerrada_utc"));
                map.values_mut().for_each(strip);
            }
            serde_json::Value::Array(items) => items.iter_mut().for_each(strip),
            _ => {}
        }
    }
    strip(&mut v);
    v
}

fn document(path: &Path) -> serde_json::Value {
    without_dates(serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap())
}

fn last_commands(path: &Path, n: usize) -> Vec<Comando> {
    let p = api::abrir(path).unwrap();
    p.journal[p.journal.len() - n..]
        .iter()
        .map(|e| e.command.clone())
        .collect()
}

/// docs/25 §3.1: the review and the reference surface from the window and from the binary leave
/// the same journal and the same project, dates aside.
#[test]
fn the_cli_and_the_app_leave_the_same_project_for_the_same_commands() {
    let p = chain_with_two_surfaces();
    let code = p.nodes[0].code.clone();
    let (app_dir, cli_dir) = (tempdir("canal-app"), tempdir("canal-cli"));
    let (app_path, cli_path) = (saved_at(&p, &app_dir), saved_at(&p, &cli_dir));

    let opened = api::abrir(&app_path).unwrap();
    let mut st = State::open(opened, Some(app_path.clone()), None);
    st.sel = Some(code.clone());
    st.rebuild();
    let mut rt = runtime(st);
    rt.state.obs_texto = rune::TextEdit::new("Tapa desplazada");
    press(&mut rt, "btn-anadir-obs");
    rt.state.obs_texto = rune::TextEdit::new("Corregido");
    press(&mut rt, "btn-cerrar-obs-1");
    press(&mut rt, "btn-aprobar");
    press(&mut rt, "superficie-referencia-proyectada");
    rt.state.save();
    rt.state.finish_saving();

    let cli = cli_path.to_str().unwrap();
    redes(&[
        "-p",
        cli,
        "objeto",
        "observar",
        "--codigo",
        &code,
        "--texto",
        "Tapa desplazada",
    ]);
    redes(&[
        "-p",
        cli,
        "objeto",
        "cerrar-observacion",
        "--codigo",
        &code,
        "--id",
        "1",
        "--texto",
        "Corregido",
    ]);
    redes(&["-p", cli, "objeto", "aprobar", "--codigo", &code]);
    redes(&["-p", cli, "superficie", "referencia", "proyectada"]);

    let app_commands = last_commands(&app_path, 4);
    assert_eq!(app_commands, last_commands(&cli_path, 4));
    assert_eq!(
        app_commands[3],
        Comando::ElegirSuperficieReferencia {
            nombre: "proyectada".into()
        }
    );
    assert_eq!(document(&app_path), document(&cli_path));
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

/// D46 P7, the acceptance of F15-14c: choosing the reference surface in the panel is undone and
/// redone with the bar's buttons, the journal included, and the views follow it.
#[test]
fn choosing_the_reference_surface_and_undoing_gives_it_back() {
    let p = chain_with_two_surfaces();
    let first = p.reference_surface_name().unwrap().to_string();
    let original = serde_json::to_string(&p).unwrap();
    let mut rt = runtime(State::open(p, None, None));
    let heights = rt.state.terrain_heights;

    press(&mut rt, "superficie-referencia-proyectada");
    assert_eq!(
        rt.state.project.reference_surface_name(),
        Some("proyectada")
    );
    assert!(rt.state.dirty);
    assert_eq!(
        rt.state.project.journal.last().unwrap().command,
        Comando::ElegirSuperficieReferencia {
            nombre: "proyectada".into()
        }
    );
    assert_ne!(
        rt.state.terrain_heights, heights,
        "the ramp reads the new one"
    );
    assert!(
        rt.find(&format!("superficie-referencia-{first}")).is_some(),
        "the former reference is now among the others"
    );

    press(&mut rt, "btn-deshacer");
    assert_eq!(
        rt.state.project.reference_surface_name(),
        Some(first.as_str())
    );
    assert_eq!(serde_json::to_string(&*rt.state.project).unwrap(), original);
    assert_eq!(
        rt.state.terrain_heights, heights,
        "the views follow the undo"
    );
    assert!(rt.find("superficie-referencia-proyectada").is_some());

    press(&mut rt, "btn-rehacer");
    assert_eq!(
        rt.state.project.reference_surface_name(),
        Some("proyectada")
    );
}

/// D46 P7: a change of the terrain's look is a journalled command, undone like the review.
#[test]
fn the_terrain_look_is_journalled_and_undone() {
    let p = chain_with_two_surfaces();
    let mut rt = runtime(State::open(p, None, None));
    assert_eq!(rt.state.project.terrain_look, None);
    let revision = rt.state.project.revision;

    press(&mut rt, "curvas-si");
    let look = rt.state.terrain_look;
    assert!(look.contours.shown);
    assert_eq!(rt.state.project.terrain_look, Some(look));
    assert_eq!(rt.state.project.revision, revision + 1);
    assert_eq!(
        rt.state.project.journal.last().unwrap().command,
        Comando::AspectoTerreno { aspecto: look }
    );

    press(&mut rt, "btn-deshacer");
    assert_eq!(rt.state.project.terrain_look, None);
    assert!(
        !rt.state.terrain_look.contours.shown,
        "the panel shows the look undone"
    );
    press(&mut rt, "btn-rehacer");
    assert_eq!(rt.state.terrain_look, look);
}

/// A library whose manhole piece declares anchors, beside a saved project that names it.
fn chain_with_a_library(dir: &Path) -> (PathBuf, String) {
    let manhole = api::familias::Family::Manhole.key();
    let manifest = serde_json::json!({
        "schema": "redes.biblioteca/1",
        "piezas": [{
            "id": "pozo-tipo", "familia": manhole, "archivo": "pozo-tipo.glb", "escala": 1.0,
            "triangulos": 12, "dimensiones_m": [1.2, 1.2, 2.0], "bytes": 640,
            "volumen_m3": 2.0, "area_m2": 9.0,
            "anclas": {"entrada": [0.6, 0.0, -1.5], "salida": [-0.6, 0.0, -1.5]}
        }]
    });
    let mut p = api::demos::cadena().unwrap();
    p.biblioteca = Some("biblioteca.json".into());
    std::fs::write(dir.join("biblioteca.json"), manifest.to_string()).unwrap();
    let code = p
        .nodes
        .iter()
        .find(|n| n.family == manhole)
        .unwrap()
        .code
        .clone();
    (saved_at(&p, dir), code)
}

/// F15-14e, docs/25 §3: the inspector's picker and `biblioteca aplicar --codigo` leave the same
/// project for the same piece, and neither moves a vertex of the design (D46 P1).
#[test]
fn the_cli_and_the_app_leave_the_same_project_for_the_same_piece() {
    let (app_dir, cli_dir) = (tempdir("modelo-app"), tempdir("modelo-cli"));
    let (app_path, code) = chain_with_a_library(&app_dir);
    let (cli_path, _) = chain_with_a_library(&cli_dir);
    let designed: Vec<_> = api::abrir(&app_path)
        .unwrap()
        .links
        .iter()
        .map(|l| l.path.clone())
        .collect();

    let mut st = State::open(api::abrir(&app_path).unwrap(), Some(app_path.clone()), None);
    st.sel = Some(code.clone());
    st.aplicar_modelo("pozo-tipo");
    assert_eq!(
        st.aviso.as_deref(),
        Some(format!("Modelo pozo-tipo aplicado a {code}").as_str())
    );
    st.save();
    st.finish_saving();

    let cli = cli_path.to_str().unwrap();
    redes(&[
        "-p",
        cli,
        "biblioteca",
        "aplicar",
        "--modelo",
        "pozo-tipo",
        "--codigo",
        &code,
    ]);

    let app_commands = last_commands(&app_path, 1);
    assert_eq!(app_commands, last_commands(&cli_path, 1));
    assert_eq!(
        app_commands[0],
        Comando::AsignarModelo {
            modelo: Some("pozo-tipo".into()),
            codigos: vec![code.clone()],
            familia: None,
            subtipo: None,
            biblioteca: "biblioteca.json".into(),
        }
    );
    assert_eq!(document(&app_path), document(&cli_path));
    let saved = api::abrir(&app_path).unwrap();
    assert_eq!(
        saved.node_by_code(&code).unwrap().modelo.as_deref(),
        Some("pozo-tipo")
    );
    let paths: Vec<_> = saved.links.iter().map(|l| l.path.clone()).collect();
    assert_eq!(paths, designed, "the anchors are drawn, not saved");
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

/// F15-14e: a model picked in the inspector is undone with the bar's button, journal included.
#[test]
fn assigning_a_model_and_undoing_gives_the_project_back_exactly() {
    let dir = tempdir("modelo-deshacer");
    let (path, code) = chain_with_a_library(&dir);
    let opened = api::abrir(&path).unwrap();
    let original = serde_json::to_string(&opened).unwrap();
    let mut st = State::open(opened, Some(path.clone()), None);
    st.sel = Some(code.clone());
    st.rebuild();
    let mut rt = runtime(st);
    rt.state.aplicar_modelo("pozo-tipo");
    assert_eq!(
        rt.state
            .project
            .node_by_code(&code)
            .unwrap()
            .modelo
            .as_deref(),
        Some("pozo-tipo")
    );
    assert!(rt.state.dirty);
    press(&mut rt, "btn-deshacer");
    assert_eq!(serde_json::to_string(&*rt.state.project).unwrap(), original);
    press(&mut rt, "btn-rehacer");
    assert!(matches!(
        rt.state.project.journal.last().unwrap().command,
        Comando::AsignarModelo { .. }
    ));
    let _ = std::fs::remove_dir_all(&dir);
}

/// The code before its unit tests, without comments.
fn production_code(text: &str) -> String {
    let mut code = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines
                .peek()
                .is_some_and(|next| next.trim_start().starts_with("mod ") && next.ends_with('{'))
        {
            break;
        }
        code.push_str(line.find("//").map_or(line, |at| &line[..at]));
        code.push('\n');
    }
    code
}

/// docs/25 §1.2: the four paths the window had (a copy and `commit_edit`, the model, `make_mut`
/// on the reference surface, the look written on save) are one: `State::apply` and the session.
#[test]
fn the_window_changes_the_project_only_through_the_session() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
    let mut commits = 0;
    let mut assignments = 0;
    for entry in std::fs::read_dir(&src).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().to_string();
        // The terrain bench builds its own projects from imports (F15-14d), not the window's; this
        // file names what it forbids.
        if path.extension().is_none_or(|e| e != "rs")
            || name == "banco_terreno.rs"
            || name == "cli_equals_app.rs"
        {
            continue;
        }
        let code = production_code(&std::fs::read_to_string(&path).unwrap());
        for forbidden in [
            "make_mut(&mut self.project)",
            "make_mut(&mut s.project)",
            "commit_edit",
            "set_reference_surface(",
            "remove_surface(",
            "reglas_validacion =",
            ".terrain_look = Some",
            "History",
            "sustituir(",
            "aplicar_a(",
        ] {
            assert!(!code.contains(forbidden), "{name} uses {forbidden}");
        }
        commits += code.matches(".commit(").count();
        assignments += code.matches("self.project = ").count();
    }
    assert_eq!(
        commits, 0,
        "every change goes through the session (F15-14e)"
    );
    assert_eq!(
        assignments, 1,
        "only take_session_project replaces the project"
    );
}

/// The chain's TB-003 drawn with a PVC pipe baked from the Plastigama catalogue, which here
/// declares its density (D51): the pipe wall is PVC and is weighed; the rubber joint is not.
fn chain_with_a_weighed_pipe(dir: &Path) -> (PathBuf, String) {
    let catalogue_file = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../demo/catalogos/pvc-plastigama-presion-ec.catalogo.json");
    let mut catalogue: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(catalogue_file).unwrap()).unwrap();
    catalogue["densidad"] = serde_json::json!({"valor": 1400, "unidad": "kg/m3", "referencia": "ficha de prueba, p. 2"});
    let weighed_catalogue = dir.join("pvc-densidad.catalogo.json");
    std::fs::write(&weighed_catalogue, catalogue.to_string()).unwrap();
    let drawn_from = format!(
        "catálogo {} · {}; ficha; tabla 1",
        catalogue["fabricante"].as_str().unwrap(),
        catalogue["linea"].as_str().unwrap()
    );

    let code = "TB-003".to_string();
    let mut p = api::demos::cadena().unwrap();
    p.biblioteca = Some("biblioteca.json".into());
    let link = p.links.iter_mut().find(|l| l.code == code).unwrap();
    link.attrs
        .insert("material".into(), api::familias::Value::Text("PVC".into()));
    let mut end = link.path[0];
    end.x += 30.5;
    link.path = vec![link.path[0], end];
    link.sin_dato.clear();
    link.modelo = Some("tubo-pvc".into());
    let manifest = serde_json::json!({
        "schema": "redes.biblioteca/1",
        "piezas": [{
            "id": "tubo-pvc", "familia": link.family, "archivo": "tubo-pvc.glb", "escala": 1.0,
            "triangulos": 12, "dimensiones_m": [6.0, 0.2, 0.2], "bytes": 640,
            "extras": {
                (api::biblioteca::SPEC_EXTRA): drawn_from,
                (format!("{}.segment_length_m", api::biblioteca::SPEC_EXTRA)): "catálogo",
                (format!("{}segment_length_m", api::biblioteca::EXTRAS_PREFIX)): "6.0",
            },
            "despiece": [
                {"componente": "pared", "descripcion": "pared del tubo", "cantidad": 0.01,
                 "unidad": "m3", "material": "PVC", "fuente": "receta"},
                {"componente": "junta", "descripcion": "anillo de caucho", "cantidad": 0.001,
                 "unidad": "m3", "material": "caucho", "fuente": "receta"},
            ]
        }]
    });
    std::fs::write(dir.join("biblioteca.json"), manifest.to_string()).unwrap();
    let path = saved_at(&p, dir);
    redes(&[
        "-p",
        path.to_str().unwrap(),
        "importar",
        "catalogo",
        "--archivo",
        weighed_catalogue.to_str().unwrap(),
        "--red",
        "agua",
    ]);
    (path, code)
}

/// F15-11d: the inspector's «Despiece» weighs each volume component with the same function and
/// gives the same number as `cantidades --grupo despiece`: the catalogue's density with its
/// source, or `—` with the reason when the component has none.
#[test]
fn the_inspector_weighs_a_component_like_the_bill_of_materials() {
    let dir = tempdir("peso-despiece");
    let (path, code) = chain_with_a_weighed_pipe(&dir);
    let bill = redes(&[
        "-p",
        path.to_str().unwrap(),
        "cantidades",
        "--grupo",
        "despiece",
    ]);
    let objects = bill["data"]["objetos"].as_array().unwrap();
    let object = objects
        .iter()
        .find(|o| o["codigo"] == code.as_str())
        .unwrap_or_else(|| panic!("{code} in the bill: {bill}"));
    let cli_row = |name: &str| {
        object["filas"]
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["componente"] == name)
            .unwrap()
            .clone()
    };

    let mut st = State::open(api::abrir(&path).unwrap(), Some(path.clone()), None);
    st.sel = Some(code.clone());
    let bib = st.bib.as_ref().map(|(_, b)| b.as_ref());
    let rows = api::cantidades::object_breakdown(&st.project, bib, &code)
        .unwrap()
        .unwrap();
    let line = |name: &str| {
        let row = rows.iter().find(|r| r.name == name).unwrap();
        crate::piece_labels::breakdown_weight_line(row).unwrap()
    };

    let wall = line("pared");
    let cli_wall = cli_row("pared");
    let tonnes = cli_wall["peso"]["peso_t"].as_f64().unwrap();
    assert!((tonnes - 6.0 * 0.01 * 1.4).abs() < 1e-9, "{cli_wall}");
    let shown: f64 = wall.text["peso: ".len()..]
        .split(" t ·")
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(shown, tonnes, "{}", wall.text);
    let source = cli_wall["densidad"]["fuente"].as_str().unwrap();
    assert!(source.ends_with("ficha de prueba, p. 2"), "{source}");
    assert_eq!(wall.text, format!("peso: 0.084 t · 1400 kg/m3 · {source}"));
    assert!(!wall.missing);

    let joint = line("junta");
    let why = cli_row("junta")["peso"]["motivo"]
        .as_str()
        .unwrap()
        .to_string();
    assert_eq!(why, api::cantidades::NO_DECLARED_DENSITY);
    assert_eq!(joint.text, format!("peso: — ({why})"));
    assert!(joint.missing);

    let mut rt = runtime(st);
    rt.frame(1.0 / 60.0);
    for key in ["despiece-peso-pared", "despiece-peso-junta"] {
        assert!(rt.find(key).is_some(), "{key} in the inspector");
    }
    let _ = std::fs::remove_dir_all(&dir);
}

/// The text of the element keyed `key` in the last frame.
fn shown(rt: &Runtime<State>, key: &str) -> String {
    rt.elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some(key))
        .and_then(|e| e.text)
        .unwrap_or_else(|| panic!("{key} in the inspector"))
}

fn inspector_of(path: &Path, code: &str) -> Runtime<State> {
    let mut st = State::open(api::abrir(path).unwrap(), Some(path.to_path_buf()), None);
    st.sel = Some(code.to_string());
    let mut rt = runtime(st);
    rt.frame(1.0 / 60.0);
    rt
}

/// A sloped sewer pipe with heights that are data, a declared length and two attributes, and the
/// manhole at its start with a wall thickness: the water chain is the realistic project.
fn chain_with_a_declared_pipe(dir: &Path) -> (PathBuf, String, String) {
    let mut p = api::demos::cadena().unwrap();
    let from_a_manhole = |l: &api::Link| {
        !l.deleted
            && api::familias::Family::SewerPipe.is(&l.family)
            && p.node(l.from)
                .is_some_and(|n| api::familias::Family::Manhole.is(&n.family))
    };
    let code = p
        .links
        .iter()
        .find(|l| from_a_manhole(l))
        .unwrap()
        .code
        .clone();
    let link = p.links.iter_mut().find(|l| l.code == code).unwrap();
    link.sin_dato.clear();
    let start = link.path[0];
    let mut end = start;
    end.x += 30.0;
    end.z -= 4.0;
    link.path = vec![start, end];
    link.attrs
        .insert("material".into(), api::familias::Value::Text("PVC".into()));
    link.attrs
        .insert("espesor_pared".into(), api::familias::Value::Num(0.0127));
    link.datos.insert(
        "longitud_origen".into(),
        api::Dato {
            valor: 31.5,
            unidad: "m".into(),
            fuente: "SWMM (cedros.inp)".into(),
        },
    );
    let (pipe, from) = (link.code.clone(), link.from);
    let manhole = p.nodes.iter_mut().find(|n| n.id == from).unwrap();
    assert!(api::familias::Family::Manhole.is(&manhole.family));
    manhole
        .attrs
        .insert("espesor_pared".into(), api::familias::Value::Num(0.15));
    let manhole = manhole.code.clone();
    (saved_at(&p, dir), manhole, pipe)
}

/// F18-03: the inspector lists every attribute of the family of a manhole and of a pipe, with its
/// unit and its source or `—`; the pipe's 3D length is measured on its declared vertices and the
/// declared length stays beside it, uncorrected; and what `objeto lista` also gives is the same.
#[test]
fn the_inspector_lists_every_attribute_of_a_manhole_and_a_pipe_like_the_cli() {
    let dir = tempdir("inspector-completo");
    let (path, manhole, pipe) = chain_with_a_declared_pipe(&dir);
    let p = api::abrir(&path).unwrap();
    let source = api::inspector::delivery_source(&p);
    let listed = redes(&["-p", path.to_str().unwrap(), "objeto", "lista"]);
    let cli = |code: &str| {
        listed["data"]["items"]
            .as_array()
            .unwrap()
            .iter()
            .find(|o| o["codigo"] == code)
            .unwrap()
            .clone()
    };

    let rt = inspector_of(&path, &manhole);
    let n = p.node_by_code(&manhole).unwrap();
    for a in &api::familias::family(&n.family).unwrap().attrs {
        let key = format!("attr-{}", a.key);
        assert!(rt.find(&key).is_some(), "{key} of the manhole");
    }
    assert_eq!(shown(&rt, "attr-espesor_pared"), "0.15 m");
    assert_eq!(shown(&rt, "attr-profundidad"), api::SIN_DATO);
    let sources: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("attr-fuente-"))
        })
        .filter_map(|e| e.text)
        .collect();
    assert_eq!(
        sources,
        vec![format!("fuente: {source}")],
        "one source line per run"
    );
    let row = cli(&manhole);
    let invert = row["cota_solera"].as_f64().unwrap();
    let geometry_text = api::inspector::elevation(invert);
    assert_eq!(shown(&rt, "attr-cota_solera"), geometry_text);

    let rt = inspector_of(&path, &pipe);
    let l = p.link_by_code(&pipe).unwrap();
    for a in &api::familias::family(&l.family).unwrap().attrs {
        let key = format!("attr-{}", a.key);
        assert!(rt.find(&key).is_some(), "{key} of the pipe");
    }
    assert_eq!(shown(&rt, "attr-material"), "PVC");
    assert_eq!(shown(&rt, "attr-espesor_pared"), "0.0127 m");
    assert_eq!(shown(&rt, "longitud-longitud_3d"), "30.27 m");
    assert_eq!(
        shown(&rt, "longitud-fuente-longitud_3d"),
        format!("fuente: {}", api::inspector::FROM_DECLARED_VERTICES_3D)
    );
    assert_eq!(shown(&rt, "longitud-datos.longitud_origen"), "31.5 m");
    assert_eq!(
        shown(&rt, "longitud-fuente-datos.longitud_origen"),
        "fuente: SWMM (cedros.inp)"
    );
    let row = cli(&pipe);
    assert_eq!(
        shown(&rt, "longitud-longitud_planta"),
        format!("{:.2} m", row["longitud_planta_m"].as_f64().unwrap())
    );
    assert_eq!(
        shown(&rt, "longitud-longitud_3d"),
        format!("{:.2} m", row["longitud_m"].as_f64().unwrap()),
        "the CLI's main length is the inspector's 3D one (D30)"
    );
    let from = p.node(l.from).unwrap();
    assert_eq!(shown(&rt, "tramo-desde"), from.code);
    let reference = l.height_reference.as_ref().unwrap();
    assert_eq!(shown(&rt, "tramo-referencia_z"), reference.value.key());
    assert_eq!(
        shown(&rt, "tramo-fuente-referencia_z"),
        format!("fuente: {}", reference.source),
        "the long source on a line of its own (F18-03c)"
    );
    let _ = std::fs::remove_dir_all(&dir);
}
