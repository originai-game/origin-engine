//! Reflections: screen-space reflections and reflection probes.

use crate::registry::{SceneDef, Tier, Variant};

#[cfg(not(target_arch = "wasm32"))]
mod outdoor;
#[cfg(not(target_arch = "wasm32"))]
mod probes;
mod ssr;
#[cfg(not(target_arch = "wasm32"))]
mod yard;

pub const SCENES: &[SceneDef] = &[SceneDef::new("reflect-ssr", ssr::reflect_ssr)
    .tiers(&[Tier::Compat])
    .variants(&[Variant::look("moving", ssr::moving)])];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("reflect-probes", probes::reflect_probes),
    SceneDef::new("reflect-probes-outdoor", outdoor::reflect_probes_outdoor),
    SceneDef::new("reflect-probes-yard", yard::reflect_probes_yard),
];
