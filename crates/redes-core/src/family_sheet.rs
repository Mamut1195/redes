//! Which family sheet (ficha, D20) covers a family and subtype of the registry, and how far its
//! review got (F20-09). The sheets live in `docs/familias/fichas/`: `indice.json` there says which
//! file covers which keys, because one sheet may cover a whole family, a few subtypes or one; the
//! status is read from the header table of the sheet itself, so it never drifts from the sheet.

use crate::error::RedesError;
use crate::redes_err;
use std::path::{Path, PathBuf};

use crate::storage::{DiskStorage, Storage};

use serde::Deserialize;

/// Where the sheets live, relative to the repository or to the portable package.
pub const SHEETS_DIR: &str = "docs/familias/fichas";
pub const INDEX_FILE: &str = "indice.json";
pub const INDEX_SCHEMA: &str = "redes.fichas/1";
/// Subtype key of an index entry that covers the subtypes with no sheet of their own.
pub const WHOLE_FAMILY: &str = "*";
/// What the viewer and the CLI say for a family and subtype no sheet covers.
pub const NO_SHEET: &str = "sin ficha";

#[derive(Debug, Deserialize)]
pub struct SheetIndex {
    pub schema: String,
    #[serde(rename = "fichas")]
    pub sheets: Vec<IndexEntry>,
    /// Sheets on a topic across families (`tuberia.juntas.md`), opened only from an object that
    /// declares the component they are about (F20-09c).
    #[serde(rename = "temas", default)]
    pub topics: Vec<TopicEntry>,
}

/// A topic sheet and the objects that open it: one of `families` that declares one of
/// `components`. The family alone never opens it (council of 01/12 on F20-09, Q2); without
/// components no object does.
#[derive(Debug, Deserialize)]
pub struct TopicEntry {
    #[serde(rename = "archivo")]
    pub file: String,
    #[serde(rename = "familias", default)]
    pub families: Vec<String>,
    /// Attribute keys that declare the component (`junta_conexion`, `dn_rebose`…).
    #[serde(rename = "componentes", default)]
    pub components: Vec<String>,
}

impl TopicEntry {
    fn is_opened_by(&self, family: &str, declared: &[&str]) -> bool {
        let declares = |c: &String| declared.contains(&c.as_str());
        self.families.iter().any(|f| f == family) && self.components.iter().any(declares)
    }
}

#[derive(Debug, Deserialize)]
pub struct IndexEntry {
    #[serde(rename = "archivo")]
    pub file: String,
    #[serde(rename = "familia")]
    pub family: String,
    #[serde(rename = "subtipos")]
    pub subtypes: Vec<String>,
}

/// How far the review of a sheet got (docs/familias/fichas/LEEME.md §3).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SheetStatus {
    Draft,
    CouncilApproved,
    UserApproved,
}

impl SheetStatus {
    pub fn label(self) -> &'static str {
        match self {
            SheetStatus::Draft => "borrador",
            SheetStatus::CouncilApproved => "aprobada por el consejo",
            SheetStatus::UserApproved => "aprobada por el usuario",
        }
    }

    /// The status a header cell states. A sheet the council approved as a draft is approved by
    /// the council; one still «pendiente del consejo» is a draft.
    pub fn from_header(cell: &str) -> SheetStatus {
        let cell = cell.to_lowercase();
        if cell.contains("aprobada por el usuario") || cell.contains("aprobado por el usuario") {
            SheetStatus::UserApproved
        } else if cell.contains("por el consejo") && !cell.contains("pendiente del consejo") {
            SheetStatus::CouncilApproved
        } else {
            SheetStatus::Draft
        }
    }
}

/// The sheet that covers an object.
#[derive(Clone, Debug, PartialEq)]
pub struct Sheet {
    pub path: PathBuf,
    pub file: String,
    pub status: SheetStatus,
    /// The status cell of the header row of that subtype, as the sheet writes it.
    pub status_text: String,
}

impl SheetIndex {
    pub fn load(dir: &Path) -> Result<SheetIndex, RedesError> {
        SheetIndex::load_from(&DiskStorage, dir)
    }

