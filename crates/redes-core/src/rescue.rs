//! The rescue file (D148): what the app writes beside a `.redes` when its window closes with
//! changes not saved, so closing never loses a review.
//!
//! `<name of the .redes>.rescate`, schema `redes.rescate/1`: the revision of the `.redes` the
//! window started from (`revision_base`) and the whole project as the window had it, in the
//! current `redes.project` format. The terrain and orthophoto it cites are the files a save would
//! write, under the same names; writing a rescue never writes the `.redes` nor removes a file, and
//! a save of the `.redes` keeps the files a rescue beside it cites (`project_io::save_in`). It is
//! read with the same checks as a `.redes`: a damaged one is an error with an existing code, never
//! a project half loaded.

use std::path::Path;

use serde::{Deserialize, Serialize};

use crate::error::RedesError;
use crate::model::Project;
use crate::project_io::{RESCUE_SCHEMA, rescue_path, validar_esquema};
use crate::redes_err;
use crate::storage::{DiskStorage, Storage};

/// A rescue file read and checked.
#[derive(Debug)]
pub struct RescueFile {
    /// The revision of the `.redes` the window opened or last saved.
    pub revision_base: u64,
    /// The project as the window had it.
    pub project: Project,
}

impl RescueFile {
    /// The changes it carries over its base: its project's revision past `revision_base`.
    pub fn changes(&self) -> u64 {
        self.project.revision.saturating_sub(self.revision_base)
    }

    /// Whether the window offers it back (Recuperar) over a `.redes` whose revision on disk is
    /// `on_disk`: it started from that revision, so nobody saved since. «Newer» is the revision,
    /// never the file's time (D148). The window and `redes proyecto rescate` ask this same rule.
    pub fn recoverable(&self, on_disk: u64) -> bool {
        self.revision_base == on_disk
    }
}

#[derive(Serialize)]
struct RescueOut<'a> {
    schema: &'static str,
    revision_base: u64,
    proyecto: &'a Project,
}

#[derive(Deserialize)]
struct RescueIn {
    schema: String,
    revision_base: u64,
    proyecto: Project,
}

/// Only what tells a damaged rescue's error: its schema and its project's.
#[derive(Deserialize)]
struct RescueHead {
    #[serde(default)]
    schema: Option<serde_json::Value>,
    #[serde(default)]
    proyecto: Option<ProjectHead>,
}

#[derive(Deserialize)]
struct ProjectHead {
    #[serde(default)]
    schema: Option<serde_json::Value>,
}

/// Writes the rescue file of `p` beside the `.redes` at `project_path`, on the disk.
pub fn write_rescue(
    p: &Project,
    project_path: &Path,
    revision_base: u64,
) -> Result<(), RedesError> {
    write_rescue_in(&DiskStorage, p, project_path, revision_base)
}

/// Writes the rescue file of `p` beside the `.redes` at `project_path` into `storage`: first the
/// terrain, orthophoto and element copies not there yet, then the rescue itself, atomically. A
/// non-finite number refuses it before anything is written. Never writes the `.redes` nor removes
/// a file.
pub fn write_rescue_in(
    storage: &dyn Storage,
    p: &Project,
    project_path: &Path,
    revision_base: u64,
) -> Result<(), RedesError> {
    let rescue = RescueOut {
        schema: RESCUE_SCHEMA,
        revision_base,
        proyecto: p,
    };
    // Its copies are written and cited under the hold a save of the folder takes (B1).
    let _copies = crate::project_io::hold_copies(storage, p, project_path)?;
    let (json, _) =
        crate::project_io::store_beside_and_serialize(storage, p, project_path, || {
            serde_json::to_string_pretty(&rescue)
        })?;
    let path = rescue_path(project_path);
    storage
        .write(&path, json.as_bytes())
        .map_err(|e| RedesError::io_at(&path, &e))
}

/// [`read_rescue_from`] on the disk.
pub fn read_rescue(project_path: &Path) -> Result<Option<RescueFile>, RedesError> {
    read_rescue_from(&DiskStorage, project_path)
}

/// The rescue file beside the `.redes` at `project_path`, `None` if there is none. A damaged one
/// is an error: `E_FMT_PARSE` (cut or not JSON), `E_PROJ_SCHEMA` (another rescue schema, or a
/// project of another version), and whatever opening that project as a `.redes` would refuse.
pub fn read_rescue_from(
    storage: &dyn Storage,
    project_path: &Path,
) -> Result<Option<RescueFile>, RedesError> {
    let path = rescue_path(project_path);
    let text = match storage.read_to_string(&path) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(RedesError::io_at(&path, &e)),
    };
    let rescue: RescueIn = match serde_json::from_str(&text) {
        Ok(rescue) => rescue,
        Err(e) => return Err(why_unreadable(&text, &path, &e)),
    };
    drop(text);
    check_schema(&rescue.schema, &path)?;
    let project = crate::project_io::complete_opened(storage, rescue.proyecto, project_path)?;
    Ok(Some(RescueFile {
        revision_base: rescue.revision_base,
        project,
    }))
}

/// The error of a rescue that did not read: its schema or its project's if one is not the
/// current one, else the parser's.
fn why_unreadable(text: &str, path: &Path, e: &serde_json::Error) -> RedesError {
    let parse = || redes_err!(FormatParse, "{}: {e}", path.display());
    let Ok(head) = serde_json::from_str::<RescueHead>(text) else {
        return parse();
    };
    if let Err(wrong) = check_schema(&text_of(head.schema), path) {
        return wrong;
    }
    if let Some(project) = head.proyecto
        && let Err(wrong) = validar_esquema(&text_of(project.schema))
    {
        return wrong;
    }
    parse()
}

fn text_of(schema: Option<serde_json::Value>) -> String {
    match schema {
        Some(serde_json::Value::String(s)) => s,
        Some(other) => other.to_string(),
        None => String::new(),
    }
}

fn check_schema(schema: &str, path: &Path) -> Result<(), RedesError> {
    if schema == RESCUE_SCHEMA {
        return Ok(());
    }
    Err(redes_err!(
        ProjectSchema,
        "{}: el rescate es `{schema}` y esta app solo lee `{RESCUE_SCHEMA}`",
        path.display()
    ))
}

/// [`remove_rescue_in`] on the disk.
pub fn remove_rescue(project_path: &Path) -> Result<(), RedesError> {
    remove_rescue_in(&DiskStorage, project_path)
}

/// Removes the rescue file beside the `.redes` at `project_path`; none there is no error.
pub fn remove_rescue_in(storage: &dyn Storage, project_path: &Path) -> Result<(), RedesError> {
    let path = rescue_path(project_path);
    match storage.remove(&path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(RedesError::io_at(&path, &e)),
    }
}

#[cfg(test)]
mod tests;
