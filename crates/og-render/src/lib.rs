//! Origin Engine renderer on the wgpu-flash fork:
//! `src/renderer/` schedules frames, `shaders/` holds the WGSL. Frames are
//! reviewed on a real GPU.
//!
//! A wgpu Forward+ renderer: PBR metallic-roughness, one directional light
//! with three cascaded shadow maps, up to 256 point and spot lights in view,
//! clustered (`clusters.rs`; up to eight of them shadowed, `shadows.rs`), split-sum image-based lighting generated from a procedural sky,
//! antialiasing (TAA by default, 4x MSAA or FXAA on request),
//! bloom, manual or metered exposure, ACES tonemapping, and a 2D batch of
//! sprites and MSDF text. It runs natively (Metal, Vulkan; headless for
//! executors) and in the browser (WebGPU) from the same code.
//!
//! The crate knows nothing about the ECS. Its whole input is a [`RenderScene`]:
//! resources with handles, instances and sprites submitted one by one, a
//! camera, lights and an environment. [`Renderer::render`] batches the
//! instances by (mesh, material) and the sprites by (layer, texture), and
//! reports [`FrameStats`].
//!
//! ```no_run
//! # fn main() -> Result<(), og_render::RenderError> {
//! use og_render::{shapes, Material, RenderDesc, RenderScene};
//! let mut scene = RenderScene::new();
//! let sphere = scene.add_mesh(shapes::sphere(16, 12));
//! let red = scene.add_material(Material { base_color: [0.8, 0.2, 0.1, 1.0], ..Default::default() });
//! scene.add_instance(sphere, red, glam::Mat4::IDENTITY);
//! # #[cfg(not(target_arch = "wasm32"))]
//! let frame = og_render::render_to_rgba(&RenderDesc::default(), &scene)?;
//! # Ok(()) }
//! ```

#![recursion_limit = "256"]

/// A file of `shaders/` as the renderer compiles it: the copy build.rs
/// wrote with its `//` comments removed (every token and line kept), so
/// the comments stay in the sources and out of the wasm.
macro_rules! wgsl {
    ($file:literal) => {
        include_str!(concat!(env!("OG_RENDER_SHADERS"), "/", $file))
    };
}

/// The files of a module that has no frame group, after the library every
/// shader may call ([`LIBRARY_WGSL`]), as one `const` text.
macro_rules! wgsl_library {
    ($($file:literal),+) => {
        concat!(wgsl!("hash.wgsl"), wgsl!("common.wgsl"), wgsl!("color.wgsl"), wgsl!("noise.wgsl"), $(wgsl!($file)),+)
    };
}

mod fields;
mod gpu;
pub mod graph;
mod media;
mod mesh;
mod renderer;
mod shader;
mod shading;
mod sprites;
mod systems;
mod visibility;
use gpu::buffers::{grow, grow_and_write};
#[doc(hidden)]
pub use gpu::compat_wgsl;
use gpu::copy::GpuCopy;
use gpu::indirect_own;
use gpu::layout::{sampler_entry, tex2d, texture_entry, uniform_entry};
use gpu::texture::{solid_texture, target_texture, texture_bytes, view_bytes};
pub use renderer::*;

pub use fields::trample;
pub use fields::wind_field;
pub use trample::GrassPusher;
pub use wind_field::{WindMotor, WindMotorKind};

