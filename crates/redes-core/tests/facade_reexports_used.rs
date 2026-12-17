//! Every name `api` re-exports is used by the production code of the CLI or the app (retro 17/12,
//! rule `reexportacion-con-uso` of docs/fabrica/determinismo.md; class `arq/contrato-roto`).
//!
//! The facade is the CLI's and the app's door (`facade_only.rs`); a name only the core's own tests
//! use widens it for nobody. Reads the `pub use crate::…` items of `src/api.rs` (an alias counts by
//! its new name) and looks for each name as an identifier in the production code of
//! `redes-cli/src` and `redes-app/src`: comments, strings and `use` items do not count (an import
//! that nothing calls is not a use), and neither do the tests (`tests.rs`, `tests/` folders and every
//! `#[test]` or `#[cfg(test)]` item, wherever it sits in the file). The names unused on 17/12 are
//! listed below, and the list only shrinks.
//!
//! What it does not catch: a re-exported name spelled like another identifier of the CLI or the app
//! (`build`, `Scene`, `Informe`…) counts as used.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

/// The source folders whose production code must use what `api` re-exports, relative to `crates/`.
const SCANNED: &[&str] = &["redes-cli/src", "redes-app/src"];

/// Re-exports no production code of the CLI or the app used on 17/12, as `module::name` (`api`'s
/// root has no module). The list only shrinks: a re-export nobody uses is removed (a core test
/// imports from the core's own module), never added here.
const KNOWN_UNUSED: &[&str] = &[
    "DeliveryFormat",
    "Fingerprint",
    "exit_for",
    "COTA_SOLERA",
    "NO_DECLARED_HEIGHTS",
    "CopyNotRemoved",
    "find_upwards_in",
    "abrir_de",
    "guardar_si_no_cambio",
    "guardar_en",
    "ESQUEMA_RESCATE",
    "leer_rescate_de",
    "borrar_rescate_en",
    "escribir_rescate_en",
    "Importados",
    "FuentesMemoria",
    "Lectura",
    "MemoryStorage",
    "StorageLock",
    "StoredFile",
    "History",
    "lote::CommandField",
    "lote::CommandSpec",
    "lote::apply_batch",
    "validar::REDES_REFERENCE",
    "perfil::SurfaceLine",
    "perfil::colector_de",
    "cantidades::quantity_text",
    "cantidades::GRID_OF_PROJECT_CRS",
    "cantidades::de_modelos",
    "cantidades::longitudes",
    "cantidades::node_weight",
    "cantidades::pesos",
    "inspector::object_card_in",
    "inspector::DECLARED_LENGTH",
    "inspector::FROM_DECLARED_VERTICES_3D",
    "inspector::FROM_DECLARED_VERTICES_PLAN",
    "inspector::FROM_DESIGN_ELEVATIONS",
    "inspector::FROM_PIECE_MESH",
    "inspector::SOME_DELIVERY",
    "inspector::delivery_source",
    "exportar::GlbWritten",
    "exportar::CONTOUR_LABEL_LAYER",
    "exportar::DrawnProfile",
    "exportar::DxfExtras",
    "exportar::DxfWritten",
    "exportar::GeojsonWritten",
    "exportar::PROFILE_GRID_LAYER",
    "exportar::PROFILE_GROUND_LAYER",
    "exportar::PROFILE_TABLE_LAYER",
    "exportar::PROFILE_TITLE_LAYER",
    "exportar::PlanSymbol",
    "exportar::PlanWritten",
    "exportar::SURVEY_EDGE_LAYER",
    "exportar::TerrainMesh",
    "exportar::dxf_text",
    "exportar::geojson_text",
    "exportar::plan_text",
    "exportar::profiles_text",
    "exportar::exportar_glb",
    "escena::fallback_drawing_notes",
    "escena::build_opts",
    "escena::EDGE_LEVEL",
    "escena::Footprint",
    "terreno::SurfaceImport",
    "terreno::SurfacePoint",
    "terreno::suavizado::MAX_OFFSET_M",
    "terreno::suavizado::MIN_SPLIT_EDGE_M",
    "terreno::teselas::TERRAIN_TOLERANCE_PX",
    "terreno::teselas::TERRAIN_TRIANGLE_BUDGET",
    "ortofoto::Rgba",
    "ortofoto::OrthoReport",
    "importar::ImportReport",
    "importar::SurveyReport",
    "catalogo::CatalogueReport",
    "familias::Category",
    "familias::find_topic_sheets",
    "biblioteca::ORIGIN_DESIGN",
    "biblioteca::ORIGIN_NONE",
    "biblioteca::ORIGIN_RECIPE",
    "biblioteca::ORIGIN_RECIPE_CITED",
    "biblioteca::ORIGIN_RECIPE_UNSOURCED",
    "biblioteca::ORIGIN_RIM_MINUS_INVERT",
    "biblioteca::ORIGINS_EXTRA",
    "biblioteca::ParamSource",
    "biblioteca::baked_entry",
    "biblioteca::origin_is_sourced",
    "biblioteca::piece_origins",
    "biblioteca::piece_source",
    "biblioteca::PROJECT_LIBRARY_SCHEMA",
    "biblioteca::anclas_normalizadas",
    "biblioteca::color_sugerido",
    "biblioteca::normalizar_glb",
    "biblioteca::glb_desde_vertices",
    "biblioteca::AssemblyComponent",
    "biblioteca::ElementKey",
    "biblioteca::MAX_ASSEMBLY_DEPTH",
    "biblioteca::MAX_RESOLVED_INSTANCES",
    "biblioteca::RouteStep",
    "biblioteca::Transform",
    "biblioteca::ElementError",
    "biblioteca::ElementWarning",
    "biblioteca::SOURCE_FOLDER",
    "biblioteca::COMPANY_ELEMENTS_DIR",
    "biblioteca::INDEX_SCHEMA",
    "biblioteca::Imported",
    "biblioteca::LayerCheck",
    "biblioteca::OFFICIAL_PACKAGE_DIR",
    "biblioteca::RECIPE_CONTRACT_SUFFIX",
    "biblioteca::Resolution",
    "biblioteca::Resolved",
    "biblioteca::VersionRequest",
    "biblioteca::SHADOWED_WARNING",
    "biblioteca::UNREADABLE_ELEMENT_WARNING",
    "biblioteca::ImportedPiece",
    "biblioteca::ELEMENT_NOT_FOUND_WARNING",
    "biblioteca::ELEMENT_EXTRA",
    "biblioteca::ELEMENT_PIECE_PREFIX",
    "biblioteca::ElementPlacement",
    "biblioteca::draws_element",
    "biblioteca::element_placement",
    "biblioteca::pinned_element_of",
    "biblioteca::REFERENCE_FORM",
    "biblioteca::NodeElement",
    "biblioteca::PINNED_ELEMENTS_DIR",
    "biblioteca::PinnedConnection",
    "biblioteca::PinnedElement",
    "biblioteca::PinnedSheet",
    "biblioteca::UnusedPiece",
    "escena_blender::BLENDER_SCENE_SCHEMA",
    "escena_blender::LocalCoordinates",
    "escena_blender::SceneSummary",
    "ifc::IFC_RELEASE",
    "ifc::IFC_SCENE_SCHEMA",
    "ifc::IfcClass",
    "ifc::IfcSummary",
    "ifc::PROXY_ENTITY",
    "ifc::UnreadableStage",
    "ifc::ifc_class",
];

