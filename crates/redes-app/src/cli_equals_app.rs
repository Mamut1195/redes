//! The window changes the project only through the session, like the CLI (F15-14c, docs/25 §1.2
//! and §3.1): the same commands leave the same project, and the reference surface and the
//! terrain's look are undone like the review (D46 P7).

use crate::scratch::scratch_dir;
use std::path::{Path, PathBuf};
use std::process::Command;

use redes_core::api::{self, Comando, Project};
use rune::{Env, Runtime};

use crate::project_actions::{Outcome, Output};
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
    crate::ribbon::testing::open_tab_holding(rt, key);
    // A pause between presses: several in a row count as a multi-click.
    rt.frame(1.0);
    rt.frame(1.0 / 60.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} mounted"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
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
pub(crate) fn redes_binary() -> PathBuf {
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
    let (app_dir, cli_dir) = (scratch_dir("canal-app"), scratch_dir("canal-cli"));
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
        crate::ribbon::testing::find(&mut rt, &format!("superficie-referencia-{first}")).is_some(),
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
    assert!(crate::ribbon::testing::find(&mut rt, "superficie-referencia-proyectada").is_some());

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
        "schema": "redes.biblioteca.proyecto/1",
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
    let (app_dir, cli_dir) = (scratch_dir("modelo-app"), scratch_dir("modelo-cli"));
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
    let dir = scratch_dir("modelo-deshacer");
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

/// The copies of the pinned elements beside a project: each file under `biblioteca/elementos/`
/// with its bytes.
fn element_copies(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    fn walk(dir: &Path, root: &Path, out: &mut Vec<(PathBuf, Vec<u8>)>) {
        let Ok(entries) = std::fs::read_dir(dir) else {
            return;
        };
        for entry in entries {
            let path = entry.unwrap().path();
            if path.is_dir() {
                walk(&path, root, out);
            } else {
                let relative = path.strip_prefix(root).unwrap().to_path_buf();
                out.push((relative, std::fs::read(&path).unwrap()));
            }
        }
    }
    let mut out = Vec::new();
    let root = dir.join("biblioteca").join("elementos");
    walk(&root, &root, &mut out);
    out.sort();
    out
}

/// CA-02 (F25-06): choosing `@1.1` for VL-111 in the inspector's «Elemento» picker leaves the
/// project, its journal and its copies as `redes biblioteca fijar` does; `Ctrl Z` takes VL-111 back
/// to `@1.0` without the tree of `@1.1` nor the entry, and saving gives the `.redes` it had before
/// choosing; `Ctrl Y` takes it to `@1.1` again. The window's save keeps too the copies its history
/// cites (DAT-01), so beside its project the copies of `@1.0` stay.
#[test]
fn ca_02_the_element_picker_and_biblioteca_fijar_leave_the_same_project_and_undo_gives_it_back() {
    use crate::element_picker::tests::{
        VALVE_10, VALVE_11, official_layer_of, pinned_at_10, press, redes_in_layers, window_over,
    };
    let (app_dir, cli_dir) = (pinned_at_10("fijar-app"), pinned_at_10("fijar-cli"));
    let app_path = app_dir.join("red.redes");
    let before_choosing = std::fs::read(&app_path).unwrap();
    let copies_before = element_copies(&app_dir);

    let mut rt = window_over(&app_dir, "VL-111", official_layer_of(&app_dir));
    press(&mut rt, "elemento-elegir");
    press(&mut rt, &format!("elemento-version-{VALVE_11}"));
    let chosen = serde_json::to_string(&*rt.state.project).unwrap();

    let ctrl = rune::Mods {
        ctrl: true,
        cmd: true,
        ..rune::Mods::default()
    };
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('z'),
        mods: ctrl,
    });
    rt.frame(1.0 / 60.0);
    let node = |rt: &Runtime<State>| {
        rt.state
            .project
            .node_by_code("VL-111")
            .and_then(|n| n.elemento.as_ref())
            .and_then(|e| e.pinned.clone())
    };
    assert_eq!(node(&rt).as_deref(), Some(VALVE_10));
    assert!(!rt.state.project.elementos.contains_key(VALVE_11));
    assert!(
        !rt.state
            .project
            .journal
            .iter()
            .any(|e| matches!(e.command, Comando::AsignarElemento { .. }))
    );
    rt.state.save();
    rt.state.finish_saving();
    assert_eq!(std::fs::read(&app_path).unwrap(), before_choosing);
    assert_eq!(element_copies(&app_dir), copies_before);

    rt.key(rune::KeyEvent {
        key: rune::Key::Command('y'),
        mods: ctrl,
    });
    rt.frame(1.0 / 60.0);
    assert_eq!(node(&rt).as_deref(), Some(VALVE_11));
    assert_eq!(serde_json::to_string(&*rt.state.project).unwrap(), chosen);
    rt.state.save();
    rt.state.finish_saving();

    redes_in_layers(
        &cli_dir,
        &[
            "-p",
            "red.redes",
            "biblioteca",
            "fijar",
            "--elemento",
            VALVE_11,
            "--codigo",
            "VL-111",
        ],
    );
    let cli_path = cli_dir.join("red.redes");
    let app_commands = last_commands(&app_path, 1);
    assert_eq!(app_commands, last_commands(&cli_path, 1));
    let Comando::AsignarElemento {
        elemento,
        codigos,
        huella,
        ..
    } = &app_commands[0]
    else {
        panic!("{:?}", app_commands[0]);
    };
    assert_eq!(elemento, VALVE_11);
    assert_eq!(codigos, &["VL-111".to_string()]);
    assert!(huella.is_some());
    assert_eq!(document(&app_path), document(&cli_path));
    // The CLI's copies, plus those of `@1.0` that the window's undo step still cites (DAT-01).
    let mut expected = element_copies(&cli_dir);
    expected.extend(copies_before);
    expected.sort();
    expected.dedup();
    assert_eq!(element_copies(&app_dir), expected);
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

