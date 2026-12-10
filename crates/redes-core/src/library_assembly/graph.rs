//! The elements an assembly uses, each read once: found in the layers, its manifest read, its
//! components found in turn. What does not depend on parameters is settled here, before any
//! instance is built: the cycles, the levels, the joins, the depth and how many instances each
//! element resolves to.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use super::{AssemblyError, ElementKey, MAX_ASSEMBLY_DEPTH, MAX_RESOLVED_INSTANCES};
use crate::base::Fingerprint;
use crate::error::ErrorCode;
use crate::library_element::{
    ELEMENT_SCHEMA, ElementManifest, MANIFEST_FILE, MAX_MANIFEST_BYTES, component_problems,
    joined_component,
};
use crate::library_layers::{ElementRef, LayerWarning, Library, Version, read_up_to};
use crate::sources::Fuentes;

/// One element the assembly uses, with what resolving it found.
#[derive(Clone, Debug)]
pub struct UsedElement {
    pub key: ElementKey,
    pub folder: PathBuf,
    /// BLAKE3 of the bytes of its `elemento.json`, as read.
    pub fingerprint: String,
    pub manifest: ElementManifest,
    /// The element each component names, in the manifest's order.
    pub children: Vec<ElementKey>,
    /// Reference hops from it down to its deepest base piece.
    pub height: usize,
    /// Instances its components resolve to all the way down: each component's quantity times one
    /// plus what that component resolves to.
    pub instances_below: u64,
}

impl UsedElement {
    pub fn manifest_path(&self) -> PathBuf {
        self.folder.join(MANIFEST_FILE)
    }
}

/// Where a reference was written: the manifest and its field (none for the reference asked).
#[derive(Clone, Copy)]
struct Written<'a> {
    file: Option<&'a Path>,
    field: &'a str,
}

impl Written<'_> {
    fn error(&self, code: ErrorCode, text: impl AsRef<str>) -> AssemblyError {
        AssemblyError::new(code, self.file, self.field, text)
    }
}

pub(super) struct Graph<'a> {
    sources: &'a dyn Fuentes,
    library: &'a Library,
    pub(super) elements: BTreeMap<ElementKey, UsedElement>,
    found: BTreeMap<String, (ElementKey, PathBuf)>,
    pub(super) warnings: Vec<LayerWarning>,
}

