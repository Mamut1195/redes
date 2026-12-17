use super::*;
use crate::preferences::{Remembered, halo_at_launch};
use redes_core::api::DiskStorage;
use redes_core::api::preferencias::AppPreferences;
use redes_core::api::validar::{Hallazgo, Informe};
use rune::{Env, Runtime};

fn finding(severidad: Severidad, code: &str) -> Hallazgo {
    Hallazgo {
        regla: "profundidad_pozo".into(),
        severidad,
        objetos: vec![code.into()],
        medido: None,
        umbral: None,
        unidad: String::new(),
        mensaje: String::new(),
        falta: None,
        ubicacion: None,
        abscisa: None,
        threshold_source: String::new(),
    }
}

/// The demo chain with `code` selected and the camera on it, as `--seleccion` leaves it.
fn selected(code: &str) -> State {
    let mut st = State::open(redes_core::api::demos::cadena().unwrap(), None, None);
    let args: Vec<String> = ["--seleccion", code]
        .iter()
        .map(|s| s.to_string())
        .collect();
    crate::snapshot_scenes::select_requested(&mut st, &args).unwrap();
    assert_eq!(st.sel.as_deref(), Some(code));
    st
}

#[test]
fn the_light_takes_the_gravest_finding_of_the_selected_object() {
    let mut st = selected("PZ-302");
    assert_eq!(tone(&st), Tone::Selection);
    let report = |hallazgos| Informe {
        hallazgos,
        resumen: Vec::new(),
    };
    st.validacion.informe = Some(report(vec![finding(Severidad::Grave, "PZ-303")]));
    assert_eq!(tone(&st), Tone::Selection, "another object's finding");
    st.validacion.informe = Some(report(vec![
        finding(Severidad::Informativo, "PZ-302"),
        finding(Severidad::Aviso, "PZ-302"),
    ]));
    assert_eq!(tone(&st), Tone::Warning);
    st.validacion.informe = Some(report(vec![
        finding(Severidad::Aviso, "PZ-302"),
        finding(Severidad::Grave, "PZ-302"),
    ]));
    assert_eq!(tone(&st), Tone::Severe);
    st.sel = None;
    assert_eq!(tone(&st), Tone::Selection);
}

