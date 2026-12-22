//! One idle renderer per host thread. A lease returns only GPU resources;
//! the next run reconstructs all mutable renderer state before using them.

// napi registers the exports outside `cfg(test)` only.
#![cfg_attr(test, allow(dead_code))]

use napi_derive::napi;
use og_render::{PipelinedRenderer, RenderDesc, RenderError, Renderer};
use std::cell::{Cell, RefCell};
use std::ops::{Deref, DerefMut};

thread_local! {
    static ENABLED: Cell<bool> = const { Cell::new(false) };
    static CLEANUP: Cell<bool> = const { Cell::new(false) };
    static IDLE: RefCell<Option<Renderer>> = const { RefCell::new(None) };
}

#[napi(js_name = "og_node_resident")]
pub fn resident(env: napi::Env, enabled: bool) -> napi::Result<()> {
    if enabled && !CLEANUP.get() {
        env.add_env_cleanup_hook((), |_| {
            ENABLED.set(false);
            IDLE.with(|idle| idle.borrow_mut().take());
            CLEANUP.set(false);
        })?;
        CLEANUP.set(true);
    }
    ENABLED.set(enabled);
    if !enabled {
        IDLE.with(|idle| idle.borrow_mut().take());
    }
    Ok(())
}

pub(crate) struct Lease(Option<PipelinedRenderer>);

impl Lease {
    pub(crate) fn new(desc: &RenderDesc) -> Result<Self, RenderError> {
        let idle = ENABLED
            .get()
            .then(|| IDLE.with(|r| r.borrow_mut().take()))
            .flatten();
        match idle {
            Some(renderer) => renderer.restart_blocking(desc),
            None => Renderer::new_blocking(desc),
        }
        .map(|renderer| Self(Some(PipelinedRenderer::new(renderer))))
    }

    pub(crate) fn pipelined(&self) -> &PipelinedRenderer {
        self.0.as_ref().expect("live renderer lease")
    }

    pub(crate) fn pipelined_mut(&mut self) -> &mut PipelinedRenderer {
        self.0.as_mut().expect("live renderer lease")
    }
}

impl From<Renderer> for Lease {
    fn from(renderer: Renderer) -> Self {
        Self(Some(PipelinedRenderer::new(renderer)))
    }
}

impl Deref for Lease {
    type Target = Renderer;

    fn deref(&self) -> &Renderer {
        self.0
            .as_ref()
            .expect("live renderer lease")
            .as_ref()
            .expect("renderer idle when borrowed")
    }
}

impl DerefMut for Lease {
    fn deref_mut(&mut self) -> &mut Renderer {
        self.0
            .as_mut()
            .expect("live renderer lease")
            .as_mut()
            .expect("renderer idle when mutably borrowed")
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        if let Some(pipelined) = self.0.take() {
            let renderer = pipelined.into_inner();
            if ENABLED.try_with(Cell::get).unwrap_or(false) {
                let _ = IDLE.try_with(|idle| *idle.borrow_mut() = Some(renderer));
            }
        }
    }
}
