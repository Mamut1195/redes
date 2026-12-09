//! The profile under the view (F18-18): the longitudinal profile of the collector or the main
//! that holds the selection, always in view (it replaces the panel the inspector opened, F13-02).
//! It is `redes_core::perfil`, what `redes perfil` prints: only the levels the files bring, a
//! missing one a gap, nothing computed here. The selection and what the last validation found
//! failing are marked; a click on a pipe or a manhole selects it as the tree does. It folds to its
//! header.

use std::collections::{BTreeSet, HashSet};
use std::sync::Arc;

use redes_core::api::escena::NetworkLayer;
use redes_core::api::perfil::Perfil;
use redes_core::api::{self, Project, SIN_DATO};
use rune::{Color, El, LineCap, Shadow, Shape, canvas, col, el, row, text};

use crate::State;
use crate::look::{self, Look};

/// The strip's height, open and folded, so the first canvas knows it before the first layout.
pub(crate) const OPEN_H: f32 = 190.0;
pub(crate) const FOLDED_H: f32 = 36.0;
const DRAW_H: f32 = 136.0;
const LEFT: f32 = 52.0;
const RIGHT: f32 = 14.0;
const TOP: f32 = 22.0;
const BOTTOM: f32 = 18.0;
const SIDE_PADDING: f32 = 18.0;
/// The vertical exaggeration asked of the drawing; smaller when the levels would not fit.
const EXAGGERATION: f64 = 10.0;
/// The plan step at which the ground is sampled along the run, as `redes perfil` does.
const GROUND_STEP_M: f64 = 10.0;
/// How wide a manhole is to the pointer, in points: a pipe takes the rest of its run.
const MANHOLE_HIT_W: f32 = 12.0;

pub(crate) const KEY: &str = "perfil";
pub(crate) const FOLD_KEY: &str = "perfil-plegar";
pub(crate) const SUMMARY_KEY: &str = "perfil-resumen";
/// Its own text, ahead of the summary: at 1280 the summary is cut and the scale must still read.
pub(crate) const EXAGGERATION_KEY: &str = "perfil-exageracion";
/// The selected pipe's code over it, and the band over its run (F18-18e).
pub(crate) const SELECTED_LINK_KEY: &str = "perfil-seleccion-tramo";
pub(crate) const SELECTED_BAND_KEY: &str = "perfil-seleccion-banda";

pub(crate) fn link_key(code: &str) -> String {
    format!("perfil-tramo-{code}")
}

pub(crate) fn manhole_key(code: &str) -> String {
    format!("perfil-pozo-{code}")
}

/// The strip in the window's state: whether it is folded and the profile it draws.
#[derive(Default)]
pub(crate) struct ProfileStrip {
    pub(crate) folded: bool,
    shown: Option<Shown>,
}

/// A profile and what it was made from: it is made again only for a selection out of it or a
/// changed project.
struct Shown {
    project: usize,
    revision: u64,
    profile: Arc<Perfil>,
}

impl ProfileStrip {
    /// `--perfil-plegado`: a capture with the strip folded.
    pub(crate) fn from_args(args: &[String]) -> ProfileStrip {
        ProfileStrip {
            folded: args.iter().any(|a| a == "--perfil-plegado"),
            shown: None,
        }
    }

    pub(crate) fn height(&self) -> f32 {
        if self.folded { FOLDED_H } else { OPEN_H }
    }

    pub(crate) fn profile(&self) -> Option<&Perfil> {
        self.shown.as_ref().map(|s| s.profile.as_ref())
    }
}

fn holds(pf: &Perfil, code: &str) -> bool {
    pf.tramos.iter().any(|t| t.codigo == code) || pf.pozos.iter().any(|p| p.codigo == code)
}

/// The run of the collector or main through `code` (a link, or a node and the first of its
/// links), from its head to its end, as `redes perfil` takes it.
pub(crate) fn profile_through(p: &Project, code: &str) -> Option<Perfil> {
    let link = match p.node_by_code(code) {
        Some(n) => p.tramos_de(n.id).next()?.code.clone(),
        None => p.link_by_code(code)?.code.clone(),
    };
    let run = api::perfil::colector_de(p, &link).ok()?;
    api::perfil::desde_tramos(p, &run, GROUND_STEP_M).ok()
}

