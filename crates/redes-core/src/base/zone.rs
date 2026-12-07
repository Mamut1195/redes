//! A zone of a delivery as the project stores it (F20-00e): the data only. Which objects belong
//! to it is [`crate::zone`]'s job (F15-15b).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Zone {
    #[serde(rename = "nombre")]
    pub name: String,
    /// Codes of links and nodes (one code space, D11).
    #[serde(rename = "codigos", default, skip_serializing_if = "Vec::is_empty")]
    pub codes: Vec<String>,
    /// Ring `[E, N]` in plan view, UTM metres like the objects.
    #[serde(rename = "poligono", default, skip_serializing_if = "Vec::is_empty")]
    pub polygon: Vec<[f64; 2]>,
}
