//! Saving off the UI thread (F15-09): pressing «Guardar» on a large project must not freeze the
//! window while its terrain and JSON are written.
//!
//! The snapshot is the project's `Arc` as it was when the user pressed the button: taking it is
//! a reference count, and an edit made meanwhile copies the project on write (`Arc::make_mut`),
//! so the worker serialises exactly what was asked for. One save runs at a time, so two writers
//! never race over the same `.redes`; asking again while one runs keeps only the newest request,
//! which starts when the running one ends. Each save carries the edit count of its snapshot: the
//! window is clean only when the saved edit is still the latest one (D44).
//!
//! The saver remembers the revision the window opened or last saved (its base) and hands it to the
//! writer when each save starts: the real writer holds the `.redes` while it writes and refuses,
//! writing nothing, if the file on disk is no longer that revision (another process saved it,
//! D147). A good save moves the base to the revision it wrote, so a save queued behind it starts
//! from there.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use redes_core::api::{Project, RedesError, Saved, UndoCopies};

/// A stand-in for the writer in tests: writes a project given the base revision.
pub(crate) type Writer = Arc<dyn Fn(&Project, &Path, u64) -> Result<(), RedesError> + Send + Sync>;

/// What writes a project given the base revision and the element copies the session's history
/// cites: the facade's save that holds the `.redes`, checks that revision on disk (atomic, refuses
/// NaN) and keeps those copies (F25-06, DAT-01). It answers what it left undone once the `.redes`
/// was written: a save all the same (B2).
pub(crate) type KeepingWriter =
    Arc<dyn Fn(&Project, &Path, u64, &UndoCopies) -> Result<Saved, RedesError> + Send + Sync>;

/// The project as it was when the user asked to save, where, which edit it carries and the
/// copies its undo and redo steps cite then.
struct Request {
    project: Arc<Project>,
    path: PathBuf,
    edit: u64,
    kept: UndoCopies,
}

struct Running {
    path: PathBuf,
    edit: u64,
    /// The revision of the snapshot: the base once it is written.
    revision: u64,
    base: u64,
    thread: JoinHandle<Result<Saved, RedesError>>,
}

/// A save that ended, well or not.
#[derive(Debug)]
pub(crate) struct Finished {
    pub path: PathBuf,
    pub edit: u64,
    /// The base revision the save started from.
    pub base: u64,
    pub result: Result<Saved, RedesError>,
}

pub(crate) struct Saver {
    writer: KeepingWriter,
    /// The revision the window opened or last saved: what the `.redes` on disk should still be.
    base: u64,
    running: Option<Running>,
    next: Option<Request>,
    wake: Option<rune::Waker>,
}

impl Saver {
    /// The saver of a window over a project opened at `revision`, with the real writer.
    pub(crate) fn opened_at(revision: u64) -> Self {
        Saver::keeping_with(Arc::new(
            |p: &Project, path: &Path, base: u64, kept: &UndoCopies| {
                redes_core::api::guardar_si_no_cambio_conservando(
                    &redes_core::api::DiskStorage,
                    p,
                    path,
                    base,
                    kept,
                )
            },
        ))
        .based_on(revision)
    }

    /// A saver over a stand-in `writer`, which is not told the copies to keep.
    pub(crate) fn with_writer(writer: Writer) -> Self {
        Saver::keeping_with(Arc::new(
            move |p: &Project, path: &Path, base: u64, _: &UndoCopies| {
                writer(p, path, base).map(|()| Saved::default())
            },
        ))
    }

    /// A saver over a stand-in writer that answers what a save left undone.
    #[cfg(test)]
    pub(crate) fn with_keeping_writer(writer: KeepingWriter) -> Self {
        Saver::keeping_with(writer)
    }

    fn keeping_with(writer: KeepingWriter) -> Self {
        Saver {
            writer,
            base: 0,
            running: None,
            next: None,
            wake: None,
        }
    }

    /// The revision the window opened at.
    pub(crate) fn based_on(mut self, revision: u64) -> Self {
        self.base = revision;
        self
    }

