//! A datum with its unit and source, and a row of a breakdown: what a project stores of the numbers
//! other programs give and of what its pieces and pinned elements are made of. Below `model`,
//! `biblioteca` and `pinned_element`, which keep them (F25-06, revisar B4).

use serde::{Deserialize, Serialize};

/// Un número que vino de otra aplicación. Se muestra tal cual, con su unidad y su fuente.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Dato {
    pub valor: f64,
    pub unidad: String,
    /// Aplicación o archivo del que procede (`SWMM`, `Civil 3D`, `EPANET`…).
    pub fuente: String,
}

/// One row of a breakdown, as a recipe writes it, a project's library keeps it and a pinned
/// element's sheet carries it.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Component {
    #[serde(rename = "componente")]
    pub name: String,
    #[serde(rename = "descripcion")]
    pub description: String,
    /// `None` is a quantity no datum gives, shown `—` with [`Component::reason`].
    #[serde(rename = "cantidad")]
    pub quantity: Option<f64>,
    #[serde(rename = "unidad")]
    pub unit: String,
    pub material: Option<String>,
    pub dn_mm: Option<u32>,
    #[serde(rename = "clase")]
    pub class: Option<String>,
    #[serde(rename = "fuente")]
    pub source: Option<String>,
    #[serde(rename = "motivo")]
    pub reason: Option<String>,
    /// The density the component is weighed with (D26, F15-11c): the one a user's piece declares
    /// for it, or the catalogue's that drew the piece. A recipe declares none.
    #[serde(rename = "densidad", default, skip_serializing_if = "Option::is_none")]
    pub density: Option<Dato>,
}
