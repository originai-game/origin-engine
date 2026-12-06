//! Pre-allocated single-slot [`RelayMailbox`] for zero-allocation panic-safe
//! pool dispatch (replacing per-call `Arc<Mutex<Option<R>>>` + `Box<dyn FnOnce>`
//! + `mpsc::channel` heap churn on WASM lanes).

use crate::PanicReport;
use std::mem::MaybeUninit;
use std::sync::{Arc, Condvar, Mutex};
use std::time::Duration;

/// Polling slice while waiting for a relayed task so a recorded panic wakes the
/// caller even if a worker aborted without signaling completion.
const WAIT_SLICE: Duration = Duration::from_millis(50);

struct RawTask {
    run: unsafe fn(*mut ()),
    data: *mut (),
}

// SAFETY: `RelayMailbox::dispatch` only submits stack pointers to `(F, MaybeUninit<R>)`
// where `F: Send` and `R: Send`, and blocks until the task completes (or the caller
// aborts on panic in WASM).
unsafe impl Send for RawTask {}

struct Slot {
    task: Option<RawTask>,
    done: bool,
    closed: bool,
}

struct Shared {
    slot: Mutex<Slot>,
    worker_bell: Condvar,
    caller_bell: Condvar,
}

/// Reusable, pre-allocated relay mailbox between the engine thread and one
/// relay worker on the parallel pool.
pub struct RelayMailbox {
    shared: Arc<Shared>,
}

impl RelayMailbox {
    /// Starts a relay loop using `spawn` (e.g., `rayon::spawn` or `std::thread::spawn`).
    pub fn start(spawn: impl FnOnce(Box<dyn FnOnce() + Send + 'static>)) -> Self {
        let shared = Arc::new(Shared {
            slot: Mutex::new(Slot {
                task: None,
                done: false,
                closed: false,
            }),
            worker_bell: Condvar::new(),
            caller_bell: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        spawn(Box::new(move || {
            loop {
                let task = {
                    let mut guard = worker_shared.slot.lock().unwrap_or_else(|e| e.into_inner());
                    while guard.task.is_none() && !guard.closed {
                        guard = worker_shared
                            .worker_bell
                            .wait(guard)
                            .unwrap_or_else(|e| e.into_inner());
                    }
                    if guard.closed && guard.task.is_none() {
                        break;
                    }
                    guard.task.take()
                };
                if let Some(t) = task {
                    // SAFETY: caller stays blocked until `done = true` is signaled below.
                    unsafe { (t.run)(t.data) };
                    let mut guard = worker_shared.slot.lock().unwrap_or_else(|e| e.into_inner());
                    guard.done = true;
                    worker_shared.caller_bell.notify_all();
                }
            }
        }));
        Self { shared }
    }

    /// Wakes a waiting caller immediately (called from panic recording hooks).
    pub fn wake_caller(&self) {
        let _guard = self.shared.slot.lock().unwrap_or_else(|e| e.into_inner());
        self.shared.caller_bell.notify_all();
    }

    /// Dispatches `f` to the relay worker with **zero heap allocations** and
    /// waits until either `f` completes or `check_panic` reports a panic.
    ///
    /// # Safety
    /// On the `Err(PanicReport)` path, `f` may still be running on another thread
    /// if the process does not abort immediately; callers using non-`'static`
    /// captures must abort on panic (as in WASM `panic = "abort"`).
    pub unsafe fn dispatch<R: Send, F: FnOnce() -> R + Send>(
        &self,
        f: F,
        check_panic: impl Fn() -> Option<PanicReport>,
    ) -> Result<R, PanicReport> {
        struct Payload<F, R> {
            f: Option<F>,
            out: MaybeUninit<R>,
        }

        unsafe fn trampoline<F: FnOnce() -> R, R>(ptr: *mut ()) {
            // SAFETY: `ptr` points to the caller's live `Payload<F, R>`.
            let payload = unsafe { &mut *ptr.cast::<Payload<F, R>>() };
            let f = payload.f.take().expect("relay task runs once");
            payload.out.write(f());
        }

        let mut payload = Payload::<F, R> {
            f: Some(f),
            out: MaybeUninit::uninit(),
        };
        let raw = RawTask {
            run: trampoline::<F, R>,
            data: (&mut payload as *mut Payload<F, R>).cast::<()>(),
        };

        let mut guard = self.shared.slot.lock().unwrap_or_else(|e| e.into_inner());
        guard.done = false;
        guard.task = Some(raw);
        self.shared.worker_bell.notify_one();

        loop {
            if guard.done {
                guard.done = false;
                drop(guard);
                // SAFETY: trampoline initialized `payload.out` before signaling `done`.
                return Ok(unsafe { payload.out.assume_init() });
            }
            if let Some(report) = check_panic() {
                return Err(report);
            }
            guard = match self.shared.caller_bell.wait_timeout(guard, WAIT_SLICE) {
                Ok((g, _)) => g,
                Err(e) => e.into_inner().0,
            };
        }
    }

    /// Signals the relay worker to exit cleanly.
    pub fn shutdown(&self) {
        let mut guard = self.shared.slot.lock().unwrap_or_else(|e| e.into_inner());
        guard.closed = true;
        self.shared.worker_bell.notify_all();
        self.shared.caller_bell.notify_all();
    }
}

impl Drop for RelayMailbox {
    fn drop(&mut self) {
        self.shutdown();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[test]
    fn relay_mailbox_executes_multiple_tasks_and_wakes_on_panic() {
        let handle_slot: Arc<Mutex<Option<std::thread::JoinHandle<()>>>> =
            Arc::new(Mutex::new(None));
        let hs = Arc::clone(&handle_slot);
        let mailbox = RelayMailbox::start(move |job| {
            *hs.lock().unwrap() = Some(std::thread::spawn(job));
        });

        for i in 0..16u32 {
            // SAFETY: `'static` closure; synchronous completion before return.
            let res = unsafe { mailbox.dispatch(move || i * 3 + 1, || None) }.unwrap();
            assert_eq!(res, i * 3 + 1);
        }

        // Verify panic wake breaks out promptly without hanging.
        let armed = Arc::new(AtomicBool::new(false));
        let armed_for_task = Arc::clone(&armed);
        let armed_for_check = Arc::clone(&armed);
        // SAFETY: `'static` closure and JoinHandle joined after shutdown.
        let err = unsafe {
            mailbox.dispatch(
                move || {
                    armed_for_task.store(true, Ordering::Release);
                    std::thread::sleep(Duration::from_millis(80));
                    0u32
                },
                move || {
                    armed_for_check
                        .load(Ordering::Acquire)
                        .then(|| PanicReport {
                            message: "injected lane panic".into(),
                            location: "test:1:1".into(),
                            tick: 7,
                            lane: Some(crate::Site::Physics),
                        })
                },
            )
        };
        assert!(err.is_err());
        assert_eq!(err.unwrap_err().tick, 7);

        mailbox.shutdown();
        if let Some(h) = handle_slot.lock().unwrap().take() {
            let _ = h.join();
        }
    }
}
