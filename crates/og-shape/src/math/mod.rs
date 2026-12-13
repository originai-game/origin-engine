//! Foundations of the og-shape kernel.
//!
//! Everything here exists so that the rest of the kernel gives the same
//! bytes on x86-64, aarch64 and wasm32 (`AGENTS.md`):
//!
//! - [`DVec3`] and `Frame`: f64 vectors and frames, scalar only.
//! - Every transcendental function comes from `og_core::math::double`, the
//!   engine's f64 maths (`+ - * /` and `sqrt` only).
//! - [`predicates`]: exact geometric sides (Shewchuk's predicates).
//! - `order`: total, sign-of-zero-insensitive ordering for canonical
//!   output.
//! - The one stable sort is `og_core::sort`, the engine's.
//!
//! The determinism lint (`clippy.toml`) forbids the `std` maths and the
//! hash containers these replace.

#[cfg(feature = "authoring")]
pub mod frame;
#[cfg(feature = "authoring")]
pub mod order;
pub mod predicates;

#[cfg(feature = "authoring")]
pub use frame::Frame;
pub use glam::{DVec2, DVec3};

/// Why a mesh cannot be put in canonical order.
#[cfg(feature = "authoring")]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HashError {
    /// A NaN reached the output.
    NaN,
}

#[cfg(feature = "authoring")]
impl core::fmt::Display for HashError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("NaN in mesh output")
    }
}

#[cfg(feature = "authoring")]
impl std::error::Error for HashError {}
