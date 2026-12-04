//! Files that are never seen half-written, and a lock for the read–merge–write of a file that
//! several processes update (the shared library manifest, F20-13).
//!
//! A write goes to a temporary file in the same folder and is renamed over the old one, so a
//! reader finds the old file or the new one, never a truncated one. The lock is a file created
//! with `create_new`: whoever creates it holds it, the others wait and retry.

use crate::error::RedesError;
use crate::redes_err;
use std::fs::{self, File, OpenOptions};
use std::io::{BufWriter, ErrorKind, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

/// Writes `bytes` to `path` through a temporary file in the same folder and a rename.
pub fn write_atomic(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    write_atomic_streamed(path, |w| w.write_all(bytes))
}

/// Like [`write_atomic`], for content written piece by piece: a terrain of millions of points
/// never has to sit in memory as one buffer (F21-06).
pub fn write_atomic_streamed(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
        fs::create_dir_all(dir)?;
    }
    let staged = staged_path(path);
    let written = write_synced(&staged, write).and_then(|()| fs::rename(&staged, path));
    if written.is_err() {
        let _ = fs::remove_file(&staged);
    }
    written
}

fn write_synced(
    path: &Path,
    write: impl FnOnce(&mut BufWriter<File>) -> std::io::Result<()>,
) -> std::io::Result<()> {
    let mut out = BufWriter::with_capacity(1 << 20, File::create(path)?);
    write(&mut out)?;
    out.into_inner().map_err(|e| e.into_error())?.sync_all()
}

/// A name no other writer uses at the same time: process id and a counter for its threads.
fn staged_path(path: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let name = path
        .file_name()
        .map_or_else(|| "archivo".into(), |n| n.to_string_lossy().into_owned());
    path.with_file_name(format!("{name}.{}.{n}.tmp", std::process::id()))
}

/// How long [`FileLock::acquire`] waits for another holder before giving up.
pub const LOCK_TIMEOUT: Duration = Duration::from_secs(10);
const RETRY_EVERY: Duration = Duration::from_millis(20);

/// Exclusive hold on `<file>.lock` next to a file; released when dropped.
#[derive(Debug)]
pub struct FileLock {
    path: PathBuf,
}

impl FileLock {
    /// The lock file of `target`.
    pub fn path_for(target: &Path) -> PathBuf {
        let mut name = target.as_os_str().to_owned();
        name.push(".lock");
        PathBuf::from(name)
    }

    /// Takes the lock of `target`, waiting up to `timeout` for whoever holds it.
    ///
    /// A lock left behind by a process that died is not taken over: two processes could both
    /// judge it stale and both write. The error names the file so the user removes it.
    pub fn acquire(target: &Path, timeout: Duration) -> Result<FileLock, RedesError> {
        let path = Self::path_for(target);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| RedesError::io(&e))?;
        }
        let start = Instant::now();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let _ = write!(file, "{}", std::process::id());
                    return Ok(FileLock { path });
                }
                // Windows answers «access denied» while the previous holder's file is being deleted.
                Err(e) if is_held(&e) && start.elapsed() < timeout => {
                    std::thread::sleep(RETRY_EVERY);
                }
                Err(e) if is_held(&e) => {
                    return Err(redes_err!(
                        IoLocked,
                        "{} sigue bloqueado tras {} s; si ningún otro `redes` está \
                         horneando, borre ese archivo",
                        path.display(),
                        timeout.as_secs()
                    ));
                }
                Err(e) => return Err(RedesError::io_at(&path, &e)),
            }
        }
    }
}

fn is_held(e: &std::io::Error) -> bool {
    matches!(
        e.kind(),
        ErrorKind::AlreadyExists | ErrorKind::PermissionDenied
    )
}

impl Drop for FileLock {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tempdir(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("redes-atomic-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn an_atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let dir = tempdir("escritura");
        let file = dir.join("biblioteca.json");
        fs::write(&file, "viejo").unwrap();
        write_atomic(&file, b"nuevo").unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "nuevo");
        let names: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![std::ffi::OsString::from("biblioteca.json")]);
    }

    /// A reader that takes no lock (another project opening the shared library) finds a whole
    /// file every time, however often it is rewritten.
    #[test]
    fn a_reader_never_sees_half_a_file() {
        let dir = tempdir("lector");
        let file = dir.join("biblioteca.json");
        let versions = [vec![b'a'; 300_000], vec![b'b'; 200_000]];
        write_atomic(&file, &versions[0]).unwrap();
        let done = std::sync::atomic::AtomicBool::new(false);
        std::thread::scope(|s| {
            s.spawn(|| {
                for i in 0..60 {
                    write_atomic(&file, &versions[i % 2]).unwrap();
                }
                done.store(true, Ordering::SeqCst);
            });
            let mut reads = 0;
            while !done.load(Ordering::SeqCst) || reads == 0 {
                if let Ok(bytes) = fs::read(&file) {
                    assert!(versions.contains(&bytes), "read {} bytes", bytes.len());
                    reads += 1;
                }
            }
        });
    }

    #[test]
    fn a_held_lock_makes_the_next_one_wait_and_is_released_on_drop() {
        let dir = tempdir("cerrojo");
        let file = dir.join("biblioteca.json");
        let held = FileLock::acquire(&file, LOCK_TIMEOUT).unwrap();
        assert!(FileLock::path_for(&file).is_file());
        let err = FileLock::acquire(&file, Duration::from_millis(60)).unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::IoLocked, "{err}");
        assert!(
            err.to_string().contains("biblioteca.json.lock"),
            "names the file: {err}"
        );
        drop(held);
        assert!(!FileLock::path_for(&file).exists());
        FileLock::acquire(&file, Duration::from_millis(60)).unwrap();
    }
}
