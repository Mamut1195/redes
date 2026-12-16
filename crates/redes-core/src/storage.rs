//! The `Storage` port (F15-08b, D61): where the core keeps what it writes and reads back — the
//! project and its sidecar files, the library manifest, the exports — the write side of
//! [`crate::sources::Fuentes`].
//!
//! Every file the core touches outside an import goes through a [`Storage`]: the CLI and the app
//! use [`DiskStorage`] (the path wrappers such as [`crate::project_io::save`] do it for them) and
//! the tests [`MemoryStorage`]. The answers are `std::io` results so each caller keeps the error
//! it always gave (`E_IO_*` with or without the path, `E_TIN_INVALIDO`…).

use std::collections::{BTreeMap, BTreeSet};
use std::io::{self, Cursor, ErrorKind, Read, Seek, Write};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use crate::atomic_file::{FileLock, LOCK_TIMEOUT, ProcessLock};
use crate::error::RedesError;
use crate::sources::{Fuentes, Lectura, ListedFile};

/// A stored file open from its start; it can be kept and read from other threads (the
/// orthophoto's tiles are read as the views need them).
pub trait StoredFile: Read + Seek + Send {}

impl<T: Read + Seek + Send + ?Sized> StoredFile for T {}

/// What writes a stored file piece by piece.
pub type WriteFn<'a> = dyn FnMut(&mut dyn Write) -> io::Result<()> + 'a;

/// Where the core keeps its files.
pub trait Storage {
    /// Opens `path` from its start.
    fn open(&self, path: &Path) -> io::Result<Box<dyn StoredFile>>;

    /// Writes `path` whole, creating its folder: a reader finds the old content or the new one,
    /// never half of it; on failure nothing changes.
    fn write_with(&self, path: &Path, write: &mut WriteFn<'_>) -> io::Result<()>;

    /// The paths in folder `dir` (`""` and `"."` are the current folder).
    fn entries(&self, dir: &Path) -> io::Result<Vec<PathBuf>>;

    /// The folders in folder `dir` (`""` and `"."` are the current folder).
    fn folders(&self, dir: &Path) -> io::Result<Vec<PathBuf>>;

    /// Removes the file `path`.
    fn remove(&self, path: &Path) -> io::Result<()>;

    /// Removes the folder `dir` with everything in it.
    fn remove_folder(&self, dir: &Path) -> io::Result<()>;

    /// Whether anything is at `path`.
    fn exists(&self, path: &Path) -> bool;

    /// Whether `path` is a file.
    fn is_file(&self, path: &Path) -> bool;

    /// Holds `target` against other writers until the answer is dropped (the shared library's
    /// manifest is updated by several processes, F20-13).
    fn lock(&self, target: &Path) -> Result<StorageLock, RedesError>;

    /// Holds the `.redes` at `project` against other writers until the answer is dropped (D147):
    /// waits while another holds it and gives up, with `E_IO_BLOQUEADO`, once one same holder has
    /// kept it [`LOCK_TIMEOUT`]. A holder that dies releases it.
    fn lock_project(&self, project: &Path) -> Result<StorageLock, RedesError>;

    /// The size of `path` in bytes.
    fn len(&self, path: &Path) -> io::Result<u64> {
        self.open(path)?.seek(io::SeekFrom::End(0))
    }

    /// The whole of `path`.
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let mut bytes = Vec::new();
        self.open(path)?.read_to_end(&mut bytes)?;
        Ok(bytes)
    }

    /// The whole of `path` as UTF-8 text.
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        String::from_utf8(self.read(path)?).map_err(|e| io::Error::new(ErrorKind::InvalidData, e))
    }

    /// Writes `bytes` as the whole of `path` (see [`Storage::write_with`]).
    fn write(&self, path: &Path, bytes: &[u8]) -> io::Result<()> {
        self.write_with(path, &mut |w: &mut dyn Write| w.write_all(bytes))
    }
}

/// Held until dropped: see [`Storage::lock`] and [`Storage::lock_project`].
#[derive(Debug)]
pub struct StorageLock {
    _held: Held,
}

/// What a [`StorageLock`] keeps until it is dropped; never read, only dropped.
#[derive(Debug)]
enum Held {
    Nothing,
    File { _lock: FileLock },
    Process { _lock: ProcessLock },
    Memory { _hold: MemoryHold },
}

/// A project held in a [`MemoryStorage`]; released when dropped.
#[derive(Debug)]
struct MemoryHold {
    held: Arc<Mutex<BTreeSet<PathBuf>>>,
    path: PathBuf,
}