impl State {
    /// Keeps the strip on the selection's run: the same profile while the selection is in it,
    /// another for a selection out of it, none without one.
    pub(crate) fn refresh_profile(&mut self) {
        let (project, revision) = (Arc::as_ptr(&self.project) as usize, self.project.revision);
        let Some(code) = self.sel.clone() else {
            self.profile.shown = None;
            return;
        };
        let current =
            self.profile.shown.as_ref().filter(|s| {
                s.project == project && s.revision == revision && holds(&s.profile, &code)
            });
        if current.is_some() {
            return;
        }
        self.profile.shown = profile_through(&self.project, &code).map(|pf| Shown {
            project,
            revision,
            profile: Arc::new(pf),
        });
    }

    fn fold_profile(&mut self) {
        self.profile.folded = !self.profile.folded;
    }
}

/// Screen mapping of the profile: chainage to x, level to y.
struct Frame {
    sx: f64,
    sy: f64,
    zmin: f64,
}

impl Frame {
    fn x(&self, chainage: f64) -> f32 {
        LEFT + (chainage * self.sx) as f32
    }
    fn y(&self, z: f64) -> f32 {
        DRAW_H - BOTTOM - ((z - self.zmin) * self.sy) as f32
    }
}

fn levels(pf: &Perfil, hidden: &BTreeSet<String>) -> Vec<f64> {
    let mut zs: Vec<f64> = pf.rasante.iter().filter_map(|r| r.z).collect();
    for line in pf.superficies.iter().filter(|l| !hidden.contains(&l.name)) {
        zs.extend(line.points.iter().filter_map(|q| q.z));
    }
    for t in &pf.tramos {
        zs.extend(
            [
                t.solera_ini,
                t.solera_fin,
                t.clave_ini,
                t.clave_fin,
                t.eje_ini,
                t.eje_fin,
            ]
            .into_iter()
            .flatten(),
        );
    }
    for p in &pf.pozos {
        zs.extend([p.tapa, p.solera, p.terreno].into_iter().flatten());
    }
    zs
}

fn frame(pf: &Perfil, hidden: &BTreeSet<String>, w: f32) -> Option<Frame> {
    let zs = levels(pf, hidden);
    let zmin = zs.iter().copied().reduce(f64::min)?;
    let zmax = zs.iter().copied().reduce(f64::max)?;
    let sx = f64::from(w - LEFT - RIGHT) / pf.longitud_total.max(1.0);
    let sy = (sx * EXAGGERATION).min(f64::from(DRAW_H - TOP - BOTTOM) / (zmax - zmin).max(0.5));
    Some(Frame { sx, sy, zmin })
}

/// A round step for the grid: 1, 2 or 5 × 10ⁿ, about four lines over `span`.
fn grid_step(span: f64) -> f64 {
    let raw = (span / 4.0).max(0.01);
    let magnitude = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|k| k * magnitude)
        .find(|v| *v >= raw)
        .unwrap_or(10.0 * magnitude)
}

/// What the drawing marks besides the run: the selection and the failing objects.
struct Marks<'a> {
    selected: Option<&'a str>,
    failing: &'a HashSet<String>,
    pipe: Color,
}

struct Drawing {
    shape: Shape,
    overlay: Vec<El>,
}

fn glow(x: f32, y: f32, w: f32, h: f32, c: Color) -> El {
    el().absolute(x, y)
        .size(w, h)
        .radius(h.min(w) * 0.5)
        .box_shadow(Shadow {
            blur: 20.0,
            color: c.alpha(0.6),
            ..Shadow::default()
        })
}

