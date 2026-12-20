//! The guard on the window: the reference states of CA-22 (nothing selected; VL-111 pinned;
//! TB-112; a fitting with its catalogue, AX-001; a flume, AF-001; every tab open; the «Densidad»
//! layer on), each drop of the ribbon, the ribbon's buttons and the keys the window answers to;
//! `redes esquema` run once; and the envelopes of the commands on the same `.redes`.

use super::*;
use crate::ribbon::{DROPS, Ribbon, Tab, actions};
use crate::{State, view};
use rune::{El, Env, Key, KeyEvent, Mods, Runtime};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::OnceLock;

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// `redes -p project args…` from the project's folder, with the official library of the repo
/// and no other layer; it must succeed.
fn redes(project: &Path, args: &[&str]) -> Json {
    let dir = project.parent().unwrap();
    let out = Command::new(crate::cli_equals_app::redes_binary())
        .arg("-p")
        .arg(project)
        .args(args)
        .current_dir(dir)
        .env(
            "REDES_BIBLIOTECA_OFICIAL",
            repo().join("biblioteca-oficial"),
        )
        .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
        .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
        .env_remove("APPDATA")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "redes {args:?}: {}",
        String::from_utf8_lossy(&out.stdout)
    );
    serde_json::from_slice(&out.stdout).unwrap()
}

/// `redes esquema`, run once for every test of the guard (CA-23).
fn esquema() -> &'static Json {
    static ESQUEMA: OnceLock<Json> = OnceLock::new();
    ESQUEMA.get_or_init(|| {
        let out = Command::new(crate::cli_equals_app::redes_binary())
            .arg("esquema")
            .output()
            .unwrap();
        assert!(out.status.success());
        serde_json::from_slice(&out.stdout).unwrap()
    })
}

fn commands() -> Vec<String> {
    esquema()["data"]["comandos"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["nombre"].as_str().unwrap().to_string())
        .collect()
}

/// The versioned chain saved to a scratch folder with VL-111 pinned to the official flanged
/// valve by the binary (as `card_parity_tests`); `then` runs more commands on it.
fn pinned_chain(name: &str, then: &[&[&str]]) -> PathBuf {
    let project = crate::scratch::scratch_dir(name).join("cadena-completa.redes");
    let chain = api::abrir(&repo().join("demo/cadena-completa.redes")).unwrap();
    api::guardar(&chain, &project).unwrap();
    redes(
        &project,
        &[
            "biblioteca",
            "fijar",
            "--elemento",
            "oficial/valvulas/valvula-bridada@1.0",
            "--codigo",
            "VL-111",
        ],
    );
    for args in then {
        redes(&project, args);
    }
    project
}

fn window(project: &Path, selected: Option<&str>) -> Runtime<State> {
    let mut st = State::open(
        api::abrir(project).unwrap(),
        Some(project.to_path_buf()),
        None,
    );
    st.sel = selected.map(str::to_string);
    st.rebuild();
    st.ribbon.open = true;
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
    rt.frame(1.0);
    rt
}

fn show(rt: &mut Runtime<State>, ribbon: Ribbon) -> Json {
    rt.state.ribbon = ribbon;
    rt.invalidate();
    rt.frame(1.0 / 60.0);
    rt.frame(1.0);
    rt.accessibility_json()
}

/// The trees of a window with each tab open, the profile's table up (one drop with the
/// ribbon's) and, if `drops`, each «⌄» of the ribbon down.
fn trees(rt: &mut Runtime<State>, drops: bool) -> Vec<Json> {
    let mut out: Vec<Json> = Tab::ALL
        .into_iter()
        .map(|tab| show(rt, Ribbon::showing(tab)))
        .collect();
    out.push(show(
        rt,
        Ribbon {
            dropped: Some(crate::profile_table::KEY),
            ..Ribbon::showing(Tab::Review)
        },
    ));
    if drops {
        for &(tab, drop) in DROPS {
            out.push(show(
                rt,
                Ribbon {
                    dropped: Some(drop),
                    ..Ribbon::showing(tab)
                },
            ));
        }
    }
    out
}

/// A reference state: the project it is over, what is selected and its trees.
struct Reference {
    name: &'static str,
    project: PathBuf,
    selected: Option<&'static str>,
    trees: Vec<Json>,
    codes: Vec<String>,
}

