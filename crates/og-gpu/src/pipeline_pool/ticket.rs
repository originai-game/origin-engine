//! Deduplicated compilation tickets ([`PipelineTicket`]).
//!
//! Each ticket wraps a shared slot transitioned exactly once from
//! `Queued -> Compiling -> Ready(Arc<P>)`. Calling [`PipelineTicket::wait`]
//! on an in-flight ticket promotes its priority and waits on the existing
//! slot instead of launching a duplicate compile.

use std::any::Any;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Weak;
use std::sync::atomic::{AtomicUsize, Ordering};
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

struct SlotInner<P> {
    outcome: SlotOutcome<P>,
    #[cfg(not(target_arch = "wasm32"))]
    followers: Vec<Weak<TicketSlot<P>>>,
    #[cfg(not(target_arch = "wasm32"))]
    upstream: Option<PipelineTicket<P>>,
}

pub(crate) struct TicketSlot<P> {
    inner: Mutex<SlotInner<P>>,
    ready_cv: Condvar,
    cached: OnceLock<Arc<P>>,
    owners: AtomicUsize,
}

#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
impl<P> TicketSlot<P> {
    pub(crate) fn new(initial: CompileState) -> Arc<Self> {
        Arc::new(Self {
            inner: Mutex::new(SlotInner {
                outcome: SlotOutcome::Pending(initial),
                #[cfg(not(target_arch = "wasm32"))]
                followers: Vec::new(),
                #[cfg(not(target_arch = "wasm32"))]
                upstream: None,
            }),
            ready_cv: Condvar::new(),
            cached: OnceLock::new(),
            owners: AtomicUsize::new(1),
        })
    }

    pub(crate) fn ready(value: P) -> Arc<Self> {
        let arc = Arc::new(value);
        let cached = OnceLock::new();
        let _ = cached.set(Arc::clone(&arc));
        Arc::new(Self {
            inner: Mutex::new(SlotInner {
                outcome: SlotOutcome::Ready(arc),
                #[cfg(not(target_arch = "wasm32"))]
                followers: Vec::new(),
                #[cfg(not(target_arch = "wasm32"))]
                upstream: None,
            }),
            ready_cv: Condvar::new(),
            cached,
            owners: AtomicUsize::new(0),
        })
    }

