//! `W_ELEMENTO_ALTERADO` (F25-06, D-1 (a); docs/28 §6.3): a layer whose index writes down another
//! fingerprint for a version the project pinned. Published versions do not change, so someone
//! altered it; the project keeps its own copy, is drawn and counted the same, and nothing is
//! rewritten.
//!
//! Only the index of each layer a pinned element comes from is read, once, and the element's
//! manifest is looked for, never opened, nor the layer walked: bytes changed without reindexing are
//! what `biblioteca validar --capa` finds. A layer without a folder, without a readable index or
//! without the element tells nothing, and nothing is warned.

use std::collections::{BTreeMap, BTreeSet};

use crate::library_layers::{
    ElementRef, IndexedFingerprints, Layer, LayerWarning, LibraryRoots, Version, VersionRequest,
};
use crate::model::Project;
use crate::sources::Fuentes;

pub const ELEMENT_ALTERED_WARNING: &str = "W_ELEMENTO_ALTERADO";

/// A pinned element whose layer's index gives another fingerprint for the same version.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AlteredElement {
    /// The full reference, with its layer and exact version.
    pub reference: String,
    /// The codes of the live nodes whose pinned tree holds it.
    pub nodes: Vec<String>,
    /// The fingerprint the project pinned.
    pub pinned: String,
    /// The fingerprint the layer's index writes down now.
    pub in_layer: String,
}

impl AlteredElement {
    /// The warning, which never names the layer's folder.
    pub fn warning(&self) -> LayerWarning {
        let layer = ElementRef::parse(&self.reference)
            .and_then(|r| r.layer)
            .map_or("", Layer::name);
        LayerWarning {
            code: ELEMENT_ALTERED_WARNING,
            message: format!(
                "«{}» ({}): el proyecto lo fijó con la huella {} y la capa {layer} anota {} para la misma versión; el proyecto sigue con su copia, se dibuja y se cuenta igual, y no se reescribe nada",
                self.reference,
                self.nodes.join(", "),
                self.pinned,
                self.in_layer
            ),
        }
    }
}

/// Every element of every pinned tree of `p` whose layer, among `roots`, indexes another
/// fingerprint for its version. Reads each layer's index at most once, and nothing at all for a
/// project without pinned trees or without layers.
pub fn altered_elements(
    p: &Project,
    sources: &dyn Fuentes,
    roots: &LibraryRoots,
) -> Vec<AlteredElement> {
    let mut indexes: BTreeMap<Layer, Option<IndexedFingerprints>> = BTreeMap::new();
    let mut altered = Vec::new();
    for ((reference, pinned), nodes) in pinned_elements(p) {
        let Some((layer, id, version)) = exact_key(&reference) else {
            continue;
        };
        let Some(root) = roots.root(layer) else {
            continue;
        };
        let index = indexes
            .entry(layer)
            .or_insert_with(|| IndexedFingerprints::read(sources, root));
        let Some(in_layer) = index
            .as_ref()
            .and_then(|index| index.of(sources, &id, version))
        else {
            continue;
        };
        if in_layer != pinned {
            altered.push(AlteredElement {
                reference,
                nodes: nodes.into_iter().collect(),
                pinned,
                in_layer: in_layer.to_string(),
            });
        }
    }
    altered
}

/// Each element of the pinned trees by reference and pinned fingerprint, with the live nodes whose
/// tree holds it.
fn pinned_elements(p: &Project) -> BTreeMap<(String, String), BTreeSet<String>> {
    let mut users: BTreeMap<&str, BTreeSet<String>> = BTreeMap::new();
    for node in p.nodes.iter().filter(|n| !n.deleted) {
        if let Some(pinned) = node.elemento.as_ref().and_then(|e| e.pinned.as_deref()) {
            users.entry(pinned).or_default().insert(node.code.clone());
        }
    }
    let mut elements: BTreeMap<(String, String), BTreeSet<String>> = BTreeMap::new();
    for (key, tree) in &p.elementos {
        let nodes = users.get(key.as_str()).cloned().unwrap_or_default();
        for element in &tree.tree {
            elements
                .entry((element.reference.clone(), element.fingerprint.clone()))
                .or_default()
                .extend(nodes.iter().cloned());
        }
    }
    elements
}

/// The layer, the identity and the exact version of a full reference.
fn exact_key(reference: &str) -> Option<(Layer, String, Version)> {
    let parsed = ElementRef::parse(reference)?;
    let VersionRequest::Exact(version) = parsed.version else {
        return None;
    };
    Some((parsed.layer?, parsed.id, version))
}
