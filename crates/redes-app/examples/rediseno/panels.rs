//! The screen: a rune-kit sidebar (search, review, layers, the network tree), and a framed main
//! panel with the 3D view, its frosted toolbar of raised keys, the floating inspector and the
//! longitudinal profile.

use redes_core::api::escena::Prim;
use redes_core::api::familias::family;
use redes_core::api::validar::{Hallazgo, Severidad};
use redes_core::api::{EstadoProyecto, Link, Node, Project, SIN_DATO};
use rune::{Color, Cx, El, LineCap, Shadow, Shape, canvas, col, el, icon, row, text};
use rune_kit::{Button, ButtonVariant, Keybind, Kit, Tree, TreeItem, TreeStyle};

use crate::look::{self, Look, mark, sans};
use crate::{InspectMode, Network, Screen, ViewKey};

pub fn view(s: &Screen, cx: &mut Cx<Screen>) -> El {
    let dark = cx.system_dark();
    let lk = Look::new(dark);
    let kit = Kit::neutral(dark);
    row()
        .w_full()
        .h_full()
        .fill(lk.page)
        .radial_gradient(
            [0.0, 0.0],
            [700.0, 520.0],
            [
                (0.0, lk.accent.alpha(if dark { 0.035 } else { 0.03 })),
                (1.0, lk.accent.alpha(0.0)),
            ],
        )
        .child(sidebar(s, &lk, &kit))
        .child(main_frame(s, &lk, &kit))
}

// -------------------------------------------------------------------------------------------
// Sidebar

fn sidebar(s: &Screen, lk: &Look, kit: &Kit) -> El {
    col()
        .key("sidebar")
        .w(crate::SIDEBAR_W)
        .h_full()
        .pt(18.0)
        .pb(12.0)
        .pl(16.0)
        .pr(14.0)
        .gap(14.0)
        .child(brand(s, lk))
        .child(search(lk, kit))
        .child(review_card(s, lk))
        .child(layers(s, lk))
        .child(network_tree(s, lk, kit))
}

fn brand(s: &Screen, lk: &Look) -> El {
    let logo = el()
        .size(30.0, 30.0)
        .radius(9.0)
        .gradient(lk.accent, lk.accent_deep)
        .border(1.0, Color::WHITE.alpha(0.18))
        .box_shadow(Shadow {
            y: 4.0,
            blur: 14.0,
            color: lk.accent_deep.alpha(0.45),
            ..Shadow::default()
        })
        .center()
        .child(icon(&look::NODE, 17.0).color(lk.accent_ink));
    let state = match s.project.estado {
        EstadoProyecto::Importado => "Importado",
        EstadoProyecto::EnRevision => "En revisión",
        EstadoProyecto::Aprobado => "Aprobado",
    };
    col()
        .w_full()
        .gap(12.0)
        .child(
            row()
                .w_full()
                .gap(10.0)
                .items_center()
                .child(logo)
                .child(
                    col()
                        .gap(1.0)
                        .child(text("Redes").font(sans(15.5, 650.0)).color(lk.ink))
                        .child(text("Revisión 3D").font(sans(11.5, 450.0)).color(lk.faint)),
                )
                .child(el().grow(1.0))
                .child(pill(state, lk.pending)),
        )
        .child(
            col()
                .gap(2.0)
                .child(
                    text(s.project.name.clone())
                        .font(sans(13.0, 560.0))
                        .color(lk.ink)
                        .truncate(),
                )
                .child(
                    text(format!(
                        "{} · cotas {}",
                        s.project.crs,
                        s.project.vertical_datum.label()
                    ))
                    .font(sans(11.5, 450.0))
                    .color(lk.faint),
                ),
        )
}

fn pill(label: &str, c: Color) -> El {
    row()
        .h(22.0)
        .px(9.0)
        .gap(6.0)
        .items_center()
        .radius(11.0)
        .fill(c.alpha(0.14))
        .border(1.0, c.alpha(0.32))
        .child(el().size(6.0, 6.0).radius(3.0).fill(c))
        .child(text(label.to_string()).font(sans(11.0, 600.0)).color(c))
}

