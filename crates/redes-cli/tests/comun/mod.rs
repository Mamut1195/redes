//! What the CLI's test binaries share: the tests' only scratch folder, from `redes-core`
//! (F18-02c).

#[path = "../../../redes-core/src/scratch.rs"]
mod scratch;
pub use scratch::scratch_dir;
