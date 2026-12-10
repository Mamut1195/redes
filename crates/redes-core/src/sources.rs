//! The `Fuentes` port (F15-14d, docs/25 §2.4 a): how an import reads the files of a delivery.
//!
//! The import commands carry paths; `aplicar` reads them only through a [`Fuentes`], which the
//! CLI and the app fill from the disk ([`FuentesDisco`]) and the tests from memory
//! ([`FuentesMemoria`]). The core never opens a delivery by itself (F15-08, F15-08b), and the
//! journal keeps the [`Fingerprint`] of what was read (D46 P4).

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::io::{Cursor, Read, Seek};
use std::path::{Path, PathBuf};

use crate::base::Fingerprint;
use crate::error::RedesError;

/// A file of a delivery, open from its start: the LAS and TIFF readers seek in it.
pub trait Lectura: Read + Seek {}

impl<T: Read + Seek + ?Sized> Lectura for T {}

/// A file found under a folder: its path as listed, its size and where it really lands once its
/// links are resolved (`None` when it leads nowhere). A link is listed, never followed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ListedFile {
    pub path: PathBuf,
    pub bytes: u64,
    pub resolved: Option<PathBuf>,
}

/// Where the files of a delivery come from.
pub trait Fuentes {
    /// Opens `ruta` from its start; a missing file is `E_IO_NOT_FOUND`.
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError>;

    /// Whether `ruta` is a file that [`Fuentes::abrir`] would open (the world file beside an
    /// orthophoto is looked for this way).
    fn existe(&self, ruta: &Path) -> bool;

    /// The whole of `ruta`.
    fn leer(&self, ruta: &Path) -> Result<Vec<u8>, RedesError> {
        let mut bytes = Vec::new();
        self.abrir(ruta)?
            .read_to_end(&mut bytes)
            .map_err(|e| RedesError::io(&e))?;
        Ok(bytes)
    }

    /// The whole of `ruta` as UTF-8 text; other bytes are an `E_IO` error, as reading a text
    /// file from the disk gives.
    fn leer_texto(&self, ruta: &Path) -> Result<String, RedesError> {
        String::from_utf8(self.leer(ruta)?)
            .map_err(|e| RedesError::io(&std::io::Error::new(std::io::ErrorKind::InvalidData, e)))
    }

    /// Every file under `folder`, at any depth (F25-02): what a library element brings along.
    fn list_files(&self, folder: &Path) -> Result<Vec<ListedFile>, RedesError> {
        Err(crate::redes_err!(
            Internal,
            "estas fuentes no recorren carpetas ({})",
            folder.display()
        ))
    }

    /// `path` with its links resolved: where reading it really lands (F25-02).
    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        Err(crate::redes_err!(
            Internal,
            "estas fuentes no resuelven rutas ({})",
            path.display()
        ))
    }
}

/// The files on the disk, as the CLI and the app read a delivery.
#[derive(Clone, Copy, Debug, Default)]
pub struct FuentesDisco;

impl Fuentes for FuentesDisco {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        let file = std::fs::File::open(ruta).map_err(|e| RedesError::io(&e))?;
        Ok(Box::new(std::io::BufReader::with_capacity(1 << 20, file)))
    }

    fn existe(&self, ruta: &Path) -> bool {
        ruta.is_file()
    }

    fn list_files(&self, folder: &Path) -> Result<Vec<ListedFile>, RedesError> {
        let mut out = Vec::new();
        walk_disk(folder, &mut out)?;
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        std::fs::canonicalize(path).map_err(|e| RedesError::io_at(path, &e))
    }
}

