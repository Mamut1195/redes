//! Assemblies resolved down to their base pieces (F25-04, D129; docs/28 §4, §5.4).
//!
//! An element of level 1 to 3 names its components by reference, never copies their mesh.
//! Resolving it reads each element it uses once ([`graph`]: its layer, its exact version and its
//! fingerprint; cycles, levels, joins, depth and instances are settled there, before anything is
//! built), then builds the tree with the parameters each use asks for ([`AssemblyNode`], shared
//! between equal uses) and, to draw it, places every instance with its transformation composed in
//! `f64` ([`Assembly::placed`]). It reads manifests only: nothing is run and nothing is written.

mod graph;
mod transform;

use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use serde_json::Value;

use crate::error::{ErrorCode, RedesError};
use crate::library_element::Parameter;
use crate::library_layers::{ElementRef, Layer, LayerWarning, Library, Version};
use crate::sources::Fuentes;
use graph::Graph;

pub use graph::UsedElement;
pub use transform::Transform;

/// Reference hops from an element down to its deepest base piece (D129).
pub const MAX_ASSEMBLY_DEPTH: usize = 6;
/// Instances an element may resolve to, counting each component's quantity times its parent's
/// (D129): past it the tree is refused before it is built.
pub const MAX_RESOLVED_INSTANCES: u64 = 1_000_000;
/// A range step is met within this fraction of a step.
const STEP_TOLERANCE: f64 = 1e-9;

/// The parameters a use of an element asks for, by name.
pub type Parameters = BTreeMap<String, Value>;

/// An element of a layer at an exact version: what the project pins (D130).
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElementKey {
    pub layer: Layer,
    pub id: String,
    pub version: Version,
}

impl fmt::Display for ElementKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}/{}@{}", self.layer.name(), self.id, self.version)
    }
}

/// Why an assembly cannot be resolved, with the manifest and the field it is about.
#[derive(Clone, Debug, PartialEq)]
pub struct AssemblyError {
    pub file: Option<PathBuf>,
    pub field: String,
    pub error: RedesError,
}

impl AssemblyError {
    fn new(
        code: ErrorCode,
        file: Option<&Path>,
        field: &str,
        text: impl AsRef<str>,
    ) -> AssemblyError {
        let text = text.as_ref();
        let message = match (file, field.is_empty()) {
            (Some(file), false) => format!("{}, campo «{field}»: {text}", file.display()),
            (Some(file), true) => format!("{}: {text}", file.display()),
            (None, false) => format!("campo «{field}»: {text}"),
            (None, true) => text.to_string(),
        };
        AssemblyError {
            file: file.map(Path::to_path_buf),
            field: field.to_string(),
            error: RedesError::new(code, message),
        }
    }
}

/// A use of an element with its parameters and its components resolved.
#[derive(Clone, Debug, PartialEq)]
pub struct AssemblyNode {
    pub key: ElementKey,
    pub level: u8,
    pub parameters: Parameters,
    pub components: Vec<AssemblyComponent>,
}

/// A component of a node: how many are counted, where each drawn one sits in the node's frame
/// and what it is. No instances: it is counted and not drawn (D119).
#[derive(Clone, Debug, PartialEq)]
pub struct AssemblyComponent {
    pub part: String,
    pub quantity: u64,
    pub instances: Vec<Transform>,
    pub node: Arc<AssemblyNode>,
}

/// An element resolved down to its base pieces.
#[derive(Clone, Debug)]
pub struct Assembly {
    pub root: Arc<AssemblyNode>,
    /// Every element the tree uses, read once.
    pub elements: BTreeMap<ElementKey, UsedElement>,
    /// What resolving the references warned about (a shadowed layer, a stale index).
    pub warnings: Vec<LayerWarning>,
}

/// One step of an assembly route: the part in its parent and which of its instances (from 1).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RouteStep {
    pub part: String,
    pub index: usize,
}

