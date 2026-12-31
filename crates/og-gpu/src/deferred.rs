//! Deferred pipeline entries ([`Deferred`], [`Sampled`]) and per-frame
//! wait/skip policy ([`FramePolicy`], [`Skipping`]), backed by
//! [`crate::pipeline_pool`].
//!
//! All Web `StandIns` dummy pipelines, `probe`/`take` double closure execution,
//! `Making::Waited` duplicate WGSL parsing, and leaked thread pools with double
//! `atexit` handlers have been eliminated.

#[cfg(target_arch = "wasm32")]
pub use crate::pipeline_pool::web::{
    PipelineCompile, PipelineMode, PipelineStats, dispatch_pending, pipeline_compiles,
    pipeline_stats, set_pipeline_mode, warming,
};
pub use crate::pipeline_pool::{
    OnceTicket, OwnedComputePipelineDesc, OwnedFragmentState, OwnedRenderPipelineDesc,
    OwnedVertexBufferLayout, PipelinePool, PipelineTicket, Priority, ShutdownGuard,
    frame_pipelines_pending, set_compile_workers, take_waited_us,
};

use std::cell::{Cell, OnceCell};
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Arc;
use std::sync::Mutex;

/// A closure that makes a value off the renderer's thread natively.
#[cfg(not(target_arch = "wasm32"))]
pub type MakeAnywhere<T> = Box<dyn FnOnce() -> T + Send>;
#[cfg(target_arch = "wasm32")]
pub type MakeAnywhere<T> = Box<dyn FnOnce() -> T>;