fn reference(name: &'static str, project: &Path, selected: Option<&'static str>) -> Reference {
    reference_after(name, project, selected, &[])
}

/// As [`reference`], with the window's buttons `presses` pressed first.
fn reference_after(
    name: &'static str,
    project: &Path,
    selected: Option<&'static str>,
    presses: &[&str],
) -> Reference {
    let mut rt = window(project, selected);
    for key in presses {
        let (x, y) = crate::ribbon::testing::find(&mut rt, key)
            .unwrap_or_else(|| panic!("{name}: {key} on screen"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0);
    }
    let trees = trees(&mut rt, selected.is_none());
    let p = &rt.state.project;
    let codes = p
        .nodes
        .iter()
        .map(|n| n.code.clone())
        .chain(p.links.iter().map(|l| l.code.clone()))
        .collect();
    Reference {
        name,
        project: project.to_path_buf(),
        selected,
        trees,
        codes,
    }
}

/// The chain with everything a drop of the ribbon needs to be there: a synthetic orthophoto and a
/// second surface (`proyecto cadena`), the contours, the density and the smoothed view on, and a
/// threshold that gives findings; the window then validates and shows the works.
fn chain_with_everything_on() -> PathBuf {
    let dir = crate::scratch::scratch_dir("paridad-todo");
    let out = Command::new(crate::cli_equals_app::redes_binary())
        .args([
            "proyecto",
            "cadena",
            "--salida",
            "todo.redes",
            "--ortofoto-sintetica",
            "5",
            "--superficie-proyectada-sintetica",
        ])
        .current_dir(&dir)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stdout)
    );
    let project = dir.join("todo.redes");
    std::fs::write(
        dir.join("reglas.json"),
        r#"{"profundidad_max_pozo_m": 0.1}"#,
    )
    .unwrap();
    redes(
        &project,
        &[
            "terreno",
            "aspecto",
            "--curvas",
            "si",
            "--densidad",
            "si",
            "--suavizado",
            "si",
            "--ortofoto",
            "si",
        ],
    );
    redes(
        &project,
        &["validar", "--reglas", "reglas.json", "--guardar"],
    );
    project
}

/// The reference states of CA-22, built once for every test of the guard.
fn references() -> &'static [Reference] {
    static REFERENCES: OnceLock<Vec<Reference>> = OnceLock::new();
    REFERENCES.get_or_init(|| {
        // TB-112 with an open remark, so its inspector shows the remark and its «Cerrar».
        let chain = pinned_chain(
            "paridad",
            &[&[
                "objeto",
                "observar",
                "--codigo",
                "TB-112",
                "--texto",
                "Revisar la pendiente",
            ]],
        );
        let dense = pinned_chain(
            "paridad-densidad",
            &[&[
                "terreno",
                "aspecto",
                "--densidad",
                "si",
                "--densidad-lado-max",
                "10",
            ]],
        );
        let everything_on = chain_with_everything_on();
        vec![
            reference("sin selección", &chain, None),
            reference_after(
                "todo encendido",
                &everything_on,
                None,
                &["cab-validar", "obras-todas"],
            ),
            reference("VL-111", &chain, Some("VL-111")),
            reference("TB-112", &chain, Some("TB-112")),
            reference("AX-001", &chain, Some("AX-001")),
            reference("AF-001", &chain, Some("AF-001")),
            reference("Densidad", &dense, Some("VL-111")),
            reference_after(
                "búsqueda abierta",
                &chain,
                Some("TB-112"),
                &["buscar-abrir"],
            ),
        ]
    })
}

/// A key and its mods as [`PARIDAD`] names it: `tecla-ctrl+s`, `tecla-f`, `tecla-izquierda`.
fn chord_name(key: &Key, mods: Mods) -> String {
    let name = match key {
        Key::Text(t) => t.to_lowercase(),
        Key::Command(c) => c.to_lowercase().to_string(),
        other => format!("{other:?}").to_lowercase(),
    };
    let mut held = Vec::new();
    if mods.ctrl || mods.cmd {
        held.push("ctrl");
    }
    if mods.alt {
        held.push("alt");
    }
    if mods.shift {
        held.push("shift");
    }
    held.push(&name);
    format!("{SHORTCUT}{}", held.join("+"))
}

