//! The `--script` walkthroughs the repo keeps, replayed against the window as it is now, and the
//! app options docs/04 names, checked against the ones the app and Rune read (F18-25).
//!
//! Rune's player stops at a click whose key is not on screen, so a walkthrough written for a
//! button that moved into a folded tab of the ribbon broke without any test noticing.

use super::*;
use rune::{Env, Key, KeyEvent, Mods, Runtime};
use serde_json::Value;
use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The project a walkthrough is recorded over.
#[derive(Clone, Copy)]
enum Demo {
    /// `redes proyecto demo`: La Esperanza, the window's project without `REDES_PROJECT`.
    Town,
    /// `redes proyecto ciudad`: Cerro San Bartolo.
    City,
    /// La Esperanza saved in a scratch folder with a rescue beside it: PZ-001 observed and not
    /// saved when the window closed (D148), as `demos/rescate.app.json` prepares it.
    Rescued,
    /// The versioned chain demo with VL-111 pinned to the official flanged valve, as
    /// `demos/vista-de-cerca.app.json` prepares it.
    PinnedChain,
    /// `redes proyecto cadena`: the chain without baking, drawn with its fallback pieces, without
    /// its terrain as `demos/respaldo-visual.app.json` records it.
    UnbakedChain,
}

/// A versioned walkthrough and how it is recorded: its project and its `--scene`.
struct Walkthrough {
    file: &'static str,
    demo: Demo,
    scene: &'static str,
}

/// Every walkthrough the repo keeps, with the command line docs/04 and the README record it with.
const WALKTHROUGHS: &[Walkthrough] = &[
    Walkthrough {
        file: "docs/demo/recorrido.json",
        demo: Demo::Town,
        scene: "detalle",
    },
    Walkthrough {
        file: "docs/demo/recorrido-modos.json",
        demo: Demo::Town,
        scene: "foco",
    },
    Walkthrough {
        file: "docs/demo/recorrido-ciudad.json",
        demo: Demo::City,
        scene: "calle",
    },
    Walkthrough {
        file: "demos/buscar.guion.json",
        demo: Demo::Town,
        scene: "iso",
    },
    Walkthrough {
        file: "demos/rescate.guion.json",
        demo: Demo::Rescued,
        scene: "iso",
    },
    // Recorded with `--scene validar` and CA-06's shot, which only the command line gives: the
    // walkthrough begins with the search, so where it opens does not change what it picks.
    Walkthrough {
        file: "demos/vista-de-cerca.guion.json",
        demo: Demo::PinnedChain,
        scene: "iso",
    },
    // Recorded with `--scene validar` on VL-108's notice, which only the command line chooses: the
    // findings list it opens is there after any validation, and each later step is a search.
    Walkthrough {
        file: "demos/respaldo-visual.guion.json",
        demo: Demo::UnbakedChain,
        scene: "validar",
    },
];

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(relative: &str) -> String {
    let path = repo_root().join(relative);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// Folders a walkthrough could live in; `out/` is ignored by git and `vendor/` is Rune's.
const SEARCHED: &[&str] = &[
    "docs", "demo", "demos", "skills", "scripts", "crates", "tools",
];

fn json_files_under(dir: &Path, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n == "target") {
                continue;
            }
            json_files_under(&path, found);
        } else if path.extension().is_some_and(|e| e == "json") {
            found.push(path);
        }
    }
}

/// The events of a `--script`: an array of timed events, or `{"events": [...]}` as Rune reads it.
fn script_events(json: &Value) -> Option<&Vec<Value>> {
    let events = match json {
        Value::Object(o) => o.get("events")?.as_array()?,
        other => other.as_array()?,
    };
    let timed = |e: &Value| e.get("t").is_some_and(Value::is_number);
    (!events.is_empty() && events.iter().all(timed)).then_some(events)
}

/// Every JSON file in the repo shaped as a `--script`, relative to the root with `/`.
fn versioned_scripts() -> BTreeSet<String> {
    let root = repo_root();
    let mut files = Vec::new();
    for dir in SEARCHED {
        json_files_under(&root.join(dir), &mut files);
    }
    files
        .into_iter()
        .filter(|path| {
            std::fs::read_to_string(path)
                .ok()
                .and_then(|text| serde_json::from_str::<Value>(&text).ok())
                .is_some_and(|json| script_events(&json).is_some())
        })
        .filter_map(|path| {
            let relative = path.strip_prefix(&root).ok()?;
            Some(relative.to_string_lossy().replace('\\', "/"))
        })
        .collect()
}