/// What a closure or module needs to be made off the renderer's thread.
#[cfg(not(target_arch = "wasm32"))]
pub trait Anywhere: Send + Sync {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send + Sync> Anywhere for T {}
#[cfg(target_arch = "wasm32")]
pub trait Anywhere {}
#[cfg(target_arch = "wasm32")]
impl<T> Anywhere for T {}

/// What a closure run once needs to be run off the renderer's thread.
#[cfg(not(target_arch = "wasm32"))]
pub trait AnywhereOnce: Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T: Send> AnywhereOnce for T {}
#[cfg(target_arch = "wasm32")]
pub trait AnywhereOnce {}
#[cfg(target_arch = "wasm32")]
impl<T> AnywhereOnce for T {}

#[cfg(not(target_arch = "wasm32"))]
type MakeEntry<T> = MakeAnywhere<T>;
#[cfg(not(target_arch = "wasm32"))]
type SubmitFn<T> = Box<dyn FnOnce(Option<Priority>) -> SubmitResult<T> + Send>;
// On the web a value is made twice when its pipelines compile asynchronously
// (pipeline_pool/web.rs `submit`), so its closure is kept, with its name.
#[cfg(target_arch = "wasm32")]
type MakeEntry<T> = (std::rc::Rc<dyn Fn() -> T>, &'static str);
#[cfg(target_arch = "wasm32")]
type SubmitFn<T> = Box<dyn FnOnce(Option<Priority>) -> SubmitResult<T>>;

/// A closure that makes a deferred value: run once natively, and on the web
/// once more when its pipelines compile asynchronously.
#[cfg(not(target_arch = "wasm32"))]
pub trait Maker<T>: FnOnce() -> T + Send {}
#[cfg(not(target_arch = "wasm32"))]
impl<T, F: FnOnce() -> T + Send> Maker<T> for F {}
#[cfg(target_arch = "wasm32")]
pub trait Maker<T>: Fn() -> T {}
#[cfg(target_arch = "wasm32")]
impl<T, F: Fn() -> T> Maker<T> for F {}

enum SubmitResult<T> {
    Ticket(PipelineTicket<T>),
    Ready(T),
}

enum Make<T> {
    Anywhere(MakeEntry<T>),
    Ticket(PipelineTicket<T>),
    #[cfg(not(target_arch = "wasm32"))]
    Once(OnceTicket<T>),
    Submit(SubmitFn<T>),
}

struct Frame {
    waits: bool,
    skipping: u32,
    skipped: u32,
    depth: u32,
    unstarted: bool,
}

thread_local! {
    static FRAME: Cell<Frame> = const {
        Cell::new(Frame { waits: true, skipping: 0, skipped: 0, depth: 0, unstarted: false })
    };
    static LAST_SKIPPED: Cell<u32> = const { Cell::new(0) };
}

fn frame<R>(f: impl FnOnce(&mut Frame) -> R) -> R {
    FRAME.with(|c| {
        let mut frame = c.replace(Frame {
            waits: true,
            skipping: 0,
            skipped: 0,
            depth: 0,
            unstarted: false,
        });
        let r = f(&mut frame);
        c.set(frame);
        r
    })
}

/// Per-frame policy controlling whether draws wait for compiling pipelines.
pub struct FramePolicy(bool);

impl FramePolicy {
    pub fn open(waits: bool) -> FramePolicy {
        frame(|f| {
            f.depth += 1;
            if f.depth == 1 {
                f.skipped = 0;
            }
            FramePolicy(std::mem::replace(&mut f.waits, waits))
        })
    }
}

impl Drop for FramePolicy {
    fn drop(&mut self) {
        frame(|f| {
            f.depth -= 1;
            f.waits = self.0;
            if f.depth == 0 {
                LAST_SKIPPED.with(|l| l.set(f.skipped));
            }
        });
    }
}

/// Marks a pass that redraws next frame and may skip still-compiling draws.
pub struct Skipping(Option<u32>);

impl Skipping {
    pub fn open() -> Skipping {
        frame(|f| f.skipping += 1);
        Skipping(None)
    }

    /// For a staged target that keeps its last complete image on a miss.
    /// Its retry belongs to that target, not the parent display frame.
    pub fn staged() -> Skipping {
        frame(|f| {
            f.skipping += 1;
            Skipping(Some(f.skipped))
        })
    }
}

impl Drop for Skipping {
    fn drop(&mut self) {
        frame(|f| {
            f.skipping -= 1;
            if let Some(previous) = self.0 {
                f.skipped = previous;
            }
        });
    }
}

/// Runs `make`: what it asks for is made ready to compile, and none starts.
pub fn unstarted<R>(make: impl FnOnce() -> R) -> R {
    let outer = frame(|f| std::mem::replace(&mut f.unstarted, true));
    let r = make();
    frame(|f| f.unstarted = outer);
    r
}

pub fn waits() -> bool {
    frame(|f| f.waits)
}

fn skips() -> bool {
    frame(|f| !f.waits && f.skipping > 0)
}

/// Whether a frame that does not wait would leave out what compiles here.
#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn skippable() -> bool {
    frame(|f| f.skipping > 0)
}

fn skipped() {
    frame(|f| f.skipped += 1);
}

/// Counts the frame as one that left work for a later frame
/// ([`frame_skipped`]), as a draw skipped while its pipeline compiles does.
pub fn skip() {
    skipped();
}

pub fn skipped_now() -> u32 {
    frame(|f| f.skipped)
}

pub fn frame_skipped() -> u32 {
    LAST_SKIPPED.with(|l| l.get())
}

static MADE_HERE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

pub fn pipeline_counts() -> (u32, u32) {
    let here = MADE_HERE.load(std::sync::atomic::Ordering::Relaxed);
    let (asked, made) = crate::pipeline_pool::global_counts();
    (here + asked, here + made)
}

/// Background work must never turn into a synchronous browser constructor.
pub fn compiler_idle() -> bool {
    #[cfg(target_arch = "wasm32")]
    if !crate::pipeline_pool::web::asks_async() {
        return false;
    }
    let (asked, made) = pipeline_counts();
    asked == made && !waits()
}

fn timed<T>(make: impl FnOnce() -> T) -> T {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let t0 = std::time::Instant::now();
        let v = make();
        crate::pipeline_pool::record_waited_us(t0.elapsed().as_micros() as u64);
        v
    }
    #[cfg(target_arch = "wasm32")]
    make()
}

fn made_here<T>(make: impl FnOnce() -> T) -> T {
    MADE_HERE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    timed(make)
}

