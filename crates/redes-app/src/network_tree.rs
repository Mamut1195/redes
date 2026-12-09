//! The network tree of the sidebar (F18-15), as the approved redesign draws it: network › family
//! › object, each object with the colour of its review state and a triangle when the last
//! validation found it failing, each network and family with how many objects it holds.
//!
//! Selection goes both ways: choosing a row selects and frames the object as the search does, and
//! an object selected anywhere else (the view, the search, a finding) is revealed in the tree.
//! The tree is a whole number of rows tall, so a revealed row never leaves the top one cut.

use std::collections::{BTreeMap, HashSet};
use std::sync::Arc;

use redes_core::api::escena::NetworkLayer;
use redes_core::api::validar::Severidad;
use redes_core::api::{EstadoObjeto, Project};
use rune::{El, Tx, col, el, row, text};
use rune_kit::{Kit, Tree, TreeItem, TreeModel, TreeStyle};

use crate::look::{self, Look};
use crate::{State, family_label, network_key};

/// The tree's element key: its rows are keyed by id inside it.
pub(crate) const TREE_KEY: &str = "red-arbol";
pub(crate) const ROW_H: f32 = 24.0;

/// What a row of the tree is.
pub(crate) enum Entry {
    Network {
        label: &'static str,
        count: usize,
    },
    Family {
        label: &'static str,
        count: usize,
    },
    Object {
        code: String,
        state: EstadoObjeto,
        failing: bool,
    },
}

impl Entry {
    fn label(&self) -> &str {
        match self {
            Entry::Network { label, .. } | Entry::Family { label, .. } => label,
            Entry::Object { code, .. } => code,
        }
    }

    fn is_object(&self) -> bool {
        matches!(self, Entry::Object { .. })
    }
}

/// What the tree was built from: it is built again only when one of them changes.
#[derive(Clone, PartialEq, Eq)]
pub(crate) struct Source {
    project: usize,
    revision: u64,
    validations: u64,
}

impl Source {
    fn of(s: &State) -> Source {
        Source {
            project: Arc::as_ptr(&s.project) as usize,
            revision: s.project.revision,
            validations: s.validacion.runs,
        }
    }
}

/// The tree in the window's state, and what it shows.
pub(crate) struct NetworkTree {
    pub(crate) model: TreeModel<Entry>,
    built_from: Option<Source>,
    /// The selection the tree last revealed: another one is revealed on the next frame.
    revealed: Option<String>,
    /// The height the sidebar leaves the tree, for a whole number of rows.
    pub(crate) room: f32,
    /// The scroll a reveal asks for once the opened family is laid out: asked at once, it was
    /// clamped to the rows the tree had before (F18-15b).
    scroll_due: Option<f32>,
    /// The network and family of the revealed object when their rows are above what the tree
    /// shows, pinned over it so the codes keep their name (F18-15b).
    pinned: Option<String>,
}

impl Default for NetworkTree {
    fn default() -> NetworkTree {
        NetworkTree {
            model: TreeModel::new().key(TREE_KEY),
            built_from: None,
            revealed: None,
            room: FIRST_ROOM,
            scroll_due: None,
            pinned: None,
        }
    }
}

/// The room under «Red» in the window a capture opens: the sidebar's first layout is the frame a
/// `--snap` keeps, before `on_layout` has measured it.
const FIRST_ROOM: f32 = 192.0;

fn network_id(network: NetworkLayer) -> String {
    format!("red-{}", network_key(network))
}

fn family_id(family: &str) -> String {
    format!("familia-{family}")
}

/// The codes the last validation found failing (a grave finding or a warning, not a missing
/// datum: that one is on most pipes and would flag the whole tree).
pub(crate) fn failing_codes(s: &State) -> HashSet<String> {
    let Some(report) = s.validacion.informe.as_ref() else {
        return HashSet::new();
    };
    report
        .hallazgos
        .iter()
        .filter(|h| matches!(h.severidad, Severidad::Grave | Severidad::Aviso))
        .flat_map(|h| h.objetos.iter().cloned())
        .collect()
}

/// Every live object of `p` by network and family, codes in natural order.
type Grouped = BTreeMap<usize, BTreeMap<String, Vec<(String, EstadoObjeto)>>>;

