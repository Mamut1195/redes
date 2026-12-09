//! The left side of the window (F18-14), as the approved redesign draws it: the brand and the
//! review state of the project, its name and CRS, the search (`Ctrl K`), the review card with its
//! progress and its three counts, the layers with how much each holds, and the network tree in
//! the room left below (F18-15).

use redes_core::api::escena::{NetworkLayer, ReviewFilter};
use redes_core::api::{EstadoObjeto, EstadoProyecto, SIN_DATO};
use rune::{Color, El, Shadow, col, el, row, text};
use rune_kit::Kit;

use crate::look::{self, Look};
use crate::{State, network_colour, network_counts, network_key, network_on};

pub(crate) const SIDEBAR_W: f32 = 296.0;

pub(crate) fn sidebar(s: &State, kit: &Kit, layer: &mut Vec<El>) -> El {
    let lk = look::now();
    col()
        .key("barra-lateral")
        .w(SIDEBAR_W)
        .h_full()
        .pt(18.0)
        .pb(12.0)
        .pl(16.0)
        .pr(14.0)
        .gap(14.0)
        .fill(lk.page)
        .child(brand(s, &lk))
        .child(crate::search::search_box(s, kit, layer))
        .child(review_card(s, &lk))
        .child(layers(s, &lk))
        .child(crate::network_tree::section(s, kit))
}

fn project_state_label(state: EstadoProyecto) -> &'static str {
    match state {
        EstadoProyecto::Importado => "Importado",
        EstadoProyecto::EnRevision => "En revisión",
        EstadoProyecto::Aprobado => "Aprobado",
    }
}

fn project_state_colour(lk: &Look, state: EstadoProyecto) -> Color {
    match state {
        EstadoProyecto::Aprobado => lk.approved,
        _ => lk.pending,
    }
}

fn brand(s: &State, lk: &Look) -> El {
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
        .child(el().size(12.0, 12.0).radius(6.0).border(2.0, lk.accent_ink));
    let state = s.project.estado;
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
                        .child(text("Redes").font(look::sans(15.5, 650.0)).color(lk.ink))
                        .child(
                            text("Revisión 3D")
                                .font(look::sans(11.5, 450.0))
                                .color(lk.faint),
                        ),
                )
                .child(el().grow(1.0))
                .child(
                    pill(project_state_label(state), project_state_colour(lk, state))
                        .key("estado-proyecto"),
                ),
        )
        .child(
            col()
                .gap(2.0)
                .child(
                    text(s.project.name.clone())
                        .key("nombre-proyecto")
                        .font(look::sans(13.0, 560.0))
                        .color(lk.ink)
                        .truncate(),
                )
                .child(
                    text(format!(
                        "{} · cotas {}",
                        crate::crs_label(&s.project),
                        s.project.vertical_datum.label()
                    ))
                    .font(look::sans(11.5, 450.0))
                    .color(lk.faint)
                    .truncate(),
                ),
        )
}

pub(crate) fn pill(label: &str, c: Color) -> El {
    row()
        .h(22.0)
        .px(9.0)
        .gap(6.0)
        .items_center()
        .radius(11.0)
        .fill(c.alpha(0.14))
        .border(1.0, c.alpha(0.32))
        .child(el().size(6.0, 6.0).radius(3.0).fill(c))
        .child(
            text(label.to_string())
                .font(look::sans(11.0, 600.0))
                .color(c),
        )
}

fn eyebrow(label: &str, lk: &Look) -> El {
    text(label.to_uppercase())
        .font(look::eyebrow())
        .color(lk.faint)
}

/// The review: approved out of all, a bar of approved and observed, and the three counts; a count
/// pressed filters the view by its state, as the ribbon's filter does (F18-01).
fn review_card(s: &State, lk: &Look) -> El {
    let (pending, approved, observed) = s.project.revision_counts();
    let total = s.project.count();
    let share = |n: usize| {
        if total == 0 {
            0.0
        } else {
            n as f32 / total as f32
        }
    };
    let bar_w = SIDEBAR_W - 30.0 - 28.0;
    let bar = row()
        .key("revision-barra")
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
    col()
        .key("revision")
        .w_full()
        .radius(14.0)
        .fill(lk.card)
        .border(1.0, lk.card_edge)
        .padding(14.0)
        .gap(11.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("Revisión").font(look::sans(13.0, 600.0)).color(lk.ink))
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
                .child(stat(s, lk, EstadoObjeto::Aprobado, approved, "Aprobados"))
                .child(stat(s, lk, EstadoObjeto::Pendiente, pending, "Pendientes"))
                .child(stat(s, lk, EstadoObjeto::Observado, observed, "Observados")),
        )
}

