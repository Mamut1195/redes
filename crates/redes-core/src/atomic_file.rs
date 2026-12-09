//! Files that are never seen half-written, and a lock for the read–merge–write of a file that
//! several processes update (the shared library manifest, F20-13).
//!
//! A write goes to a temporary file in the same folder and is renamed over the old one, so a
//! reader finds the old file or the new one, never a truncated one. The lock is a file created
//! with `create_new`: whoever creates it holds it, the others wait and retry. Each hold writes its
//! own token in it, so a waiter tells a lock that changes hands (wait on) from one stuck with the
//! same holder (give up, F18-02d).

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

/// The process writing `name` aside, when `name` is a temporary of [`write_atomic`] for the file
/// named `target` (cleaning a shared library tells a dead writer's leftover from a live one).
pub fn staged_writer(target: &str, name: &str) -> Option<u32> {
    let rest = name
        .strip_prefix(target)?
        .strip_prefix('.')?
        .strip_suffix(".tmp")?;
    let (pid, n) = rest.split_once('.')?;
    n.parse::<u64>().ok()?;
    pid.parse().ok()
}

/// How long [`FileLock::acquire`] waits on one same holder before giving up. Waiting while the
/// lock changes hands does not count: eight publishers queued behind each other on a loaded disk
/// took longer than this in all, each holding it a fraction of a second (F18-02d).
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

    /// Takes the lock of `target`, waiting while others hold it, and giving up once one same
    /// hold has kept it `timeout`.
    ///
    /// A lock left behind by a process that died is not taken over: two processes could both
    /// judge it stale and both write. The error names the file so the user removes it.
    pub fn acquire(target: &Path, timeout: Duration) -> Result<FileLock, RedesError> {
        let path = Self::path_for(target);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| RedesError::io(&e))?;
        }
        let mut holder = HolderWatch::new();
        loop {
            match OpenOptions::new().write(true).create_new(true).open(&path) {
                Ok(mut file) => {
                    let _ = write!(file, "{}", hold_token());
                    return Ok(FileLock { path });
                }
                // Windows answers «access denied» while the previous holder's file is being deleted.
                Err(e) if is_held(&e) && holder.same_since(&path) < timeout => {
                    std::thread::sleep(RETRY_EVERY);
                }
                Err(e) if is_held(&e) => {
                    return Err(redes_err!(
                        IoLocked,
                        "{} lo tiene el mismo dueño desde hace {} s; si ningún otro `redes` \
                         está horneando, borre ese archivo",
                        path.display(),
                        timeout.as_secs()
                    ));
                }
                Err(e) => return Err(RedesError::io_at(&path, &e)),
            }
        }
    }

    /// The process a lock file's content names (see [`hold_token`]).
    pub fn owner_of(content: &str) -> Option<u32> {
        content.trim().split('.').next()?.parse().ok()
    }
}

/// What a hold writes in the lock file: its process and a number no other hold of that process
/// writes, so two holds in a row by one process are told apart.
fn hold_token() -> String {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    format!("{}.{n}", std::process::id())
}

/// How long a waiter has seen the same hold of a lock.
struct HolderWatch {
    seen: Option<String>,
    since: Instant,
}

impl HolderWatch {
    fn new() -> HolderWatch {
        HolderWatch {
            seen: None,
            since: Instant::now(),
        }
    }

    /// Reads the lock's token: another one, or none because it was just released, starts the
    /// count again; an unreadable one (being deleted) changes nothing.
    fn same_since(&mut self, lock: &Path) -> Duration {
        match fs::read_to_string(lock) {
            Ok(token) if self.seen.as_ref() != Some(&token) => self.restart(Some(token)),
            Err(e) if e.kind() == ErrorKind::NotFound => self.restart(None),
            _ => {}
        }
        self.since.elapsed()
    }

    fn restart(&mut self, token: Option<String>) {
        self.seen = token;
        self.since = Instant::now();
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
    use crate::scratch::scratch_dir;

    #[test]
    fn an_atomic_write_replaces_the_file_and_leaves_no_temporary() {
        let dir = scratch_dir("escritura");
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
        let dir = scratch_dir("lector");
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
    fn a_staged_name_tells_its_writer_and_nothing_else_does() {
        let staged = staged_path(Path::new("x/biblioteca.json"));
        let name = staged.file_name().unwrap().to_string_lossy().into_owned();
        assert_eq!(
            staged_writer("biblioteca.json", &name),
            Some(std::process::id())
        );
        for other in [
            "biblioteca.json",
            "biblioteca.json.lock",
            "biblioteca.json.12.tmp",
            "otro.json.12.3.tmp",
            "biblioteca.json.x.3.tmp",
        ] {
            assert_eq!(staged_writer("biblioteca.json", other), None, "{other}");
        }
    }

    /// F18-02d: a waiter keeps waiting while the lock changes hands, however long the queue,
    /// and takes it when the others are done.
    #[test]
    fn a_lock_that_keeps_changing_hands_is_waited_on_past_the_timeout() {
        let dir = scratch_dir("cerrojo-cola");
        let file = dir.join("biblioteca.json");
        let timeout = Duration::from_millis(300);
        let busy_for = Duration::from_millis(1_200);
        // The queue is played on the lock file itself: it never disappears while the holds follow
        // each other, so the waiter cannot slip in between two of them.
        let lock = FileLock::path_for(&file);
        fs::write(&lock, "1.0").unwrap();
        std::thread::scope(|s| {
            s.spawn(|| {
                let start = Instant::now();
                let mut hold = 0;
                while start.elapsed() < busy_for {
                    std::thread::sleep(Duration::from_millis(60));
                    hold += 1;
                    fs::write(&lock, format!("1.{hold}")).unwrap();
                }
                fs::remove_file(&lock).unwrap();
            });
            let waited = FileLock::acquire(&file, timeout);
            let taken = format!("{waited:?}");
            drop(waited);
            assert!(taken.starts_with("Ok"), "{taken}");
        });
    }

    /// Two holds in a row by one process write two tokens, both naming the process: a waiter
    /// sees the lock change hands.
    #[test]
    fn each_hold_names_its_process_with_a_token_of_its_own() {
        let dir = scratch_dir("cerrojo-dueno");
        let file = dir.join("biblioteca.json");
        let token = || {
            let _held = FileLock::acquire(&file, LOCK_TIMEOUT).unwrap();
            fs::read_to_string(FileLock::path_for(&file)).unwrap()
        };
        let (first, second) = (token(), token());
        assert_ne!(first, second);
        for t in [&first, &second] {
            assert_eq!(FileLock::owner_of(t), Some(std::process::id()), "{t}");
        }
        assert_eq!(FileLock::owner_of(""), None);
    }

    #[test]
    fn a_held_lock_makes_the_next_one_wait_and_is_released_on_drop() {
        let dir = scratch_dir("cerrojo");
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
