//! Pinning the library elements a plan names (F25-05, D130, D132; docs/28 §6.3, §8).
//!
//! After a plan is read, each node that asks for an element is looked for in the layers: the
//! element is resolved down to its base pieces with the node's parameters, every element of the
//! tree is checked as `biblioteca validar` would, and the project keeps the tree with its layer,
//! exact version and fingerprints, plus a copy of its manifests and models that the save writes
//! beside it. An element that is not there (no layer has it, a version that does not exist,
//! parameters out of range, an element that does not pass its check) leaves the node with its
//! fallback piece and a warning: the import goes on (P19).

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use crate::library_assembly::{Assembly, UsedElement, resolve_assembly};
use crate::library_element::{
    ElementManifest, MANIFEST_FILE, MAX_MANIFEST_BYTES, MAX_MODEL_BYTES, check_element,
};
use crate::library_layers::{ElementRef, LayerWarning, Library, VersionRequest, read_up_to};
use crate::library_ref::REFERENCE_FORM;
use crate::model::Project;
use crate::pinned_element::{
    ElementCopies, NodeElement, PinnedConnection, PinnedElement, PinnedFile, PinnedSheet,
    PinnedTreeElement, copy_folder,
};
use crate::sources::Fuentes;

pub const ELEMENT_NOT_FOUND_WARNING: &str = "W_ELEMENTO_NO_ENCONTRADO";

/// The warnings of pinning, as `redes esquema` publishes them.
pub const WARNING_CODES: &[(&str, &str, i32)] = &[(
    ELEMENT_NOT_FOUND_WARNING,
    "importar plan: el elemento que el plan pide para un nodo no está en ninguna capa encendida (o su versión no existe, sus parámetros salen de lo declarado o no pasa `biblioteca validar`); la importación sigue, el nodo se dibuja con su pieza de respaldo, `validar` da `elemento_sin_biblioteca` y la lista de materiales pone «sin dato» (docs/28 §8.4)",
    0,
)];

/// What pinning did: how many nodes got their element, how many kept the fallback, and what to
/// warn about.
#[derive(Clone, Debug, Default)]
pub struct PinReport {
    pub pinned: usize,
    pub missing: usize,
    pub warnings: Vec<LayerWarning>,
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
        let outcome = pin(p, sources, library, &element, &mut report.warnings);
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

/// The full reference the element of a node is pinned under, or why it is not found.
fn pin(
    p: &mut Project,
    sources: &dyn Fuentes,
    library: Option<&Library>,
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
    let Some(library) = library else {
        let full = reference.to_string();
        return match reference.layer {
            Some(_) if p.elementos.contains_key(&full) => Ok(full),
            _ => Err("no está: no hay ninguna capa de la biblioteca encendida".to_string()),
        };
    };
    let assembly = resolve_assembly(sources, library, &reference, &element.parameters)
        .map_err(|e| format!("no se puede usar: {}", e.error.message()))?;
    warnings.extend(assembly.warnings.iter().cloned());
    let full = assembly.root.key.to_string();
    if !p.elementos.contains_key(&full) {
        let pinned = pinned_tree(sources, &assembly)?;
        p.elementos.insert(full.clone(), pinned);
    }
    Ok(full)
}

/// The tree of `assembly` as the project keeps it, with the copy of its files: every element is
/// checked first, and one that does not pass its check is not pinned.
fn pinned_tree(sources: &dyn Fuentes, assembly: &Assembly) -> Result<PinnedElement, String> {
    let root_key = &assembly.root.key;
    let root = assembly
        .elements
        .get(root_key)
        .ok_or_else(|| format!("«{root_key}» no está entre los elementos resueltos"))?;
    let others = assembly.elements.values().filter(|e| &e.key != root_key);
    let mut tree = Vec::with_capacity(assembly.elements.len());
    let mut pending = BTreeMap::new();
    for used in std::iter::once(root).chain(others) {
        refuse_unchecked(sources, used)?;
        tree.push(copied(sources, used, &mut pending)?);
    }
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
        ..pinned_root(&root.manifest)
    })
}

fn refuse_unchecked(sources: &dyn Fuentes, used: &UsedElement) -> Result<(), String> {
    let check = check_element(sources, &used.folder);
    match check.errors.first() {
        None => Ok(()),
        Some(first) => Err(format!(
            "no pasa `biblioteca validar` («{}»: {} {})",
            used.key,
            first.error.code().as_str(),
            first.error.message()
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
) -> Result<PinnedTreeElement, String> {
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
        let bytes = read_up_to(sources, &used.folder.join(Path::new(name)), cap)
            .map_err(|e| format!("no se puede copiar «{}/{name}»: {}", used.key, e.message()))?;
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
