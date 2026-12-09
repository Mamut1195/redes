//! The only scratch folder of the tests, shared by the three crates (F18-02c).
//!
//! The tests of one binary run in parallel: two that wrote the same `<name>-<pid>` path read each
//! other's half-written file on Windows, or were refused it (F18-02b). Every call gets a folder of
//! its own, even with the same `name`. `redes-core/tests/scratch_names.rs` fails if a test names the
//! system's temporary folder anywhere else. Test-only: `lib.rs`, `tests/comun` (of `redes-core` and
//! `redes-cli`) and `redes-app` include it under `#[cfg(test)]`.

use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};

/// A new, empty folder in the system's temporary folder that no other call returns.
pub fn scratch_dir(name: &str) -> PathBuf {
    static CALLS: AtomicUsize = AtomicUsize::new(0);
    let call = CALLS.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!("redes-{name}-{}-{call}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