fn search(lk: &Look, kit: &Kit) -> El {
    row()
        .key("buscar")
        .h(36.0)
        .w_full()
        .pl(11.0)
        .pr(6.0)
        .gap(8.0)
        .items_center()
        .radius(10.0)
        .fill(lk.card)
        .border(1.0, lk.card_edge)
        .child(icon(&look::SEARCH, 15.0).color(lk.faint))
        .child(
            text("Buscar objeto o capa")
                .font(sans(12.5, 450.0))
                .color(lk.faint),
        )
        .child(el().grow(1.0))
        .child(Keybind::new(&["Ctrl", "K"]).build(kit))
}

fn eyebrow(label: &str, lk: &Look) -> El {
    text(label.to_uppercase())
        .font(look::eyebrow())
        .color(lk.faint)
}

fn review_card(s: &Screen, lk: &Look) -> El {
    let (pending, approved, observed) = s.project.revision_counts();
    let total = s.project.count();
    let share = |n: usize| {
        if total == 0 {
            0.0
        } else {
            n as f32 / total as f32
        }
    };
    let bar_w = crate::SIDEBAR_W - 30.0 - 28.0;
    let bar = row()
        .w(bar_w)
        .h(6.0)
        .radius(3.0)
        .fill(lk.pending.alpha(0.20))
        .child(
            el().w(bar_w * share(approved))
                .h_full()
                .radius(3.0)
                .fill(lk.approved),
        )
        .child(
            el().w(bar_w * share(observed))
                .h_full()
                .radius(3.0)
                .fill(lk.observed),
        );
    let stat = |n: usize, label: &str, c: Color| {
        col()
            .grow(1.0)
            .gap(3.0)
            .child(
                text(n.to_string())
                    .font(look::figures(22.0, 620.0))
                    .color(if n > 0 { c } else { lk.ink }),
            )
            .child(
                row()
                    .gap(5.0)
                    .items_center()
                    .child(el().size(6.0, 6.0).radius(3.0).fill(c))
                    .child(
                        text(label.to_string())
                            .font(sans(11.0, 500.0))
                            .color(lk.muted),
                    ),
            )
    };
    col()
        .key("revision")
        .w_full()
        .radius(14.0)
        .fill(lk.card)
        .border(1.0, lk.card_edge)
        .mark(mark::CARD)
        .child(
            col()
                .mark(mark::FLAT)
                .w_full()
                .padding(14.0)
                .gap(11.0)
                .child(
                    row()
                        .w_full()
                        .items_center()
                        .child(text("Revisión").font(sans(13.0, 600.0)).color(lk.ink))
                        .child(el().grow(1.0))
                        .child(
                            text(format!("{approved} de {total} aprobados"))
                                .font(look::figures(11.5, 500.0))
                                .color(lk.faint),
                        ),
                )
                .child(bar)
                .child(
                    row()
                        .w_full()
                        .gap(6.0)
                        .child(stat(approved, "Aprobados", lk.approved))
                        .child(stat(pending, "Pendientes", lk.pending))
                        .child(stat(observed, "Observados", lk.observed)),
                ),
        )
}

fn terrain_points(p: &Project) -> Option<usize> {
    let t = p.terrain.as_ref()?;
    Some(match &t.survey {
        Some(survey) => survey.points.len() + survey.grid.as_ref().map_or(0, |g| g.nodes_used),
        None => t.points.len(),
    })
}

fn layers(s: &Screen, lk: &Look) -> El {
    let layer = |swatch: Color, label: &str, count: String| {
        row()
            .w_full()
            .h(28.0)
            .px(8.0)
            .gap(9.0)
            .items_center()
            .radius(8.0)
            .child(el().size(10.0, 10.0).radius(3.0).fill(swatch))
            .child(
                text(label.to_string())
                    .font(sans(12.5, 500.0))
                    .color(lk.ink),
            )
            .child(el().grow(1.0))
            .child(text(count).font(look::figures(12.0, 500.0)).color(lk.faint))
            .child(icon(&look::EYE, 14.0).color(lk.faint))
    };
    let n = |net: Network| s.counts.get(&net).copied().unwrap_or(0).to_string();
    col()
        .w_full()
        .gap(2.0)
        .child(
            row()
                .w_full()
                .pb(4.0)
                .items_center()
                .child(eyebrow("Capas", lk))
                .child(el().grow(1.0))
                .child(icon(&look::LAYERS, 13.0).color(lk.faint)),
        )
        .child(layer(lk.water, Network::Water.label(), n(Network::Water)))
        .child(layer(lk.sewer, Network::Sewer.label(), n(Network::Sewer)))
        .child(layer(
            lk.shared,
            Network::Shared.label(),
            n(Network::Shared),
        ))
        .child(layer(
            lk.faint,
            "Terreno",
            terrain_points(&s.project).map_or(SIN_DATO.to_string(), |n| format!("{n} pts")),
        ))
}

