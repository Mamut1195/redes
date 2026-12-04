//! Saving off the UI thread (F15-09): pressing «Guardar» on a large project must not freeze the
//! window while its terrain and JSON are written.
//!
//! The snapshot is the project's `Arc` as it was when the user pressed the button: taking it is
//! a reference count, and an edit made meanwhile copies the project on write (`Arc::make_mut`),
//! so the worker serialises exactly what was asked for. One save runs at a time, so two writers
//! never race over the same `.redes`; asking again while one runs keeps only the newest request,
//! which starts when the running one ends. Each save carries the edit count of its snapshot: the
//! window is clean only when the saved edit is still the latest one (D44).

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;

use redes_core::error::RedesError;
use redes_core::model::Project;

/// What writes a project: `project_io::save` (atomic, refuses NaN), or a slow stand-in in tests.
pub(crate) type Writer = Arc<dyn Fn(&Project, &Path) -> Result<(), RedesError> + Send + Sync>;

/// The project as it was when the user asked to save, where, and which edit it carries.
struct Request {
    project: Arc<Project>,
    path: PathBuf,
    edit: u64,
}

struct Running {
    path: PathBuf,
    edit: u64,
    thread: JoinHandle<Result<(), RedesError>>,
}

/// A save that ended, well or not.
#[derive(Debug)]
pub(crate) struct Finished {
    pub path: PathBuf,
    pub edit: u64,
    pub result: Result<(), RedesError>,
}

pub(crate) struct Saver {
    writer: Writer,
    running: Option<Running>,
    next: Option<Request>,
    wake: Option<rune::Waker>,
}

impl Default for Saver {
    fn default() -> Self {
        Saver::with_writer(Arc::new(redes_core::project_io::save))
    }
}

impl Saver {
    pub(crate) fn with_writer(writer: Writer) -> Self {
        Saver {
            writer,
            running: None,
            next: None,
            wake: None,
        }
    }

    /// An idle window draws no frames: the worker wakes it so `take_finished` runs.
    pub(crate) fn set_waker(&mut self, wake: rune::Waker) {
        self.wake = Some(wake);
    }

    /// Starts saving `project` to `path`, or, while a save runs, queues it in place of any
    /// request still waiting. Returns at once.
    pub(crate) fn request(&mut self, project: Arc<Project>, path: PathBuf, edit: u64) {
        let request = Request {
            project,
            path,
            edit,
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
        let result = match running.thread.join() {
            Ok(result) => result,
            Err(payload) => std::panic::resume_unwind(payload),
        };
        if let Some(next) = self.next.take() {
            self.start(next);
        }
        Some(Finished {
            path: running.path,
            edit: running.edit,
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
        } = request;
        let target = path.clone();
        let thread = std::thread::spawn(move || {
            let result = writer(&project, &target);
            // The snapshot goes before the wake: the next edit finds the project unshared and
            // does not copy it.
            drop(project);
            if let Some(wake) = wake {
                wake();
            }
            result
        });
        self.running = Some(Running { path, edit, thread });
    }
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
        let writer: Writer = Arc::new(move |p: &Project, _: &Path| {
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
        let dir = std::env::temp_dir().join(format!("redes_app_saver_drop_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.redes");
        let slow: Writer = Arc::new(|p: &Project, path: &Path| {
            std::thread::sleep(Duration::from_millis(150));
            redes_core::project_io::save(p, path)
        });
        let mut s = Saver::with_writer(slow);
        s.request(project(5), path.clone(), 1);
        drop(s);
        assert_eq!(redes_core::project_io::load(&path).unwrap().revision, 5);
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
        let project = Arc::new(redes_core::project_io::load(Path::new(&source)).unwrap());
        let dir = std::env::temp_dir().join(format!("redes_app_medir_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("medido.redes");
        let ms = |t: Instant| t.elapsed().as_secs_f64() * 1000.0;
        let mut s = Saver::default();
        for round in 0..3 {
            let t = Instant::now();
            redes_core::project_io::save(&project, &path).unwrap();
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
        let dir = std::env::temp_dir().join(format!("redes_app_saver_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("p.redes");
        let mut s = Saver::default();
        s.request(project(7), path.clone(), 1);
        let done = s.wait();
        assert!(done[0].result.is_ok(), "{:?}", done[0].result);
        assert_eq!(redes_core::project_io::load(&path).unwrap().revision, 7);

        let mut broken = redes_core::demo::project().unwrap();
        broken.nodes[0].z_rim = f64::NAN;
        s.request(Arc::new(broken), path.clone(), 2);
        let refused = s.wait().remove(0).result.unwrap_err();
        assert_eq!(
            refused.code(),
            redes_core::error::ErrorCode::NonFiniteValue,
            "{refused}"
        );
        assert_eq!(redes_core::project_io::load(&path).unwrap().revision, 7);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
