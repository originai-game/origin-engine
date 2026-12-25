//! Mesh forms and vertex-stage deformation: the compact encoding, skinning, foliage in the wind, lines, points, glTF import; and a crowd's impostor cards as the scatter renderer draws them.

pub(crate) mod allocator;
pub(crate) mod blocks;
pub(crate) mod compact;
pub(crate) mod crowd_card;
pub mod foliage;
#[cfg(feature = "gltf")]
pub mod gltf;
pub(crate) mod gpu;
pub(crate) mod history;
pub(crate) mod lines;
pub(crate) mod points;
pub(crate) mod pre_skin;
pub(crate) mod skin;