impl<'a> Graph<'a> {
    pub(super) fn new(sources: &'a dyn Fuentes, library: &'a Library) -> Graph<'a> {
        Graph {
            sources,
            library,
            elements: BTreeMap::new(),
            found: BTreeMap::new(),
            warnings: Vec::new(),
        }
    }

    /// Reads the element `reference` names and every element below it.
    pub(super) fn root(&mut self, reference: &ElementRef) -> Result<ElementKey, AssemblyError> {
        let asked = Written {
            file: None,
            field: "ref",
        };
        let (key, folder) = self.find(reference, asked)?;
        self.visit(&key, &folder, asked, &mut Vec::new())?;
        Ok(key)
    }

    pub(super) fn used(&self, key: &ElementKey) -> Result<&UsedElement, AssemblyError> {
        self.elements.get(key).ok_or_else(|| unread(key))
    }

    /// The element `reference` resolves to in the layers and its folder.
    fn find(
        &mut self,
        reference: &ElementRef,
        at: Written,
    ) -> Result<(ElementKey, PathBuf), AssemblyError> {
        let text = reference.to_string();
        if let Some(found) = self.found.get(&text) {
            return Ok(found.clone());
        }
        let resolution = self.library.resolve(self.sources, reference);
        for warning in resolution.warnings {
            if !self.warnings.contains(&warning) {
                self.warnings.push(warning);
            }
        }
        let Some(resolved) = resolution.found else {
            return Err(at.error(
                ErrorCode::LibraryReference,
                format!(
                    "«{reference}» no está en las capas encendidas (`redes biblioteca lista --versiones` dice qué versiones hay)"
                ),
            ));
        };
        let version = Version::parse(&resolved.entry.version).ok_or_else(|| {
            at.error(
                ErrorCode::Internal,
                format!("la capa dio la versión «{}»", resolved.entry.version),
            )
        })?;
        let key = ElementKey {
            layer: resolved.layer,
            id: resolved.entry.id,
            version,
        };
        let found = (key, resolved.folder);
        self.found.insert(text, found.clone());
        Ok(found)
    }

    /// Reads `key` and its components, depth first; `path` holds the elements above it.
    fn visit(
        &mut self,
        key: &ElementKey,
        folder: &Path,
        at: Written,
        path: &mut Vec<ElementKey>,
    ) -> Result<(), AssemblyError> {
        if self.elements.contains_key(key) {
            return Ok(());
        }
        if let Some(start) = path.iter().position(|above| above == key) {
            return Err(cycle(&path[start..], key, at));
        }
        if path.len() > MAX_ASSEMBLY_DEPTH {
            return Err(too_deep(path, key, at));
        }
        let (manifest, fingerprint) = read_manifest(self.sources, key, folder)?;
        let file = folder.join(MANIFEST_FILE);
        if let Some((field, why)) = component_problems(&manifest).into_iter().next() {
            return Err(AssemblyError::new(
                ErrorCode::LibraryReference,
                Some(&file),
                &field,
                why,
            ));
        }
        path.push(key.clone());
        let children = self.visit_components(&manifest, &file, path)?;
        path.pop();
        self.check_joins(&manifest, &file, &children)?;
        let (height, instances_below) = self.measure(&manifest, &children)?;
        if path.len() + height > MAX_ASSEMBLY_DEPTH {
            return Err(at.error(
                ErrorCode::LibraryAssemblyTooLarge,
                format!(
                    "«{key}» baja {height} niveles de referencias bajo el nivel {} del árbol: pasa de {MAX_ASSEMBLY_DEPTH} (D129)",
                    path.len()
                ),
            ));
        }
        if instances_below > MAX_RESOLVED_INSTANCES {
            return Err(at.error(
                ErrorCode::LibraryAssemblyTooLarge,
                format!(
                    "«{key}» resuelve {instances_below} instancias: pasa de {MAX_RESOLVED_INSTANCES} (D129); no se arma"
                ),
            ));
        }
        let used = UsedElement {
            key: key.clone(),
            folder: folder.to_path_buf(),
            fingerprint,
            manifest,
            children,
            height,
            instances_below,
        };
        self.elements.insert(key.clone(), used);
        Ok(())
    }

    /// The element each component names, read; none of a higher level than `manifest`'s.
    fn visit_components(
        &mut self,
        manifest: &ElementManifest,
        file: &Path,
        path: &mut Vec<ElementKey>,
    ) -> Result<Vec<ElementKey>, AssemblyError> {
        let mut children = Vec::with_capacity(manifest.components.len());
        for (i, component) in manifest.components.iter().enumerate() {
            let field = format!("componentes[{i}].ref");
            let at = Written {
                file: Some(file),
                field: &field,
            };
            let reference = ElementRef::parse(&component.reference).ok_or_else(|| {
                at.error(
                    ErrorCode::LibraryReference,
                    format!("«{}» no es una referencia", component.reference),
                )
            })?;
            let (child, folder) = self.find(&reference, at)?;
            self.visit(&child, &folder, at, path)?;
            let level = self.used(&child)?.manifest.level;
            if level > manifest.level {
                return Err(at.error(
                    ErrorCode::LibraryReference,
                    format!(
                        "«{child}» es de nivel {level} y «{}@{}» de nivel {}: un componente es de nivel menor o igual que el elemento que lo usa (docs/28 §4)",
                        manifest.id, manifest.version, manifest.level
                    ),
                ));
            }
            children.push(child);
        }
        Ok(children)
    }

    /// Each end of a join names a component's connection that exists.
    fn check_joins(
        &self,
        manifest: &ElementManifest,
        file: &Path,
        children: &[ElementKey],
    ) -> Result<(), AssemblyError> {
        for (i, join) in manifest.joins.iter().enumerate() {
            for (side, end) in [("a", &join.a), ("b", &join.b)] {
                let field = format!("uniones[{i}].{side}");
                let at = Written {
                    file: Some(file),
                    field: &field,
                };
                let (component, connection) = joined_component(manifest, end)
                    .map_err(|why| at.error(ErrorCode::LibraryReference, why))?;
                let child_key = children
                    .get(component)
                    .ok_or_else(|| unread_component(at))?;
                let child = self.used(child_key)?;
                if !child
                    .manifest
                    .connections
                    .iter()
                    .any(|c| c.name == connection)
                {
                    let names: Vec<&str> = child
                        .manifest
                        .connections
                        .iter()
                        .map(|c| c.name.as_str())
                        .collect();
                    return Err(at.error(
                        ErrorCode::LibraryReference,
                        format!(
                            "«{end}»: «{child_key}» no tiene la conexión «{connection}» (tiene: {})",
                            if names.is_empty() { "ninguna".to_string() } else { names.join(", ") }
                        ),
                    ));
                }
            }
        }
        Ok(())
    }

    /// The height and the instances below of an element whose components are `children`.
    fn measure(
        &self,
        manifest: &ElementManifest,
        children: &[ElementKey],
    ) -> Result<(usize, u64), AssemblyError> {
        let mut height = 0;
        let mut below: u64 = 0;
        for (component, child) in manifest.components.iter().zip(children) {
            let child = self.used(child)?;
            height = height.max(child.height + 1);
            let each = child.instances_below.saturating_add(1);
            below = below.saturating_add(component.quantity.saturating_mul(each));
        }
        Ok((height, below))
    }
}

