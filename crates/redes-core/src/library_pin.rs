//! Pinning library elements (F25-05, F25-06, D130, D132, D136; docs/28 §6.3, §8).
//!
//! An element is looked for in the layers by its reference: it is resolved down to its base
//! pieces once, the parameters of every node that will use it are checked against it, every
//! element of the tree is checked as `biblioteca validar` would, and the project keeps the tree
//! with its layer, exact version and fingerprints, plus a copy of its manifests and models that
//! the save writes beside it.
//!
//! Two callers: the import of a plan pins what each node asks for, and an element that is not
//! there (no layer has it, a version that does not exist, parameters out of range, an element that
//! does not pass its check) leaves the node with its fallback piece and a warning, the import goes
//! on (P19); pinning on request ([`pin_on_request`], `fijar`) refuses with a code of the error
//! table instead, and never changes the project itself.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::base::Component;
use crate::error::{ErrorCode, RedesError};
use crate::library_assembly::{Assembly, Parameters, UsedElement, resolve_assembly_for_uses};
use crate::library_element::{
    ElementCheck, ElementManifest, MANIFEST_FILE, MAX_MANIFEST_BYTES, MAX_MODEL_BYTES,
    check_element,
};
use crate::library_layers::{ElementRef, LayerWarning, Library, VersionRequest, read_up_to};
use crate::library_ref::REFERENCE_FORM;
use crate::model::{Node, Project};
use crate::pinned_element::{
    ElementCopies, NO_BREAKDOWN, NodeElement, PinnedConnection, PinnedElement, PinnedFile,
    PinnedSheet, PinnedTreeElement, copy_folder,
};
use crate::sources::Fuentes;

mod altered;

pub use altered::{AlteredElement, ELEMENT_ALTERED_WARNING, altered_elements};

pub const ELEMENT_NOT_FOUND_WARNING: &str = "W_ELEMENTO_NO_ENCONTRADO";

/// The warnings of pinning, as `redes esquema` publishes them.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[
    (
        ELEMENT_NOT_FOUND_WARNING,
        "importar plan: el elemento que el plan pide para un nodo no está en ninguna capa encendida (o su versión no existe, sus parámetros salen de lo declarado o no pasa `biblioteca validar`); la importación sigue, el nodo se dibuja con su pieza de respaldo, `validar` da `elemento_sin_biblioteca` y la lista de materiales pone «sin dato» (docs/28 §8.4)",
        0,
    ),
    (
        ELEMENT_ALTERED_WARNING,
        "toda orden de la CLI que abre un proyecto con elementos fijados: el índice de la capa encendida anota otra huella para una versión que el proyecto fijó (alguien alteró una versión publicada); el aviso nombra la referencia, los nodos y las dos huellas. El proyecto sigue con su copia, se dibuja y se cuenta igual y no se reescribe nada; `biblioteca validar --capa <raíz>` dice qué cambió en la capa (docs/28 §6.3)",
        0,
    ),
];

static NO_PARAMETERS: Parameters = BTreeMap::new();

/// What pinning did: how many nodes got their element, how many kept the fallback, and what to
/// warn about.
#[derive(Clone, Debug, Default)]
pub struct PinReport {
    pub pinned: usize,
    pub missing: usize,
    pub warnings: Vec<LayerWarning>,
}

/// An element asked for by reference for some nodes (F25-06): what pinning it would write into
/// the project, worked out without changing it.
#[derive(Clone, Debug)]
pub struct PinRequest {
    /// The full reference, with the layer that won: the key of `Project::elementos`.
    pub reference: String,
    /// BLAKE3 of the pinned element's own manifest.
    pub fingerprint: String,
    /// The tree to add to the project; `None` when the project already has it.
    pub tree: Option<PinnedElement>,
    pub warnings: Vec<LayerWarning>,
}

