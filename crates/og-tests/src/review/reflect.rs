//! Reflections: screen-space reflections and reflection probes.

use crate::registry::{SceneDef, Tier};

#[cfg(not(target_arch = "wasm32"))]
mod outdoor;
#[cfg(not(target_arch = "wasm32"))]
mod probes;
mod ssr;

pub const SCENES: &[SceneDef] =
    &[SceneDef::new("reflect-ssr", ssr::reflect_ssr).tiers(&[Tier::Compat])];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("reflect-probes", probes::reflect_probes),
    SceneDef::new("reflect-probes-outdoor", outdoor::reflect_probes_outdoor),
];