fn network_color(lk: &Look, n: Network) -> Color {
    match n {
        Network::Sewer => lk.sewer,
        Network::Water => lk.water,
        Network::Shared => lk.shared,
    }
}

fn network_tree(s: &Screen, lk: &Look, kit: &Kit) -> El {
    let l = *lk;
    let tree = Tree::new(
        |s: &Screen| &s.network,
        |s: &mut Screen| &mut s.network,
        crate::label_of,
    )
    .name("Red")
    .style({
        let mut style = TreeStyle::from_kit(kit).gap(1.0).radius(7.0);
        style.selected = lk.accent.alpha(0.14);
        style
    })
    .row(move |e: &crate::TreeEntry, _r: &rune_kit::TreeRow<'_>| {
        let mut item = TreeItem::new(e.label.clone());
        match e.object {
            Some(o) => {
                item = item
                    .icon(if o.is_link { &look::LINK } else { &look::NODE })
                    .icon_color(network_color(&l, o.network));
                if o.flagged {
                    item.trailing(icon(&look::WARN, 13.0).color(l.pending))
                } else {
                    item.dot(l.state(o.state))
                }
            }
            None => item.badge(e.count.to_string()),
        }
    })
    .build(s, kit)
    .grow(1.0)
    .min_h(0.0);
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(6.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(eyebrow("Red", lk))
                .child(el().grow(1.0))
                .child(
                    text(format!("{} objetos", s.project.count()))
                        .font(look::figures(11.0, 500.0))
                        .color(lk.faint),
                ),
        )
        .child(tree)
}

// -------------------------------------------------------------------------------------------
// Main frame

fn main_frame(s: &Screen, lk: &Look, kit: &Kit) -> El {
    let frame = col()
        .key("marco")
        .w_full()
        .h_full()
        .radius(16.0)
        .fill(lk.panel)
        .border(1.0, lk.panel_edge)
        .box_shadow(Shadow {
            y: 10.0,
            blur: 40.0,
            color: Color::BLACK.alpha(if lk.dark { 0.45 } else { 0.10 }),
            ..Shadow::default()
        })
        .clip_rounded(16.0)
        .child(header(s, lk, kit))
        .child(stage(s, lk))
        .child(crate::profile::strip(s, lk));
    col()
        .grow(1.0)
        .h_full()
        .py(crate::FRAME_INSET)
        .pr(crate::FRAME_INSET)
        .child(frame)
}

fn selected_family(p: &Project, code: &str) -> Option<String> {
    p.node_by_code(code)
        .map(|n| n.family.clone())
        .or_else(|| p.link_by_code(code).map(|l| l.family.clone()))
}