/// Lists `dir` into `out` without following links: a link (to a file or a folder) is one entry
/// with where it leads, so a link cannot pull a foreign tree into the listing.
fn walk_disk(dir: &Path, out: &mut Vec<ListedFile>) -> Result<(), RedesError> {
    let entries = std::fs::read_dir(dir).map_err(|e| RedesError::io_at(dir, &e))?;
    for entry in entries {
        let path = entry.map_err(|e| RedesError::io_at(dir, &e))?.path();
        let meta = std::fs::symlink_metadata(&path).map_err(|e| RedesError::io_at(&path, &e))?;
        if meta.is_dir() {
            walk_disk(&path, out)?;
            continue;
        }
        let bytes = std::fs::metadata(&path).map_or(0, |target| target.len());
        let resolved = std::fs::canonicalize(&path).ok();
        out.push(ListedFile {
            path,
            bytes,
            resolved,
        });
    }
    Ok(())
}

/// Files held in memory under the paths the commands name: an import without the disk.
#[derive(Clone, Debug, Default)]
pub struct FuentesMemoria {
    files: BTreeMap<PathBuf, Vec<u8>>,
    links: BTreeMap<PathBuf, PathBuf>,
}

impl FuentesMemoria {
    pub fn new() -> FuentesMemoria {
        FuentesMemoria::default()
    }

    /// Adds `bytes` as the file `ruta`.
    pub fn con(mut self, ruta: impl Into<PathBuf>, bytes: impl Into<Vec<u8>>) -> FuentesMemoria {
        self.files.insert(ruta.into(), bytes.into());
        self
    }

    /// Adds `ruta` as a link that leads to `target`, as a hostile delivery would bring.
    pub fn with_link(mut self, ruta: impl Into<PathBuf>, target: impl Into<PathBuf>) -> Self {
        self.links.insert(ruta.into(), target.into());
        self
    }

    fn resolve(&self, path: &Path) -> PathBuf {
        self.links
            .iter()
            .find_map(|(link, target)| Some(target.join(path.strip_prefix(link).ok()?)))
            .map_or_else(|| path.to_path_buf(), |p| p.components().collect())
    }
}

impl Fuentes for FuentesMemoria {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        match self.files.get(&self.resolve(ruta)) {
            Some(bytes) => Ok(Box::new(Cursor::new(bytes.as_slice()))),
            None => Err(RedesError::io(&std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("no existe {}", ruta.display()),
            ))),
        }
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.files.contains_key(&self.resolve(ruta))
    }

    fn list_files(&self, folder: &Path) -> Result<Vec<ListedFile>, RedesError> {
        let files = self.files.iter().map(|(path, bytes)| (path, bytes.len()));
        let links = self.links.keys().map(|link| {
            let target = self.resolve(link);
            (link, self.files.get(&target).map_or(0, Vec::len))
        });
        let mut out: Vec<ListedFile> = files
            .chain(links)
            .filter(|(path, _)| path.starts_with(folder))
            .map(|(path, bytes)| ListedFile {
                path: path.clone(),
                bytes: bytes as u64,
                resolved: Some(self.resolve(path)),
            })
            .collect();
        out.sort_by(|a, b| a.path.cmp(&b.path));
        Ok(out)
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        Ok(self.resolve(path))
    }
}

/// Other [`Fuentes`] with relative paths read from `folder`: a batch's commands name their files
/// from the batch's own folder (D58), so the journal keeps the path as the batch wrote it.
pub struct FuentesEnCarpeta<'a> {
    inner: &'a dyn Fuentes,
    folder: PathBuf,
}

impl<'a> FuentesEnCarpeta<'a> {
    pub fn new(inner: &'a dyn Fuentes, folder: impl Into<PathBuf>) -> FuentesEnCarpeta<'a> {
        FuentesEnCarpeta {
            inner,
            folder: folder.into(),
        }
    }

    fn resolve(&self, ruta: &Path) -> PathBuf {
        self.folder.join(ruta)
    }
}

impl Fuentes for FuentesEnCarpeta<'_> {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        self.inner.abrir(&self.resolve(ruta))
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.inner.existe(&self.resolve(ruta))
    }

    fn list_files(&self, folder: &Path) -> Result<Vec<ListedFile>, RedesError> {
        self.inner.list_files(&self.resolve(folder))
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        self.inner.canonical(&self.resolve(path))
    }
}

