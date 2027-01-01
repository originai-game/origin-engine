//! Native headless rendering: the executor path (lavapipe or a GPU). The
//! readback itself is [`Renderer::capture`], shared with the web.

use crate::{RenderDesc, RenderError, RenderScene, RenderTarget, Renderer, RgbaImage, Successor};

/// Renders one frame of `scene` offscreen and returns its RGBA8 pixels
/// (blocking; native only).
pub fn render_to_rgba(desc: &RenderDesc, scene: &RenderScene) -> Result<RgbaImage, RenderError> {
    let mut renderer = pollster::block_on(Renderer::new(desc))?;
    renderer.render(scene, &RenderTarget::Offscreen)?;
    renderer.read_offscreen()
}

impl Renderer {
    /// Creates a renderer, blocking on the adapter and device requests (native only).
    pub fn new_blocking(desc: &RenderDesc) -> Result<Renderer, RenderError> {
        pollster::block_on(Renderer::new(desc))
    }

    /// [`Renderer::restart`], blocking (native only).
    pub fn restart_blocking(self, desc: &RenderDesc) -> Result<Renderer, RenderError> {
        // Restart owns the previous renderer across adapter initialization.
        // Keep that large future off pollster's nested executor stack frames.
        pollster::block_on(Box::pin(self.restart(desc)))
    }

    /// [`Renderer::recreate`] headless, blocking: a renderer like this one
    /// on a new device (after [`Renderer::lost`]).
    pub fn recreate_blocking(&mut self) -> Result<Renderer, RenderError> {
        pollster::block_on(self.recreate(None))
    }

    /// Blocks until the GPU has finished every submitted frame.
    pub fn wait_idle(&self) -> Result<(), RenderError> {
        crate::traffic::poll(&self.device, wgpu::PollType::wait_indefinitely())
            .map(|_| ())
            .map_err(|e| RenderError::Readback(e.to_string()))
    }

    /// [`Renderer::capture`], blocking (native only).
    pub fn read_offscreen(&self) -> Result<RgbaImage, RenderError> {
        pollster::block_on(self.capture())
    }
}

impl Successor {
    /// [`Successor::make`] headless, blocking (native only).
    pub fn make_blocking(self) -> Result<Renderer, RenderError> {
        // As with restart, keep the renderer initialization future off
        // pollster's nested executor stack during device creation.
        pollster::block_on(Box::pin(self.make(None)))
    }
}
