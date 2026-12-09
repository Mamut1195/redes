//! Finding and filtering what to review (F18-01, F18-21).
//!
//! - **Search** (`Ctrl K` or «Buscar» in the left panel): a rune-kit combobox over the codes, the
//!   families and the networks. «PZ-2» lists PZ-201, PZ-202…; choosing one selects it and puts the
//!   camera on its review view, as Foco does (F18-22, D69); Esc closes it.
//! - **Filter**: by review state and by family. The view hides what the filter leaves out (D74)
//!   and the legend says which filter is on. Both are the view's own: no command, no journal.

use crate::look::pal;
use redes_core::api::escena::{ReviewFilter, drawn_axis_local};
use redes_core::api::familias::{Family, family};
use redes_core::api::{EstadoObjeto, Project};
use rune::tok::type_;
use rune::{El, Key, KeyEvent, Tx, col, el, row, text};
use rune_kit::{Combobox, ComboboxEffect, ComboboxEvent, ComboboxOption, Kit};

use rune::Color;

use super::{State, TRANSPARENT};
use crate::review_view::{ReviewShot, frame};

/// The longest list the search shows: past it the user types more, and a 20 000-link project
/// never builds 20 000 rows.
pub(crate) const MAX_RESULTS: usize = 60;
/// `Ctrl` + this key opens and closes the search.
pub(crate) const SEARCH_KEY: &str = "k";
const SEARCH_POPOVER: &str = "buscar";
const FAMILY_POPOVER: &str = "filtro-familia";
const ALL_FAMILIES: &str = "todas";
const SEARCH_WIDTH: f32 = 320.0;
const SEARCH_HEIGHT: f32 = 360.0;

/// One object the search found.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Hit {
    pub(crate) code: String,
    pub(crate) family_label: &'static str,
    pub(crate) network: &'static str,
}

/// Why an object matches a query, best first: its code starts with it, its family's name holds
/// it, its network's name starts with it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Match {
    Code,
    Family,
    Network,
}

/// The network an object is drawn in, as the layer chips name it.
pub(crate) fn network_of(family_key: &str) -> &'static str {
    if family_key.starts_with("agua.") {
        "Agua potable"
    } else if family_key.starts_with("saneamiento.") {
        "Alcantarillado"
    } else {
        "Estructuras comunes"
    }
}

fn family_label(key: &str) -> &'static str {
    family(key).map(|f| f.label).unwrap_or("Otro")
}

fn match_of(query: &str, hit: &Hit) -> Option<Match> {
    if hit.code.to_lowercase().starts_with(query) {
        Some(Match::Code)
    } else if hit.family_label.to_lowercase().contains(query) {
        Some(Match::Family)
    } else if hit.network.to_lowercase().starts_with(query) {
        Some(Match::Network)
    } else {
        None
    }
}

/// Every node and link of `p` with a code, as the search lists it.
fn objects(p: &Project) -> impl Iterator<Item = Hit> + '_ {
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| (&n.code, &n.family));
    let links = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| (&l.code, &l.family));
    nodes
        .chain(links)
        .filter(|(code, _)| !code.is_empty())
        .map(|(code, key)| Hit {
            code: code.clone(),
            family_label: family_label(key),
            network: network_of(key),
        })
}

/// What the search lists for `query`: codes that start with it first, then objects of a family
/// or a network that names it, each group in natural order (PZ-2 before PZ-10), at most
/// [`MAX_RESULTS`]. An empty query lists the first codes.
pub(crate) fn search(p: &Project, query: &str) -> Vec<Hit> {
    let query = query.trim().to_lowercase();
    let mut found: Vec<(Match, Hit)> = objects(p)
        .filter_map(|hit| {
            let why = if query.is_empty() {
                Some(Match::Code)
            } else {
                match_of(&query, &hit)
            };
            why.map(|why| (why, hit))
        })
        .collect();
    found.sort_by(|(a, x), (b, y)| a.cmp(b).then(rune_kit::natural_cmp(&x.code, &y.code)));
    found
        .into_iter()
        .take(MAX_RESULTS)
        .map(|(_, hit)| hit)
        .collect()
}

