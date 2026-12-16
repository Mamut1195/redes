//! `asignar_elemento` inside the channel (F25-06, D136): a library element, or another version of
//! it, for some nodes. Everything is checked before the project changes (the targets, the
//! reference in the layers the caller gives, the element's check, its family and each node's
//! parameters, the fingerprint a batch asks for); then the nodes, the trees and the journal change
//! at once. Presentation and counting, never the design: no vertex and no datum of a node moves
//! (D46 P1).

use std::collections::BTreeSet;

use super::Efecto;
use crate::base::Comando;
use crate::envelope::{Diagnostic, Severity};
use crate::error::{ErrorCode, RedesError};
use crate::library_layers::{Library, LibraryRoots};
use crate::library_pin::{PinRequest, pin_on_request};
use crate::model::{Node, Project};
use crate::pinned_element::NodeElement;
use crate::redes_err;
use crate::sources::Fuentes;

pub(super) fn is_element(comando: &Comando) -> bool {
    matches!(comando, Comando::AsignarElemento { .. })
}

/// Pins the asked element for the asked nodes and journals it once, with the full reference and
/// its fingerprint; a request that changes no node journals nothing (CA-11).
pub(super) fn apply(
    p: &mut Project,
    comando: Comando,
    fuentes: &dyn Fuentes,
    roots: Option<&LibraryRoots>,
) -> Result<Efecto, RedesError> {
    let Comando::AsignarElemento {
        elemento,
        codigos,
        familia,
        subtipo,
        huella,
    } = comando
    else {
        return Err(redes_err!(
            Internal,
            "el comando `{}` no asigna un elemento",
            comando.op()
        ));
    };
    let targets = Targets::of(&codigos, familia.as_deref(), subtipo.as_deref())?;
    let codes = targets.codes(p, &elemento)?;
    let library = layers(fuentes, roots)?;
    let nodes: Vec<&Node> = codes.iter().filter_map(|c| p.node_by_code(c)).collect();
    let pinned = pin_on_request(p, fuentes, library.as_ref(), &elemento, &nodes)?;
    // A fingerprint is hex: one asked in capitals is the same one (revisar, observación 1).
    if let Some(asked) = &huella
        && !asked.eq_ignore_ascii_case(&pinned.fingerprint)
    {
        // Without a tree to add, the fingerprint compared is the one the project pinned.
        let compared = if pinned.tree.is_some() {
            "la capa trae"
        } else {
            "el proyecto la fijó con"
        };
        return Err(RedesError::new(
            ErrorCode::LibraryVersionPublished,
            format!(
                "«{}»: la versión publicada tiene otro contenido: se pide la huella {asked} y {compared} {}; el proyecto no cambia (`redes biblioteca validar --capa` dice qué cambió)",
                pinned.reference, pinned.fingerprint
            ),
        ));
    }
    let changed: Vec<String> = nodes
        .iter()
        .filter(|n| {
            n.elemento.as_ref().and_then(|e| e.pinned.as_deref()) != Some(pinned.reference.as_str())
        })
        .map(|n| n.code.clone())
        .collect();
    let avisos: Vec<Diagnostic> = library
        .iter()
        .flat_map(Library::warnings)
        .chain(pinned.warnings.iter().cloned())
        .map(|w| Diagnostic::new(w.code, Severity::Warning, w.message))
        .collect();
    let efecto = Efecto {
        aplicados: Some(changed.len()),
        codigos: changed.clone(),
        referencia: Some(pinned.reference.clone()),
        huella: Some(pinned.fingerprint.clone()),
        avisos,
        ..Efecto::default()
    };
    if changed.is_empty() {
        return Ok(efecto);
    }
    let by_code = matches!(targets, Targets::Codes(_));
    let PinRequest {
        reference,
        fingerprint,
        tree,
        ..
    } = pinned;
    write(p, &elemento, &reference, tree, &changed);
    p.commit(Comando::AsignarElemento {
        elemento: reference,
        codigos: if by_code { codes } else { Vec::new() },
        familia,
        subtipo,
        huella: Some(fingerprint),
    });
    Ok(efecto)
}

/// The layers `roots` turns on, read once; no layer turned on is no library, and then only a
/// reference the project already pinned is taken.
fn layers(
    fuentes: &dyn Fuentes,
    roots: Option<&LibraryRoots>,
) -> Result<Option<Library>, RedesError> {
    match roots {
        Some(roots) if !roots.enabled().is_empty() => Library::load(fuentes, roots).map(Some),
        _ => Ok(None),
    }
}