/// F18-20: the middle of CL-307 lies off the view of its finding; its glow goes on the ring.
#[test]
fn a_long_pipe_glows_at_its_finding_s_ring() {
    let mut st = State::open(redes_core::api::demos::cadena().unwrap(), None, None);
    let capture: Vec<String> = [
        "--scene",
        "validar",
        "--objeto",
        "CL-307",
        "--seleccion",
        "CL-307",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect();
    crate::validacion::escena(&mut st, &crate::validacion::Shot::from_args(&capture));
    crate::snapshot_scenes::select_requested(&mut st, &capture).unwrap();
    let ring = crate::validacion::marker_centre(&st).expect("the ring is drawn");
    assert_eq!(on_canvas(&st), Some(ring));
    assert_eq!(tone(&st), Tone::Warning, "its finding is a warning");
}

#[test]
fn a_pipe_s_light_hangs_halfway_along_it_in_plan() {
    let path = [
        P3::new(0.0, 0.0, 10.0),
        P3::new(30.0, 0.0, 9.0),
        P3::new(30.0, 10.0, 8.0),
    ];
    let m = middle_of(&path).expect("a middle");
    assert_eq!([m.x, m.y], [20.0, 0.0]);
    assert!((m.z - (10.0 - 2.0 / 3.0)).abs() < 1e-9);
    assert_eq!(middle_of(&path[..1]), Some(path[0]));
    assert_eq!(middle_of(&[]), None);
}

/// F18-20: the selection glows on the view, and the frame's warm light hangs over the glow's
/// middle in device pixels.
#[test]
fn the_selection_glows_on_the_view_and_the_light_hangs_over_it() {
    let st = selected("PZ-302");
    let [x, y] = on_canvas(&st).expect("the selection is in the clear part of the view");
    assert_eq!(glow(&st).len(), 2, "halo and ring");
    let mut nothing = selected("PZ-302");
    nothing.sel = None;
    assert!(glow(&nothing).is_empty());

    let mut rt = Runtime::new(
        st,
        crate::view,
        (1280.0, 800.0),
        Env {
            system_dark: true,
            scale: 2.0,
        },
    );
    rt.frame(0.0);
    rt.frame(1.0 / 60.0);
    let (view, _) = rt.presented(crate::VIEW_KEY).expect("the view");
    let lamp = lamp(&rt, 2.0).expect("the glow is laid out");
    assert_eq!(lamp.tone, Tone::Selection);
    let (cx, cy) = (view[0] + x, view[1] + y);
    assert!(
        (lamp.at[0] - cx * 2.0).abs() < 2.0 && (lamp.at[1] - cy * 2.0).abs() < 2.0,
        "light at {:?}, selection at ({cx}, {cy}) points",
        lamp.at
    );
}

// Vista de cerca (VR-08): the halo turns off from the ribbon and from `--sin-halo`; the ring, the
// selection's colour and its label stay.

fn args(v: &[&str]) -> Vec<String> {
    v.iter().map(|s| s.to_string()).collect()
}

/// The versioned chain at CA-17's shot (VL-111 at 2.5 m) with TB-112 selected, as the click of
/// CA-06 leaves it.
fn tb_112_near_vl_111() -> State {
    let path =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/cadena-completa.redes");
    let mut st = State::open(redes_core::api::abrir(&path).unwrap(), Some(path), None);
    let shot = args(&[
        "--scene",
        "validar",
        "--objeto",
        "VL-111",
        "--distancia",
        "2.5",
        "--azimut",
        "200",
        "--elevacion",
        "30",
    ]);
    crate::validacion::escena(&mut st, &crate::validacion::Shot::from_args(&shot));
    st.sel = Some("TB-112".into());
    st.rebuild();
    st
}

/// The app's window over `st` at the launch's size, as a `--script` plays it.
fn window_over(st: State) -> Runtime<State> {
    let spec = crate::app_spec();
    let mut rt = Runtime::new(
        st,
        spec.view,
        crate::WINDOW_SIZE,
        Env {
            system_dark: true,
            scale: 1.0,
        },
    );
    rt.on_key = spec.on_key;
    rt.frame(0.0);
    rt.frame(1.0);
    rt
}

/// A script's click on the element with `key`, which must be on screen.
fn click_key(rt: &mut Runtime<State>, key: &str) {
    rt.frame(1.0);
    let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} is on screen"));
    rt.pointer_down(x, y);
    rt.pointer_up(x, y);
    rt.frame(1.0 / 60.0);
    rt.frame(1.0 / 60.0);
}

/// What marks the selection besides the halo: the ring on the view, the selected code (the 3D
/// pass and the painter tint what `sel` names) and the label of the selection over the view.
fn marks(rt: &Runtime<State>) -> (bool, Option<String>, Vec<String>) {
    let labels = rt
        .state
        .scene
        .etiquetas
        .iter()
        .filter(|e| e.seleccion)
        .map(|e| e.texto.clone())
        .collect();
    (
        rt.find("anillo-seleccion").is_some(),
        rt.state.sel.clone(),
        labels,
    )
}

/// The halo's button in the accessibility tree: whether it reads as pressed (on).
fn button_reads_on(rt: &Runtime<State>) -> bool {
    fn find<'a>(v: &'a serde_json::Value, key: &str) -> Option<&'a serde_json::Value> {
        if v["key"] == key {
            return Some(v);
        }
        v["children"].as_array()?.iter().find_map(|c| find(c, key))
    }
    let tree = rt.accessibility_json();
    let button = find(&tree, HALO_BUTTON_KEY).expect("the halo's button is in the tree");
    button["states"]
        .as_array()
        .is_some_and(|s| s.iter().any(|v| v == "checked"))
}