/// Pins `asked` (`[capa/]familia/nombre@MAYOR.MENOR`, exact) for `nodes`, or says why not with a
/// code of the error table and the element and, if it is one node's fault, the node. The tree is
/// resolved once whatever the number of nodes; each node's parameters are checked against the
/// element, and an element that declares its Redes family is only pinned on nodes of it. Without
/// a `library` only a reference with its layer that the project already pinned is found.
pub fn pin_on_request(
    p: &Project,
    sources: &dyn Fuentes,
    library: Option<&Library>,
    asked: &str,
    nodes: &[&Node],
) -> Result<PinRequest, RedesError> {
    let for_nodes = nodes_named(nodes);
    let refused = |refusal: Refusal| refusal.into_error(asked, &for_nodes, library);
    let reference = ElementRef::parse(asked).ok_or_else(|| {
        refused(Refusal::whole(
            ErrorCode::LibraryReference,
            format!("no es una referencia {REFERENCE_FORM}"),
        ))
    })?;
    let VersionRequest::Exact(_) = reference.version else {
        return Err(refused(Refusal::whole(
            ErrorCode::LibraryReference,
            "no fija la versión: se fija una exacta, «@MAYOR.MENOR» (`redes biblioteca lista --versiones` dice cuáles hay)",
        )));
    };
    let uses: Vec<NodeUse> = nodes
        .iter()
        .map(|n| NodeUse {
            code: &n.code,
            family: Some(&n.family),
            parameters: n
                .elemento
                .as_ref()
                .map_or(&NO_PARAMETERS, |e| &e.parameters),
        })
        .collect();
    let mut warnings = Vec::new();
    let pinned = pin(p, sources, library, &reference, &uses, &mut warnings).map_err(refused)?;
    Ok(PinRequest {
        reference: pinned.reference,
        fingerprint: pinned.fingerprint,
        tree: pinned.tree,
        warnings,
    })
}

/// Pins the element of every node that asks for one and has not been looked for yet. Without a
/// `library` only an element the project already pinned by its full reference is found.
pub fn pin_asked_elements(
    p: &mut Project,
    sources: &dyn Fuentes,
    library: Option<&Library>,
) -> PinReport {
    let asked: Vec<(String, NodeElement)> = p
        .nodes
        .iter()
        .filter(|n| !n.deleted)
        .filter_map(|n| Some((n.code.clone(), n.elemento.clone().filter(not_looked_for)?)))
        .collect();
    let mut report = PinReport::default();
    for (code, element) in asked {
        let outcome = pin_for_the_plan(p, sources, library, &code, &element, &mut report.warnings);
        if let Err(why) = &outcome {
            report.missing += 1;
            report.warnings.push(LayerWarning {
                code: ELEMENT_NOT_FOUND_WARNING,
                message: format!(
                    "nodo {code}: «{}» {why}; se dibuja su pieza de respaldo",
                    element.asked
                ),
            });
        } else {
            report.pinned += 1;
        }
        if let Some(e) = p.node_by_code_mut(&code).and_then(|n| n.elemento.as_mut()) {
            match outcome {
                Ok(reference) => e.pinned = Some(reference),
                Err(why) => e.missing = Some(why),
            }
        }
    }
    report
}

fn not_looked_for(e: &NodeElement) -> bool {
    e.pinned.is_none() && e.missing.is_none()
}

/// The full reference the element a plan asks for a node is pinned under, with its tree added
/// to the project, or why it is not found. The plan does not tie the element to the node's family.
fn pin_for_the_plan(
    p: &mut Project,
    sources: &dyn Fuentes,
    library: Option<&Library>,
    code: &str,
    element: &NodeElement,
    warnings: &mut Vec<LayerWarning>,
) -> Result<String, String> {
    let reference = ElementRef::parse(&element.asked)
        .ok_or_else(|| format!("no es una referencia {REFERENCE_FORM}"))?;
    if matches!(reference.version, VersionRequest::Major(_)) {
        return Err(
            "no fija la versión: en el plan va exacta, «@MAYOR.MENOR» (docs/28 §6.2)".to_string(),
        );
    }
    let node = NodeUse {
        code,
        family: None,
        parameters: &element.parameters,
    };
    let pinned = pin(p, sources, library, &reference, &[node], warnings).map_err(|r| r.why)?;
    if let Some(tree) = pinned.tree {
        p.elementos.insert(pinned.reference.clone(), tree);
    }
    Ok(pinned.reference)
}