/// La Esperanza at `<scratch>/demo.redes` with the rescue of a window that observed PZ-001 and
/// closed without saving.
fn rescued_town() -> State {
    let path = crate::scratch::scratch_dir("demo_rescate").join("demo.redes");
    api::guardar(&api::demos::project().unwrap(), &path).unwrap();
    let mut observed = api::abrir(&path).unwrap();
    let base = observed.revision;
    api::aplicar(
        &mut observed,
        api::Comando::Observar {
            codigo: "PZ-001".into(),
            texto: "Tapa rota: reponer".into(),
            ubicacion: None,
        },
    )
    .unwrap();
    api::escribir_rescate(&observed, &path, base).unwrap();
    State::open(api::abrir(&path).unwrap(), Some(path), None)
}

/// `demos/vista-de-cerca.app.json`'s project: the versioned chain demo copied to a scratch folder
/// with its pieces, and VL-111 pinned to the official flanged valve by the real binary, with the
/// repo's official layer and no company or user layer.
fn pinned_chain() -> State {
    let dir = crate::scratch::scratch_dir("demo_vista_de_cerca");
    let demo = repo_root().join("demo");
    for entry in std::fs::read_dir(&demo).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        if path.is_file() && name.starts_with("cadena-completa.") {
            std::fs::copy(&path, dir.join(&name)).unwrap();
        }
    }
    let project = dir.join("cadena-completa.redes");
    let manifest: Value = serde_json::from_str(&read("demos/vista-de-cerca.app.json")).unwrap();
    for order in manifest["preparar"].as_array().unwrap() {
        let order: Vec<&str> = order
            .as_array()
            .unwrap()
            .iter()
            .map(|a| a.as_str().unwrap())
            .collect();
        let out = std::process::Command::new(crate::cli_equals_app::redes_binary())
            .arg("-p")
            .arg(&project)
            .args(&order)
            .current_dir(&dir)
            .env(
                "REDES_BIBLIOTECA_OFICIAL",
                repo_root().join("biblioteca-oficial"),
            )
            .env("REDES_BIBLIOTECA", dir.join("empresa-ausente"))
            .env("REDES_BIBLIOTECA_USUARIO", dir.join("usuario-ausente"))
            .env_remove("APPDATA")
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "redes {order:?}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
    let mut st = State::open(api::abrir(&project).unwrap(), Some(project), None);
    // As `--sin-terreno` among the demo's options leaves it at launch.
    st.layers.terreno = !options_of_the_close_view_demo()
        .iter()
        .any(|o| o == "--sin-terreno");
    st
}

/// `demos/respaldo-visual.app.json`'s project: the chain `redes proyecto cadena` writes, without
/// baking, with the terrain as the demo's options leave it at launch.
fn unbaked_chain() -> State {
    let mut st = State::open(api::demos::cadena().unwrap(), None, None);
    st.layers.terreno = !demo_options(BACKUP_DEMO)
        .iter()
        .any(|o| o == "--sin-terreno");
    st
}

