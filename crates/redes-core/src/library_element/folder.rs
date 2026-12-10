//! A hostile element (F25-02, D131; docs/28 §7): an element folder only brings data, so every
//! path it names stays inside it, every file it holds is of an admitted kind, and nothing it holds
//! is read past its cap. Nothing an element brings is ever run: validating only reads.

use std::io::Read;
use std::path::{Path, PathBuf};

use super::Findings;
use crate::biblioteca::MeshReadLimits;
use crate::error::{ErrorCode, RedesError};
use crate::sources::Fuentes;

const MIB: u64 = 1 << 20;
/// The manifest is read up to this many bytes, never parsed past it.
pub const MAX_MANIFEST_BYTES: u64 = 8 * MIB;
pub const MAX_MODEL_BYTES: u64 = 64 * MIB;
pub const MAX_FOLDER_BYTES: u64 = 256 * MIB;
/// Measuring the `.glb` reads at most twice the largest model's bytes and measures at most this
/// many triangles, every instance counted: well above any element within its level's cap (D143).
pub const MESH_READ_LIMITS: MeshReadLimits = MeshReadLimits {
    accessor_bytes: 2 * MAX_MODEL_BYTES,
    triangles: 2_000_000,
};

/// The folder of the element's source (a `.blend`, a SolidCraft script, a recipe).
pub const SOURCE_FOLDER: &str = "fuente";
const DATA_EXTENSIONS: &[&str] = &["json", "glb", "txt", "md"];
/// Admitted only in [`SOURCE_FOLDER`]: kept as data, run only to generate a variant (D138).
const SOURCE_EXTENSIONS: &[&str] = &["blend", "sc", "py"];

/// The element's folder and where it really is once its links are resolved.
pub(super) struct ElementFolder {
    folder: PathBuf,
    root: PathBuf,
}

impl ElementFolder {
    /// Surveys `folder`: no file leads out of it, each is of an admitted kind and all of them
    /// stay within [`MAX_FOLDER_BYTES`]. `None` when the folder cannot be walked.
    pub(super) fn survey(
        sources: &dyn Fuentes,
        folder: &Path,
        found: &mut Findings,
    ) -> Option<ElementFolder> {
        let walked = sources
            .list_files(folder)
            .and_then(|files| Ok((sources.canonical(folder)?, files)));
        let (root, files) = match walked {
            Ok(walked) => walked,
            Err(e) => {
                found.invalid(
                    "",
                    format!("la carpeta no se puede recorrer: {}", e.message()),
                );
                return None;
            }
        };
        let mut total: u64 = 0;
        for file in &files {
            let name = file.path.strip_prefix(folder).unwrap_or(&file.path);
            if !file.resolved.as_ref().is_some_and(|r| r.starts_with(&root)) {
                found.error(
                    ErrorCode::LibraryPathOutside,
                    "",
                    format!(
                        "«{}» es un enlace que lleva fuera de la carpeta del elemento",
                        name.display()
                    ),
                );
            } else if !is_admitted(name) {
                found.error(
                    ErrorCode::LibraryFileNotAdmitted,
                    "",
                    format!(
                        "«{}»: un elemento solo trae {} y, en {SOURCE_FOLDER}/, también {}; nada de lo que trae se ejecuta",
                        name.display(),
                        dotted(DATA_EXTENSIONS),
                        dotted(SOURCE_EXTENSIONS)
                    ),
                );
            }
            total = total.saturating_add(file.bytes);
        }
        if total > MAX_FOLDER_BYTES {
            found.error(
                ErrorCode::LibraryElementTooLarge,
                "",
                format!(
                    "la carpeta pesa {} MB y el tope es {} MB",
                    total / MIB,
                    MAX_FOLDER_BYTES / MIB
                ),
            );
        }
        Some(ElementFolder {
            folder: folder.to_path_buf(),
            root,
        })
    }

    /// The file `name` that the manifest names in `field`, if it stays inside the folder: neither
    /// written to leave it nor leading out through a link. What leaves is never read.
    pub(super) fn confine(
        &self,
        sources: &dyn Fuentes,
        field: &str,
        name: &str,
        found: &mut Findings,
    ) -> Option<PathBuf> {
        if let Err(why) = stays_inside(name) {
            found.error(
                ErrorCode::LibraryPathOutside,
                field,
                format!("«{name}»: {why}; solo se admiten rutas dentro de la carpeta del elemento"),
            );
            return None;
        }
        let path = self.folder.join(name);
        // A file that is not there has no canonical path on the disk: the caller says it lacks.
        if let Ok(real) = sources.canonical(&path)
            && !real.starts_with(&self.root)
        {
            found.error(
                ErrorCode::LibraryPathOutside,
                field,
                format!(
                    "«{name}» es un enlace que lleva fuera de la carpeta del elemento ({})",
                    real.display()
                ),
            );
            return None;
        }
        Some(path)
    }
}

/// Why `name`, as a manifest writes it, would leave the element's folder.
fn stays_inside(name: &str) -> Result<(), &'static str> {
    if name.trim().is_empty() {
        return Err("ruta vacía");
    }
    if name.starts_with("\\\\") || name.starts_with("//") {
        return Err("ruta UNC (\\\\servidor\\recurso)");
    }
    if name.starts_with(['/', '\\']) {
        return Err("ruta absoluta");
    }
    if name.contains(':') {
        return Err("ruta con unidad (C:) o con flujo alterno (archivo:flujo)");
    }
    if name.split(['/', '\\']).any(|part| part == "..") {
        return Err("sube de carpeta con «..»");
    }
    Ok(())
}

fn is_admitted(name: &Path) -> bool {
    let Some(extension) = name
        .extension()
        .map(|e| e.to_string_lossy().to_ascii_lowercase())
    else {
        return false;
    };
    let in_source = name
        .components()
        .next()
        .is_some_and(|first| first.as_os_str() == SOURCE_FOLDER);
    DATA_EXTENSIONS.contains(&extension.as_str())
        || (in_source && SOURCE_EXTENSIONS.contains(&extension.as_str()))
}

fn dotted(extensions: &[&str]) -> String {
    extensions
        .iter()
        .map(|e| format!(".{e}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// The bytes of `path`, read up to `cap` and no further: a file past it is
/// `E_BIB_ELEMENTO_GRANDE` in `field` and is not read whole.
pub(super) fn read_capped(
    sources: &dyn Fuentes,
    path: &Path,
    cap: u64,
    field: &str,
    found: &mut Findings,
) -> Option<Vec<u8>> {
    let mut bytes = Vec::new();
    let read = sources.abrir(path).and_then(|reader| {
        reader
            .take(cap.saturating_add(1))
            .read_to_end(&mut bytes)
            .map_err(|e| RedesError::io_at(path, &e))
    });
    if let Err(e) = read {
        found.invalid(field, e.message());
        return None;
    }
    if bytes.len() as u64 > cap {
        found.error(
            ErrorCode::LibraryElementTooLarge,
            field,
            format!(
                "«{}» pasa de {} MB: no se lee",
                path.file_name().unwrap_or_default().to_string_lossy(),
                cap / MIB
            ),
        );
        return None;
    }
    Some(bytes)
}
