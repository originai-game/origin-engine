//! What a frame draws of the scene: instances, culling, levels of detail, meshlets.

pub(crate) mod bounds;
pub(crate) mod cull_gpu;
pub(crate) mod cull_record;
pub(crate) mod instances;
pub mod lod;
pub(crate) mod meshlet_gpu;
pub(crate) mod models;
pub(crate) mod upload;
