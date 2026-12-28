//! The renderer's input: everything a frame needs, with no knowledge of the ECS.
//!
//! A [`RenderScene`] owns its resources (meshes, textures, materials) and hands
//! out handles for them; instances, the camera, the light and the environment
//! are plain public fields the caller rewrites every frame. Resources are
//! append-only: a handle stays valid for the scene's lifetime; materials,
//! unskinned meshes and textures can be replaced in place
//! ([`RenderScene::set_material`], [`RenderScene::set_mesh`],
//! [`RenderScene::set_texture`]).

pub(crate) mod effects;
mod environment;
mod flat;
mod groups;
mod recovery;
mod resources;
mod sprites;
mod store;
pub use environment::*;
pub use groups::*;
pub use resources::*;
pub use sprites::*;

use crate::effects::{
    AmbientOcclusion, CameraShake, ChromaticAberration, ColorGrading, ColorLut, Decal,
    DepthOfField, FilmGrain, Glow, Light2d, Lighting2d, MotionBlur, Occluder2d, Outline,
    ScreenFlash, SpriteFx, Vignette,
};
use crate::material::StandardMaterial;
use crate::particles::{EmitterHandle, ParticleEmitter, ParticleSystem};
use crate::ribbons::{Beam, Ribbon, Trail, TrailStyle, TrailStyleHandle};
use crate::skin::{JointPalette, MorphTargets, SkinData, SkinnedInstance};
use crate::texture::TextureUpload;
use glam::{Mat4, Vec3};
pub use og_render_data::scene::*;
use recovery::Texture;
pub(crate) use recovery::content_hash;
use std::sync::atomic::{AtomicU64, Ordering};

static NEXT_SCENE_ID: AtomicU64 = AtomicU64::new(1);

/// The in-place terrain edits a scene remembers per terrain
/// ([`RenderScene::edit_terrain`]); a renderer that missed more builds every
/// tile again.
pub const TERRAIN_EDIT_LOG: usize = 64;

/// The level of detail light meets of a mesh, whichever the camera draws.
#[derive(Clone, Copy, Debug)]
struct TracedLevel {
    /// The material the mesh's own level draws with.
    of: MaterialHandle,
    mesh: MeshHandle,
    material: MaterialHandle,
}

