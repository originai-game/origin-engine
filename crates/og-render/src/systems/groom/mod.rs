//! Hair and fur (og.groom): guide curves grown on a triangle surface and
//! simulated each tick ([`solve`]), and the visible strands drawn around
//! them ([`strands`]). The guides are solved on the CPU, the same on every
//! host and with no renderer; only they, the scalp and the contacts go to
//! the GPU, which expands the strands towards the eye and keeps the last
//! frame's for motion vectors. Nothing is read back.

mod density;
mod grow;
mod skin;
mod solve;
pub(crate) mod strands;

pub(crate) use density::{CoatAt, boxed, keep_largest};
pub use grow::{GroomStyle, Scalp};
pub use skin::Apart;
pub use solve::{Groom, GroomForces};
pub use strands::StrandCoat;

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("strands", strands::WGSL.to_string());
    add("strands density", density::source());
    add("coat light", density::light_source());
}