fn header(s: &Screen, lk: &Look, kit: &Kit) -> El {
    let fam = selected_family(&s.project, &s.selected).unwrap_or_default();
    let net = Network::of(&fam);
    let sep = || text("›").font(sans(13.0, 500.0)).color(lk.faint);
    let mut right = row().gap(8.0).items_center();
    if s.finding.is_some() {
        let (fails, unknown) = s.finding_totals;
        right = right.child(
            row()
                .h(28.0)
                .px(10.0)
                .gap(7.0)
                .items_center()
                .radius(8.0)
                .fill(lk.pending.alpha(0.12))
                .border(1.0, lk.pending.alpha(0.3))
                .child(icon(&look::WARN, 13.0).color(lk.pending))
                .child(
                    text(format!(
                        "Validación · {fails} incumplen · {unknown} sin dato"
                    ))
                    .font(look::figures(12.0, 560.0))
                    .color(lk.pending),
                ),
        );
    }
    right = right
        .child(
            Button::new("Validar")
                .icon(&look::SHIELD)
                .variant(ButtonVariant::Ghost)
                .build(kit),
        )
        .child(
            Button::new("Exportar DXF")
                .icon(&look::EXPORT)
                .variant(ButtonVariant::Neutral)
                .build(kit),
        );
    row()
        .w_full()
        .h(crate::PANEL_HEADER_H)
        .px(18.0)
        .gap(9.0)
        .items_center()
        .child(el().size(8.0, 8.0).radius(4.0).fill(network_color(lk, net)))
        .child(text(net.label()).font(sans(13.0, 500.0)).color(lk.muted))
        .child(sep())
        .child(
            text(family(&fam).map_or("—", |f| f.label))
                .font(sans(13.0, 500.0))
                .color(lk.muted),
        )
        .child(sep())
        .child(
            text(s.selected.clone())
                .font(sans(13.0, 640.0))
                .color(lk.ink),
        )
        .child(el().grow(1.0))
        .child(right)
}

// -------------------------------------------------------------------------------------------
// 3D view

fn color(c: [f32; 4]) -> Color {
    Color {
        r: c[0],
        g: c[1],
        b: c[2],
        a: c[3],
    }
}

/// The painter scene of `redes_core::view` (the app's CPU renderer) as one Rune shape.
fn painter_shape(s: &Screen) -> Shape {
    let mut shape = Shape::new();
    for p in &s.scene.prims {
        match p {
            Prim::Poly { pts, fill, .. } if pts.len() >= 3 => {
                shape = shape.fill(pts.clone(), color(*fill));
            }
            Prim::Line {
                a, b, w, color: c, ..
            } => {
                shape = shape.line(*a, *b, *w, LineCap::Round, color(*c));
            }
            _ => {}
        }
    }
    shape
}

fn stage(s: &Screen, lk: &Look) -> El {
    let painter = canvas(painter_shape(s))
        .key("vista3d")
        .w_full()
        .h_full()
        .on_layout(|s: &mut Screen, r: [f32; 4]| s.set_canvas([r[2], r[3]]));
    let mut labels = el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0));
    for et in s
        .scene
        .etiquetas
        .iter()
        .filter(|e| !e.texto.starts_with(s.selected.as_str()))
        .take(16)
    {
        labels = labels.child(
            el().absolute(et.pos[0] + 7.0, et.pos[1] - 8.0)
                .px(5.0)
                .py(1.5)
                .radius(4.0)
                .fill(Color::BLACK.alpha(0.5))
                .child(
                    text(et.texto.clone())
                        .font(look::mono(10.0, 500.0))
                        .color(Color::WHITE.alpha(0.78)),
                ),
        );
    }
    let mut stage = el()
        .key("escenario")
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gradient(lk.stage_top, lk.stage_bottom)
        .clip_rounded(0.0)
        .mark(mark::SCENE)
        .child(painter)
        .child(
            el().pin(Some(0.0), Some(0.0), Some(0.0), Some(0.0))
                .radial_gradient(
                    [0.42, 0.45],
                    [760.0, 520.0],
                    [
                        (0.55, Color::BLACK.alpha(0.0)),
                        (1.0, Color::BLACK.alpha(0.42)),
                    ],
                ),
        )
        .child(labels);
    if let Some(at) = s.selection_on_canvas() {
        stage = stage.children(selection_marker(s, lk, at));
    }
    stage
        .child(
            row()
                .pin(Some(0.0), Some(14.0), Some(INSPECTOR_W + 28.0), None)
                .justify_center()
                .child(toolbar(s, lk)),
        )
        .child(hud(s))
        .child(
            col()
                .pin(None, Some(14.0), Some(14.0), Some(14.0))
                .child(inspector(s, lk)),
        )
}

fn finding_color(lk: &Look, h: &Hallazgo) -> Color {
    match h.severidad {
        Severidad::Grave => lk.observed,
        _ => lk.pending,
    }
}

