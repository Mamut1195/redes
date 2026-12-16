//! Undo and redo by differences (F14-08).
//!
//! Each step keeps only the nodes, links and journal entries that changed, plus the project
//! counters, instead of a whole copy of the project. A review edit touches one object and one
//! journal entry, so 20 steps on a 20k network weigh kilobytes, not hundreds of megabytes.
//!
//! The commands of the channel also choose the reference surface, take a surface out, save the
//! validation rules and set the terrain's look (F15-14c, D46 P7): a step keeps the surfaces'
//! arrangement by name, copies only a surface that one side lacks, and both sides of the look and
//! the rules when they changed. A step also keeps the pinned library trees an element assignment
//! put in or took out (F25-06), never the trees both sides keep. The points of a surface kept on
//! both sides, the city context and the sources are not tracked by differences: an import replaces
//! the design, the surface and the sources at once, so its step keeps both whole projects, shared
//! (F18-02).

use std::collections::{BTreeMap, BTreeSet, VecDeque};
use std::sync::Arc;

use crate::base::{ReglasValidacion, TerrainLook};
use crate::model::{EstadoProyecto, JournalEntry, Link, Node, Project};
use crate::pinned_element::{PinnedElement, UndoCopies};
use crate::terrain::Terrain;

/// Steps kept by [`History::default`].
pub const DEFAULT_LIMIT: usize = 20;

/// Positions of a vector that differ between two versions, with both lengths.
#[derive(Clone, Debug)]
struct VecChange<T> {
    old_len: usize,
    new_len: usize,
    old: Vec<(usize, T)>,
    new: Vec<(usize, T)>,
}

impl<T: Clone + PartialEq> VecChange<T> {
    fn between(old: &[T], new: &[T]) -> VecChange<T> {
        let mut change = VecChange {
            old_len: old.len(),
            new_len: new.len(),
            old: Vec::new(),
            new: Vec::new(),
        };
        for i in 0..old.len().max(new.len()) {
            let (before, after) = (old.get(i), new.get(i));
            if before != after {
                change.old.extend(before.map(|x| (i, x.clone())));
                change.new.extend(after.map(|x| (i, x.clone())));
            }
        }
        change
    }

    /// Whether some replaced item has a different index key (id, code, ends…), or the length
    /// changed: then the project indices must be rebuilt.
    fn moves_index(&self, same_key: impl Fn(&T, &T) -> bool) -> bool {
        self.old_len != self.new_len
            || self
                .old
                .iter()
                .zip(&self.new)
                .any(|((_, a), (_, b))| !same_key(a, b))
    }

    /// Writes one side of the change into `v`. Items are sorted by position, so those past the
    /// truncated end are appended in order.
    fn write(&self, v: &mut Vec<T>, side: Side) {
        let (len, items) = match side {
            Side::Before => (self.old_len, &self.old),
            Side::After => (self.new_len, &self.new),
        };
        v.truncate(len);
        for (i, item) in items {
            match v.get_mut(*i) {
                Some(slot) => *slot = item.clone(),
                None => v.push(item.clone()),
            }
        }
    }
}

/// Project fields that every edit may move.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Counters {
    revision: u64,
    estado: EstadoProyecto,
    next_slot: u32,
}

impl Counters {
    fn of(p: &Project) -> Counters {
        Counters {
            revision: p.revision,
            estado: p.estado,
            next_slot: p.next_slot,
        }
    }

    fn write(self, p: &mut Project) {
        p.revision = self.revision;
        p.estado = self.estado;
        p.next_slot = self.next_slot;
    }
}

#[derive(Clone, Copy)]
enum Side {
    Before,
    After,
}

/// Which surface is the reference and the order of the others, by name.
#[derive(Clone, Debug, PartialEq)]
struct Arrangement {
    reference: Option<String>,
    others: Vec<String>,
}