fn window_over(w: &Walkthrough) -> Runtime<State> {
    let mut st = match w.demo {
        Demo::Town => State::open(api::demos::project().unwrap(), None, None),
        Demo::City => State::open(api::demos::ciudad().unwrap(), None, None),
        Demo::Rescued => rescued_town(),
        Demo::PinnedChain => pinned_chain(),
        Demo::UnbakedChain => unbaked_chain(),
    };
    let (_, setup) = snapshot_scenes::SCENES
        .iter()
        .find(|(name, _)| *name == w.scene)
        .unwrap_or_else(|| panic!("{}: no scene {}", w.file, w.scene));
    setup(&mut st);
    let mut rt = Runtime::new(
        st,
        view,
        WINDOW_SIZE,
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.on_key = app_spec().on_key;
    rt.frame(0.0);
    rt
}

fn number(e: &Value, field: &str) -> f32 {
    e.get(field).and_then(Value::as_f64).unwrap_or(0.0) as f32
}

/// Where an event points: its element's centre, or its `x`/`y` in window points.
fn point(rt: &Runtime<State>, e: &Value) -> Result<(f32, f32), String> {
    match e.get("key").and_then(Value::as_str) {
        Some(key) => rt
            .find(key)
            .ok_or_else(|| format!("no element with key {key:?} on screen")),
        None => Ok((number(e, "x"), number(e, "y"))),
    }
}

fn drag(rt: &mut Runtime<State>, (x, y): (f32, f32), e: &Value) {
    let (dx, dy) = (number(e, "dx"), number(e, "dy"));
    rt.pointer_down(x, y);
    for step in 1..=8 {
        let f = step as f32 / 8.0;
        rt.pointer_move(x + dx * f, y + dy * f);
        rt.frame(1.0 / 60.0);
    }
    rt.pointer_up(x + dx, y + dy);
}

fn flag(e: &Value, field: &str) -> bool {
    e.get(field).and_then(Value::as_bool).unwrap_or(false)
}

/// A key event's modifiers as Rune's player reads them on Windows and Linux: `cmd` is held as Ctrl.
fn modifiers(e: &Value) -> Mods {
    let cmd = flag(e, "cmd");
    Mods {
        shift: flag(e, "shift"),
        cmd,
        alt: flag(e, "alt"),
        ctrl: flag(e, "ctrl") || cmd,
        logo: flag(e, "logo"),
    }
}

/// The key a `{"type": "key", "name": …}` event presses, named as Rune's player names them.
fn named_key(name: &str, mods: Mods) -> Result<Key, String> {
    let mut chars = name.chars();
    let single = chars.next().filter(|_| chars.next().is_none());
    Ok(match (name, single) {
        (_, Some(c)) if mods.cmd => Key::Command(c.to_ascii_lowercase()),
        (_, Some(_)) => Key::Text(name.to_string()),
        ("Enter", _) => Key::Enter,
        ("Escape", _) => Key::Escape,
        ("Tab", _) => Key::Tab,
        ("Backspace", _) => Key::Backspace,
        ("Delete", _) => Key::Delete,
        ("Left", _) => Key::Left,
        ("Right", _) => Key::Right,
        ("Up", _) => Key::Up,
        ("Down", _) => Key::Down,
        _ => return Err(format!("this replay does not press the key {name:?} yet")),
    })
}

fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
    rt.key(KeyEvent { key, mods });
    rt.frame(1.0 / 60.0);
}

/// `{"type": "key"}` and `{"type": "type"}`: a key with its modifiers, or text one character at a time.
fn play_keys(rt: &mut Runtime<State>, kind: &str, e: &Value) -> Result<(), String> {
    if kind == "type" {
        let text = e.get("text").and_then(Value::as_str).unwrap_or("");
        for c in text.chars() {
            press(rt, Key::Text(c.to_string()), Mods::default());
        }
        return Ok(());
    }
    let name = e.get("name").and_then(Value::as_str).unwrap_or("");
    let mods = modifiers(e);
    press(rt, named_key(name, mods)?, mods);
    Ok(())
}

/// Plays one event as Rune's player would; what it could not play, and why.
fn play(rt: &mut Runtime<State>, e: &Value) -> Result<(), String> {
    let kind = e.get("type").and_then(Value::as_str).unwrap_or("tap");
    if matches!(kind, "key" | "type") {
        return play_keys(rt, kind, e);
    }
    let (x, y) = point(rt, e)?;
    match kind {
        "click" | "tap" => {
            rt.pointer_down(x, y);
            rt.pointer_up(x, y);
        }
        "drag" => drag(rt, (x, y), e),
        "wheel" => rt.wheel(x, y, number(e, "dy")),
        "move" => rt.pointer_move(x, y),
        other => return Err(format!("this replay does not play {other:?} events yet")),
    }
    Ok(())
}

/// Replays `events` in time order, a frame between them; one line per event that failed.
fn replay(rt: &mut Runtime<State>, events: &[Value]) -> Vec<String> {
    let mut timed: Vec<&Value> = events.iter().collect();
    timed.sort_by(|a, b| number(a, "t").total_cmp(&number(b, "t")));
    let mut failures = Vec::new();
    let mut now = 0.0;
    for e in timed {
        let t = number(e, "t");
        rt.frame(f64::from((t - now).max(0.0)));
        rt.frame(1.0 / 60.0);
        now = t;
        if let Err(why) = play(rt, e) {
            failures.push(format!("t = {t} s: {why}"));
        }
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
    }
    failures
}

