//! The ribbon (F18-14, D84): every action of the window by what one wants to do, in tabs across
//! the top of the main panel as Office and Civil 3D do. Each button calls the same function as any
//! other place that offers the action (the inspector, the panel's header, a key); none has logic
//! of its own.
//!
//! - **Revisión**: approve, observe and reopen the selection, approve the project, the filter by
//!   state and family, and the validation.
//! - **Vista**: the camera, the inspection modes, the layers of nodes and buildings, the theme and
//!   the drawing's performance.
//! - **Terreno**: surfaces, shading, ramp, orthophoto, contours, density, smoothing and the works
//!   window.
//! - **Proyecto**: save, undo and redo, reimport, the record and the exports.
//!
//! Pressing the open tab folds the ribbon away, and pressing a tab opens it again.
//!
//! The ribbon is as tall on every tab (F18-14d, F18-14e): what does not fit in two rows of a
//! group drops from a «⌄» under it, as Civil 3D's ribbon does, so the view below never changes
//! height with the tab.

use rune::{El, Tx, col, el, icon, row, text};
use rune_kit::{Kit, Placement, Popover};

use crate::look::{self, pal};
use crate::project_actions::Output;
use crate::{State, chip, section_view};

/// The tab strip's height.
pub(crate) const STRIP_H: f32 = 36.0;
/// The open tab's height: two rows of buttons and the groups' captions.
pub(crate) const PANEL_H: f32 = 94.0;

/// From this window height (points) the ribbon opens with the window: lower, it opens folded.
pub(crate) const ROOMY_WINDOW_H: f32 = 900.0;

/// What the ribbon takes from the height of the main frame, open or folded, with its rule.
pub(crate) fn height(open: bool) -> f32 {
    STRIP_H + if open { PANEL_H } else { 0.0 } + 1.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Tab {
    Review,
    View,
    Terrain,
    Project,
}

impl Tab {
    pub(crate) const ALL: [Tab; 4] = [Tab::Review, Tab::View, Tab::Terrain, Tab::Project];

    pub(crate) fn label(self) -> &'static str {
        match self {
            Tab::Review => "Revisión",
            Tab::View => "Vista",
            Tab::Terrain => "Terreno",
            Tab::Project => "Proyecto",
        }
    }

    pub(crate) fn key(self) -> &'static str {
        match self {
            Tab::Review => "pestana-revision",
            Tab::View => "pestana-vista",
            Tab::Terrain => "pestana-terreno",
            Tab::Project => "pestana-proyecto",
        }
    }
}

/// Which tab is open, whether the ribbon shows it or is folded, and which group's «⌄» is down.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Ribbon {
    pub(crate) tab: Tab,
    pub(crate) open: bool,
    pub(crate) dropped: Option<&'static str>,
}

impl Default for Ribbon {
    fn default() -> Ribbon {
        Ribbon::showing(Tab::Review)
    }
}

impl Ribbon {
    pub(crate) fn showing(tab: Tab) -> Ribbon {
        Ribbon {
            tab,
            open: true,
            dropped: None,
        }
    }

    /// The ribbon a window `window_h` points tall opens with (F18-18b, D88 g): folded to its tabs
    /// in a window lower than [`ROOMY_WINDOW_H`], as the 1280 × 800 one a launch opens, so the
    /// view keeps the height the review needs; a tab opens it. `--cinta-abierta` and
    /// `--cinta-plegada` choose for a capture.
    pub(crate) fn at_launch(args: &[String], window_h: f32) -> Ribbon {
        let mut ribbon = Ribbon::from_args(args);
        let asked_open = args.iter().any(|a| a == "--cinta-abierta");
        if !asked_open && window_h < ROOMY_WINDOW_H {
            ribbon.open = false;
        }
        ribbon
    }

    /// `--pestana revision|vista|terreno|proyecto` opens that tab for a capture, and
    /// `--cinta-plegada` folds the ribbon.
    pub(crate) fn from_args(args: &[String]) -> Ribbon {
        let named = args
            .iter()
            .position(|a| a == "--pestana")
            .and_then(|at| args.get(at + 1))
            .and_then(|name| {
                Tab::ALL
                    .into_iter()
                    .find(|t| t.key().strip_prefix("pestana-") == Some(name.as_str()))
            });
        Ribbon {
            open: !args.iter().any(|a| a == "--cinta-plegada"),
            ..Ribbon::showing(named.unwrap_or(Tab::Review))
        }
    }
}

/// Every «⌄» of the ribbon, by the tab it is on: what drops from each is in its group.
#[cfg(test)]
pub(crate) const DROPS: &[(Tab, &str)] = &[
    (Tab::Review, "cinta-hallazgos"),
    (Tab::View, "cinta-rendimiento"),
    (Tab::Terrain, "cinta-superficies"),
    (Tab::Terrain, "cinta-luz"),
    (Tab::Terrain, "cinta-rampa"),
    (Tab::Terrain, "cinta-ortofoto"),
    (Tab::Terrain, "cinta-curvas"),
    (Tab::Terrain, "cinta-densidad"),
    (Tab::Terrain, "cinta-suavizado"),
    (Tab::Terrain, "cinta-obras"),
];

/// A «⌄» that drops `body` under it, titled `title`; `label` goes before the chevron when the
/// group has room for a word. One is down at a time; pressing outside or the cross folds it.
pub(crate) fn drop_down(
    s: &State,
    kit: &Kit,
    layer: &mut Vec<El>,
    key: &'static str,
    label: Option<&str>,
    title: &str,
    body: impl FnOnce() -> El,
) -> El {
    let down = s.ribbon.dropped == Some(key);
    let lk = look::now();
    let mut face = row().gap(4.0).items_center();
    if let Some(label) = label {
        face = face.child(
            text(label.to_string())
                .font(look::sans(12.0, 500.0))
                .color(if down { lk.ink } else { lk.muted }),
        );
    }
    let face = face.child(icon(kit.glyph.chevron_down, 13.0).color(lk.muted));
    let trigger = chip_around(face, down)
        .key(key)
        .help(title.to_string())
        .on_press(move |s: &mut State| s.toggle_drop(key));
    let mut panel = Popover::new(format!("{key}-panel"))
        .trigger(trigger)
        .title(title.to_string())
        .open(down)
        .placement(Placement::BottomStart)
        .on_close(|s: &mut State| s.ribbon.dropped = None);
    if down {
        panel = panel.child(body());
    }
    panel.build(kit, layer)
}

