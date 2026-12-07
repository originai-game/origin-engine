//! Deduplicated compilation tickets ([`PipelineTicket`]).
//!
//! Each ticket wraps a shared slot transitioned exactly once from
//! `Queued -> Compiling -> Ready(Arc<P>)`. Calling [`PipelineTicket::wait`]
//! on an in-flight ticket promotes its priority and waits on the existing
//! slot instead of launching a duplicate compile.

use std::any::Any;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

/// Observable compilation lifecycle state of a [`PipelineTicket`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CompileState {
    Queued,
    Compiling,
    Ready,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
enum SlotOutcome<P> {
    Pending(CompileState),
    Ready(Arc<P>),
    Panicked(Option<Box<dyn Any + Send>>),
}

pub(crate) struct TicketSlot<P> {
    outcome: Mutex<SlotOutcome<P>>,
    ready_cv: Condvar,
    cached: OnceLock<Arc<P>>,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl<P> TicketSlot<P> {
    pub(crate) fn new(initial: CompileState) -> Arc<Self> {
        Arc::new(Self {
            outcome: Mutex::new(SlotOutcome::Pending(initial)),
            ready_cv: Condvar::new(),
            cached: OnceLock::new(),
        })
    }

    pub(crate) fn ready(value: P) -> Arc<Self> {
        let arc = Arc::new(value);
        let cached = OnceLock::new();
        let _ = cached.set(Arc::clone(&arc));
        Arc::new(Self {
            outcome: Mutex::new(SlotOutcome::Ready(arc)),
            ready_cv: Condvar::new(),
            cached,
        })
    }

    pub(crate) fn mark_compiling(&self) {
        let mut g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*g, SlotOutcome::Pending(_)) {
            *g = SlotOutcome::Pending(CompileState::Compiling);
        }
    }

    pub(crate) fn resolve(&self, result: std::thread::Result<P>) {
        let mut g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*g, SlotOutcome::Ready(_)) {
            return;
        }
        match result {
            Ok(value) => {
                let arc = Arc::new(value);
                let _ = self.cached.set(Arc::clone(&arc));
                *g = SlotOutcome::Ready(arc);
            }
            Err(panic) => {
                *g = SlotOutcome::Panicked(Some(panic));
            }
        }
        self.ready_cv.notify_all();
    }

    pub(crate) fn state(&self) -> CompileState {
        if self.cached.get().is_some() {
            return CompileState::Ready;
        }
        let g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        match *g {
            SlotOutcome::Pending(s) => s,
            SlotOutcome::Ready(_) | SlotOutcome::Panicked(_) => CompileState::Ready,
        }
    }

    pub(crate) fn try_get(&self) -> Option<&P> {
        if let Some(v) = self.cached.get() {
            return Some(v.as_ref());
        }
        let mut g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        match &mut *g {
            SlotOutcome::Ready(arc) => {
                let _ = self.cached.set(Arc::clone(arc));
                self.cached.get().map(Arc::as_ref)
            }
            SlotOutcome::Panicked(payload) => {
                if let Some(p) = payload.take() {
                    std::panic::resume_unwind(p);
                }
                panic!("pipeline compile worker panicked");
            }
            SlotOutcome::Pending(_) => None,
        }
    }

    pub(crate) fn wait_resolved(&self) -> &P {
        if let Some(v) = self.cached.get() {
            return v.as_ref();
        }
        let mut g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match &mut *g {
                SlotOutcome::Ready(arc) => {
                    let _ = self.cached.set(Arc::clone(arc));
                    return self.cached.get().expect("just set").as_ref();
                }
                SlotOutcome::Panicked(payload) => {
                    if let Some(p) = payload.take() {
                        std::panic::resume_unwind(p);
                    }
                    panic!("pipeline compile worker panicked");
                }
                SlotOutcome::Pending(_) => {
                    g = self.ready_cv.wait(g).unwrap_or_else(|e| e.into_inner());
                }
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) type PromoteFn = Arc<dyn Fn(bool) + Send + Sync>;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) type CancelFn = Arc<dyn Fn() -> bool + Send + Sync>;

#[cfg(target_arch = "wasm32")]
pub(crate) type WebFallbackFn<P> = std::rc::Rc<dyn Fn() -> P>;

