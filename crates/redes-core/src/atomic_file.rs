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
    /// count again; an unreadable one (being deleted) changes nothing, and neither does a token
    /// that stays missing, so a holder that never wrote one still times out.
    fn same_since(&mut self, lock: &Path) -> Duration {
        match fs::read_to_string(lock) {
            Ok(token) if self.seen.as_ref() != Some(&token) => self.restart(Some(token)),
            Err(e) if e.kind() == ErrorKind::NotFound && self.seen.is_some() => self.restart(None),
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

/// Exclusive hold on a `.redes` against the other writers, by the operating system's lock on
/// `<file>.cerrojo` (D147): the system releases it when its process dies, so a dead holder never
/// blocks (unlike [`FileLock`]), and two live ones never both take it over. The locked file stays
/// empty and is never removed, since removing it would let a third process lock a new file while
/// another waits on the old one. Windows keeps a locked file from being read, so the holder's
/// token goes in `<file>.cerrojo-dueno`, written on taking and removed on release, for the
/// waiters to tell a lock that changes hands from one stuck with the same holder.
#[derive(Debug)]
pub struct ProcessLock {
    file: File,
    owner: PathBuf,
}

impl ProcessLock {
    /// The locked file of `target` and the file that names its holder; both from the path alone.
    pub fn paths_for(target: &Path) -> (PathBuf, PathBuf) {
        let with = |suffix: &str| {
            let mut name = target.as_os_str().to_owned();
            name.push(suffix);
            PathBuf::from(name)
        };
        (with(".cerrojo"), with(".cerrojo-dueno"))
    }

    /// Takes the lock of `target`, waiting while others hold it, and giving up once one same hold
    /// has kept it `timeout`.
    pub fn acquire(target: &Path, timeout: Duration) -> Result<ProcessLock, RedesError> {
        let (path, owner) = Self::paths_for(target);
        if let Some(dir) = path.parent().filter(|d| !d.as_os_str().is_empty()) {
            fs::create_dir_all(dir).map_err(|e| RedesError::io_at(dir, &e))?;
        }
        let file = OpenOptions::new()
            .read(true)
            .write(true)
            .create(true)
            .truncate(false)
            .open(&path)
            .map_err(|e| RedesError::io_at(&path, &e))?;
        let mut holder = HolderWatch::new();
        loop {
            match file.try_lock() {
                Ok(()) => {
                    let _ = fs::write(&owner, hold_token());
                    return Ok(ProcessLock { file, owner });
                }
                Err(std::fs::TryLockError::WouldBlock) if holder.same_since(&owner) < timeout => {
                    std::thread::sleep(RETRY_EVERY);
                }
                Err(std::fs::TryLockError::WouldBlock) => {
                    return Err(redes_err!(
                        IoLocked,
                        "{} lo tiene el mismo dueño desde hace {} s: otra orden de `redes` o la \
                         app al guardar trabaja con {}; espere a que termine y vuelva a correr la \
                         orden",
                        path.display(),
                        timeout.as_secs(),
                        target.display()
                    ));
                }
                Err(std::fs::TryLockError::Error(e)) => return Err(RedesError::io_at(&path, &e)),
            }
        }
    }
}

impl Drop for ProcessLock {
    /// The token goes first: once unlocked, the next holder writes its own and must keep it.
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.owner);
        let _ = self.file.unlock();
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

    /// What a child process does with the project lock in the tests below: this same test binary
    /// run again with only this test and `REDES_CERROJO_HIJO` naming the target. Without it, the
    /// test does nothing.
    #[test]
    fn process_lock_child() {
        let Ok(target) = std::env::var("REDES_CERROJO_HIJO") else {
            return;
        };
        let target = PathBuf::from(target);
        if std::env::var("REDES_CERROJO_MODO").as_deref() == Ok("competir") {
            let inside = target.with_extension("dentro");
            for _ in 0..40 {
                let _held = ProcessLock::acquire(&target, LOCK_TIMEOUT).unwrap();
                if OpenOptions::new()
                    .write(true)
                    .create_new(true)
                    .open(&inside)
                    .is_err()
                {
                    std::process::exit(3);
                }
                std::thread::sleep(Duration::from_millis(2));
                fs::remove_file(&inside).unwrap();
            }
            return;
        }
        let _held = ProcessLock::acquire(&target, LOCK_TIMEOUT).unwrap();
        println!("tomado");
        std::io::stdout().flush().unwrap();
        std::thread::sleep(Duration::from_secs(60));
    }

    fn child(target: &Path, mode: &str) -> std::process::Child {
        std::process::Command::new(std::env::current_exe().unwrap())
            .args([
                "atomic_file::tests::process_lock_child",
                "--exact",
                "--nocapture",
                "--test-threads=1",
            ])
            .env("REDES_CERROJO_HIJO", target)
            .env("REDES_CERROJO_MODO", mode)
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Waits until the child says it holds the lock.
    fn wait_until_held(child: &mut std::process::Child) {
        use std::io::BufRead;
        let out = child.stdout.take().unwrap();
        for line in std::io::BufReader::new(out).lines() {
            if line.unwrap().ends_with("tomado") {
                return;
            }
        }
        panic!("the child ended without taking the lock");
    }

    /// The premise of D147 (abuse test): the operating system releases the lock of a process
    /// that dies holding it, so the next one takes it at once; while it lives, it holds.
    #[test]
    fn a_process_that_dies_holding_the_project_lock_does_not_block() {
        let dir = scratch_dir("cerrojo-muerto");
        let target = dir.join("red.redes");
        let mut holder = child(&target, "retener");
        wait_until_held(&mut holder);
        let err = ProcessLock::acquire(&target, Duration::from_millis(150)).unwrap_err();
        assert_eq!(err.code(), crate::error::ErrorCode::IoLocked, "{err}");
        assert!(err.to_string().contains("red.redes.cerrojo"), "{err}");
        holder.kill().unwrap();
        holder.wait().unwrap();
        let start = Instant::now();
        let taken = ProcessLock::acquire(&target, Duration::from_millis(150));
        assert!(taken.is_ok(), "{taken:?}");
        assert!(start.elapsed() < Duration::from_secs(1));
    }

    /// Two processes that take the lock in turns never hold it at once.
    #[test]
    fn two_processes_never_hold_the_project_lock_together() {
        let dir = scratch_dir("cerrojo-dos");
        let target = dir.join("red.redes");
        let mut a = child(&target, "competir");
        let mut b = child(&target, "competir");
        assert!(a.wait().unwrap().success(), "both inside at once");
        assert!(b.wait().unwrap().success(), "both inside at once");
    }

    /// Eight short holds in a row are waited on past the timeout: the lock keeps changing hands.
    #[test]
    fn a_chain_of_short_project_holds_does_not_time_out() {
        let dir = scratch_dir("cerrojo-cadena");
        let target = dir.join("red.redes");
        let timeout = Duration::from_millis(250);
        std::thread::scope(|s| {
            let first = ProcessLock::acquire(&target, timeout).unwrap();
            let waiters: Vec<_> = (0..8)
                .map(|_| {
                    s.spawn(|| {
                        let held = ProcessLock::acquire(&target, timeout)?;
                        std::thread::sleep(Duration::from_millis(80));
                        drop(held);
                        Ok::<(), RedesError>(())
                    })
                })
                .collect();
            std::thread::sleep(Duration::from_millis(80));
            drop(first);
            for w in waiters {
                let done = w.join().unwrap();
                assert!(done.is_ok(), "{done:?}");
            }
        });
    }

    /// One same holder past the timeout: `E_IO_BLOQUEADO` naming the lock file; the token file
    /// names only the process (D2) and goes on release, the empty locked file stays.
    #[test]
    fn the_same_project_holder_past_the_timeout_is_given_up_on() {
        let dir = scratch_dir("cerrojo-mismo");
        let target = dir.join("red.redes");
        let held = ProcessLock::acquire(&target, LOCK_TIMEOUT).unwrap();
        let (locked, owner) = ProcessLock::paths_for(&target);
        assert_eq!(locked, dir.join("red.redes.cerrojo"));
        let token = fs::read_to_string(&owner).unwrap();
        assert_eq!(FileLock::owner_of(&token), Some(std::process::id()));
        let start = Instant::now();
        let err = ProcessLock::acquire(&target, Duration::from_millis(200)).unwrap_err();
        assert!(start.elapsed() >= Duration::from_millis(200));
        assert_eq!(err.code(), crate::error::ErrorCode::IoLocked, "{err}");
        assert!(err.to_string().contains("red.redes.cerrojo"), "{err}");
        drop(held);
        assert!(!owner.exists());
        assert_eq!(fs::read(&locked).unwrap(), b"");
        ProcessLock::acquire(&target, Duration::from_millis(50)).unwrap();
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
