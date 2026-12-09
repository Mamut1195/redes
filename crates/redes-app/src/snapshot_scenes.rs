//! The scenes `--snap` and `--tree` can open (`--scene <name>`): each one sets the camera, the
//! selection and the inspection modes of a capture.

use super::*;

/// Puts the camera and the state where a `--snap` scene wants them.
pub(crate) type SceneSetup = fn(&mut State);

pub(crate) const SCENES: &[(&str, SceneSetup)] = &[
    ("iso", camara_iso),
    ("ptap", camara_ptap),
    ("ptar", camara_ptar),
    ("planta", plan_view),
    ("detalle", camara_detalle),
    ("terreno-cerca", camera_close_to_terrain),
    ("pueblo", camara_pueblo),
    ("ciudad", city_view),
    ("calle", street_view),
    ("catalogo", catalogue_view),
    ("vitrina", showcase_view),
    ("pozos", camara_pozos),
    ("captacion", camara_captacion),
    ("obra", works_close_up),
    ("pieza", valve_close_up),
    ("foco", focus_on_scene_object),
    ("pozo-modelo", baked_manhole),
    ("codo-modelo", |s| {
        show_baked(s, Family::Fitting, "codo", 1.4)
    }),
    ("tee-modelo", |s| show_baked(s, Family::Fitting, "tee", 1.4)),
    ("reduccion-modelo", |s| {
        show_baked(s, Family::Fitting, "reduccion", 1.4)
    }),
    ("valvula-modelo", |s| show_baked(s, Family::Valve, "", 1.8)),
    ("hidrante-modelo", |s| {
        show_baked(s, Family::Hydrant, "", 6.0)
    }),
    ("corte", cut_view),
    ("explosion", exploded_view),
    ("perfil", profile_view),
    ("perfil-colector", collector_profile),
    ("unidad", unit_close_up),
    ("unidad-corte", unit_cut),
    ("tubo", escena_tubo),
    ("fuente", source_scene),
    ("tubo-corte", escena_tubo_corte),
    ("guardando", saving_in_progress),
    ("validar", |s| {
        validacion::escena(s, &validacion::Shot::from_args(rune::extra_args()))
    }),
];

/// `--seleccion <código>` selects that node or link over whatever the scene chose, so a capture
/// shows its inspector (F18-05), and puts the camera on its review view, as Foco would: a capture
/// shows what the user sees when reviewing it (F18-22, D69). A code the project lacks stops the
/// app with the reason: a capture without the object would look right and say nothing.
pub(crate) fn select_requested_or_exit(s: &mut State) {
    if let Err(reason) = select_requested(s, rune::extra_args()) {
        eprintln!("redes-app: {reason}");
        std::process::exit(2);
    }
}

pub(crate) fn select_requested(s: &mut State, args: &[String]) -> Result<(), String> {
    if let Some(code) = requested_selection(&s.project, args)? {
        // A scene that already went to this object (`validar` to its finding) chose the camera:
        // the review view moved the finding's ring off the middle of the clear part (F18-16c).
        if s.sel.as_deref() != Some(code.as_str()) {
            s.frame_for_review(&code);
        }
        apply_requested_camera(s, args);
        s.sel = Some(code);
        s.rebuild();
        s.reveal_selection_in_tree();
    }
    Ok(())
}

/// `--distancia`, `--azimut` and `--elevacion` win over the camera a scene or the review view
/// chose (RD-I7e): a capture that asks for 9.5 m is drawn at 9.5 m, not at the view's own.
pub(crate) fn apply_requested_camera(s: &mut State, args: &[String]) {
    let asked = validacion::Shot::from_args(args);
    if let Some(distance) = asked.distance_m {
        s.cam.distance = distance;
    }
    if let Some(azimuth) = asked.azimuth_deg {
        s.cam.azimuth = azimuth;
    }
    if let Some(elevation) = asked.elevation_deg {
        s.cam.elevation = elevation;
    }
}