/// A node that will use the element: its code, its family when the element must be of it, and
/// the parameters it asks for.
struct NodeUse<'a> {
    code: &'a str,
    family: Option<&'a str>,
    parameters: &'a Parameters,
}

/// What pinning a reference found, before the project changes.
struct Pinned {
    reference: String,
    fingerprint: String,
    tree: Option<PinnedElement>,
}

/// Why an element cannot be pinned: the code of the error table, the reason as the import's
/// warning words it, and the node at fault, if it is one node's.
struct Refusal {
    code: ErrorCode,
    why: String,
    node: Option<String>,
    /// What to do about it, when the cause has its own way out.
    hint: Option<&'static str>,
}

impl Refusal {
    fn whole(code: ErrorCode, why: impl Into<String>) -> Refusal {
        Refusal {
            code,
            why: why.into(),
            node: None,
            hint: None,
        }
    }

    /// The error with the element and the node at fault, or else the nodes it was asked for,
    /// without the folders the layers sit in: a message does not show another machine's paths.
    fn into_error(self, asked: &str, for_nodes: &str, library: Option<&Library>) -> RedesError {
        let text = match &self.node {
            Some(code) => format!("nodo {code}: «{asked}» {}", self.why),
            None => format!("«{asked}», pedido para {for_nodes}: {}", self.why),
        };
        let error = RedesError::new(self.code, without_layer_roots(text, library));
        match self.hint {
            Some(hint) => error.with_hint(hint),
            None => error,
        }
    }
}

/// Nodes a refusal names before it says how many more were asked.
const NODES_NAMED: usize = 5;

/// `nodo VL-111` or `nodos VL-111, VL-112…`, the first [`NODES_NAMED`] and how many more.
fn nodes_named(nodes: &[&Node]) -> String {
    let named: Vec<&str> = nodes
        .iter()
        .take(NODES_NAMED)
        .map(|n| n.code.as_str())
        .collect();
    let more = nodes.len().saturating_sub(NODES_NAMED);
    let tail = if more > 0 {
        format!(" y {more} más")
    } else {
        String::new()
    };
    let noun = if nodes.len() == 1 { "nodo" } else { "nodos" };
    format!("{noun} {}{tail}", named.join(", "))
}

/// `text` with the root of every layer replaced by the layer's name.
fn without_layer_roots(text: String, library: Option<&Library>) -> String {
    let layers = library.map_or(&[][..], Library::layers);
    layers.iter().fold(text, |text, layer| {
        let root = layer.root.display().to_string();
        if root.is_empty() {
            text
        } else {
            text.replace(&root, layer.layer.name())
        }
    })
}

/// Resolves `reference` once for every node in `uses` and the tree to pin, if the project does
/// not have it yet; nothing in the project changes.
fn pin(
    p: &Project,
    sources: &dyn Fuentes,
    library: Option<&Library>,
    reference: &ElementRef,
    uses: &[NodeUse],
    warnings: &mut Vec<LayerWarning>,
) -> Result<Pinned, Refusal> {
    let Some(library) = library else {
        let full = reference.to_string();
        return match (reference.layer, p.elementos.get(&full)) {
            (Some(_), Some(kept)) => {
                of_the_family(kept.redes_family.as_deref(), uses)?;
                Ok(Pinned {
                    fingerprint: kept.fingerprint().to_string(),
                    reference: full,
                    tree: None,
                })
            }
            _ => Err(Refusal::whole(
                ErrorCode::LibraryReference,
                "no está: no hay ninguna capa de la biblioteca encendida",
            )),
        };
    };
    let parameters: Vec<&Parameters> = uses.iter().map(|u| u.parameters).collect();
    let assembly =
        resolve_assembly_for_uses(sources, library, reference, &parameters).map_err(|e| {
            Refusal {
                code: e.error.error.code(),
                why: format!("no se puede usar: {}", e.error.error.message()),
                node: e
                    .use_index
                    .and_then(|i| uses.get(i))
                    .map(|u| u.code.to_string()),
                hint: None,
            }
        })?;
    warnings.extend(assembly.warnings.iter().cloned());
    let root = assembly
        .elements
        .get(&assembly.root.key)
        .ok_or_else(|| unresolved_root(&assembly))?;
    of_the_family(root.manifest.redes_family.as_deref(), uses)?;
    let full = assembly.root.key.to_string();
    if let Some(kept) = p.elementos.get(&full) {
        return Ok(Pinned {
            fingerprint: kept.fingerprint().to_string(),
            reference: full,
            tree: None,
        });
    }
    let tree = pinned_tree(sources, &assembly)?;
    Ok(Pinned {
        fingerprint: tree.fingerprint().to_string(),
        reference: full,
        tree: Some(tree),
    })
}