impl Drop for MemoryHold {
    fn drop(&mut self) {
        self.held
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .remove(&self.path);
    }
}

/// The folder a path lives in, with the current one as `.`: a bare name such as `-p cadena.redes`
/// lives in `.`, never in the empty path that `std::path::absolute` refuses (F19-01d).
pub fn folder_of(path: &Path) -> &Path {
    current_as_dot(path.parent().unwrap_or(Path::new("")))
}

/// Why `name`, a relative path a file writes (a `.redes`, a manifest, a recipe), would leave the
/// folder it is read from: empty, UNC, absolute, with a drive or a stream, or climbing with `..`.
/// The one guard for every such path (audit SEG-02): joining an absolute or UNC path to a folder
/// drops the folder, and opening a UNC share on Windows hands over the user's NTLM hash.
pub fn stays_inside(name: &str) -> Result<(), &'static str> {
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

/// [`stays_inside`] for the path a project or its library manifest writes in `field`, as the
/// error that refuses it (`E_PROJ_RUTA_FUERA`).
pub fn confined(field: &str, name: &str) -> Result<(), RedesError> {
    stays_inside(name).map_err(|why| {
        crate::redes_err!(
            ProjectPathOutside,
            "{field} «{name}»: {why}; solo se admiten rutas dentro de la carpeta del proyecto"
        )
    })
}

fn current_as_dot(dir: &Path) -> &Path {
    if dir.as_os_str().is_empty() {
        Path::new(".")
    } else {
        dir
    }
}

/// The files on the disk: written by temporary and rename (`atomic_file`), locked with a lock
/// file beside the target.
#[derive(Clone, Copy, Debug, Default)]
pub struct DiskStorage;

impl Storage for DiskStorage {
    fn open(&self, path: &Path) -> io::Result<Box<dyn StoredFile>> {
        Ok(Box::new(std::fs::File::open(path)?))
    }

    fn write_with(&self, path: &Path, write: &mut WriteFn<'_>) -> io::Result<()> {
        crate::atomic_file::write_atomic_streamed(path, |w| write(w))
    }

    fn entries(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        Ok(std::fs::read_dir(current_as_dot(dir))?
            .flatten()
            .map(|entry| entry.path())
            .collect())
    }

    fn folders(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let mut found = Vec::new();
        for entry in std::fs::read_dir(current_as_dot(dir))? {
            let entry = entry?;
            if entry.file_type()?.is_dir() {
                found.push(entry.path());
            }
        }
        Ok(found)
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        std::fs::remove_file(path)
    }

    fn remove_folder(&self, dir: &Path) -> io::Result<()> {
        std::fs::remove_dir_all(dir)
    }

    fn exists(&self, path: &Path) -> bool {
        path.exists()
    }

    fn is_file(&self, path: &Path) -> bool {
        path.is_file()
    }

    fn lock(&self, target: &Path) -> Result<StorageLock, RedesError> {
        Ok(StorageLock {
            _held: Held::File {
                _lock: FileLock::acquire(target, LOCK_TIMEOUT)?,
            },
        })
    }

    fn lock_project(&self, project: &Path) -> Result<StorageLock, RedesError> {
        Ok(StorageLock {
            _held: Held::Process {
                _lock: ProcessLock::acquire(project, LOCK_TIMEOUT)?,
            },
        })
    }

    fn len(&self, path: &Path) -> io::Result<u64> {
        std::fs::metadata(path).map(|m| m.len())
    }
}

/// Files held in memory under their paths: a save, an export or a library without the disk.
#[derive(Debug, Default)]
pub struct MemoryStorage {
    files: Mutex<BTreeMap<PathBuf, Arc<[u8]>>>,
    /// The projects held now ([`Storage::lock_project`]).
    held_projects: Arc<Mutex<BTreeSet<PathBuf>>>,
}

impl MemoryStorage {
    pub fn new() -> MemoryStorage {
        MemoryStorage::default()
    }

    /// Adds `bytes` as the file `path`.
    pub fn with(self, path: impl Into<PathBuf>, bytes: impl Into<Vec<u8>>) -> MemoryStorage {
        self.put(path.into(), bytes.into());
        self
    }

    /// The content of `path`, if it is there.
    pub fn get(&self, path: &Path) -> Option<Vec<u8>> {
        self.held().get(path).map(|b| b.to_vec())
    }

    /// Every path held, in order.
    pub fn paths(&self) -> Vec<PathBuf> {
        self.held().keys().cloned().collect()
    }

