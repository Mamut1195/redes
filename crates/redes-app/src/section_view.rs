//! The oriented section and the vertical exaggeration of the view (F18-04, D66): view state only.
//! Neither changes the project nor what the inspector and the profile show: the exaggeration
//! scales the drawing around the target's elevation and every elevation shown is the declared one.

use redes_core::api::escena::{SectionPlane, drawn_axis_local};

use super::{Project, State};

/// The steps of the «Vertical» button.
pub(crate) const EXAGGERATIONS: [f64; 4] = [1.0, 2.0, 5.0, 10.0];
/// One press of «Girar corte» turns the section this much in plan.
pub(crate) const TURN_STEP_DEG: f64 = 15.0;
/// Shift + wheel moves the section this much per wheel point (m).
const SHIFT_PER_WHEEL_M: f64 = 0.02;
/// Alt + wheel turns the section this much per wheel point (degrees).
const TURN_PER_WHEEL_DEG: f64 = 0.05;
/// The largest exaggeration `--exageracion` takes: beyond it the view says nothing more.
const MAX_EXAGGERATION: f64 = 50.0;

/// The exaggeration after `k` on the button: the first step above it, back to ×1 after the last.
pub(crate) fn next_exaggeration(k: f64) -> f64 {
    EXAGGERATIONS
        .into_iter()
        .find(|&step| step > k + 1e-9)
        .unwrap_or(EXAGGERATIONS[0])
}

/// «×2», «×2,6»: the factor with a decimal comma, only the decimals it has.
pub(crate) fn exaggeration_text(k: f64) -> String {
    let rounded = (k * 10.0).round() / 10.0;
    if rounded.fract().abs() < 1e-9 {
        format!("×{rounded:.0}")
    } else {
        format!("×{rounded:.1}").replace('.', ",")
    }
}

/// The section for what is selected: along a link's drawn axis, across east through a node, or
/// across east through the camera's target with nothing selected.
pub(crate) fn section_for(p: &Project, selected: Option<&str>, target: [f64; 3]) -> SectionPlane {
    let through_target = SectionPlane::across_east([target[0], target[1]]);
    let Some(code) = selected else {
        return through_target;
    };
    if let Some(link) = p.link_by_code(code) {
        return along_link(p, link).unwrap_or(through_target);
    }
    match p.node_by_code(code) {
        Some(n) => SectionPlane::across_east([n.pos.x - p.origin.x, n.pos.y - p.origin.y]),
        None => through_target,
    }
}

/// The section along a link: through the first and last points of its drawn axis (local, the
/// origin taken off in `f64`).
fn along_link(p: &Project, link: &redes_core::api::Link) -> Option<SectionPlane> {
    let axis = drawn_axis_local(p, link, &Default::default());
    let (a, b) = (axis.first()?, axis.last()?);
    SectionPlane::along([a[0], a[1]], [b[0], b[1]])
}

impl State {
    /// Turns the section on for the selection, facing the camera, or off.
    pub(crate) fn toggle_section(&mut self) {
        if self.opts.section.is_some() {
            self.opts.section = None;
            self.aviso = Some("Corte desactivado".into());
        } else {
            let eye = self.cam.eye();
            let section = section_for(&self.project, self.sel.as_deref(), self.cam.target);
            self.opts.section = Some(section.facing([eye[0], eye[1]]));
            self.aviso = Some(
                "Corte activo: Shift + rueda lo desplaza, Alt + rueda o «Girar corte» lo gira"
                    .into(),
            );
        }
        self.rebuild();
    }

    /// Turns the active section `deg` in plan about its point. The button stays in the bar without
    /// a section, so the buttons never shift under the pointer; then it only says so.
    pub(crate) fn turn_section(&mut self, deg: f64) {
        let Some(section) = self.opts.section else {
            self.aviso = Some("Sin corte: actívalo con «Corte»".into());
            return;
        };
        let turned = section.turned(deg);
        self.opts.section = Some(turned);
        self.aviso = Some(format!("Corte a {}", trace_text(&turned)));
        self.rebuild();
    }

    /// Shift or Alt + wheel with a section on: moves or turns it. `false` when there is none.
    pub(crate) fn wheel_section(&mut self, dy: f32, turn: bool) -> bool {
        let Some(section) = self.opts.section else {
            return false;
        };
        let dy = f64::from(dy);
        self.opts.section = Some(if turn {
            section.turned(dy * TURN_PER_WHEEL_DEG)
        } else {
            section.shifted(dy * SHIFT_PER_WHEEL_M)
        });
        true
    }

