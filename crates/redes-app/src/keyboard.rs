//! The window's keys (F18-05): the arrows turn the view around its target, as dragging with the
//! left button does. Keys typed into a focused text field stay the field's (Rune).

use rune::{Key, KeyEvent, Mods, Tx};

use super::State;

/// What the focus notice says about the keys: it must name only what `on_key` does.
pub(crate) const ARROWS_HINT: &str = "flechas para girar";

/// One press of Left or Right turns the view this much around the vertical axis.
pub(crate) const AZIMUTH_STEP_DEG: f32 = 15.0;
/// One press of Up or Down raises or lowers the view this much (the camera keeps 2°–88°).
pub(crate) const ELEVATION_STEP_DEG: f32 = 5.0;

/// The key that does what the Foco button does (F18-22): the review view of the selection.
pub(crate) const FOCUS_KEY: &str = "f";
/// The key that does what the ribbon's «Halo» does (VR-08): the selection's halo on or off.
pub(crate) const HALO_KEY: &str = "h";

/// The window's `on_key`: `Ctrl K` opens and closes the search (F18-21), `Ctrl S`, `Ctrl Z` and
/// `Ctrl Y` save, undo and redo as the ribbon's buttons do (C5, UX-10), an arrow without
/// modifiers turns the view, `F` frames the selection for review and `H` turns its halo on or
/// off; any other key is left to Rune (focus navigation, shortcuts).
pub(crate) fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if crate::search::is_search_chord(ev) {
        s.toggle_search(tx);
        return true;
    }
    if let Some(chord) = review_chord(ev) {
        match chord {
            ReviewChord::Save => s.save(),
            ReviewChord::Undo => s.deshacer(),
            ReviewChord::Redo => s.rehacer(),
        }
        return true;
    }
    if ev.mods != Mods::default() {
        return false;
    }
    if is_focus_key(&ev.key) {
        s.enfocar();
        return true;
    }
    if is_halo_key(&ev.key) {
        crate::selection_glow::toggle_halo(s);
        return true;
    }
    let Some((d_azimuth, d_elevation)) = arrow_turn(&ev.key) else {
        return false;
    };
    s.cam.orbit(d_azimuth, d_elevation);
    s.rebuild();
    true
}

/// The ribbon's buttons that have a key: Guardar, Deshacer and Rehacer.
enum ReviewChord {
    Save,
    Undo,
    Redo,
}