fn grouped(p: &Project) -> Grouped {
    let nodes = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .map(|n| (&n.family, &n.code, n.estado));
    let links = p
        .links
        .iter()
        .filter(|l| !l.deleted)
        .map(|l| (&l.family, &l.code, l.estado));
    let mut out = Grouped::new();
    for (family, code, state) in nodes.chain(links) {
        out.entry(NetworkLayer::of(family) as usize)
            .or_default()
            .entry(family.clone())
            .or_default()
            .push((code.clone(), state));
    }
    for families in out.values_mut() {
        for objects in families.values_mut() {
            objects.sort_by(|a, b| rune_kit::natural_cmp(&a.0, &b.0));
        }
    }
    out
}

const NETWORKS: [NetworkLayer; 3] = [
    NetworkLayer::Water,
    NetworkLayer::Sewer,
    NetworkLayer::Shared,
];

/// The tree of `p`: the networks open, the families closed but those in `open`.
fn build(p: &Project, failing: &HashSet<String>, open: &HashSet<String>) -> TreeModel<Entry> {
    let mut model = TreeModel::new().key(TREE_KEY);
    let groups = grouped(p);
    for network in NETWORKS {
        let Some(families) = groups.get(&(network as usize)) else {
            continue;
        };
        let id = network_id(network);
        let count = families.values().map(Vec::len).sum();
        model.insert(
            None,
            id.clone(),
            Entry::Network {
                label: network.label(),
                count,
            },
        );
        model.set_expanded(&id, true);
        let mut families: Vec<(&String, &Vec<(String, EstadoObjeto)>)> = families.iter().collect();
        families.sort_by_key(|(key, _)| family_label(key));
        for (family, objects) in families {
            let fid = family_id(family);
            model.insert(
                Some(&id),
                fid.clone(),
                Entry::Family {
                    label: family_label(family),
                    count: objects.len(),
                },
            );
            for (code, state) in objects {
                model.insert(
                    Some(&fid),
                    code.clone(),
                    Entry::Object {
                        code: code.clone(),
                        state: *state,
                        failing: failing.contains(code),
                    },
                );
            }
            if open.contains(&fid) {
                model.set_expanded(&fid, true);
            }
        }
    }
    model
}

impl NetworkTree {
    /// The families open now, to keep them open in a tree built again.
    fn open_families(&self) -> HashSet<String> {
        let model = &self.model;
        model
            .children(None)
            .flat_map(|network| model.children(Some(network)))
            .filter(|family| model.is_expanded(family))
            .map(str::to_string)
            .collect()
    }
}

impl State {
    /// Builds the tree again when the project or the validation changed; it keeps the open
    /// families and the selection.
    pub(crate) fn refresh_tree(&mut self) {
        let source = Source::of(self);
        if self.tree.built_from.as_ref() == Some(&source) {
            return;
        }
        let open = self.tree.open_families();
        self.tree.model = build(&self.project, &failing_codes(self), &open);
        if let Some(code) = self.tree.revealed.clone() {
            self.tree.model.expand_to(&code);
            self.tree.model.select(&code);
        }
        self.tree.built_from = Some(source);
    }

    /// Shows in the tree what is selected, when the selection changed elsewhere: its family
    /// opens and its row scrolls into view. True when it changed the tree.
    pub(crate) fn follow_selection_in_tree(&mut self, tx: &mut Tx) -> bool {
        self.refresh_tree();
        if let Some(y) = self.tree.scroll_due.take() {
            tx.scroll_to_y(format!("{TREE_KEY}/viewport"), y);
            return true;
        }
        if self.tree.revealed == self.sel {
            return false;
        }
        match self.sel.clone() {
            Some(code) => self.reveal_in_tree(&code),
            None => self.tree.model.clear_selection(),
        }
        self.tree.revealed = self.sel.clone();
        true
    }

    /// Reveals the selection now, before any frame (F18-15c): a `--snap` keeps the first frame,
    /// whose poll then only has to scroll; revealed by that poll, the scroll waited for a frame
    /// the capture never drew.
    pub(crate) fn reveal_selection_in_tree(&mut self) {
        self.refresh_tree();
        if let Some(code) = self.sel.clone() {
            self.reveal_in_tree(&code);
        }
        self.tree.revealed = self.sel.clone();
    }