/// Handle to an asynchronously compiling pipeline or value.
///
/// Cloning a ticket shares the same underlying [`TicketSlot`], guaranteeing at
/// most one compilation even under concurrent `wait()` calls.
pub struct PipelineTicket<P> {
    pub(crate) slot: Arc<TicketSlot<P>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) promote: Option<PromoteFn>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) cancel: Option<CancelFn>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) owned: bool,
    #[cfg(target_arch = "wasm32")]
    pub(crate) web_fallback: Option<WebFallbackFn<P>>,
}

impl<P> Clone for PipelineTicket<P> {
    fn clone(&self) -> Self {
        Self {
            slot: Arc::clone(&self.slot),
            #[cfg(not(target_arch = "wasm32"))]
            promote: self.promote.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            cancel: None,
            #[cfg(not(target_arch = "wasm32"))]
            owned: false,
            #[cfg(target_arch = "wasm32")]
            web_fallback: self.web_fallback.clone(),
        }
    }
}

impl<P> PipelineTicket<P> {
    /// Creates an already-resolved ticket.
    pub fn ready(value: P) -> Self {
        Self {
            slot: TicketSlot::ready(value),
            #[cfg(not(target_arch = "wasm32"))]
            promote: None,
            #[cfg(not(target_arch = "wasm32"))]
            cancel: None,
            #[cfg(not(target_arch = "wasm32"))]
            owned: false,
            #[cfg(target_arch = "wasm32")]
            web_fallback: None,
        }
    }

    pub fn state(&self) -> CompileState {
        self.slot.state()
    }

    /// Non-blocking poll; returns `Some(&P)` once ready.
    pub fn try_get(&self) -> Option<&P> {
        self.slot.try_get()
    }

    /// Promotes a queued background job to frame priority without blocking.
    pub fn promote(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &self.promote {
            p(false);
        }
    }