/// A walkthrough written for a button that is no longer on screen when it is pressed (a ribbon
/// tab folded, a control renamed) stops Rune's player; each one here plays to the end.
#[test]
fn every_versioned_walkthrough_finds_each_key_it_presses() {
    let mut failures = Vec::new();
    for w in WALKTHROUGHS {
        let json: Value = serde_json::from_str(&read(w.file)).unwrap();
        let events = script_events(&json).unwrap_or_else(|| panic!("{} is not a script", w.file));
        let mut rt = window_over(w);
        failures.extend(
            replay(&mut rt, events)
                .into_iter()
                .map(|line| format!("{} (--scene {}): {line}", w.file, w.scene)),
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The options a demo's manifest records with, as the app reads them.
fn demo_options(manifest: &str) -> Vec<String> {
    let manifest: Value = serde_json::from_str(&read(manifest)).unwrap();
    manifest["opciones"]
        .as_array()
        .unwrap()
        .iter()
        .map(|o| o.as_str().unwrap().to_string())
        .collect()
}

/// The options `demos/vista-de-cerca.app.json` records with, as the app reads them.
fn options_of_the_close_view_demo() -> Vec<String> {
    demo_options("demos/vista-de-cerca.app.json")
}

/// The pinned chain at the shot the demo opens on: `--scene validar` with its options.
fn close_view_window() -> Runtime<State> {
    window_at_the_shot(pinned_chain(), &options_of_the_close_view_demo())
}

/// `st` at the shot of `--scene validar` with `options`, in a window of the size the demos record.
fn window_at_the_shot(mut st: State, options: &[String]) -> Runtime<State> {
    crate::validacion::escena(&mut st, &crate::validacion::Shot::from_args(options));
    let mut rt = Runtime::new(
        st,
        view,
        WINDOW_SIZE,
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.on_key = app_spec().on_key;
    rt.frame(0.0);
    rt
}

fn camera(st: &State) -> (f32, f32, f64, [f64; 3]) {
    (
        st.cam.azimuth,
        st.cam.elevation,
        st.cam.distance,
        st.cam.target,
    )
}

/// The feature test of the close view (VR-01, VR-02, VR-03, VR-08; `demos/vista-de-cerca.app.json`):
/// the baked chain with VL-111 pinned opens at VL-111's support finding (`elemento_apoyo`); the
/// search goes to VL-111, whose drawing notes put its mouths on the axis of TB-111 and TB-112 and
/// give the discrepancy of its support (CA-04); a click on TB-112's drawn run picks it (CA-06);
/// «Halo» takes the halo off and brings it back, the ring staying (CA-17); «Acercar» leaves the
/// camera as choosing TB-112 in the search (CA-11); and in the iso view a click on nothing
/// deselects and one on CL-403's run picks the link (CA-09).
///
/// The review view after a search is closer in `--video` than here (3 m against 4.5 m for
/// VL-111, 12 m against 18 m for CL-403; this test draws with the painter, the video with the
/// GPU; why they differ is not verified), so each click after a search sits where it picks the
/// same thing in both.
#[test]
fn feature_vista_de_cerca_the_pinned_valve_sits_on_its_pipes_and_a_click_picks_what_is_drawn() {
    let json: Value = serde_json::from_str(&read("demos/vista-de-cerca.guion.json")).unwrap();
    let events = script_events(&json).unwrap();
    let mut rt = close_view_window();
    let chosen = rt.state.validacion.chosen.expect("it opens on a finding");
    let finding = &rt.state.validacion.informe.as_ref().unwrap().hallazgos[chosen];
    assert_eq!(finding.regla, "elemento_apoyo");
    assert_eq!(finding.objetos, ["VL-111"]);
    assert_eq!(rt.state.sel.as_deref(), Some("VL-111"));

    let step = |rt: &mut Runtime<State>, i: usize| {
        let failures = replay(rt, &events[i..=i]);
        assert!(failures.is_empty(), "event {i}: {failures:?}");
    };
    for i in 0..=2 {
        step(&mut rt, i);
    }
    assert_eq!(rt.state.sel.as_deref(), Some("VL-111"), "the search");
    let notes: Vec<String> = rt
        .elements()
        .into_iter()
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("dibujo-nota-"))
        })
        .filter_map(|e| e.text)
        .collect();
    assert!(
        notes
            .iter()
            .any(|n| n.contains("bocas en el eje dibujado de TB-111 y TB-112")),
        "{notes:?}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("discrepancia del apoyo") && n.contains("0.500 m")),
        "{notes:?}"
    );

    for i in 3..=4 {
        step(&mut rt, i);
    }
    assert_eq!(
        rt.state.sel.as_deref(),
        Some("TB-112"),
        "the click on the pipe"
    );

    for i in 5..=6 {
        step(&mut rt, i);
    }
    assert!(!rt.state.halo && rt.find(crate::selection_glow::LAMP_KEY).is_none());
    assert!(rt.find("anillo-seleccion").is_some(), "the ring stays");
    step(&mut rt, 7);
    assert!(rt.state.halo && rt.find(crate::selection_glow::LAMP_KEY).is_some());

    step(&mut rt, 8);
    // The same walkthrough up to «Acercar», then TB-112 chosen in the search instead.
    let mut by_search = close_view_window();
    for i in 0..=7 {
        step(&mut by_search, i);
    }
    by_search.state.choose_search_result("TB-112");
    assert_eq!(camera(&rt.state), camera(&by_search.state), "Acercar");
    assert_eq!(
        rt.state.opts.foco,
        rt.state.project.link_by_code("TB-112").map(|l| l.id),
        "focused as Foco does"
    );

    for i in 9..=12 {
        step(&mut rt, i);
    }
    assert_eq!(rt.state.sel.as_deref(), Some("CL-403"), "the search");
    assert_eq!(
        (rt.state.cam.azimuth, rt.state.cam.elevation),
        (-55.0, 32.0)
    );
    step(&mut rt, 13);
    assert_eq!(rt.state.sel, None, "a click on nothing deselects");
    step(&mut rt, 14);
    assert_eq!(rt.state.sel.as_deref(), Some("CL-403"), "the link's run");
    assert_eq!(events.len(), 15);
}

/// The manifest of the fallback pieces' demo (`scripts/demo.ps1 respaldo-visual`).
const BACKUP_DEMO: &str = "demos/respaldo-visual.app.json";

/// The texts of the drawing notes the inspector shows.
fn drawing_notes(rt: &Runtime<State>) -> Vec<String> {
    rt.elements()
        .into_iter()
        .filter(|e| {
            e.key
                .as_deref()
                .is_some_and(|k| k.starts_with("dibujo-nota-"))
        })
        .filter_map(|e| e.text)
        .collect()
}

/// The `cambio_direccion` notice of VL-108 in a report: a valve in a turn without an elbow (D150).
fn is_the_notice_of_vl108(h: &Value) -> bool {
    h["regla"] == "cambio_direccion" && h["severidad"] == "aviso" && h["objetos"][0] == "VL-108"
}

/// The feature test of the fallback pieces (VR-04 to VR-07, D150, D151;
/// `demos/respaldo-visual.app.json` and `demos/respaldo-visual-cli.tape`): the unbaked chain opens
/// on Validar's `cambio_direccion` notice of VL-108, a valve in a turn without an elbow, which the
/// findings list shows first (CA-10); its side pipe carries the amber mark and the drawing note says
/// which pipe comes in from the side and why (CA-13), then in plan; the search goes to VL-110 up
/// close (CA-03), to the tee AX-002, the bend AX-001 and TB-003 with its turn (CA-08), and to RJ-002
/// in plan, whose note says that CL-307 comes in downstream of the screen (CA-17, CA-18). The CLI
/// gives the notice with `redes validar --solo cambio_direccion`, its threshold, its source and
/// `ok:true`, without saving (CA-10).
#[test]
fn feature_respaldo_visual_the_unbaked_chain_is_drawn_for_review() {
    let json: Value = serde_json::from_str(&read("demos/respaldo-visual.guion.json")).unwrap();
    let events = script_events(&json).unwrap();
    let mut rt = window_at_the_shot(unbaked_chain(), &demo_options(BACKUP_DEMO));
    assert!(!rt.state.layers.terreno, "--sin-terreno");
    let chosen = rt.state.validacion.chosen.expect("it opens on a finding");
    let finding = &rt.state.validacion.informe.as_ref().unwrap().hallazgos[chosen];
    assert_eq!(
        (finding.regla.as_str(), finding.severidad),
        ("cambio_direccion", api::validar::Severidad::Aviso)
    );
    assert_eq!(finding.objetos.first().map(String::as_str), Some("VL-108"));
    assert_eq!(rt.state.sel.as_deref(), Some("VL-108"));

    let side_marks: Vec<String> = rt
        .elements()
        .into_iter()
        .filter_map(|e| e.key)
        .filter(|k| k.starts_with(crate::side_pipe_mark::KEY_PREFIX))
        .collect();
    let notes = drawing_notes(&rt);
    let side_note = notes
        .iter()
        .find(|n| n.contains("entra de costado"))
        .unwrap_or_else(|| panic!("VL-108's note: {notes:?}"));
    assert!(
        side_note.contains("la válvula es recta y el diseño no trae codo (D150)"),
        "{side_note}"
    );
    assert!(
        side_marks.iter().any(|k| {
            let pipe = &k[crate::side_pipe_mark::KEY_PREFIX.len()..];
            side_note.contains(&format!("el tramo {pipe} entra de costado"))
        }),
        "the amber mark is on the pipe the note names: {side_marks:?} / {side_note}"
    );

    let step = |rt: &mut Runtime<State>, i: usize| {
        let failures = replay(rt, &events[i..=i]);
        assert!(failures.is_empty(), "event {i}: {failures:?}");
    };
    step(&mut rt, 0);
    step(&mut rt, 1);
    let first_row = rt.elements().into_iter().filter_map(|e| e.key).find(|k| {
        k.strip_prefix("hallazgo-")
            .is_some_and(|i| i.parse::<usize>().is_ok())
    });
    assert_eq!(
        first_row,
        Some(format!("hallazgo-{chosen}")),
        "the findings list shows VL-108's notice first"
    );
    step(&mut rt, 2);
    assert!(rt.find(&format!("hallazgo-{chosen}")).is_none(), "folded");
    step(&mut rt, 3);
    step(&mut rt, 4);
    assert!(rt.state.cam.elevation > 80.0, "VL-108 in plan");

    let mut at = 5;
    for code in ["VL-110", "AX-002", "AX-001", "TB-003", "RJ-002"] {
        for i in at..at + 3 {
            step(&mut rt, i);
        }
        at += 3;
        assert_eq!(rt.state.sel.as_deref(), Some(code), "the search for {code}");
    }
    step(&mut rt, 20);
    assert!(rt.state.cam.elevation > 80.0, "RJ-002 in plan");
    let notes = drawing_notes(&rt);
    assert!(
        notes.iter().any(|n| n.contains(
            "el colector CL-307 entra aguas abajo de la reja: el agua que trae no cruza las barras"
        )),
        "{notes:?}"
    );
    assert_eq!(events.len(), 21);

    let project = crate::scratch::scratch_dir("demo_respaldo_visual").join("cadena.redes");
    api::guardar(&api::demos::cadena().unwrap(), &project).unwrap();
    let before = std::fs::read(&project).unwrap();
    let out = std::process::Command::new(crate::cli_equals_app::redes_binary())
        .arg("-p")
        .arg(&project)
        .args(["validar", "--solo", "cambio_direccion"])
        .env_remove("REDES_PROJECT")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let envelope: Value = serde_json::from_slice(&out.stdout).unwrap();
    assert_eq!(envelope["ok"], true);
    let findings = envelope["data"]["hallazgos"].as_array().unwrap();
    let notice = findings
        .iter()
        .find(|h| is_the_notice_of_vl108(h))
        .unwrap_or_else(|| panic!("VL-108's notice: {findings:?}"));
    assert_eq!(notice["objetos"].as_array().unwrap().len(), 3, "{notice}");
    assert!(
        (notice["medido"].as_f64().unwrap() - 90.0).abs() <= 0.1,
        "{notice}"
    );
    assert_eq!(
        (notice["umbral"].as_f64(), notice["unidad"].as_str()),
        (Some(0.5), Some("°"))
    );
    assert_eq!(
        notice["fuente_umbral"],
        "referencia de Redes, no norma: una válvula es una pieza recta (D150)"
    );
    assert!(
        !findings.iter().any(|h| h["severidad"] == "no_evaluable"
            && h["objetos"][0]
                .as_str()
                .is_some_and(|c| c.starts_with("VL-"))),
        "no valve is left as not judged"
    );
    assert_eq!(
        std::fs::read(&project).unwrap(),
        before,
        "validar does not save"
    );
    let _ = std::fs::remove_dir_all(project.parent().unwrap());
}

/// A script added to the repo is replayed too: it needs its row in [`WALKTHROUGHS`].
#[test]
fn every_script_in_the_repo_is_replayed() {
    let listed: BTreeSet<String> = WALKTHROUGHS.iter().map(|w| w.file.to_string()).collect();
    let found = versioned_scripts();
    assert!(
        found.contains("docs/demo/recorrido.json"),
        "the search finds the scripts: {found:?}"
    );
    let unlisted: Vec<_> = found.difference(&listed).collect();
    let gone: Vec<_> = listed.difference(&found).collect();
    assert!(
        unlisted.is_empty() && gone.is_empty(),
        "scripts without a row in WALKTHROUGHS: {unlisted:?}; rows without a script: {gone:?}"
    );
}

/// The keys of a walkthrough reach the window: `Ctrl K`, the typed text and Enter of the search
/// demo select the manhole it types and close the search. The `iso` scene already selects
/// PZ-001, so "some manhole selected" would pass with a search that found nothing.
#[test]
fn the_search_walkthrough_presses_its_keys() {
    let w = WALKTHROUGHS
        .iter()
        .find(|w| w.file == "demos/buscar.guion.json")
        .unwrap();
    let json: Value = serde_json::from_str(&read(w.file)).unwrap();
    let mut rt = window_over(w);
    assert_ne!(rt.state.sel.as_deref(), Some("PZ-007"));
    let failures = replay(&mut rt, script_events(&json).unwrap());
    assert!(failures.is_empty(), "{failures:?}");
    assert!(!rt.state.search.is_open());
    assert_eq!(rt.state.sel.as_deref(), Some("PZ-007"));
}

/// The feature test of the rescue (C5, D148; `demos/rescate.app.json`): the window opens on the
/// choice, Recuperar brings PZ-001 observed and not saved, `Ctrl Z` undoes the remark, `Ctrl Y`
/// redoes it and `Ctrl S` saves: the `.redes` has the remark, the window is clean and the rescue is
/// gone. CA-04, CA-05, CA-10, CA-11.
#[test]
fn the_rescue_walkthrough_recovers_undoes_redoes_and_saves() {
    let w = WALKTHROUGHS
        .iter()
        .find(|w| w.file == "demos/rescate.guion.json")
        .unwrap();
    let json: Value = serde_json::from_str(&read(w.file)).unwrap();
    let mut rt = window_over(w);
    assert!(rt.state.rescue_pending(), "the window opens on the choice");
    let path = rt.state.path.clone().unwrap();
    let remarks = |st: &State| {
        st.project
            .node_by_code("PZ-001")
            .unwrap()
            .observaciones
            .len()
    };
    assert_eq!(remarks(&rt.state), 0);
    let failures = replay(&mut rt, script_events(&json).unwrap());
    assert!(failures.is_empty(), "{failures:?}");
    rt.state.finish_saving();
    assert!(!rt.state.rescue_pending());
    assert_eq!(remarks(&rt.state), 1, "Ctrl Y redid the remark");
    assert!(!rt.state.dirty, "{:?}", rt.state.aviso);
    assert!(
        rt.state
            .aviso
            .as_deref()
            .unwrap_or("")
            .starts_with("Guardado")
    );
    let saved = api::abrir(&path).unwrap();
    assert_eq!(saved.node_by_code("PZ-001").unwrap().observaciones.len(), 1);
    assert!(
        api::leer_rescate(&path).unwrap().is_none(),
        "the rescue is gone"
    );
    let _ = std::fs::remove_dir_all(path.parent().unwrap());
}

/// The replay does catch a key that is not on screen.
#[test]
fn a_key_that_is_not_on_screen_fails_the_replay() {
    let mut rt = window_over(&WALKTHROUGHS[0]);
    let events: Vec<Value> = serde_json::from_str(
        r#"[{"t": 0.2, "type": "click", "key": "btn-que-no-existe"},
            {"t": 0.4, "type": "click", "key": "pestana-vista"}]"#,
    )
    .unwrap();
    let failures = replay(&mut rt, &events);
    assert_eq!(failures.len(), 1, "{failures:?}");
    assert!(failures[0].contains("btn-que-no-existe"), "{failures:?}");
}

