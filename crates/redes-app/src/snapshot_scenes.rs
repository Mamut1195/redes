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
    s.alternar_corte();
    // Un paso de corte para que se vea el interior.
    if let Some(x) = s.opts.corte_x {
        s.opts.corte_x = Some(x + 0.15);
    }
    s.cam.azimuth = -20.0;
    s.cam.elevation = 12.0;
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
