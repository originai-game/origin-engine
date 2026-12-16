//! The pipeline cache is og-gpu's ([`og_gpu::deferred`]), at the path it
//! had here. What the renderer adds: its shader modules parsed on first use
//! with the optional features they declare, and what a warm-up asks for.

pub use og_gpu::deferred::*;
use std::ops::Deref;
use std::sync::{Arc, Mutex, OnceLock};

mod reachable;

/// A shader module parsed when the first pipeline that uses it is made,
/// on whichever thread that is ([`Deferred::anywhere`]).
pub(crate) struct ModuleCell {
    /// The optional features whose overrides its source declares.
    pub(crate) declared: crate::pipeline_features::Features,
    value: OnceLock<wgpu::ShaderModule>,
    make: Mutex<Option<MakeAnywhere<wgpu::ShaderModule>>>,
}

impl ModuleCell {
    /// The module, parsed now if it was not yet.
    pub(crate) fn get(&self) -> &wgpu::ShaderModule {
        self.value.get_or_init(|| {
            let make = self
                .make
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .take()
                .expect("a module is parsed once, by its first use");
            make()
        })
    }
}

impl Deref for ModuleCell {
    type Target = wgpu::ShaderModule;
    fn deref(&self) -> &wgpu::ShaderModule {
        self.get()
    }
}

/// A shader module parsed when the first pipeline that uses it is made.
pub(crate) type Module = Arc<ModuleCell>;

/// A WGSL module made on first use ([`Module`]).
pub(crate) fn module(device: &wgpu::Device, label: &'static str, source: String) -> Module {
    module_with(device, label, source, crate::shader)
}

/// [`module`] for a module in [`crate::UNBOUNDED_MODULES`].
pub(crate) fn unbounded_module(
    device: &wgpu::Device,
    label: &'static str,
    source: String,
) -> Module {
    module_with(device, label, source, crate::unbounded_shader)
}

// The web's wgpu objects are neither Send nor Sync; nothing there leaves
// the renderer's thread.
#[cfg_attr(target_arch = "wasm32", allow(clippy::arc_with_non_send_sync))]
fn module_with(
    device: &wgpu::Device,
    label: &'static str,
    source: String,
    make: fn(&wgpu::Device, &str, String) -> wgpu::ShaderModule,
) -> Module {
    let device = device.clone();
    Arc::new(ModuleCell {
        declared: crate::pipeline_features::Features::declared(&source),
        value: OnceLock::new(),
        make: Mutex::new(Some(Box::new(move || {
            let stripped = match reachable::helpers(&source) {
                std::borrow::Cow::Borrowed(_) => source,
                std::borrow::Cow::Owned(s) => s,
            };
            make(&device, label, stripped)
        }))),
    })
}

/// A shader module a deferred pipeline is made from: one already made, or a [`Module`].
pub(crate) trait AsModule {
    fn module(&self) -> &wgpu::ShaderModule;
}

impl AsModule for wgpu::ShaderModule {
    fn module(&self) -> &wgpu::ShaderModule {
        self
    }
}

impl AsModule for Module {
    fn module(&self) -> &wgpu::ShaderModule {
        self.get()
    }
}

/// Something [`Renderer::warm`](crate::Renderer::warm) can ask for ahead
/// of use.
pub(crate) trait Warm {
    /// Asks for it if it is not asked for yet; true when this call did.
    fn warm(&self) -> bool;
}

impl<T: AnywhereOnce + 'static> Warm for Deferred<T> {
    fn warm(&self) -> bool {
        if self.asked() {
            return false;
        }
        self.start();
        true
    }
}

impl<T: AnywhereOnce + 'static> Warm for Sampled<T> {
    fn warm(&self) -> bool {
        self.cell().warm()
    }
}

/// Asks for the first of `items` not asked for yet; false when all are.
pub(crate) fn warm_one(items: &[&dyn Warm]) -> bool {
    items.iter().any(|w| w.warm())
}
