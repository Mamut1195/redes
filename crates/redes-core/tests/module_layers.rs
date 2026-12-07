//! Module layering of `redes-core` (F15-15, D47).
//!
//! Reads the crate's own sources and builds the graph of `crate::<module>` references between
//! top-level modules (production code only: `tests.rs` files and the trailing `#[cfg(test)] mod`
//! are left out). Three rules guard it so the facade migration (F15-13, F15-14) cannot bring the
//! cycles back:
//!
//! - the bottom layer depends only on what [`BOTTOM_LAYER`] allows;
//! - the edges F15-15 removed stay removed ([`REMOVED_IN_F15_15`]);
//! - the graph is acyclic once the known upward edges ([`KNOWN_UPWARD_EDGES`]) are set aside, and
//!   every one of those still exists, so the list can only shrink.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

/// The bottom layer and the only modules each one may name.
const BOTTOM_LAYER: &[(&str, &[&str])] = &[
    ("geom", &[]),
    ("family_schema", &[]),
    ("family_key", &[]),
    ("base", &["geom"]),
];

/// Edges that closed the cycles F15-15 removed: `model` ↔ `revision`/`validar`/`project_io`
/// (their types moved to `base`; `indice` became `model::indice`). The other one, `families` ↔
/// `families_extra`, went with `families_extra` when the registry became data (F15-03).
const REMOVED_IN_F15_15: &[(&str, &str)] = &[
    ("model", "revision"),
    ("model", "validar"),
    ("model", "project_io"),
];

/// Upward edges that still close a cycle (debt, ticket F15-15b). Each one goes from a module to
/// one that, through some path, depends on it again. Remove an entry when its edge goes away; never
/// add one: move the shared type to a lower module instead, as F15-15 did with `base`.
const KNOWN_UPWARD_EDGES: &[(&str, &str)] = &[
    // The project stores types that live above it (as Observacion did before `base`).
    ("model", "catalogue"),
    ("model", "orthophoto"),
    ("model", "zone"),
    ("catalogue", "ingest"),
    ("error", "envelope"),
    // The terrain and its helpers.
    ("survey_points", "terrain"),
    ("tin_blocks", "terrain"),
    ("terrain", "terrain_file"),
    ("terrain", "terrain_lod"),
    ("terrain", "terrain_tiles"),
    ("terrain_file", "survey"),
    ("terrain_quality", "survey"),
    ("terrain_quality", "terrain_terraces"),
    ("terrain_tiles", "view"),
    ("terrain_contours", "view"),
    ("terrain_contours", "works_window"),
    ("view", "works_window"),
    // The piece library and its baking.
    ("biblioteca", "bake"),
    ("biblioteca", "breakdown"),
    ("biblioteca", "gltf"),
    ("breakdown", "bake"),
    ("bake", "pipe_layout"),
    ("pipe_layout", "gltf"),
    ("scene_lod", "gltf"),
];

type Graph = BTreeMap<String, BTreeSet<String>>;

fn source_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            if path.file_name().is_some_and(|n| n != "tests") {
                rust_files(&path, out);
            }
        } else if path.extension().is_some_and(|e| e == "rs")
            && path.file_name().is_some_and(|n| n != "tests.rs")
        {
            out.push(path);
        }
    }
}

/// The top-level module a source file belongs to (`validar/integrity.rs` → `validar`).
fn top_module(src: &Path, file: &Path) -> Option<String> {
    let first = file.strip_prefix(src).ok()?.components().next()?;
    let name = first.as_os_str().to_str()?.trim_end_matches(".rs");
    (name != "lib").then(|| name.to_string())
}

/// The code without comments and without the unit tests at the end of the file.
fn production_code(text: &str) -> String {
    let mut code = String::new();
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.trim() == "#[cfg(test)]"
            && lines.peek().is_some_and(|next| {
                let next = next.trim_start();
                next.starts_with("mod ") && next.ends_with('{')
            })
        {
            break;
        }
        let without_comment = line.find("//").map_or(line, |at| &line[..at]);
        code.push_str(without_comment);
        code.push('\n');
    }
    code
}