/// The glow around the selection, the light's anchor (`lamp`), and its code chip.
fn selection_marker(s: &Screen, lk: &Look, [x, y]: [f32; 2]) -> Vec<El> {
    let c = s
        .finding
        .as_ref()
        .map_or(lk.accent, |h| finding_color(lk, h));
    let halo = 120.0;
    let ring = 22.0;
    let glow = el()
        .key("lamp")
        .absolute(x - halo * 0.5, y - halo * 0.5)
        .size(halo, halo)
        .radius(halo * 0.5)
        .radial_gradient(
            [0.5, 0.5],
            halo * 0.5,
            [
                (0.0, c.alpha(0.22)),
                (0.18, c.alpha(0.22)),
                (0.5, c.alpha(0.10)),
                (1.0, c.alpha(0.0)),
            ],
        );
    let ring = el()
        .absolute(x - ring * 0.5, y - ring * 0.5)
        .size(ring, ring)
        .radius(ring * 0.5)
        .border(2.0, c)
        .box_shadow(Shadow {
            blur: 16.0,
            spread: 1.0,
            color: c.alpha(0.8),
            ..Shadow::default()
        });
    let fam = selected_family(&s.project, &s.selected).unwrap_or_default();
    let leader = el()
        .absolute(x + 9.0, y - 30.0)
        .size(1.5, 22.0)
        .gradient(c.alpha(0.0), c.alpha(0.9));
    let chip = row()
        .absolute(x - 2.0, y - 62.0)
        .h(28.0)
        .px(10.0)
        .gap(7.0)
        .items_center()
        .radius(9.0)
        .backdrop_blur(10.0)
        .fill(Color::BLACK.alpha(0.45))
        .border(1.0, c.alpha(0.55))
        .child(
            text(s.selected.clone())
                .font(look::mono(12.0, 600.0))
                .color(Color::WHITE),
        )
        .child(
            text(family(&fam).map_or("—", |f| f.label))
                .font(sans(11.5, 500.0))
                .color(Color::WHITE.alpha(0.66)),
        );
    vec![glow, ring, leader, chip]
}

struct KeySpec {
    label: &'static str,
    glyph: &'static rune::Icon,
    lit: bool,
}

fn key(lk: &Look, k: KeySpec) -> El {
    let (top, bottom, ink, m) = if k.lit {
        (lk.accent, lk.accent_deep, lk.accent_ink, mark::KEY_LIT)
    } else {
        (lk.key_top, lk.key_bottom, lk.key_ink, mark::KEY)
    };
    let mut key = row()
        .h(32.0)
        .px(9.0)
        .gap(6.0)
        .items_center()
        .radius(10.0)
        .gradient(top, bottom)
        .border(
            1.0,
            if k.lit {
                Color::WHITE.alpha(0.25)
            } else {
                lk.key_edge
            },
        )
        .box_shadow(Shadow {
            y: 1.0,
            color: Color::WHITE.alpha(if k.lit { 0.30 } else { 0.07 }),
            inset: true,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 2.0,
            blur: 4.0,
            color: Color::BLACK.alpha(0.35),
            ..Shadow::default()
        })
        .mark(m);
    if k.lit {
        key = key.box_shadow(Shadow {
            blur: 22.0,
            color: lk.accent.alpha(0.55),
            ..Shadow::default()
        });
    }
    key.child(icon(k.glyph, 14.0).color(ink)).child(
        text(k.label)
            .font(sans(12.0, if k.lit { 620.0 } else { 540.0 }))
            .color(ink),
    )
}

fn toolbar(s: &Screen, lk: &Look) -> El {
    let views = [
        (ViewKey::Plan, "Planta", &look::PLAN),
        (ViewKey::Iso, "Isométrica", &look::ISO),
        (ViewKey::Profile, "Perfil", &look::PROFILE),
    ];
    let modes = [
        (InspectMode::Focus, "Foco", &look::FOCUS),
        (InspectMode::Cut, "Corte", &look::CUT),
        (InspectMode::XRay, "Rayos X", &look::XRAY),
        (InspectMode::Explode, "Explosión", &look::EXPLODE),
    ];
    let mut bar = row()
        .key("barra-vista")
        .gap(5.0)
        .padding(5.0)
        .items_center()
        .radius(15.0)
        .backdrop_blur(18.0)
        .fill(lk.glass)
        .border(1.0, lk.glass_edge)
        .box_shadow(Shadow {
            y: 12.0,
            blur: 34.0,
            color: Color::BLACK.alpha(0.40),
            ..Shadow::default()
        })
        .mark(mark::FLAT);
    for (v, label, glyph) in views {
        bar = bar.child(key(
            lk,
            KeySpec {
                label,
                glyph,
                lit: s.view_key == v,
            },
        ));
    }
    bar = bar.child(el().w(1.0).h(22.0).mx(4.0).fill(lk.rule).mark(mark::FLAT));
    for (m, label, glyph) in modes {
        bar = bar.child(key(
            lk,
            KeySpec {
                label,
                glyph,
                lit: s.mode == Some(m),
            },
        ));
    }
    bar
}