fn level_grid(f: &Frame, w: f32, lk: &Look, d: &mut Drawing) {
    let bottom = DRAW_H - BOTTOM;
    let top_z = f.zmin + f64::from(bottom - TOP) / f.sy;
    let step = grid_step(top_z - f.zmin);
    let mut z = (f.zmin / step).ceil() * step;
    while z <= top_z {
        let y = f.y(z);
        d.shape = std::mem::take(&mut d.shape).line(
            [LEFT, y],
            [w - RIGHT, y],
            1.0,
            LineCap::Butt,
            lk.rule,
        );
        d.overlay.push(
            text(format!("{z:.0}"))
                .font(look::figures(10.0, 500.0))
                .color(lk.faint)
                .absolute(4.0, y - 7.0),
        );
        z += step;
    }
}

fn ground(pf: &Perfil, f: &Frame, lk: &Look, d: &mut Drawing) {
    let bottom = DRAW_H - BOTTOM;
    let colour = lk.muted;
    let mut run: Vec<[f32; 2]> = Vec::new();
    let close = |run: &mut Vec<[f32; 2]>, sh: Shape| -> Shape {
        let mut sh = sh;
        if run.len() >= 2 {
            let mut poly = run.clone();
            poly.push([run[run.len() - 1][0], bottom]);
            poly.push([run[0][0], bottom]);
            sh = sh.fill(poly, colour.alpha(0.12));
            sh = sh.stroke(run.clone(), 1.6, colour.alpha(0.85));
        }
        run.clear();
        sh
    };
    let mut sh = std::mem::take(&mut d.shape);
    for r in &pf.rasante {
        match r.z {
            Some(z) => run.push([f.x(r.abscisa), f.y(z)]),
            None => sh = close(&mut run, sh),
        }
    }
    d.shape = close(&mut run, sh);
}

/// Each surface other than the reference the view shows (F21-07), broken where it does not reach.
fn other_surfaces(pf: &Perfil, hidden: &BTreeSet<String>, f: &Frame, d: &mut Drawing) {
    for (k, line) in pf.superficies.iter().enumerate() {
        if hidden.contains(&line.name) {
            continue;
        }
        let [r, g, b] = api::terreno::surface_colour(k);
        let c = Color { r, g, b, a: 1.0 };
        for w in line.points.windows(2) {
            if let (Some(a), Some(b)) = (w[0].z, w[1].z) {
                d.shape = std::mem::take(&mut d.shape).line(
                    [f.x(w[0].chainage), f.y(a)],
                    [f.x(w[1].chainage), f.y(b)],
                    1.4,
                    LineCap::Round,
                    c,
                );
            }
        }
    }
}

/// The selected pipe reads apart from the failing ones (F18-18e): a band over its run, a rim in
/// the ink around its line and its code over it; the amber glow of a failing pipe dominated the
/// accent when the selection was one of them.
fn selected_pipe(t: &api::perfil::TramoPerfil, f: &Frame, lk: &Look, d: &mut Drawing) {
    let (x0, x1) = (f.x(t.abscisa_ini), f.x(t.abscisa_fin));
    let band_w = (x1 - x0).max(4.0);
    d.overlay.push(
        el().key(SELECTED_BAND_KEY)
            .absolute(x0, TOP)
            .size(band_w, DRAW_H - TOP - BOTTOM)
            .fill(lk.accent.alpha(0.1))
            .border(1.0, lk.accent.alpha(0.45)),
    );
    if let Some((a, b)) = pipe_ends(t) {
        let (ya, yb) = (f.y(a), f.y(b));
        d.shape = std::mem::take(&mut d.shape)
            .line([x0, ya], [x1, yb], 5.0, LineCap::Round, lk.ink)
            .line([x0, ya], [x1, yb], 2.6, LineCap::Round, lk.accent);
    }
    d.overlay.push(
        row()
            .absolute((x0 + x1) * 0.5 - 40.0, TOP + 2.0)
            .w(80.0)
            .justify_center()
            .child(
                row()
                    .key(SELECTED_LINK_KEY)
                    .px(5.0)
                    .radius(5.0)
                    .fill(lk.accent)
                    .child(
                        text(t.codigo.clone())
                            .font(look::mono(10.0, 650.0))
                            .color(lk.accent_ink),
                    ),
            ),
    );
}