    /// [`SheetIndex::load`] from `storage` (F15-08b, D61).
    pub fn load_from(storage: &dyn Storage, dir: &Path) -> Result<SheetIndex, RedesError> {
        let path = dir.join(INDEX_FILE);
        let text = read_text(storage, &path)?;
        let index: SheetIndex = serde_json::from_str(&text)
            .map_err(|e| redes_err!(FormatParse, "{}: {e}", path.display()))?;
        if index.schema != INDEX_SCHEMA {
            return Err(redes_err!(
                FormatVersion,
                "{}: esquema {} (se espera {INDEX_SCHEMA})",
                path.display(),
                index.schema
            ));
        }
        // The inspector opens a sheet with the default program: an index found up the folders
        // names only markdown inside its own folder, never a program (audit SEG-06).
        let files = index.sheets.iter().map(|e| &e.file);
        if let Some(file) = files
            .chain(index.topics.iter().map(|t| &t.file))
            .find(|f| crate::storage::stays_inside(f).is_err() || !f.ends_with(".md"))
        {
            return Err(redes_err!(
                FormatField,
                "{}: la ficha «{file}» no es un .md dentro de la carpeta de fichas",
                path.display()
            ));
        }
        Ok(index)
    }

    /// The file of the sheet of this subtype: the one that names it, else the one that covers
    /// its whole family.
    pub fn file_for(&self, family: &str, subtype: &str) -> Option<&str> {
        let of_family = || self.sheets.iter().filter(|e| e.family == family);
        let covering = |key: &str| of_family().find(|e| e.subtypes.iter().any(|s| s == key));
        covering(subtype)
            .or_else(|| covering(WHOLE_FAMILY))
            .map(|e| e.file.as_str())
    }

    /// The topic sheets an object of `family` that declares the attributes `declared` opens.
    pub fn topics_for<'a>(
        &'a self,
        family: &'a str,
        declared: &'a [&'a str],
    ) -> impl Iterator<Item = &'a TopicEntry> {
        self.topics
            .iter()
            .filter(move |t| t.is_opened_by(family, declared))
    }

    /// The sheets of a family, each with the subtypes it covers.
    pub fn of_family<'a>(&'a self, family: &'a str) -> impl Iterator<Item = &'a IndexEntry> {
        self.sheets.iter().filter(move |e| e.family == family)
    }
}

/// The sheet that covers this family and subtype in `dir`, or `None` («sin ficha»).
pub fn find_sheet(dir: &Path, family: &str, subtype: &str) -> Result<Option<Sheet>, RedesError> {
    find_sheet_in(&DiskStorage, dir, family, subtype)
}

/// [`find_sheet`] in `storage`.
pub fn find_sheet_in(
    storage: &dyn Storage,
    dir: &Path,
    family: &str,
    subtype: &str,
) -> Result<Option<Sheet>, RedesError> {
    let index = SheetIndex::load_from(storage, dir)?;
    let Some(file) = index.file_for(family, subtype) else {
        return Ok(None);
    };
    let path = dir.join(file);
    let text = read_text(storage, &path)?;
    let status_text = header_status(&text, family, subtype).unwrap_or_default();
    Ok(Some(Sheet {
        status: SheetStatus::from_header(&status_text),
        file: file.to_string(),
        path,
        status_text,
    }))
}

/// What the inspector and `objeto ver` say of the sheet of a family and subtype.
#[derive(Clone, Debug, PartialEq)]
pub enum SheetLine {
    Found(Sheet),
    /// No sheet covers it, or the sheets folder is not there (the reason).
    Missing(String),
}

impl SheetLine {
    pub fn of(dir: Option<&Path>, family: &str, subtype: &str) -> SheetLine {
        SheetLine::of_in(&DiskStorage, dir, family, subtype)
    }

    /// [`SheetLine::of`] reading the sheets from `storage`.
    pub fn of_in(
        storage: &dyn Storage,
        dir: Option<&Path>,
        family: &str,
        subtype: &str,
    ) -> SheetLine {
        let Some(dir) = dir else {
            return SheetLine::Missing(format!("{NO_SHEET} (no se encontró {SHEETS_DIR})"));
        };
        match find_sheet_in(storage, dir, family, subtype) {
            Ok(Some(sheet)) => SheetLine::Found(sheet),
            Ok(None) => SheetLine::Missing(NO_SHEET.to_string()),
            Err(why) => SheetLine::Missing(format!("{NO_SHEET} ({why})")),
        }
    }

    /// «file · status», or why there is none.
    pub fn text(&self) -> String {
        match self {
            SheetLine::Found(s) => format!("{} · {}", s.file, s.status.label()),
            SheetLine::Missing(why) => why.clone(),
        }
    }
}

/// The topic sheets in `dir` an object opens; none when the folder or the index cannot be read
/// (the line of its own sheet already says why).
pub fn topic_sheets(dir: Option<&Path>, family: &str, declared: &[&str]) -> Vec<Sheet> {
    topic_sheets_in(&DiskStorage, dir, family, declared)
}

