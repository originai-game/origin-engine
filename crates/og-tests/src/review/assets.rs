//! Cooked assets: glTF extensions and punctual lights, a keyed `.vox`
//! model. Native only: the cook makes their content.

#[cfg(not(target_arch = "wasm32"))]
use crate::registry::SceneDef;

#[cfg(not(target_arch = "wasm32"))]
mod extensions;
#[cfg(not(target_arch = "wasm32"))]
mod gltf;
#[cfg(not(target_arch = "wasm32"))]
mod lights;
#[cfg(not(target_arch = "wasm32"))]
mod vox;

#[cfg(not(target_arch = "wasm32"))]
pub const NATIVE: &[SceneDef] = &[
    SceneDef::new("assets-gltf-extensions", extensions::extensions),
    SceneDef::new("assets-gltf-lights", lights::lights),
    SceneDef::new("assets-vox", vox::vox),
];
