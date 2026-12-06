//! The bottom strip: the longitudinal profile of the collector through the selection, from
//! `redes_core::perfil` (what `redes perfil` prints). Ground, pipes between invert and crown,
//! manholes from invert to rim; a missing level leaves a gap.

use redes_core::api::SIN_DATO;
use redes_core::api::perfil::Perfil;
use rune::{Color, El, LineCap, Shadow, Shape, canvas, col, el, row, text};

use crate::Screen;
use crate::look::{self, Look, mark, sans};

const DRAW_H: f32 = 154.0;
const LEFT: f32 = 52.0;
const RIGHT: f32 = 14.0;
const TOP: f32 = 26.0;
const BOTTOM: f32 = 20.0;
/// Vertical exaggeration asked of the drawing; smaller when the levels would not fit.
const EXAGGERATION: f64 = 10.0;

/// Screen mapping of the profile: chainage → x, level → y.
struct Frame {
    sx: f64,
    sy: f64,
    zmin: f64,
}

impl Frame {
    fn x(&self, s: f64) -> f32 {
        LEFT + (s * self.sx) as f32
    }
    fn y(&self, z: f64) -> f32 {
        DRAW_H - BOTTOM - ((z - self.zmin) * self.sy) as f32
    }
}

fn levels(pf: &Perfil) -> Vec<f64> {
    let mut zs: Vec<f64> = pf.rasante.iter().filter_map(|r| r.z).collect();
    for t in &pf.tramos {
        zs.extend(
            [t.solera_ini, t.solera_fin, t.clave_ini, t.clave_fin]
                .into_iter()
                .flatten(),
        );
    }
    for p in &pf.pozos {
        zs.extend([p.tapa, p.solera, p.terreno].into_iter().flatten());
    }
    zs
}

fn frame(pf: &Perfil, w: f32) -> Option<Frame> {
    let zs = levels(pf);
    let zmin = zs.iter().copied().reduce(f64::min)?;
    let zmax = zs.iter().copied().reduce(f64::max)?;
    let sx = (w - LEFT - RIGHT) as f64 / pf.longitud_total.max(1.0);
    let sy = (sx * EXAGGERATION).min((DRAW_H - TOP - BOTTOM) as f64 / (zmax - zmin).max(0.5));
    Some(Frame { sx, sy, zmin })
}

/// A round step for the level grid: 1, 2 or 5 × 10ⁿ, about four lines.
fn grid_step(span: f64) -> f64 {
    let raw = (span / 4.0).max(0.01);
    let mag = 10f64.powf(raw.log10().floor());
    [1.0, 2.0, 5.0, 10.0]
        .into_iter()
        .map(|k| k * mag)
        .find(|v| *v >= raw)
        .unwrap_or(10.0 * mag)
}

struct Drawing {
    shape: Shape,
    overlay: Vec<El>,
}

