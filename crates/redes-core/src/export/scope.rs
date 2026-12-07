//! Which objects an export carries (F18-08): every one, only the approved ones, one network.

use crate::base::catalogue::Network;
use crate::model::{EstadoObjeto, Link, Node, Project};

use super::{Sistema, sistema};

/// The objects a DXF or GeoJSON delivery carries. The default carries every object not deleted.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ExportScope {
    /// Only the approved objects (`--solo-aprobados`).
    pub only_approved: bool,
    /// Only one network (`--red agua|saneamiento`), as D67 assigns objects to networks.
    pub network: Option<Network>,
}

impl ExportScope {
    pub fn keeps_node(&self, p: &Project, node: &Node) -> bool {
        self.keeps_state(node.deleted, node.estado) && self.node_in_network(p, node)
    }

    pub fn keeps_link(&self, link: &Link) -> bool {
        self.keeps_state(link.deleted, link.estado)
            && self.network.is_none_or(|n| link_network(link) == Some(n))
    }

    fn keeps_state(&self, deleted: bool, estado: EstadoObjeto) -> bool {
        !deleted && (!self.only_approved || estado == EstadoObjeto::Aprobado)
    }

    /// A node of a network family is in its own network; a common one (a fitting, a crossing)
    /// is in every network one of its pipes belongs to, and a common node with no pipe of either
    /// network (a survey marker, a hut) in none (D67).
    fn node_in_network(&self, p: &Project, node: &Node) -> bool {
        let Some(wanted) = self.network else {
            return true;
        };
        match node_own_network(node) {
            Some(own) => own == wanted,
            None => p
                .tramos_de(node.id)
                .any(|l| link_network(l) == Some(wanted)),
        }
    }
}

/// The network the DXF colours the object with: drinking water, or any sewer (sanitary, storm,
/// combined); `None` for a common family.
fn network_of(
    familia: &str,
    ty: &str,
    attrs: &std::collections::BTreeMap<String, crate::families::Value>,
) -> Option<Network> {
    match sistema(familia, ty, attrs) {
        Sistema::AguaPotable => Some(Network::Agua),
        Sistema::Sanitario | Sistema::Pluvial | Sistema::Combinado => Some(Network::Saneamiento),
        Sistema::Comun => None,
    }
}

fn node_own_network(node: &Node) -> Option<Network> {
    network_of(&node.family, &node.ty, &node.attrs)
}

fn link_network(link: &Link) -> Option<Network> {
    network_of(&link.family, &link.ty, &link.attrs)
}