/// The code `--seleccion` names, if any, once it is known to be a node or a link of `p`.
pub(crate) fn requested_selection(p: &Project, args: &[String]) -> Result<Option<String>, String> {
    let Some(at) = args.iter().position(|a| a == "--seleccion") else {
        return Ok(None);
    };
    let Some(code) = args.get(at + 1).filter(|c| !c.starts_with("--")) else {
        return Err("--seleccion necesita el código de un nodo o de un tramo".into());
    };
    if p.node_by_code(code).is_some() || p.link_by_code(code).is_some() {
        Ok(Some(code.clone()))
    } else {
        Err(format!(
            "--seleccion {code}: el proyecto no tiene ningún nodo ni tramo con ese código"
        ))
    }
}

fn plan_view(s: &mut State) {
    s.cam.azimuth = -90.0;
    s.cam.elevation = 88.0;
    // En planta se encuadra el proyecto completo: es la vista de revisión general.
    s.fitted = false;
    s.fit();
    s.fitted = true;
}

fn city_view(s: &mut State) {
    s.cam.azimuth = -62.0;
    s.cam.elevation = 26.0;
    s.cam.z_scale = 2.6;
    s.fitted = true;
    s.fit();
    s.cam.azimuth = -62.0;
    s.cam.elevation = 26.0;
    s.rebuild();
}

/// Street-level camera over the most central manhole of the trunk sewer.
fn street_view(s: &mut State) {
    let centro = s.project.bbox().center();
    let elegido = s
        .project
        .nodes
        .iter()
        .filter(|n| !n.deleted && Family::Manhole.is(&n.family))
        .min_by(|a, b| a.pos.dist(centro).total_cmp(&b.pos.dist(centro)))
        .map(|n| (n.code.clone(), n.pos, n.z_rim));
    if let Some((code, pos, z)) = elegido {
        s.cam.target = [pos.x - s.project.origin.x, pos.y - s.project.origin.y, z];
        s.cam.distance = 165.0;
        s.cam.azimuth = -90.0;
        s.cam.elevation = 27.0;
        s.sel = Some(code);
    }
    s.fitted = true;
    s.rebuild();
}

/// The catalogue's rows of pieces, close: the row of manholes, six kinds together.
fn catalogue_view(s: &mut State) {
    s.cam.target = [32.0, 36.0, 2502.4];
    s.cam.distance = 30.0;
    s.cam.azimuth = 118.0;
    s.cam.elevation = 22.0;
    s.fitted = true;
    s.rebuild();
}

/// The four rows of the catalogue, from above.
fn showcase_view(s: &mut State) {
    s.cam.target = [32.0, 24.0, 2501.6];
    s.cam.distance = 52.0;
    s.cam.azimuth = -58.0;
    s.cam.elevation = 34.0;
    s.fitted = true;
    s.rebuild();
}

/// A valve up close: body, flanges and handwheel.
fn valve_close_up(s: &mut State) {
    let objetivo = s
        .project
        .nodes
        .iter()
        .filter(|n| !n.deleted && Family::Valve.is(&n.family))
        .map(|n| (n.code.clone(), n.pos, n.z_rim))
        .next();
    if let Some((code, pos, z)) = objetivo {
        s.cam.target = [pos.x - s.project.origin.x, pos.y - s.project.origin.y, z];
        s.cam.distance = 4.5;
        s.cam.azimuth = -48.0;
        s.cam.elevation = 18.0;
        s.sel = Some(code);
    }
    s.fitted = true;
    s.rebuild();
}

fn focus_on_scene_object(s: &mut State) {
    s.sel = scene_object(&s.project);
    s.enfocar();
}

/// The sample manhole up close, without terrain or selection tint: the piece as it was baked,
/// with its materials, also under the ground in `--gpu3d`.
fn baked_manhole(s: &mut State) {
    focus_on_scene_object(s);
    s.layers.terreno = false;
    s.sel = None;
    s.cam.elevation = 24.0;
    s.rebuild();
}

fn cut_view(s: &mut State) {
    focus_on_scene_object(s);
    s.toggle_section();
    // One step of the section so the inside shows.
    if let Some(section) = s.opts.section {
        s.opts.section = Some(section.shifted(0.15));
    }
    s.cam.azimuth = -20.0;
    s.cam.elevation = 12.0;
    apply_requested_camera(s, rune::extra_args());
    s.rebuild();
}