impl Arrangement {
    fn of(p: &Project) -> Arrangement {
        Arrangement {
            reference: p.terrain.as_ref().map(|t| t.name.clone()),
            others: p.other_surfaces.iter().map(|t| t.name.clone()).collect(),
        }
    }

    fn names(&self, name: &str) -> bool {
        self.reference.as_deref() == Some(name) || self.others.iter().any(|o| o == name)
    }
}

/// The surfaces of a step: how each side arranges them and the surfaces only one side has. A
/// surface both sides have is moved back, never copied: its points may be millions.
#[derive(Clone, Debug)]
struct SurfaceChange {
    before: Arrangement,
    after: Arrangement,
    only_before: Vec<Terrain>,
    only_after: Vec<Terrain>,
}

impl SurfaceChange {
    fn between(before: &Project, after: &Project) -> Option<SurfaceChange> {
        let (old, new) = (Arrangement::of(before), Arrangement::of(after));
        if old == new {
            return None;
        }
        let missing_in = |p: &Project, other: &Arrangement| -> Vec<Terrain> {
            p.surfaces()
                .map(|(t, _)| t)
                .filter(|t| !other.names(&t.name))
                .cloned()
                .collect()
        };
        Some(SurfaceChange {
            only_before: missing_in(before, &new),
            only_after: missing_in(after, &old),
            before: old,
            after: new,
        })
    }

    fn put(&self, p: &mut Project, side: Side) {
        let (arrangement, leaving, coming) = match side {
            Side::Before => (&self.before, &self.only_after, &self.only_before),
            Side::After => (&self.after, &self.only_before, &self.only_after),
        };
        let mut pool: Vec<Terrain> = p
            .terrain
            .take()
            .into_iter()
            .chain(p.other_surfaces.drain(..))
            .filter(|t| !leaving.iter().any(|l| l.name == t.name))
            .chain(coming.iter().cloned())
            .collect();
        let mut take = |name: &str| {
            pool.iter()
                .position(|t| t.name == name)
                .map(|i| pool.swap_remove(i))
        };
        p.terrain = arrangement.reference.as_deref().and_then(&mut take);
        p.other_surfaces = arrangement.others.iter().filter_map(|n| take(n)).collect();
    }

    /// The memory of the surfaces it keeps: their points, triangles and constraints.
    fn estimated_bytes(&self) -> usize {
        self.only_before
            .iter()
            .chain(&self.only_after)
            .map(|t| {
                std::mem::size_of_val(t.points.as_slice())
                    + std::mem::size_of_val(t.tris.as_slice())
                    + std::mem::size_of_val(t.constraints.as_slice())
            })
            .sum()
    }
}

/// What a step may change besides objects and surfaces: the presentation, the library a model
/// assignment names (F15-14e) and the rules.
#[derive(Clone, Debug, PartialEq)]
struct Settings {
    terrain_look: Option<TerrainLook>,
    rules: Option<ReglasValidacion>,
    library: Option<String>,
}

impl Settings {
    fn of(p: &Project) -> Settings {
        Settings {
            terrain_look: p.terrain_look,
            rules: p.reglas_validacion.clone(),
            library: p.biblioteca.clone(),
        }
    }

    fn write(&self, p: &mut Project) {
        p.terrain_look = self.terrain_look;
        p.reglas_validacion = self.rules.clone();
        p.biblioteca = self.library.clone();
    }
}

/// The pinned trees an edit put in or took out of the project (F25-06): on each side, by full
/// reference, the tree it had (`None`: it had none), only for the references whose tree differs.
/// A tree both sides keep is never copied.
#[derive(Clone, Debug, Default)]
struct TreeChange {
    before: Vec<(String, Option<PinnedElement>)>,
    after: Vec<(String, Option<PinnedElement>)>,
}