/// Passes through shader module creation (modules are owned by descriptors
/// directly; no double-probe module queue needed).
pub fn recorded_module(
    _label: Option<&str>,
    make: impl FnOnce() -> wgpu::ShaderModule,
) -> wgpu::ShaderModule {
    make()
}

/// Timing record for [`log_compiles`].
#[derive(Clone, Debug)]
pub struct CompileTime {
    pub name: String,
    pub ms: f64,
    pub worker: bool,
}

static LOGGING: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
static LOG: Mutex<Vec<CompileTime>> = Mutex::new(Vec::new());

std::thread_local! {
    static NOTE: std::cell::RefCell<Option<String>> = const { std::cell::RefCell::new(None) };
}

pub fn log_compiles(on: bool) {
    LOGGING.store(on, std::sync::atomic::Ordering::Relaxed);
}

pub fn take_compile_times() -> Vec<CompileTime> {
    std::mem::take(&mut *LOG.lock().unwrap_or_else(|e| e.into_inner()))
}

pub fn note(name: impl FnOnce() -> String) {
    if LOGGING.load(std::sync::atomic::Ordering::Relaxed) {
        NOTE.with(|n| *n.borrow_mut() = Some(name()));
    }
}

fn logged<T>(asker: &'static str, make: impl FnOnce() -> T) -> T {
    if !LOGGING.load(std::sync::atomic::Ordering::Relaxed) {
        return make();
    }
    NOTE.with(|n| n.borrow_mut().take());
    #[cfg(not(target_arch = "wasm32"))]
    let t0 = std::time::Instant::now();
    let v = make();
    #[cfg(not(target_arch = "wasm32"))]
    let ms = t0.elapsed().as_secs_f64() * 1000.0;
    #[cfg(target_arch = "wasm32")]
    let ms = 0.0;
    let name = NOTE
        .with(|n| n.borrow_mut().take())
        .unwrap_or_else(|| asker.to_string());
    let worker = std::thread::current()
        .name()
        .is_some_and(|n| n.starts_with("og-render compile"));
    let mut log = LOG.lock().unwrap_or_else(|e| e.into_inner());
    if log.len() < 4096 {
        log.push(CompileTime { name, ms, worker });
    }
    v
}

/// Releases held `Priority::Background` jobs in the global [`PipelinePool`].
pub fn release_background() {
    crate::pipeline_pool::global_pool().release_background();
}

/// Waits until every queued and running compile in the global pool finishes.
pub fn settle_pipelines() {
    crate::pipeline_pool::global_pool().settle();
}

/// One lazy/async entry in the pipeline cache, resolved at most once.
pub struct Deferred<T> {
    value: OnceCell<T>,
    ticket: OnceCell<PipelineTicket<T>>,
    make: Cell<Option<Make<T>>>,
    spare: Cell<bool>,
}

impl<T> Deferred<T> {
    fn with(make: Make<T>) -> Deferred<T> {
        Deferred {
            value: OnceCell::new(),
            ticket: OnceCell::new(),
            make: Cell::new(Some(make)),
            spare: Cell::new(false),
        }
    }

    pub fn anywhere<F: Maker<T> + AnywhereOnce + 'static>(make: F) -> Deferred<T> {
        let asker = std::any::type_name::<F>();
        #[cfg(not(target_arch = "wasm32"))]
        return Deferred::with(Make::Anywhere(Box::new(move || logged(asker, make))));
        #[cfg(target_arch = "wasm32")]
        Deferred::with(Make::Anywhere((
            std::rc::Rc::new(move || logged(asker, &make)),
            asker,
        )))
    }

    /// Wraps an already-submitted [`PipelineTicket`] directly.
    pub fn from_ticket(ticket: PipelineTicket<T>) -> Deferred<T> {
        Deferred::with(Make::Ticket(ticket))
    }

    /// Whether it was only ever asked for at [`Priority::Spare`].
    pub fn spare(&self) -> bool {
        self.spare.get()
    }

    pub fn asked(&self) -> bool {
        if self.value.get().is_some() || self.ticket.get().is_some() {
            return true;
        }
        let make = self.make.take();
        #[cfg(not(target_arch = "wasm32"))]
        let asked = matches!(make, Some(Make::Ticket(_) | Make::Once(_)));
        #[cfg(target_arch = "wasm32")]
        let asked = matches!(make, Some(Make::Ticket(_)));
        self.make.set(make);
        asked
    }
}