/// `Ctrl` (or `Cmd`) with S, Z or Y and no other modifier.
fn review_chord(ev: &KeyEvent) -> Option<ReviewChord> {
    let control = (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && !ev.mods.shift;
    if !control {
        return None;
    }
    let letter = match &ev.key {
        Key::Command(c) => c.to_ascii_lowercase(),
        Key::Text(t) if t.chars().count() == 1 => t.chars().next()?.to_ascii_lowercase(),
        _ => return None,
    };
    match letter {
        's' => Some(ReviewChord::Save),
        'z' => Some(ReviewChord::Undo),
        'y' => Some(ReviewChord::Redo),
        _ => None,
    }
}

fn is_focus_key(key: &Key) -> bool {
    matches!(key, Key::Text(t) if t.eq_ignore_ascii_case(FOCUS_KEY))
}

fn is_halo_key(key: &Key) -> bool {
    matches!(key, Key::Text(t) if t.eq_ignore_ascii_case(HALO_KEY))
}

/// How much an arrow turns the view: Left and Right in azimuth, Up and Down in elevation.
fn arrow_turn(key: &Key) -> Option<(f32, f32)> {
    match key {
        Key::Left => Some((-AZIMUTH_STEP_DEG, 0.0)),
        Key::Right => Some((AZIMUTH_STEP_DEG, 0.0)),
        Key::Up => Some((0.0, ELEVATION_STEP_DEG)),
        Key::Down => Some((0.0, -ELEVATION_STEP_DEG)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn press(rt: &mut Runtime<State>, key: Key, mods: Mods) {
        rt.key(KeyEvent { key, mods });
        rt.frame(1.0 / 60.0);
    }

    fn window(st: State) -> Runtime<State> {
        let spec = crate::app_spec();
        let mut rt = Runtime::new(
            st,
            spec.view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.on_key = spec.on_key;
        rt.frame(0.0);
        rt
    }

    /// The focus notice names the arrows, and in the app's window each arrow turns the view by
    /// its step: the notice says what the app does (F18-05).
    #[test]
    fn the_focus_notice_names_the_arrows_and_the_arrows_turn_the_view() {
        let mut st = State::new();
        st.sel = st
            .project
            .nodes
            .iter()
            .find(|n| !n.deleted)
            .map(|n| n.code.clone());
        st.enfocar();
        let notice = st.aviso.clone().unwrap_or_default();
        assert!(notice.contains(ARROWS_HINT), "{notice}");

        let mut rt = window(st);
        let (azimuth, elevation) = (rt.state.cam.azimuth, rt.state.cam.elevation);
        press(&mut rt, Key::Right, Mods::default());
        assert_eq!(rt.state.cam.azimuth, (azimuth + AZIMUTH_STEP_DEG) % 360.0);
        press(&mut rt, Key::Left, Mods::default());
        press(&mut rt, Key::Left, Mods::default());
        assert_eq!(rt.state.cam.azimuth, (azimuth - AZIMUTH_STEP_DEG) % 360.0);
        press(&mut rt, Key::Up, Mods::default());
        assert_eq!(rt.state.cam.elevation, elevation + ELEVATION_STEP_DEG);
        press(&mut rt, Key::Down, Mods::default());
        press(&mut rt, Key::Down, Mods::default());
        assert_eq!(rt.state.cam.elevation, elevation - ELEVATION_STEP_DEG);
    }

    /// An arrow with a modifier and any other key leave the camera alone, so Rune's own chords
    /// keep working.
    #[test]
    fn other_keys_and_chords_do_not_turn_the_view() {
        let mut rt = window(State::new());
        let before = (rt.state.cam.azimuth, rt.state.cam.elevation);
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        press(&mut rt, Key::Left, shift);
        press(&mut rt, Key::Text("a".into()), Mods::default());
        press(&mut rt, Key::Enter, Mods::default());
        assert_eq!((rt.state.cam.azimuth, rt.state.cam.elevation), before);
    }

    fn ctrl() -> Mods {
        Mods {
            ctrl: true,
            cmd: true,
            ..Mods::default()
        }
    }

    fn observe(st: &mut State, code: &str) {
        st.apply(redes_core::api::Comando::Observar {
            codigo: code.to_string(),
            texto: "Tapa".into(),
            ubicacion: None,
        })
        .unwrap();
    }

    fn remarks(st: &State, code: &str) -> usize {
        st.project.node_by_code(code).unwrap().observaciones.len()
    }

    /// CA-10 (UX-10): `Ctrl S` does what Guardar does: «Guardando…», then a clean window with the
    /// `.redes` written; without a file, the button's notice.
    #[test]
    fn ca10_ctrl_s_saves_as_the_button_does() {
        let dir = crate::scratch::scratch_dir("app_ctrl_s");
        let path = dir.join("p.redes");
        let p = redes_core::api::demos::project().unwrap();
        redes_core::api::guardar(&p, &path).unwrap();
        let opened = redes_core::api::abrir(&path).unwrap();
        let mut st = State::open(opened, Some(path.clone()), None);
        let code = st.project.nodes[0].code.clone();
        observe(&mut st, &code);
        let mut rt = window(st);
        press(&mut rt, Key::Command('s'), ctrl());
        assert!(
            rt.state
                .aviso
                .as_deref()
                .unwrap_or("")
                .starts_with("Guardando"),
            "{:?}",
            rt.state.aviso
        );
        rt.state.finish_saving();
        assert!(!rt.state.dirty, "{:?}", rt.state.aviso);
        assert!(
            rt.state
                .aviso
                .as_deref()
                .unwrap_or("")
                .starts_with("Guardado")
        );
        let saved = redes_core::api::abrir(&path).unwrap();
        assert_eq!(saved.node_by_code(&code).unwrap().observaciones.len(), 1);

        let mut rt = window(State::new());
        press(&mut rt, Key::Text("S".into()), ctrl());
        assert!(
            rt.state
                .aviso
                .as_deref()
                .unwrap_or("")
                .contains("no tiene archivo"),
            "{:?}",
            rt.state.aviso
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// CA-11 (UX-10): `Ctrl Z` undoes a remark and `Ctrl Y` redoes it, with the ribbon's notices,
    /// and with nothing to undo it says so.
    #[test]
    fn ca11_ctrl_z_and_ctrl_y_undo_and_redo_as_the_ribbon_does() {
        let mut st = State::new();
        let code = st.project.nodes[0].code.clone();
        observe(&mut st, &code);
        let mut rt = window(st);
        press(&mut rt, Key::Command('z'), ctrl());
        assert_eq!(remarks(&rt.state, &code), 0);
        assert_eq!(rt.state.aviso.as_deref(), Some("Deshecho"));
        press(&mut rt, Key::Command('y'), ctrl());
        assert_eq!(remarks(&rt.state, &code), 1);
        assert_eq!(rt.state.aviso.as_deref(), Some("Rehecho"));
        press(&mut rt, Key::Command('y'), ctrl());
        assert_eq!(rt.state.aviso.as_deref(), Some("Nada que rehacer"));
        press(&mut rt, Key::Command('z'), ctrl());
        press(&mut rt, Key::Command('z'), ctrl());
        assert_eq!(rt.state.aviso.as_deref(), Some("Nada que deshacer"));
        assert_eq!(remarks(&rt.state, &code), 0);
        let alt = Mods {
            alt: true,
            ..ctrl()
        };
        observe(&mut rt.state, &code);
        press(&mut rt, Key::Command('z'), alt);
        press(&mut rt, Key::Text("z".into()), Mods::default());
        assert_eq!(remarks(&rt.state, &code), 1, "only Ctrl Z undoes");
    }

    /// CA-12 (UX-10): with the remark's text field focused, `Ctrl Z` stays the field's and the
    /// project does not change.
    #[test]
    fn ca12_ctrl_z_in_the_remark_field_leaves_the_project() {
        let mut st = State::new();
        st.sel = Some("PZ-001".to_string());
        observe(&mut st, "PZ-001");
        st.rebuild();
        let mut rt = window(st);
        crate::ribbon::testing::open_tab_holding(&mut rt, "obs-texto");
        rt.update(|_, tx| {
            tx.instant();
            tx.scroll_into_view("obs-texto".to_string());
        });
        rt.frame(1.0);
        rt.frame(1.0 / 60.0);
        let (x, y) = rt.find("obs-texto").expect("the remark field is on screen");
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        press(&mut rt, Key::Text("abc".into()), Mods::default());
        assert_eq!(rt.state.obs_texto.text, "abc", "the field has the focus");
        let revision = rt.state.project.revision;
        press(&mut rt, Key::Command('z'), ctrl());
        assert_eq!(rt.state.project.revision, revision);
        assert_eq!(remarks(&rt.state, "PZ-001"), 1);
    }

    /// `F` does what the Foco button does: the review view of the selected link, focused; with a
    /// modifier it is left to Rune (F18-22).
    #[test]
    fn the_focus_key_frames_the_selection_for_review() {
        let mut st = State::open(redes_core::api::demos::cadena().unwrap(), None, None);
        st.sel = Some("CL-302".into());
        let mut rt = window(st);
        let ctrl = Mods {
            ctrl: true,
            cmd: true,
            ..Mods::default()
        };
        let before = rt.state.cam.distance;
        press(&mut rt, Key::Text("f".into()), ctrl);
        assert_eq!(rt.state.cam.distance, before);
        assert!(rt.state.opts.foco.is_none());
        press(&mut rt, Key::Text("F".into()), Mods::default());
        let link = rt.state.project.link_by_code("CL-302").map(|l| l.id);
        assert_eq!(rt.state.opts.foco, link);
        assert_ne!(rt.state.cam.distance, before);
        assert!(rt.state.cam.distance.is_finite());
    }
}