    /// Acquires an additional live owner if at least one owner still exists.
    /// Prevents resurrecting a slot whose last owner is currently running `Drop`.
    pub(crate) fn try_acquire_owner(&self) -> bool {
        self.owners
            .try_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                (n > 0).then_some(n + 1)
            })
            .is_ok()
    }

    pub(crate) fn add_owner(&self) {
        self.owners.fetch_add(1, Ordering::Relaxed);
    }

    /// Releases one owner; returns `true` when the last live owner dropped.
    pub(crate) fn release_owner(&self) -> bool {
        self.owners.fetch_sub(1, Ordering::AcqRel) == 1
    }

    pub(crate) fn mark_compiling(&self) {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        if matches!(g.outcome, SlotOutcome::Pending(_)) {
            g.outcome = SlotOutcome::Pending(CompileState::Compiling);
        }
    }

    pub(crate) fn resolve(&self, result: std::thread::Result<P>) {
        match result {
            Ok(value) => self.resolve_arc(Arc::new(value)),
            Err(panic) => self.resolve_panic(Some(panic)),
        }
    }

    pub(crate) fn resolve_arc(&self, arc: Arc<P>) {
        #[cfg(not(target_arch = "wasm32"))]
        let (followers, drop_upstream) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(g.outcome, SlotOutcome::Pending(_)) {
                return;
            }
            let _ = self.cached.set(Arc::clone(&arc));
            g.outcome = SlotOutcome::Ready(Arc::clone(&arc));
            let followers = std::mem::take(&mut g.followers);
            let drop_upstream = g.upstream.take();
            self.ready_cv.notify_all();
            (followers, drop_upstream)
        };
        #[cfg(target_arch = "wasm32")]
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(g.outcome, SlotOutcome::Pending(_)) {
                return;
            }
            let _ = self.cached.set(Arc::clone(&arc));
            g.outcome = SlotOutcome::Ready(Arc::clone(&arc));
            self.ready_cv.notify_all();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            drop(drop_upstream);
            let mut stack = followers;
            while let Some(weak) = stack.pop() {
                if let Some(child) = weak.upgrade() {
                    let mut child_upstream = None;
                    {
                        let mut cg = child.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if matches!(cg.outcome, SlotOutcome::Pending(_)) {
                            let _ = child.cached.set(Arc::clone(&arc));
                            cg.outcome = SlotOutcome::Ready(Arc::clone(&arc));
                            stack.append(&mut cg.followers);
                            child_upstream = cg.upstream.take();
                            child.ready_cv.notify_all();
                        }
                    }
                    drop(child_upstream);
                }
            }
        }
    }

    pub(crate) fn resolve_cancelled(&self, msg: &'static str) {
        self.resolve_panic(Some(Box::new(msg)));
    }

    fn resolve_panic(&self, panic: Option<Box<dyn Any + Send>>) {
        #[cfg(not(target_arch = "wasm32"))]
        let (followers, drop_upstream) = {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(g.outcome, SlotOutcome::Pending(_)) {
                return;
            }
            g.outcome = SlotOutcome::Panicked(panic);
            let followers = std::mem::take(&mut g.followers);
            let drop_upstream = g.upstream.take();
            self.ready_cv.notify_all();
            (followers, drop_upstream)
        };
        #[cfg(target_arch = "wasm32")]
        {
            let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            if !matches!(g.outcome, SlotOutcome::Pending(_)) {
                return;
            }
            g.outcome = SlotOutcome::Panicked(panic);
            self.ready_cv.notify_all();
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            drop(drop_upstream);
            let mut stack = followers;
            while let Some(weak) = stack.pop() {
                if let Some(child) = weak.upgrade() {
                    let mut child_upstream = None;
                    {
                        let mut cg = child.inner.lock().unwrap_or_else(|e| e.into_inner());
                        if matches!(cg.outcome, SlotOutcome::Pending(_)) {
                            cg.outcome = SlotOutcome::Panicked(None);
                            stack.append(&mut cg.followers);
                            child_upstream = cg.upstream.take();
                            child.ready_cv.notify_all();
                        }
                    }
                    drop(child_upstream);
                }
            }
        }
    }

    /// Non-blocking forwarding for native lazy descriptor dedup: when `upstream`
    /// resolves, `outer` resolves with the same `Arc<P>` without blocking the
    /// worker thread. `outer` holds `upstream` until resolution or last-owner
    /// drop, keeping `upstream` alive without reference cycles.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn attach_upstream(outer: &Arc<Self>, upstream: PipelineTicket<P>) {
        enum UpstreamState<P> {
            Ready(Arc<P>),
            Panicked,
            Pending,
        }
        let state = {
            let mut ug = upstream
                .slot
                .inner
                .lock()
                .unwrap_or_else(|e| e.into_inner());
            match &ug.outcome {
                SlotOutcome::Ready(arc) => UpstreamState::Ready(Arc::clone(arc)),
                SlotOutcome::Panicked(_) => UpstreamState::Panicked,
                SlotOutcome::Pending(_) => {
                    ug.followers.push(Arc::downgrade(outer));
                    UpstreamState::Pending
                }
            }
        };
        match state {
            UpstreamState::Ready(arc) => {
                drop(upstream);
                outer.resolve_arc(arc);
            }
            UpstreamState::Panicked => {
                drop(upstream);
                outer.resolve_panic(None);
            }
            UpstreamState::Pending => {
                let mut drop_now = None;
                {
                    let mut og = outer.inner.lock().unwrap_or_else(|e| e.into_inner());
                    if matches!(og.outcome, SlotOutcome::Pending(_)) {
                        og.upstream = Some(upstream);
                        outer.ready_cv.notify_all();
                    } else {
                        drop_now = Some(upstream);
                    }
                }
                drop(drop_now);
            }
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn promote_upstream(&self, waited: bool) {
        let promote = {
            let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
            g.upstream.as_ref().and_then(|u| u.promote.clone())
        };
        if let Some(p) = promote {
            p(waited);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn take_upstream(&self) -> Option<PipelineTicket<P>> {
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        g.upstream.take()
    }

    pub(crate) fn state(&self) -> CompileState {
        if self.cached.get().is_some() {
            return CompileState::Ready;
        }
        let g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match g.outcome {
            SlotOutcome::Pending(s) => s,
            SlotOutcome::Ready(_) | SlotOutcome::Panicked(_) => CompileState::Ready,
        }
    }

    pub(crate) fn try_get(&self) -> Option<&P> {
        if let Some(v) = self.cached.get() {
            return Some(v.as_ref());
        }
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        match &mut g.outcome {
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
        let mut g = self.inner.lock().unwrap_or_else(|e| e.into_inner());
        loop {
            match &mut g.outcome {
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
pub(crate) type WebFallbackSlot<P> =
    std::rc::Rc<std::cell::RefCell<Option<std::rc::Rc<dyn Fn() -> P>>>>;
#[cfg(target_arch = "wasm32")]
pub(crate) type WebPromoteFn = std::rc::Rc<dyn Fn()>;
#[cfg(target_arch = "wasm32")]
pub(crate) type WebCancelFn = std::rc::Rc<dyn Fn(&'static str)>;

/// Handle to an asynchronously compiling pipeline or value.
///
/// Cloning a ticket shares the same underlying [`TicketSlot`] and reference-
/// counts ownership so dropping any single clone never cancels or deadlocks
/// remaining waiters.
pub struct PipelineTicket<P> {
    pub(crate) slot: Arc<TicketSlot<P>>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) promote: Option<PromoteFn>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) cancel: Option<CancelFn>,
    pub(crate) owned: bool,
    #[cfg(target_arch = "wasm32")]
    pub(crate) web_fallback: Option<WebFallbackSlot<P>>,
    #[cfg(target_arch = "wasm32")]
    pub(crate) promote: Option<WebPromoteFn>,
    #[cfg(target_arch = "wasm32")]
    pub(crate) cancel: Option<WebCancelFn>,
}

impl<P> Clone for PipelineTicket<P> {
    fn clone(&self) -> Self {
        if self.owned {
            self.slot.add_owner();
        }
        Self {
            slot: Arc::clone(&self.slot),
            #[cfg(not(target_arch = "wasm32"))]
            promote: self.promote.clone(),
            #[cfg(not(target_arch = "wasm32"))]
            cancel: self.cancel.clone(),
            owned: self.owned,
            #[cfg(target_arch = "wasm32")]
            web_fallback: self.web_fallback.clone(),
            #[cfg(target_arch = "wasm32")]
            promote: self.promote.clone(),
            #[cfg(target_arch = "wasm32")]
            cancel: self.cancel.clone(),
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
            owned: false,
            #[cfg(target_arch = "wasm32")]
            web_fallback: None,
            #[cfg(target_arch = "wasm32")]
            promote: None,
            #[cfg(target_arch = "wasm32")]
            cancel: None,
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
        {
            self.slot.promote_upstream(false);
            if let Some(p) = &self.promote {
                p(false);
            }
        }
        #[cfg(target_arch = "wasm32")]
        if let Some(p) = &self.promote {
            p();
        }
    }

    /// Waits for the pipeline to finish compiling.
    ///
    /// - **Native**: promotes the existing queued job to the front of the
    ///   frame queue and blocks on its condvar (zero duplicate compile).
    /// - **Web**: cancels any unstarted queued job, makes it synchronously now,
    ///   and releases the fallback closure immediately.
    pub fn wait(&self) -> &P {
        if let Some(v) = self.slot.try_get() {
            return v;
        }
        #[cfg(not(target_arch = "wasm32"))]
        {
            self.slot.promote_upstream(true);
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
            if let Some(cancel) = &self.cancel {
                cancel("waited");
            }
            if let Some(fb) = self
                .web_fallback
                .as_ref()
                .and_then(|slot| slot.borrow_mut().take())
            {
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
        if !self.owned || !self.slot.release_owner() {
            return;
        }
        if let Some(up) = self.slot.take_upstream() {
            drop(up);
            return;
        }
        if self.slot.state() == CompileState::Ready {
            return;
        }
        // Cancel if still queued; if already running on a worker, wait so the
        // driver compile finishes before the renderer's Device can be dropped
        // (or hand off to `upstream` if the worker forwarded this slot).
        if let Some(cancel) = &self.cancel
            && cancel()
        {
            return;
        }
        let mut forwarded = None;
        {
            let mut g = self.slot.inner.lock().unwrap_or_else(|e| e.into_inner());
            while matches!(g.outcome, SlotOutcome::Pending(_)) {
                if let Some(up) = g.upstream.take() {
                    forwarded = Some(up);
                    break;
                }
                g = self
                    .slot
                    .ready_cv
                    .wait(g)
                    .unwrap_or_else(|e| e.into_inner());
            }
        }
        drop(forwarded);
    }
}

#[cfg(target_arch = "wasm32")]
impl<P> Drop for PipelineTicket<P> {
    fn drop(&mut self) {
        if !self.owned || !self.slot.release_owner() {
            return;
        }
        if let Some(slot) = &self.web_fallback {
            let _ = slot.borrow_mut().take();
        }
        if self.slot.state() == CompileState::Ready {
            return;
        }
        if let Some(cancel) = &self.cancel {
            cancel("cancelled");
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
        if !matches!(*g, OnceOutcome::Pending(_)) {
            return;
        }
        match result {
            Ok(v) => *g = OnceOutcome::Ready(Some(v)),
            Err(p) => *g = OnceOutcome::Panicked(Some(p)),
        }
        self.ready_cv.notify_all();
    }

    pub(crate) fn resolve_cancelled(&self, msg: &'static str) {
        self.resolve(Err(Box::new(msg)));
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
