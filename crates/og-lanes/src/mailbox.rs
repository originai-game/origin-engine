//! Pre-allocated single-slot [`RelayMailbox`] for zero-allocation panic-safe
//! pool dispatch (replacing per-call `Arc<Mutex<Option<R>>>` + `Box<dyn FnOnce>`
//! + `mpsc::channel` heap churn on WASM lanes).

use crate::PanicReport;
use std::mem::MaybeUninit;
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;

/// Polling slice while waiting for a relayed task so a recorded panic wakes the
/// caller even if a worker aborted without signaling completion.
const WAIT_SLICE: Duration = Duration::from_millis(50);

struct RawTask {
    epoch: u64,
    run: unsafe fn(*mut (), &Shared, u64, MutexGuard<'_, Slot>),
    data: *mut (),
}

// SAFETY: `RelayMailbox::dispatch` only submits stack pointers to `Payload<F, R>`
// where `F: Send` and `R: Send`, and every dereference of `data` happens while
// holding `Shared::slot` with `waiting_epoch == Some(epoch)` so the caller's stack
// frame is guaranteed live.
unsafe impl Send for RawTask {}

struct Slot {
    task: Option<RawTask>,
    /// Epoch whose caller is still blocked inside `dispatch`.
    /// Cleared on normal completion or early panic-abandonment so the worker
    /// never writes back to a popped caller stack frame.
    waiting_epoch: Option<u64>,
    /// Epoch whose result has been written into `payload.out`.
    done_epoch: Option<u64>,
    next_epoch: u64,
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
                waiting_epoch: None,
                done_epoch: None,
                next_epoch: 0,
                closed: false,
            }),
            worker_bell: Condvar::new(),
            caller_bell: Condvar::new(),
        });
        let worker_shared = Arc::clone(&shared);
        spawn(Box::new(move || {
            loop {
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
                if let Some(t) = guard.task.take() {
                    // SAFETY: `guard` is held until `trampoline` extracts `f` (or observes
                    // abandonment), and re-acquired before writing `payload.out`.
                    unsafe { (t.run)(t.data, &worker_shared, t.epoch, guard) };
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
    /// On the `Err(PanicReport)` path, `f` itself may still be running on the
    /// relay worker after `dispatch` returns (the mailbox itself will not touch
    /// its stack slot after abandonment), so callers whose `f` borrows
    /// non-`'static` stack data must abort on panic (as in WASM `panic = "abort"`).
    pub unsafe fn dispatch<R: Send, F: FnOnce() -> R + Send>(
        &self,
        f: F,
        check_panic: impl Fn() -> Option<PanicReport>,
    ) -> Result<R, PanicReport> {
        struct Payload<F, R> {
            f: Option<F>,
            out: MaybeUninit<R>,
        }

        unsafe fn trampoline<F: FnOnce() -> R, R>(
            ptr: *mut (),
            shared: &Shared,
            my_epoch: u64,
            guard: MutexGuard<'_, Slot>,
        ) {
            if guard.waiting_epoch != Some(my_epoch) {
                return;
            }
            // SAFETY: `guard` is held and `waiting_epoch == Some(my_epoch)`, so the
            // caller is blocked in `dispatch` and `ptr` points to its live `Payload`.
            let f = unsafe {
                let f_slot = std::ptr::addr_of_mut!((*ptr.cast::<Payload<F, R>>()).f);
                (*f_slot).take()
            }
            .expect("relay task runs once");
            drop(guard);

            let result = f();

            let mut guard = shared.slot.lock().unwrap_or_else(|e| e.into_inner());
            if guard.waiting_epoch == Some(my_epoch) {
                // SAFETY: `guard` is held and `waiting_epoch == Some(my_epoch)`, so
                // `ptr` is still live on the caller's stack and unaliased.
                unsafe {
                    let out_slot = std::ptr::addr_of_mut!((*ptr.cast::<Payload<F, R>>()).out);
                    out_slot.write(MaybeUninit::new(result));
                }
                guard.done_epoch = Some(my_epoch);
                shared.caller_bell.notify_all();
            }
        }

        let mut payload = Payload::<F, R> {
            f: Some(f),
            out: MaybeUninit::uninit(),
        };
        let data = std::ptr::addr_of_mut!(payload).cast::<()>();

        let mut guard = self.shared.slot.lock().unwrap_or_else(|e| e.into_inner());
        guard.next_epoch = guard.next_epoch.wrapping_add(1);
        let my_epoch = guard.next_epoch;
        guard.waiting_epoch = Some(my_epoch);
        guard.done_epoch = None;
        guard.task = Some(RawTask {
            epoch: my_epoch,
            run: trampoline::<F, R>,
            data,
        });
        self.shared.worker_bell.notify_one();

        loop {
            if guard.done_epoch == Some(my_epoch) {
                guard.waiting_epoch = None;
                guard.done_epoch = None;
                drop(guard);
                // SAFETY: trampoline initialized `payload.out` before signaling `done_epoch`.
                return Ok(unsafe { payload.out.assume_init() });
            }
            if let Some(report) = check_panic() {
                if guard.task.as_ref().is_some_and(|t| t.epoch == my_epoch) {
                    guard.task = None;
                }
                guard.waiting_epoch = None;
                drop(guard);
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