    /// The revision the window opened or last saved: a rescue written now starts from it (D148).
    pub(crate) fn base(&self) -> u64 {
        self.base
    }

    /// This saver, waking the window `other` wakes: a window opened again in place (Recuperar,
    /// D148) keeps its waker.
    pub(crate) fn waking_like(mut self, other: &Saver) -> Self {
        self.wake = other.wake.clone();
        self
    }

    /// An idle window draws no frames: the worker wakes it so `take_finished` runs.
    pub(crate) fn set_waker(&mut self, wake: rune::Waker) {
        self.wake = Some(wake);
    }

    /// [`Saver::request_keeping`] with no copies to keep beyond what the project cites.
    #[cfg(test)]
    pub(crate) fn request(&mut self, project: Arc<Project>, path: PathBuf, edit: u64) {
        self.request_keeping(project, path, edit, UndoCopies::default());
    }

    /// Starts saving `project` to `path`, keeping the element copies `kept` names, or, while a
    /// save runs, queues it in place of any request still waiting. Returns at once.
    pub(crate) fn request_keeping(
        &mut self,
        project: Arc<Project>,
        path: PathBuf,
        edit: u64,
        kept: UndoCopies,
    ) {
        let request = Request {
            project,
            path,
            edit,
            kept,
        };
        if self.running.is_some() {
            self.next = Some(request);
        } else {
            self.start(request);
        }
    }

    pub(crate) fn is_saving(&self) -> bool {
        self.running.is_some() || self.next.is_some()
    }

    /// The save that ended since the last call, if any; the queued request starts then.
    pub(crate) fn take_finished(&mut self) -> Option<Finished> {
        if !self.running.as_ref()?.thread.is_finished() {
            return None;
        }
        self.finish_running()
    }

    /// Waits for the running save and the queued one, so closing the window loses nothing.
    pub(crate) fn wait(&mut self) -> Vec<Finished> {
        let mut finished = Vec::new();
        while let Some(done) = self.finish_running() {
            finished.push(done);
        }
        finished
    }

    fn finish_running(&mut self) -> Option<Finished> {
        let running = self.running.take()?;
        let result = running
            .thread
            .join()
            .unwrap_or_else(|payload| Err(writer_panicked(payload.as_ref())));
        if result.is_ok() {
            self.base = running.revision;
        }
        if let Some(next) = self.next.take() {
            self.start(next);
        }
        Some(Finished {
            path: running.path,
            edit: running.edit,
            base: running.base,
            result,
        })
    }

    fn start(&mut self, request: Request) {
        let writer = Arc::clone(&self.writer);
        let wake = self.wake.clone();
        let Request {
            project,
            path,
            edit,
            kept,
        } = request;
        let target = path.clone();
        let (base, revision) = (self.base, project.revision);
        let thread = std::thread::spawn(move || {
            let result = writer(&project, &target, base, &kept);
            // The snapshot goes before the wake: the next edit finds the project unshared and
            // does not copy it.
            drop(project);
            if let Some(wake) = wake {
                wake();
            }
            result
        });
        self.running = Some(Running {
            path,
            edit,
            revision,
            base,
            thread,
        });
    }
}

/// A writer that panicked is a save that failed with `E_INTERNO` (FIA-06): the window stays up
/// with its changes, and so does closing it. The panic's text, when it has one, says where.
fn writer_panicked(payload: &(dyn std::any::Any + Send)) -> RedesError {
    let said = payload
        .downcast_ref::<&str>()
        .map(|s| (*s).to_string())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "sin mensaje".to_string());
    redes_core::api::redes_err!(Internal, "el guardado se interrumpió ({said})")
}