/// What to do when the element is of another family than the node (F25-06, revisar observación 1).
const OTHER_FAMILY_HINT: &str = "Un elemento se fija en nodos de su misma familia: `redes biblioteca lista --versiones` dice la familia de cada elemento y `redes objeto lista --familia <familia>` qué nodos hay de ella. Nada se escribió.";

/// Every node whose family is asked for is of `family`, when the element declares one.
fn of_the_family(family: Option<&str>, uses: &[NodeUse]) -> Result<(), Refusal> {
    let Some(family) = family else {
        return Ok(());
    };
    for node in uses {
        if let Some(own) = node.family
            && own != family
        {
            return Err(Refusal {
                code: ErrorCode::ArgInvalid,
                why: format!(
                    "es de la familia «{family}» y el nodo de «{own}»: un elemento solo se fija en nodos de su familia"
                ),
                node: Some(node.code.to_string()),
                hint: Some(OTHER_FAMILY_HINT),
            });
        }
    }
    Ok(())
}

fn unresolved_root(assembly: &Assembly) -> Refusal {
    Refusal::whole(
        ErrorCode::Internal,
        format!(
            "«{}» no está entre los elementos resueltos",
            assembly.root.key
        ),
    )
}

/// The tree of `assembly` as the project keeps it, with the copy of its files: every element is
/// checked first, and one that does not pass its check is not pinned.
fn pinned_tree(sources: &dyn Fuentes, assembly: &Assembly) -> Result<PinnedElement, Refusal> {
    let root_key = &assembly.root.key;
    let root = assembly
        .elements
        .get(root_key)
        .ok_or_else(|| unresolved_root(assembly))?;
    let others = assembly.elements.values().filter(|e| &e.key != root_key);
    let mut tree = Vec::with_capacity(assembly.elements.len());
    let mut pending = BTreeMap::new();
    let mut counted = None;
    for used in std::iter::once(root).chain(others) {
        let check = refuse_unchecked(sources, used)?;
        counted.get_or_insert_with(|| counted_breakdown(&check));
        tree.push(copied(sources, used, &mut pending)?);
    }
    let (despiece, sin_despiece) = counted.unwrap_or_default();
    let base = pinned_root(&root.manifest);
    let model = root
        .manifest
        .model
        .as_ref()
        .map(|m| format!("{}/{}", copy_folder(&root.fingerprint), slashed(m)));
    Ok(PinnedElement {
        copies: ElementCopies {
            pending: Arc::new(pending),
            opened_beside: None,
            damaged: None,
        },
        model,
        tree,
        sheet: PinnedSheet {
            despiece,
            sin_despiece,
            ..base.sheet
        },
        ..base
    })
}