fn stat(s: &State, lk: &Look, state: EstadoObjeto, n: usize, label: &str) -> El {
    let c = lk.state(state);
    let on = s.layers.filter.state == Some(state);
    col()
        .key(format!("revision-{}", state.key()))
        .grow(1.0)
        .gap(3.0)
        .padding(3.0)
        .radius(8.0)
        .fill(if on { c.alpha(0.12) } else { c.alpha(0.0) })
        .cursor(rune::Cursor::Pointer)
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
                        .font(look::sans(11.0, 500.0))
                        .color(lk.muted),
                ),
        )
        .on_press(move |s: &mut State| s.toggle_state_filter(state))
}

fn terrain_points(s: &State) -> Option<usize> {
    let t = s.project.terrain.as_ref()?;
    Some(match &t.survey {
        Some(survey) => survey.points.len() + survey.grid.as_ref().map_or(0, |g| g.nodes_used),
        None => t.points.len(),
    })
}

/// One layer: its colour, its name, how much it holds and an eye that shows whether it is on.
fn layer_row(key: &'static str, swatch: Color, label: &str, count: String, on: bool) -> El {
    let lk = look::now();
    let ink = if on { lk.ink } else { lk.faint };
    row()
        .key(key)
        .w_full()
        .h(28.0)
        .px(8.0)
        .gap(9.0)
        .items_center()
        .radius(8.0)
        .cursor(rune::Cursor::Pointer)
        .child(
            el().size(10.0, 10.0)
                .radius(3.0)
                .fill(if on { swatch } else { swatch.alpha(0.3) }),
        )
        .child(
            text(label.to_string())
                .font(look::sans(12.5, 500.0))
                .color(ink),
        )
        .child(el().grow(1.0))
        .child(
            text(count)
                .key(format!("{key}-cuenta"))
                .font(look::figures(12.0, 500.0))
                .color(lk.faint),
        )
        .child(eye(on, &lk))
}

/// The eye of a layer: open while it shows, struck through while it does not.
fn eye(on: bool, lk: &Look) -> El {
    let c = if on { lk.muted } else { lk.faint };
    let mut eye = el()
        .size(16.0, 10.0)
        .radius(5.0)
        .border(1.4, c)
        .center()
        .child(el().size(4.0, 4.0).radius(2.0).fill(c));
    if !on {
        eye = eye.child(el().absolute(-1.0, 4.0).w(18.0).h(1.4).fill(c));
    }
    eye
}

fn layers(s: &State, lk: &Look) -> El {
    let counts = network_counts(&s.project);
    let mut list = col().w_full().gap(2.0).child(
        row()
            .w_full()
            .pb(4.0)
            .items_center()
            .child(eyebrow("Capas", lk)),
    );
    for network in [
        NetworkLayer::Water,
        NetworkLayer::Sewer,
        NetworkLayer::Shared,
    ] {
        list = list.child(
            layer_row(
                network_key(network),
                network_colour(network),
                network.label(),
                counts[network as usize].to_string(),
                network_on(s.layers, network),
            )
            .on_press(move |s: &mut State| s.toggle_network(network)),
        );
    }
    list.child(
        layer_row(
            "capa-terreno",
            lk.faint,
            "Terreno",
            terrain_points(s).map_or(SIN_DATO.to_string(), |n| format!("{n} pts")),
            s.layers.terreno,
        )
        .on_press(|s: &mut State| {
            s.layers.terreno = !s.layers.terreno;
            s.rebuild();
        }),
    )
}

impl State {
    /// Keeps only the objects in `state`, or every state when it is the filter already (F18-01).
    pub(crate) fn toggle_state_filter(&mut self, state: EstadoObjeto) {
        let state = (self.layers.filter.state != Some(state)).then_some(state);
        self.set_filter(ReviewFilter {
            state,
            ..self.layers.filter
        })
    }
}