/// CA-02 with a save in between (F25-06, hallazgo DAT-01): choosing `@1.1` and saving, then
/// `Ctrl Z` and saving gives the `.redes` it had before choosing with every copy it had; `Ctrl Y`
/// and saving gives the `.redes` of `redes biblioteca fijar` with its copies, plus the one of
/// `@1.0` that the undo step still cites.
#[test]
fn ca_02_with_a_save_between_choosing_and_undoing_no_copy_is_lost() {
    use crate::element_picker::tests::{
        VALVE_11, official_layer_of, pinned_at_10, press, redes_in_layers, window_over,
    };
    let (app_dir, cli_dir) = (
        pinned_at_10("fijar-guardar-app"),
        pinned_at_10("fijar-guardar-cli"),
    );
    let app_path = app_dir.join("red.redes");
    let before_choosing = std::fs::read(&app_path).unwrap();
    let copies_before = element_copies(&app_dir);
    let holds_all = |dir: &Path, copies: &[(PathBuf, Vec<u8>)]| {
        let now = element_copies(dir);
        copies.iter().all(|c| now.contains(c))
    };

    let mut rt = window_over(&app_dir, "VL-111", official_layer_of(&app_dir));
    press(&mut rt, "elemento-elegir");
    press(&mut rt, &format!("elemento-version-{VALVE_11}"));
    rt.state.save();
    rt.state.finish_saving();

    let ctrl = rune::Mods {
        ctrl: true,
        cmd: true,
        ..rune::Mods::default()
    };
    rt.key(rune::KeyEvent {
        key: rune::Key::Command('z'),
        mods: ctrl,
    });
    rt.frame(1.0 / 60.0);
    rt.state.save();
    rt.state.finish_saving();
    assert_eq!(std::fs::read(&app_path).unwrap(), before_choosing);
    assert!(
        holds_all(&app_dir, &copies_before),
        "the copies of @1.0 the .redes cites again"
    );

    rt.key(rune::KeyEvent {
        key: rune::Key::Command('y'),
        mods: ctrl,
    });
    rt.frame(1.0 / 60.0);
    rt.state.save();
    rt.state.finish_saving();

    redes_in_layers(
        &cli_dir,
        &[
            "-p",
            "red.redes",
            "biblioteca",
            "fijar",
            "--elemento",
            VALVE_11,
            "--codigo",
            "VL-111",
        ],
    );
    assert_eq!(document(&app_path), document(&cli_dir.join("red.redes")));
    assert!(holds_all(&app_dir, &element_copies(&cli_dir)));
    assert!(
        holds_all(&app_dir, &copies_before),
        "Ctrl Z can still bring @1.0 back"
    );
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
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
        "schema": "redes.biblioteca.proyecto/1",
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
    let dir = scratch_dir("peso-despiece");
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
    let dir = scratch_dir("inspector-completo");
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

/// Runs the CLI, successful or not, and returns whether it was and its envelope.
fn redes_any(args: &[&str]) -> (bool, serde_json::Value) {
    let out = Command::new(redes_binary()).args(args).output().unwrap();
    let env: serde_json::Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(
        out.status.success(),
        env["ok"] == true,
        "ok:false ⇔ exit ≠ 0: {env}"
    );
    (out.status.success(), env)
}

/// The first diagnostic's code of a failed envelope.
fn failure_code(env: &serde_json::Value) -> String {
    env["diagnostics"][0]["code"].as_str().unwrap().to_string()
}

/// Presses an action's button and answers its file dialog with `path`.
fn press_and_answer(rt: &mut Runtime<State>, key: &str, path: &Path) {
    press(rt, key);
    assert!(rt.file_dialog().is_some(), "{key} asks where");
    rt.resolve_file_dialog(Some(path.to_path_buf())).unwrap();
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
}

/// The CLI command each window action is.
fn cli_command(output: Output, salida: &str) -> Vec<String> {
    let words: &[&str] = match output {
        Output::ActaHtml | Output::ActaCsv => &["acta", "--salida"],
        Output::Dxf => &["exportar", "dxf", "--salida"],
        Output::Geojson => &["exportar", "geojson", "--salida"],
        Output::Gltf => &["exportar", "gltf", "--salida"],
        Output::QuantitiesCsv => &["cantidades", "--csv"],
        Output::Plan => &["exportar", "planta", "--salida"],
        Output::Profiles => &["exportar", "perfiles", "--todos", "--salida"],
    };
    words
        .iter()
        .map(|w| w.to_string())
        .chain([salida.to_string()])
        .collect()
}

/// A record's text with its issue time replaced: the one thing two runs may differ in.
fn without_issue_time(bytes: Vec<u8>, issued: &str) -> Vec<u8> {
    String::from_utf8(bytes)
        .unwrap()
        .replace(issued, "EMITIDA")
        .into_bytes()
}

/// F18-02: each file the «Proyecto» section writes is the file of its CLI command, byte for byte
/// (the record's issue time aside), and writing it changes nothing in the project.
#[test]
fn the_cli_and_the_app_write_the_same_files() {
    let p = chain_with_two_surfaces();
    let (app_dir, cli_dir) = (scratch_dir("salidas-app"), scratch_dir("salidas-cli"));
    let (app_path, cli_path) = (saved_at(&p, &app_dir), saved_at(&p, &cli_dir));
    let opened = api::abrir(&app_path).unwrap();
    let mut rt = runtime(State::open(opened, Some(app_path.clone()), None));
    let (revision, journal) = (rt.state.project.revision, rt.state.project.journal.len());
    for output in [Output::ActaHtml, Output::ActaCsv]
        .into_iter()
        .chain(Output::EXPORTS)
    {
        let name = format!("salida{}", output.suffix());
        let (app_file, cli_file) = (app_dir.join(&name), cli_dir.join(&name));
        press_and_answer(&mut rt, output.key(), &app_file);
        let mut args = vec!["-p".to_string(), cli_path.to_str().unwrap().to_string()];
        args.extend(cli_command(output, cli_file.to_str().unwrap()));
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        let env = redes(&args);
        let mut app_bytes = std::fs::read(&app_file).unwrap();
        let mut cli_bytes = std::fs::read(&cli_file).unwrap();
        if let Some(Outcome::Acta { acta, .. }) = &rt.state.actions.outcome
            && matches!(output, Output::ActaHtml | Output::ActaCsv)
        {
            app_bytes = without_issue_time(app_bytes, acta.emitida_utc.as_deref().unwrap());
            let issued = env["data"]["emitida_utc"].as_str().unwrap();
            cli_bytes = without_issue_time(cli_bytes, issued);
        }
        assert!(!app_bytes.is_empty(), "{name} written");
        assert!(
            app_bytes == cli_bytes,
            "{name}: the app's and the CLI's differ"
        );
    }
    assert_eq!(
        rt.state.project.revision, revision,
        "writing changes nothing"
    );
    assert_eq!(rt.state.project.journal.len(), journal);
    assert!(!rt.state.dirty);
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

/// The chain with every object approved: the project can be approved.
fn chain_all_approved() -> Project {
    let mut p = chain_with_two_surfaces();
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.code.clone());
    let links = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| l.code.clone());
    let codes: Vec<String> = nodes.chain(links).collect();
    for codigo in codes {
        let approve = Comando::AprobarObjeto {
            codigo,
            cerrar_todas: None,
        };
        api::aplicar(&mut p, approve).unwrap();
    }
    p
}