fn hud(s: &Screen) -> El {
    let view = match s.view_key {
        ViewKey::Plan => "Planta",
        ViewKey::Iso => "Isométrica",
        ViewKey::Profile => "Perfil",
    };
    let item = |t: String| {
        text(t)
            .font(look::figures(11.5, 500.0))
            .color(Color::WHITE.alpha(0.72))
    };
    row()
        .pin(Some(14.0), None, None, Some(14.0))
        .h(28.0)
        .px(11.0)
        .gap(10.0)
        .items_center()
        .radius(9.0)
        .backdrop_blur(12.0)
        .fill(Color::BLACK.alpha(0.38))
        .border(1.0, Color::WHITE.alpha(0.08))
        .child(item(view.to_string()))
        .child(
            el().size(3.0, 3.0)
                .radius(1.5)
                .fill(Color::WHITE.alpha(0.35)),
        )
        .child(item(format!(
            "exageración vertical ×{:.0}",
            s.camera.z_scale
        )))
        .child(
            el().size(3.0, 3.0)
                .radius(1.5)
                .fill(Color::WHITE.alpha(0.35)),
        )
        .child(item(format!(
            "{} triángulos · {} líneas",
            s.scene.tri_count, s.scene.line_count
        )))
        .child(
            el().size(3.0, 3.0)
                .radius(1.5)
                .fill(Color::WHITE.alpha(0.35)),
        )
        .child(item("pintor CPU de redes_core::api::escena".to_string()))
}

// -------------------------------------------------------------------------------------------
// Inspector

const INSPECTOR_W: f32 = 304.0;

fn metres(v: Option<f64>, decimals: usize) -> (String, &'static str) {
    match v {
        Some(x) => (format!("{x:.decimals$}"), "m"),
        None => (SIN_DATO.to_string(), ""),
    }
}