/// The levels a pipe is drawn between: its invert, else a declared crown or axis (D27).
fn pipe_ends(t: &api::perfil::TramoPerfil) -> Option<(f64, f64)> {
    match (t.solera_ini, t.solera_fin, t.clave_ini, t.clave_fin) {
        (Some(a), Some(b), _, _) | (None, None, Some(a), Some(b)) => Some((a, b)),
        _ => t.eje_ini.zip(t.eje_fin),
    }
}

fn pipes(pf: &Perfil, f: &Frame, marks: &Marks, lk: &Look, d: &mut Drawing) {
    let bottom = DRAW_H - BOTTOM;
    for t in &pf.tramos {
        let (x0, x1) = (f.x(t.abscisa_ini), f.x(t.abscisa_fin));
        let selected = marks.selected == Some(t.codigo.as_str());
        let failing = marks.failing.contains(&t.codigo) && !selected;
        let c = if selected {
            lk.accent
        } else if failing {
            lk.pending
        } else {
            marks.pipe
        };
        let mut sh = std::mem::take(&mut d.shape);
        // The invert, else a declared crown or axis, each its own line (D27); none: a gap.
        if let (Some(a), Some(b), Some(cl), Some(cr)) =
            (t.solera_ini, t.solera_fin, t.clave_ini, t.clave_fin)
        {
            sh = sh.fill(
                vec![[x0, f.y(a)], [x1, f.y(b)], [x1, f.y(cr)], [x0, f.y(cl)]],
                c.alpha(0.8),
            );
        }
        let ends = pipe_ends(t);
        match ends {
            Some((a, b)) => sh = sh.line([x0, f.y(a)], [x1, f.y(b)], 1.6, LineCap::Round, c),
            None => sh = sh.line([x0, bottom], [x1, bottom], 2.0, LineCap::Butt, lk.observed),
        }
        d.shape = sh;
        if let (true, Some((a, b))) = (failing, ends) {
            let y = (f.y(a) + f.y(b)) * 0.5;
            d.overlay
                .push(glow(x0, y - 12.0, (x1 - x0).max(4.0), 24.0, c));
        }
    }
    // Last, over the glow of the failing pipes around it.
    if let Some(t) = pf
        .tramos
        .iter()
        .find(|t| marks.selected == Some(t.codigo.as_str()))
    {
        selected_pipe(t, f, lk, d);
    }
}

fn manholes(pf: &Perfil, f: &Frame, marks: &Marks, lk: &Look, d: &mut Drawing) {
    let mut last_label = f32::MIN;
    for pz in &pf.pozos {
        let x = f.x(pz.abscisa);
        let selected = marks.selected == Some(pz.codigo.as_str());
        let failing = marks.failing.contains(&pz.codigo);
        let c = if selected {
            lk.accent
        } else if failing {
            lk.pending
        } else {
            lk.ink.alpha(0.75)
        };
        if let (Some(top), Some(invert)) = (pz.tapa.or(pz.terreno), pz.solera) {
            let (ya, yb) = (f.y(top), f.y(invert));
            d.shape = std::mem::take(&mut d.shape).fill(
                vec![[x - 2.5, ya], [x + 2.5, ya], [x + 2.5, yb], [x - 2.5, yb]],
                c,
            );
            if selected || failing {
                d.overlay
                    .push(glow(x - 9.0, ya - 4.0, 18.0, (yb - ya) + 8.0, c));
            }
        }
        if selected || failing || x - last_label >= 46.0 {
            if !selected {
                last_label = x;
            }
            d.overlay
                .push(manhole_label(&pz.codigo, x, selected, c, lk));
        }
    }
}

fn manhole_label(code: &str, x: f32, selected: bool, c: Color, lk: &Look) -> El {
    let label = text(code.to_string())
        .font(look::mono(10.0, if selected { 650.0 } else { 500.0 }))
        .color(if selected { lk.accent } else { lk.faint });
    let chip = if selected {
        row()
            .key("perfil-seleccion")
            .px(5.0)
            .radius(5.0)
            .fill(c.alpha(0.16))
            .border(1.0, c.alpha(0.5))
            .child(label)
    } else {
        row().child(label)
    };
    row()
        .absolute(x - 30.0, 2.0)
        .w(60.0)
        .justify_center()
        .child(chip)
}

