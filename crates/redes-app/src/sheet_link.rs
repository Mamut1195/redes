//! The inspector line of the reference sheet (ficha, D20) of the selected object (F20-09): its
//! file and review status with a «Ficha» button that opens it with the program the system gives
//! to `.md`, or «sin ficha». Below it, one line per topic sheet (juntas, unión tubo–pozo, accesorios
//! del tanque) the object opens because it declares the component (F20-09c); the family alone
//! opens none. Without a window (`--snap`) the lines still show the file.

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
            sheet_rows(sheet, "Ficha", "btn-ficha".into(), "ficha-archivo".into())
        }
        missing => vec![kv("ficha", missing.text()).key("ficha-archivo")],
    }
}

/// The rows of the topic sheets an object of `family` opens with the attributes it declares.
pub fn topic_rows<'a>(family: &str, declared: impl Iterator<Item = &'a String>) -> Vec<El> {
    let declared: Vec<&str> = declared.map(String::as_str).collect();
    cached_topics(family, &declared)
        .into_iter()
        .flat_map(|sheet| {
            let button_key = format!("btn-ficha-tema-{}", sheet.file);
            let file_key = format!("ficha-tema-{}", sheet.file);
            sheet_rows(sheet, "Ficha de tema", button_key, file_key)
        })
        .collect()
}

/// A button that opens the sheet, and its file and status on their own line: beside the button
/// they ran off the panel.
fn sheet_rows(sheet: Sheet, label: &str, button_key: String, file_key: String) -> Vec<El> {
    let path = sheet.path.clone();
    vec![
        row().child(
            button(label)
                .key(button_key)
                .on_press(move |s: &mut State| {
                    if let Err(why) = open_with_default_program(&path) {
                        s.aviso = Some(why);
                    }
                }),
        ),
        text(SheetLine::Found(sheet).text())
            .key(file_key)
            .font(type_::LABEL)
            .color(pal::ink())
            .wrap(),
    ]
}

/// The topic sheets in `dir` an object opens; none when the folder or the index cannot be read
/// (the line of its own sheet already says why).
pub fn topic_sheets(dir: Option<&Path>, family: &str, declared: &[&str]) -> Vec<Sheet> {
    dir.and_then(|dir| api::familias::find_topic_sheets(dir, family, declared).ok())
        .unwrap_or_default()
}

fn cached_dir() -> Option<&'static Path> {
    static DIR: OnceLock<Option<PathBuf>> = OnceLock::new();
    DIR.get_or_init(sheets_dir).as_deref()
}

/// Topic sheets by family and the topic components the object declares.
type TopicCache = HashMap<(String, Vec<String>), Vec<Sheet>>;

/// Cached by family and the topic components declared: the inspector is rebuilt on every frame.
fn cached_topics(family: &str, declared: &[&str]) -> Vec<Sheet> {
    static COMPONENTS: OnceLock<Vec<String>> = OnceLock::new();
    static TOPICS: OnceLock<Mutex<TopicCache>> = OnceLock::new();
    let components = COMPONENTS.get_or_init(|| topic_components(cached_dir()));
    let relevant: Vec<String> = declared
        .iter()
        .filter(|d| components.iter().any(|c| c == *d))
        .map(|d| d.to_string())
        .collect();
    if relevant.is_empty() {
        return Vec::new();
    }
    let mut topics = TOPICS
        .get_or_init(Default::default)
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    topics
        .entry((family.to_string(), relevant))
        .or_insert_with(|| topic_sheets(cached_dir(), family, declared))
        .clone()
}

/// Every attribute key that opens some topic sheet.
fn topic_components(dir: Option<&Path>) -> Vec<String> {
    dir.and_then(|dir| api::familias::SheetIndex::load(dir).ok())
        .map(|index| {
            index
                .topics
                .into_iter()
                .flat_map(|t| t.components)
                .collect()
        })
        .unwrap_or_default()
}

/// The sheets are read once per family and subtype: the inspector is rebuilt on every frame.
fn cached_line(family: &str, subtype: &str) -> SheetLine {
    static LINES: OnceLock<Mutex<HashMap<(String, String), SheetLine>>> = OnceLock::new();
    let dir = cached_dir();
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

    /// F20-09c: a manhole that declares `junta_conexion` shows the sheet of the pipe–manhole
    /// joint; one without it, none.
    #[test]
    fn a_manhole_shows_the_joint_sheet_only_when_it_declares_its_joint() {
        let dir = repo_sheets();
        let with_joint = topic_sheets(
            Some(&dir),
            "saneamiento.pozo",
            &["diametro_interior", "junta_conexion"],
        );
        assert_eq!(with_joint.len(), 1);
        assert_eq!(
            SheetLine::Found(with_joint[0].clone()).text(),
            "tuberia.union-pozo.md · aprobada por el usuario"
        );
        assert!(topic_sheets(Some(&dir), "saneamiento.pozo", &["diametro_interior"]).is_empty());
        assert!(topic_sheets(None, "saneamiento.pozo", &["junta_conexion"]).is_empty());
        assert!(topic_components(Some(&dir)).contains(&"junta_conexion".to_string()));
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