/// F18-02: approving the project and reopening an object from the window leave the CLI's journal
/// entries and the same project; refused, the window tells the CLI's code.
#[test]
fn the_cli_and_the_app_approve_the_project_and_reopen_alike() {
    let refused = scratch_dir("aprobar-negado");
    let pending = saved_at(&chain_with_two_surfaces(), &refused);
    let (ok, env) = redes_any(&["-p", pending.to_str().unwrap(), "proyecto", "aprobar"]);
    assert!(!ok);
    assert_eq!(failure_code(&env), "E_STATE_PENDING");
    let opened = api::abrir(&pending).unwrap();
    let mut rt = runtime(State::open(opened, Some(pending), None));
    press(&mut rt, "btn-aprobar-proyecto");
    let notice = rt.state.aviso.clone().unwrap();
    assert!(notice.starts_with("E_STATE_PENDING: "), "{notice}");
    assert!(rt.find("aviso-accion").is_some(), "the refusal on screen");

    let p = chain_all_approved();
    let code = p.nodes[0].code.clone();
    let (app_dir, cli_dir) = (scratch_dir("aprobar-app"), scratch_dir("aprobar-cli"));
    let (app_path, cli_path) = (saved_at(&p, &app_dir), saved_at(&p, &cli_dir));
    let mut st = State::open(api::abrir(&app_path).unwrap(), Some(app_path.clone()), None);
    st.sel = Some(code.clone());
    st.rebuild();
    let mut rt = runtime(st);
    press(&mut rt, "btn-aprobar-proyecto");
    assert_eq!(rt.state.aviso.as_deref(), Some("Proyecto aprobado"));
    press(&mut rt, "btn-reabrir");
    rt.state.save();
    rt.state.finish_saving();

    let cli = cli_path.to_str().unwrap();
    redes(&["-p", cli, "proyecto", "aprobar"]);
    redes(&["-p", cli, "objeto", "reabrir", "--codigo", &code]);
    let app_commands = last_commands(&app_path, 2);
    assert_eq!(app_commands, last_commands(&cli_path, 2));
    assert_eq!(app_commands[0], Comando::AprobarProyecto);
    assert_eq!(document(&app_path), document(&cli_path));

    press(&mut rt, "btn-anadir-obs");
    press(&mut rt, "btn-reabrir");
    let texto = crate::observaciones::TEXTO_POR_DEFECTO;
    redes(&[
        "-p", cli, "objeto", "observar", "--codigo", &code, "--texto", texto,
    ]);
    let (ok, env) = redes_any(&["-p", cli, "objeto", "reabrir", "--codigo", &code]);
    assert!(!ok);
    assert_eq!(failure_code(&env), "E_STATE_OBS_ABIERTAS");
    let notice = rt.state.aviso.clone().unwrap();
    assert!(
        notice.starts_with(&failure_code(&env)),
        "{notice} against {env}"
    );
    for dir in [refused, app_dir, cli_dir] {
        let _ = std::fs::remove_dir_all(&dir);
    }
}

