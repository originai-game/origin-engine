//! Origin Engine's modeling kernel (og-shape): solids built from programs
//! and the tools that finish meshes from elsewhere, deterministic in f64
//! on every host (`math` states the rules).

#[cfg(feature = "authoring")]
pub mod bevel;
pub mod boolean;
#[cfg(feature = "authoring")]
pub mod edit;
pub mod generators;
pub mod math;
#[cfg(feature = "authoring")]
pub mod mesh;
#[cfg(feature = "authoring")]
pub mod model;
#[cfg(feature = "authoring")]
pub mod profile;
#[cfg(feature = "authoring")]
pub mod scene;
#[cfg(feature = "authoring")]
pub mod skin;
mod tessellate;
