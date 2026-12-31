#![feature(custom_test_frameworks, test)]
#![test_runner(gpu_tests::run)]
// The tests drive wgpu themselves: only the renderer counts its traffic
// (og-render clippy.toml, gpu/traffic.rs).
#![allow(clippy::disallowed_methods)]
use og_render::wgpu as gpu_wgpu;
#[path = "../../../../tests/gpu.rs"]
mod gpu_tests;

#[path = "../capture.rs"]
mod capture;
#[path = "../cookies.rs"]
mod cookies;
#[path = "../diffusion.rs"]
mod diffusion;
#[path = "../fluid_over_water.rs"]
mod fluid_over_water;
#[path = "../garment.rs"]
mod garment;
#[path = "../hairs.rs"]
mod hairs;
#[path = "../house_front.rs"]
mod house_front;
#[path = "../impostor.rs"]
mod impostor;
#[path = "../lighting_cache.rs"]
mod lighting_cache;
#[path = "../mesh_snow.rs"]
mod mesh_snow;
#[path = "../meshlet.rs"]
mod meshlet;
#[cfg(not(target_arch = "wasm32"))]
#[path = "../paced_uploads.rs"]
mod paced_uploads;
#[cfg(not(target_arch = "wasm32"))]
#[path = "../pipelined.rs"]
mod pipelined;
#[path = "../pit_light.rs"]
mod pit_light;
#[path = "../pixel.rs"]
mod pixel;
#[path = "../puffs.rs"]
mod puffs;
#[path = "../reflection_history.rs"]
mod reflection_history;
#[path = "../scattered_sun.rs"]
mod scattered_sun;
#[path = "../shader_loops.rs"]
mod shader_loops;
#[path = "../shaders.rs"]
mod shaders;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
#[path = "../shared_frames.rs"]
mod shared_frames;
#[path = "../skinning.rs"]
mod skinning;
#[path = "../sprite_hooks.rs"]
mod sprite_hooks;
#[path = "../structure.rs"]
mod structure;
#[path = "../surface.rs"]
mod surface;
#[path = "../terrain.rs"]
mod terrain;
#[path = "../tier.rs"]
mod tier;
#[path = "../tone_curves.rs"]
mod tone_curves;
#[path = "../ui_paint.rs"]
mod ui_paint;
#[path = "../ui_text.rs"]
mod ui_text;
#[path = "../volumetric.rs"]
mod volumetric;
#[path = "../warm.rs"]
mod warm;
#[path = "../water_light.rs"]
mod water_light;
#[path = "../wgsl_rules.rs"]
mod wgsl_rules;