    fn put(&self, path: PathBuf, bytes: Vec<u8>) {
        self.held().insert(path, Arc::from(bytes));
    }

    fn held(&self) -> std::sync::MutexGuard<'_, BTreeMap<PathBuf, Arc<[u8]>>> {
        self.files.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn not_found(path: &Path) -> io::Error {
    io::Error::new(ErrorKind::NotFound, format!("no existe {}", path.display()))
}

impl Storage for MemoryStorage {
    fn open(&self, path: &Path) -> io::Result<Box<dyn StoredFile>> {
        let bytes = self
            .held()
            .get(path)
            .cloned()
            .ok_or_else(|| not_found(path))?;
        Ok(Box::new(Cursor::new(bytes)))
    }

    fn write_with(&self, path: &Path, write: &mut WriteFn<'_>) -> io::Result<()> {
        let mut bytes = Vec::new();
        write(&mut bytes)?;
        self.put(path.to_path_buf(), bytes);
        Ok(())
    }

    fn entries(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let dir = current_as_dot(dir);
        Ok(self
            .held()
            .keys()
            .filter(|p| folder_of(p) == dir)
            .cloned()
            .collect())
    }

    /// Memory holds files only: a folder is the first part of the paths held below `dir`.
    fn folders(&self, dir: &Path) -> io::Result<Vec<PathBuf>> {
        let here = current_as_dot(dir) == Path::new(".");
        let found: BTreeSet<PathBuf> = self
            .held()
            .keys()
            .filter_map(|p| {
                let rest = if here {
                    p.as_path()
                } else {
                    p.strip_prefix(dir).ok()?
                };
                let mut parts = rest.components();
                let first = Path::new(parts.next()?.as_os_str());
                // A file right in `dir` is no folder.
                parts.next()?;
                Some(if here {
                    first.to_path_buf()
                } else {
                    dir.join(first)
                })
            })
            .collect();
        Ok(found.into_iter().collect())
    }

    fn remove(&self, path: &Path) -> io::Result<()> {
        self.held()
            .remove(path)
            .map(|_| ())
            .ok_or_else(|| not_found(path))
    }

    fn remove_folder(&self, dir: &Path) -> io::Result<()> {
        let mut held = self.held();
        let before = held.len();
        held.retain(|p, _| !p.starts_with(dir));
        if held.len() == before {
            return Err(not_found(dir));
        }
        Ok(())
    }

    fn exists(&self, path: &Path) -> bool {
        self.is_file(path)
    }

    fn is_file(&self, path: &Path) -> bool {
        self.held().contains_key(path)
    }

    fn lock(&self, _target: &Path) -> Result<StorageLock, RedesError> {
        Ok(StorageLock {
            _held: Held::Nothing,
        })
    }

    /// Nothing else runs on memory to wait for: a second hold of a held project fails at once.
    fn lock_project(&self, project: &Path) -> Result<StorageLock, RedesError> {
        let mut held = self
            .held_projects
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        if !held.insert(project.to_path_buf()) {
            return Err(crate::redes_err!(
                IoLocked,
                "{} ya está retenido en este almacenamiento en memoria",
                project.display()
            ));
        }
        Ok(StorageLock {
            _held: Held::Memory {
                _hold: MemoryHold {
                    held: Arc::clone(&self.held_projects),
                    path: project.to_path_buf(),
                },
            },
        })
    }
}

/// What is kept in memory is read back as it would be from the disk: a library layer written by
/// an import and then listed, without the disk (F25-03). Memory has no links.
impl Fuentes for MemoryStorage {
    fn abrir(&self, ruta: &Path) -> Result<Box<dyn Lectura + '_>, RedesError> {
        self.open(ruta)
            .map(|file| Box::new(file) as Box<dyn Lectura>)
            .map_err(|e| RedesError::io_at(ruta, &e))
    }

    fn existe(&self, ruta: &Path) -> bool {
        self.is_file(ruta)
    }

    fn list_files(&self, folder: &Path) -> Result<Vec<ListedFile>, RedesError> {
        Ok(self
            .held()
            .iter()
            .filter(|(path, _)| path.starts_with(folder))
            .map(|(path, bytes)| ListedFile {
                path: path.clone(),
                bytes: bytes.len() as u64,
                resolved: Some(path.clone()),
            })
            .collect())
    }