/// Whether `ev` is the chord that opens and closes the search.
pub(crate) fn is_search_chord(ev: &KeyEvent) -> bool {
    let control = (ev.mods.ctrl || ev.mods.cmd) && !ev.mods.alt && !ev.mods.shift;
    control
        && match &ev.key {
            Key::Command(c) => c.eq_ignore_ascii_case(&'k'),
            Key::Text(t) => t.eq_ignore_ascii_case(SEARCH_KEY),
            _ => false,
        }
}

/// The filter `--filtro-estado <estado>` and `--filtro-familia <clave>` ask a capture for.
pub(crate) fn filter_from_args(args: &[String]) -> Result<ReviewFilter, String> {
    let value = |flag: &str| -> Result<Option<&String>, String> {
        let Some(at) = args.iter().position(|a| a == flag) else {
            return Ok(None);
        };
        match args.get(at + 1).filter(|v| !v.starts_with("--")) {
            Some(v) => Ok(Some(v)),
            None => Err(format!("{flag} necesita un valor")),
        }
    };
    let state = match value("--filtro-estado")? {
        None => None,
        Some(v) => Some(
            [
                EstadoObjeto::Pendiente,
                EstadoObjeto::Aprobado,
                EstadoObjeto::Observado,
            ]
            .into_iter()
            .find(|s| s.key() == v)
            .ok_or_else(|| {
                format!("--filtro-estado {v}: se espera pendiente, aprobado u observado")
            })?,
        ),
    };
    let family = match value("--filtro-familia")? {
        None => None,
        Some(v) => {
            Some(Family::of(v).ok_or_else(|| format!("--filtro-familia {v}: no es una familia"))?)
        }
    };
    Ok(ReviewFilter { state, family })
}

/// Applies `--filtro-estado` and `--filtro-familia`; a wrong value stops the app with the reason.
pub(crate) fn apply_filter_args_or_exit(s: &mut State) {
    match filter_from_args(rune::extra_args()) {
        Ok(filter) if filter.is_active() && s.sel.is_some() => s.show_filter(filter),
        Ok(filter) if filter.is_active() => s.set_filter(filter),
        Ok(_) => {}
        Err(reason) => {
            eprintln!("redes-app: {reason}");
            std::process::exit(2);
        }
    }
}

/// What the legend says about the filter, e.g. «observados · Pozo de inspección».
pub(crate) fn filter_text(filter: ReviewFilter) -> String {
    let state = filter.state.map(|s| match s {
        EstadoObjeto::Pendiente => "pendientes",
        EstadoObjeto::Aprobado => "aprobados",
        EstadoObjeto::Observado => "observados",
    });
    let family = filter.family.map(|f| family_label(f.key()));
    [state, family]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join(" · ")
}

/// How many network objects the filter leaves in view, and how many there are.
pub(crate) fn shown_count(p: &Project, filter: ReviewFilter) -> (usize, usize) {
    let nodes = p.nodes.iter().filter(|n| !n.deleted);
    let links = p.links.iter().filter(|l| !l.deleted);
    let states = nodes
        .map(|n| filter.admits_node(n))
        .chain(links.map(|l| filter.admits_link(l)));
    states.fold((0, 0), |(shown, all), admitted| {
        (shown + usize::from(admitted), all + 1)
    })
}

impl State {
    /// Opens the search, or closes it if it is open (`Ctrl K`).
    pub(crate) fn toggle_search(&mut self, tx: &mut Tx) {
        for effect in self.search.step(ComboboxEvent::Toggle { current: None }) {
            match effect {
                ComboboxEffect::Reveal(id) => {
                    tx.scroll_into_view(format!("{SEARCH_POPOVER}-option-{id}"))
                }
            }
        }
    }

    /// A search result was chosen: it is selected and framed for review (F18-22). One the
    /// filter hides takes the filter off first, so the camera never frames an empty view.
    pub(crate) fn choose_search_result(&mut self, code: &str) {
        let hidden = !self.filter_admits(code);
        if hidden {
            self.layers.filter = ReviewFilter::default();
        }
        self.sel = Some(code.to_string());
        self.enfocar();
        if hidden {
            self.aviso = Some(format!("Filtro quitado para mostrar {code}"));
        }
    }