impl TreeChange {
    fn between(before: &Project, after: &Project) -> Option<TreeChange> {
        let (old, new) = (&before.elementos, &after.elementos);
        let differ: BTreeSet<&String> = old
            .keys()
            .chain(new.keys())
            .filter(|r| old.get(*r) != new.get(*r))
            .collect();
        if differ.is_empty() {
            return None;
        }
        let side = |trees: &BTreeMap<String, PinnedElement>| {
            differ
                .iter()
                .map(|r| ((*r).clone(), trees.get(*r).cloned()))
                .collect()
        };
        Some(TreeChange {
            before: side(old),
            after: side(new),
        })
    }

    fn put(&self, p: &mut Project, side: Side) {
        let trees = match side {
            Side::Before => &self.before,
            Side::After => &self.after,
        };
        for (reference, tree) in trees {
            match tree {
                Some(tree) => p.elementos.insert(reference.clone(), tree.clone()),
                None => p.elementos.remove(reference),
            };
        }
    }

    /// What the trees weigh as saved, plus the bytes of their copies still waiting for a save:
    /// once undone, the step may be the last to hold them.
    fn estimated_bytes(&self) -> usize {
        self.before
            .iter()
            .chain(&self.after)
            .filter_map(|(_, tree)| tree.as_ref())
            .map(|tree| {
                serde_json::to_vec(tree).map_or(0, |v| v.len())
                    + tree.copies.pending.values().map(Vec::len).sum::<usize>()
            })
            .sum()
    }
}

/// One reversible edit.
#[derive(Clone, Debug)]
pub struct Change {
    nodes: VecChange<Node>,
    links: VecChange<Link>,
    journal: VecChange<JournalEntry>,
    before: Counters,
    after: Counters,
    reindex: bool,
    surfaces: Option<SurfaceChange>,
    /// Both sides, only when they differ.
    settings: Option<(Settings, Settings)>,
    trees: Option<TreeChange>,
}

/// The fields the project indices are built from (`indice.rs`).
fn same_node_key(a: &Node, b: &Node) -> bool {
    a.id == b.id && a.code == b.code && a.family == b.family
}

fn same_link_key(a: &Link, b: &Link) -> bool {
    a.id == b.id && a.code == b.code && a.family == b.family && a.from == b.from && a.to == b.to
}

impl Change {
    /// What changed from `before` to `after`.
    pub fn between(before: &Project, after: &Project) -> Change {
        let nodes = VecChange::between(&before.nodes, &after.nodes);
        let links = VecChange::between(&before.links, &after.links);
        let reindex = nodes.moves_index(same_node_key) || links.moves_index(same_link_key);
        Change {
            nodes,
            links,
            journal: VecChange::between(&before.journal, &after.journal),
            before: Counters::of(before),
            after: Counters::of(after),
            reindex,
            surfaces: SurfaceChange::between(before, after),
            settings: Some((Settings::of(before), Settings::of(after))).filter(|(a, b)| a != b),
            trees: TreeChange::between(before, after),
        }
    }

    fn put(&self, p: &mut Project, side: Side) {
        self.nodes.write(&mut p.nodes, side);
        self.links.write(&mut p.links, side);
        self.journal.write(&mut p.journal, side);
        match side {
            Side::Before => self.before.write(p),
            Side::After => self.after.write(p),
        }
        if let Some(surfaces) = &self.surfaces {
            surfaces.put(p, side);
        }
        if let Some((before, after)) = &self.settings {
            match side {
                Side::Before => before.write(p),
                Side::After => after.write(p),
            }
        }
        if let Some(trees) = &self.trees {
            trees.put(p, side);
        }
        if self.reindex {
            p.reindexar();
        }
    }

    /// Serialized size of what this step keeps: an estimate of its memory.
    pub fn estimated_bytes(&self) -> usize {
        fn bytes<T: serde::Serialize>(items: &[(usize, T)]) -> usize {
            items
                .iter()
                .map(|(_, x)| serde_json::to_vec(x).map_or(0, |v| v.len()))
                .sum()
        }
        bytes(&self.nodes.old)
            + bytes(&self.nodes.new)
            + bytes(&self.links.old)
            + bytes(&self.links.new)
            + bytes(&self.journal.old)
            + bytes(&self.journal.new)
            + self
                .surfaces
                .as_ref()
                .map_or(0, SurfaceChange::estimated_bytes)
            + self.trees.as_ref().map_or(0, TreeChange::estimated_bytes)
    }
}