/// CA-17: with TB-112 selected, a script presses the Vista tab and «Halo»: the halo
/// (`luz-seleccion`) and the warm light go, the ring, the selection's colour and its label stay;
/// the button says it is off; pressing it again brings them back.
#[test]
fn ca17_the_halo_button_turns_the_halo_and_its_light_off_and_back_on() {
    let mut rt = window_over(tb_112_near_vl_111());
    assert!(rt.find(LAMP_KEY).is_some(), "the halo is drawn at launch");
    assert!(lamp(&rt, 1.0).is_some(), "the warm light hangs over it");
    let before = marks(&rt);
    assert!(before.0, "the ring is drawn");
    assert_eq!(before.1.as_deref(), Some("TB-112"));

    click_key(&mut rt, "pestana-vista");
    assert!(button_reads_on(&rt), "the button says the halo is on");
    click_key(&mut rt, HALO_BUTTON_KEY);
    assert!(!rt.state.halo);
    assert!(rt.find(LAMP_KEY).is_none(), "the halo is gone");
    assert_eq!(lamp(&rt, 1.0), None, "the warm light is gone with it");
    assert_eq!(
        crate::lighting::lights(lamp(&rt, 1.0), true, 1.0).len(),
        1,
        "only the cool light over the window"
    );
    assert_eq!(marks(&rt), before, "ring, selection colour and label stay");
    assert!(!button_reads_on(&rt), "the button says the halo is off");

    click_key(&mut rt, HALO_BUTTON_KEY);
    assert!(rt.state.halo);
    assert!(rt.find(LAMP_KEY).is_some(), "the halo is back");
    assert!(lamp(&rt, 1.0).is_some(), "and its light");
    assert_eq!(marks(&rt), before);
    assert!(button_reads_on(&rt));
}