/// The options of the app's command line: the string literals `"--…"` of its code outside the
/// test modules, and the ones Rune's tooling reads (`--snap`, `--tree`, `--script`…).
fn app_options() -> BTreeSet<String> {
    let mut sources = Vec::new();
    collect_rs(&repo_root().join("crates/redes-app/src"), &mut sources);
    sources.push(repo_root().join("vendor/rune/crates/rune/src/tooling/args.rs"));
    let mut options = BTreeSet::new();
    for path in sources {
        let text = std::fs::read_to_string(&path).unwrap();
        options.extend(quoted_options(without_test_module(&text)));
    }
    options
}

/// Files that are only compiled for the tests.
const TEST_ONLY_FILES: &[&str] = &["tests.rs", "cli_equals_app.rs", "versioned_scripts.rs"];

fn collect_rs(dir: &Path, found: &mut Vec<PathBuf>) {
    for entry in std::fs::read_dir(dir).unwrap().flatten() {
        let path = entry.path();
        let name = path.file_name().map(|n| n.to_string_lossy().into_owned());
        if path.is_dir() {
            collect_rs(&path, found);
        } else if path.extension().is_some_and(|e| e == "rs")
            && !TEST_ONLY_FILES.contains(&name.as_deref().unwrap_or(""))
        {
            found.push(path);
        }
    }
}