    /// Whether the review filter leaves the object `code` in the view; true for an unknown code.
    pub(crate) fn filter_admits(&self, code: &str) -> bool {
        let filter = self.layers.filter;
        if let Some(n) = self.project.node_by_code(code) {
            return filter.admits_node(n);
        }
        self.project
            .link_by_code(code)
            .is_none_or(|l| filter.admits_link(l))
    }

    /// Turns `filter` on (or off) and, when it is on, frames what it leaves in view (F18-21b):
    /// in the view of the whole network a few objects were pixels and it looked like terrain.
    pub(crate) fn set_filter(&mut self, filter: ReviewFilter) {
        self.show_filter(filter);
        if filter.is_active() {
            self.frame_filtered();
        }
    }

    /// [`State::set_filter`] without moving the camera: a capture that also selects an object
    /// keeps its review view.
    pub(crate) fn show_filter(&mut self, filter: ReviewFilter) {
        self.layers.filter = filter;
        self.aviso = Some(if filter.is_active() {
            format!("Filtro: {}", filter_text(filter))
        } else {
            "Sin filtro".into()
        });
        self.rebuild();
    }

    /// «Encuadrar»: what the filter leaves in view when one is on, else the whole network.
    pub(crate) fn frame_shown(&mut self) {
        if !self.layers.filter.is_active() || !self.frame_filtered() {
            self.fit();
        }
    }

    /// Frames every object the filter admits, from the current angles, as close as keeps them
    /// all on the canvas. `false` when it admits none: the camera stays.
    fn frame_filtered(&mut self) -> bool {
        let points = filtered_points(&self.project, self.layers.filter);
        let shot = ReviewShot {
            points,
            targets: Vec::new(),
            azimuths_deg: vec![self.cam.azimuth],
            elevations_deg: vec![self.cam.elevation],
            legible: Vec::new(),
        };
        self.cam.viewport = self.viewport;
        if !frame(&mut self.cam, &shot) {
            return false;
        }
        self.fitted = true;
        self.rebuild();
        true
    }
}

/// The points that bound what `filter` leaves in view, in the local frame (origin taken off in
/// `f64`): each admitted node from its invert to its rim and across its drawing diameter, and
/// each admitted link's drawn axis.
fn filtered_points(p: &Project, filter: ReviewFilter) -> Vec<[f64; 3]> {
    let (ox, oy) = (p.origin.x, p.origin.y);
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted && filter.admits_node(n))
        .flat_map(|n| {
            let (x, y, r) = (n.pos.x - ox, n.pos.y - oy, n.drawing_diameter_m() * 0.5);
            [n.z_rim, n.z_invert]
                .into_iter()
                .flat_map(move |z| [[x - r, y - r, z], [x + r, y + r, z]])
        });
    let links = p
        .links
        .iter()
        .filter(|l| !l.deleted && filter.admits_link(l))
        .flat_map(|l| drawn_axis_local(p, l, &Default::default()));
    nodes.chain(links).collect()
}

/// The search field of the left panel: pressing it, or `Ctrl K`, opens the list.
pub(crate) fn search_box(s: &State, kit: &Kit, layer: &mut Vec<El>) -> El {
    let options: Vec<ComboboxOption> = if s.search.is_open() {
        search(&s.project, &s.search.search().text)
            .into_iter()
            .map(|hit| {
                let mut option = ComboboxOption::new(hit.code.clone(), hit.code);
                option.detail = format!("{} · {}", hit.family_label, hit.network);
                option
            })
            .collect()
    } else {
        Vec::new()
    };
    let trigger = row()
        .key("buscar-abrir")
        .w_full()
        .padding(6.0)
        .gap(6.0)
        .items_center()
        .radius(6.0)
        .fill(pal::raised())
        .border(1.0, pal::edge())
        .cursor(rune::Cursor::Pointer)
        .child(
            text("Buscar código, familia…")
                .font(type_::LABEL)
                .color(pal::muted()),
        )
        .child(el().grow(1.0))
        .child(text("Ctrl K").font(type_::MONO_CAPTION).color(pal::muted()));
    Combobox::new(SEARCH_POPOVER, &s.search, &options, |s: &mut State| {
        &mut s.search
    })
    .label("Buscar")
    .trigger(trigger)
    .search_placeholder("Código, familia o red")
    .empty_message("Nada con ese código, familia o red")
    .width(SEARCH_WIDTH)
    .max_height(SEARCH_HEIGHT)
    .on_choose(|s: &mut State, code, tx| {
        s.choose_search_result(code);
        // The keys go back to the view (F18-21c): the closing list handed focus on to the
        // family picker, and the arrows and F no longer reached the canvas.
        tx.blur();
    })
    .build(kit, layer)
}

