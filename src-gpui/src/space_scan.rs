//! A typed, transient job. Index and path replies never enter the snapshot,
//! action recorder, preferences, diagnostics or the automation bridge.
use argus_core::space::{self, Drive, Index, Result};
use argus_service::space::{self as broker, Cancel, Grant, Mode};
use std::{
    sync::{
        Arc, Condvar, Mutex,
        atomic::{AtomicU64, Ordering},
        mpsc::{self, Receiver},
    },
    time::{Duration, Instant},
};
pub enum Request {
    Inspect(Vec<char>),
    Permissions,
    Pick,
    Ordinary(String),
    Fast(Grant, Mode),
    Revoke(Grant),
}
pub enum Reply {
    Ready(Vec<Drive>, Result<Vec<Grant>>, bool),
    Folder(Option<String>),
    Report(Box<Index>, Option<Drive>),
    Permissions(Vec<Grant>, bool),
}
fn waiting_for_folder(req: &Request) -> bool {
    matches!(req, Request::Pick)
}
fn permissions() -> Result<Vec<Grant>> {
    match broker::grants() {
        Err(2 | 3) => Ok(vec![]),
        result => result,
    }
}
#[derive(Default)]
struct Switch {
    paused: Option<Instant>,
    inactive: Duration,
    cancelled: bool,
}
struct Gate {
    state: Mutex<Switch>,
    wake: Condvar,
    count: AtomicU64,
    abort: Cancel,
    preview: Mutex<Option<Box<Index>>>,
}
impl Gate {
    fn check(&self, n: u64) -> Result<()> {
        self.count.store(n, Ordering::Relaxed);
        let guard = self.state.lock().unwrap();
        let s = self
            .wake
            .wait_while(guard, |s| s.paused.is_some() && !s.cancelled)
            .unwrap();
        if s.cancelled { Err(995) } else { Ok(()) }
    }
    fn run(&self, req: Request) -> Result<Reply> {
        self.check(0)?;
        let mut next_preview = Instant::now();
        let mut publish = |b: &space::Builder| {
            if b.files() > 0 && Instant::now() >= next_preview {
                if let Some(preview) = b.preview() {
                    *self.preview.lock().unwrap() = Some(Box::new(preview));
                }
                next_preview = Instant::now() + Duration::from_millis(500);
            }
        };
        let result = match req {
            Request::Inspect(letters) => {
                return Ok(Reply::Ready(
                    letters
                        .into_iter()
                        .filter_map(|l| Drive::read(l).ok())
                        .collect(),
                    permissions(),
                    broker::available(),
                ));
            }
            Request::Permissions => {
                return Ok(Reply::Permissions(permissions()?, broker::available()));
            }
            Request::Pick => {
                return Ok(Reply::Folder(
                    rfd::FileDialog::new()
                        .set_title(argus_core::tr!("host.pickFolder"))
                        .pick_folder()
                        .and_then(|p| p.into_os_string().into_string().ok()),
                ));
            }
            Request::Revoke(g) => {
                broker::run(g, Mode::Revoke, 0, &self.abort, |n| self.check(n))?;
                return Ok(Reply::Permissions(permissions()?, broker::available()));
            }
            Request::Ordinary(path) => {
                space::background();
                argus_app::tasks::with_standard_access(|| {
                    space::ordinary_observed(
                        path,
                        space::memory_budget(),
                        |n| self.check(n),
                        &mut publish,
                    )
                })?
            }
            Request::Fast(g, mode) => {
                space::background();
                broker::run_observed(
                    g,
                    mode,
                    space::memory_budget(),
                    &self.abort,
                    |n| self.check(n),
                    Some(&mut publish),
                )?
                .ok_or(13u32)?
            }
        };
        self.check(result.file_count)?;
        let drive = if result.root.len() == 3 {
            Some(Drive::read(
                result
                    .root
                    .chars()
                    .next()
                    .ok_or(87u32)?
                    .to_ascii_uppercase(),
            )?)
        } else {
            None
        };
        Ok(Reply::Report(Box::new(result), drive))
    }
}
pub struct Job {
    gate: Arc<Gate>,
    pub receiver: Receiver<Result<Reply>>,
    pub scanning: bool,
    folder_picker: bool,
    start: Instant,
    thread: Option<std::thread::JoinHandle<()>>,
}
impl Job {
    pub fn start(req: Request) -> Result<Self> {
        let scanning = matches!(req, Request::Ordinary(_) | Request::Fast(..));
        let folder_picker = waiting_for_folder(&req);
        let gate = Arc::new(Gate {
            state: Mutex::default(),
            wake: Condvar::new(),
            count: AtomicU64::new(0),
            abort: Cancel::new()?,
            preview: Mutex::default(),
        });
        let (tx, receiver) = mpsc::sync_channel(1);
        let worker = gate.clone();
        let thread = std::thread::Builder::new()
            .name("space-analysis".into())
            .spawn(move || {
                let _ = tx.send(worker.run(req));
            })
            .map_err(|_| 8u32)?;
        Ok(Self {
            gate,
            receiver,
            scanning,
            folder_picker,
            thread: Some(thread),
            start: Instant::now(),
        })
    }
    pub fn waiting_for_folder(&self) -> bool {
        self.folder_picker
    }
    pub fn pause(&self, on: bool) {
        let mut s = self.gate.state.lock().unwrap();
        if on {
            s.paused.get_or_insert_with(Instant::now);
        } else if let Some(start) = s.paused.take() {
            s.inactive += start.elapsed();
            self.gate.wake.notify_all();
        }
    }
    pub fn elapsed(&self) -> u64 {
        let s = self.gate.state.lock().unwrap();
        s.paused
            .unwrap_or_else(Instant::now)
            .duration_since(self.start)
            .saturating_sub(s.inactive)
            .as_secs()
    }
    pub fn paused(&self) -> bool {
        self.gate.state.lock().unwrap().paused.is_some()
    }
    pub fn count(&self) -> u64 {
        self.gate.count.load(Ordering::Relaxed)
    }
    /// Latest-only delivery prevents a hidden or busy UI from queuing indexes.
    pub fn take_preview(&self) -> Option<Box<Index>> {
        self.gate.preview.lock().unwrap().take()
    }
}
impl Drop for Job {
    fn drop(&mut self) {
        let mut s = self.gate.state.lock().unwrap();
        s.cancelled = true;
        self.gate.abort.stop();
        self.gate.wake.notify_all();
        drop(s);
        if self.scanning
            && let Some(worker) = self.thread.take()
        {
            use std::os::windows::io::AsRawHandle;
            use windows::Win32::{Foundation::HANDLE, System::IO::CancelSynchronousIo};
            let _ = unsafe { CancelSynchronousIo(HANDLE(worker.as_raw_handle())) };
            let _ = worker.join();
        }
    }
}
#[cfg(test)]
mod tests {
    use super::{Arc, AtomicU64, Cancel, Condvar, Gate, Instant, Job, Mutex, Ordering, mpsc};
    #[test]
    fn only_the_native_folder_picker_keeps_space_state_while_hidden() {
        use super::{Request, waiting_for_folder};

        assert!(waiting_for_folder(&Request::Pick));
        assert!(!waiting_for_folder(&Request::Permissions));
        assert!(!waiting_for_folder(&Request::Ordinary(String::new())));
    }
    #[test]
    fn standard_folder_worker_releases_results_on_success_and_restart() {
        use super::{Duration, Reply, Request};
        let dir = std::env::temp_dir().join(format!("agn-space-worker-{}", std::process::id()));
        std::fs::create_dir(&dir).unwrap();
        let file = dir.join("demo.bin");
        std::fs::write(&file, [0; 1234]).unwrap();
        for _ in 0..3 {
            let job = Job::start(Request::Ordinary(dir.to_str().unwrap().to_owned())).unwrap();
            let gate = Arc::downgrade(&job.gate);
            let reply = job
                .receiver
                .recv_timeout(Duration::from_secs(10))
                .unwrap()
                .unwrap();
            let Reply::Report(index, _) = reply else {
                panic!()
            };
            assert_eq!(index.nodes[0].logical, 1234);
            assert_eq!(index.file_count, 1);
            drop(job);
            let start = Instant::now();
            while gate.strong_count() != 0 && start.elapsed() < Duration::from_secs(1) {
                std::thread::yield_now();
            }
            assert_eq!(gate.strong_count(), 0);
        }
        std::fs::remove_file(file).unwrap();
        std::fs::remove_dir(dir).unwrap();
    }
    #[test]
    fn dropping_a_paused_job_releases_the_reader() {
        use std::sync::atomic::AtomicBool;

        let gate = Arc::new(Gate {
            state: Mutex::default(),
            wake: Condvar::new(),
            count: AtomicU64::new(0),
            abort: Cancel::new().unwrap(),
            preview: Mutex::default(),
        });
        let finished = Arc::new(AtomicBool::new(false));
        let job = Job {
            gate: gate.clone(),
            receiver: mpsc::channel().1,
            scanning: true,
            folder_picker: false,
            thread: Some({
                let gate = gate.clone();
                let finished = finished.clone();
                std::thread::spawn(move || {
                    let _ = gate.check(3);
                    finished.store(true, Ordering::Release);
                })
            }),
            start: Instant::now(),
        };
        job.pause(true);
        drop(job);
        assert!(finished.load(Ordering::Acquire));
    }
}