/// What the bill counts of the pinned element itself (F25-06, D-2 (a)): the rows of its own
/// breakdown when they pass `validar`, else why it is drawn and not counted, without the path of
/// the layer it came from. Its levels below are F25-07.
fn counted_breakdown(check: &ElementCheck) -> (Vec<Component>, Option<String>) {
    let findings: Vec<&str> = check
        .warnings
        .iter()
        .filter(|w| w.code.starts_with(BREAKDOWN_WARNING_PREFIX))
        .map(|w| w.text.as_str())
        .collect();
    let rows = check.manifest.as_ref().map_or(&[][..], |m| &m.breakdown);
    if !findings.is_empty() {
        let why = format!(
            "el despiece del elemento no pasa `biblioteca validar` ({}): se dibuja y no se cuenta",
            findings.join("; ")
        );
        return (Vec::new(), Some(why));
    }
    if rows.is_empty() {
        return (Vec::new(), Some(NO_BREAKDOWN.to_string()));
    }
    (rows.iter().map(Component::from).collect(), None)
}

/// The warnings that keep a breakdown out of the bill.
const BREAKDOWN_WARNING_PREFIX: &str = "W_DESPIECE_";

fn refuse_unchecked(sources: &dyn Fuentes, used: &UsedElement) -> Result<ElementCheck, Refusal> {
    let check = check_element(sources, &used.folder);
    match check.errors.first() {
        None => Ok(check),
        Some(first) => Err(Refusal::whole(
            first.error.code(),
            format!(
                "no pasa `biblioteca validar` («{}»: {} {})",
                used.key,
                first.error.code().as_str(),
                first.error.message()
            ),
        )),
    }
}

/// What the project keeps of the pinned element's own manifest.
fn pinned_root(m: &ElementManifest) -> PinnedElement {
    PinnedElement {
        name: m.name.clone(),
        level: m.level,
        redes_family: m.redes_family.clone(),
        subtype: m.subtype.clone(),
        licence: m.licence.clone(),
        author: m.author.clone(),
        model: None,
        sheet: PinnedSheet {
            material: m.sheet.material.clone(),
            unidad_conteo: m.sheet.count_unit.clone(),
            se_cuenta: m.sheet.counted,
            fuente: m
                .sheet
                .source
                .as_ref()
                .map(|s| format!("{}: {}", s.kind, s.citation)),
            despiece: Vec::new(),
            sin_despiece: None,
        },
        connections: m
            .connections
            .iter()
            .map(|c| PinnedConnection {
                name: c.name.clone(),
                pos: c.pos,
                axis: c.axis,
                dn_mm: c.dn_mm,
                joint: c.joint.clone(),
            })
            .collect(),
        support: m.support.as_ref().map(|s| s.pos),
        tree: Vec::new(),
        copies: ElementCopies::default(),
    }
}

/// One element of the tree with its manifest and models read for the copy.
fn copied(
    sources: &dyn Fuentes,
    used: &UsedElement,
    pending: &mut BTreeMap<String, Vec<u8>>,
) -> Result<PinnedTreeElement, Refusal> {
    let folder = copy_folder(&used.fingerprint);
    let manifest = &used.manifest;
    let named = [
        Some((MANIFEST_FILE, MAX_MANIFEST_BYTES)),
        manifest.model.as_deref().map(|m| (m, MAX_MODEL_BYTES)),
        manifest
            .simple_model
            .as_deref()
            .map(|m| (m, MAX_MODEL_BYTES)),
    ];
    let mut files = Vec::new();
    for (name, cap) in named.into_iter().flatten() {
        let bytes = read_up_to(sources, &used.folder.join(Path::new(name)), cap).map_err(|e| {
            Refusal::whole(
                e.code(),
                format!("no se puede copiar «{}/{name}»: {}", used.key, e.message()),
            )
        })?;
        let path = format!("{folder}/{}", slashed(name));
        files.push(PinnedFile {
            path: path.clone(),
            bytes: bytes.len() as u64,
            blake3: blake3::hash(&bytes).to_hex().to_string(),
        });
        pending.insert(path, bytes);
    }
    Ok(PinnedTreeElement {
        reference: used.key.to_string(),
        level: manifest.level,
        fingerprint: used.fingerprint.clone(),
        files,
    })
}

fn slashed(name: &str) -> String {
    name.replace('\\', "/")
}

#[cfg(test)]
mod tests;