impl Drop for Saver {
    /// A state dropped with a save in flight (the app ending) still finishes the file.
    fn drop(&mut self) {
        if !std::thread::panicking() {
            self.wait();
        }
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::Mutex;
    use std::sync::mpsc::{Receiver, Sender, channel};
    use std::time::{Duration, Instant};

    /// A writer that records each save and holds it until the test lets it go.
    pub(crate) struct Gate {
        pub started: Receiver<u64>,
        pub release: Sender<()>,
    }

    pub(crate) fn gated_writer() -> (Writer, Gate) {
        let (started_tx, started) = channel();
        let (release, release_rx) = channel::<()>();
        let started_tx = Mutex::new(started_tx);
        let release_rx = Mutex::new(release_rx);
        let writer: Writer = Arc::new(move |p: &Project, _: &Path, _: u64| {
            let _ = started_tx
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .send(p.revision);
            let _ = release_rx
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .recv_timeout(Duration::from_secs(10));
            Ok(())
        });
        (writer, Gate { started, release })
    }

    /// The (revision, base) of each save a [`recording_writer`] saw.
    type Seen = Arc<Mutex<Vec<(u64, u64)>>>;

    /// A writer that takes a moment, records the (revision, base) of each save and refuses the
    /// revision `refused`.
    fn recording_writer(refused: u64) -> (Writer, Seen) {
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = Arc::clone(&seen);
        let writer: Writer = Arc::new(move |p: &Project, _: &Path, base: u64| {
            std::thread::sleep(Duration::from_millis(40));
            log.lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .push((p.revision, base));
            if p.revision == refused {
                return Err(redes_core::api::redes_err!(
                    ProjectChangedOnDisk,
                    "otro proceso lo guardó"
                ));
            }
            Ok(())
        });
        (writer, seen)
    }

    /// CA-05 (D147): each save starts from the revision the window opened or last saved; a good
    /// save moves the base to the revision it wrote, a save queued behind it starts from there,
    /// and a refused one leaves the base where it was.
    #[test]
    fn ca05_a_good_save_moves_the_base_and_a_refused_one_does_not() {
        let (writer, seen) = recording_writer(6);
        let mut s = Saver::with_writer(writer).based_on(3);
        s.request(project(4), PathBuf::from("a.redes"), 1);
        s.request(project(5), PathBuf::from("a.redes"), 2);
        assert!(s.wait().iter().all(|f| f.result.is_ok()));
        s.request(project(6), PathBuf::from("a.redes"), 3);
        let refused = s.wait().remove(0);
        assert_eq!(
            refused.result.unwrap_err().code(),
            redes_core::api::ErrorCode::ProjectChangedOnDisk
        );
        assert_eq!(refused.base, 5);
        s.request(project(7), PathBuf::from("a.redes"), 4);
        s.wait();
        let seen = seen
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .clone();
        assert_eq!(seen, vec![(4, 3), (5, 4), (6, 5), (7, 5)]);
    }

    /// A writer that saves and leaves the copy `biblioteca/elementos/5fc0885ea6e517da` in place.
    pub(crate) fn writer_leaving_a_copy() -> KeepingWriter {
        Arc::new(|_: &Project, _: &Path, _: u64, _: &UndoCopies| {
            Ok(Saved {
                copies_not_removed: vec![redes_core::api::CopyNotRemoved {
                    copy: "biblioteca/elementos/5fc0885ea6e517da".into(),
                    why: "en uso".into(),
                }],
            })
        })
    }

    /// B2 (r1-adv-4): a save whose `.redes` was written moves the base even when a copy it meant
    /// to take out stayed, so the next save does not run into `E_PROJ_CAMBIO_EN_DISCO`.
    #[test]
    fn b2_a_save_that_left_a_copy_moves_the_base_and_says_which() {
        let mut s = Saver::with_keeping_writer(writer_leaving_a_copy()).based_on(3);
        s.request(project(4), PathBuf::from("a.redes"), 1);
        let done = s.wait().remove(0);
        assert_eq!(s.base, 4, "the .redes is at 4 now");
        let notice = done.result.unwrap().notice().unwrap();
        assert!(
            notice.contains("biblioteca/elementos/5fc0885ea6e517da"),
            "{notice}"
        );
    }

    /// A writer that panics on its first save and writes nothing, well, after.
    pub(crate) fn panicking_writer() -> Writer {
        let first = std::sync::atomic::AtomicBool::new(true);
        Arc::new(move |_: &Project, _: &Path, _: u64| {
            if first.swap(false, std::sync::atomic::Ordering::SeqCst) {
                panic!("escritor de prueba roto");
            }
            Ok(())
        })
    }

    /// CA-13 (FIA-06): a writer that panics ends the save with `E_INTERNO` and its text, the base
    /// stays, and the next save goes in and moves it.
    #[test]
    fn ca13_a_panicking_writer_ends_the_save_with_e_interno() {
        let mut s = Saver::with_writer(panicking_writer()).based_on(3);
        s.request(project(4), PathBuf::from("a.redes"), 1);
        let failed = s.wait().remove(0);
        let e = failed.result.unwrap_err();
        assert_eq!(e.code(), redes_core::api::ErrorCode::Internal);
        assert!(e.to_string().contains("escritor de prueba roto"), "{e}");
        assert_eq!(s.base, 3, "a panicked save moves no base");
        s.request(project(5), PathBuf::from("a.redes"), 2);
        assert!(s.wait().remove(0).result.is_ok());
        assert_eq!(s.base, 5);
    }

    /// CA-13 (FIA-06): a saver dropped with a panicking save in flight does not panic.
    #[test]
    fn ca13_dropping_the_saver_over_a_panicking_save_does_not_panic() {
        let mut s = Saver::with_writer(panicking_writer());
        s.request(project(1), PathBuf::from("a.redes"), 1);
        drop(s);
    }

    fn project(revision: u64) -> Arc<Project> {
        let mut p = Project::new("prueba", "EPSG:32717");
        p.revision = revision;
        Arc::new(p)
    }

    fn wait_finished(s: &mut Saver) -> Finished {
        let start = Instant::now();
        loop {
            if let Some(done) = s.take_finished() {
                return done;
            }
            assert!(
                start.elapsed() < Duration::from_secs(10),
                "the save never ended"
            );
            std::thread::sleep(Duration::from_millis(2));
        }
    }

    #[test]
    fn a_request_returns_while_the_writer_is_still_writing() {
        let (writer, gate) = gated_writer();
        let mut s = Saver::with_writer(writer);
        s.request(project(1), PathBuf::from("a.redes"), 1);
        assert_eq!(gate.started.recv_timeout(Duration::from_secs(10)), Ok(1));
        assert!(s.is_saving());
        assert!(s.take_finished().is_none(), "still writing");
        gate.release.send(()).unwrap();
        let done = wait_finished(&mut s);
        assert_eq!((done.edit, done.path), (1, PathBuf::from("a.redes")));
        assert!(done.result.is_ok());
        assert!(!s.is_saving());
    }

    /// Three presses during one save write twice: the running one and the newest.
    #[test]
    fn requests_during_a_save_coalesce_into_the_newest() {
        let (writer, gate) = gated_writer();
        let mut s = Saver::with_writer(writer);
        s.request(project(1), PathBuf::from("a.redes"), 1);
        assert_eq!(gate.started.recv_timeout(Duration::from_secs(10)), Ok(1));
        s.request(project(2), PathBuf::from("a.redes"), 2);
        s.request(project(3), PathBuf::from("a.redes"), 3);
        gate.release.send(()).unwrap();
        assert_eq!(wait_finished(&mut s).edit, 1);
        assert_eq!(gate.started.recv_timeout(Duration::from_secs(10)), Ok(3));
        gate.release.send(()).unwrap();
        assert_eq!(wait_finished(&mut s).edit, 3);
        assert!(!s.is_saving());
        assert!(
            gate.started.try_recv().is_err(),
            "the second request never ran"
        );
    }

    #[test]
    fn waiting_finishes_the_running_save_and_the_queued_one() {
        let (writer, gate) = gated_writer();
        let mut s = Saver::with_writer(writer);
        s.request(project(1), PathBuf::from("a.redes"), 1);
        s.request(project(2), PathBuf::from("a.redes"), 2);
        gate.release.send(()).unwrap();
        gate.release.send(()).unwrap();
        let edits: Vec<u64> = s.wait().iter().map(|f| f.edit).collect();
        assert_eq!(edits, vec![1, 2]);
        assert!(!s.is_saving());
    }

    #[test]
    fn the_worker_wakes_the_window_when_it_ends() {
        let (writer, gate) = gated_writer();
        let (woke_tx, woke) = channel();
        let woke_tx = Mutex::new(woke_tx);
        let mut s = Saver::with_writer(writer);
        s.set_waker(Arc::new(move || {
            let _ = woke_tx
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner)
                .send(());
        }));
        s.request(project(1), PathBuf::from("a.redes"), 1);
        assert!(woke.try_recv().is_err());
        gate.release.send(()).unwrap();
        assert_eq!(woke.recv_timeout(Duration::from_secs(10)), Ok(()));
    }