fn crates_dir() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .unwrap()
        .to_path_buf()
}

fn rust_files(dir: &Path, out: &mut Vec<PathBuf>) {
    let mut entries: Vec<_> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    entries.sort();
    for path in entries {
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
        if path.is_dir() {
            if name != "tests" {
                rust_files(&path, out);
            }
        } else if name.ends_with(".rs") && name != "tests.rs" {
            out.push(path);
        }
    }
}

/// The source with comments, string literals and char literals blanked (newlines kept), so what is
/// left is code and its braces match.
fn mask(text: &str) -> Vec<char> {
    let chars: Vec<char> = text.chars().collect();
    let mut masked = chars.clone();
    let blank = |masked: &mut Vec<char>, from: usize, to: usize| {
        for c in &mut masked[from..to.min(chars.len())] {
            if *c != '\n' {
                *c = ' ';
            }
        }
    };
    let mut i = 0;
    while i < chars.len() {
        let c = chars[i];
        let next = chars.get(i + 1).copied();
        let after_word = i > 0 && (chars[i - 1].is_alphanumeric() || chars[i - 1] == '_');
        if c == '/' && next == Some('/') {
            let end = (i..chars.len())
                .find(|&j| chars[j] == '\n')
                .unwrap_or(chars.len());
            blank(&mut masked, i, end);
            i = end;
        } else if c == '/' && next == Some('*') {
            let end = (i + 2..chars.len())
                .find(|&j| chars[j] == '*' && chars.get(j + 1) == Some(&'/'))
                .map_or(chars.len(), |j| j + 2);
            blank(&mut masked, i, end);
            i = end;
        } else if c == 'r' && !after_word && matches!(next, Some('"') | Some('#')) {
            let hashes = chars[i + 1..].iter().take_while(|&&h| h == '#').count();
            let open = i + 1 + hashes;
            if chars.get(open) != Some(&'"') {
                i += 1;
                continue;
            }
            let close = (open + 1..chars.len())
                .find(|&j| chars[j] == '"' && (1..=hashes).all(|k| chars.get(j + k) == Some(&'#')))
                .unwrap_or(chars.len());
            blank(&mut masked, open + 1, close);
            i = close + 1 + hashes;
        } else if c == '"' {
            let mut j = i + 1;
            while j < chars.len() && chars[j] != '"' {
                j += if chars[j] == '\\' { 2 } else { 1 };
            }
            blank(&mut masked, i + 1, j);
            i = j + 1;
        } else if c == '\'' && next == Some('\\') {
            let close = (i + 2..chars.len())
                .find(|&j| chars[j] == '\'')
                .unwrap_or(chars.len());
            blank(&mut masked, i + 1, close);
            i = close + 1;
        } else if c == '\'' && chars.get(i + 2) == Some(&'\'') {
            blank(&mut masked, i + 1, i + 2);
            i += 3;
        } else {
            i += 1;
        }
    }
    masked
}