/// One step of the history: the differences of an edit, or both projects of an import.
#[derive(Clone, Debug)]
enum Step {
    Diff(Box<Change>),
    Whole {
        before: Arc<Project>,
        after: Arc<Project>,
    },
}

impl Step {
    fn put(&self, p: &mut Project, side: Side) {
        match (self, side) {
            (Step::Diff(change), side) => change.put(p, side),
            (Step::Whole { before, .. }, Side::Before) => *p = Project::clone(before),
            (Step::Whole { after, .. }, Side::After) => *p = Project::clone(after),
        }
    }

    /// Every pinned tree this step can put back, on either side.
    fn trees(&self) -> Box<dyn Iterator<Item = &PinnedElement> + '_> {
        match self {
            Step::Diff(change) => Box::new(
                change
                    .trees
                    .iter()
                    .flat_map(|t| t.before.iter().chain(&t.after))
                    .filter_map(|(_, tree)| tree.as_ref()),
            ),
            Step::Whole { before, after } => {
                Box::new(before.elementos.values().chain(after.elementos.values()))
            }
        }
    }

    /// The projects of a whole step are shared with the views and the session: they add nothing.
    fn estimated_bytes(&self) -> usize {
        match self {
            Step::Diff(change) => change.estimated_bytes(),
            Step::Whole { .. } => 0,
        }
    }
}

/// Undo and redo stacks of bounded length.
#[derive(Clone, Debug)]
pub struct History {
    undo: VecDeque<Step>,
    redo: Vec<Step>,
    limit: usize,
}

impl Default for History {
    fn default() -> History {
        History::with_limit(DEFAULT_LIMIT)
    }
}

impl History {
    pub fn with_limit(limit: usize) -> History {
        History {
            undo: VecDeque::new(),
            redo: Vec::new(),
            limit,
        }
    }

    /// Records the edit from `before` to `after`. A new edit discards what could be redone.
    pub fn record(&mut self, before: &Project, after: &Project) {
        self.push(Step::Diff(Box::new(Change::between(before, after))));
    }

    /// Records an import, which replaces more than differences track (F18-02): both projects.
    pub fn record_whole(&mut self, before: Arc<Project>, after: Arc<Project>) {
        self.push(Step::Whole { before, after });
    }

    fn push(&mut self, step: Step) {
        self.undo.push_back(step);
        if self.undo.len() > self.limit {
            self.undo.pop_front();
        }
        self.redo.clear();
    }

    /// Takes `p` back one step. `false` if there is nothing to undo.
    pub fn undo(&mut self, p: &mut Project) -> bool {
        let Some(change) = self.undo.pop_back() else {
            return false;
        };
        change.put(p, Side::Before);
        self.redo.push(change);
        true
    }

    /// Replays the last undone step. `false` if there is nothing to redo.
    pub fn redo(&mut self, p: &mut Project) -> bool {
        let Some(change) = self.redo.pop() else {
            return false;
        };
        change.put(p, Side::After);
        self.undo.push_back(change);
        true
    }

    pub fn undo_steps(&self) -> usize {
        self.undo.len()
    }

    pub fn redo_steps(&self) -> usize {
        self.redo.len()
    }

    /// The copies the pinned trees of every kept step cite, undo and redo (F25-06, DAT-01): a save
    /// must keep them, since undoing or redoing brings their trees back.
    pub fn cited_copies(&self) -> UndoCopies {
        UndoCopies::of(self.undo.iter().chain(&self.redo).flat_map(Step::trees))
    }

    /// Estimated memory of every kept step, undo and redo.
    pub fn estimated_bytes(&self) -> usize {
        self.undo
            .iter()
            .chain(&self.redo)
            .map(Step::estimated_bytes)
            .sum()
    }
}