/// `text` up to its inline test module: an option the tests still name is not one the app reads.
fn without_test_module(text: &str) -> &str {
    let mut at = 0;
    while let Some(found) = text[at..].find("#[cfg(test)]") {
        let start = at + found;
        let next = text[start..].lines().nth(1).unwrap_or("").trim();
        if (next.starts_with("mod ") || next.starts_with("pub(crate) mod ")) && next.ends_with('{')
        {
            return &text[..start];
        }
        at = start + 1;
    }
    text
}

fn quoted_options(text: &str) -> impl Iterator<Item = String> + '_ {
    text.split("\"--").skip(1).filter_map(|rest| {
        let name: String = rest
            .chars()
            .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
            .collect();
        (!name.is_empty() && rest[name.len()..].starts_with('"')).then(|| format!("--{name}"))
    })
}

/// The `--options` of `text` (each `--` followed by a lowercase word).
fn named_options(text: &str) -> BTreeSet<String> {
    text.match_indices("--")
        .filter(|(at, _)| at.checked_sub(1).and_then(|b| text.as_bytes().get(b)) != Some(&b'-'))
        .filter_map(|(at, _)| {
            let name: String = text[at + 2..]
                .chars()
                .take_while(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || *c == '-')
                .collect();
            let starts_with_letter = name.starts_with(|c: char| c.is_ascii_lowercase());
            starts_with_letter.then(|| format!("--{}", name.trim_end_matches('-')))
        })
        .collect()
}