fn chainage_ticks(pf: &Perfil, f: &Frame, lk: &Look, d: &mut Drawing) {
    let span = pf.longitud_total;
    let tick = grid_step(span).max(10.0);
    let mut chainage = 0.0;
    while chainage <= span + 1e-6 {
        d.overlay.push(
            text(format!("{chainage:.0}"))
                .font(look::figures(10.0, 500.0))
                .color(lk.faint)
                .absolute(f.x(chainage) - 4.0, DRAW_H - 14.0),
        );
        chainage += tick;
    }
}

/// Where a click selects: each pipe over its run, each manhole over a narrow band on top.
fn hit_areas(pf: &Perfil, f: &Frame) -> Vec<El> {
    let pick = |code: &str, key: String, x: f32, w: f32| {
        let code = code.to_string();
        el().key(key)
            .absolute(x, TOP)
            .size(w.max(2.0), DRAW_H - TOP - BOTTOM)
            .cursor(rune::Cursor::Pointer)
            .on_press(move |s: &mut State| s.choose_search_result(&code))
    };
    let links = pf.tramos.iter().map(|t| {
        let (x0, x1) = (f.x(t.abscisa_ini), f.x(t.abscisa_fin));
        pick(&t.codigo, link_key(&t.codigo), x0, x1 - x0)
    });
    let nodes = pf.pozos.iter().map(|p| {
        let x = f.x(p.abscisa) - MANHOLE_HIT_W * 0.5;
        pick(&p.codigo, manhole_key(&p.codigo), x, MANHOLE_HIT_W)
    });
    links.chain(nodes).collect()
}

fn drawing(
    pf: &Perfil,
    hidden: &BTreeSet<String>,
    w: f32,
    marks: &Marks,
    lk: &Look,
) -> Option<(Drawing, Frame)> {
    let f = frame(pf, hidden, w)?;
    let mut d = Drawing {
        shape: Shape::new(),
        overlay: Vec::new(),
    };
    level_grid(&f, w, lk, &mut d);
    ground(pf, &f, lk, &mut d);
    other_surfaces(pf, hidden, &f, &mut d);
    pipes(pf, &f, marks, lk, &mut d);
    manholes(pf, &f, marks, lk, &mut d);
    chainage_ticks(pf, &f, lk, &mut d);
    Some((d, f))
}

/// What the run is called by its network: a sewer collector or a water main.
fn run_name(p: &Project, pf: &Perfil) -> &'static str {
    let family = pf
        .tramos
        .first()
        .and_then(|t| p.link_by_code(&t.codigo))
        .map(|l| l.family.as_str())
        .unwrap_or_default();
    match NetworkLayer::of(family) {
        NetworkLayer::Water => "Conducción",
        NetworkLayer::Sewer => "Colector",
        NetworkLayer::Shared => "Tramo",
    }
}

fn legend(c: Color, label: &str, lk: &Look) -> El {
    row()
        .gap(6.0)
        .items_center()
        .child(el().size(12.0, 3.0).radius(1.5).fill(c))
        .child(
            text(label.to_string())
                .font(look::sans(11.0, 500.0))
                .color(lk.muted),
        )
}

/// How long the run is, and the vertical exaggeration it is drawn at.
fn run_summary(pf: &Perfil) -> String {
    format!(
        "{} tramos · {} pozos · L = {:.1} m · cotas importadas",
        pf.tramos.len(),
        pf.pozos.len(),
        pf.longitud_total,
    )
}

fn exaggeration_label(exaggeration: Option<f64>) -> String {
    format!("vertical ×{:.0}", exaggeration.unwrap_or(EXAGGERATION))
}