/// Everything one frame draws. See the module documentation.
#[derive(Debug)]
pub struct RenderScene {
    id: u64,
    meshes: Vec<MeshData>,
    /// Per mesh: how many times [`RenderScene::set_mesh`] replaced it.
    mesh_revisions: Vec<u64>,
    /// The revision each slot's mesh was added at: what holds an older one
    /// holds a mesh that was removed since.
    mesh_added: Vec<u64>,
    /// Per mesh: [`RenderScene::set_vertex_encoding`].
    mesh_encodings: Vec<VertexEncoding>,
    /// Per mesh: its levels cut into clusters ([`RenderScene::set_mesh_clusters`]).
    mesh_clusters: Vec<Option<std::sync::Arc<crate::meshlet::MeshClusters>>>,
    /// Per mesh: its foliage deformation ([`RenderScene::set_mesh_foliage`]).
    mesh_foliage: Vec<Option<std::sync::Arc<crate::meshlet::MeshFoliage>>>,
    /// Per mesh: what light meets in its place ([`RenderScene::set_mesh_levels`]).
    mesh_traced: Vec<Option<TracedLevel>>,
    /// Per mesh: [`RenderScene::join_mesh`].
    mesh_joins: Vec<bool>,
    /// Counts every change to `mesh_foliage`.
    foliage_serial: u64,
    /// Coarse simulation surfaces; never clustered, skinned or compact.
    pub(crate) mesh_surfaces: Vec<Option<crate::SimulationSurface>>,
    /// Per simulation surface: the GPU visual body it is ([`RenderScene::set_visual_body`]).
    pub(crate) mesh_visual: Vec<Option<std::sync::Arc<crate::VisualBody>>>,
    /// Per mesh: the coat drawn around its points ([`RenderScene::set_strands`]).
    pub(crate) mesh_strands: Vec<Option<crate::strands::StrandDraw>>,
    /// The 3D objects: mesh instances (layers, levels, previous transforms),
    /// skinned instances with their palettes, morphs and baked clips, crowds,
    /// deformed vertices, impostors, debris, and how meshes are drawn (meshlets,
    /// LOD bias and debug, visibility buffer, cloth subdivisions).
    pub objects: SceneObjects,
    textures: Vec<Texture>,
    /// Per texture: how many times [`RenderScene::set_texture`] replaced it.
    texture_revisions: Vec<u64>,
    /// Per texture: its slot's revision when it was added, past every one
    /// of the textures the slot held before.
    texture_added: Vec<u64>,
    /// What every material draws as.
    materials: Vec<StandardMaterial>,
    /// Per material: its shader and parameters.
    material_shaders: Vec<Option<(ShaderHandle, [[f32; 4]; crate::MAX_SHADER_PARAMS])>>,
    shaders: Vec<crate::MaterialShader>,
    material_revisions: Vec<u64>,
    /// Counts every change to a material, its revision or its shader's
    /// parameters: while it holds, the renderer skips its per-frame pass
    /// over the materials (engine s96).
    material_serial: u64,
    /// Counts every change [`RenderScene::meshlet_drawable`] can see: a
    /// mesh's slot or clusters (added in a reused slot, replaced, removed,
    /// clustered), and a material added, replaced or removed, given or
    /// losing its shader, or losing a texture it sampled; not a shader's
    /// parameters ([`RenderScene::meshlet_serial`]).
    drawable_serial: u64,
    /// Per material: the one it draws in the batches of
    /// ([`RenderScene::alias_material`]), with both revisions when the two
    /// last drew the same; it holds only while both are unchanged since.
    material_aliases: Vec<Option<(u32, u64, u64)>>,
    /// Per material: the copies aliased to it, so an edit of it checks
    /// them again.
    material_copies: Vec<Vec<u32>>,
    /// Per mesh: its skin, for meshes added with `add_skinned_mesh`.
    skins: Vec<Option<SkinData>>,
    /// Per mesh: its blendshape targets.
    morphs: Vec<Option<MorphTargets>>,
    emitters: Vec<ParticleEmitter>,
    /// Effect materials (`effect.rs`), by handle.
    effect_materials: Vec<crate::EffectMaterial>,
    luts: Vec<ColorLut>,
    /// Per LUT slot, bumped when it is filled again or emptied.
    lut_revisions: Vec<u64>,
    palettes: Vec<crate::Palette>,
    /// The colours the cook put the drawn conformed art on (every
    /// texture's own palette, `<id>#palette`), sorted and unique, and how
    /// many times the set grew: the frame quantiser keeps a pixel of one
    /// as drawn (`Scene::add_conformed_colors`).
    conformed: Vec<[u8; 3]>,
    conformed_revision: u64,
    /// Per palette, environment map and texture array: how many times its
    /// slot was refilled or emptied (the renderer uploads or frees it again).
    palette_revisions: Vec<u64>,
    environment_maps: Vec<crate::EnvironmentMapData>,
    environment_map_revisions: Vec<u64>,
    /// Per environment map: the equirectangular image the renderer bakes
    /// on the GPU (`add_environment_equirect`), or `None` for a prefiltered
    /// map.
    environment_equirects: Vec<Option<std::sync::Arc<crate::EnvironmentEquirect>>>,
    texture_arrays: Vec<crate::TextureArrayData>,
    texture_array_revisions: Vec<u64>,
    /// How each texture array is sampled by sprites (by array index).
    texture_array_filters: Vec<TextureFilter>,
    trail_styles: Vec<TrailStyle>,
    terrain_data: Vec<crate::ground::TerrainSource>,
    /// Per terrain: how many times [`RenderScene::set_terrain`] replaced it.
    terrain_revisions: Vec<u64>,
    /// Per terrain: the regions [`RenderScene::edit_terrain`] changed in
    /// place since it was last replaced whole, each with the revision it
    /// made (the latest [`TERRAIN_EDIT_LOG`]).
    terrain_edits: Vec<Vec<(u64, glam::Vec2, glam::Vec2)>>,
    /// Per terrain: what og.GlobalIllumination traces its field as, where it
    /// was handed over ([`RenderScene::trace_terrain`]).
    terrain_traced: Vec<Option<(u64, crate::TracedGround)>>,
    /// The frame's clock and view: its tick and rate, interpolation, the camera
    /// (its cut and layers), the viewport views, the world origin, the debug
    /// view, the quality, the camera shake and the CSS height.
    pub frame: SceneFrame,
    /// The 3D lighting: the sun and the local lights, their cookies, the
    /// baked light and the irradiance field's regions, the reflection probes
    /// and the environment.
    pub lighting: SceneLighting,
    /// The frame's look: its post effects and stylise, the custom post passes
    /// and their parameters, and the colour filter.
    pub look: SceneLook,
    /// The 2D scene: sprites and texts with their order, outlines, shadows,
    /// shading, layers, light masks and facing, tile layers, sprite arrays,
    /// sprite effects and meshes, the 2D lighting, lights and occluders, 2D
    /// water and metaballs.
    pub sprite: SceneSprites,
    /// The effects drawn among the scene: particles and their history, trails,
    /// ribbons and beams, effect meshes, lines and points (each with its
    /// layers), and the decals with their atlas.
    pub effects: SceneEffects,
    /// The 3D world's ground and waters: water, terrains and their stamps,
    /// scattered copies, grass, 3D fluids and the colliders they meet.
    pub world: SceneWorld,
    /// The overlay (its UI tree and canvases) and the UI's vector paths and
    /// materials.
    pub ui: SceneUi,
    /// The air and the weather: fog, volumetric fog, clouds, aurora, the eye's
    /// surface weather, the wind and what pushes the grass.
    pub atmosphere: SceneAtmosphere,
    /// How each texture is sampled by sprites, tiles and text (by texture index).
    texture_filters: Vec<TextureFilter>,
    /// Monotonic counter bumped whenever any texture filter changes.
    texture_filter_serial: u64,
    /// How each texture's texels turn upright (by texture index): its
    /// source's EXIF orientation, read by no pass yet.
    texture_orientations: Vec<og_draw::UiOrientation>,
    /// The size a streamed texture reports while it holds only its mip
    /// tail ([`RenderScene::set_texture_size`]): its whole chain's.
    texture_sizes: std::collections::HashMap<TextureHandle, (u32, u32)>,
    /// Each texture's normal map for 2D lighting (by texture index).
    texture_normals: Vec<Option<TextureHandle>>,
    /// The textures [`RenderScene::paletted_texture`] made, by (index
    /// texture, palette texture, row): the revisions of both it was made
    /// at, and the texture.
    paletted:
        std::collections::HashMap<(TextureHandle, TextureHandle, u32), (u64, u64, TextureHandle)>,
    /// Live slots and generations of the removable kinds.
    mesh_slots: Slots,
    texture_slots: Slots,
    /// Streamed video textures' newest pictures, by texture index: a serial
    /// (bumped by every write) and the planes ([`crate::video`]).
    pub(crate) stream_frames: std::collections::BTreeMap<usize, (u64, crate::video::StreamPlanes)>,
    pub(crate) stream_serial: u64,
    /// On the web: each stream texture's newest decoded VideoFrame, copied
    /// on the GPU (copyExternalImageToTexture) and closed before the next
    /// frame draws.
    #[cfg(target_arch = "wasm32")]
    pub(crate) stream_external:
        std::cell::RefCell<std::collections::BTreeMap<usize, wgpu::web_sys::VideoFrame>>,
    /// On the web: the stream textures whose frames are packed alpha
    /// ([`RenderScene::add_stream_texture`]), by texture index.
    #[cfg(target_arch = "wasm32")]
    pub(crate) stream_packed: std::collections::BTreeSet<usize>,
    material_slots: Slots,
    environment_map_slots: Slots,
    texture_array_slots: Slots,
    palette_slots: Slots,
    lut_slots: Slots,
}