impl Deferred<wgpu::RenderPipeline> {
    /// Creates a deferred render pipeline whose [`OwnedRenderPipelineDesc`] is
    /// constructed lazily on first `start_at`/`wait` (preserving lazy WGSL
    /// parsing) and compiled directly via [`PipelinePool`] (native worker pool
    /// / Web direct async).
    pub fn from_render_desc_lazy<
        F: FnOnce() -> OwnedRenderPipelineDesc + AnywhereOnce + 'static,
    >(
        device: &wgpu::Device,
        make: F,
    ) -> Deferred<wgpu::RenderPipeline> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let device = device.clone();
            Deferred::with(Make::Submit(Box::new(move |priority| match priority {
                Some(p) => SubmitResult::Ticket(
                    crate::pipeline_pool::global_pool().submit_render_lazy(&device, p, make),
                ),
                None => SubmitResult::Ready(made_here(move || make().compile_sync(&device))),
            })))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let device = device.clone();
            Deferred::with(Make::Submit(Box::new(move |priority| {
                let desc = make();
                match priority {
                    Some(p) => SubmitResult::Ticket(
                        crate::pipeline_pool::global_pool().submit_render(&device, desc, p),
                    ),
                    None => SubmitResult::Ready(crate::pipeline_pool::web::compile_render_sync(
                        &device, desc,
                    )),
                }
            })))
        }
    }

    /// Creates a deferred render pipeline compiled directly via
    /// [`OwnedRenderPipelineDesc`] (native worker pool / Web direct async).
    pub fn from_render_desc(
        device: &wgpu::Device,
        desc: OwnedRenderPipelineDesc,
    ) -> Deferred<wgpu::RenderPipeline> {
        Deferred::from_render_desc_lazy(device, move || desc)
    }
}

impl Deferred<wgpu::ComputePipeline> {
    /// Creates a deferred compute pipeline whose [`OwnedComputePipelineDesc`] is
    /// constructed lazily on first `start_at`/`wait` and compiled directly via
    /// [`PipelinePool`] (native worker pool / Web direct async).
    pub fn from_compute_desc_lazy<
        F: FnOnce() -> OwnedComputePipelineDesc + AnywhereOnce + 'static,
    >(
        device: &wgpu::Device,
        make: F,
    ) -> Deferred<wgpu::ComputePipeline> {
        #[cfg(not(target_arch = "wasm32"))]
        {
            let device = device.clone();
            Deferred::with(Make::Submit(Box::new(move |priority| match priority {
                Some(p) => SubmitResult::Ticket(
                    crate::pipeline_pool::global_pool().submit_compute_lazy(&device, p, make),
                ),
                None => SubmitResult::Ready(made_here(move || make().compile_sync(&device))),
            })))
        }
        #[cfg(target_arch = "wasm32")]
        {
            let device = device.clone();
            Deferred::with(Make::Submit(Box::new(move |priority| {
                let desc = make();
                match priority {
                    Some(p) => SubmitResult::Ticket(
                        crate::pipeline_pool::global_pool().submit_compute(&device, desc, p),
                    ),
                    None => SubmitResult::Ready(crate::pipeline_pool::web::compile_compute_sync(
                        &device, desc,
                    )),
                }
            })))
        }
    }

    /// Creates a deferred compute pipeline compiled directly via
    /// [`OwnedComputePipelineDesc`] (native worker pool / Web direct async).
    pub fn from_compute_desc(
        device: &wgpu::Device,
        desc: OwnedComputePipelineDesc,
    ) -> Deferred<wgpu::ComputePipeline> {
        Deferred::from_compute_desc_lazy(device, move || desc)
    }
}