use debug::capture;
use frame::auto_quality;
use media::aerial;
use media::atmosphere;
use media::aurora;
use media::clouds;
pub(crate) use mesh::allocator::{MeshAllocator, SlabId};
use mesh::compact;
use mesh::crowd_card;
pub(crate) use mesh::gpu::{
    FOLIAGE_LAYOUT, FoliageMesh, GpuMesh, LEAN_VERTEX_LAYOUT, POSITION_LAYOUT,
    POSITION_NORMAL_LAYOUT, POSITION_NORMAL_UV_LAYOUT, VERTEX_LAYOUT, vertices_with_tangents,
};
pub use og_draw::{ColorFilter, ColorVision, ColorVisionFilter, RangeLimit};
use og_render_data::custom;
use post::color_vision;
use shader::blue_noise;
use shading::area;
use shading::bindless;
use shading::brdf_table;
use shading::clusters;
use shading::decal_atlas;
use shading::decals;
use systems::crowd;
use systems::crowd::crowd_gpu;
use systems::crowd::crowd_impostor;
use systems::destruction::debris;
use visibility::cull_gpu;
pub use visibility::cull_record::{CullRecord, Culled};
pub mod debug;
pub use deferred::{
    CompileTime, frame_pipelines_pending, frame_skipped, log_compiles, pipeline_counts,
    set_compile_workers, settle_pipelines, take_compile_times,
};
#[cfg(target_arch = "wasm32")]
pub use deferred::{
    PipelineCompile, PipelineMode, PipelineStats, pipeline_compiles, pipeline_stats,
    set_pipeline_mode, warming,
};
use gpu::deferred;
pub use mesh::foliage;
pub(crate) use og_gpu::buffer_init;
use particles::effect;
use scene::effects;
use shading::environment;
use shading::field;
use shading::field_moments;
use systems::fluids::fluid3d;
mod frame;
use debug::id_pass;
pub use field::IrradianceRegion;
use frame::fx;
use frame::origin;
pub use frame::origin::OriginMemo;
use frame::quality;
pub use gi_probes::GlobalIllumination;
use gpu::mips;
use media::sky_capture;
use mesh::lines;
use og_render_data::hooks;
pub use og_render_data::meshlet;
pub use og_render_data::{crown, geometry};
pub use oit::{
    DEFAULT_TRANSPARENCY_LAYERS, MAX_TRANSPARENCY_LAYERS, Transparency, TransparencyCounts,
    weighted_order_bound, weighted_order_codes,
};
use post::display;
use post::glass;
pub use probe_content::{ProbeContent, ProbeRoom};
pub use probes::{
    CaptureView, MAX_REFLECTION_PROBES, PROBE_MAX_RESOLUTION, PROBE_MIN_RESOLUTION, ProbeCapture,
    ProbeMode, ReflectionProbe,
};
use shader::pipeline_features;
use shading::gi_probes;
use shading::gi_scene;
use shading::ground_heights;
use shading::ibl;
use shading::lightmap;
use shading::material;
use shading::oit;
use shading::probe_content;
use shading::probes;
use shading::reflection_atlas;
use shading::sky_sh;
use shading::ssgi;
use shading::ssr;
use sprites::light2d;
pub use ssr::ScreenSpaceReflections;
use systems::fluids::metaballs;
use systems::ui::overlay;
use visibility::instances;
pub use visibility::instances::mirrors;
pub use visibility::lod;
use visibility::meshlet_gpu;
pub mod particles;
use gpu::pipeline_cache;
/// The glyph atlas the paint arena's raster quads read.
pub use og_draw::glyphs;
pub use og_draw::kurbo;
/// og-ui's paint arena, drawn by the paint pass (`ui/paint.rs`).
pub use og_draw::paint;
use particles::particles_gpu;
pub use pipeline_cache::set_pipeline_cache_dir;
pub use pipeline_features::LitFeatures;
pub use systems::ui;
pub use ui::{
    UI_MATERIAL_PARAMS, UiBlend, UiBuiltin, UiFillRule, UiFilter, UiFilterComposite, UiFilterInput,
    UiFilterOp, UiFilterPrimitive, UiLight, UiMaterialHandle, UiMaterialShader, UiOrientation,
    UiPath, UiTransfer, example_ui_material, flatten_cubic, polylines, ui_material_module_source,
};

/// the bytes a display frame uploads at most before it defers
/// textures ([`DEFAULT_UPLOAD_BUDGET`] until a host sets another; 0: no
/// limit). The meshes, environment maps and texture arrays the frame
/// uploads count against it first. A texture past it is drawn from a 1x1
/// stand-in (mid grey and transparent for colour, a flat normal for a
/// two-channel map, white occlusion and roughness for another linear one)
/// and uploaded by a later frame, as a replaced texture is; a frame always
/// uploads at least one texture. Captures, scripted and recorded frames
/// upload every texture they draw.
static UPLOAD_BUDGET: std::sync::atomic::AtomicU64 =
    std::sync::atomic::AtomicU64::new(DEFAULT_UPLOAD_BUDGET);
/// The per-frame upload budget every host starts with: 16 MiB, a few
/// milliseconds of copies and mip generation on a desktop GPU.
pub const DEFAULT_UPLOAD_BUDGET: u64 = 16 * 1024 * 1024;
/// the textures still drawn from their stand-ins after the last frame.
static TEXTURES_DEFERRED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// the meshes still waiting for a later frame's upload.
static MESHES_DEFERRED: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
/// The revision a deferred texture's or mesh's slot holds: never a scene's.
pub(crate) const DEFERRED_REVISION: u64 = u64::MAX;