/// [`topic_sheets`] reading the sheets from `storage`.
pub fn topic_sheets_in(
    storage: &dyn Storage,
    dir: Option<&Path>,
    family: &str,
    declared: &[&str],
) -> Vec<Sheet> {
    dir.and_then(|dir| find_topic_sheets_in(storage, dir, family, declared).ok())
        .unwrap_or_default()
}

/// The topic sheets in `dir` an object of `family` that declares the attributes `declared`
/// opens, with the status of the first row of each header (F20-09c).
pub fn find_topic_sheets(
    dir: &Path,
    family: &str,
    declared: &[&str],
) -> Result<Vec<Sheet>, RedesError> {
    find_topic_sheets_in(&DiskStorage, dir, family, declared)
}

/// [`find_topic_sheets`] in `storage`.
pub fn find_topic_sheets_in(
    storage: &dyn Storage,
    dir: &Path,
    family: &str,
    declared: &[&str],
) -> Result<Vec<Sheet>, RedesError> {
    let index = SheetIndex::load_from(storage, dir)?;
    index
        .topics_for(family, declared)
        .map(|topic| {
            let path = dir.join(&topic.file);
            let text = read_text(storage, &path)?;
            let status_text = header_rows(&text)
                .into_iter()
                .next()
                .map(|row| row.2)
                .unwrap_or_default();
            Ok(Sheet {
                status: SheetStatus::from_header(&status_text),
                file: topic.file.clone(),
                path,
                status_text,
            })
        })
        .collect()
}

/// The first folder of sheets found in any of `starts` or their parents: the repository when run
/// from it, the portable package next to the executable (D23).
pub fn sheets_dir_from(starts: &[PathBuf]) -> Option<PathBuf> {
    sheets_dir_in(&DiskStorage, starts)
}

/// [`sheets_dir_from`] in `storage`.
pub fn sheets_dir_in(storage: &dyn Storage, starts: &[PathBuf]) -> Option<PathBuf> {
    starts
        .iter()
        .flat_map(|start| start.ancestors())
        .map(|dir| dir.join(SHEETS_DIR))
        .find(|dir| storage.is_file(&dir.join(INDEX_FILE)))
}

fn read_text(storage: &dyn Storage, path: &Path) -> Result<String, RedesError> {
    storage
        .read_to_string(path)
        .map_err(|e| RedesError::io_at(path, &e))
}

/// The status cell of the header row of this family and subtype; a row whose status reads
/// «ídem» takes the one above. Without a row naming the subtype, the first row of the family.
pub fn header_status(sheet: &str, family: &str, subtype: &str) -> Option<String> {
    let rows = header_rows(sheet);
    let family_cell = format!("`{family}`");
    let subtype_cell = format!("`{subtype}`");
    let of_family = || rows.iter().filter(|r| r.0.contains(&family_cell));
    of_family()
        .find(|r| r.1.contains(&subtype_cell))
        .or_else(|| of_family().next())
        .map(|r| r.2.clone())
}