/// A chip whose face is any element (`chip` takes a word).
fn chip_around(face: El, on: bool) -> El {
    let lk = look::now();
    el().padding(5.0)
        .radius(6.0)
        .fill(if on { lk.accent.alpha(0.16) } else { lk.card })
        .border(
            1.0,
            if on {
                lk.accent.alpha(0.45)
            } else {
                lk.card_edge
            },
        )
        .cursor(rune::Cursor::Pointer)
        .child(face)
}

/// What a button does when pressed.
#[derive(Clone, Copy)]
pub(crate) enum Run {
    Plain(fn(&mut State)),
    /// Asks something of the system first: which delivery to read.
    Asking(fn(&mut State, &mut Tx)),
    /// Asks where to write `Output` and writes it, as its CLI command does.
    Write(Output),
}

/// What a button says: fixed, or what the state makes it say.
#[derive(Clone, Copy)]
pub(crate) enum Label {
    Fixed(&'static str),
    Live(fn(&State) -> String),
}

impl Label {
    pub(crate) fn text(self, s: &State) -> String {
        match self {
            Label::Fixed(t) => t.to_string(),
            Label::Live(f) => f(s),
        }
    }
}

/// One button of the ribbon.
pub(crate) struct Action {
    pub(crate) key: &'static str,
    pub(crate) tab: Tab,
    pub(crate) group: &'static str,
    pub(crate) label: Label,
    /// Lit while its mode is on or its choice is the current one.
    pub(crate) lit: fn(&State) -> bool,
    pub(crate) run: Run,
}

fn off(_: &State) -> bool {
    false
}

/// A direction the camera looks from: azimuth and elevation in degrees. Azimuth −90° looks from
/// the south, so north is up and east to the right.
type Direction = (f32, f32);

const PLAN: Direction = (-90.0, 88.0);
const ISO: Direction = (-55.0, 32.0);
const PROFILE: Direction = (-90.0, 4.0);

fn look_from(s: &mut State, (azimuth, elevation): Direction) {
    s.cam.azimuth = azimuth;
    s.cam.elevation = elevation;
    s.rebuild();
}

/// Whether the camera looks from `direction` (the key that put it there stays lit until the
/// user orbits away).
fn looks_from(s: &State, (azimuth, elevation): Direction) -> bool {
    let turn = (s.cam.azimuth - azimuth).rem_euclid(360.0);
    turn.min(360.0 - turn) < 0.5 && (s.cam.elevation - elevation).abs() < 0.5
}

pub(crate) fn plan_view(s: &mut State) {
    look_from(s, PLAN);
}

pub(crate) fn iso_view(s: &mut State) {
    look_from(s, ISO);
}

pub(crate) fn profile_view(s: &mut State) {
    look_from(s, PROFILE);
}

/// Approve, observe or reopen what is selected, as the inspector's buttons do.
fn on_selection(s: &mut State, act: fn(&mut State, &str)) {
    match s.sel.clone() {
        Some(code) => act(s, &code),
        None => s.aviso = Some("Selecciona un objeto para revisarlo".into()),
    }
}

fn selection_state(s: &State) -> Option<redes_core::api::EstadoObjeto> {
    let code = s.sel.as_deref()?;
    s.project
        .node_by_code(code)
        .map(|n| n.estado)
        .or_else(|| s.project.link_by_code(code).map(|l| l.estado))
}

fn output_action(output: Output, group: &'static str) -> Action {
    Action {
        key: output.key(),
        tab: Tab::Project,
        group,
        label: Label::Fixed(output.label()),
        lit: off,
        run: Run::Write(output),
    }
}

/// Every button of the ribbon, tab by tab and group by group, in the order they are drawn.
pub(crate) fn actions() -> Vec<Action> {
    let mut all = review_actions();
    all.extend(camera_actions());
    all.extend(inspection_actions());
    all.extend(layer_and_theme_actions());
    all.extend(file_actions());
    all.push(output_action(Output::ActaHtml, "Acta"));
    all.push(output_action(Output::ActaCsv, "Acta"));
    all.extend(Output::EXPORTS.map(|o| output_action(o, "Exportar")));
    all
}

/// «Revisión»: the selection, the project and the validation.
fn review_actions() -> Vec<Action> {
    vec![
        Action {
            key: "cinta-aprobar",
            tab: Tab::Review,
            group: "Objeto",
            label: Label::Fixed("Aprobar"),
            lit: |s| selection_state(s) == Some(redes_core::api::EstadoObjeto::Aprobado),
            run: Run::Plain(|s| on_selection(s, |s, c| s.aprobar(c))),
        },
        Action {
            key: "cinta-observar",
            tab: Tab::Review,
            group: "Objeto",
            label: Label::Fixed("Observar"),
            lit: |s| selection_state(s) == Some(redes_core::api::EstadoObjeto::Observado),
            run: Run::Plain(|s| on_selection(s, |s, c| s.observar(c))),
        },
        Action {
            key: "cinta-reabrir",
            tab: Tab::Review,
            group: "Objeto",
            label: Label::Fixed("Reabrir"),
            lit: off,
            run: Run::Plain(|s| on_selection(s, |s, c| s.reopen(c))),
        },
        Action {
            key: "btn-aprobar-proyecto",
            tab: Tab::Review,
            group: "Proyecto",
            label: Label::Fixed("Aprobar proyecto"),
            lit: |s| s.project.estado == redes_core::api::EstadoProyecto::Aprobado,
            run: Run::Plain(|s| s.approve_project()),
        },
        Action {
            key: "btn-validar",
            tab: Tab::Review,
            group: "Validación",
            label: Label::Fixed("Validar"),
            lit: off,
            run: Run::Plain(|s| s.validar()),
        },
    ]
}

/// «Vista» › «Cámara».
fn camera_actions() -> Vec<Action> {
    vec![
        Action {
            key: "btn-planta",
            tab: Tab::View,
            group: "Cámara",
            label: Label::Fixed("Planta"),
            lit: |s| looks_from(s, PLAN),
            run: Run::Plain(plan_view),
        },
        Action {
            key: "btn-iso",
            tab: Tab::View,
            group: "Cámara",
            label: Label::Fixed("Isométrica"),
            lit: |s| looks_from(s, ISO),
            run: Run::Plain(iso_view),
        },
        Action {
            key: "btn-vista-perfil",
            tab: Tab::View,
            group: "Cámara",
            label: Label::Fixed("Perfil"),
            lit: |s| looks_from(s, PROFILE),
            run: Run::Plain(profile_view),
        },
        Action {
            key: "btn-encuadrar",
            tab: Tab::View,
            group: "Cámara",
            label: Label::Fixed("Encuadrar"),
            lit: off,
            run: Run::Plain(|s| s.frame_shown()),
        },
        Action {
            key: "btn-foco",
            tab: Tab::View,
            group: "Cámara",
            label: Label::Fixed("Foco"),
            lit: |s| s.opts.foco.is_some(),
            run: Run::Plain(|s| s.enfocar()),
        },
    ]
}

/// «Vista» › «Inspección»: the modes that look inside.
fn inspection_actions() -> Vec<Action> {
    vec![
        Action {
            key: "btn-corte",
            tab: Tab::View,
            group: "Inspección",
            label: Label::Fixed("Corte"),
            lit: |s| s.opts.section.is_some(),
            run: Run::Plain(|s| s.toggle_section()),
        },
        Action {
            key: "btn-corte-girar",
            tab: Tab::View,
            group: "Inspección",
            label: Label::Fixed("Girar corte"),
            lit: off,
            run: Run::Plain(|s| s.turn_section(section_view::TURN_STEP_DEG)),
        },
        Action {
            key: "btn-exageracion",
            tab: Tab::View,
            group: "Inspección",
            label: Label::Live(|s| {
                format!(
                    "Vertical {}",
                    section_view::exaggeration_text(s.cam.z_scale)
                )
            }),
            lit: off,
            run: Run::Plain(|s| s.cycle_exaggeration()),
        },
        Action {
            key: "btn-rayos-x",
            tab: Tab::View,
            group: "Inspección",
            label: Label::Fixed("Rayos X"),
            lit: |s| s.opts.rayos_x,
            run: Run::Plain(|s| s.alternar_rayos_x()),
        },
        Action {
            key: "btn-explosion",
            tab: Tab::View,
            group: "Inspección",
            label: Label::Fixed("Explosión"),
            lit: |s| s.opts.explosion > 0.0,
            run: Run::Plain(|s| s.alternar_explosion()),
        },
        Action {
            key: "btn-salir",
            tab: Tab::View,
            group: "Inspección",
            label: Label::Fixed("Salir del modo"),
            lit: off,
            run: Run::Plain(|s| s.salir_modo()),
        },
    ]
}

/// «Vista» › «Capas» and «Tema».
fn layer_and_theme_actions() -> Vec<Action> {
    vec![
        Action {
            key: "btn-nodos",
            tab: Tab::View,
            group: "Capas",
            label: Label::Fixed("Nodos"),
            lit: |s| s.layers.nodos,
            run: Run::Plain(|s| {
                s.layers.nodos = !s.layers.nodos;
                s.rebuild();
            }),
        },
        Action {
            key: "btn-edificios",
            tab: Tab::View,
            group: "Capas",
            label: Label::Fixed("Edificios"),
            lit: |s| s.layers.edificios,
            run: Run::Plain(|s| {
                s.layers.edificios = !s.layers.edificios;
                s.rebuild();
            }),
        },
        Action {
            key: crate::selection_glow::HALO_BUTTON_KEY,
            tab: Tab::View,
            group: "Capas",
            label: Label::Fixed("Halo"),
            lit: |s| s.halo,
            run: Run::Plain(crate::preferences::toggle_halo),
        },
        Action {
            key: "btn-tema-oscuro",
            tab: Tab::View,
            group: "Tema",
            label: Label::Fixed(look::Theme::Dark.label()),
            lit: |_| look::now().theme == look::Theme::Dark,
            run: Run::Plain(|s| s.choose_theme(look::Theme::Dark)),
        },
        Action {
            key: "btn-tema-claro",
            tab: Tab::View,
            group: "Tema",
            label: Label::Fixed(look::Theme::Light.label()),
            lit: |_| look::now().theme == look::Theme::Light,
            run: Run::Plain(|s| s.choose_theme(look::Theme::Light)),
        },
    ]
}

/// «Proyecto»: the file and the delivery; the record and the exports follow.
fn file_actions() -> Vec<Action> {
    vec![
        Action {
            key: "btn-guardar",
            tab: Tab::Project,
            group: "Archivo",
            label: Label::Live(|s| crate::save_label(s).into()),
            lit: |s| s.dirty,
            run: Run::Plain(|s| s.save()),
        },
        Action {
            key: "btn-deshacer",
            tab: Tab::Project,
            group: "Archivo",
            label: Label::Fixed("Deshacer"),
            lit: off,
            run: Run::Plain(|s| s.deshacer()),
        },
        Action {
            key: "btn-rehacer",
            tab: Tab::Project,
            group: "Archivo",
            label: Label::Fixed("Rehacer"),
            lit: off,
            run: Run::Plain(|s| s.rehacer()),
        },
        Action {
            key: "btn-reimportar",
            tab: Tab::Project,
            group: "Entrega",
            label: Label::Fixed("Reimportar…"),
            lit: off,
            run: Run::Asking(|s, tx| s.ask_delivery(tx)),
        },
    ]
}

/// The groups of a tab made of more than buttons: the filter, the validation's findings, the
/// terrain, the performance, and the retry of a reimport refused for its removals.
pub(crate) type Rich = fn(&State, &Kit, &mut Vec<El>) -> Option<El>;

fn rich_groups(tab: Tab) -> Vec<(&'static str, Rich)> {
    match tab {
        Tab::Review => vec![
            ("Validación", |s, kit, layer| {
                Some(crate::validacion::ribbon_group(s, kit, layer))
            }),
            ("Filtro", |s, kit, layer| Some(filter_group(s, kit, layer))),
        ],
        Tab::View => vec![("Rendimiento", |s, kit, layer| {
            Some(crate::performance_group(s, kit, layer))
        })],
        Tab::Terrain => crate::terrain_groups(),
        Tab::Project => vec![("Entrega", |s, _, _| reimport_with_removals(s))],
    }
}

/// How wide a group's row of buttons runs before it wraps to the second: the narrow ones stack
/// their two choices so every tab fits a window of 1280 points (F18-14b).
fn line_width(group: &str) -> f32 {
    match group {
        // «Capas» holds three: «Nodos» and «Edificios» on a row, «Halo» below (B4).
        "Capas" => 120.0,
        "Tema" => 96.0,
        "Objeto" | "Archivo" => 220.0,
        "Cámara" => 236.0,
        "Inspección" => 290.0,
        _ => 330.0,
    }
}

/// The groups whose buttons each turn something on or off: lit is not enough there, so they say
/// on or off to assistive technology too (VR-08: «Halo» says its state).
fn says_on_or_off(group: &str) -> bool {
    group == "Capas"
}

fn filter_group(s: &State, kit: &Kit, layer: &mut Vec<El>) -> El {
    use redes_core::api::EstadoObjeto as E;
    let (pend, ok, obs) = s.project.revision_counts();
    let lk = look::now();
    row()
        .gap(6.0)
        .max_w(line_width("Filtro"))
        .flex_wrap()
        .items_center()
        .child(crate::search::state_filter_row(
            s,
            E::Aprobado,
            ok,
            lk.approved,
            "aprobados",
        ))
        .child(crate::search::state_filter_row(
            s,
            E::Pendiente,
            pend,
            lk.pending,
            "pendientes",
        ))
        .child(crate::search::state_filter_row(
            s,
            E::Observado,
            obs,
            lk.observed,
            "observados",
        ))
        .child(crate::search::family_picker(s, kit, layer))
}

fn reimport_with_removals(s: &State) -> Option<El> {
    let path = s.actions.refused_reimport.clone()?;
    Some(
        chip("Reimportar aceptando bajas", false)
            .key("btn-reimportar-bajas")
            .on_press(move |s: &mut State| s.reimport(&path, true)),
    )
}

fn press(action: &Action) -> impl Fn(&mut State, &mut Tx) + 'static {
    let run = action.run;
    move |s: &mut State, tx: &mut Tx| match run {
        Run::Plain(f) => f(s),
        Run::Asking(f) => f(s, tx),
        Run::Write(output) => s.ask_where(output, tx),
    }
}