/// The paragraphs of a Markdown text: list items and runs of lines between blanks; in a code
/// fence, each command (its lines joined by PowerShell's «`»), since a fence mixes `redes` and
/// `redes-app` command lines.
fn paragraphs(text: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut current = String::new();
    let mut in_fence = false;
    for line in text.lines() {
        let trimmed = line.trim_start();
        let fence = trimmed.starts_with("```");
        let continued = current.trim_end().ends_with('`') && !current.trim_end().ends_with("```");
        let breaks = fence
            || (in_fence && !continued)
            || (!in_fence && (trimmed.is_empty() || trimmed.starts_with("- ")));
        if breaks && !current.is_empty() {
            out.push(std::mem::take(&mut current));
        }
        if fence {
            in_fence = !in_fence;
        }
        current.push_str(line);
        current.push('\n');
    }
    out.push(current);
    out
}

/// A paragraph about the app's command line: it names the binary or a capture option, or says
/// what an option does for a capture or at launch.
fn about_the_app(paragraph: &str) -> bool {
    let marks = [
        "redes-app",
        "--snap",
        "--tree",
        "--script",
        "--scene",
        "captura",
        "al arrancar",
    ];
    marks.iter().any(|mark| paragraph.contains(mark))
}

/// Cargo's own flags, which the guide writes before `--` on the same command lines.
const CARGO_FLAGS: &[&str] = &["--release", "--example", "--bin"];