/// Set fork s63's per-frame upload budget in bytes (0: none).
pub fn set_upload_budget(bytes: u64) {
    UPLOAD_BUDGET.store(bytes, std::sync::atomic::Ordering::Relaxed);
}

/// the textures waiting for a later frame's upload.
pub fn textures_deferred() -> u32 {
    TEXTURES_DEFERRED.load(std::sync::atomic::Ordering::Relaxed)
}

/// the meshes waiting for a later frame's upload.
pub fn meshes_deferred() -> u32 {
    MESHES_DEFERRED.load(std::sync::atomic::Ordering::Relaxed)
}

/// the page covers the surface (a loading screen over the canvas),
/// so a frame to it prepares what it would draw (the scene's buffers and
/// texture uploads, the pipelines its batches need, the frame graph) and
/// encodes, submits and presents nothing.
static COVERED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Set fork s70's covered surface (the web host: while the page's loading
/// screen hides the canvas). Frames to an offscreen target or a view draw as
/// ever.
pub fn set_covered(on: bool) {
    COVERED.store(on, std::sync::atomic::Ordering::Relaxed);
}

/// The bytes a texture source uploads (a render target: none).
fn source_upload_bytes(source: &TextureSource) -> u64 {
    match source {
        TextureSource::Rgba(t) => t.rgba.len() as u64,
        TextureSource::Encoded(u) => u.levels.iter().map(|l| l.len() as u64).sum(),
        TextureSource::Target(_) => 0,
    }
}
use mesh::points;
use og_render_data::impostor;
use shading::physical;
use systems::cover::blades;
mod post;
use particles::ribbons;
use particles::ribbons_gpu;
use post::post_custom;
pub use post::sight::{FogOfWar, SightPlane};
use systems::cover::place as cover_place;
use systems::cover::scatter;
use systems::cover::scatter_cull;
pub use systems::cover::scatter_cull::{ScatterCounts, ScatterDrawn, ScatterList};
mod scene;
pub use caps::{Caps, Tier};
use fields::ground;
use fields::ground::terrain_tiles;
use fields::scene_colliders;
use fields::wind;
use frame::timing;
use frame::views;
pub use garment::{GarmentDeformation, GarmentTopology};
pub use gpu::caps;
use gpu::targets;
use gpu::texture;
use gpu::texture_array;
pub use gpu::traffic;
use gpu::video;
use media::froxel_light;
use media::sky::{sky_ground_source, sky_source};
use media::sky_clear;
use media::sky_model;
use media::sky_physical;
use media::volumetric;
use media::weather;
use mesh::skin;
pub use og_render_data::instances::InstanceSet;
pub use og_render_data::shapes;
pub use og_render_data::terrain::edit as terrain_edit;
use og_render_data::terrain_error;
pub use og_render_data::terrain_stamp;
pub use og_render_data::{Capability, Holds, Shading};
use particles::ribbons_gpu::ribbon_source;
use shader::shaders;
pub use shaders::{ShaderSource, UNBOUNDED_MODULES};
use shading::lit_prelude::fluid_shared_source;
use shading::shadow_atlas;
use shading::shadow_cache;
use shading::shadow_fit;
use shading::shadow_keep;
use shading::shadows;
use sprites::sprite_array;
use sprites::sprite_hooks;
use sprites::sprite_mesh;
use sprites::sprite_normals;
use sprites::sprite_skin;
use sprites::tiles_gpu;
pub use surface::SimulationSurface;
use systems::cover::scatter::{scatter_lit_source, scatter_shadow_source};
use systems::crowd::crowd_impostor::crowd_bake_source;
use systems::fluids::visual_fluid;
use systems::softbody::garment;
use systems::softbody::garment_gpu;
use systems::softbody::surface;
use systems::softbody::visual_sim;
use systems::stylise;
use systems::stylise::stylise_object;
use systems::terrain;
use systems::water;
use visibility::upload;
pub use visual_fluid::{VisualFluid, at_rest as visual_fluid_at_rest};
pub use visual_sim::{VisualBody, VisualCapsule, VisualGarment};

#[cfg(not(target_arch = "wasm32"))]
use gpu::headless;
#[cfg(any(target_os = "macos", target_os = "linux", windows))]
pub use gpu::shared_frames;
#[cfg(feature = "gltf")]
pub use mesh::gltf;