    /// The next step of the vertical exaggeration: the drawing only.
    pub(crate) fn cycle_exaggeration(&mut self) {
        self.cam.z_scale = next_exaggeration(self.cam.z_scale);
        self.aviso = Some(format!(
            "Exageración vertical {}: solo el dibujo, las cotas son las declaradas",
            exaggeration_text(self.cam.z_scale)
        ));
        self.rebuild();
    }

    /// The section along `code`, and the camera on the cut side close to the link's last end
    /// (F18-04b): the manhole cut and the tube coming to it; `false` when `code` is not a link
    /// with length in plan.
    pub(crate) fn section_along_link(&mut self, code: &str) -> bool {
        let Some(link) = self.project.link_by_code(code).cloned() else {
            return false;
        };
        let axis = drawn_axis_local(&self.project, &link, &Default::default());
        let (Some(a), Some(b)) = (axis.first().copied(), axis.last().copied()) else {
            return false;
        };
        let Some(section) = SectionPlane::along([a[0], a[1]], [b[0], b[1]]) else {
            return false;
        };
        self.sel = Some(code.to_string());
        self.opts.section = Some(section);
        self.cam.viewport = self.viewport;
        let clear = crate::view_room::clear_area(self.viewport);
        let framed = self
            .section_end_shot(&link, section.facing_azimuth_deg())
            .is_some_and(|shot| crate::review_view::frame(&mut self.cam, &shot, clear));
        if !framed {
            let length = (b[0] - a[0]).hypot(b[1] - a[1]);
            self.cam.target = [0, 1, 2].map(|k| (a[k] + b[k]) * 0.5);
            self.cam.azimuth = section.facing_azimuth_deg() as f32;
            self.cam.elevation = 10.0;
            self.cam.distance = (length * 1.25).max(12.0);
        }
        self.fitted = true;
        self.rebuild();
        true
    }
}

/// «90°»: the trace of a section in plan, degrees from local east, counterclockwise.
pub(crate) fn trace_text(section: &SectionPlane) -> String {
    format!("{:.0}°", section.trace_deg)
}

/// The capture options of the section and the exaggeration, after the scene and `--seleccion`:
/// `--corte-tramo <código>`, `--corte-angulo <grados>` and `--exageracion <k>`. A wrong value
/// stops the app with the reason: a capture without what it was asked for would say nothing.
pub(crate) fn apply_args_or_exit(s: &mut State) {
    if let Err(reason) = apply_args(s, rune::extra_args()) {
        eprintln!("redes-app: {reason}");
        std::process::exit(2);
    }
}

pub(crate) fn apply_args(s: &mut State, args: &[String]) -> Result<(), String> {
    if let Some(code) = value_of(args, "--corte-tramo", "el código de un tramo")?
        && !s.section_along_link(code)
    {
        return Err(format!(
            "--corte-tramo {code}: el proyecto no tiene ningún tramo con ese código y largo en planta"
        ));
    }
    if let Some(angle) = number_of(args, "--corte-angulo", "un ángulo en grados")? {
        let section = s
            .opts
            .section
            .unwrap_or_else(|| SectionPlane::across_east([s.cam.target[0], s.cam.target[1]]));
        s.opts.section = Some(SectionPlane::new(section.point, angle));
    }
    if let Some(k) = number_of(args, "--exageracion", "un factor mayor que 0")? {
        if !(k > 0.0 && k <= MAX_EXAGGERATION) {
            return Err(format!(
                "--exageracion {k}: se espera un factor mayor que 0 y hasta {MAX_EXAGGERATION}"
            ));
        }
        s.cam.z_scale = k;
    }
    s.rebuild();
    Ok(())
}

/// The value after `option`, if the option is there.
fn value_of<'a>(args: &'a [String], option: &str, what: &str) -> Result<Option<&'a str>, String> {
    let Some(at) = args.iter().position(|a| a == option) else {
        return Ok(None);
    };
    match args.get(at + 1).filter(|v| !v.starts_with("--")) {
        Some(v) => Ok(Some(v.as_str())),
        None => Err(format!("{option} necesita {what}")),
    }
}