fn leading_ident(s: &str) -> &str {
    let s = s.trim_start();
    let end = s
        .find(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .unwrap_or(s.len());
    &s[..end]
}

/// Every module named after `crate::`, including each branch of `crate::{a, b::c}`.
fn referenced_modules(code: &str) -> BTreeSet<String> {
    let mut found = BTreeSet::new();
    for (at, _) in code.match_indices("crate::") {
        let rest = &code[at + "crate::".len()..];
        if let Some(group) = rest.strip_prefix('{') {
            let mut depth = 0usize;
            let mut start = 0usize;
            for (i, c) in group.char_indices() {
                match c {
                    '{' => depth += 1,
                    '}' if depth == 0 => {
                        found.insert(leading_ident(&group[start..i]).to_string());
                        break;
                    }
                    '}' => depth -= 1,
                    ',' if depth == 0 => {
                        found.insert(leading_ident(&group[start..i]).to_string());
                        start = i + 1;
                    }
                    _ => {}
                }
            }
        } else {
            found.insert(leading_ident(rest).to_string());
        }
    }
    found
}

fn module_graph() -> Graph {
    let src = source_dir();
    let mut files = Vec::new();
    rust_files(&src, &mut files);
    let mut graph = Graph::new();
    for file in &files {
        let Some(module) = top_module(&src, file) else {
            continue;
        };
        let code = production_code(&std::fs::read_to_string(file).unwrap());
        graph
            .entry(module)
            .or_default()
            .extend(referenced_modules(&code));
    }
    let modules: BTreeSet<String> = graph.keys().cloned().collect();
    for (module, deps) in graph.iter_mut() {
        deps.retain(|d| d != module && modules.contains(d));
    }
    graph
}

fn has_edge(graph: &Graph, (from, to): (&str, &str)) -> bool {
    graph.get(from).is_some_and(|deps| deps.contains(to))
}

/// A cycle as a path `a → b → … → a`, if there is one.
fn find_cycle(graph: &Graph) -> Option<Vec<String>> {
    fn visit(
        node: &str,
        graph: &Graph,
        state: &mut BTreeMap<String, bool>,
        path: &mut Vec<String>,
    ) -> Option<Vec<String>> {
        state.insert(node.to_string(), true);
        path.push(node.to_string());
        for next in graph.get(node).into_iter().flatten() {
            match state.get(next) {
                Some(true) => {
                    let start = path.iter().position(|p| p == next).unwrap();
                    let mut cycle = path[start..].to_vec();
                    cycle.push(next.clone());
                    return Some(cycle);
                }
                Some(false) => {}
                None => {
                    if let Some(cycle) = visit(next, graph, state, path) {
                        return Some(cycle);
                    }
                }
            }
        }
        path.pop();
        state.insert(node.to_string(), false);
        None
    }
    let mut state = BTreeMap::new();
    for node in graph.keys() {
        if !state.contains_key(node)
            && let Some(cycle) = visit(node, graph, &mut state, &mut Vec::new())
        {
            return Some(cycle);
        }
    }
    None
}

#[test]
fn the_scan_sees_the_modules_and_their_references() {
    let graph = module_graph();
    for module in [
        "model",
        "base",
        "families",
        "validar",
        "revision",
        "project_io",
    ] {
        assert!(graph.contains_key(module), "no module {module}");
    }
    assert!(!graph.contains_key("lib"));
    assert!(has_edge(&graph, ("revision", "model")));
    assert!(has_edge(&graph, ("model", "base")));
    // `use crate::{a, b::c}` counts both branches.
    assert_eq!(
        referenced_modules("use crate::{geom::{P2, P3}, model};"),
        BTreeSet::from(["geom".to_string(), "model".to_string()])
    );
    assert!(production_code("x // crate::model\n").trim() == "x");
}

#[test]
fn the_bottom_layer_names_only_what_it_is_allowed_to() {
    let graph = module_graph();
    for (module, allowed) in BOTTOM_LAYER {
        let deps = graph
            .get(*module)
            .unwrap_or_else(|| panic!("no module {module}"));
        let extra: Vec<_> = deps
            .iter()
            .filter(|d| !allowed.contains(&d.as_str()))
            .collect();
        assert!(
            extra.is_empty(),
            "{module} is the bottom layer and may only name {allowed:?}, but names {extra:?}"
        );
    }
}

#[test]
fn the_cycles_removed_in_f15_15_do_not_come_back() {
    let graph = module_graph();
    let back: Vec<_> = REMOVED_IN_F15_15
        .iter()
        .filter(|e| has_edge(&graph, **e))
        .collect();
    assert!(
        back.is_empty(),
        "these edges reopen a cycle F15-15 closed: {back:?}; move the shared type to `base` or \
         `family_schema` instead"
    );
}

#[test]
fn modules_form_no_cycle_besides_the_known_upward_edges() {
    let mut graph = module_graph();
    let stale: Vec<_> = KNOWN_UPWARD_EDGES
        .iter()
        .filter(|e| !has_edge(&graph, **e))
        .collect();
    assert!(
        stale.is_empty(),
        "these known upward edges no longer exist: remove them from KNOWN_UPWARD_EDGES: {stale:?}"
    );
    for (from, to) in KNOWN_UPWARD_EDGES {
        if let Some(deps) = graph.get_mut(*from) {
            deps.remove(*to);
        }
    }
    if let Some(cycle) = find_cycle(&graph) {
        panic!(
            "new module cycle: {}; depend downward only (move the shared type to a lower module)",
            cycle.join(" → ")
        );
    }
}

#[test]
fn the_facade_is_the_top_layer() {
    let graph = module_graph();
    assert!(has_edge(&graph, ("api", "model")), "no facade module `api`");
    let below: Vec<_> = graph
        .iter()
        .filter(|(module, deps)| *module != "api" && deps.contains("api"))
        .map(|(module, _)| module)
        .collect();
    assert!(
        below.is_empty(),
        "the facade `api` is the top layer (F15-13, D47), but these modules name it: {below:?}"
    );
}