/// (first cell, second cell, status) of each row of the table that opens the sheet, with every
/// «ídem» replaced by the status it repeats.
fn header_rows(sheet: &str) -> Vec<(String, String, String)> {
    let table = sheet
        .lines()
        .skip(1)
        .take_while(|l| !l.starts_with("## "))
        .skip_while(|l| !l.starts_with('|'))
        .take_while(|l| l.starts_with('|'))
        .filter(|l| !l.starts_with("|---"))
        .skip(1);
    let mut rows = Vec::new();
    let mut previous = String::new();
    for line in table {
        let cells: Vec<&str> = line
            .trim()
            .trim_matches('|')
            .split('|')
            .map(str::trim)
            .collect();
        let (Some(first), Some(second), Some(last)) = (cells.first(), cells.get(1), cells.last())
        else {
            continue;
        };
        let status = if last.starts_with("ídem") {
            previous.clone()
        } else {
            last.to_string()
        };
        previous = status.clone();
        rows.push((first.to_string(), second.to_string(), status));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::families;

    fn repo_sheets() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("../..")
            .join(SHEETS_DIR)
    }

    /// F15-08b: the index, the sheets and the folder search read from any storage.
    #[test]
    fn sheets_are_found_in_a_storage_without_the_disk() {
        use crate::storage::MemoryStorage;
        let dir = Path::new("paquete").join(SHEETS_DIR);
        let index = r#"{"schema": "redes.fichas/1", "fichas": [
            {"archivo": "pozo.md", "familia": "saneamiento.pozo", "subtipos": ["*"]}]}"#;
        let sheet = "| Familia | Subtipo | Estado |\n|---|---|---|\n\
                     | `saneamiento.pozo` | `inspeccion` | aprobada por el usuario |\n";
        let storage = MemoryStorage::new()
            .with(dir.join(INDEX_FILE), index.as_bytes().to_vec())
            .with(dir.join("pozo.md"), sheet.as_bytes().to_vec());
        let starts = [Path::new("paquete").join("bin")];
        assert_eq!(sheets_dir_in(&storage, &starts), Some(dir.clone()));
        let found = find_sheet_in(&storage, &dir, "saneamiento.pozo", "inspeccion")
            .unwrap()
            .expect("the sheet covering the family");
        assert_eq!(found.file, "pozo.md");
        assert_eq!(
            find_sheet_in(&storage, &dir, "agua.tanque", "x").unwrap(),
            None
        );
        let missing = SheetIndex::load_from(&storage, Path::new("otra")).unwrap_err();
        assert_eq!(missing.code(), crate::error::ErrorCode::IoNotFound);
    }

    fn sheet_files() -> Vec<String> {
        let mut files: Vec<String> = std::fs::read_dir(repo_sheets())
            .unwrap()
            .filter_map(|e| e.ok()?.file_name().into_string().ok())
            .filter(|f| f.ends_with(".md") && f != "LEEME.md" && f != "_plantilla.md")
            .collect();
        files.sort();
        files
    }

    #[test]
    fn the_index_names_registry_keys_and_every_sheet_of_the_folder() {
        let index = SheetIndex::load(&repo_sheets()).unwrap();
        let mut covered = std::collections::BTreeSet::new();
        for e in &index.sheets {
            let def = families::family(&e.family)
                .unwrap_or_else(|| panic!("{}: family {} not in the registry", e.file, e.family));
            for s in &e.subtypes {
                assert!(
                    s == WHOLE_FAMILY || def.ty(s).is_some(),
                    "{}: subtype {}.{s} not in the registry",
                    e.file,
                    e.family
                );
                assert!(
                    covered.insert((e.family.clone(), s.clone())),
                    "{}.{s} covered twice",
                    e.family
                );
            }
            assert!(repo_sheets().join(&e.file).is_file(), "{}", e.file);
        }
        for file in sheet_files() {
            assert!(
                index.sheets.iter().any(|e| e.file == file)
                    || index.topics.iter().any(|t| t.file == file),
                "{file} is not in {INDEX_FILE}"
            );
        }
    }

    /// A sheet named after a registry family (`agua.filtro.md`) or family and subtype
    /// (`saneamiento.pozo.inspeccion.md`) is what the lookup opens for it.
    #[test]
    fn every_sheet_named_after_a_registry_key_is_found_for_it() {
        let index = SheetIndex::load(&repo_sheets()).unwrap();
        let mut named = 0;
        for file in sheet_files() {
            let stem = file.trim_end_matches(".md");
            if let Some(def) = families::family(stem) {
                assert!(
                    def.types
                        .iter()
                        .any(|t| index.file_for(stem, t.key) == Some(file.as_str())),
                    "{file}"
                );
                named += 1;
                continue;
            }
            let Some((family, subtype)) = stem.rsplit_once('.') else {
                continue;
            };
            if families::family(family).is_some_and(|d| d.ty(subtype).is_some()) {
                assert_eq!(index.file_for(family, subtype), Some(file.as_str()));
                named += 1;
            }
        }
        assert!(named >= 30, "{named} sheets named after registry keys");
    }

    /// Every topic opens from attributes of the registry that its families declare.
    #[test]
    fn topic_components_are_attributes_of_their_families() {
        let index = SheetIndex::load(&repo_sheets()).unwrap();
        assert!(!index.topics.is_empty());
        for topic in &index.topics {
            assert!(repo_sheets().join(&topic.file).is_file(), "{}", topic.file);
            for f in &topic.families {
                let def = families::family(f)
                    .unwrap_or_else(|| panic!("{}: family {f} not in the registry", topic.file));
                for c in &topic.components {
                    assert!(def.attr(c).is_some(), "{}: {f} has no {c}", topic.file);
                }
            }
        }
    }

    /// F20-09c: a manhole that declares its pipe joint opens the joint sheet; one that does not,
    /// or another family with the same attribute name, does not.
    #[test]
    fn a_topic_sheet_opens_only_from_an_object_that_declares_its_component() {
        let dir = repo_sheets();
        let opened = |family: &str, declared: &[&str]| -> Vec<String> {
            find_topic_sheets(&dir, family, declared)
                .unwrap()
                .into_iter()
                .map(|s| s.file)
                .collect()
        };
        assert_eq!(
            opened("saneamiento.pozo", &["diametro_interior", "junta_conexion"]),
            ["tuberia.union-pozo.md"]
        );
        assert!(opened("saneamiento.pozo", &["diametro_interior"]).is_empty());
        assert!(opened("agua.tanque", &["junta_conexion"]).is_empty());
        assert_eq!(
            opened("agua.tanque", &["dn_rebose"]),
            ["agua.tanque.accesorios.md"]
        );
        assert!(opened("agua.tanque", &["material"]).is_empty());
        assert_eq!(
            opened("agua.tuberia", &["tipo_junta"]),
            ["tuberia.juntas.md"]
        );
        let joints = find_topic_sheets(&dir, "saneamiento.pozo", &["junta_conexion"]).unwrap();
        assert_eq!(joints[0].status, SheetStatus::UserApproved);
        assert!(joints[0].path.is_file());
    }

    #[test]
    fn a_known_subtype_resolves_with_the_status_of_its_header() {
        let dir = repo_sheets();
        let manhole = find_sheet(&dir, "saneamiento.pozo", "inspeccion")
            .unwrap()
            .unwrap();
        assert_eq!(manhole.file, "saneamiento.pozo.inspeccion.md");
        assert_eq!(manhole.status, SheetStatus::UserApproved);
        assert!(manhole.path.is_file());
        let contact = find_sheet(&dir, "agua.tanque", "contacto")
            .unwrap()
            .unwrap();
        assert_eq!(contact.file, "agua.tanque.contacto.md");
        assert_eq!(contact.status, SheetStatus::CouncilApproved);
        let tank = find_sheet(&dir, "agua.tanque", "elevado").unwrap().unwrap();
        assert_eq!(tank.file, "agua.tanque.md");
        let reactor = find_sheet(&dir, "saneamiento.reactor", "uasb")
            .unwrap()
            .unwrap();
        assert_eq!(reactor.status, SheetStatus::UserApproved);
    }

    #[test]
    fn an_unknown_family_or_subtype_has_no_sheet() {
        let dir = repo_sheets();
        assert_eq!(find_sheet(&dir, "agua.medidor", "velocidad").unwrap(), None);
        assert_eq!(
            find_sheet(&dir, "comun.aforador", "no_existe").unwrap(),
            None
        );
        assert_eq!(find_sheet(&dir, "no.existe", "x").unwrap(), None);
    }

    #[test]
    fn the_header_status_follows_idem_and_reads_the_review() {
        let sheet = "# X\n\n| Familia | Subtipo | Receta | Estado |\n|---|---|---|---|\n\
            | `f.a` | `uno` | r | borrador, pendiente del consejo (F20-07) |\n\
            | `f.a` | `dos`, `tres` | sin receta | ídem; sin fuente |\n\
            | `f.a` | `cuatro` | sin receta | aprobada por el consejo (01/12), pendiente de ratificar |\n\
            \n## 1. Qué es\n| `f.a` | `cinco` | x | aprobada por el usuario |\n";
        let status = |s: &str| header_status(sheet, "f.a", s).unwrap();
        assert_eq!(status("tres"), "borrador, pendiente del consejo (F20-07)");
        assert_eq!(SheetStatus::from_header(&status("dos")), SheetStatus::Draft);
        assert_eq!(
            SheetStatus::from_header(&status("cuatro")),
            SheetStatus::CouncilApproved
        );
        assert_eq!(
            status("cinco"),
            status("uno"),
            "only the opening table counts"
        );
        assert_eq!(
            SheetStatus::from_header("borrador, aprobado por el consejo como borrador (01/12)"),
            SheetStatus::CouncilApproved
        );
        assert_eq!(
            SheetStatus::from_header("aprobada por el usuario el 30/11/2026 (F20-01)"),
            SheetStatus::UserApproved
        );
        assert_eq!(header_status(sheet, "otra.familia", "uno"), None);
    }

    #[test]
    fn the_sheets_folder_is_found_from_any_folder_below_the_repository() {
        let deep = Path::new(env!("CARGO_MANIFEST_DIR")).join("src");
        let found = sheets_dir_from(&[PathBuf::from("Z:/no/such/place"), deep]).unwrap();
        assert!(found.join(INDEX_FILE).is_file());
    }
}