pub use area::{CookieLayers, LightCookie, MAX_COOKIE_LAYERS, RECT_SHADOW_FOV, cookie_layers};
pub use atmosphere::Fog;
pub use aurora::Aurora;
pub use auto_quality::{AutoQuality, AutoQualityBounds, FrameSample, Rung, step_preset};
pub use blades::{DistanceLod, Grass, GrassDraw};
pub use capture::{
    BACKLOG_TIMEOUT, CAPTURE_TIMEOUT, CaptureRequest, capture_timeouts, png, png_best,
};
pub use clouds::{CirrusForm, CirrusKind, CirrusLayer, CloudForm, CloudKind, CloudLayer, Clouds};
pub use clusters::{CLUSTER_GRID, MAX_CLUSTER_LIGHTS};
pub use custom::{FULL_SHADER_ENTRIES, example as example_full_shader};
pub use debris::{
    CHIP_VARIANTS, DEBRIS_POINTS, DEBRIS_SETTLE_TICKS, DebrisPiece, MAX_DEBRIS, chip,
};
pub use effect::{
    EFFECT_DRIVERS, EFFECT_PARAMS, EffectChannel, EffectMaterial, EffectMaterialHandle, EffectMesh,
    EffectRing, EffectTexture, EffectUv, EffectValue, Erosion, Flow, Fresnel, effect_cylinder,
    effect_ring,
};
pub use effects::*;
#[cfg(feature = "bake")]
pub use environment::bake;
pub use environment::{
    ENVIRONMENT_BLEND_STEPS, ENVIRONMENT_MAP_LEVELS, ENVIRONMENT_MAP_MAX_SIZE,
    ENVIRONMENT_MAP_MIN_SIZE, EnvironmentBlend, EnvironmentEquirect, EnvironmentMap,
    EnvironmentMapData, EnvironmentSun, EquirectIrradiance, face_direction, rgb9e5, rgb9e5_decode,
    sh9,
};
pub use fluid3d::Fluid3d;
pub use graph::{
    BarrierGuard, BarrierOp, BufferAccess, GraphBuffer, GraphError, GraphPlan, GraphTarget,
    PassBarriers, PassKey, PassKind, PreGraphPredicates, RenderGraph, TargetDesc,
    TransientLayoutKey,
};
#[cfg(not(target_arch = "wasm32"))]
pub use headless::render_to_rgba;
pub use hooks::{
    MAX_SHADER_PARAMS, MaterialShader, ParamKind, SHADER_HOOKS, ShaderMode, ShaderParam,
    lit_module_source, physical_module_source, shadow_module_source, sprite_module_source,
};
pub use id_pass::{
    AlphaCutoutMask, IdAlpha, IdCamera, IdFrame, IdObject, IdSources, id_pass_size,
    projection_name, render_ids, render_ids_from, view_id_cameras,
};
pub use impostor::{CardTrim, Impostor, ImpostorDraw, MAX_IMPOSTOR_GRID};
pub use lightmap::{
    BakedLighting, BakedMesh, IRRADIANCE_REGIONS, LightmapPage, LightmapPages, LightmapUvs,
    ProbeVolume,
};
pub use lines::{LineLayer, LineMode, Lines, wire_edges};
pub use material::{PhysicalExtensions, Side, StandardMaterial, UvTransform};
pub use metaballs::{FIELDS, MAX_FLUIDS, Metaballs};
pub use og_render_data::{
    ColorSource, FrameTelemetry, FrameTelemetryParams, FxBlend, FxLook, GpuTelemetryHeader,
    LookColorContext, LumaPercentiles, PassTimingFact,
};
pub use particles::{
    Attractor, MAX_ATTRACTORS, MAX_FIELD_CELLS, MAX_SPLINE_POINTS, VectorField, shape_points,
    spline_points,
};
pub use particles::{
    Burst, ChildParticles, CollisionTarget, ColorCurve, CpuParticles, Curve, EmitterHandle,
    EmitterShape, MAX_CURVE_KEYS, MAX_SUB_EMITTERS, ParticleAlign, ParticleClock,
    ParticleCollision, ParticleEmitter, ParticleEvent, ParticleEventKind, ParticleHistory,
    ParticleNoise, ParticleRender, ParticleSimulation, ParticleState, ParticleSystem, ParticleTick,
    ParticleTrail, SceneCollider, SheetMode, SimulationSpace, SpriteSheet, SubEmitter, SubTrigger,
    mesh_points,
};
pub use points::Points;
pub use post_custom::{MAX_CUSTOM_POSTS, PostHandle, PostShader, example_crt, post_module_source};
pub use quality::{QualityPreset, RenderQuality, ShadowFilter, TerrainQuality};
pub use ribbons::{
    Beam, MAX_TRAIL_POINTS, Ribbon, RibbonPoint, RibbonUv, Trail, TrailStyle, TrailStyleHandle,
};
pub use scatter::{ScatterClearing, ScatterContext, ScatterDraw, ScatterInstances};
pub use sprites::face_axes;
pub use systems::cover::budget::{SMALL_COPY, VegetationBudget};
pub use wind::{WIND_WAVELENGTH, Wind};
/// The octahedral impostors' frame layout, shared with the cook's bake.
pub mod impostors {
    pub use crate::impostor::{
        blend_frames, frame_basis, frame_direction, hemi_oct_decode, hemi_oct_encode,
    };
}
pub use crowd::{
    Crowd, CrowdFade, CrowdImpostor, CrowdMember, CrowdPart, MAX_CROWD_LEVELS, drawn_level,
    member_level,
};
pub use ground::{
    DEFAULT_HEIGHT_BLEND, DEFAULT_TERRAIN_BUDGET, GroundMoisture, MAX_TERRAIN_LAYERS,
    MAX_TERRAIN_LEVELS, Terrain, TerrainClipmap, TerrainControl, TerrainData, TerrainLayer,
    TerrainLevel, TerrainLod, TerrainSampler,
};
pub use scatter::TerrainScatter;
pub use scene::*;
pub use skin::{
    BakedClip, BakedPose, DeformedVertices, JointPalette, MAX_JOINTS, MAX_MORPH_TARGETS,
    MorphTargets, SkinData, SkinnedInstance, posed_position,
};
pub use sky_model::{
    BodyLight, MOON_SIZE, ProceduralSky, SUN_SIZE, SUN_WHITE, Sky, SkyBodies, moon_phase_light,
    sun_at_hour,
};
pub use sky_physical::{PhysicalAtmosphere, SUN_ILLUMINANCE};
pub use sprite_mesh::{SpriteInfluence, SpriteMesh, SpriteMeshVertex, SpriteSkin};
pub use stylise::{
    DEFAULT_CANVAS_WORLD_SCALE, DEFAULT_CHARACTER_DETAIL, DEFAULT_PAINT_DETAIL,
    DEFAULT_TOON_SOFTNESS, DEFAULT_WIREFRAME_ANGLE, DepthBands, DitherPattern, Halftone,
    HalftoneMode, HalftoneRegion, Hatching, Ink, MAX_PALETTE_COLORS, MAX_WASH_DILUTION,
    MaterialStyle, MaterialSurface, OutlinePlace, Paint, Palette, PaletteHandle, PixelFit,
    PixelScale, PosterizeMode, Quantize, Retro3d, STYLISE_DRAWN, Stylise, StyliseSpace, Watercolor,
};
pub use systems::cover::limits::{CoverLimit, CoverRef};
pub use targets::{RenderTargetDesc, RenderTargetHandle, TargetFormat, TargetKind, TargetTexture};
pub use terrain::TerrainStampDraw;
pub use terrain_tiles::{
    ControlPyramid, HeightPyramid, HoleCounts, MAX_TERRAIN_PYRAMID, MAX_TERRAIN_TILES,
    TERRAIN_TILE, TerrainLayout, TerrainTile, TerrainView, terrain_tiles_wanted,
};
pub use texture::{TextureCompression, TextureDesc, TextureFormat, TextureFormats, TextureUpload};
pub use texture_array::{TextureArrayData, TextureArrayHandle, TextureArrayInfo};
pub(crate) use timing::Encoder;
pub use timing::{GpuFrame, GpuPass, GpuUntimed, PassTiming, gpu_timing_absent};
pub use video::{FrameTexture, StreamPlanes};
pub use views::{MirrorQuad, View, ViewTarget};
pub use volumetric::{
    FOG_VOLUMES, FROXEL_SLICES, FROXEL_TILE, FogVolume, RAYMARCH_LIGHTS, RAYMARCH_STEPS,
    VolumetricMethod,
};
pub use water::{
    LakeForm, LakeOutline, RiverForm, SeaForm, WAKE_TICKS, Water2d, WaterBody, WaterCut, WaterForm,
    WaterHeights, WaterMedium, WaterOptics, WaterReflection, WaterShore, WaterWakes,
};
pub use weather::{
    Air as WeatherAir, BOLT_CORE, Deck as WeatherDeck, DrawnWeather, Fall as WeatherFall,
    Precipitation, SurfaceWeather, WeatherBody, WeatherFacts, WeatherForm, WeatherKind,
    WeatherLook, add_lightning, lightning_bolt, lightning_branches, lightning_flash, weather,
};
/// The wgpu this crate is built on, for hosts that create surfaces or pass views.
pub use wgpu;