    /// A state dropped while its save runs (the app ending) still leaves the whole file.
    #[test]
    fn dropping_the_saver_finishes_the_save() {
        let dir = crate::scratch::scratch_dir("app_saver_drop");
        let path = dir.join("p.redes");
        let slow: Writer = Arc::new(|p: &Project, path: &Path, _: u64| {
            std::thread::sleep(Duration::from_millis(150));
            redes_core::api::guardar(p, path)
        });
        let mut s = Saver::with_writer(slow);
        s.request(project(5), path.clone(), 1);
        drop(s);
        assert_eq!(redes_core::api::abrir(&path).unwrap().revision, 5);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The figures of docs/21 §4.29: how long Guardar holds the UI thread on a large project,
    /// before (the whole save) and after (taking the snapshot and starting the worker), and what
    /// an edit during the save costs (the copy on write). `REDES_MEDIR_GUARDADO=<.redes>`.
    #[test]
    #[ignore = "measurement: needs REDES_MEDIR_GUARDADO"]
    fn measure_the_ui_time_of_a_save() {
        let Ok(source) = std::env::var("REDES_MEDIR_GUARDADO") else {
            return;
        };
        let project = Arc::new(redes_core::api::abrir(Path::new(&source)).unwrap());
        let dir = crate::scratch::scratch_dir("app_medir");
        let path = dir.join("medido.redes");
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut s = Saver::opened_at(project.revision);
        for round in 0..3 {
            let t = Instant::now();
            redes_core::api::guardar(&project, &path).unwrap();
            let blocking = ms(t);
            let t = Instant::now();
            s.request(Arc::clone(&project), path.clone(), round);
            let returned = ms(t);
            let t = Instant::now();
            let copy = (*project).clone();
            let copy_on_write = ms(t);
            drop(copy);
            let t = Instant::now();
            assert!(s.wait()[0].result.is_ok());
            let worker = ms(t) + returned;
            println!(
                "ronda {round}: en el hilo {blocking:.1} ms; con F15-09, UI {returned:.3} ms, \
                 trabajador {worker:.1} ms, copia al editar {copy_on_write:.1} ms; {} bytes",
                std::fs::metadata(&path).map_or(0, |m| m.len())
            );
        }
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// The real writer still refuses a NaN (the file would no longer open) and writes atomically.
    #[test]
    fn the_default_writer_is_the_atomic_project_save() {
        let dir = crate::scratch::scratch_dir("app_saver");
        let path = dir.join("p.redes");
        let mut s = Saver::opened_at(7);
        s.request(project(7), path.clone(), 1);
        let done = s.wait();
        assert!(done[0].result.is_ok(), "{:?}", done[0].result);
        assert_eq!(redes_core::api::abrir(&path).unwrap().revision, 7);

        let mut broken = redes_core::api::demos::project().unwrap();
        broken.nodes[0].z_rim = f64::NAN;
        s.request(Arc::new(broken), path.clone(), 2);
        let refused = s.wait().remove(0).result.unwrap_err();
        assert_eq!(
            refused.code(),
            redes_core::api::ErrorCode::NonFiniteValue,
            "{refused}"
        );
        assert_eq!(redes_core::api::abrir(&path).unwrap().revision, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