fn value_row(label: &str, (value, unit): (String, &'static str), lk: &Look) -> El {
    row()
        .w_full()
        .h(24.0)
        .items_center()
        .child(
            text(label.to_string())
                .font(sans(12.5, 450.0))
                .color(lk.muted),
        )
        .child(el().grow(1.0))
        .child(text(value).font(look::figures(13.0, 560.0)).color(lk.ink))
        .child(
            text(unit)
                .font(sans(11.5, 500.0))
                .color(lk.faint)
                .w(16.0)
                .pl(4.0),
        )
}

fn rule(lk: &Look) -> El {
    el().w_full().h(1.0).fill(lk.rule)
}

fn section(label: &str, lk: &Look) -> El {
    row()
        .w_full()
        .pt(4.0)
        .gap(8.0)
        .items_center()
        .child(eyebrow(label, lk))
        .child(el().grow(1.0).h(1.0).fill(lk.rule))
}

fn action_key(lk: &Look, label: &str, glyph: &'static rune::Icon, primary: bool) -> El {
    let (top, bottom, ink, m) = if primary {
        (
            lk.approved,
            lk.approved.mix(Color::BLACK, 0.25),
            Color::BLACK.alpha(0.82),
            mark::KEY_LIT,
        )
    } else {
        (lk.key_top, lk.key_bottom, lk.key_ink, mark::KEY)
    };
    let mut k = row()
        .grow(1.0)
        .h(38.0)
        .gap(8.0)
        .center()
        .radius(11.0)
        .gradient(top, bottom)
        .border(
            1.0,
            if primary {
                Color::WHITE.alpha(0.25)
            } else {
                lk.key_edge
            },
        )
        .box_shadow(Shadow {
            y: 1.0,
            color: Color::WHITE.alpha(if primary { 0.35 } else { 0.07 }),
            inset: true,
            ..Shadow::default()
        })
        .box_shadow(Shadow {
            y: 3.0,
            blur: 8.0,
            color: Color::BLACK.alpha(0.35),
            ..Shadow::default()
        })
        .mark(m);
    if primary {
        k = k.box_shadow(Shadow {
            blur: 20.0,
            color: lk.approved.alpha(0.40),
            ..Shadow::default()
        });
    }
    k.child(icon(glyph, 15.0).color(ink))
        .child(text(label.to_string()).font(sans(13.0, 620.0)).color(ink))
}

fn inspector(s: &Screen, lk: &Look) -> El {
    let p = &s.project;
    let mut body = col().mark(mark::FLAT).w_full().padding(16.0).gap(10.0);
    if let Some(h) = &s.finding {
        body = body.child(finding_card(h, lk));
    }
    if let Some(n) = p.node_by_code(&s.selected) {
        body = body.children(node_body(n, p, lk));
    } else if let Some(l) = p.link_by_code(&s.selected) {
        body = body.children(link_body(l, p, lk));
    }
    body = body.children(provenance(p, s.selected.as_str(), lk));
    col()
        .key("inspector")
        .w(INSPECTOR_W)
        .h_full()
        .clip_rounded(18.0)
        .radius(18.0)
        .backdrop_blur(24.0)
        .fill(lk.panel.alpha(if lk.dark { 0.80 } else { 0.86 }))
        .border(1.0, lk.glass_edge)
        .box_shadow(Shadow {
            y: 20.0,
            blur: 50.0,
            color: Color::BLACK.alpha(if lk.dark { 0.5 } else { 0.18 }),
            ..Shadow::default()
        })
        .mark(mark::PANEL)
        .child(body.scroll(rune::ScrollSpec {
            stick_bottom: false,
        }))
}

fn title_block(
    code: &str,
    fam_key: &str,
    ty: &str,
    state: redes_core::api::EstadoObjeto,
    lk: &Look,
) -> El {
    let def = family(fam_key);
    let net = Network::of(fam_key);
    let subtype = def
        .and_then(|f| f.ty(ty))
        .map_or_else(|| ty.to_string(), |t| t.label.to_string());
    col()
        .w_full()
        .gap(6.0)
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(el().size(7.0, 7.0).radius(3.5).fill(network_color(lk, net)))
                .child(
                    text(format!(
                        "{} · {}",
                        def.map_or("—", |f| f.label),
                        net.label()
                    ))
                    .font(look::eyebrow())
                    .color(lk.faint),
                ),
        )
        .child(
            row()
                .w_full()
                .items_center()
                .child(text(code.to_string()).font(sans(27.0, 680.0)).color(lk.ink))
                .child(el().grow(1.0))
                .child(pill(look::state_label(state), lk.state(state))),
        )
        .child(text(subtype).font(sans(12.5, 450.0)).color(lk.muted))
}

fn actions(lk: &Look) -> El {
    row()
        .w_full()
        .gap(8.0)
        .pt(2.0)
        .child(action_key(lk, "Aprobar", &look::CHECK, true))
        .child(action_key(lk, "Observar", &look::FLAG, false))
}

fn node_body(n: &Node, _p: &Project, lk: &Look) -> Vec<El> {
    vec![
        title_block(&n.code, &n.family, &n.ty, n.estado, lk),
        actions(lk),
        section("Geometría", lk),
        col()
            .w_full()
            .child(value_row("Este (E)", (format!("{:.3}", n.pos.x), "m"), lk))
            .child(rule(lk))
            .child(value_row("Norte (N)", (format!("{:.3}", n.pos.y), "m"), lk))
            .child(rule(lk))
            .child(value_row("Cota terreno", metres(n.cota_terreno(), 3), lk))
            .child(rule(lk))
            .child(value_row("Cota tapa", metres(n.cota_tapa(), 3), lk))
            .child(rule(lk))
            .child(value_row("Cota solera", metres(n.cota_solera(), 3), lk))
            .child(rule(lk))
            .child(value_row("Altura", metres(n.altura_dato(), 2), lk))
            .child(rule(lk))
            .child(value_row(
                "Diámetro interior",
                metres(n.inner_diameter_m(), 2),
                lk,
            )),
    ]
}