fn tab_strip(s: &State) -> El {
    let lk = look::now();
    let mut strip = row().w_full().h(STRIP_H).gap(2.0).items_end().px(14.0);
    for tab in Tab::ALL {
        let chosen = s.ribbon.tab == tab;
        let shown = chosen && s.ribbon.open;
        strip = strip.child(
            el().key(tab.key())
                .px(14.0)
                .py(7.0)
                .corners([8.0, 8.0, 0.0, 0.0])
                .fill(if shown { lk.card } else { lk.panel })
                .cursor(rune::Cursor::Pointer)
                .child(
                    col()
                        .gap(5.0)
                        .items_center()
                        .child(
                            text(tab.label())
                                .font(look::sans(12.5, if chosen { 620.0 } else { 520.0 }))
                                .color(if chosen { lk.ink } else { lk.muted }),
                        )
                        .child(el().w(22.0).h(2.0).radius(1.0).fill(if chosen {
                            lk.accent
                        } else {
                            lk.accent.alpha(0.0)
                        })),
                )
                .on_press(move |s: &mut State| s.choose_tab(tab)),
        );
    }
    strip
}

/// A group: its body on top, its caption at the foot, as the captions of a ribbon line up.
fn group(caption: &'static str, body: El) -> El {
    col()
        .key(format!("grupo-{caption}"))
        .h_full()
        .px(10.0)
        .gap(4.0)
        .child(body)
        .child(el().grow(1.0))
        .child(
            text(caption)
                .font(look::sans(10.5, 520.0))
                .color(pal::muted()),
        )
}

