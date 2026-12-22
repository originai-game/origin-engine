//! Renderer implementation and GPU resources.

use super::*;

mod assets;
mod batches;
pub(crate) use batches::{InstanceRecords, Visibility};
mod buffers;
mod config;
pub(crate) mod history;
mod init;
mod mesh_snow;
pub(crate) mod phases;
#[cfg(not(target_arch = "wasm32"))]
mod pipelined;
mod pipelines;
#[cfg(not(target_arch = "wasm32"))]
pub use pipelined::{PipelinedRenderer, PipelinedTarget};
pub(crate) use pipelines::{LitPipelines, PrepassState};
mod presentation;
pub(crate) mod readback;
mod render;
pub(crate) use render::Particles;
pub use render::{MainSplitInputs, MainSplitPlan, MainTargetConfig};
mod resources;
pub(crate) use resources::{Lights, Shadows};
mod settings;
mod shader_source;
mod uploads;
pub(crate) mod world;
pub(crate) use buffers::*;
pub use config::*;
pub use history::Restored;
pub use init::request_adapter;
pub(crate) use pipelines::*;
pub(crate) use presentation::LostFlag;
pub use presentation::{GpuMemory, MAX_RENDER_SCALE, MIN_RENDER_SCALE, Successor};
pub(crate) use resources::*;
pub use shader_source::shader_sources;
pub(crate) use shader_source::*;

/// Immutable inputs of a submitted frame, available while a native
/// render worker owns the renderer. The size and colour space include
/// any change made just before dispatch.
#[derive(Clone, Copy)]
pub struct SubmittedFrame<'a> {
    pub scene: &'a RenderScene,
    pub size: (u32, u32),
    pub wide_gamut: bool,
    pub hdr: bool,
}