/// Gives each node of `changed` the element: what was asked, the full reference, and the
/// parameters and source it had. Adds the tree if the project did not have it, and takes out the
/// trees these nodes used and no node uses any more (CA-12).
fn write(
    p: &mut Project,
    asked: &str,
    reference: &str,
    tree: Option<crate::pinned_element::PinnedElement>,
    changed: &[String],
) {
    let mut left = BTreeSet::new();
    for code in changed {
        let Some(node) = p.node_by_code_mut(code) else {
            continue;
        };
        let before = node.elemento.take().unwrap_or_default();
        left.extend(before.pinned);
        node.elemento = Some(NodeElement {
            asked: asked.to_string(),
            pinned: Some(reference.to_string()),
            parameters: before.parameters,
            source: before.source,
            missing: None,
        });
    }
    if let Some(tree) = tree {
        p.elementos.insert(reference.to_string(), tree);
    }
    let used: BTreeSet<&str> = p
        .nodes
        .iter()
        .filter_map(|n| n.elemento.as_ref()?.pinned.as_deref())
        .collect();
    let unused: Vec<String> = left
        .into_iter()
        .filter(|r| !used.contains(r.as_str()))
        .collect();
    for gone in unused {
        p.elementos.remove(&gone);
    }
}

/// The nodes an element goes to: by code or by family and subtype, never both nor neither.
enum Targets<'a> {
    Codes(&'a [String]),
    Family(&'a str, Option<&'a str>),
}

impl<'a> Targets<'a> {
    fn of(
        codigos: &'a [String],
        familia: Option<&'a str>,
        subtipo: Option<&'a str>,
    ) -> Result<Targets<'a>, RedesError> {
        match (codigos.is_empty(), familia) {
            (false, None) if subtipo.is_none() => Ok(Targets::Codes(codigos)),
            (true, Some(familia)) => Ok(Targets::Family(familia, subtipo)),
            (true, None) => Err(redes_err!(
                ArgInvalid,
                "falta a qué nodos va el elemento: sus códigos o su familia"
            )),
            _ => Err(redes_err!(
                ArgInvalid,
                "el elemento va a unos nodos por sus códigos o por su familia y subtipo, no por los dos"
            )),
        }
    }

    /// The canonical codes of the live nodes the element goes to, each once: a code that names
    /// no node, or a family without nodes, is refused.
    fn codes(&self, p: &Project, asked: &str) -> Result<Vec<String>, RedesError> {
        match *self {
            Targets::Codes(codes) => {
                let mut canonical: Vec<String> = Vec::with_capacity(codes.len());
                for typed in codes {
                    let n = p
                        .node_by_code(typed)
                        .ok_or_else(|| not_a_node(p, typed, asked))?;
                    if !canonical.contains(&n.code) {
                        canonical.push(n.code.clone());
                    }
                }
                Ok(canonical)
            }
            Targets::Family(familia, subtipo) => {
                let codes: Vec<String> = p
                    .nodes
                    .iter()
                    .filter(|n| !n.deleted && n.family == familia)
                    .filter(|n| subtipo.is_none_or(|s| n.ty == s))
                    .map(|n| n.code.clone())
                    .collect();
                if codes.is_empty() {
                    let of = subtipo.map_or(String::new(), |s| format!(" de subtipo «{s}»"));
                    return Err(redes_err!(
                        StateNotFound,
                        "«{asked}»: el proyecto no tiene nodos de la familia «{familia}»{of}"
                    ));
                }
                Ok(codes)
            }
        }
    }
}

/// What to do when a code names a link (revisar, observación 1).
const LINK_HINT: &str = "`fijar` es por nodo: un tramo se dibuja con la pieza que hornea su receta (`redes biblioteca hornear`). Nada se escribió.";

/// Why a code takes no element: a link draws the piece its recipe bakes (D64, `fijar` is by
/// node); any other code names no object.
fn not_a_node(p: &Project, typed: &str, asked: &str) -> RedesError {
    match p.link_by_code(typed) {
        Some(l) => redes_err!(
            ArgInvalid,
            "«{asked}»: {} es un tramo; un elemento se fija en nodos",
            l.code
        )
        .with_hint(LINK_HINT),
        None => redes_err!(StateNotFound, "«{asked}»: no existe el nodo {typed}"),
    }
}
