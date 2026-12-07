//! How the `.redes` cites its terrain file (F21-06): the reference and the citation a save swaps
//! in. It lives with the terrain, which stores it, so `terrain` does not name `terrain_file`
//! (F15-15b).

use serde::{Deserialize, Serialize};

/// What the `.redes` says of its terrain file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TerrainDataRef {
    #[serde(rename = "formato")]
    pub format: String,
    #[serde(rename = "archivo")]
    pub file: String,
    pub blake3: String,
    #[serde(rename = "puntos")]
    pub points: u64,
    #[serde(rename = "triangulos")]
    pub triangles: u64,
}

thread_local! {
    /// The terrain files a save on this thread has just written, one per surface in the order the
    /// project serialises them (see [`citing`]).
    static CITED: std::cell::RefCell<std::collections::VecDeque<TerrainDataRef>> =
        const { std::cell::RefCell::new(std::collections::VecDeque::new()) };
}

/// Runs `serialize` with `stored` as the terrain files the project cites, the reference surface's
/// first and then the others' (F21-07): `Project` serialises `terrain` and then `superficies`.
/// The project is written straight from its types (key order and `f32` values as they are)
/// instead of through a JSON tree that would have let `save` swap the citations in.
pub(crate) fn citing<R>(stored: Vec<TerrainDataRef>, serialize: impl FnOnce() -> R) -> R {
    CITED.with(|c| *c.borrow_mut() = stored.into());
    let out = serialize();
    CITED.with(|c| c.borrow_mut().clear());
    out
}

pub(crate) fn serialize_citation<S: serde::Serializer>(
    stored: &Option<TerrainDataRef>,
    s: S,
) -> Result<S::Ok, S::Error> {
    match CITED.with(|c| c.borrow_mut().pop_front()) {
        Some(just_written) => Some(just_written).serialize(s),
        None => stored.serialize(s),
    }
}