fn drawing(s: &Screen, pf: &Perfil, w: f32, lk: &Look) -> Option<Drawing> {
    let f = frame(pf, w)?;
    let mut sh = Shape::new();
    let mut overlay = Vec::new();
    let bottom = DRAW_H - BOTTOM;
    let top_z = f.zmin + (bottom - TOP) as f64 / f.sy;

    let step = grid_step(top_z - f.zmin);
    let mut z = (f.zmin / step).ceil() * step;
    while z <= top_z {
        let y = f.y(z);
        sh = sh.line([LEFT, y], [w - RIGHT, y], 1.0, LineCap::Butt, lk.rule);
        overlay.push(
            text(format!("{z:.0}"))
                .font(look::figures(10.0, 500.0))
                .color(lk.faint)
                .absolute(4.0, y - 7.0),
        );
        z += step;
    }

    let ground = lk.muted;
    let mut run: Vec<[f32; 2]> = Vec::new();
    let close = |run: &mut Vec<[f32; 2]>, sh: Shape| -> Shape {
        let mut sh = sh;
        if run.len() >= 2 {
            let mut poly = run.clone();
            poly.push([run[run.len() - 1][0], bottom]);
            poly.push([run[0][0], bottom]);
            sh = sh.fill(poly, ground.alpha(if lk.dark { 0.10 } else { 0.12 }));
            sh = sh.stroke(run.clone(), 1.6, ground.alpha(0.85));
        }
        run.clear();
        sh
    };
    for r in &pf.rasante {
        match r.z {
            Some(z) => run.push([f.x(r.abscisa), f.y(z)]),
            None => sh = close(&mut run, sh),
        }
    }
    sh = close(&mut run, sh);

    let flagged = s
        .finding
        .as_ref()
        .map(|h| h.objetos.clone())
        .unwrap_or_default();
    for t in &pf.tramos {
        let (x0, x1) = (f.x(t.abscisa_ini), f.x(t.abscisa_fin));
        let hot = flagged.contains(&t.codigo);
        let c = if hot { lk.pending } else { lk.sewer };
        match (t.solera_ini, t.solera_fin, t.clave_ini, t.clave_fin) {
            (Some(a), Some(b), Some(cl), Some(d)) => {
                sh = sh.fill(
                    vec![[x0, f.y(a)], [x1, f.y(b)], [x1, f.y(d)], [x0, f.y(cl)]],
                    c.alpha(if hot { 0.95 } else { 0.75 }),
                );
                sh = sh.line([x0, f.y(a)], [x1, f.y(b)], 1.4, LineCap::Round, c);
            }
            (Some(a), Some(b), _, _) => {
                sh = sh.line([x0, f.y(a)], [x1, f.y(b)], 1.6, LineCap::Round, c);
            }
            _ => sh = sh.line([x0, bottom], [x1, bottom], 2.0, LineCap::Butt, lk.observed),
        }
        if hot && let (Some(a), Some(b)) = (t.solera_ini, t.solera_fin) {
            let ymid = (f.y(a) + f.y(b)) * 0.5;
            overlay.push(
                el().absolute(x0, ymid - 14.0)
                    .size((x1 - x0).max(4.0), 28.0)
                    .radius(14.0)
                    .box_shadow(Shadow {
                        blur: 22.0,
                        color: lk.pending.alpha(0.55),
                        ..Shadow::default()
                    }),
            );
        }
    }

    let min_gap = 46.0;
    let mut last_label = f32::MIN;
    for pz in &pf.pozos {
        let x = f.x(pz.abscisa);
        let selected = pz.codigo == s.selected;
        let top = pz.tapa.or(pz.terreno);
        if let (Some(a), Some(b)) = (top, pz.solera) {
            let (ya, yb) = (f.y(a), f.y(b));
            let c = if selected {
                lk.accent
            } else {
                lk.ink.alpha(0.75)
            };
            sh = sh.fill(
                vec![[x - 2.5, ya], [x + 2.5, ya], [x + 2.5, yb], [x - 2.5, yb]],
                c,
            );
            if selected {
                overlay.push(
                    el().key("perfil-sel")
                        .absolute(x - 10.0, ya - 4.0)
                        .size(20.0, (yb - ya) + 8.0)
                        .radius(10.0)
                        .box_shadow(Shadow {
                            blur: 20.0,
                            color: lk.accent.alpha(0.7),
                            ..Shadow::default()
                        }),
                );
                overlay.push(
                    el().absolute(x - 0.5, TOP - 4.0)
                        .size(1.0, (ya - TOP + 4.0).max(0.0))
                        .gradient(lk.accent.alpha(0.0), lk.accent.alpha(0.8)),
                );
            }
        }
        if selected || x - last_label >= min_gap {
            if !selected {
                last_label = x;
            }
            let label = text(pz.codigo.clone())
                .font(look::mono(10.0, if selected { 650.0 } else { 500.0 }))
                .color(if selected { lk.accent } else { lk.faint });
            overlay.push(
                row()
                    .absolute(x - 24.0, 4.0)
                    .w(48.0)
                    .justify_center()
                    .child(if selected {
                        row()
                            .px(6.0)
                            .py(1.0)
                            .radius(5.0)
                            .fill(lk.accent.alpha(0.16))
                            .border(1.0, lk.accent.alpha(0.5))
                            .child(label)
                    } else {
                        label
                    }),
            );
        }
    }
    let mut chainage = 0.0;
    let span = pf.longitud_total;
    let tick = grid_step(span).max(10.0);
    while chainage <= span + 1e-6 {
        let x = f.x(chainage);
        overlay.push(
            text(format!("{chainage:.0}"))
                .font(look::figures(10.0, 500.0))
                .color(lk.faint)
                .absolute(x - 4.0, DRAW_H - 15.0),
        );
        chainage += tick;
    }
    Some(Drawing { shape: sh, overlay })
}

pub fn strip(s: &Screen, lk: &Look) -> El {
    let w = s.canvas[0] - 36.0;
    let mut out = col()
        .key("perfil")
        .w_full()
        .h(crate::PROFILE_H)
        .px(18.0)
        .pt(12.0)
        .pb(12.0)
        .gap(8.0)
        .mark(mark::FLAT);
    let Some(pf) = &s.profile else {
        return out.child(
            text(format!("Perfil longitudinal · {SIN_DATO}"))
                .font(sans(13.0, 600.0))
                .color(lk.muted),
        );
    };
    let first = pf.pozos.first().map_or(SIN_DATO, |p| p.codigo.as_str());
    let last = pf.pozos.last().map_or(SIN_DATO, |p| p.codigo.as_str());
    let legend = |c: Color, label: &str| {
        row()
            .gap(6.0)
            .items_center()
            .child(el().size(12.0, 3.0).radius(1.5).fill(c))
            .child(
                text(label.to_string())
                    .font(sans(11.0, 500.0))
                    .color(lk.muted),
            )
    };
    let exaggeration = frame(pf, w).map_or(EXAGGERATION, |f| f.sy / f.sx);
    let header = row()
        .w_full()
        .gap(10.0)
        .items_center()
        .child(
            text("Perfil longitudinal")
                .font(sans(13.0, 620.0))
                .color(lk.ink),
        )
        .child(
            text(format!("Colector {first} → {last}"))
                .font(sans(12.0, 500.0))
                .color(lk.muted),
        )
        .child(
            text(format!(
                "{} tramos · {} pozos · L = {:.1} m · vertical ×{exaggeration:.0}",
                pf.tramos.len(),
                pf.pozos.len(),
                pf.longitud_total
            ))
            .font(look::figures(11.5, 500.0))
            .color(lk.faint),
        )
        .child(el().grow(1.0))
        .child(legend(lk.muted, "Terreno"))
        .child(legend(lk.sewer, "Tubería"))
        .child(legend(lk.ink.alpha(0.75), "Pozo"))
        .child(legend(lk.accent, "Selección"));
    out = out.child(header);
    if let Some(d) = drawing(s, pf, w, lk) {
        out = out.child(
            el().w(w)
                .h(DRAW_H)
                .child(canvas(d.shape).key("perfil-dibujo").w(w).h(DRAW_H))
                .children(d.overlay),
        );
    }
    out
}