/// Every key and chord `keyboard::on_key` takes for itself, found by pressing each one.
fn shortcuts() -> Vec<String> {
    let mut keys: Vec<Key> = Vec::new();
    for c in ('a'..='z').chain('0'..='9').chain(" ,.-+/".chars()) {
        keys.push(Key::Text(c.to_string()));
        keys.push(Key::Command(c));
    }
    keys.extend([
        Key::Enter,
        Key::Backspace,
        Key::Delete,
        Key::Left,
        Key::Right,
        Key::Up,
        Key::Down,
        Key::Home,
        Key::End,
        Key::PageUp,
        Key::PageDown,
        Key::Insert,
        Key::Escape,
        Key::Tab,
    ]);
    keys.extend((1..=12).map(Key::Function));
    let ctrl = Mods {
        ctrl: true,
        cmd: true,
        ..Mods::default()
    };
    let every_mods = [
        Mods::default(),
        ctrl,
        Mods {
            shift: true,
            ..Mods::default()
        },
        Mods {
            alt: true,
            ..Mods::default()
        },
        Mods {
            shift: true,
            ..ctrl
        },
    ];
    let mut rt = Runtime::new(
        State::open(api::demos::cadena().unwrap(), None, None),
        view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    let mut out: Vec<String> = Vec::new();
    for key in &keys {
        for mods in every_mods {
            let ev = KeyEvent {
                key: key.clone(),
                mods,
            };
            let mut taken = false;
            rt.update(|s, tx| taken = crate::keyboard::on_key(s, &ev, tx));
            let name = chord_name(key, mods);
            if taken && !out.contains(&name) {
                out.push(name);
            }
        }
    }
    out
}

/// Every key of every reference state, of the ribbon's buttons and drops, and of the keyboard;
/// and the pressable elements without a key.
fn every_key() -> (Vec<String>, Vec<String>, Vec<String>) {
    let mut keys: Vec<String> = Vec::new();
    let mut unkeyed = Vec::new();
    let mut codes = Vec::new();
    for r in references() {
        for tree in &r.trees {
            let mut found = Vec::new();
            keyed(tree, &mut found, &mut unkeyed);
            keys.extend(found.into_iter().map(|(k, _)| k));
        }
        codes.extend(r.codes.iter().cloned());
    }
    keys.extend(actions().iter().map(|a| a.key.to_string()));
    keys.extend(DROPS.iter().map(|(_, d)| d.to_string()));
    keys.extend(shortcuts());
    (keys, unkeyed, codes)
}

/// CA-22: each key the window draws, presses or answers to in the reference states has its row,
/// and nothing pressable is without a key.
#[test]
fn ca22_every_key_of_the_window_has_its_row() {
    let (keys, unkeyed, codes) = every_key();
    // What each reference state must have put on screen: the drops open, the remark, the
    // catalogue, the flume, the density and the keyboard.
    for must in [
        "cinta-halo",
        "btn-acercar",
        "tecla-ctrl+z",
        "tecla-h",
        "luz-azimut-mas",
        "curvas-rotulos",
        "ortofoto-sola",
        "obras-margen-mas",
        "densidad-lado-menos",
        "suavizado-nota",
        "rendimiento-gpu",
        "hallazgo-0",
        "superficie-referencia-proyectada",
        "btn-cerrar-obs-1",
        "catalogo-titulo",
        "aforador-funcion",
        "inspector-densidad",
        "elemento-referencia",
        "terreno-nodos-malla",
        "perfil-tabla-pozo-VL-111",
        "buscar-option-PZ-201",
    ] {
        assert!(keys.iter().any(|k| k == must), "{must} is collected");
    }
    let missing = unrowed(keys.iter().map(String::as_str), &codes);
    assert!(
        missing.is_empty(),
        "{} keys without a row in PARIDAD:\n{}",
        missing.len(),
        missing.join("\n")
    );
    assert!(unkeyed.is_empty(), "pressable without a key: {unkeyed:?}");
}

/// The window with one more button, as a new one would come: the guard sees it without a row.
fn window_with_a_new_button(s: &State, cx: &mut rune::Cx<State>) -> El {
    rune::col().child(view(s, cx)).child(
        crate::chip("Sembrado", false)
            .key("btn-sembrado")
            .on_press(|_: &mut State| {}),
    )
}

/// The keys without a row in the chain's window drawn by `draw`.
fn unrowed_in(draw: fn(&State, &mut rune::Cx<State>) -> El) -> Vec<String> {
    let mut rt = Runtime::new(
        State::open(api::demos::cadena().unwrap(), None, None),
        draw,
        (1280.0, 1400.0),
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0);
    let tree = rt.accessibility_json();
    let (mut found, mut unkeyed) = (Vec::new(), Vec::new());
    keyed(&tree, &mut found, &mut unkeyed);
    assert!(found.iter().any(|(k, _)| k == "cinta"), "the whole window");
    unrowed(found.iter().map(|(k, _)| k.as_str()), &[])
}

/// CA-22: a button with a new key and no row makes the guard fail.
#[test]
fn ca22_a_new_button_without_its_row_fails_the_guard() {
    let before = unrowed_in(view);
    let after: Vec<String> = unrowed_in(window_with_a_new_button)
        .into_iter()
        .filter(|k| !before.contains(k))
        .collect();
    assert_eq!(after, vec!["btn-sembrado".to_string()]);
}

/// CA-23: every `op`, command and decision the table cites exists, every presentation says why,
/// no row is pending, and every `op` has its own command.
#[test]
fn ca23_every_route_of_the_table_exists() {
    let commands = commands();
    let decisions = std::fs::read_to_string(repo().join("docs/22-decisiones.md")).unwrap();
    let facade =
        std::fs::read_to_string(repo().join("docs/25-propuesta-fachada-y-comando.md")).unwrap();
    let broken = broken_routes(PARIDAD, &commands, &decisions, &facade);
    assert!(broken.is_empty(), "{}", broken.join("\n"));
    let alone = ops_without_command(OP_COMMANDS, &commands);
    assert!(alone.is_empty(), "{}", alone.join("\n"));
    let batch_ops: Vec<&str> = esquema()["data"]["comandos_lote"]["ops"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o["op"].as_str().unwrap())
        .collect();
    let table_ops: Vec<&str> = OP_COMMANDS.iter().map(|(op, _)| *op).collect();
    assert_eq!(
        batch_ops, table_ops,
        "OP_COMMANDS in the order of COMMAND_SPECS"
    );
}

/// CA-23: the guard sees each kind of broken route, and lets the good ones pass.
#[test]
fn ca23_the_guard_sees_a_broken_route() {
    let decisions = "| D148 | 2026-12-15 | rescate |\n";
    let facade = "### 2.2 El canal de cambios (F15-14)\n";
    let commands = vec!["objeto ver".to_string()];
    let good = [
        exact("a", Route::Op("observar")),
        exact("b", card()),
        exact("c", shown("cámara")),
        exact("d", Route::Decided("D148")),
        exact("e", Route::Decided("docs/25 §2.2")),
    ];
    assert!(broken_routes(&good, &commands, decisions, facade).is_empty());
    for bad in [
        exact("a", Route::Op("borrar_objeto")),
        exact("b", does("objeto borrar")),
        exact("c", shown("")),
        exact("c", shown("  ")),
        exact("d", Route::Decided("D9999")),
        exact("d", Route::Decided("D14")),
        exact("d", Route::Decided("D")),
        exact("e", Route::Decided("docs/25 §9.9")),
        exact("e", Route::Decided("docs/25 §2")),
        exact("f", shown("pendiente: auditoría 2026-12-15")),
        exact("f", shown("Pendiente de la épica 14")),
    ] {
        let route = bad.route;
        let found = broken_routes(&[bad], &commands, decisions, facade);
        assert_eq!(found.len(), 1, "{route:?}: {found:?}");
    }
}

/// CA-23: an `op` left only for a batch, a command the CLI does not have and an `op` outside
/// `COMMAND_SPECS` make the guard fail.
#[test]
fn ca23_an_op_without_its_own_command_fails_the_guard() {
    let commands = commands();
    let without_terrain: Vec<(&str, &str)> = OP_COMMANDS
        .iter()
        .copied()
        .filter(|(op, _)| *op != "aspecto_terreno")
        .collect();
    assert_eq!(
        ops_without_command(&without_terrain, &commands),
        vec!["aspecto_terreno: solo lote (sin orden propia)".to_string()]
    );
    let mut renamed = OP_COMMANDS.to_vec();
    renamed[0].1 = "objeto aprobar-todo";
    assert_eq!(ops_without_command(&renamed, &commands).len(), 1);
    let mut extra = OP_COMMANDS.to_vec();
    extra.push(("borrar_objeto", "objeto ver"));
    assert_eq!(ops_without_command(&extra, &commands).len(), 1);
}

/// CA-24: in every reference state, each keyed text whose row shows a datum is, character for
/// character, what its command gives on the same project.
#[test]
fn ca24_every_datum_of_the_window_is_its_command_s_text() {
    let mut differences = Vec::new();
    let mut compared = 0;
    for r in references() {
        let mut cache: Vec<(String, Json)> = Vec::new();
        let mut envelope = |command: &str| -> Json {
            if let Some((_, env)) = cache.iter().find(|(c, _)| c == command) {
                return env.clone();
            }
            let env = run_for(r, command);
            cache.push((command.to_string(), env.clone()));
            env
        };
        for tree in &r.trees {
            let (mut found, mut unkeyed) = (Vec::new(), Vec::new());
            keyed(tree, &mut found, &mut unkeyed);
            let (wrong, seen) = text_differences(&found, &r.codes, &mut envelope, esquema());
            compared += seen;
            differences.extend(wrong.into_iter().map(|d| format!("{}: {d}", r.name)));
        }
    }
    differences.sort();
    differences.dedup();
    eprintln!("CA-24: {compared} textos comparados");
    assert!(compared > 0);
    assert!(differences.is_empty(), "{}", differences.join("\n"));
}

/// The envelope of `command` on the state's project, for what the state shows.
fn run_for(r: &Reference, command: &str) -> Json {
    match command {
        OBJECT_CARD => {
            let code = r
                .selected
                .unwrap_or_else(|| panic!("{}: a card row with nothing selected", r.name));
            let mut args = vec!["objeto", "ver", "--codigo", code];
            let sheets = crate::sheet_link::cached_dir().map(|d| d.to_string_lossy().to_string());
            if let Some(dir) = &sheets {
                args.extend(["--fichas", dir.as_str()]);
            }
            redes(&r.project, &args)
        }
        other => {
            let args: Vec<&str> = other.split(' ').collect();
            redes(&r.project, &args)
        }
    }
}

/// CA-24: the guard sees a text that differs from its command's, also by a capital or a space.
#[test]
fn ca24_the_guard_sees_a_different_text() {
    let card = serde_json::json!({"data": {"secciones": [{"filas": [
        {"clave": "inspector-este", "texto": "755880.000 m"},
        {"clave": "inspector-atributos", "texto": "Atributos (2 de 33 declarados)"},
    ]}]}});
    let node = |key: &str, text: &str| serde_json::json!({"key": key, "children": [{"name": "Este"}, {"name": text}]});
    let mut envelope = |_: &str| card.clone();
    let same = [
        node("inspector-este", "755880.000 m"),
        node("inspector-atributos", "ATRIBUTOS (2 DE 33 DECLARADOS)"),
    ];
    let found: Vec<(String, &Json)> = same
        .iter()
        .map(|n| (n["key"].as_str().unwrap().to_string(), n))
        .collect();
    let (wrong, seen) = text_differences(&found, &[], &mut envelope, &Json::Null);
    assert_eq!((wrong.len(), seen), (0, 2), "{wrong:?}");
    for (key, text) in [
        ("inspector-este", "755881.000 m"),
        ("inspector-este", "755880.000  m"),
        ("inspector-este", "755880.000 M"),
        ("inspector-atributos", "Atributos (2 de 33 declarados)"),
        ("inspector-norte", "9786320.000 m"),
    ] {
        let n = node(key, text);
        let found = vec![(key.to_string(), &n)];
        let (wrong, _) = text_differences(&found, &[], &mut envelope, &Json::Null);
        assert_eq!(wrong.len(), 1, "{key} {text:?}");
    }
}

/// CA-24: inside the inspector of an object, a text that is not compared with its command is
/// named in the table by its own key, with its reason: no prefix hides a value there.
#[test]
fn ca24_no_value_of_the_inspector_escapes_the_comparison() {
    let mut hidden = Vec::new();
    for r in references().iter().filter(|r| r.selected.is_some()) {
        for tree in &r.trees {
            let inspector = find(tree, "inspector")
                .unwrap_or_else(|| panic!("{}: the inspector is drawn", r.name));
            let (mut found, mut unkeyed) = (Vec::new(), Vec::new());
            keyed(inspector, &mut found, &mut unkeyed);
            assert!(
                found.iter().any(|(k, _)| k == "inspector-codigo"),
                "{}: the inspector shows the object",
                r.name
            );
            for (key, node) in found {
                let pressable = node["actions"]
                    .as_array()
                    .is_some_and(|a| a.iter().any(|x| x == "click"));
                let Some(row) = row_of(&key, &r.codes) else {
                    continue;
                };
                let compared = matches!(row.route, Route::Command(_, shows) if shows.is_datum());
                if !pressable && !compared && !matches!(row.keys, Keys::Exact(_)) {
                    hidden.push(format!("{}: {key} ({:?})", r.name, row.keys));
                }
            }
        }
    }
    hidden.sort();
    hidden.dedup();
    assert!(hidden.is_empty(), "{}", hidden.join("\n"));
}

fn find<'a>(node: &'a Json, key: &str) -> Option<&'a Json> {
    if node["key"] == key {
        return Some(node);
    }
    node["children"]
        .as_array()?
        .iter()
        .find_map(|c| find(c, key))
}

