//! The app's own preferences (VR-08, D-2 (a)): what the reviewer chose for the window and wants
//! again next time, today only whether the selection's halo is on. They live in the user's Redes
//! folder, beside the user's library layer (D142), never in the `.redes`: they are the user's, not
//! the project's.
//!
//! The file is small and closed (`redes.preferencias/1`, at most [`PREFERENCES_MAX_BYTES`]): what
//! it does not understand is ignored, it never holds a path nor a datum of a project, and it is
//! read and written through [`Storage`] like any other file of the core. Nothing is ever written
//! over a file that does not read as one (B1 of Vista de cerca's review). The app finds where it
//! is; the core reads no environment.

use std::io::Read;
use std::path::Path;

use crate::error::RedesError;
use crate::redes_err;
use crate::storage::Storage;

/// The contract of the file.
pub const PREFERENCES_SCHEMA: &str = "redes.preferencias/1";

/// The largest file read: a preference file is a few dozen bytes; anything past this is not one.
pub const PREFERENCES_MAX_BYTES: u64 = 4 * 1024;

/// What the app remembers between sessions.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AppPreferences {
    /// Whether the selection's halo and its warm light are on (CA-17).
    pub halo: bool,
}

impl Default for AppPreferences {
    /// The first launch: the halo on.
    fn default() -> AppPreferences {
        AppPreferences { halo: true }
    }
}

/// The preferences kept in `path`. No file, or an empty one, is the first launch (the defaults);
/// a file past the cap, that is not JSON or not of [`PREFERENCES_SCHEMA`], or whose `halo` is not
/// a boolean is an `E_FMT_PARSE` that says why and names it, last: the caller keeps the defaults
/// and tells the user, the file stays as it is. The cause never copies a value of the file. Keys
/// the app does not know are ignored.
pub fn read_preferences(storage: &dyn Storage, path: &Path) -> Result<AppPreferences, RedesError> {
    let file = match storage.open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok(AppPreferences::default());
        }
        Err(e) => return Err(RedesError::io_at(path, &e)),
    };
    let mut bytes = Vec::new();
    // One byte past the cap is enough to know the file is too large without reading it whole.
    file.take(PREFERENCES_MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| RedesError::io_at(path, &e))?;
    let refused = |why: String| redes_err!(FormatParse, "{why}: {}", path.display());
    if bytes.len() as u64 > PREFERENCES_MAX_BYTES {
        return Err(refused(format!(
            "pasa de {PREFERENCES_MAX_BYTES} bytes: no es un archivo de preferencias"
        )));
    }
    if bytes.iter().all(u8::is_ascii_whitespace) {
        return Ok(AppPreferences::default());
    }
    parse(&bytes).map_err(refused)
}

fn parse(bytes: &[u8]) -> Result<AppPreferences, String> {
    let value: serde_json::Value = serde_json::from_slice(bytes)
        .map_err(|e| format!("no es JSON (línea {}, columna {})", e.line(), e.column()))?;
    let fields = value
        .as_object()
        .ok_or_else(|| "no es un objeto JSON".to_string())?;
    if fields.get("schema").and_then(|s| s.as_str()) != Some(PREFERENCES_SCHEMA) {
        return Err(format!("no declara \"schema\": \"{PREFERENCES_SCHEMA}\""));
    }
    let halo = match fields.get("halo") {
        None => AppPreferences::default().halo,
        Some(halo) => halo
            .as_bool()
            .ok_or_else(|| "\"halo\" no es true ni false".to_string())?,
    };
    Ok(AppPreferences { halo })
}

/// Keeps `preferences` in `path`, whole or not at all ([`Storage::write`]), creating its folder:
/// only `schema` and `halo`. Only over no file, an empty one or one that reads as preferences: any
/// other is refused as [`read_preferences`] refuses it, and keeps every byte.
pub fn write_preferences(
    storage: &dyn Storage,
    path: &Path,
    preferences: &AppPreferences,
) -> Result<(), RedesError> {
    read_preferences(storage, path)?;
    let text = format!(
        "{{\n  \"schema\": \"{PREFERENCES_SCHEMA}\",\n  \"halo\": {}\n}}\n",
        preferences.halo
    );
    storage
        .write(path, text.as_bytes())
        .map_err(|e| RedesError::io_at(path, &e))
}

#[cfg(test)]
mod tests;
