//! Persistent native render-worker thread enabling deterministic 1-frame
//! simulation/rendering overlap (`tick(N+1)` || `render(N)`).
//!
//! `PipelinedRenderer` owns a [`Renderer`] in `Idle` state on the caller's
//! thread and moves `(Renderer, RenderScene)` to a lazily spawned `"og-render"`
//! worker thread only while a frame is in flight, moving both back on
//! [`PipelinedRenderer::finish_render`]. That preserves zero-copy `RenderScene`
//! identity (`scene.id()`), `KeptInstances`, and direct `&Renderer`/`&mut Renderer`
//! access whenever idle without `unsafe` or cloning the scene.

use super::*;
use std::sync::mpsc;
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
    scene: RenderScene,
    target: PipelinedTarget,
    post: Option<PostHook>,
}

struct Done {
    renderer: Box<Renderer>,
    scene: RenderScene,
    result: Result<FrameStats, RenderError>,
}

enum State {
    Idle(Box<Renderer>),
    Running,
    Empty,
}

/// Native off-thread render worker wrapping a single [`Renderer`].
pub struct PipelinedRenderer {
    state: State,
    tx: Option<mpsc::SyncSender<Job>>,
    rx: Option<mpsc::Receiver<Done>>,
    thread: Option<JoinHandle<()>>,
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
        }
    }

    /// Whether a frame is currently rendering on the worker thread.
    pub fn is_in_flight(&self) -> bool {
        matches!(self.state, State::Running)
    }

    /// Borrows the renderer when idle (`None` while a frame is in flight).
    pub fn as_ref(&self) -> Option<&Renderer> {
        match &self.state {
            State::Idle(r) => Some(r),
            State::Running | State::Empty => None,
        }
    }

    /// Mutably borrows the renderer when idle (`None` while a frame is in flight).
    pub fn as_mut(&mut self) -> Option<&mut Renderer> {
        match &mut self.state {
            State::Idle(r) => Some(r),
            State::Running | State::Empty => None,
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
                    let done = Done {
                        renderer: job.renderer,
                        scene: job.scene,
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
        let renderer = match std::mem::replace(&mut self.state, State::Running) {
            State::Idle(r) => r,
            State::Running => panic!("PipelinedRenderer::start_render called while in flight"),
            State::Empty => panic!("PipelinedRenderer has already been consumed"),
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

    /// Waits for an in-flight render to finish, restores the renderer to `Idle`,
    /// and returns `(scene, result)`. Returns `None` if no frame is in flight.
    pub fn finish_render(&mut self) -> Option<(RenderScene, Result<FrameStats, RenderError>)> {
        if !self.is_in_flight() {
            return None;
        }
        let done = self
            .rx
            .as_ref()
            .expect("worker running")
            .recv()
            .expect("og-render worker thread terminated unexpectedly");
        self.state = State::Idle(done.renderer);
        Some((done.scene, done.result))
    }

    /// Joins the worker thread (draining any in-flight frame first) and returns
    /// the wrapped [`Renderer`].
    pub fn into_inner(mut self) -> Renderer {
        let _ = self.finish_render();
        self.shutdown_worker();
        match std::mem::replace(&mut self.state, State::Empty) {
            State::Idle(r) => *r,
            State::Running | State::Empty => unreachable!("renderer drained before unwrap"),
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
            && let Some(rx) = &self.rx
            && let Ok(done) = rx.recv()
        {
            self.state = State::Idle(done.renderer);
        }
        self.shutdown_worker();
    }
}
