//! Lightweight scene descriptors shared between [`crate::model`] and the
//! offline modeling tools (`og-shape-tools`): materials, texture byte
//! containers, joints, animation clips, procedural surface definitions,
//! posed scene assembly, exact triangle-pair interference and UV measures.

pub mod export;
pub mod image;
pub mod interference;
pub mod surface;
pub mod uv;

pub use export::{
    Checked, Clip, ClipKey, ColorSpace, ExportError, Joint, JointKind, MAP_KINDS, METRES, Material,
    Metres, Mimic, Part, Placement, Rigid, Scene, check, check_joints, meshes, motions, posed,
    y_up,
};
pub use image::{ImageInfo, Texture};
pub use interference::{Interfering, interference};
pub use surface::{Layer, Pattern, Surface};
pub use uv::{UvMeasures, takes, tris_overlap_2d, uv_measures};
