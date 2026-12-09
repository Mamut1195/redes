//! The inspector line of the reference sheet (ficha, D20) of the selected object (F20-09): its
//! file and review status with a «Ficha» button that opens it with the program the system gives
//! to `.md`, or «sin ficha». Without a window (`--snap`) the line still shows the file.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, OnceLock};

use redes_core::api;
use redes_core::api::familias::{NO_SHEET, Sheet};
use rune::tok::type_;
use rune::{El, row, text};

use super::look::pal;
use super::{State, button, kv};

/// What the inspector says of the sheet of a family and subtype.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetLine {
    Found(Sheet),
    /// No sheet covers it, or the sheets folder is not there (the reason).
    Missing(String),
}

impl SheetLine {
    pub fn of(dir: Option<&Path>, family: &str, subtype: &str) -> SheetLine {
        let Some(dir) = dir else {
            return SheetLine::Missing(format!(
                "{NO_SHEET} (no se encontró {})",
                api::familias::SHEETS_DIR
            ));
        };
        match api::familias::find_sheet(dir, family, subtype) {
            Ok(Some(sheet)) => SheetLine::Found(sheet),
            Ok(None) => SheetLine::Missing(NO_SHEET.to_string()),
            Err(why) => SheetLine::Missing(format!("{NO_SHEET} ({why})")),
        }
    }

    pub fn text(&self) -> String {
        match self {
            SheetLine::Found(s) => format!("{} · {}", s.file, s.status.label()),
            SheetLine::Missing(why) => why.clone(),
        }
    }
}

/// The «Ficha» rows of the inspector for a family and subtype.
pub fn rows(family: &str, subtype: &str) -> Vec<El> {
    match cached_line(family, subtype) {
        SheetLine::Found(sheet) => {
            let path = sheet.path.clone();
            // The file and status go on their own line: beside the button they ran off the panel.
            vec![
                row().child(
                    button("Ficha")
                        .key("btn-ficha")
                        .on_press(move |s: &mut State| {
                            if let Err(why) = open_with_default_program(&path) {
                                s.aviso = Some(why);
                            }
                        }),
                ),
                text(SheetLine::Found(sheet).text())
                    .key("ficha-archivo")
                    .font(type_::LABEL)
                    .color(pal::ink())
                    .wrap(),
            ]
        }
        missing => vec![kv("ficha", missing.text()).key("ficha-archivo")],
    }
}

/// The sheets are read once per family and subtype: the inspector is rebuilt on every frame.
fn cached_line(family: &str, subtype: &str) -> SheetLine {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    static LINES: OnceLock<Mutex<HashMap<(String, String), SheetLine>>> = OnceLock::new();
    let dir = DIR.get_or_init(sheets_dir).as_deref();
    let mut lines = LINES
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    lines
        .entry((family.to_string(), subtype.to_string()))
        .or_insert_with(|| SheetLine::of(dir, family, subtype))
        .clone()
}

/// The sheets of the package next to the executable, or of the repository the app runs in.
fn sheets_dir() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(Path::to_path_buf));
    let starts: Vec<PathBuf> = [exe_dir, std::env::current_dir().ok()]
        .into_iter()
        .flatten()
        .collect();
    api::familias::sheets_dir_from(&starts)
}

fn open_with_default_program(path: &Path) -> Result<(), String> {
    #[cfg(windows)]
    let mut command = std::process::Command::new("explorer");
    #[cfg(not(windows))]
    let mut command = std::process::Command::new("xdg-open");
    command
        .arg(path)
        .spawn()
        .map(|_| ())
        .map_err(|e| format!("no se pudo abrir {}: {e}", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn repo_sheets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(api::familias::SHEETS_DIR)
    }

    #[test]
    fn the_inspector_names_the_sheet_of_a_manhole_and_its_status() {
        let line = SheetLine::of(Some(&repo_sheets()), "saneamiento.pozo", "inspeccion");
        assert_eq!(
            line.text(),
            "saneamiento.pozo.inspeccion.md · aprobada por el usuario"
        );
        assert!(matches!(line, SheetLine::Found(s) if s.path.is_file()));
    }

    #[test]
    fn the_inspector_says_sin_ficha_when_no_sheet_covers_the_object() {
        let dir = repo_sheets();
        assert_eq!(
            SheetLine::of(Some(&dir), "agua.medidor", "velocidad").text(),
            NO_SHEET
        );
        assert!(
            SheetLine::of(None, "saneamiento.pozo", "inspeccion")
                .text()
                .starts_with(NO_SHEET)
        );
    }
}
