//! Persistent native render-worker thread enabling deterministic 1-frame
//! simulation/rendering overlap (`tick(N+1)` || `render(N)`).
//!
//! `PipelinedRenderer` owns a [`Renderer`] in `Idle` state on the caller's
//! thread and moves it to a lazily spawned `"og-render"` worker per frame.
//! During the draw both threads can read the scene via an `Arc`; the glyph
//! atlas in it, which the caller goes on filling, keeps what the frame reads
//! ([`og_draw::glyphs::Atlas::hold`]). The worker
//! drops its reference before signalling completion, so [`PipelinedRenderer::finish_render`]
//! recovers the original scene. That preserves zero-copy `RenderScene`
//! identity (`scene.id()`), `KeptInstances`, and direct `&Renderer`/`&mut Renderer`
//! access whenever idle without `unsafe` or cloning the scene.

use super::*;
use std::sync::{Arc, mpsc};
use std::thread::JoinHandle;

/// Target rendered by [`PipelinedRenderer::start_render`].
///
/// On macOS, `wgpu-hal` 31.0.1's `Surface::acquire_texture` (`metal/surface.rs`)
/// reads `[NSWindow occlusionState]` off-main-thread without `MainThreadMarker`
/// while holding `render_layer`, so `Surface` targets must stay on the main
/// thread on macOS. `Offscreen` (including `shared_frames` `IOSurface` export)
/// is safe on all native platforms.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PipelinedTarget {
    Offscreen,
    #[cfg(not(target_os = "macos"))]
    Surface,
}

type PostHook = Box<dyn FnOnce(&mut Renderer) + Send>;

struct Job {
    renderer: Box<Renderer>,
    scene: Arc<RenderScene>,
    target: PipelinedTarget,
    post: Option<PostHook>,
}

struct Done {
    renderer: Box<Renderer>,
    result: Result<FrameStats, RenderError>,
}

enum State {
    Idle(Box<Renderer>),
    Running {
        scene: Arc<RenderScene>,
        size: (u32, u32),
        wide_gamut: bool,
        hdr: bool,
    },
    Empty,
}

/// Native off-thread render worker wrapping a single [`Renderer`].
pub struct PipelinedRenderer {
    state: State,
    tx: Option<mpsc::SyncSender<Job>>,
    rx: Option<mpsc::Receiver<Done>>,
    thread: Option<JoinHandle<()>>,
    /// The frame in flight, once [`Self::drawn_within`] saw it drawn.
    drawn: Option<Done>,
}

fn hold_glyphs(scene: &RenderScene, drawing: bool) {
    let mut glyphs = scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
    glyphs.hold(drawing);
}

impl PipelinedRenderer {
    /// Wraps `renderer` without spawning the worker thread until the first
    /// [`Self::start_render`] call.
    pub fn new(renderer: Renderer) -> Self {
        Self {
            state: State::Idle(Box::new(renderer)),
            tx: None,
            rx: None,
            thread: None,
            drawn: None,
        }
    }

    /// Whether a frame is currently rendering on the worker thread.
    pub fn is_in_flight(&self) -> bool {
        matches!(self.state, State::Running { .. })
    }