use deferred::{AsModule, Deferred, Sampled};
use frame::{CASCADES, FrameGroupParts, Frustum};
use glam::{Mat4, Vec2, Vec3};
use material::MaterialUniform;
use post::FramePass;
use shadow_atlas::{
    SHADOW_FORMAT, ShadowAtlas, TileGpu, caster_cull, caster_depth, caster_fragment,
};
use shadow_fit::Cascade;
use sprites::{RunSource, SPRITE_LAYOUT, SPRITE_STRIDE};
use std::collections::HashMap;

/// The renderer. Create it once per output, call [`Renderer::render`] per frame.
pub struct Renderer {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    info: RenderInfo,
    /// What it was made with, for [`Renderer::recreate`].
    desc: RenderDesc,
    /// The scene's size as a fraction of the output's
    /// ([`Renderer::set_render_scale`]).
    render_scale: f32,
    /// TAA resolves the scene drawn at the render scale up (or down) to
    /// the output (TAAU): its history and every pass after it are at the
    /// output's size, and no upscale pass runs.
    taau: bool,
    /// Set once the device is lost ([`Renderer::lost`]).
    lost: renderer::LostFlag,
    /// The size the scene is drawn at: the output's, or the stylisation's
    /// logical pixel grid ([`Stylise::pixel`](crate::Stylise::pixel)),
    /// scaled up to the output by the last post pass.
    width: u32,
    height: u32,
    /// The output's size (the offscreen target, the surface, the overlay).
    out_width: u32,
    out_height: u32,
    output_format: wgpu::TextureFormat,
    display: Option<display::Output>,
    /// The offscreen target's sRGB view format ([`linear_view_format`]).
    offscreen_linear: Option<wgpu::TextureFormat>,
    /// The offscreen target's plain view format ([`encoded_view_format`]).
    offscreen_encoded: Option<wgpu::TextureFormat>,
    surface: Option<(wgpu::Surface<'static>, wgpu::SurfaceConfiguration)>,
    /// Copy each presented surface frame into the offscreen target, so
    /// [`Renderer::begin_capture`] reads it ([`Renderer::set_keep_frame`]).
    keep_frame: bool,
    /// The last capture's buffer once read, for the next capture of its size.
    capture_spare: capture::Spare,
    /// Native offscreen draws have no surface to bound their frames in flight.
    #[cfg(not(target_arch = "wasm32"))]
    offscreen_submissions: std::collections::VecDeque<wgpu::SubmissionIndex>,
    /// The web's frames the GPU has not finished, oldest first
    /// ([`Renderer::frames_in_flight`]): a harness steps the canvas's
    /// frames faster than the display paces them, and the Worker cannot
    /// wait on the device.
    #[cfg(target_arch = "wasm32")]
    submitted: std::collections::VecDeque<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    samples: u32,
    persistent: post::Persistent,
    graph: post::FrameGraph,
    /// Measures each graph pass's encoding (`set_clock`); measurement only.
    clock: Option<fn() -> f64>,
    /// The frame's milliseconds blocked on the display's swapchain so far,
    /// with a clock (`FrameStats::present_wait_us`).
    surface_wait_ms: std::cell::Cell<f64>,
    /// The last frame's passes in execution order, each with the start and
    /// length of its encoding (`pass_timings`).
    pass_ms: Vec<PassTiming>,
    /// The last frame's CPU stages in order (`stage_timings`).
    stage_ms: Vec<PassTiming>,
    /// Each pass's GPU time where the device has timestamp queries and a
    /// clock is set (`timing.rs`, `gpu_timings`).
    gpu_timer: Option<timing::GpuTimer>,
    /// The instance records every pass that draws meshes reads: this
    /// frame's and the previous frame's, the skinned instances', the joint
    /// palette, the sway and the debris moved on the GPU.
    instances: renderer::InstanceRecords,
    /// The secondary cameras' GPU state (`views.rs`).
    views: views::Views,
    /// The custom post passes on the device (`post_custom.rs`).
    custom_posts: post_custom::CustomPosts,
    /// Visibility: where instances are culled, and the GPU culling, indirect
    /// draws and meshlets every view registers into.
    visibility: renderer::Visibility,
    /// The shadow passes' state: the cascade and local shadow arrays, their
    /// uniforms, pipelines and caches, the shelter map's key and the light
    /// cookies.
    shadows: renderer::Shadows,
    post: post::PostPasses,
    material_sampler: wgpu::Sampler,
    /// The anisotropy `material_sampler` filters with (the frame quality's,
    /// `RenderQuality::anisotropy`): another one makes it, and the
    /// materials' groups, again.
    material_anisotropy: u16,
    /// The sprites' resources: their samplers and layouts, pipelines (plain, additive, untonemapped, cover, glow, text), effects uniform and instance buffer, the white group, and the optional array, mesh, normal, hook and GPU tile renderers.
    sprite: renderer::SpriteState,
    /// The font atlases', the decal atlas's and the 2D lightmap's:
    /// trilinear, clamped, never anisotropic.
    trilinear_sampler: wgpu::Sampler,
    frame_layout: wgpu::BindGroupLayout,
    /// Resolves the main pass's depth for fog and water without MRT.
    view_depth: std::sync::OnceLock<water::UnderDepth>,
    /// The sky's resources: its layout, cloud noise, parameters, aurora map, its two pipelines (the sky cube's and the procedural look's) and the live sky's capture.
    sky: renderer::SkyState,
    material_layout: wgpu::BindGroupLayout,
    /// The frame's lighting every lit pass binds: the frame uniform, the light
    /// tables and clusters, the irradiance field, the IBL and environment, the
    /// decals, and the effect buffer and groups.
    lights: renderer::Lights,
    /// Volumetric fog (made on first use).
    volumetric: volumetric::Volumetric,
    /// The physical sky's air between the eye and the scene: its volume and
    /// passes (made on first use).
    aerial: aerial::Aerial,
    /// The planar reflections' per-slot buffers and clusters: their frame and effects uniforms, their light tables and the clusters the mirrored cameras build, and whether a missing planar slot was reported.
    reflections: renderer::ReflectionTargets,
    /// The lit passes' pipelines: the standard, lean and physical ones by key,
    /// their layouts and shader, the array maps' variants, and the features a
    /// scene used that the renderer was made without.
    lit: renderer::LitPipelines,
    /// The shadow pass's slot (group 0 of every caster's pipeline).
    shadow_bind_layout: wgpu::BindGroupLayout,
    /// Lit pipelines, each made when a batch first needs it (or by
    /// [`Renderer::warm`]).
    /// The features this frame's lit passes draw with
    /// (`pipeline_features::Features::of`; every one in a capture).
    frame_features: pipeline_features::Features,
    /// How this frame's main pass marks the reactive target
    /// (post/reactive.rs), decided as the frame starts.
    marking: post::reactive::Marking,
    /// Drawing a capture ([`Renderer::render_capture`]): its lit pipelines
    /// are the full variants, waited for, so its bytes never depend on
    /// which variants a compile worker has finished.
    capturing: bool,
    /// Drawing the probe's capture ([`Renderer::capture_frame`]): every
    /// texture the frame draws is uploaded, whatever the per-frame budget
    /// ([`set_upload_budget`]), so a capture never shows a stand-in that a
    /// later frame replaces.
    uploads_whole: bool,
    /// Texture slots inherited from the lost device, excluding later streaming.
    restoring_slots: usize,
    /// Mesh slots inherited from the lost device, excluding later streaming.
    restoring_mesh_slots: usize,
    /// The depth prepass's pipelines: the standard and the lean ones by key,
    /// and stylise's object pass.
    prepass: renderer::PrepassState,
    /// The 3D world's renderers: water, 3D fluids, terrain, scattered copies, grass, metaballs, the wind field and trample map, the visual simulations, surfaces and garments, and the crowds' GPU path and impostors.
    world: renderer::WorldRenderers,
    /// The probe GI (`gi_probes.rs`), made the first frame that asks for it.
    gi_probes: Option<gi_probes::GiProbes>,
    /// Reflection probes' cubes and frame uniforms (`probes.rs`).
    probes: probes::Probes,
    /// The strips' resources: their two pipelines, shader, vertex buffer and sampler, and the CPU and GPU trails.
    strips: renderer::StripState,
    fx_layout: wgpu::BindGroupLayout,
    /// `fx_layout` without the planar reflection, where it has it (two
    /// planar reflections, [`planar_slot`]): the lightmapped pipelines'
    /// group 2, whose lightmap pages would otherwise be a seventeenth
    /// texture (`Renderer::fx_lean_group`). `None` with one: `fx_layout`
    /// serves them.
    fx_lean_layout: Option<wgpu::BindGroupLayout>,
    palette_layout: wgpu::BindGroupLayout,
    /// Lines, points and wireframes (`lines.rs`).
    lines: lines::LineRenderer,
    particles: renderer::Particles,
    lights_2d: light2d::Light2dRenderer,
    /// What the frame carries to the next: the previous camera, clock and
    /// wind (motion vectors), TAA's history, and the origin it is in.
    history: renderer::history::FrameHistory,
    mips: mips::MipGenerator,
    /// The copy of the opaque scene transmission refracts, with its mip
    /// chain, at the renderer's size (made when a frame first needs it),
    /// its view and the chain's views and bind groups (made with it, not
    /// every frame).
    transmission: Option<(wgpu::Texture, wgpu::TextureView, mips::MipChain)>,
    /// Geometric exits and opaque depth, only allocated for visible transmission.
    transmission_volume: Option<physical::volume::Volume>,
    default_white: wgpu::TextureView,
    /// The conformed colours' hash table the stylise quantiser reads
    /// (`stylise::conformed_table`) and the scene revision it was made at.
    conformed: (u64, wgpu::TextureView),
    /// The paint canvas's mean height and spread (linear red; the
    /// watercolour wash reads the paper's relief in those units), and the
    /// texture slot and revision they were measured from.
    canvas_stats: (Option<(usize, u64)>, [f32; 2]),
    default_normal: wgpu::TextureView,
    /// Shared 1x1 stand-in textures for deferred uploads: `[srgb, normal, linear]`.
    stand_ins: [Option<wgpu::TextureView>; 3],
    overlay: overlay::OverlayRenderer,
    paint: ui::paint::PaintRenderer,
    /// The glass source the frame is routed through (`post/glass.rs`): its
    /// passes, and its textures for the output's size.
    glass: glass::GlassPasses,
    glass_targets: Option<glass::GlassTargets>,
    cache: SceneCache,
    /// Retained render-phase caches (`phases.rs`).
    phases: renderer::phases::RetainedPhases,
    /// Frames rendered so far.
    frame_index: u64,
    /// The web presenter retries incomplete frames before revealing the scene.
    awaiting_display: bool,
    #[cfg(target_arch = "wasm32")]
    planned_display: bool,
    /// The passes' parts whose draws repeat, each recorded once into a
    /// render bundle (`gpu/bundle.rs`).
    bundles: gpu::bundle::Bundles,
    /// `frame_index` at the last [`Renderer::render_capture`]: the
    /// temporal phase ([`Renderer::phase`]) counts from it.
    phase_base: u64,
    /// The frame histories kept for world snapshots (`renderer/history.rs`).
    saves: renderer::history::Saves,
    /// Compiled pipelines kept across runs (`pipeline_cache.rs`), when kept.
    pipeline_disk: Option<pipeline_cache::DiskCache>,
    /// The frame whose lit image screen-space GI's copy holds
    /// (`Persistent::gi`, without TAA); forgotten with the TAA history.
    gi_history: Option<u64>,
    /// Screen-space reflections' passes, targets and history (`ssr.rs`).
    ssr: ssr::SsrRenderer,
    /// The last frame's stylisation primitives, on or off
    /// ([`Stylise::chain_bits`]): a change resets the TAA history.
    stylise_chain: Option<u16>,
    /// Order-independent transparency's mode, arena, resolve and
    /// pipelines (`oit.rs`).
    oit: oit::OitState,
    /// The systems the last scene rendered has ([`renderer::readback::Reach`]).
    reach: renderer::readback::Reach,
    /// What the loaded materials and meshes were read at (their counts,
    /// whether every batch takes the effect shader and the decals'
    /// derivatives), then a batch for each loaded material on each kind
    /// of mesh it can draw and its skinned batch
    /// ([`Renderer::loaded_batches`]): what [`Renderer::warm`] makes the
    /// pipelines of before any instance does.
    loaded: (LoadedKey, Vec<renderer::Batch>, Vec<renderer::Batch>),
}

/// Key for `Renderer::loaded`: `(materials, meshes, meshes_ready, fx, decals)`.
type LoadedKey = (usize, usize, u64, bool, bool);