    fn canonical(&self, path: &Path) -> Result<PathBuf, RedesError> {
        Ok(path.to_path_buf())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_storage_keeps_what_it_is_given_without_the_disk() {
        let storage = MemoryStorage::new().with("a/uno.redes", b"uno".to_vec());
        storage.write(Path::new("a/dos.json"), b"dos").unwrap();
        storage.write(Path::new("tres.json"), b"tres").unwrap();
        assert_eq!(storage.read(Path::new("a/dos.json")).unwrap(), b"dos");
        assert_eq!(
            storage.read_to_string(Path::new("a/uno.redes")).unwrap(),
            "uno"
        );
        assert_eq!(storage.len(Path::new("tres.json")).unwrap(), 4);
        assert!(storage.exists(Path::new("tres.json")));
        assert!(storage.is_file(Path::new("a/uno.redes")));
        let mut in_a = storage.entries(Path::new("a")).unwrap();
        in_a.sort();
        assert_eq!(
            in_a,
            vec![PathBuf::from("a/dos.json"), PathBuf::from("a/uno.redes")]
        );
        let here = vec![PathBuf::from("tres.json")];
        assert_eq!(storage.entries(Path::new("")).unwrap(), here);
        assert_eq!(storage.entries(Path::new(".")).unwrap(), here);
        storage.remove(Path::new("a/uno.redes")).unwrap();
        assert_eq!(storage.get(Path::new("a/uno.redes")), None);
        let missing = storage.read(Path::new("a/uno.redes")).unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::NotFound);
        assert!(storage.remove(Path::new("nada")).is_err());
        assert!(!storage.exists(Path::new("nada")));
        assert!(storage.lock(Path::new("a/dos.json")).is_ok());
    }

    #[test]
    fn memory_storage_lists_and_removes_folders_as_the_disk_does() {
        let storage = MemoryStorage::new()
            .with("obra/b/e/aa/x.json", b"x".to_vec())
            .with("obra/b/e/aa/m/y.glb", b"y".to_vec())
            .with("obra/b/e/bb/z.json", b"z".to_vec())
            .with("obra/b/e/suelto.txt", b"s".to_vec())
            .with("raiz/w.txt", b"w".to_vec());
        let dir = Path::new("obra/b/e");
        assert_eq!(
            storage.folders(dir).unwrap(),
            vec![dir.join("aa"), dir.join("bb")],
            "a file right in the folder is no folder"
        );
        assert_eq!(
            storage.folders(Path::new("")).unwrap(),
            vec![PathBuf::from("obra"), PathBuf::from("raiz")]
        );
        storage.remove_folder(&dir.join("aa")).unwrap();
        assert_eq!(
            storage.paths(),
            vec![
                PathBuf::from("obra/b/e/bb/z.json"),
                PathBuf::from("obra/b/e/suelto.txt"),
                PathBuf::from("raiz/w.txt"),
            ]
        );
        let missing = storage.remove_folder(&dir.join("aa")).unwrap_err();
        assert_eq!(missing.kind(), ErrorKind::NotFound);
    }

    #[test]
    fn the_disk_lists_and_removes_folders() {
        let root = crate::scratch::scratch_dir("storage-folders");
        let dir = root.join("e");
        std::fs::create_dir_all(dir.join("aa").join("m")).unwrap();
        std::fs::write(dir.join("aa").join("m").join("y.glb"), b"y").unwrap();
        std::fs::write(dir.join("suelto.txt"), b"s").unwrap();
        assert_eq!(DiskStorage.folders(&dir).unwrap(), vec![dir.join("aa")]);
        DiskStorage.remove_folder(&dir.join("aa")).unwrap();
        assert!(DiskStorage.folders(&dir).unwrap().is_empty());
        assert!(dir.join("suelto.txt").is_file());
        let _ = std::fs::remove_dir_all(&root);
    }

    #[test]
    fn a_failed_write_leaves_the_old_content() {
        let storage = MemoryStorage::new().with("x.json", b"viejo".to_vec());
        let failed = storage.write_with(Path::new("x.json"), &mut |w: &mut dyn Write| {
            w.write_all(b"nuevo a medias")?;
            Err(io::Error::other("corte"))
        });
        assert!(failed.is_err());
        assert_eq!(storage.get(Path::new("x.json")).unwrap(), b"viejo");
        assert_eq!(storage.paths(), vec![PathBuf::from("x.json")]);
    }

    #[test]
    fn an_invalid_utf8_file_is_invalid_data() {
        let storage = MemoryStorage::new().with("x.txt", vec![0xff, 0xfe]);
        let err = storage.read_to_string(Path::new("x.txt")).unwrap_err();
        assert_eq!(err.kind(), ErrorKind::InvalidData);
    }
}