/// No files at all: what the commands that read none are applied with.
#[derive(Clone, Copy, Debug, Default)]
pub struct SinFuentes;

impl Fuentes for SinFuentes {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        Err(crate::redes_err!(
            Internal,
            "la orden lee {} y se aplicó sin fuentes: use `aplicar_con`",
            ruta.display()
        ))
    }

    fn existe(&self, _ruta: &Path) -> bool {
        false
    }
}

/// [`Fuentes`] that keeps the fingerprint of every file the import opens, taken as it is first
/// opened: what the import then reads is what the journal cites.
pub(crate) struct Huellas<'a> {
    inner: &'a dyn Fuentes,
    seen: RefCell<BTreeMap<PathBuf, Fingerprint>>,
}

impl<'a> Huellas<'a> {
    pub(crate) fn new(inner: &'a dyn Fuentes) -> Huellas<'a> {
        Huellas {
            inner,
            seen: RefCell::new(BTreeMap::new()),
        }
    }

    /// The fingerprint of `ruta`, if the import opened it.
    pub(crate) fn of(&self, ruta: &Path) -> Option<Fingerprint> {
        self.seen.borrow().get(ruta).cloned()
    }
}

impl Fuentes for Huellas<'_> {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        if !self.seen.borrow().contains_key(ruta) {
            let mut reader = self.inner.abrir(ruta)?;
            let fingerprint =
                Fingerprint::of_reader(&mut reader).map_err(|e| RedesError::io(&e))?;
            self.seen
                .borrow_mut()
                .insert(ruta.to_path_buf(), fingerprint);
        }
        self.inner.abrir(ruta)
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.inner.existe(ruta)
    }

    fn list_files(&self, folder: &Path) -> Result<Vec<ListedFile>, RedesError> {
        self.inner.list_files(folder)
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        self.inner.canonical(path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::error::ErrorCode;

    #[test]
    fn memory_gives_back_its_bytes_and_refuses_what_it_lacks() {
        let fuentes = FuentesMemoria::new().con("a/plan.json", b"{}".to_vec());
        assert_eq!(fuentes.leer(Path::new("a/plan.json")).unwrap(), b"{}");
        assert!(fuentes.existe(Path::new("a/plan.json")));
        assert!(!fuentes.existe(Path::new("b.json")));
        let err = fuentes.leer(Path::new("b.json")).unwrap_err();
        assert_eq!(err.code(), ErrorCode::IoNotFound);
    }

    #[test]
    fn text_that_is_not_utf8_is_an_io_error() {
        let fuentes = FuentesMemoria::new().con("x.json", vec![0xff, 0xfe]);
        let err = fuentes.leer_texto(Path::new("x.json")).unwrap_err();
        assert_eq!(
            err.code(),
            ErrorCode::of_io(std::io::ErrorKind::InvalidData)
        );
    }

    #[test]
    fn the_fingerprints_are_those_of_the_files_opened() {
        let fuentes = FuentesMemoria::new()
            .con("a", b"uno".to_vec())
            .con("b", b"dos".to_vec());
        let huellas = Huellas::new(&fuentes);
        assert_eq!(huellas.leer(Path::new("a")).unwrap(), b"uno");
        huellas.leer(Path::new("a")).unwrap();
        assert_eq!(huellas.of(Path::new("a")), Some(Fingerprint::of(b"uno")));
        assert_eq!(huellas.of(Path::new("b")), None);
        assert!(huellas.existe(Path::new("b")));
    }

    #[test]
    fn a_relative_path_is_read_from_the_folder_and_an_absolute_one_as_it_is() {
        let absolute = std::env::current_dir().unwrap().join("abs.json");
        let fuentes = FuentesMemoria::new()
            .con(Path::new("lote").join("plan.json"), b"rel".to_vec())
            .con(&absolute, b"abs".to_vec());
        let in_folder = FuentesEnCarpeta::new(&fuentes, "lote");
        assert_eq!(in_folder.leer(Path::new("plan.json")).unwrap(), b"rel");
        assert_eq!(in_folder.leer(&absolute).unwrap(), b"abs");
        assert!(in_folder.existe(Path::new("plan.json")));
        assert!(!in_folder.existe(Path::new("otro.json")));
    }

    #[test]
    fn the_disk_lists_a_folder_and_a_junction_without_following_it() {
        let dir = crate::scratch::scratch_dir("listar");
        let folder = dir.join("elemento");
        std::fs::create_dir_all(folder.join("sub")).unwrap();
        std::fs::write(folder.join("a.json"), b"{}").unwrap();
        std::fs::write(folder.join("sub").join("b.txt"), b"hola").unwrap();
        let outside = dir.join("ajeno");
        std::fs::create_dir_all(&outside).unwrap();
        std::fs::write(outside.join("x.glb"), b"0123456789").unwrap();
        let junction = folder.join("enlace");
        let made = std::process::Command::new("cmd")
            .arg("/C")
            .arg("mklink")
            .arg("/J")
            .arg(&junction)
            .arg(&outside)
            .output()
            .unwrap();
        assert!(made.status.success(), "{made:?}");

        let listed = FuentesDisco.list_files(&folder).unwrap();
        let names: Vec<PathBuf> = listed
            .iter()
            .map(|f| f.path.strip_prefix(&folder).unwrap().to_path_buf())
            .collect();
        let expected: Vec<PathBuf> = ["a.json", "enlace", "sub/b.txt"]
            .iter()
            .map(|n| n.split('/').collect())
            .collect();
        assert_eq!(names, expected);
        let root = FuentesDisco.canonical(&folder).unwrap();
        let real_outside = FuentesDisco.canonical(&outside).unwrap();
        assert_eq!(listed[0].bytes, 2);
        assert_eq!(listed[2].bytes, 4);
        assert!(listed[0].resolved.as_ref().unwrap().starts_with(&root));
        assert_eq!(listed[1].resolved.as_ref(), Some(&real_outside));
        let through = FuentesDisco.canonical(&junction.join("x.glb")).unwrap();
        assert!(through.starts_with(&real_outside) && !through.starts_with(&root));
        let err = FuentesDisco.canonical(&folder.join("no.json")).unwrap_err();
        assert_eq!(err.code(), ErrorCode::IoNotFound);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_link_in_memory_reads_where_it_leads() {
        let fuentes = FuentesMemoria::new()
            .con("ajeno/x.glb", b"glb".to_vec())
            .con("e/a.json", b"{}".to_vec())
            .with_link("e/enlace", "ajeno");
        assert_eq!(fuentes.leer(Path::new("e/enlace/x.glb")).unwrap(), b"glb");
        assert!(fuentes.existe(Path::new("e/enlace/x.glb")));
        assert_eq!(
            fuentes.canonical(Path::new("e/enlace/x.glb")).unwrap(),
            Path::new("ajeno/x.glb")
        );
        let listed = fuentes.list_files(Path::new("e")).unwrap();
        assert_eq!(listed.len(), 2);
        assert_eq!(listed[1].path, Path::new("e/enlace"));
        assert_eq!(listed[1].resolved.as_deref(), Some(Path::new("ajeno")));
        assert!(SinFuentes.list_files(Path::new("e")).is_err());
        assert!(SinFuentes.canonical(Path::new("e")).is_err());
    }

    #[test]
    fn without_sources_nothing_is_read() {
        let err = SinFuentes.leer(Path::new("a")).unwrap_err();
        assert_eq!(err.code(), ErrorCode::Internal);
        assert!(!SinFuentes.existe(Path::new("a")));
    }
}
