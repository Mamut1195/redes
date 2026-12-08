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

/// The window's `on_key`: `Ctrl K` opens and closes the search (F18-21), an arrow without
/// modifiers turns the view and `F` frames the selection for review; any other key is left to
/// Rune (focus navigation, shortcuts).
pub(crate) fn on_key(s: &mut State, ev: &KeyEvent, tx: &mut Tx) -> bool {
    if crate::search::is_search_chord(ev) {
        s.toggle_search(tx);
        return true;
    }
    if ev.mods != Mods::default() {
        return false;
    }
    if is_focus_key(&ev.key) {
        s.enfocar();
        return true;
    }
    let Some((d_azimuth, d_elevation)) = arrow_turn(&ev.key) else {
        return false;
    };
    s.cam.orbit(d_azimuth, d_elevation);
    s.rebuild();
    true
}

fn is_focus_key(key: &Key) -> bool {
    matches!(key, Key::Text(t) if t.eq_ignore_ascii_case(FOCUS_KEY))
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