/// F18-02: reimporting a delivery from the window is `importar reimportar`: the same journal
/// entry, the same project, undone like the review; a delivery that does not read gives the CLI's
/// code.
#[test]
fn the_cli_and_the_app_reimport_alike() {
    let p = chain_with_two_surfaces();
    let (app_dir, cli_dir) = (scratch_dir("reimportar-app"), scratch_dir("reimportar-cli"));
    let (app_path, cli_path) = (saved_at(&p, &app_dir), saved_at(&p, &cli_dir));
    let cli = cli_path.to_str().unwrap();
    let delivery = cli_dir.join("entrega.dxf");
    let delivered = delivery.to_str().unwrap();
    redes(&["-p", cli, "exportar", "dxf", "--salida", delivered]);

    let opened = api::abrir(&app_path).unwrap();
    let original = serde_json::to_string(&opened).unwrap();
    let mut rt = runtime(State::open(opened, Some(app_path.clone()), None));
    press_and_answer(&mut rt, "btn-reimportar", &delivery);
    let notice = rt.state.aviso.clone().unwrap();
    assert!(notice.starts_with("Reimportado"), "{notice}");
    rt.state.save();
    rt.state.finish_saving();
    redes(&["-p", cli, "importar", "reimportar", "--archivo", delivered]);
    let app_commands = last_commands(&app_path, 1);
    assert_eq!(app_commands, last_commands(&cli_path, 1));
    assert!(matches!(app_commands[0], Comando::Reimportar { .. }));
    assert_eq!(document(&app_path), document(&cli_path));
    press(&mut rt, "btn-deshacer");
    assert_eq!(serde_json::to_string(&*rt.state.project).unwrap(), original);

    let broken = cli_dir.join("rota.json");
    std::fs::write(&broken, "{ no es un plan").unwrap();
    press_and_answer(&mut rt, "btn-reimportar", &broken);
    let broken = broken.to_str().unwrap();
    let (ok, env) = redes_any(&["-p", cli, "importar", "reimportar", "--archivo", broken]);
    assert!(!ok);
    let notice = rt.state.aviso.clone().unwrap();
    assert!(
        notice.starts_with(&failure_code(&env)),
        "{notice} against {env}"
    );
    let _ = std::fs::remove_dir_all(&app_dir);
    let _ = std::fs::remove_dir_all(&cli_dir);
}