/// The unbaked chain, as `redes proyecto cadena` writes it, saved to a scratch folder (VR-06).
fn unbaked_chain_file(name: &str) -> PathBuf {
    let project = crate::scratch::scratch_dir(name).join("cadena.redes");
    api::guardar(&api::demos::cadena().unwrap(), &project).unwrap();
    project
}

/// CA-13, CA-14 (VR-06): with VL-108 selected on the unbaked chain, the window names the amber
/// mark of its side pipe in its tree under a «presentación» row with its reason; the pipe the mark
/// names is the one the inspector's drawing note names; and every text of the inspector, the note
/// among them, is character for character what `redes objeto ver --codigo VL-108` gives.
#[test]
fn ca14_the_side_pipe_mark_has_its_row_and_the_note_is_objeto_ver() {
    let project = unbaked_chain_file("paridad-quiebre");
    let r = reference("VL-108 en un quiebre", &project, Some("VL-108"));
    let (mut found, mut unkeyed) = (Vec::new(), Vec::new());
    for tree in &r.trees {
        keyed(tree, &mut found, &mut unkeyed);
    }
    let keys: Vec<&str> = found.iter().map(|(k, _)| k.as_str()).collect();
    let marked: Vec<&str> = keys
        .iter()
        .filter_map(|k| k.strip_prefix(crate::side_pipe_mark::KEY_PREFIX))
        .collect();
    assert!(!marked.is_empty(), "the marks are in the tree: {keys:?}");
    for code in &marked {
        let key = format!("{}{code}", crate::side_pipe_mark::KEY_PREFIX);
        let row = row_of(&key, &r.codes).expect("the mark's row");
        match row.route {
            Route::Presentation(why) => assert!(
                why.contains("marca del aviso `cambio_direccion` de `validar`"),
                "{why}"
            ),
            other => panic!("{key}: {other:?}"),
        }
    }
    let missing = unrowed(keys.iter().copied(), &r.codes);
    assert!(missing.is_empty(), "keys without a row: {missing:?}");

    let notes: Vec<String> = found
        .iter()
        .filter(|(k, _)| k.starts_with("dibujo-nota-"))
        .map(|(_, node)| written(node))
        .collect();
    let side_note = notes
        .iter()
        .find(|n| n.contains("entra de costado"))
        .unwrap_or_else(|| panic!("the note of the side pipe: {notes:?}"));
    assert!(
        side_note.contains("la válvula es recta y el diseño no trae codo"),
        "{side_note}"
    );
    assert!(
        marked
            .iter()
            .any(|code| side_note.contains(&format!("el tramo {code} entra de costado"))),
        "the note names a marked pipe: {side_note} / {marked:?}"
    );

    let mut envelope = |command: &str| run_for(&r, command);
    let (wrong, compared) = text_differences(&found, &r.codes, &mut envelope, esquema());
    assert!(compared > 0);
    assert!(wrong.is_empty(), "{}", wrong.join("\n"));
}
