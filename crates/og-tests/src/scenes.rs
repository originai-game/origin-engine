//! Builders the scenes share: grounds and the dim scene (`geometry`),
//! glTF models (`models`), sprite textures (`sprites`) and the test font
//! (`text`).

use crate::stage::assets::asset;
use glam::{Mat4, Vec3};
use og_render::gltf::{GltfModel, load_glb};
use og_render::{
    Background, Camera, ColorSpace, DirectionalLight, Environment, Material, Mips, ProceduralSky,
    RenderScene, Text, TextureData, shapes,
};

mod geometry;
mod models;
mod sprites;
mod text;

pub use geometry::*;
pub(crate) use models::*;
pub(crate) use sprites::*;
pub use text::*;