/// A drawn instance of the flattened tree, in the root's frame.
#[derive(Clone, Debug, PartialEq)]
pub struct PlacedInstance {
    /// `<parte>/<índice>`, the index running over the flattened tree in the manifests' order;
    /// the node's code goes before it once the element is placed (D114).
    pub subpiece: String,
    /// The parts it sits in from the root: derived, shown, never its identity (docs/28 §4).
    pub route: Vec<RouteStep>,
    pub key: ElementKey,
    pub level: u8,
    pub transform: Transform,
}

/// `valvula 2 › pernos_bonete 5`.
pub fn route_text(route: &[RouteStep]) -> String {
    route
        .iter()
        .map(|s| format!("{} {}", s.part, s.index))
        .collect::<Vec<_>>()
        .join(" › ")
}

impl Assembly {
    /// Instances the tree resolves to, counted (the drawn ones are [`Assembly::placed`]).
    pub fn instances(&self) -> u64 {
        self.elements
            .get(&self.root.key)
            .map_or(0, |e| e.instances_below)
    }

    /// Reference hops from the root down to its deepest base piece.
    pub fn depth(&self) -> usize {
        self.elements.get(&self.root.key).map_or(0, |e| e.height)
    }

    /// Every drawn instance with its transformation composed down from the root.
    pub fn placed(&self) -> Vec<PlacedInstance> {
        let mut placing = Placing::default();
        placing.place(&self.root, Transform::IDENTITY);
        placing.out
    }
}

#[derive(Default)]
struct Placing {
    route: Vec<RouteStep>,
    by_part: BTreeMap<String, usize>,
    out: Vec<PlacedInstance>,
}

impl Placing {
    fn place(&mut self, node: &AssemblyNode, frame: Transform) {
        for component in &node.components {
            for (j, local) in component.instances.iter().enumerate() {
                let transform = frame.compose(local);
                let running = self.by_part.entry(component.part.clone()).or_default();
                *running += 1;
                self.route.push(RouteStep {
                    part: component.part.clone(),
                    index: j + 1,
                });
                self.out.push(PlacedInstance {
                    subpiece: format!("{}/{running}", component.part),
                    route: self.route.clone(),
                    key: component.node.key.clone(),
                    level: component.node.level,
                    transform,
                });
                self.place(&component.node, transform);
                self.route.pop();
            }
        }
    }
}

/// Resolves `reference` with `parameters` down to its base pieces through the layers of
/// `library`, reading only manifests.
pub fn resolve_assembly(
    sources: &dyn Fuentes,
    library: &Library,
    reference: &ElementRef,
    parameters: &Parameters,
) -> Result<Assembly, AssemblyError> {
    resolve_for(sources, library, reference, &[parameters], parameters).map_err(|e| e.error)
}

/// Why one of several uses of an element cannot have it: which use, if the fault is its own.
#[derive(Clone, Debug, PartialEq)]
pub struct UseError {
    /// The use whose parameters the element does not admit; `None` when the tree itself fails.
    pub use_index: Option<usize>,
    pub error: AssemblyError,
}

/// Resolves `reference` once for several uses of it, each with its own parameters: what the tree
/// is does not depend on the root's parameters, so it is read and built once and every use's
/// parameters are checked against the root. The root is built without parameters.
pub fn resolve_assembly_for_uses(
    sources: &dyn Fuentes,
    library: &Library,
    reference: &ElementRef,
    uses: &[&Parameters],
) -> Result<Assembly, Box<UseError>> {
    resolve_for(sources, library, reference, uses, &Parameters::new())
}

fn resolve_for(
    sources: &dyn Fuentes,
    library: &Library,
    reference: &ElementRef,
    uses: &[&Parameters],
    root_parameters: &Parameters,
) -> Result<Assembly, Box<UseError>> {
    let whole = |error| {
        Box::new(UseError {
            use_index: None,
            error,
        })
    };
    let mut graph = Graph::new(sources, library);
    let root_key = graph.root(reference).map_err(whole)?;
    let root = graph.used(&root_key).map_err(whole)?;
    for (i, parameters) in uses.iter().enumerate() {
        if let Err((name, why)) = parameter_problems(root, parameters) {
            return Err(Box::new(UseError {
                use_index: Some(i),
                error: AssemblyError::new(
                    ErrorCode::LibraryReference,
                    None,
                    &format!("parametros.{name}"),
                    why,
                ),
            }));
        }
    }
    let mut built = BTreeMap::new();
    let root = instantiate(&graph, &root_key, root_parameters, &mut built).map_err(whole)?;
    Ok(Assembly {
        root,
        elements: graph.elements,
        warnings: graph.warnings,
    })
}