/// F18-02: an export that cannot be written gives the CLI's `E_*` code on screen, never a panic;
/// without a file dialog the file goes beside the project under its name by default (D78).
#[test]
fn a_failed_export_tells_the_cli_code_and_without_a_dialog_it_goes_beside_the_project() {
    let dir = scratch_dir("exportar-fallo");
    let path = saved_at(&chain_with_two_surfaces(), &dir);
    let occupied = dir.join("ocupado.dxf");
    std::fs::create_dir_all(&occupied).unwrap();
    let opened = api::abrir(&path).unwrap();
    let mut rt = runtime(State::open(opened, Some(path.clone()), None));
    press_and_answer(&mut rt, Output::Dxf.key(), &occupied);
    let project = path.to_str().unwrap();
    let salida = occupied.to_str().unwrap();
    let (ok, env) = redes_any(&["-p", project, "exportar", "dxf", "--salida", salida]);
    assert!(!ok);
    let notice = rt.state.aviso.clone().unwrap();
    assert!(
        notice.starts_with(&failure_code(&env)),
        "{notice} against {env}"
    );
    assert!(rt.find("aviso-accion").is_some());

    let no_dialog = rune::FileDialogError("sin diálogo".into());
    rt.state.write_answered(Output::Gltf, Err(no_dialog));
    let beside = dir.join("p.glb");
    assert_eq!(
        rt.state.default_output_path(Output::Gltf),
        Some(beside.clone())
    );
    assert!(beside.is_file(), "written beside the project");
    assert!(rt.state.aviso.as_deref().unwrap().contains("sin diálogo"));
    let _ = std::fs::remove_dir_all(&dir);
}
