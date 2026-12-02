//! Volumetric clouds.

use crate::registry::SceneDef;

pub const SCENES: &[SceneDef] = &[];

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[];