fn rule() -> El {
    el().w(1.0).h_full().fill(look::now().rule)
}

/// The open tab's groups: its buttons, then what each rich group draws, in rows that wrap.
fn tab_panel(s: &State, kit: &Kit, layer: &mut Vec<El>) -> El {
    let tab = s.ribbon.tab;
    let all = actions();
    let mut groups: Vec<(&'static str, Vec<&Action>)> = Vec::new();
    for a in all.iter().filter(|a| a.tab == tab) {
        match groups.iter_mut().find(|(g, _)| *g == a.group) {
            Some((_, list)) => list.push(a),
            None => groups.push((a.group, vec![a])),
        }
    }
    let rich = rich_groups(tab);
    let mut panel = row()
        .key("cinta-panel")
        .w_full()
        .h(PANEL_H)
        .py(8.0)
        .px(6.0)
        .gap(2.0)
        .items_start()
        .scroll_x()
        .fill(look::now().card);
    let mut first = true;
    for (name, buttons) in &groups {
        let mut line = row()
            .gap(4.0)
            .max_w(line_width(name))
            .flex_wrap()
            .items_center();
        for a in buttons {
            let lit = (a.lit)(s);
            let mut button = chip(&a.label.text(s), lit).key(a.key).on_press_tx(press(a));
            if says_on_or_off(name) {
                button = button.checked(lit);
            }
            line = line.child(button);
        }
        let extra = rich
            .iter()
            .filter(|(g, _)| g == name)
            .filter_map(|(_, draw)| draw(s, kit, layer));
        let body = line.children(extra);
        if !first {
            panel = panel.child(rule());
        }
        first = false;
        panel = panel.child(group(name, body));
    }
    for (name, draw) in &rich {
        if groups.iter().any(|(g, _)| g == name) {
            continue;
        }
        let Some(body) = draw(s, kit, layer) else {
            continue;
        };
        if !first {
            panel = panel.child(rule());
        }
        first = false;
        panel = panel.child(group(name, body));
    }
    panel
}

/// The ribbon: the tab strip and, unless folded, the open tab.
pub(crate) fn ribbon(s: &State, kit: &Kit, layer: &mut Vec<El>) -> El {
    let lk = look::now();
    let mut ribbon = col()
        .key("cinta")
        .w_full()
        .fill(lk.panel)
        .child(tab_strip(s));
    if s.ribbon.open {
        ribbon = ribbon.child(tab_panel(s, kit, layer));
    }
    ribbon.child(el().w_full().h(1.0).fill(lk.rule))
}

/// The keys of the glass bar over the view (F18-16), as the prototype has them: the camera's three
/// directions, then the four ways to look inside. Each is the ribbon's button of that key, drawn
/// as a key: the bar has no action of its own.
pub(crate) const GLASS_KEYS: [&str; 7] = [
    "btn-planta",
    "btn-iso",
    "btn-vista-perfil",
    "btn-foco",
    "btn-corte",
    "btn-rayos-x",
    "btn-explosion",
];
/// How many of [`GLASS_KEYS`] move the camera; the bar parts them from the modes.
const GLASS_CAMERA_KEYS: usize = 3;

/// The key of the glass bar that does what the ribbon's `action_key` does.
pub(crate) fn glass_key(action_key: &str) -> String {
    format!("vidrio-{action_key}")
}

/// One key of the bar: raised, lit in the accent while its view or mode is the current one.
fn glass_button(s: &State, action: &Action) -> El {
    let lk = look::now();
    let lit = (action.lit)(s);
    el().key(glass_key(action.key))
        .h(crate::view_room::GLASS_KEY_H)
        .px(12.0)
        .center()
        .radius(8.0)
        .fill(if lit { lk.accent } else { lk.key_top })
        .border(1.0, if lit { lk.accent_deep } else { lk.key_edge })
        .box_shadow(rune::Shadow {
            y: 2.0,
            blur: 0.0,
            color: rune::Color::BLACK.alpha(0.35),
            ..rune::Shadow::default()
        })
        .cursor(rune::Cursor::Pointer)
        .child(
            text(action.label.text(s))
                .font(look::sans(12.5, 580.0))
                .color(if lit { lk.accent_ink } else { lk.ink }),
        )
        .on_press_tx(press(action))
}

/// The frosted bar of keys over the top left of the view (F18-16).
pub(crate) fn glass_bar(s: &State) -> El {
    let all = actions();
    let keys = GLASS_KEYS
        .iter()
        .filter_map(|key| all.iter().find(|a| a.key == *key));
    let mut bar = row()
        .key("barra-vidrio")
        .pin(
            Some(crate::view_room::GLASS_INSET),
            Some(crate::view_room::GLASS_INSET),
            None,
            None,
        )
        .padding(crate::view_room::GLASS_PADDING)
        .gap(6.0)
        .items_center()
        .radius(12.0)
        .fill(rune::Color::BLACK.alpha(0.38))
        .border(1.0, rune::Color::WHITE.alpha(0.08))
        .backdrop_blur(12.0);
    for (i, action) in keys.enumerate() {
        if i == GLASS_CAMERA_KEYS {
            bar = bar.child(el().w(1.0).h(20.0).fill(rune::Color::WHITE.alpha(0.12)));
        }
        bar = bar.child(glass_button(s, action));
    }
    bar
}

impl State {
    /// Opens `tab`; pressing the open one folds the ribbon, and pressing it again unfolds it.
    pub(crate) fn choose_tab(&mut self, tab: Tab) {
        if self.ribbon.tab == tab {
            self.ribbon.open = !self.ribbon.open;
            self.ribbon.dropped = None;
        } else {
            self.ribbon = Ribbon::showing(tab);
        }
    }

    /// Drops what is under the «⌄» `key`, or folds it back when it is down.
    pub(crate) fn toggle_drop(&mut self, key: &'static str) {
        self.ribbon.dropped = (self.ribbon.dropped != Some(key)).then_some(key);
    }
}

/// The tab whose ribbon holds `key`, if a ribbon button has it.
#[cfg(test)]
pub(crate) fn tab_of(key: &str) -> Option<Tab> {
    actions().into_iter().find(|a| a.key == key).map(|a| a.tab)
}

#[cfg(test)]
pub(crate) mod testing {
    //! Finding a control the ribbon may hold on a tab that is not open.

    use super::*;
    use rune::Runtime;

    fn click(rt: &mut Runtime<State>, key: &str) -> bool {
        let Some((x, y)) = rt.find(key) else {
            return false;
        };
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
        true
    }

    fn show(rt: &mut Runtime<State>, ribbon: Ribbon) {
        rt.state.ribbon = ribbon;
        rt.invalidate();
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
    }

    /// Opens tab after tab, then «⌄» after «⌄», until `key` is mounted, scrolls it into view (a
    /// narrow window scrolls the tab sideways) and returns where; the tab and the drop stay open.
    /// A drop left open by the last search is closed first: a click outside it only closes it.
    pub(crate) fn find(rt: &mut Runtime<State>, key: &str) -> Option<(f32, f32)> {
        if rt.state.ribbon.dropped.is_some() {
            let closed = Ribbon {
                dropped: None,
                ..rt.state.ribbon
            };
            show(rt, closed);
        }
        for tab in Tab::ALL {
            if rt.find(key).is_some() {
                break;
            }
            show(rt, Ribbon::showing(tab));
        }
        for &(tab, drop) in DROPS {
            if rt.find(key).is_some() {
                break;
            }
            show(
                rt,
                Ribbon {
                    dropped: Some(drop),
                    ..Ribbon::showing(tab)
                },
            );
        }
        rt.find(key)?;
        let wanted = key.to_string();
        rt.update(move |_, tx| tx.scroll_into_view(wanted));
        rt.frame(1.0 / 60.0);
        rt.frame(1.0);
        rt.find(key)
    }

    /// Presses the tab that holds `key`, as the user would, when it is not on screen; a control
    /// outside the list of buttons is looked for tab after tab.
    pub(crate) fn open_tab_holding(rt: &mut Runtime<State>, key: &str) {
        if rt.find(key).is_none()
            && let Some(tab) = tab_of(key)
        {
            click(rt, tab.key());
        }
        find(rt, key);
    }
}

#[cfg(test)]
mod tests {
    use super::testing::find;
    use super::*;
    use redes_core::api::{self, Comando};
    use rune::{Env, Runtime};

    fn runtime(st: State) -> Runtime<State> {
        let mut rt = Runtime::new(
            st,
            crate::view,
            (1280.0, 800.0),
            Env {
                system_dark: true,
                scale: 1.0,
            },
        );
        rt.frame(0.0);
        rt
    }

    /// The chain with the ribbon open, as a tab's press leaves it: a launch opens it folded.
    fn chain() -> State {
        let p = api::demos::cadena().unwrap();
        let mut st = State::open(p, None, None);
        st.ribbon.open = true;
        st
    }

    fn click(rt: &mut Runtime<State>, key: &str) {
        rt.frame(1.0);
        let (x, y) = rt.find(key).unwrap_or_else(|| panic!("{key} on screen"));
        rt.pointer_down(x, y);
        rt.pointer_up(x, y);
        rt.frame(1.0 / 60.0);
        rt.frame(1.0 / 60.0);
    }

    /// The controls the window had before the ribbon (F18-02 and earlier): the top bar, the
    /// «Proyecto», «Capas», «Cámaras», «Validación», «Terreno» and «Rendimiento» sections.
    const BEFORE_THE_RIBBON: &[&str] = &[
        "btn-guardar",
        "btn-encuadrar",
        "btn-planta",
        "btn-iso",
        "btn-vista-perfil",
        "btn-foco",
        "btn-corte",
        "btn-corte-girar",
        "btn-exageracion",
        "btn-rayos-x",
        "btn-explosion",
        "btn-salir",
        "btn-deshacer",
        "btn-rehacer",
        "btn-aprobar-proyecto",
        "btn-reimportar",
        "btn-acta-html",
        "btn-acta-csv",
        "btn-exportar-dxf",
        "btn-exportar-geojson",
        "btn-exportar-gltf",
        "btn-exportar-cantidades",
        "btn-exportar-planta",
        "btn-exportar-perfiles",
        "btn-validar",
        "btn-nodos",
        "btn-edificios",
        "filtro-aprobado",
        "filtro-pendiente",
        "filtro-observado",
        "capa-terreno",
        "capa-agua",
        "capa-alcantarillado",
        "capa-comunes",
        "buscar-abrir",
        "btn-sombreado",
        "luz-azimut-mas",
        "luz-altura-menos",
        "rampa-sin",
        "curvas-si",
        "densidad-si",
        "suavizado-si",
        "obras-todas",
        "rendimiento-gpu",
        "btn-tema-oscuro",
        "btn-tema-claro",
    ];

    /// F18-14: no control is lost in the ribbon: each one of the window before it is on screen
    /// in the sidebar, the header or some tab.
    #[test]
    fn every_control_of_before_has_its_place() {
        let mut rt = runtime(chain());
        let lost: Vec<&str> = BEFORE_THE_RIBBON
            .iter()
            .copied()
            .filter(|key| find(&mut rt, key).is_none())
            .collect();
        assert!(lost.is_empty(), "lost: {lost:?}");
        for a in actions() {
            assert!(
                BEFORE_THE_RIBBON.contains(&a.key) || a.key.starts_with("cinta-"),
                "{}: a new button of the ribbon is listed above",
                a.key
            );
        }
        let mut keys: Vec<&str> = actions().iter().map(|a| a.key).collect();
        keys.sort_unstable();
        keys.dedup();
        assert_eq!(keys.len(), actions().len(), "one key per button");
    }

    /// F18-18b: the ribbon opens folded to its tabs in a low window, as the launch's 1280 × 800,
    /// and open in a tall one; a capture chooses with `--cinta-abierta` or `--cinta-plegada`.
    #[test]
    fn the_ribbon_opens_folded_in_a_low_window() {
        let none: Vec<String> = Vec::new();
        let args = |a: &str| vec![a.to_string()];
        assert!(!Ribbon::at_launch(&none, 800.0).open);
        assert!(Ribbon::at_launch(&none, ROOMY_WINDOW_H).open);
        assert!(Ribbon::at_launch(&args("--cinta-abierta"), 800.0).open);
        assert!(!Ribbon::at_launch(&args("--cinta-plegada"), 1200.0).open);
        let launched = State::open(api::demos::cadena().unwrap(), None, None);
        assert!(!launched.ribbon.open, "the launch's window is low");
    }

    /// F18-14: every button sits on the tab the list gives it, and is there only.
    #[test]
    fn each_button_is_on_its_tab() {
        let mut rt = runtime(chain());
        for tab in Tab::ALL {
            rt.state.ribbon = Ribbon::showing(tab);
            rt.invalidate();
            rt.frame(1.0 / 60.0);
            for a in actions() {
                assert_eq!(
                    rt.find(a.key).is_some(),
                    a.tab == tab,
                    "{} with the tab {:?} open",
                    a.key,
                    tab
                );
            }
        }
    }

    /// F18-14: pressing a tab opens it; pressing the open one folds the ribbon and again unfolds.
    #[test]
    fn the_ribbon_changes_tab_and_folds() {
        let mut rt = runtime(chain());
        assert_eq!(rt.state.ribbon.tab, Tab::Review);
        assert!(rt.find("btn-aprobar-proyecto").is_some());
        assert!(rt.find("btn-planta").is_none());
        click(&mut rt, "pestana-vista");
        assert_eq!(rt.state.ribbon.tab, Tab::View);
        assert!(rt.find("btn-planta").is_some());
        assert!(rt.find("btn-aprobar-proyecto").is_none());
        click(&mut rt, "pestana-vista");
        assert!(!rt.state.ribbon.open);
        assert!(rt.find("cinta-panel").is_none() && rt.find("btn-planta").is_none());
        click(&mut rt, "pestana-vista");
        assert!(rt.state.ribbon.open && rt.find("btn-planta").is_some());
        click(&mut rt, "pestana-proyecto");
        assert!(rt.find("btn-exportar-dxf").is_some());
        let args = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert_eq!(
            Ribbon::from_args(&args(&["--pestana", "terreno"])).tab,
            Tab::Terrain
        );
        assert_eq!(
            Ribbon::from_args(&args(&["--pestana", "x"])).tab,
            Tab::Review
        );
        assert!(Ribbon::from_args(&args(&["--pestana", "vista"])).open);
        assert!(!Ribbon::from_args(&args(&["--cinta-plegada"])).open);
    }

    fn rect(rt: &Runtime<State>, key: &str) -> [f32; 4] {
        rt.presented(key).unwrap_or_else(|| panic!("{key} drawn")).0
    }

    /// F18-14b, F18-14d, F18-14e: at 1280 × 800 every group of every tab fits the ribbon, which
    /// is as tall on each tab, before and after validating, and the view below keeps its height.
    #[test]
    fn every_tab_fits_the_window_and_the_view_keeps_its_height() {
        let mut rt = runtime(chain());
        let mut view_heights = Vec::new();
        let mut too_wide = Vec::new();
        for validated in [false, true] {
            if validated {
                rt.state.validar();
            }
            for tab in Tab::ALL {
                rt.state.ribbon = Ribbon::showing(tab);
                rt.invalidate();
                rt.frame(1.0 / 60.0);
                rt.frame(1.0);
                let panel = rect(&rt, "cinta-panel");
                assert_eq!(panel[3], PANEL_H, "{tab:?}");
                for name in group_names(tab) {
                    let Some((g, _)) = rt.presented(&format!("grupo-{name}")) else {
                        continue;
                    };
                    if g[0] + g[2] > panel[0] + panel[2] + 0.5 || g[1] + g[3] > panel[1] + PANEL_H {
                        too_wide.push(format!("{tab:?} › {name} at {g:?} in {panel:?}"));
                    }
                }
                view_heights.push(rect(&rt, crate::VIEW_KEY)[3]);
            }
        }
        assert!(too_wide.is_empty(), "{too_wide:#?}");
        assert!(
            view_heights
                .iter()
                .all(|h| (h - view_heights[0]).abs() < 0.5),
            "{view_heights:?}"
        );
        click(&mut rt, "pestana-proyecto");
        rt.frame(1.0);
        rt.frame(1.0);
        let folded = rect(&rt, crate::VIEW_KEY)[3];
        assert!(
            (folded - view_heights[0] - PANEL_H).abs() < 0.5,
            "folded, the view takes the panel's height: {folded} against {}",
            view_heights[0]
        );
    }

    /// B4 of Vista de cerca's review (CA-17): at 1280 × 800 what each group of each tab draws, its
    /// buttons and its caption, lies inside the ribbon's panel (the group «Capas» with «Halo»
    /// left its caption below the panel).
    #[test]
    fn b4_every_button_and_caption_of_every_group_lies_inside_the_panel() {
        let mut rt = runtime(chain());
        let mut outside = Vec::new();
        for tab in Tab::ALL {
            rt.state.ribbon = Ribbon::showing(tab);
            rt.invalidate();
            rt.frame(1.0 / 60.0);
            rt.frame(1.0);
            let panel = rect(&rt, "cinta-panel");
            for e in rt.elements() {
                let [x, y, w, h] = e.rect;
                let in_a_group = e.path.contains("cinta-panel/grupo-");
                if !in_a_group || e.exiting || w <= 0.0 || h <= 0.0 {
                    continue;
                }
                let inside = x >= panel[0] - 0.5
                    && y >= panel[1] - 0.5
                    && x + w <= panel[0] + panel[2] + 0.5
                    && y + h <= panel[1] + panel[3] + 0.5;
                if !inside {
                    outside.push(format!("{tab:?} › {} at {:?} in {panel:?}", e.path, e.rect));
                }
            }
        }
        assert!(outside.is_empty(), "{outside:#?}");
    }

    /// The captions of `tab`'s groups, buttons and rich ones.
    fn group_names(tab: Tab) -> Vec<&'static str> {
        let mut names: Vec<&'static str> = actions()
            .into_iter()
            .filter(|a| a.tab == tab)
            .map(|a| a.group)
            .collect();
        names.extend(rich_groups(tab).into_iter().map(|(name, _)| name));
        names.dedup();
        names
    }

    /// F18-14d: the findings drop from «Hallazgos ⌄» instead of lengthening the ribbon, and
    /// choosing one goes to it as the list of before did.
    #[test]
    fn the_findings_drop_under_the_validation_group() {
        let mut rt = runtime(chain());
        assert!(
            rt.find("cinta-hallazgos").is_none(),
            "nothing to drop before validating"
        );
        click(&mut rt, "btn-validar");
        assert!(rt.find("hallazgo-0").is_none(), "the list is folded");
        click(&mut rt, "cinta-hallazgos");
        assert_eq!(rt.state.ribbon.dropped, Some("cinta-hallazgos"));
        click(&mut rt, "hallazgo-0");
        assert_eq!(rt.state.validacion.chosen, Some(0));
        assert!(rt.state.sel.is_some());
        click(&mut rt, "cinta-hallazgos");
        assert_eq!(rt.state.ribbon.dropped, None, "pressed again, it folds");
    }

    /// F18-16: each key of the glass bar is the ribbon's button of its key: pressed, it leaves the
    /// camera and the modes as the ribbon's leaves them, and the one in force is lit.
    #[test]
    fn the_glass_bar_and_the_view_tab_do_the_same() {
        let all = actions();
        for key in GLASS_KEYS {
            let action = all.iter().find(|a| a.key == key).unwrap();
            assert_eq!(action.tab, Tab::View, "{key}");
            let mut by_ribbon = chain();
            by_ribbon.sel = Some("PZ-302".into());
            let mut by_bar = chain();
            by_bar.sel = Some("PZ-302".into());
            let (mut a, mut b) = (runtime(by_ribbon), runtime(by_bar));
            find(&mut a, key);
            click(&mut a, key);
            click(&mut b, &glass_key(key));
            let seen = |s: &State| {
                (
                    s.cam.azimuth,
                    s.cam.elevation,
                    s.opts.foco.is_some(),
                    s.opts.section.is_some(),
                    s.opts.rayos_x,
                    s.opts.explosion > 0.0,
                )
            };
            assert_eq!(seen(&a.state), seen(&b.state), "{key}");
            assert!((action.lit)(&b.state), "{key} lit once pressed");
        }
        let mut rt = runtime(chain());
        click(&mut rt, &glass_key("btn-planta"));
        assert!(looks_from(&rt.state, PLAN) && !looks_from(&rt.state, ISO));
        rt.state.cam.orbit(20.0, 0.0);
        assert!(!looks_from(&rt.state, PLAN), "orbiting away puts it out");
    }

    /// The last command the window journalled.
    fn last_command(rt: &Runtime<State>) -> Comando {
        rt.state.project.journal.last().unwrap().command.clone()
    }

    /// F18-14: approve, observe and reopen from the ribbon leave the command the inspector's
    /// buttons leave; with nothing selected they say so and change nothing.
    #[test]
    fn the_ribbon_reviews_the_selection_as_the_inspector_does() {
        for (ribbon_key, inspector_key) in [
            ("cinta-aprobar", "btn-aprobar"),
            ("cinta-observar", "btn-observar"),
        ] {
            let mut by_ribbon = chain();
            by_ribbon.sel = Some("PZ-302".into());
            let mut by_inspector = chain();
            by_inspector.sel = Some("PZ-302".into());
            let (mut a, mut b) = (runtime(by_ribbon), runtime(by_inspector));
            click(&mut a, ribbon_key);
            click(&mut b, inspector_key);
            assert_eq!(last_command(&a), last_command(&b), "{ribbon_key}");
        }
        let mut st = chain();
        st.sel = Some("PZ-302".into());
        let mut rt = runtime(st);
        click(&mut rt, "cinta-aprobar");
        click(&mut rt, "cinta-reabrir");
        assert_eq!(
            last_command(&rt),
            Comando::ReabrirObjeto {
                codigo: "PZ-302".into()
            }
        );
        let mut rt = runtime(chain());
        let journal = rt.state.project.journal.len();
        click(&mut rt, "cinta-aprobar");
        assert_eq!(rt.state.project.journal.len(), journal);
        assert!(rt.state.aviso.as_deref().unwrap().contains("Selecciona"));
    }

    /// F18-14: the camera buttons look from where they did, and the header's «Validar» and
    /// «Exportar DXF» do what their ribbon buttons do.
    #[test]
    fn the_header_and_the_view_tab_do_what_they_did() {
        let mut rt = runtime(chain());
        for (key, azimuth, elevation) in [
            ("btn-planta", -90.0, 88.0),
            ("btn-iso", -55.0, 32.0),
            ("btn-vista-perfil", -90.0, 4.0),
        ] {
            find(&mut rt, key);
            click(&mut rt, key);
            assert_eq!(
                (rt.state.cam.azimuth, rt.state.cam.elevation),
                (azimuth, elevation),
                "{key}"
            );
        }
        click(&mut rt, "cab-validar");
        let by_header = rt.state.validacion.informe.clone().unwrap();
        let mut other = runtime(chain());
        click(&mut other, "btn-validar");
        let by_ribbon = other.state.validacion.informe.clone().unwrap();
        assert_eq!(
            (by_header.incumplen(), by_header.no_evaluables()),
            (by_ribbon.incumplen(), by_ribbon.no_evaluables())
        );
        assert!(
            rt.find("cab-validacion").is_some(),
            "the header says what it found"
        );
        click(&mut rt, "cab-exportar-dxf");
        assert!(
            rt.file_dialog().is_some(),
            "«Exportar DXF» asks where, as the ribbon's DXF"
        );
    }
}