    /// Opens the family of `code`, selects its row and scrolls so its network and family stay
    /// in view above it when they fit (F18-15b): revealed at the last row, a list of codes
    /// did not say which family it was.
    fn reveal_in_tree(&mut self, code: &str) {
        let model = &mut self.tree.model;
        if !model.contains(code) {
            return;
        }
        model.expand_to(code);
        model.select(code);
        let family = model.parent(code).map(str::to_string);
        let network = family
            .as_deref()
            .and_then(|f| model.parent(f))
            .map(str::to_string);
        let row = |id: Option<&str>| id.and_then(|id| model.visible_row(id));
        let Some(object) = model.visible_row(code) else {
            return;
        };
        let family_row = row(family.as_deref()).unwrap_or(object);
        let top = reveal_top(
            row(network.as_deref()).unwrap_or(object),
            family_row,
            object,
            self.tree.room,
        );
        let label = |id: Option<&str>| match id.and_then(|id| model.get(id)) {
            Some(Entry::Network { label, .. } | Entry::Family { label, .. }) => Some(*label),
            _ => None,
        };
        self.tree.pinned = (top > family_row).then(|| {
            [label(network.as_deref()), label(family.as_deref())]
                .into_iter()
                .flatten()
                .collect::<Vec<_>>()
                .join(" › ")
        });
        self.tree.scroll_due = Some(top as f32 * ROW_H);
    }

    /// A row of the tree was chosen: an object is selected and framed, as a search result is.
    fn choose_in_tree(&mut self, id: &str) {
        if !self.tree.model.get(id).is_some_and(Entry::is_object) {
            return;
        }
        self.choose_search_result(id);
        self.tree.revealed = Some(id.to_string());
    }
}

/// The first row shown when revealing the row `object` of the family at row `family` in the
/// network at row `network`: the network when the three fit in `room`, else the family, else
/// the object in the middle.
fn reveal_top(network: usize, family: usize, object: usize, room: f32) -> usize {
    let fit = ((room / ROW_H).floor() as usize).max(1);
    if object < network + fit {
        network
    } else if object < family + fit {
        family
    } else {
        object - (fit - 1) / 2
    }
}

/// The tall the tree is in `room`: whole rows only.
fn whole_rows(room: f32) -> f32 {
    (room / ROW_H).floor().max(0.0) * ROW_H
}

fn item(entry: &Entry, lk: &Look) -> TreeItem {
    match entry {
        Entry::Network { label, count } | Entry::Family { label, count } => {
            TreeItem::new(*label).badge(count.to_string())
        }
        Entry::Object {
            code,
            state,
            failing,
        } => {
            let mut item = TreeItem::new(code.clone()).dot(lk.state(*state));
            if *failing {
                item = item.trailing(
                    text("▲")
                        .key("aviso")
                        .font(look::sans(10.0, 600.0))
                        .color(lk.pending),
                );
            }
            item
        }
    }
}

fn style(kit: &Kit, lk: &Look) -> TreeStyle {
    let mut style = TreeStyle::from_kit(kit)
        .label(look::sans(12.5, 500.0), lk.ink, lk.ink)
        .radius(7.0);
    style.row_height = ROW_H;
    style.selected = lk.accent.alpha(0.24);
    style.guide = lk.rule;
    style
}

/// «Red» with how many objects the project has, and the tree under it filling what the sidebar
/// leaves.
pub(crate) fn section(s: &State, kit: &Kit) -> El {
    let lk = look::now();
    let row_look = lk;
    let tree = Tree::new(
        |s: &State| &s.tree.model,
        |s: &mut State| &mut s.tree.model,
        Entry::label,
    )
    .name("Red")
    .style(style(kit, &lk))
    .row(move |entry, _| item(entry, &row_look))
    .on_select(|s: &mut State, id, _tx| s.choose_in_tree(id))
    .build(s, kit)
    .h(whole_rows(s.tree.room));
    col()
        .w_full()
        .grow(1.0)
        .min_h(0.0)
        .gap(4.0)
        .child(
            row()
                .w_full()
                .items_center()
                .child(text("RED").font(look::eyebrow()).color(lk.faint))
                .child(el().grow(1.0))
                .child(
                    text(format!("{} objetos", s.project.count()))
                        .key("red-cuenta")
                        .font(look::figures(11.5, 500.0))
                        .color(lk.faint),
                ),
        )
        .children(s.tree.pinned.as_ref().map(|path| {
            text(path.clone())
                .key("arbol-ruta")
                .font(look::sans(11.5, 600.0))
                .color(lk.muted)
        }))
        .child(
            el().key("red-sitio")
                .w_full()
                .grow(1.0)
                .min_h(0.0)
                .clip_rounded(0.0)
                .on_layout(|s: &mut State, r: [f32; 4]| s.tree.room = r[3])
                .child(tree),
        )
}

#[cfg(test)]
mod tests;
