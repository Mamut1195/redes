//! The halo remembered between sessions (VR-08, D-2 (a)), and the only owner of the preference in
//! the app: the window reads the user's preference file at launch and keeps the halo in it each
//! time «Halo» is pressed. The core reads and writes the file through `Storage`
//! (`api::preferencias`); this module finds where it is, from the environment the app was launched
//! with, and decides what the session does with it.
//!
//! Captures (`--snap`, `--video`, `--script`, `--tree`) never read nor write the saved preference,
//! so two runs of the same command give the same picture whatever the user chose (CA-18). A file
//! handed by hand with `--preferencias <archivo>` is theirs to read and write, the saved one is not.
//! A file that does not read as preferences is never written: the session keeps nothing (B1 of
//! Vista de cerca's review).

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use redes_core::api::Storage;
use redes_core::api::preferencias::{AppPreferences, read_preferences, write_preferences};

use crate::State;

/// The option that hands the app a preference file by hand, a capture included.
pub const PREFERENCES_OPTION: &str = "--preferencias";

/// The variable that moves the file (the tests point it to a scratch folder).
pub const PREFERENCES_ENV: &str = "REDES_PREFERENCIAS";

/// The option that turns the halo off at launch, for a capture as for the window (CA-18).
const HALO_OFF_OPTION: &str = "--sin-halo";

/// The runs that come out the same whatever the user chose (CA-18).
const CAPTURES: &[&str] = &["--snap", "--video", "--script", "--tree"];

/// The file under `%APPDATA%`, beside the user's library layer (`Redes\biblioteca`, D142).
const UNDER_APPDATA: [&str; 2] = ["Redes", "preferencias.json"];

/// The file the window keeps its preferences in this session, if any: the one handed with
/// [`PREFERENCES_OPTION`]; none for a capture; else `REDES_PREFERENCIAS`, else under `%APPDATA%`.
/// The option without a file, or followed by another option, is an error that says how to use it.
pub fn file_at_launch(
    process: &[String],
    extra: &[String],
    var: impl Fn(&str) -> Option<OsString>,
) -> Result<Option<PathBuf>, String> {
    if let Some(at) = extra.iter().position(|a| a == PREFERENCES_OPTION) {
        return match extra.get(at + 1) {
            Some(file) if !file.is_empty() && !file.starts_with("--") => {
                Ok(Some(PathBuf::from(file)))
            }
            _ => Err(format!(
                "{PREFERENCES_OPTION} necesita el archivo de preferencias: {PREFERENCES_OPTION} <archivo.json>"
            )),
        };
    }
    if process.iter().any(|a| CAPTURES.contains(&a.as_str())) {
        return Ok(None);
    }
    let set = |key: &str| var(key).filter(|value| !value.is_empty());
    Ok(set(PREFERENCES_ENV).map(PathBuf::from).or_else(|| {
        set("APPDATA").map(|appdata| {
            UNDER_APPDATA
                .iter()
                .fold(PathBuf::from(appdata), |p, s| p.join(s))
        })
    }))
}

/// The value of the option `--preferencias` in `extra`: a file of preferences, never the project.
pub fn is_preferences_value(extra: &[String], at: usize) -> bool {
    at > 0 && extra[at - 1] == PREFERENCES_OPTION
}

/// What the window found at launch.
#[derive(Debug)]
pub struct Remembered {
    /// Where the halo is kept this session; none for a capture or a file that did not read.
    pub file: Option<PathBuf>,
    pub preferences: AppPreferences,
    /// What the status bar says about the file: only when it was unreadable.
    pub notice: Option<String>,
}

impl Remembered {
    /// The preferences of this launch, from the process's arguments and environment. A
    /// `--preferencias` without its file stops the launch with how to use it, as the other
    /// options of a capture do.
    pub fn at_launch() -> Remembered {
        let process: Vec<String> = std::env::args().collect();
        match file_at_launch(&process, rune::extra_args(), |key| std::env::var_os(key)) {
            Ok(file) => Remembered::read(&redes_core::api::DiskStorage, file),
            Err(reason) => {
                eprintln!("redes-app: {reason}");
                std::process::exit(2);
            }
        }
    }

    /// The preferences kept in `file`. An unreadable one leaves the defaults (the halo on), a
    /// notice with its cause and the file, and no file for the session: it is never written.
    pub fn read(storage: &dyn Storage, file: Option<PathBuf>) -> Remembered {
        match file.as_deref().map(|f| read_preferences(storage, f)) {
            None => Remembered {
                file: None,
                preferences: AppPreferences::default(),
                notice: None,
            },
            Some(Ok(kept)) => Remembered {
                file,
                preferences: kept,
                notice: None,
            },
            Some(Err(e)) => Remembered {
                file: None,
                preferences: AppPreferences::default(),
                notice: Some(format!(
                    "Preferencias ilegibles (el halo arranca encendido y no se guarda): {}",
                    e.message()
                )),
            },
        }
    }

    /// The window launched with these preferences: the halo they remember (CA-19), still off with
    /// `--sin-halo` (CA-18), the file to keep it in and the notice after the window's own.
    pub fn apply(self, s: &mut State) {
        s.halo = s.halo && self.preferences.halo;
        s.preferences = self.file;
        s.aviso = joined(s.aviso.take(), self.notice);
    }
}

/// Whether the halo is on at launch before the remembered preference: on, unless `--sin-halo`
/// turns it off for a capture (`--snap`, `--video`, `--script`) as for the window.
pub fn halo_at_launch(args: &[String]) -> bool {
    !args.iter().any(|a| a == HALO_OFF_OPTION)
}

/// The ribbon's «Halo» and `H`: turns the halo and its warm light on or off. Presentation only:
/// the project, its revision and its journal stay as they are (no `Comando`). The window remembers
/// it for the next launch (CA-19); a capture keeps nothing (CA-18), and a preference that cannot
/// be kept is told in the status bar.
pub fn toggle_halo(s: &mut State) {
    s.halo = !s.halo;
    let storage = redes_core::api::DiskStorage;
    if let Some(notice) = remember_halo(&storage, s.preferences.as_deref(), s.halo) {
        s.aviso = Some(notice);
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