impl<T: AnywhereOnce + 'static> Deferred<T> {
    pub fn start_at(&self, priority: Priority) {
        if self.value.get().is_some() || frame(|f| f.unstarted) {
            return;
        }
        let spare = priority == Priority::Spare;
        self.spare.set(spare && (self.spare() || !self.asked()));
        if let Some(ticket) = self.ticket.get() {
            if priority == Priority::Frame {
                ticket.promote();
            }
            return;
        }
        match self.make.take() {
            Some(Make::Ticket(ticket)) => {
                if priority == Priority::Frame {
                    ticket.promote();
                }
                let _ = self.ticket.set(ticket);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Some(Make::Anywhere(make)) => {
                let once = crate::pipeline_pool::global_pool().submit_once(priority, make);
                self.make.set(Some(Make::Once(once)));
            }
            #[cfg(not(target_arch = "wasm32"))]
            Some(Make::Once(once)) => {
                if priority == Priority::Frame {
                    once.promote();
                }
                self.make.set(Some(Make::Once(once)));
            }
            #[cfg(target_arch = "wasm32")]
            Some(Make::Anywhere((make, asker))) => {
                let ticket = crate::pipeline_pool::web::submit(asker.to_string(), priority, make);
                if ticket.try_get().is_some() {
                    MADE_HERE.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                }
                let _ = self.ticket.set(ticket);
            }
            Some(Make::Submit(submit)) => match submit(Some(priority)) {
                SubmitResult::Ticket(ticket) => {
                    let _ = self.ticket.set(ticket);
                }
                SubmitResult::Ready(value) => {
                    let _ = self.value.set(value);
                }
            },
            None => {}
        }
    }

    pub fn poll(&self) -> Option<&T> {
        if let Some(v) = self.value.get() {
            return Some(v);
        }
        if let Some(ticket) = self.ticket.get() {
            return ticket.try_get();
        }
        match self.make.take() {
            Some(Make::Ticket(ticket)) => {
                let _ = self.ticket.set(ticket);
                return self.ticket.get().and_then(PipelineTicket::try_get);
            }
            #[cfg(not(target_arch = "wasm32"))]
            Some(Make::Once(mut once)) => {
                if let Some(v) = once.try_take() {
                    let _ = self.value.set(v);
                    return self.value.get();
                }
                self.make.set(Some(Make::Once(once)));
            }
            other => self.make.set(other),
        }
        None
    }

    pub fn wait(&self) -> &T {
        if let Some(v) = self.value.get() {
            return v;
        }
        if let Some(ticket) = self.ticket.get() {
            return ticket.wait();
        }
        match self.make.take() {
            Some(Make::Ticket(ticket)) => {
                let _ = self.ticket.set(ticket);
                self.ticket.get().expect("ticket set").wait()
            }
            #[cfg(not(target_arch = "wasm32"))]
            Some(Make::Once(once)) => self.value.get_or_init(|| once.wait_take()),
            #[cfg(not(target_arch = "wasm32"))]
            Some(Make::Anywhere(make)) => self.value.get_or_init(|| made_here(make)),
            #[cfg(target_arch = "wasm32")]
            Some(Make::Anywhere((make, _))) => self.value.get_or_init(|| made_here(|| make())),
            Some(Make::Submit(submit)) => match submit(None) {
                SubmitResult::Ready(value) => self.value.get_or_init(|| value),
                SubmitResult::Ticket(ticket) => {
                    let _ = self.ticket.set(ticket);
                    self.ticket.get().expect("ticket set").wait()
                }
            },
            None => self
                .value
                .get()
                .or_else(|| self.ticket.get().map(PipelineTicket::wait))
                .expect("deferred entry initialized"),
        }
    }

    pub fn get(&self) -> Option<&T> {
        if !skips() {
            return Some(self.wait());
        }
        self.start_at(Priority::Frame);
        let value = self.poll();
        if value.is_none() {
            skipped();
        }
        value
    }

    /// Asks for it at frame priority and answers whether it is made, without waiting.
    pub fn ahead(&self) -> bool {
        self.start_at(Priority::Frame);
        self.poll().is_some()
    }

    pub fn ready(&self) -> Option<&T> {
        if waits() {
            return Some(self.wait());
        }
        self.start_at(Priority::Frame);
        let value = self.poll();
        if value.is_none() {
            skipped();
        }
        value
    }
}

