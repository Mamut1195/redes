//! The halo remembered between sessions (VR-08, D-2 (a)): the window reads the user's preference
//! file at launch and keeps the halo in it each time «Halo» is pressed. The core reads and writes
//! the file through `Storage` (`api::preferencias`); this module only finds where it is, from the
//! environment the app was launched with.
//!
//! Captures (`--snap`, `--video`, `--script`, `--tree`) never read nor write the saved preference,
//! so two runs of the same command give the same picture whatever the user chose (CA-18). A file
//! handed by hand with `--preferencias <archivo>` is theirs to read and write, the saved one is not.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use redes_core::api::Storage;
use redes_core::api::preferencias::{
    AppPreferences, PREFERENCES_ENV, read_preferences, write_preferences,
};

/// The option that hands the app a preference file by hand, a capture included.
pub const PREFERENCES_OPTION: &str = "--preferencias";

/// The runs that come out the same whatever the user chose (CA-18).
const CAPTURES: &[&str] = &["--snap", "--video", "--script", "--tree"];

/// The file under `%APPDATA%`, beside the user's library layer (`Redes\biblioteca`, D142).
const UNDER_APPDATA: [&str; 2] = ["Redes", "preferencias.json"];

/// The file the window keeps its preferences in this session, if any: the one handed with
/// [`PREFERENCES_OPTION`]; none for a capture; else `REDES_PREFERENCIAS`, else under `%APPDATA%`.
pub fn file_at_launch(
    process: &[String],
    extra: &[String],
    var: impl Fn(&str) -> Option<OsString>,
) -> Option<PathBuf> {
    if let Some(at) = extra.iter().position(|a| a == PREFERENCES_OPTION) {
        return extra.get(at + 1).map(PathBuf::from);
    }
    if process.iter().any(|a| CAPTURES.contains(&a.as_str())) {
        return None;
    }
    let set = |key: &str| var(key).filter(|value| !value.is_empty());
    set(PREFERENCES_ENV).map(PathBuf::from).or_else(|| {
        set("APPDATA").map(|appdata| {
            UNDER_APPDATA
                .iter()
                .fold(PathBuf::from(appdata), |p, s| p.join(s))
        })
    })
}

/// What the window found at launch.
#[derive(Debug)]
pub struct Remembered {
    /// Where the halo is kept this session; none for a capture.
    pub file: Option<PathBuf>,
    pub preferences: AppPreferences,
    /// What the status bar says about the file: only when it was unreadable.
    pub notice: Option<String>,
}

impl Remembered {
    /// The preferences of this launch. Unit tests open windows too: they never reach the user's
    /// file.
    pub fn at_launch() -> Remembered {
        if cfg!(test) {
            return Remembered::read(&redes_core::api::DiskStorage, None);
        }
        let process: Vec<String> = std::env::args().collect();
        let file = file_at_launch(&process, rune::extra_args(), |key| std::env::var_os(key));
        Remembered::read(&redes_core::api::DiskStorage, file)
    }

    /// The preferences kept in `file`: an unreadable one leaves the defaults (the halo on) and a
    /// notice with its cause, and the file as it was.
    pub fn read(storage: &dyn Storage, file: Option<PathBuf>) -> Remembered {
        let (preferences, notice) = match file.as_deref().map(|f| read_preferences(storage, f)) {
            None => (AppPreferences::default(), None),
            Some(Ok(kept)) => (kept, None),
            Some(Err(e)) => (
                AppPreferences::default(),
                Some(format!(
                    "Preferencias ilegibles, el halo arranca encendido: {}",
                    e.message()
                )),
            ),
        };
        Remembered {
            file,
            preferences,
            notice,
        }
    }
}

/// Keeps the halo in `file`; the notice for the status bar when it could not be kept.
pub fn remember_halo(storage: &dyn Storage, file: Option<&Path>, halo: bool) -> Option<String> {
    let kept = write_preferences(storage, file?, &AppPreferences { halo });
    kept.err()
        .map(|e| format!("No se guardó la preferencia del halo: {}", e.message()))
}

/// The notice at launch after `before` (the project's own), both shown.
pub fn joined(before: Option<String>, notice: Option<String>) -> Option<String> {
    match (before, notice) {
        (Some(before), Some(notice)) => Some(format!("{before} · {notice}")),
        (before, notice) => before.or(notice),
    }
}

#[cfg(test)]
mod tests;