fn exploded_view(s: &mut State) {
    focus_on_scene_object(s);
    s.alternar_explosion();
    s.opts.explosion = 1.1;
    s.rebuild();
}

fn profile_view(s: &mut State) {
    s.cam.azimuth = -90.0;
    s.cam.elevation = 4.0;
    s.fitted = true;
    s.rebuild();
}

#[cfg(test)]
mod tests {
    use super::*;
    use rune::{Env, Runtime};

    fn args(v: &[&str]) -> Vec<String> {
        v.iter().map(|s| s.to_string()).collect()
    }

    fn chain() -> State {
        State::open(api::demos::cadena().unwrap(), None, None)
    }

    fn scene(name: &str) -> SceneSetup {
        SCENES.iter().find(|(n, _)| *n == name).unwrap().1
    }

    fn inspector_title(st: State) -> Option<String> {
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
        rt.elements()
            .into_iter()
            .find(|e| e.key.as_deref() == Some("inspector-codigo"))
            .and_then(|e| e.text)
    }

    /// `--seleccion` selects a link over a scene that clears the selection (`unidad`), and the
    /// element tree a `--tree` capture writes carries its inspector (F18-05).
    #[test]
    fn a_scene_with_a_selection_shows_the_object_in_the_inspector() {
        let mut st = chain();
        let pipe = st
            .project
            .links
            .iter()
            .find(|l| !l.deleted)
            .map(|l| l.code.clone())
            .unwrap();
        scene("unidad")(&mut st);
        assert_eq!(
            st.sel, None,
            "the scene shows the unit without selection tint"
        );
        select_requested(&mut st, &args(&["--snap", "x.png", "--seleccion", &pipe])).unwrap();
        assert_eq!(st.sel.as_deref(), Some(pipe.as_str()));
        assert_eq!(inspector_title(st), Some(pipe));
    }

    #[test]
    fn a_node_code_selects_too_and_without_the_option_the_scene_keeps_its_choice() {
        let mut st = chain();
        let node = st.project.nodes[0].code.clone();
        select_requested(&mut st, &args(&["--seleccion", &node])).unwrap();
        assert_eq!(st.sel.as_deref(), Some(node.as_str()));
        let mut iso = chain();
        scene("iso")(&mut iso);
        let chosen = iso.sel.clone();
        select_requested(&mut iso, &args(&["--snap", "x.png"])).unwrap();
        assert_eq!(iso.sel, chosen);
        assert_eq!(inspector_title(iso), chosen);
    }

    /// RD-I7e: the cut scene and a selection keep the distance and angles the capture asks for,
    /// not the ones of their review view.
    #[test]
    fn a_capture_keeps_the_distance_and_angles_it_asks_for() {
        let mut st = chain();
        focus_on_scene_object(&mut st);
        let code = st.sel.clone().unwrap();
        let asked = args(&[
            "--seleccion",
            &code,
            "--distancia",
            "9.5",
            "--azimut",
            "-35",
            "--elevacion",
            "14",
        ]);
        select_requested(&mut st, &asked).unwrap();
        assert_eq!(st.cam.distance, 9.5);
        assert_eq!((st.cam.azimuth, st.cam.elevation), (-35.0, 14.0));

        let mut cut = chain();
        focus_on_scene_object(&mut cut);
        let framed = cut.cam.distance;
        apply_requested_camera(&mut cut, &args(&["--snap", "x.png"]));
        assert_eq!(cut.cam.distance, framed, "nothing asked, nothing changed");
    }

    /// A code the project lacks, or a missing code, is an error that names the option: never a
    /// capture without the object.
    #[test]
    fn an_unknown_or_missing_code_is_a_clear_error() {
        let mut st = chain();
        let err = select_requested(&mut st, &args(&["--seleccion", "NO-EXISTE"])).unwrap_err();
        assert!(err.contains("--seleccion NO-EXISTE"), "{err}");
        assert!(err.contains("ningún nodo ni tramo"), "{err}");
        assert_eq!(st.sel, None, "nothing is selected");
        for missing in [&["--seleccion"][..], &["--seleccion", "--scene"][..]] {
            let err = select_requested(&mut st, &args(missing)).unwrap_err();
            assert!(err.contains("necesita el código"), "{err}");
        }
    }
}
