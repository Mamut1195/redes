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
}

/// Files held in memory under the paths the commands name: an import without the disk.
#[derive(Clone, Debug, Default)]
pub struct FuentesMemoria {
    files: BTreeMap<PathBuf, Vec<u8>>,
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
}

impl Fuentes for FuentesMemoria {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        match self.files.get(ruta) {
            Some(bytes) => Ok(Box::new(Cursor::new(bytes.as_slice()))),
            None => Err(RedesError::io(&std::io::Error::new(
                std::io::ErrorKind::NotFound,
                format!("no existe {}", ruta.display()),
            ))),
        }
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.files.contains_key(ruta)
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
    fn without_sources_nothing_is_read() {
        let err = SinFuentes.leer(Path::new("a")).unwrap_err();
        assert_eq!(err.code(), ErrorCode::Internal);
        assert!(!SinFuentes.existe(Path::new("a")));
    }
}