    /// The caller may still read the submitted inputs, but cannot mutate
    /// them or borrow the renderer until the worker returns.
    pub fn submitted_frame(&self) -> Option<SubmittedFrame<'_>> {
        match &self.state {
            State::Running {
                scene,
                size,
                wide_gamut,
                hdr,
            } => Some(SubmittedFrame {
                scene,
                size: *size,
                wide_gamut: *wide_gamut,
                hdr: *hdr,
            }),
            _ => None,
        }
    }

    /// Borrows the renderer when idle (`None` while a frame is in flight).
    pub fn as_ref(&self) -> Option<&Renderer> {
        match &self.state {
            State::Idle(r) => Some(r),
            State::Running { .. } | State::Empty => None,
        }
    }

    /// Mutably borrows the renderer when idle (`None` while a frame is in flight).
    pub fn as_mut(&mut self) -> Option<&mut Renderer> {
        match &mut self.state {
            State::Idle(r) => Some(r),
            State::Running { .. } | State::Empty => None,
        }
    }

    fn ensure_worker(&mut self) {
        if self.thread.is_some() {
            return;
        }
        let (job_tx, job_rx) = mpsc::sync_channel::<Job>(1);
        let (done_tx, done_rx) = mpsc::sync_channel::<Done>(1);
        let handle = std::thread::Builder::new()
            .name("og-render".into())
            .spawn(move || {
                while let Ok(mut job) = job_rx.recv() {
                    let target = match job.target {
                        PipelinedTarget::Offscreen => RenderTarget::Offscreen,
                        #[cfg(not(target_os = "macos"))]
                        PipelinedTarget::Surface => RenderTarget::Surface,
                    };
                    let result = job.renderer.render(&job.scene, &target);
                    if result.is_ok()
                        && let Some(post) = job.post
                    {
                        post(&mut job.renderer);
                    }
                    // The completion message releases the caller to take
                    // unique ownership of the very same scene again.
                    drop(job.scene);
                    let done = Done {
                        renderer: job.renderer,
                        result,
                    };
                    if done_tx.send(done).is_err() {
                        break;
                    }
                }
            })
            .expect("spawn og-render worker thread");
        self.tx = Some(job_tx);
        self.rx = Some(done_rx);
        self.thread = Some(handle);
    }

    /// Submits `scene` to render asynchronously on the `"og-render"` worker
    /// thread. Panics if a frame is already in flight.
    pub fn start_render(&mut self, scene: RenderScene, target: PipelinedTarget) {
        self.start_render_with_post(scene, target, None);
    }

    /// Like [`Self::start_render`], running an optional `post` callback on the
    /// worker thread right after a successful render (e.g. `shared_frames`
    /// export).
    pub fn start_render_with_post(
        &mut self,
        scene: RenderScene,
        target: PipelinedTarget,
        post: Option<PostHook>,
    ) {
        self.ensure_worker();
        let State::Idle(r) = &self.state else {
            panic!("PipelinedRenderer::start_render called without an idle renderer");
        };
        hold_glyphs(&scene, true);
        let scene = Arc::new(scene);
        let running = State::Running {
            scene: scene.clone(),
            size: r.size(),
            wide_gamut: r.info().wide_gamut,
            hdr: r.info().hdr,
        };
        let State::Idle(renderer) = std::mem::replace(&mut self.state, running) else {
            unreachable!()
        };
        let tx = self.tx.as_ref().expect("worker started");
        tx.send(Job {
            renderer,
            scene,
            target,
            post,
        })
        .expect("og-render worker thread terminated unexpectedly");
    }

    /// Waits up to `limit` for an in-flight render, which [`Self::finish_render`]
    /// then answers at once. False when it is still drawn.
    pub fn drawn_within(&mut self, limit: std::time::Duration) -> bool {
        if self.is_in_flight() && self.drawn.is_none() {
            let rx = self.rx.as_ref().expect("worker running");
            self.drawn = rx.recv_timeout(limit).ok();
            return self.drawn.is_some();
        }
        true
    }

    fn receive(&mut self) -> Result<Done, mpsc::RecvError> {
        match self.drawn.take() {
            Some(done) => Ok(done),
            None => self.rx.as_ref().expect("worker running").recv(),
        }
    }

    /// Waits for an in-flight render to finish, restores the renderer to `Idle`,
    /// and returns `(scene, result)`. Returns `None` if no frame is in flight.
    pub fn finish_render(&mut self) -> Option<(RenderScene, Result<FrameStats, RenderError>)> {
        if !self.is_in_flight() {
            return None;
        }
        let done = self
            .receive()
            .expect("og-render worker thread terminated unexpectedly");
        let State::Running { scene, .. } =
            std::mem::replace(&mut self.state, State::Idle(done.renderer))
        else {
            unreachable!()
        };
        let scene = Arc::into_inner(scene).expect("worker released scene before completion");
        hold_glyphs(&scene, false);
        Some((scene, done.result))
    }

    /// Joins the worker thread (draining any in-flight frame first) and returns
    /// the wrapped [`Renderer`].
    pub fn into_inner(mut self) -> Renderer {
        let _ = self.finish_render();
        self.shutdown_worker();
        match std::mem::replace(&mut self.state, State::Empty) {
            State::Idle(r) => *r,
            State::Running { .. } | State::Empty => unreachable!("renderer drained before unwrap"),
        }
    }

    fn shutdown_worker(&mut self) {
        self.tx = None;
        self.rx = None;
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

impl Drop for PipelinedRenderer {
    fn drop(&mut self) {
        if self.is_in_flight()
            && let Ok(done) = self.receive()
        {
            self.state = State::Idle(done.renderer);
        }
        self.shutdown_worker();
    }
}