/// Something a frame can ask for ahead of the pass that uses it.
pub trait Start {
    fn start(&self);
}

impl<T: AnywhereOnce + 'static> Start for Deferred<T> {
    fn start(&self) {
        self.start_at(Priority::Frame);
    }
}

pub fn start_all(items: &[&dyn Start]) {
    for item in items {
        item.start();
    }
}

/// An entry per sample count (1x, MSAA, or 1x + extra reactive target).
pub struct Sampled<T> {
    samples: Cell<u32>,
    cells: Box<[[OnceCell<Deferred<T>>; 3]]>,
    variant: Cell<usize>,
    /// Its variants are sets of what they draw, one to a bit
    /// ([`Self::of_sets`]).
    sets: bool,
    make: SampledMake<T>,
}

pub const EXTRA_TARGET: u32 = 1 << 16;

enum SampledMake<T> {
    #[cfg(target_arch = "wasm32")]
    Anywhere(std::rc::Rc<dyn Fn(u32, usize) -> T>, &'static str),
    #[cfg(not(target_arch = "wasm32"))]
    Anywhere(Arc<dyn Fn(u32, usize) -> T + Send + Sync>, &'static str),
    #[cfg(not(target_arch = "wasm32"))]
    Deferred(Arc<dyn Fn(u32, usize) -> Deferred<T> + Send + Sync>),
    #[cfg(target_arch = "wasm32")]
    Deferred(std::rc::Rc<dyn Fn(u32, usize) -> Deferred<T>>),
}

impl<T: AnywhereOnce + 'static> Sampled<T> {
    pub fn anywhere<F: Fn(u32) -> T + Anywhere + 'static>(samples: u32, make: F) -> Sampled<T> {
        Sampled::variants(samples, 1, move |samples, _| make(samples))
    }

