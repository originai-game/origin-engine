//! Scene interchange and mesh processing: materials, textures, joints, clips,
//! export transforms and UV measures.

pub mod export;
pub mod image;
pub mod uv;

pub use export::{
    Checked, Clip, ClipKey, ColorSpace, ExportError, Joint, JointKind, MAP_KINDS, METRES, Material,
    Metres, Mimic, Part, Placement, Rigid, Scene, check, check_joints, meshes, motions, y_up,
};
pub use image::{ImageInfo, Texture};
pub use uv::{UvMeasures, takes, tris_overlap_2d, uv_measures};