/// docs/04 names no option the app no longer reads (`--rotulo` outlived its code once).
#[test]
fn the_guide_names_only_options_the_app_reads() {
    let known = app_options();
    assert!(known.contains("--seleccion") && known.contains("--snap"));
    let unknown: BTreeSet<String> = paragraphs(&read("docs/04-guia.md"))
        .iter()
        .filter(|p| about_the_app(p))
        .flat_map(|p| named_options(p))
        .filter(|o| !known.contains(o) && !CARGO_FLAGS.contains(&o.as_str()))
        .collect();
    assert!(
        unknown.is_empty(),
        "docs/04 names app options the app does not read: {unknown:?}"
    );
}

#[test]
fn an_option_is_read_from_markdown_and_from_code() {
    assert_eq!(
        named_options("`--snap out.png --scene iso` y ---- y `--perfil-plegado`."),
        ["--perfil-plegado", "--scene", "--snap"]
            .map(String::from)
            .into()
    );
    let code = "a == \"--cpu\" || b == \"--sin-terreno\"; \"--\"";
    assert_eq!(
        quoted_options(code).collect::<Vec<_>>(),
        ["--cpu", "--sin-terreno"]
    );
    let text = "fn f() { \"--real\" }\n#[cfg(test)]\nmod tests {\n \"--vieja\" }\n";
    assert_eq!(without_test_module(text), "fn f() { \"--real\" }\n");
    assert!(!about_the_app("`redes perfil --desde PZ-1`"));
    let fence = "```\nredes-app --snap a.png `\n  --pointer\nredes info --pretty\n```\n";
    let commands = paragraphs(fence);
    assert!(commands.contains(&"redes-app --snap a.png `\n  --pointer\n".to_string()));
    assert!(commands.contains(&"redes info --pretty\n".to_string()));
}