    pub fn variants<F: Fn(u32, usize) -> T + Anywhere + 'static>(
        samples: u32,
        variants: usize,
        make: F,
    ) -> Self {
        let asker = std::any::type_name::<F>();
        #[cfg(not(target_arch = "wasm32"))]
        let make = SampledMake::Anywhere(Arc::new(make), asker);
        #[cfg(target_arch = "wasm32")]
        let make = SampledMake::Anywhere(std::rc::Rc::new(make), asker);
        Self::with(samples, variants, make)
    }

    pub fn set_variant(&self, variant: usize) {
        self.variant.set(variant);
    }

    fn with(samples: u32, variants: usize, make: SampledMake<T>) -> Sampled<T> {
        Sampled {
            samples: Cell::new(samples),
            cells: (0..variants).map(|_| Default::default()).collect(),
            variant: Cell::new(0),
            sets: false,
            make,
        }
    }

    pub fn cell(&self) -> &Deferred<T> {
        self.variant_cell(self.variant.get())
    }

    /// At the current sample count, without changing the draw selection.
    pub fn variant_cell(&self, variant: usize) -> &Deferred<T> {
        let samples = self.samples.get();
        self.cell_at(samples, (samples > 1) as usize, variant)
    }

    /// Single-sampled target, independent of the main camera's MSAA.
    pub fn single(&self) -> &Deferred<T> {
        self.cell_at(1, 0, self.variant.get())
    }

    pub fn extra(&self) -> &Deferred<T> {
        self.cell_at(1 | EXTRA_TARGET, 2, self.variant.get())
    }

    fn cell_at(&self, samples: u32, slot: usize, variant: usize) -> &Deferred<T> {
        self.cells[variant][slot].get_or_init(|| match &self.make {
            SampledMake::Anywhere(make, asker) => {
                let (make, asker) = (make.clone(), *asker);
                let make = move || logged(asker, || make(samples, variant));
                #[cfg(not(target_arch = "wasm32"))]
                return Deferred::with(Make::Anywhere(Box::new(make)));
                #[cfg(target_arch = "wasm32")]
                Deferred::with(Make::Anywhere((std::rc::Rc::new(make), asker)))
            }
            SampledMake::Deferred(make) => make(samples, variant),
        })
    }

    pub fn start_at(&self, priority: Priority) {
        self.cell().start_at(priority);
    }

    pub fn poll(&self) -> Option<&T> {
        self.cell().poll()
    }

    pub fn get(&self) -> Option<&T> {
        let samples = self.samples.get();
        self.drawn(samples, (samples > 1) as usize).0.get()
    }

    /// Makes each variant's number the set of what it draws, one thing to a
    /// bit, where one switched off elsewhere draws nothing: until the one
    /// asked for is made, a frame that does not wait draws with one that is
    /// and has all of it, or else with one that leaves something out.
    pub fn of_sets(mut self) -> Self {
        self.sets = true;
        self
    }

    /// [`Self::single`] as a frame draws it now, and whether it leaves
    /// nothing out ([`Self::of_sets`]).
    pub fn single_drawn(&self) -> Option<(&T, bool)> {
        let (cell, whole) = self.drawn(1, 0);
        Some((cell.ready()?, whole))
    }

    /// What [`Self::get`] draws with where it is made; no draw counts as
    /// skipped where it is not.
    pub fn made(&self) -> Option<&T> {
        let samples = self.samples.get();
        self.drawn(samples, (samples > 1) as usize).0.poll()
    }

    fn drawn(&self, samples: u32, slot: usize) -> (&Deferred<T>, bool) {
        let set = self.variant.get();
        let asked = self.cell_at(samples, slot, set);
        if !self.sets || waits() || asked.ahead() {
            return (asked, true);
        }
        let made = |whole: bool| {
            (0..self.cells.len())
                .filter(|v| (v & set == set) == whole)
                .find_map(|v| self.cells[v][slot].get().filter(|d| d.poll().is_some()))
                .map(|d| (d, whole))
        };
        made(true).or_else(|| made(false)).unwrap_or((asked, true))
    }

    pub fn set_samples(&self, samples: u32) {
        self.samples.set(samples);
    }

    pub fn samples(&self) -> u32 {
        self.samples.get()
    }
}

impl Sampled<wgpu::RenderPipeline> {
    /// Creates a sampled render pipeline whose [`OwnedRenderPipelineDesc`] is
    /// constructed lazily per `(samples, variant)` cell and compiled directly
    /// via [`PipelinePool`] (native worker pool / Web direct async).
    pub fn from_render_desc<F: Fn(u32, usize) -> OwnedRenderPipelineDesc + Anywhere + 'static>(
        device: &wgpu::Device,
        samples: u32,
        variants: usize,
        make: F,
    ) -> Sampled<wgpu::RenderPipeline> {
        let device = device.clone();
        #[cfg(not(target_arch = "wasm32"))]
        let make = {
            let make = Arc::new(make);
            SampledMake::Deferred(Arc::new(move |samples, variant| {
                let make = Arc::clone(&make);
                Deferred::from_render_desc_lazy(&device, move || make(samples, variant))
            }))
        };
        #[cfg(target_arch = "wasm32")]
        let make = {
            let make = std::rc::Rc::new(make);
            SampledMake::Deferred(std::rc::Rc::new(move |samples, variant| {
                let make = std::rc::Rc::clone(&make);
                Deferred::from_render_desc_lazy(&device, move || make(samples, variant))
            }))
        };
        Sampled::with(samples, variants, make)
    }
}

impl<T: AnywhereOnce + 'static> Start for Sampled<T> {
    fn start(&self) {
        self.start_at(Priority::Frame);
    }
}

#[test]
fn staged_retry_keeps_the_parent_frames_own_misses() {
    let frame = FramePolicy::open(false);
    skip();
    {
        let _target = Skipping::staged();
        assert!(skips());
        skip();
        assert_eq!(skipped_now(), 2);
    }
    assert!(!skips());
    drop(frame);
    assert_eq!(frame_skipped(), 1);
}