fn number_of(args: &[String], option: &str, what: &str) -> Result<Option<f64>, String> {
    let Some(v) = value_of(args, option, what)? else {
        return Ok(None);
    };
    match v.replace(',', ".").parse::<f64>() {
        Ok(x) if x.is_finite() => Ok(Some(x)),
        _ => Err(format!("{option} {v}: se espera {what}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::view;
    use redes_core::api;
    use rune::{Env, Runtime};

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn chain() -> State {
        State::open(api::demos::cadena().unwrap(), None, None)
    }

    fn first_link(st: &State) -> String {
        st.project
            .links
            .iter()
            .find(|l| !l.deleted)
            .map(|l| l.code.clone())
            .unwrap()
    }

    fn texts(st: State) -> Vec<String> {
        let mut rt = Runtime::new(
            st,
            view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt.elements().into_iter().filter_map(|e| e.text).collect()
    }

    #[test]
    fn the_button_steps_through_the_exaggerations_and_back_to_one() {
        assert_eq!(next_exaggeration(1.0), 2.0);
        assert_eq!(next_exaggeration(2.0), 5.0);
        assert_eq!(
            next_exaggeration(2.6),
            5.0,
            "the urban default goes on to ×5"
        );
        assert_eq!(next_exaggeration(5.0), 10.0);
        assert_eq!(next_exaggeration(10.0), 1.0);
        assert_eq!(exaggeration_text(2.0), "×2");
        assert_eq!(exaggeration_text(2.6), "×2,6");
        assert_eq!(exaggeration_text(10.0), "×10");
    }

    /// With a link selected the section runs along its drawn axis; with a node, across east
    /// through it; with nothing, through the target.
    #[test]
    fn the_section_follows_the_selection() {
        let st = chain();
        let p = &st.project;
        let code = first_link(&st);
        let link = p.link_by_code(&code).unwrap();
        let axis = drawn_axis_local(p, link, &Default::default());
        let s = section_for(p, Some(&code), st.cam.target);
        for q in [axis[0], axis[axis.len() - 1]] {
            assert!(
                s.signed_distance(q).abs() < 1e-6,
                "the axis lies on the plane"
            );
        }
        let node = &p.nodes[0];
        let across = section_for(p, Some(&node.code), st.cam.target);
        assert_eq!(across.trace_deg, 90.0);
        assert_eq!(
            across.point,
            [node.pos.x - p.origin.x, node.pos.y - p.origin.y]
        );
        let none = section_for(p, None, [3.0, 4.0, 5.0]);
        assert_eq!(none, SectionPlane::across_east([3.0, 4.0]));
    }

    /// Turned on, the section removes the camera's side, so the cut face is what is seen; the
    /// button turns it by its step and Shift/Alt + wheel move and turn it.
    #[test]
    fn the_section_faces_the_camera_and_turns_and_moves() {
        let mut st = chain();
        st.sel = Some(first_link(&st));
        let across = section_for(&st.project, st.sel.as_deref(), st.cam.target);
        for azimuth in [
            across.facing_azimuth_deg(),
            across.facing_azimuth_deg() + 180.0,
        ] {
            st.cam.azimuth = azimuth as f32;
            st.toggle_section();
            let s = st.opts.section.unwrap();
            assert!(
                s.signed_distance(st.cam.eye()) > 0.0,
                "the camera is on the removed side from azimuth {azimuth}"
            );
            st.toggle_section();
        }
        st.toggle_section();
        let s = st.opts.section.unwrap();
        st.turn_section(TURN_STEP_DEG);
        let turned = st.opts.section.unwrap();
        assert!((turned.trace_deg - s.turned(TURN_STEP_DEG).trace_deg).abs() < 1e-9);
        assert!(st.wheel_section(100.0, false));
        let moved = st.opts.section.unwrap();
        assert!((turned.signed_distance([moved.point[0], moved.point[1], 0.0]) - 2.0).abs() < 1e-9);
        assert!(st.wheel_section(100.0, true));
        assert!((st.opts.section.unwrap().trace_deg - moved.turned(5.0).trace_deg).abs() < 1e-9);
        st.toggle_section();
        assert!(st.opts.section.is_none());
        assert!(
            !st.wheel_section(100.0, false),
            "without a section the wheel zooms"
        );
        st.turn_section(TURN_STEP_DEG);
        assert!(
            st.opts.section.is_none(),
            "turning without a section cuts nothing"
        );
        assert!(st.aviso.as_deref().unwrap().contains("Sin corte"));
    }

    /// The elevations shown (inspector and profile of the selected link) are the declared ones:
    /// the window shows the same texts with ×1 and with ×5, besides the scene counts.
    #[test]
    fn the_exaggeration_does_not_change_the_values_shown() {
        let shown = |k: f64| {
            let mut st = chain();
            st.sel = Some(first_link(&st));
            st.cam.z_scale = k;
            st.rebuild();
            texts(st)
                .into_iter()
                .filter(|t| !t.contains(" malla · ") && !t.starts_with("Vertical"))
                .collect::<Vec<_>>()
        };
        let (one, five) = (shown(1.0), shown(5.0));
        assert!(
            one.iter().any(|t| t.contains("cota") || t.contains(" m")),
            "the window shows elevations: {one:?}"
        );
        assert_eq!(one, five);
    }

    #[test]
    fn the_vertical_button_shows_the_factor_and_steps_it() {
        let mut st = chain();
        st.cam.z_scale = 2.0;
        st.ribbon = crate::ribbon::Ribbon::showing(crate::ribbon::Tab::View);
        assert!(texts(st).iter().any(|t| t == "Vertical ×2"));
        let mut st = chain();
        st.cam.z_scale = 2.0;
        st.cycle_exaggeration();
        assert_eq!(st.cam.z_scale, 5.0);
        assert!(
            st.aviso
                .as_deref()
                .unwrap()
                .contains("las cotas son las declaradas")
        );
    }

    /// `--corte-tramo` cuts along the link, selects it and looks straight at the cut face;
    /// `--corte-angulo` sets the trace and `--exageracion` the factor.
    #[test]
    fn the_capture_options_set_the_section_and_the_exaggeration() {
        let mut st = chain();
        let code = first_link(&st);
        apply_args(
            &mut st,
            &args(&["--corte-tramo", &code, "--exageracion", "5"]),
        )
        .unwrap();
        assert_eq!(st.sel.as_deref(), Some(code.as_str()));
        assert_eq!(st.cam.z_scale, 5.0);
        let s = st.opts.section.unwrap();
        assert!(
            s.signed_distance(st.cam.eye()) > 0.0,
            "seen from the cut side"
        );
        let az = f64::from(st.cam.azimuth).to_radians();
        let n = s.normal();
        let square = az.cos() * n[0] + az.sin() * n[1];
        assert!(
            square >= 40f64.to_radians().cos() - 1e-4,
            "at most 40° off square to the cut"
        );

        apply_args(&mut st, &args(&["--corte-angulo", "30"])).unwrap();
        let turned = st.opts.section.unwrap();
        assert_eq!(turned.trace_deg, 30.0);
        assert_eq!(turned.point, s.point, "the angle keeps the point");
    }

    /// F18-04b: `--corte-tramo CL-302` frames the end manhole PZ-302, cut, with the tube coming
    /// to it: close, the manhole a good part of the canvas and the pipe a tube, not a line. It
    /// framed the whole 110 m run and the 200 mm tube was a line.
    #[test]
    fn the_section_along_a_link_frames_its_end_up_close() {
        let mut st = chain();
        apply_args(&mut st, &args(&["--corte-tramo", "CL-302"])).unwrap();
        let s = st.opts.section.unwrap();
        assert!(s.signed_distance(st.cam.eye()) > 0.0, "the cut side");
        assert!(st.cam.distance < 40.0, "{} m", st.cam.distance);
        let link = st.project.link_by_code("CL-302").unwrap().clone();
        let end = st
            .project
            .nodes
            .iter()
            .find(|n| n.id == link.to)
            .map(|n| n.code.clone())
            .unwrap();
        assert_eq!(end, "PZ-302");
        let manhole = st.object_points(&end);
        let (lo, hi) = crate::review_view::tests::on_canvas(&st, &manhole).unwrap();
        assert!(
            (hi[1] - lo[1]).max(hi[0] - lo[0]) > 0.1 * st.cam.viewport[1],
            "{lo:?} {hi:?}"
        );
        let projector = st.cam.proyector();
        let bore = link.diametro_exterior_m();
        let widest = drawn_axis_local(&st.project, &link, &Default::default())
            .iter()
            .filter_map(|q| {
                let a = projector.project(*q)?;
                let b = projector.project([q[0], q[1], q[2] + bore])?;
                Some((a[0] - b[0]).hypot(a[1] - b[1]))
            })
            .fold(0.0f32, f32::max);
        assert!(widest >= 3.0, "{widest} px");
    }

    #[test]
    fn wrong_capture_options_are_clear_errors() {
        let mut st = chain();
        let err = apply_args(&mut st, &args(&["--corte-tramo", "NO-EXISTE"])).unwrap_err();
        assert!(err.contains("--corte-tramo NO-EXISTE"), "{err}");
        let err = apply_args(&mut st, &args(&["--corte-tramo"])).unwrap_err();
        assert!(err.contains("necesita"), "{err}");
        for bad in ["0", "-2", "x", "80"] {
            let err = apply_args(&mut st, &args(&["--exageracion", bad])).unwrap_err();
            assert!(err.contains("--exageracion"), "{err}");
        }
        let err = apply_args(&mut st, &args(&["--corte-angulo", "norte"])).unwrap_err();
        assert!(err.contains("--corte-angulo norte"), "{err}");
        assert!(st.opts.section.is_none(), "nothing was cut");
    }
}