/// The manifest of `key` in `folder` and the fingerprint of its bytes.
fn read_manifest(
    sources: &dyn Fuentes,
    key: &ElementKey,
    folder: &Path,
) -> Result<(ElementManifest, String), AssemblyError> {
    let file = folder.join(MANIFEST_FILE);
    let invalid = |why: String| {
        AssemblyError::new(
            ErrorCode::LibraryElementInvalid,
            Some(&file),
            "",
            format!("{why}; valídelo con `redes biblioteca validar --elemento`"),
        )
    };
    let bytes = read_up_to(sources, &file, MAX_MANIFEST_BYTES).map_err(|error| AssemblyError {
        file: Some(file.clone()),
        field: String::new(),
        error,
    })?;
    let text = std::str::from_utf8(&bytes).map_err(|_| invalid("no es texto UTF-8".into()))?;
    let manifest: ElementManifest = serde_json::from_str(text.trim_start_matches('\u{feff}'))
        .map_err(|e| invalid(format!("no cumple {ELEMENT_SCHEMA}: {e}")))?;
    if manifest.id != key.id || manifest.version != key.version.to_string() {
        return Err(invalid(format!(
            "dice ser «{}@{}» y está en la carpeta de «{key}»",
            manifest.id, manifest.version
        )));
    }
    Ok((manifest, Fingerprint::of(&bytes).blake3))
}

fn cycle(around: &[ElementKey], back: &ElementKey, at: Written) -> AssemblyError {
    let chain: Vec<String> = around
        .iter()
        .chain(std::iter::once(back))
        .map(|k| format!("«{k}»"))
        .collect();
    at.error(
        ErrorCode::LibraryCycle,
        format!(
            "{}: el ensamble vuelve a un elemento que ya lo contiene",
            chain.join(" usa ")
        ),
    )
}

fn too_deep(path: &[ElementKey], key: &ElementKey, at: Written) -> AssemblyError {
    let chain: Vec<String> = path
        .iter()
        .chain(std::iter::once(key))
        .map(|k| format!("«{k}»"))
        .collect();
    at.error(
        ErrorCode::LibraryAssemblyTooLarge,
        format!(
            "{}: pasa de {MAX_ASSEMBLY_DEPTH} niveles de referencias (D129)",
            chain.join(" › ")
        ),
    )
}

fn unread(key: &ElementKey) -> AssemblyError {
    AssemblyError::new(
        ErrorCode::Internal,
        None,
        "",
        format!("«{key}» se usa sin haberlo leído"),
    )
}

fn unread_component(at: Written) -> AssemblyError {
    at.error(
        ErrorCode::Internal,
        "la unión nombra un componente sin leer",
    )
}