fn header(s: &State, lk: &Look, marks: &Marks, exaggeration: Option<f64>, table: Option<El>) -> El {
    let mut head = row()
        .w_full()
        .h(FOLDED_H - 12.0)
        .gap(10.0)
        .items_center()
        .child(
            text("Perfil longitudinal")
                .font(look::sans(13.0, 620.0))
                .color(lk.ink),
        );
    match s.profile.profile() {
        Some(pf) => {
            let first = pf.pozos.first().map_or(SIN_DATO, |p| p.codigo.as_str());
            let last = pf.pozos.last().map_or(SIN_DATO, |p| p.codigo.as_str());
            head = head
                .child(
                    text(format!("{} {first} → {last}", run_name(&s.project, pf)))
                        .key("perfil-titulo")
                        .font(look::sans(12.0, 500.0))
                        .color(lk.muted),
                )
                .child(
                    text(exaggeration_label(exaggeration))
                        .key(EXAGGERATION_KEY)
                        .font(look::figures(11.5, 560.0))
                        .color(lk.muted),
                )
                .child(
                    text(run_summary(pf))
                        .key(SUMMARY_KEY)
                        .font(look::figures(11.5, 500.0))
                        .color(lk.faint)
                        .truncate(),
                );
        }
        None => {
            head = head.child(
                text(match s.sel.as_deref() {
                    Some(code) => format!("{code} no está en un colector ni una conducción"),
                    None => "Selecciona un tramo o un pozo".to_string(),
                })
                .key("perfil-titulo")
                .font(look::sans(12.0, 500.0))
                .color(lk.muted),
            );
        }
    }
    head = head.child(el().grow(1.0));
    if !s.profile.folded && s.profile.profile().is_some() {
        head = head
            .child(legend(lk.muted, "Terreno", lk))
            .child(legend(marks.pipe, "Tubería", lk))
            .child(legend(lk.ink.alpha(0.75), "Pozo", lk))
            .child(legend(lk.accent, "Selección", lk));
        if !marks.failing.is_empty() {
            head = head.child(legend(lk.pending, "Hallazgo", lk).key("perfil-leyenda-hallazgo"));
        }
    }
    head.children(table).child(
        crate::button(if s.profile.folded {
            "Mostrar ▴"
        } else {
            "Plegar ▾"
        })
        .key(FOLD_KEY)
        .on_press(|s: &mut State| s.fold_profile()),
    )
}

/// The strip: its header, and the drawing with what a click selects while it is open.
pub(crate) fn strip(s: &State, kit: &rune_kit::Kit, layer: &mut Vec<El>) -> El {
    let lk = look::now();
    let failing = crate::network_tree::failing_codes(s);
    let pipe = match s.profile.profile().map(|pf| run_name(&s.project, pf)) {
        Some("Conducción") => lk.water,
        _ => lk.sewer,
    };
    let marks = Marks {
        selected: s.sel.as_deref(),
        failing: &failing,
        pipe,
    };
    let w = (s.viewport[0] - 2.0 * SIDE_PADDING).max(LEFT + RIGHT + 10.0);
    let drawn = (!s.profile.folded)
        .then(|| s.profile.profile())
        .flatten()
        .and_then(|pf| drawing(pf, &s.hidden_surfaces, w, &marks, &lk).map(|d| (pf, d)));
    // The drawing's frame, folded too: the title says the same exaggeration open and folded
    // (F18-18d; folded it said the ×10 asked for).
    let exaggeration = s
        .profile
        .profile()
        .and_then(|pf| frame(pf, &s.hidden_surfaces, w))
        .map(|f| f.sy / f.sx);
    let mut out = col()
        .key(KEY)
        .w_full()
        .h(s.profile.height())
        .px(SIDE_PADDING)
        .pt(6.0)
        .gap(4.0)
        .fill(lk.panel)
        .child(header(
            s,
            &lk,
            &marks,
            exaggeration,
            crate::profile_table::drop_up(s, kit, layer),
        ));
    if let Some((pf, (d, f))) = drawn {
        out = out.child(
            el().w(w)
                .h(DRAW_H)
                .child(canvas(d.shape).key("perfil-dibujo").w(w).h(DRAW_H))
                .children(d.overlay)
                .children(hit_areas(pf, &f)),
        );
    }
    out
}

#[cfg(test)]
mod tests;
