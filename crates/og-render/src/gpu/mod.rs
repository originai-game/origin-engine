//! The device and what lives on it: capabilities, targets, textures, the pipeline cache, objects made on first use.

pub(crate) mod bind_cache;
pub(crate) mod buffers;
pub(crate) mod bundle;
pub mod caps;
pub(crate) mod copy;
pub(crate) use og_gpu::data_texture;
pub(crate) mod deferred;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod headless;
pub(crate) mod indirect_own;
pub(crate) mod layout;
pub(crate) mod mips;
pub(crate) use og_gpu::pipeline_cache;
pub(crate) mod ranges;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub mod shared_frames;
#[cfg(not(target_arch = "wasm32"))]
pub(crate) mod splash;
pub(crate) mod targets;
pub(crate) mod texture;
pub(crate) mod texture_array;
pub use og_gpu::traffic;
pub(crate) mod upload_budget;
pub(crate) mod video;

pub use og_gpu::compat_wgsl;
pub(crate) use og_gpu::shader_module;