/// A review count of the left panel that filters by its state: pressed, the view keeps only the
/// objects in that state, marked as the chosen row; pressed again, every state.
pub(crate) fn state_filter_row(
    s: &State,
    state: EstadoObjeto,
    n: usize,
    colour: Color,
    label: &'static str,
) -> El {
    let on = s.layers.filter.state == Some(state);
    row()
        .key(format!("filtro-{}", state.key()))
        .gap(6.0)
        .padding(2.0)
        .radius(4.0)
        .fill(if on { pal::raised() } else { TRANSPARENT })
        .border(1.0, if on { pal::edge() } else { TRANSPARENT })
        .cursor(rune::Cursor::Pointer)
        .child(text(format!("{n}")).font(type_::TITLE).color(colour))
        .child(
            text(if on {
                format!("{label} · filtro")
            } else {
                label.to_string()
            })
            .font(type_::LABEL)
            .color(if on { pal::ink() } else { pal::muted() }),
        )
        .on_press(move |s: &mut State| {
            let state = (s.layers.filter.state != Some(state)).then_some(state);
            s.set_filter(ReviewFilter {
                state,
                ..s.layers.filter
            })
        })
}
/// The families present in `p`, in the order of the registry, with how many objects each has.
pub(crate) fn families_present(p: &Project) -> Vec<(Family, usize)> {
    let keys = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| n.family.as_str())
        .chain(
            p.links
                .iter()
                .filter(|l| !l.deleted)
                .map(|l| l.family.as_str()),
        );
    let mut counts: std::collections::BTreeMap<usize, (Family, usize)> = Default::default();
    for family in keys.filter_map(Family::of) {
        counts.entry(family as usize).or_insert((family, 0)).1 += 1;
    }
    counts.into_values().collect()
}

/// The family filter: every family of the project, or «Todas las familias».
pub(crate) fn family_picker(s: &State, kit: &Kit, layer: &mut Vec<El>) -> El {
    let mut options = vec![ComboboxOption::new(ALL_FAMILIES, "Todas las familias")];
    if s.family_pick.is_open() {
        options.extend(families_present(&s.project).into_iter().map(|(family, n)| {
            let mut option = ComboboxOption::new(family.key(), family_label(family.key()));
            option.detail = format!("{n} · {}", network_of(family.key()));
            option
        }));
    } else if let Some(family) = s.layers.filter.family {
        options.push(ComboboxOption::new(
            family.key(),
            family_label(family.key()),
        ));
    }
    let current = s.layers.filter.family.map_or(ALL_FAMILIES, Family::key);
    Combobox::new(FAMILY_POPOVER, &s.family_pick, &options, |s: &mut State| {
        &mut s.family_pick
    })
    .label("Familia")
    .current(Some(current))
    .search_placeholder("Familia")
    .width(194.0)
    .max_height(SEARCH_HEIGHT)
    .on_choose(|s: &mut State, key, _tx| {
        s.set_filter(ReviewFilter {
            family: Family::of(key),
            ..s.layers.filter
        })
    })
    .build(kit, layer)
}

/// The legend's line about the filter while one is on: what it keeps and how much of the network
/// is in view.
pub(crate) fn filter_legend(s: &State) -> Option<El> {
    let filter = s.layers.filter;
    if !filter.is_active() {
        return None;
    }
    let (shown, all) = shown_count(&s.project, filter);
    Some(
        col()
            .key("leyenda-filtro")
            .gap(2.0)
            .child(
                text(format!("Filtro: {}", filter_text(filter)))
                    .font(type_::LABEL)
                    .color(pal::ink()),
            )
            .child(
                text(format!(
                    "{shown} de {all} objetos a la vista; el resto, oculto"
                ))
                .font(type_::MONO_CAPTION)
                .color(pal::muted()),
            ),
    )
}

#[cfg(test)]
mod tests;