/// UX: the ribbon's buttons take no Tab focus (the tree and the note keep it); the keyboard reaches
/// what «Halo» does with `H`, as it reaches Foco with `F`: the same halo, off and back on.
#[test]
fn the_halo_key_does_what_the_button_does() {
    let press_h = |rt: &mut Runtime<State>| {
        rt.key(rune::KeyEvent {
            key: rune::Key::Text(crate::keyboard::HALO_KEY.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
    };
    let mut by_button = window_over(tb_112_near_vl_111());
    click_key(&mut by_button, "pestana-vista");
    click_key(&mut by_button, HALO_BUTTON_KEY);
    let mut by_key = window_over(tb_112_near_vl_111());
    press_h(&mut by_key);
    assert!(!by_key.state.halo && !by_button.state.halo);
    assert!(by_key.find(LAMP_KEY).is_none());
    assert_eq!(lamp(&by_key, 1.0), None);
    press_h(&mut by_key);
    assert!(by_key.state.halo, "H again turns it back on");
    assert!(by_key.find(LAMP_KEY).is_some());
}

/// ARQ: turning the halo off and on changes neither the project, its revision nor its journal,
/// and goes through no `Comando` (the project is the very same one).
#[test]
fn the_halo_does_not_touch_the_project() {
    let mut rt = window_over(tb_112_near_vl_111());
    let project = std::sync::Arc::clone(&rt.state.project);
    let (revision, journal) = (project.revision, project.journal.len());
    click_key(&mut rt, "pestana-vista");
    click_key(&mut rt, HALO_BUTTON_KEY);
    click_key(&mut rt, HALO_BUTTON_KEY);
    click_key(&mut rt, HALO_BUTTON_KEY);
    assert!(std::sync::Arc::ptr_eq(&project, &rt.state.project));
    assert_eq!(rt.state.project.revision, revision);
    assert_eq!(rt.state.project.journal.len(), journal);
    assert!(!rt.state.dirty && rt.state.edits == 0, "nothing to save");
}

/// CA-18: `--sin-halo` turns the halo off at launch, with `--snap`, `--video` or `--script`; the
/// selection has no halo nor warm light from the first frame, and keeps its ring.
#[test]
fn ca18_sin_halo_starts_without_the_halo() {
    for capture in [
        &["--snap", "x.png"][..],
        &["--video", "x.mp4"][..],
        &["--script", "x.json"][..],
    ] {
        assert!(halo_at_launch(&args(capture)), "{capture:?}: on by default");
        let mut off = args(capture);
        off.push("--sin-halo".into());
        assert!(!halo_at_launch(&off), "{off:?}");
    }
    assert!(halo_at_launch(&[]));

    let mut st = tb_112_near_vl_111();
    st.halo = halo_at_launch(&args(&["--snap", "x.png", "--sin-halo"]));
    let rt = window_over(st);
    assert!(rt.find(LAMP_KEY).is_none(), "no halo in the first frame");
    assert_eq!(lamp(&rt, 1.0), None);
    assert!(rt.find("anillo-seleccion").is_some(), "the ring stays");
}

/// CA-19: the halo at launch is the remembered one, and `--sin-halo` still turns it off.
#[test]
fn ca19_the_halo_at_launch_is_the_remembered_one() {
    let (on, off) = (
        AppPreferences { halo: true },
        AppPreferences { halo: false },
    );
    let launch = |args: &[&str], halo: AppPreferences| {
        let mut st = tb_112_near_vl_111();
        st.halo = halo_at_launch(&self::args(args));
        Remembered {
            file: None,
            preferences: halo,
            notice: None,
        }
        .apply(&mut st);
        st.halo
    };
    assert!(launch(&[], on));
    assert!(!launch(&[], off), "remembered off, starts off");
    assert!(!launch(&["--sin-halo"], on));
    assert!(!launch(&["--sin-halo"], off));
}

/// The bytes and the time of `file`, to see that nothing touched it.
fn stamp(file: &std::path::Path) -> (Vec<u8>, std::time::SystemTime) {
    let bytes = std::fs::read(file).unwrap();
    (bytes, std::fs::metadata(file).unwrap().modified().unwrap())
}

/// CA-19: with the preference file in a scratch folder, turning the halo off, closing and opening
/// again starts without the halo; the `.redes`, its revision and its journal stay as they were.
#[test]
fn ca19_turning_the_halo_off_is_remembered_at_the_next_launch() {
    let file = crate::scratch::scratch_dir("halo-recordado")
        .join("Redes")
        .join("preferencias.json");
    let launch = || {
        let found = Remembered::read(&DiskStorage, Some(file.clone()));
        assert_eq!(found.notice, None);
        let mut st = tb_112_near_vl_111();
        found.apply(&mut st);
        st
    };
    let first = launch();
    let redes = first.path.clone().unwrap();
    let redes_before = stamp(&redes);
    let (revision, journal) = (first.project.revision, first.project.journal.len());
    let mut rt = window_over(first);
    assert!(rt.find(LAMP_KEY).is_some(), "no file yet: the halo is on");
    let notice = rt.state.aviso.clone();
    click_key(&mut rt, "pestana-vista");
    click_key(&mut rt, HALO_BUTTON_KEY);
    assert!(!rt.state.halo);
    assert_eq!(rt.state.aviso, notice, "kept without a word");
    assert!(file.is_file(), "kept in its folder, made for it");
    assert_eq!(rt.state.project.revision, revision);
    assert_eq!(rt.state.project.journal.len(), journal);
    assert!(!rt.state.dirty);
    drop(rt);
    assert_eq!(stamp(&redes), redes_before, "the .redes is not touched");

    let rt = window_over(launch());
    assert!(!rt.state.halo, "the next launch starts without the halo");
    assert!(rt.find(LAMP_KEY).is_none());
    assert_eq!(lamp(&rt, 1.0), None);
    assert!(rt.find("anillo-seleccion").is_some(), "the ring stays");
}

/// CA-19: an unreadable preference file starts the window with the halo and the status bar says
/// so; the file is left as it was.
#[test]
fn ca19_an_unreadable_preference_is_told_in_the_status_bar() {
    let file = crate::scratch::scratch_dir("halo-ilegible").join("preferencias.json");
    std::fs::write(
        &file,
        "{\"schema\": \"redes.preferencias/1\", \"halo\": no}",
    )
    .unwrap();
    let before = stamp(&file);
    let found = Remembered::read(&DiskStorage, Some(file.clone()));
    let mut st = tb_112_near_vl_111();
    found.apply(&mut st);
    let rt = window_over(st);
    assert!(
        rt.state.halo && rt.find(LAMP_KEY).is_some(),
        "starts with the halo"
    );
    let shown = rt
        .elements()
        .into_iter()
        .find(|e| e.key.as_deref() == Some("barra-aviso"))
        .and_then(|e| e.text)
        .unwrap_or_default();
    assert!(shown.contains("ilegible"), "{shown}");
    assert_eq!(stamp(&file), before, "the file is left as it was");
}

/// B1 of the review (`dat/proyecto-danado`, r1-adv-3): a file not read as `redes.preferencias/1`
/// (a `.redes`, another app's JSON, a large one) is never written: «Halo» and `H` turn the halo
/// off and on, the file keeps every byte, and the status bar says this session keeps nothing.
#[test]
fn b1_a_file_not_read_as_preferences_is_never_written() {
    let dir = crate::scratch::scratch_dir("halo-archivo-ajeno");
    let redes =
        std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../demo/cadena-completa.redes");
    let foreign = [
        ("victima.redes", std::fs::read(redes).unwrap()),
        (
            "grande.json",
            format!(
                "{{\"schema\":\"otra.cosa/1\",\"datos\":\"{}\"}}",
                "x".repeat(6000)
            )
            .into_bytes(),
        ),
        (
            "otro-schema.json",
            b"{\"schema\":\"otra.app/3\",\"usuario\":\"ana\",\"tema\":\"oscuro\"}".to_vec(),
        ),
        ("roto.json", b"esto no es json".to_vec()),
    ];
    for (name, bytes) in foreign {
        let file = dir.join(name);
        std::fs::write(&file, &bytes).unwrap();
        let found = Remembered::read(&DiskStorage, Some(file.clone()));
        let mut st = tb_112_near_vl_111();
        found.apply(&mut st);
        let mut rt = window_over(st);
        let notice = rt.state.aviso.clone().unwrap_or_default();
        assert!(notice.contains("no se guarda"), "{name}: {notice}");
        click_key(&mut rt, "pestana-vista");
        click_key(&mut rt, HALO_BUTTON_KEY);
        assert!(!rt.state.halo, "{name}: the halo still turns off");
        rt.key(rune::KeyEvent {
            key: rune::Key::Text(crate::keyboard::HALO_KEY.into()),
            mods: rune::Mods::default(),
        });
        rt.frame(1.0 / 60.0);
        assert!(rt.state.halo, "{name}: and back on with H");
        assert_eq!(
            std::fs::read(&file).unwrap(),
            bytes,
            "{name} keeps every byte"
        );
    }
}

/// FIA: a preference that cannot be written is told in the status bar with its cause, and the
/// halo still turns off.
#[test]
fn fia_a_preference_that_cannot_be_written_is_told_in_the_status_bar() {
    let dir = crate::scratch::scratch_dir("halo-sin-escribir");
    let not_a_folder = dir.join("no-es-carpeta");
    std::fs::write(&not_a_folder, "").unwrap();
    let mut st = tb_112_near_vl_111();
    st.preferences = Some(not_a_folder.join("preferencias.json"));
    let mut rt = window_over(st);
    click_key(&mut rt, "pestana-vista");
    click_key(&mut rt, HALO_BUTTON_KEY);
    assert!(!rt.state.halo, "the app goes on");
    let notice = rt.state.aviso.clone().unwrap_or_default();
    assert!(notice.contains("preferencia del halo"), "{notice}");
    assert!(
        notice.contains("no-es-carpeta"),
        "the cause names the file: {notice}"
    );
}