fn link_body(l: &Link, p: &Project, lk: &Look) -> Vec<El> {
    let code_of = |id| {
        p.node(id)
            .map_or_else(|| SIN_DATO.to_string(), |n| n.code.clone())
    };
    vec![
        title_block(&l.code, &l.family, &l.ty, l.estado, lk),
        actions(lk),
        section("Geometría", lk),
        col()
            .w_full()
            .child(value_row("Desde", (code_of(l.from), ""), lk))
            .child(rule(lk))
            .child(value_row("Hasta", (code_of(l.to), ""), lk))
            .child(rule(lk))
            .child(value_row(
                "Diámetro nominal",
                l.dn()
                    .map_or((SIN_DATO.to_string(), ""), |d| (format!("DN {d}"), "")),
                lk,
            ))
            .child(rule(lk))
            .child(value_row(
                "Solera inicio",
                metres(l.cota_solera_inicio, 3),
                lk,
            ))
            .child(rule(lk))
            .child(value_row("Solera fin", metres(l.cota_solera_fin, 3), lk)),
    ]
}

fn finding_card(h: &Hallazgo, lk: &Look) -> El {
    let c = finding_color(lk, h);
    let fig = |v: Option<f64>| v.map_or(SIN_DATO.to_string(), |x| format!("{x:.2} {}", h.unidad));
    let figure = |label: &str, value: String, ink: Color| {
        col()
            .grow(1.0)
            .gap(2.0)
            .child(
                text(label.to_string())
                    .font(sans(11.0, 500.0))
                    .color(lk.muted),
            )
            .child(text(value).font(look::figures(16.0, 640.0)).color(ink))
    };
    col()
        .key("hallazgo")
        .w_full()
        .padding(12.0)
        .gap(8.0)
        .radius(12.0)
        .fill(c.alpha(0.11))
        .border(1.0, c.alpha(0.40))
        .child(
            row()
                .gap(7.0)
                .items_center()
                .child(icon(&look::WARN, 14.0).color(c))
                .child(
                    text("Hallazgo de validación")
                        .font(sans(12.5, 640.0))
                        .color(c),
                ),
        )
        .child(
            text(h.mensaje.clone())
                .font(sans(12.0, 450.0))
                .color(lk.ink)
                .wrap(),
        )
        .child(
            row()
                .w_full()
                .gap(10.0)
                .child(figure("Medido", fig(h.medido), c))
                .child(figure("Umbral", fig(h.umbral), lk.ink)),
        )
        .child(
            text(format!("regla {} · redes validar", h.regla))
                .font(look::mono(10.5, 500.0))
                .color(lk.muted),
        )
}

/// Where the numbers come from: the project's sources and the object's own data with theirs.
fn provenance(p: &Project, code: &str, lk: &Look) -> Vec<El> {
    let mut rows = col().w_full().gap(8.0);
    for f in &p.fuentes {
        rows = rows.child(
            col()
                .gap(1.0)
                .child(
                    text(f.archivo.clone())
                        .font(look::mono(11.0, 500.0))
                        .color(lk.ink)
                        .truncate(),
                )
                .child(
                    text(format!("{} · {} · {}", f.app, f.formato, f.importado_en))
                        .font(sans(11.0, 450.0))
                        .color(lk.faint),
                ),
        );
    }
    let datos = p
        .node_by_code(code)
        .map(|n| (&n.datos, &n.sin_dato))
        .or_else(|| p.link_by_code(code).map(|l| (&l.datos, &l.sin_dato)));
    if let Some((datos, missing)) = datos {
        for (k, d) in datos.iter().take(1) {
            rows = rows.child(
                text(format!("{k}: {:.2} {} · {}", d.valor, d.unidad, d.fuente))
                    .font(sans(11.0, 450.0))
                    .color(lk.muted)
                    .wrap(),
            );
        }
        if !missing.is_empty() {
            rows = rows.child(
                text(format!("Sin dato en el origen: {}", missing.join(", ")))
                    .font(sans(11.0, 500.0))
                    .color(lk.pending)
                    .wrap(),
            );
        }
    }
    vec![section("Procedencia", lk), rows]
}