fn is_ident(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

/// Offsets where the word `word` starts in the masked source.
fn find_word(masked: &[char], word: &str) -> Vec<usize> {
    let word: Vec<char> = word.chars().collect();
    (0..masked.len().saturating_sub(word.len() - 1))
        .filter(|&i| {
            masked[i..i + word.len()] == word[..]
                && (i == 0 || !is_ident(masked[i - 1]))
                && masked.get(i + word.len()).is_none_or(|&c| !is_ident(c))
        })
        .collect()
}

/// Offsets where `needle` starts in the masked source.
fn find_all(masked: &[char], needle: &str) -> Vec<usize> {
    let needle: Vec<char> = needle.chars().collect();
    (0..masked.len().saturating_sub(needle.len() - 1))
        .filter(|&i| masked[i..i + needle.len()] == needle[..])
        .collect()
}

/// The offset just past the brace that closes the one at `open`.
fn matching_close(masked: &[char], open: usize) -> usize {
    let mut depth = 0usize;
    for (j, &c) in masked.iter().enumerate().skip(open) {
        if c == '{' {
            depth += 1;
        } else if c == '}' {
            depth -= 1;
            if depth == 0 {
                return j + 1;
            }
        }
    }
    masked.len()
}

/// The item after a test attribute ends at its first `;` or at the close of its body, whichever
/// comes first outside parentheses and brackets.
fn item_end(masked: &[char], from: usize) -> usize {
    let mut nesting = 0usize;
    for (j, &c) in masked.iter().enumerate().skip(from) {
        match c {
            '(' | '[' => nesting += 1,
            ')' | ']' => nesting = nesting.saturating_sub(1),
            ';' if nesting == 0 => return j + 1,
            '{' if nesting == 0 => return matching_close(masked, j),
            _ => {}
        }
    }
    masked.len()
}

/// The identifiers of a run of code, in order.
fn identifiers(code: &[char]) -> Vec<String> {
    let mut found = Vec::new();
    let mut i = 0;
    while i < code.len() {
        if is_ident(code[i]) && (i == 0 || !is_ident(code[i - 1])) {
            let end = (i..code.len())
                .find(|&j| !is_ident(code[j]))
                .unwrap_or(code.len());
            found.push(code[i..end].iter().collect());
            i = end;
        } else {
            i += 1;
        }
    }
    found
}

/// The identifiers that production code names: outside test items and outside `use` items, plus
/// the original of every `use … as alias` (calling the alias uses it).
fn used_identifiers(text: &str) -> BTreeSet<String> {
    let mut masked = mask(text);
    for attribute in ["#[test]", "#[cfg(test)]"] {
        for at in find_all(&masked, attribute) {
            let end = item_end(&masked, at + attribute.chars().count());
            masked[at..end].iter_mut().for_each(|c| *c = ' ');
        }
    }
    let mut aliases = Vec::new();
    for at in find_word(&masked, "use") {
        let end = (at..masked.len())
            .find(|&j| masked[j] == ';')
            .map_or(masked.len(), |j| j + 1);
        let words = identifiers(&masked[at..end]);
        for triple in words.windows(3) {
            if triple[1] == "as" {
                aliases.push((triple[0].clone(), triple[2].clone()));
            }
        }
        masked[at..end].iter_mut().for_each(|c| *c = ' ');
    }
    let mut used: BTreeSet<String> = identifiers(&masked).into_iter().collect();
    for (original, alias) in aliases {
        if used.contains(&alias) {
            used.insert(original);
        }
    }
    used
}

/// The names `api` re-exports, as `module::name` (the root's without a module): the leaves of every
/// `pub use crate::…;` tree, each by its alias when it has one.
fn reexports(api: &str) -> Vec<String> {
    let masked = mask(api);
    let tokens = tokens(&masked);
    let mut names = Vec::new();
    let mut modules: Vec<(String, usize)> = Vec::new();
    let mut depth = 0usize;
    let mut i = 0;
    while i < tokens.len() {
        match tokens[i].as_str() {
            "{" => depth += 1,
            "}" => {
                if modules.last().is_some_and(|&(_, d)| d == depth) {
                    modules.pop();
                }
                depth -= 1;
            }
            "mod" if tokens.get(i + 2).is_some_and(|t| t == "{") => {
                modules.push((tokens[i + 1].clone(), depth + 1));
            }
            "use" if i > 0 && tokens[i - 1] == "pub" => {
                let end = (i..tokens.len())
                    .find(|&j| tokens[j] == ";")
                    .unwrap_or(tokens.len());
                let prefix: Vec<&str> = modules.iter().map(|(m, _)| m.as_str()).collect();
                for leaf in use_leaves(&tokens[i + 1..end]) {
                    names.push(
                        prefix
                            .iter()
                            .copied()
                            .chain([leaf.as_str()])
                            .collect::<Vec<_>>()
                            .join("::"),
                    );
                }
                i = end;
            }
            _ => {}
        }
        i += 1;
    }
    names
}

/// Identifiers and the punctuation a `use` tree and a `mod` block are made of.
fn tokens(masked: &[char]) -> Vec<String> {
    let mut out = Vec::new();
    let mut i = 0;
    while i < masked.len() {
        let c = masked[i];
        if is_ident(c) {
            let end = (i..masked.len())
                .find(|&j| !is_ident(masked[j]))
                .unwrap_or(masked.len());
            out.push(masked[i..end].iter().collect());
            i = end;
        } else {
            if matches!(c, '{' | '}' | ';' | ',') {
                out.push(c.to_string());
            }
            i += 1;
        }
    }
    out
}

/// The names a `use` tree brings in: a path's last segment before `,`, `}` or the end, or the alias
/// after `as`; `self` is skipped.
fn use_leaves(tree: &[String]) -> Vec<String> {
    let mut leaves = Vec::new();
    for (j, token) in tree.iter().enumerate() {
        if matches!(token.as_str(), "{" | "}" | "," | "as" | "self") {
            continue;
        }
        let next = tree.get(j + 1).map(String::as_str);
        if tree.get(j.wrapping_sub(1)).is_some_and(|t| t == "as") {
            leaves.push(token.clone());
        } else if matches!(next, None | Some(",") | Some("}")) {
            leaves.push(token.clone());
        }
    }
    leaves
}

fn last_segment(path: &str) -> &str {
    path.rsplit("::").next().unwrap_or(path)
}

/// The re-exports of `api` that no production code of the CLI or the app names.
fn unused_reexports() -> Vec<String> {
    let crates = crates_dir();
    let api = std::fs::read_to_string(crates.join("redes-core/src/api.rs")).unwrap();
    let exported = reexports(&api);
    assert!(
        exported.len() > 300,
        "the scan of api.rs found too few re-exports"
    );
    let mut files = Vec::new();
    for dir in SCANNED {
        rust_files(&crates.join(dir), &mut files);
    }
    assert!(files.len() > 50, "the scan found too few sources");
    let mut used = BTreeSet::new();
    for file in &files {
        used.extend(used_identifiers(&std::fs::read_to_string(file).unwrap()));
    }
    exported
        .into_iter()
        .filter(|name| !used.contains(last_segment(name)))
        .collect()
}

#[test]
fn every_name_the_facade_reexports_is_used_by_the_cli_or_the_app() {
    let unused = unused_reexports();
    let new: Vec<&String> = unused
        .iter()
        .filter(|name| !KNOWN_UNUSED.contains(&name.as_str()))
        .collect();
    let now_used: Vec<&&str> = KNOWN_UNUSED
        .iter()
        .filter(|name| !unused.iter().any(|u| u == *name))
        .collect();
    assert!(
        new.is_empty(),
        "redes_core::api re-exports names no production code of the CLI or the app uses: {new:?}. \
         Remove the re-export from crates/redes-core/src/api.rs (a core test imports the name from \
         its own module, redes_core::<module>::<name>) or use it from the CLI or the app; do not add \
         it to KNOWN_UNUSED"
    );
    assert!(
        now_used.is_empty(),
        "these re-exports are used now or gone from api: take them out of KNOWN_UNUSED: {now_used:?}"
    );
}

#[test]
fn the_reexport_scan_reads_aliases_modules_and_nested_trees() {
    let api = r#"
//! pub use crate::in_a_comment;
pub use crate::VERSION;
pub use crate::a::{One, two as Two, b::{Three, self}};
pub mod sub {
    pub use crate::c::Four;
    pub mod deep {
        pub use crate::d::{Five};
    }
    pub use crate::e::Six;
}
#[cfg(feature = "x")]
pub mod other { pub use crate::f::Seven; }
"#;
    assert_eq!(
        reexports(api),
        [
            "VERSION",
            "One",
            "Two",
            "Three",
            "sub::Four",
            "sub::deep::Five",
            "sub::Six",
            "other::Seven"
        ]
    );
}

#[test]
fn the_use_scan_skips_imports_tests_comments_and_strings_but_not_code_after_a_test_module() {
    let source = r##"
use redes_core::api::inspector::{only_imported, aliased as short, idle as unused_alias};
fn f() {
    called();
    short();
    // in_a_comment();
    let _ = "in_a_string";
}
#[cfg(test)]
mod tests {
    fn g() { in_a_test_module(); }
}
#[test]
fn t() { in_a_test(); }
fn after() { after_the_tests(); }
"##;
    let used = used_identifiers(source);
    for name in ["called", "aliased", "short", "after_the_tests"] {
        assert!(used.contains(name), "{name} should count as used");
    }
    for name in [
        "only_imported",
        "idle",
        "unused_alias",
        "in_a_comment",
        "in_a_string",
        "in_a_test_module",
        "in_a_test",
    ] {
        assert!(!used.contains(name), "{name} should not count as used");
    }
}