    /// Waits for the pipeline to finish compiling.
    ///
    /// - **Native**: promotes the existing queued job to the front of the
    ///   frame queue and blocks on its condvar (zero duplicate compile).
    /// - **Web**: returns immediately if the async Promise already settled;
    ///   otherwise compiles synchronously once using the already-parsed
    ///   `ShaderModule` and resolves the slot so any late Promise result is
    ///   discarded cleanly.
    pub fn wait(&self) -> &P {
        if let Some(v) = self.slot.try_get() {
            return v;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            if let Some(p) = &self.promote {
                p(true);
            }
            let t0 = std::time::Instant::now();
            let v = self.slot.wait_resolved();
            crate::pipeline_pool::record_waited_us(t0.elapsed().as_micros() as u64);
            v
        }
        #[cfg(target_arch = "wasm32")]
        {
            if let Some(fb) = &self.web_fallback {
                let value = fb();
                self.slot.resolve(Ok(value));
            }
            self.slot.try_get().expect("web ticket resolved")
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<P> Drop for PipelineTicket<P> {
    fn drop(&mut self) {
        if !self.owned {
            return;
        }
        if self.slot.state() == CompileState::Ready {
            return;
        }
        // Cancel if still queued; if already running on a worker, wait so the
        // driver compile finishes before the renderer's Device can be dropped.
        if let Some(cancel) = &self.cancel
            && cancel()
        {
            return;
        }
        let mut g = self.slot.outcome.lock().unwrap_or_else(|e| e.into_inner());
        while matches!(*g, SlotOutcome::Pending(_)) {
            g = self
                .slot
                .ready_cv
                .wait(g)
                .unwrap_or_else(|e| e.into_inner());
        }
    }
}

/// Move-once compilation ticket for any `T: Send + 'static` (including `!Sync`
/// values wrapped by [`crate::deferred::Deferred`]).
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
enum OnceOutcome<T> {
    Pending(CompileState),
    Ready(Option<T>),
    Panicked(Option<Box<dyn Any + Send>>),
}

pub(crate) struct OnceSlot<T> {
    outcome: Mutex<OnceOutcome<T>>,
    ready_cv: Condvar,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl<T> OnceSlot<T> {
    pub(crate) fn new() -> Arc<Self> {
        Arc::new(Self {
            outcome: Mutex::new(OnceOutcome::Pending(CompileState::Queued)),
            ready_cv: Condvar::new(),
        })
    }

    pub(crate) fn mark_compiling(&self) {
        let mut g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(*g, OnceOutcome::Pending(_)) {
            *g = OnceOutcome::Pending(CompileState::Compiling);
        }
    }

    pub(crate) fn resolve(&self, result: std::thread::Result<T>) {
        let mut g = self.outcome.lock().unwrap_or_else(|e| e.into_inner());
        match result {
            Ok(v) => *g = OnceOutcome::Ready(Some(v)),
            Err(p) => *g = OnceOutcome::Panicked(Some(p)),
        }
        self.ready_cv.notify_all();
    }
}

/// Owned, move-once ticket for `!Sync` deferred values.
pub struct OnceTicket<T> {
    pub(crate) slot: Arc<OnceSlot<T>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) promote: Option<PromoteFn>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) cancel: Option<CancelFn>,
    taken: bool,
}

impl<T> OnceTicket<T> {
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub(crate) fn new(
        slot: Arc<OnceSlot<T>>,
        #[cfg(not(target_arch = "wasm32"))] promote: Option<PromoteFn>,
        #[cfg(not(target_arch = "wasm32"))] cancel: Option<CancelFn>,
    ) -> Self {
        Self {
            slot,
            #[cfg(not(target_arch = "wasm32"))]
            promote,
            #[cfg(not(target_arch = "wasm32"))]
            cancel,
            taken: false,
        }
    }

    pub fn state(&self) -> CompileState {
        let g = self.slot.outcome.lock().unwrap_or_else(|e| e.into_inner());
        match *g {
            OnceOutcome::Pending(s) => s,
            OnceOutcome::Ready(_) | OnceOutcome::Panicked(_) => CompileState::Ready,
        }
    }

    pub fn promote(&self) {
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &self.promote {
            p(false);
        }
    }

    pub fn try_take(&mut self) -> Option<T> {
        let mut g = self.slot.outcome.lock().unwrap_or_else(|e| e.into_inner());
        match &mut *g {
            OnceOutcome::Ready(opt) => {
                self.taken = true;
                opt.take()
            }
            OnceOutcome::Panicked(p) => {
                self.taken = true;
                if let Some(payload) = p.take() {
                    std::panic::resume_unwind(payload);
                }
                panic!("pipeline compile worker panicked");
            }
            OnceOutcome::Pending(_) => None,
        }
    }

    pub fn wait_take(mut self) -> T {
        if let Some(v) = self.try_take() {
            return v;
        }
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(p) = &self.promote {
            p(true);
        }
        #[cfg(not(target_arch = "wasm32"))]
        let t0 = std::time::Instant::now();
        let mut g = self.slot.outcome.lock().unwrap_or_else(|e| e.into_inner());
        let value = loop {
            match &mut *g {
                OnceOutcome::Ready(opt) => {
                    self.taken = true;
                    break opt.take().expect("OnceTicket value taken once");
                }
                OnceOutcome::Panicked(p) => {
                    self.taken = true;
                    if let Some(payload) = p.take() {
                        std::panic::resume_unwind(payload);
                    }
                    panic!("pipeline compile worker panicked");
                }
                OnceOutcome::Pending(_) => {
                    g = self
                        .slot
                        .ready_cv
                        .wait(g)
                        .unwrap_or_else(|e| e.into_inner());
                }
            }
        };
        #[cfg(not(target_arch = "wasm32"))]
        crate::pipeline_pool::record_waited_us(t0.elapsed().as_micros() as u64);
        value
    }
}

#[cfg(not(target_arch = "wasm32"))]
impl<T> Drop for OnceTicket<T> {
    fn drop(&mut self) {
        if self.taken {
            return;
        }
        if let Some(cancel) = &self.cancel
            && cancel()
        {
            return;
        }
        let mut g = self.slot.outcome.lock().unwrap_or_else(|e| e.into_inner());
        while matches!(*g, OnceOutcome::Pending(_)) {
            g = self
                .slot
                .ready_cv
                .wait(g)
                .unwrap_or_else(|e| e.into_inner());
        }
    }
}