type Built = BTreeMap<(ElementKey, String), Arc<AssemblyNode>>;

/// The node of `key` with `parameters`, built once for each pair.
fn instantiate(
    graph: &Graph,
    key: &ElementKey,
    parameters: &Parameters,
    built: &mut Built,
) -> Result<Arc<AssemblyNode>, AssemblyError> {
    let asked = (
        key.clone(),
        serde_json::to_string(parameters).unwrap_or_default(),
    );
    if let Some(node) = built.get(&asked) {
        return Ok(Arc::clone(node));
    }
    let element = graph.used(key)?;
    let mut components = Vec::with_capacity(element.children.len());
    let uses = element.manifest.components.iter().zip(&element.children);
    for (i, (component, child_key)) in uses.enumerate() {
        let child = graph.used(child_key)?;
        if let Err((name, why)) = parameter_problems(child, &component.parameters) {
            return Err(AssemblyError::new(
                ErrorCode::LibraryReference,
                Some(&element.manifest_path()),
                &format!("componentes[{i}].parametros.{name}"),
                why,
            ));
        }
        components.push(AssemblyComponent {
            part: component.part.clone(),
            quantity: component.quantity,
            instances: component
                .instances
                .iter()
                .map(Transform::of_instance)
                .collect(),
            node: instantiate(graph, child_key, &component.parameters, built)?,
        });
    }
    let node = Arc::new(AssemblyNode {
        key: key.clone(),
        level: element.manifest.level,
        parameters: parameters.clone(),
        components,
    });
    built.insert(asked, Arc::clone(&node));
    Ok(node)
}

/// The first parameter `given` that `element` does not declare or whose value it does not admit:
/// out of its values or its range is refused, never adjusted (docs/28 §5.4).
fn parameter_problems(element: &UsedElement, given: &Parameters) -> Result<(), (String, String)> {
    let declared = &element.manifest.parameters;
    for (name, value) in given {
        let Some(parameter) = declared.get(name) else {
            let names: Vec<&str> = declared.keys().map(String::as_str).collect();
            return Err((
                name.clone(),
                format!(
                    "«{}» no declara el parámetro «{name}» (declara: {})",
                    element.key,
                    if names.is_empty() {
                        "ninguno".to_string()
                    } else {
                        names.join(", ")
                    }
                ),
            ));
        };
        if let Some(why) = value_problem(parameter, value) {
            return Err((name.clone(), format!("«{}»: {value} {why}", element.key)));
        }
    }
    Ok(())
}

fn value_problem(parameter: &Parameter, value: &Value) -> Option<String> {
    if let Some(values) = &parameter.values {
        if values.iter().any(|admitted| same_value(admitted, value)) {
            return None;
        }
        let listed: Vec<String> = values.iter().map(Value::to_string).collect();
        return Some(format!("no está entre {}", listed.join(", ")));
    }
    let [min, max, step] = parameter.range?;
    let Some(x) = value.as_f64() else {
        return Some(format!("no es un número (rango [{min}, {max}, {step}])"));
    };
    let steps = (x - min) / step;
    let on_step = (steps - steps.round()).abs() <= STEP_TOLERANCE * steps.abs().max(1.0);
    if x < min || x > max || !on_step {
        return Some(format!(
            "está fuera del rango [{min}, {max}] con paso {step} {}",
            parameter.unit
        ));
    }
    None
}

/// Two JSON values alike: numbers by their value (`150` is `150.0`), the rest as written.
fn same_value(a: &Value, b: &Value) -> bool {
    match (a.as_f64(), b.as_f64()) {
        (Some(x), Some(y)) => x == y,
        _ => a == b,
    }
}

#[cfg(test)]
mod tests;
