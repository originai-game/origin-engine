//! The renderer's side of particles: pooled GPU slab storage, batched compute
//! simulation with GPU sub-emitters, alive compaction with indirect draws,
//! the CPU path's uploads, and the draw.

use crate::deferred::Deferred;
use crate::particles::{
    CpuParticles, EmitterShape, MAX_CURVE_KEYS, ParticleAlign, ParticleEmitter, ParticleRender,
    ParticleState, ParticleSystem, SheetMode, SimulationSpace, TRAIL_POINTS, TickStep, appearance,
    array_frames, hash_seed, plan_ticks, sheet_frames,
};
use crate::scene::{RenderScene, Sprite};
use crate::sprites::ExtraSprite;
use crate::{HDR_FORMAT, RenderError};
use glam::{Mat4, Vec2, Vec3};
use og_render_data::{FxBlend, FxLook};
use std::collections::HashMap;
use std::sync::Mutex;

mod count;
mod cpu_plan;
mod draw_build;
mod emitter;
mod gpu_plan;
mod pool;
mod prepare;
mod renderer;
use count::{AliveReadback, Tally, counts};
pub use count::{ParticleCount, ParticlePath};
pub(crate) use cpu_plan::RainView;
pub(crate) use emitter::ParticleViewGpu;
use emitter::*;
use pool::*;

const COMMON_WGSL: &str = wgsl!("particle_common.wgsl");
const DRAW_COMMON_WGSL: &str = wgsl!("particle_draw_common.wgsl");
const SIM_WGSL: &str = wgsl!("particles_sim.wgsl");
const MOTOR_WGSL: &str = wgsl!("wind_motor.wgsl");
const COMPACT_WGSL: &str = wgsl!("particles_compact.wgsl");
const COLLIDERS_WGSL: &str = wgsl!("scene_colliders.wgsl");
const DRAW_WGSL: &str = wgsl!("particle_draw.wgsl");
const BILLBOARD_WGSL: &str = wgsl!("particle_billboard.wgsl");
const LEE_WGSL: &str = wgsl!("weather_lee.wgsl");
const MESH_WGSL: &str = wgsl!("particle_mesh.wgsl");
const TRAIL_WGSL: &str = wgsl!("particle_trail.wgsl");
const FS_WGSL: &str = wgsl!("particle_fs.wgsl");
const DISTORT_WGSL: &str = wgsl!("particle_distort.wgsl");
const SPRITES_WGSL: &str = wgsl!("particle_sprites.wgsl");

/// What a system's particles meet, and how it moves.
type Colliders<'a> = (
    &'a [crate::particles::SceneCollider],
    &'a [crate::ColliderMotion],
);

/// Bytes between draw-only emitter uniform entries (a multiple of the 256-byte
/// dynamic offset alignment).
const EMITTER_DRAW_STRIDE: u64 = 768;
const _: () = assert!(std::mem::size_of::<EmitterDrawGpu>() as u64 <= EMITTER_DRAW_STRIDE);
const PARTICLE_STRIDE: u64 = std::mem::size_of::<ParticleState>() as u64;

pub(crate) const PARTICLE_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: PARTICLE_STRIDE,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
};

/// How a system's particles are drawn.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum DrawKind {
    Billboard,
    Mesh,
    /// Its particles' trails (`vs_trail`, their ring the second vertex
    /// buffer).
    Trail,
    /// The scene behind, shifted (`fs_distort`).
    Distort,
    /// Sprite mode simulated in compute: the 2D batch draws it
    /// ([`ParticleFrame::sprite_systems`]), not this pass.
    Sprite,
}

fn draw_kind(e: &ParticleEmitter) -> DrawKind {
    match e.render {
        ParticleRender::Mesh { .. } => DrawKind::Mesh,
        _ if matches!(e.look(), og_render_data::FxLook::Distortion { .. }) => DrawKind::Distort,
        _ => DrawKind::Billboard,
    }
}

/// A particle's trail beside it (`TrailIn` in particle_trail.wgsl): its
/// [`TRAIL_POINTS`] samples, one instance per particle.
pub(crate) const TRAIL_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: (TRAIL_POINTS * 16) as u64,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![
        3 => Float32x4, 4 => Float32x4, 5 => Float32x4, 6 => Float32x4,
        7 => Float32x4, 8 => Float32x4, 9 => Float32x4, 10 => Float32x4
    ],
};

/// A mesh's vertices beside the particles (`MeshIn` in particle_mesh.wgsl):
/// [`crate::Vertex`]'s position, normal and colour.
pub(crate) const MESH_LAYOUT: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: std::mem::size_of::<crate::Vertex>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &[
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 0,
            shader_location: 5,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x3,
            offset: 12,
            shader_location: 6,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x4,
            offset: 32,
            shader_location: 7,
        },
        wgpu::VertexAttribute {
            format: wgpu::VertexFormat::Float32x2,
            offset: 24,
            shader_location: 8,
        },
    ],
};

struct PointsTable {
    samples: Option<crate::particles::MeshSamples>,
    shape: EmitterShape,
    field: Option<crate::particles::VectorField>,
    table: Vec<[f32; 4]>,
    shape_len: usize,
    /// Bounding radius of sampled mesh vertices (0 for non-mesh shapes).
    shape_radius: f32,
    /// Offset in vec4 elements, or CPU-only when the storage binding is full.
    pool_offset: Option<u32>,
    /// Last frame this entry was referenced (used to retire stale internal emitters).
    seen: u64,
}

/// One GPU-simulated sub-emitter child's slab allocation in the Mega-Pool.
struct GpuChild {
    emitter: usize,
    max: u32,
    particle_base: u32,
    counter_idx: u32,
    /// True until a frame running `clear` for this slab has committed.
    needs_clear: bool,
}

struct GpuSystem {
    /// Slot offset in `ParticlePool::particles`.
    particle_base: u32,
    /// Particle-slot offset in `ParticlePool::trails` (unused when `trail_max == 0`).
    trail_base: u32,
    /// Number of particle trail slots allocated (`max` with trail, else `0`).
    trail_max: u32,
    /// True until a frame running `clear` for this slab has committed.
    needs_clear: bool,
    /// The system's time at its last tick, for its trail's newest sample.
    time: f32,
    last_tick: Option<u64>,
    prev_transform: Option<Mat4>,
    clock: crate::particles::ParticleClock,
    children: Vec<GpuChild>,
    /// True once a prior frame finished with zero live parent particles so
    /// subsequent dormant frames skip GPU simulation waves and origin shifts.
    was_empty: bool,
    /// Seconds elapsed since parent became empty (allows sub-emitter children
    /// to finish their full lifetime before going dormant).
    child_idle_time: f32,
}

/// A system the renderer runs itself (a fall's drops and spray), outside
/// the scene: its stable id (its particles are kept by it, clear of the
/// scene's), its emitter, where it emits from (world from the emitter's
/// frame) and its seed. It steps on the scene's tick as any other.
#[derive(Clone, Debug, PartialEq)]
pub(crate) struct InternalSystem {
    pub id: u64,
    pub emitter: ParticleEmitter,
    pub transform: Mat4,
    pub seed: u64,
    /// The tick it began at: one seen for the first time has run since then.
    pub start: u64,
    /// The table of an [`EmitterShape::Points`]: a point and a velocity in turn.
    /// It stays as it is for as long as the system runs.
    pub points: Option<std::sync::Arc<[[f32; 4]]>>,
}

/// Which emitter a system runs: one of the scene's (its index in
/// `RenderScene::emitters`) or an [`InternalSystem`]'s (its id).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(crate) enum EmitterKey {
    Scene(usize),
    Internal(u64),
    Surface(u64, usize, u64),
}

impl std::fmt::Display for EmitterKey {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            EmitterKey::Scene(i) => write!(f, "emitter {i}"),
            EmitterKey::Internal(id) => write!(f, "internal emitter {id:#x}"),
            EmitterKey::Surface(id, mesh, _) => write!(f, "system {id:#x} surface {mesh}"),
        }
    }
}

struct SystemState {
    emitter: EmitterKey,
    max: u32,
    gpu: Option<GpuSystem>,
    /// Stay on the CPU after spilling rather than restart when another slab retires.
    spilled: bool,
    cpu: CpuParticles,
    /// The host's simulation `cpu` is a copy of (`take_hosted`): the same
    /// one again is not copied again.
    hosted: Option<std::sync::Arc<CpuParticles>>,
    seen: u64,
    /// The render origin's moves since the system last simulated
    /// ([`ParticleRenderer::shift`]): added to its world-space particles.
    shift: Vec3,
    /// Where a world-space system's emitter stood in its particles' longest
    /// life ([`swept_bound`]).
    path: std::collections::VecDeque<(f64, Vec3)>,
    /// The particles its schedule has spawned since it started, as of the
    /// last tick it stepped ([`ParticleCount::spawned`]).
    spawned: u64,
}

impl SystemState {
    fn new(emitter: EmitterKey, max: u32) -> Self {
        Self {
            emitter,
            max,
            gpu: None,
            spilled: false,
            cpu: CpuParticles::default(),
            hosted: None,
            seen: 0,
            shift: Vec3::ZERO,
            path: Default::default(),
            spawned: 0,
        }
    }
}

/// Byte offsets of a system's raw slab in the Mega-Pool (for direct draws).
#[derive(Clone, Copy, Debug)]
struct PoolSlice {
    particles_offset: u64,
    trails_offset: u64,
}

/// Compacted vertex slices and indirect draw slot for a GPU-compacted system.
#[derive(Clone, Copy, Debug)]
struct CompactDraw {
    particles_offset: u64,
    trails_offset: u64,
    indirect_offset: u64,
    /// Expected mesh index count (0 for non-indexed draws).
    index_count: u32,
    /// Raw Mega-Pool slice used if a mesh's index count changed after prepare.
    pool_fallback: PoolSlice,
    /// Distant rain as the views and probes draw it, one quad a particle:
    /// where its own particles and draw arguments start.
    eyes: Option<(u64, u64)>,
    /// Compacted to what the main camera sees: the views and probes draw the
    /// raw slots.
    seen: bool,
}

/// Where a [`FrameSystem`]'s vertex data comes from when drawing.
#[derive(Clone, Copy, Debug)]
enum VertexSource {
    /// Compacted dense alive particles + indirect draw arguments.
    Compact(CompactDraw),
    /// Direct draw from the persistent Mega-Pool (`particles` / `trails`).
    Pool(PoolSlice),
    /// CPU-path packed vertices in `ParticleRenderer::cpu_vertices`.
    Cpu(Packed),
}

/// One system's work this frame.
pub(crate) struct FrameSystem {
    id: u64,
    /// Draw entry index in `emitter_draw_buffer`.
    draw_entry: u32,
    /// How it draws (its emitter's or its effect material's look).
    pub fx: FxLook,
    pub texture: Option<crate::TextureHandle>,
    /// View depth of the emitter (draw order: far first).
    depth: f32,
    /// Its three.js layer mask ([`RenderScene::particle_layers`]).
    pub layers: u32,
    /// A sub-emitter's particles: which of the system's.
    child: Option<usize>,
    /// The slots drawn, as instance ranges in slot order ([`drawn`]).
    slots: [std::ops::Range<u32>; 2],
    source: VertexSource,
    /// Simulated in compute, whose pipelines are not made yet: no view
    /// draws it, and it steps from where it stood once they are.
    held: bool,
    /// A box its particles stay inside ([`swept_bound`]): a view it does
    /// not touch skips it. None: drawn in every view.
    bound: Option<(Vec3, Vec3)>,
    kind: DrawKind,
    mesh: Option<crate::MeshHandle>,
    /// Its effect material (`effect.rs`) and how its pipeline differs.
    effect: Option<crate::EffectMaterialHandle>,
    look: Look,
    /// Routed to the half-resolution soft-particle pass on the main camera.
    half_res: bool,
}

/// Where each of a CPU-path system's [`FrameSystem::slots`] ranges starts
/// in the frame's vertex buffer (bytes): its particles', and with a trail
/// their trails'. A range drawn from there is instances `0..len`.
#[derive(Clone, Copy, Debug, Default)]
struct Packed {
    particles: [u64; 2],
    trails: [u64; 2],
    /// Distant rain is gathered instead (`rain_shows`), for the main camera
    /// and for the views and probes: where each one's particles start and
    /// how many there are, in place of `particles`.
    rain: Option<[(u64, u32); 2]>,
}

/// The instance ranges a system of `max` slots draws: every slot, or with
/// `live` (its [`crate::particles::live_spawns`]) only those its living
/// particles can be in. The ring wraps, so that is at most two ranges,
/// drawn in slot order as the whole ring is (an alpha-blended system's
/// particles overlap in the same order).
fn drawn(max: u32, live: Option<std::ops::Range<u64>>) -> [std::ops::Range<u32>; 2] {
    let m = u64::from(max);
    match live {
        Some(r) if r.end - r.start < m => {
            let (a, b) = ((r.start % m) as u32, (r.end % m) as u32);
            if a <= b { [a..b, 0..0] } else { [0..b, a..max] }
        }
        _ => [0..max, 0..0],
    }
}

/// What changes in a system's pipeline besides its blend: its effect
/// material's hook (by shader index); for a mesh drawn with one, both
/// faces where it is double sided; for debris (`solid`: a surface look
/// without one), the depth written.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct Look {
    hook: Option<usize>,
    effect_mesh: bool,
    double_sided: bool,
    solid: bool,
}

/// Every draw the scene's loaded emitters (each with its trail) can need.
/// Effect meshes are warmed separately via [`EffectMeshRenderer`].
pub(crate) fn reachable_draws(scene: &crate::RenderScene) -> Vec<(FxBlend, DrawKind, Look)> {
    let mut out = Vec::new();
    let mut push = |k: (FxBlend, DrawKind, Look)| {
        if k.2.hook.is_none() && !out.contains(&k) {
            out.push(k);
        }
    };
    for e in scene.emitters() {
        if matches!(e.render, ParticleRender::Sprite { .. }) {
            continue;
        }
        let kind = draw_kind(e);
        let material = e.effect.and_then(|h| scene.effect_material(h));
        let drawn = |kind| match kind {
            DrawKind::Billboard | DrawKind::Mesh | DrawKind::Trail | DrawKind::Distort => material,
            DrawKind::Sprite => None,
        };
        let fx = fx_of(e, drawn(kind));
        if e.trail.is_none_or(|t| t.head) {
            push((fx.blend(), kind, look_of(kind, drawn(kind), fx)));
        }
        if e.trail.is_some() {
            let t = DrawKind::Trail;
            push((fx.blend(), t, look_of(t, drawn(t), fx)));
        }
    }
    out
}

/// How a system of `e` drawn with `material` looks: the material's own
/// look, else the emitter's.
pub(crate) fn fx_of(e: &ParticleEmitter, material: Option<&crate::EffectMaterial>) -> FxLook {
    material.and_then(|m| m.look).unwrap_or_else(|| e.look())
}

/// The [`Look`] of a system of kind `kind` drawn with `material`,
/// looking `fx`.
fn look_of(kind: DrawKind, material: Option<&crate::EffectMaterial>, fx: FxLook) -> Look {
    let mesh = kind == DrawKind::Mesh;
    Look {
        hook: material.and_then(|m| m.shader).map(|h| h.index()),
        effect_mesh: mesh && material.is_some(),
        double_sided: mesh && material.is_some_and(|m| m.double_sided),
        solid: mesh && material.is_none() && matches!(fx, FxLook::Surface { .. }),
    }
}

/// A sprite-mode system simulated in compute, as the 2D batch draws it:
/// what `particle_sprites.wgsl` needs to write its instances.
pub(crate) struct SpriteSystem {
    /// Its draw entry among the frame's draw emitter uniforms.
    pub draw_entry: u32,
    /// Slot offset in `ParticlePool::particles`.
    pub particle_base: u32,
    /// Live slot ranges in the system's slab (`slots[0].len() + slots[1].len() == max`).
    pub slots: [std::ops::Range<u32>; 2],
    pub layer: i32,
    pub layers: u32,
    pub blend: crate::SpriteBlend,
    pub glow: f32,
    pub soft: bool,
    pub texture: Option<crate::TextureHandle>,
    pub array: Option<crate::TextureArrayHandle>,
    pub frames: u32,
    pub columns: u32,
    pub rows: u32,
    /// Live slot count expanded into sprite instances (`slots[0].len() + slots[1].len()`).
    pub max: u32,
    pub z: f32,
}

/// `SpriteParams` in particle_sprites.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct SpriteParamsGpu {
    first: u32,
    max: u32,
    frames: u32,
    columns: u32,
    rows: u32,
    array: u32,
    soft: u32,
    particle_base: u32,
    r0_start: u32,
    r0_len: u32,
    r1_start: u32,
    dispatch_x: u32,
    z: f32,
    glow: f32,
    lit: f32,
    grid: f32,
}

/// What the frame's particles and instanced effect meshes need from the renderer.
#[derive(Default)]
pub(crate) struct ParticleFrame {
    /// [`crate::SceneSprites::grid`].
    pub grid: f32,
    pub systems: Vec<FrameSystem>,
    /// Standalone instanced effect meshes prepared for this frame.
    pub effect_meshes: crate::particles::effect_mesh::EffectMeshFrame,
    /// Sprite-mode particles simulated on the CPU (a host's, or with
    /// sub-emitters), as the 2D batch draws them.
    pub sprites: Vec<ExtraSprite>,
    /// Sprite-mode systems simulated in compute: the 2D batch draws each
    /// from instances [`ParticleRenderer::expand_sprites`] writes.
    pub sprite_systems: Vec<SpriteSystem>,
    pub any_gpu: bool,
    pub needs_depth: bool,
    /// A system fades against the depth behind it (soft particles): each
    /// view draws its own depth for them (`views.rs`).
    pub soft: bool,
    pub capacity: u32,
    pub cpu_alive: u32,
    pub ticks: u32,
    pub collision_skipped: u32,
    pub gpu_spills: u32,
    pub depth_collision_fallbacks: u32,
    /// A system bends the scene behind it: the main pass copies the opaque
    /// scene for it (`DrawKind::Distort`).
    pub distortion: bool,
    /// The meshes particles are drawn with (their f32 vertices are needed).
    pub meshes: Vec<usize>,
    /// Planned compute waves and compaction counts for `simulate`.
    gpu_plan: FrameGpuPlan,
    /// Each system's count as planned (`count.rs`).
    tallies: Vec<Tally>,
}

struct SimPipelines {
    simulate: wgpu::ComputePipeline,
    sub_scan: wgpu::ComputePipeline,
    sub_emit: wgpu::ComputePipeline,
    clear: wgpu::ComputePipeline,
    shift: wgpu::ComputePipeline,
}

pub(crate) struct ParticleRenderer {
    /// Sprite-mode systems' instances for the 2D batch (`expand_sprites`).
    sprites_layout: wgpu::BindGroupLayout,
    sprites_pipeline: Deferred<wgpu::ComputePipeline>,
    sprites_params: wgpu::Buffer,
    sprites_params_gen: u64,
    /// Batched compute simulation: group 0 (frame) and group 1 (pool).
    sim_frame_layout: wgpu::BindGroupLayout,
    sim_pool_layout: wgpu::BindGroupLayout,
    sim: Deferred<SimPipelines>,
    /// Alive-particle compaction + indirect draw argument generation.
    compact_layout: wgpu::BindGroupLayout,
    compact_pipeline: Deferred<[wgpu::ComputePipeline; 3]>,
    pub draw_layout: wgpu::BindGroupLayout,
    filter: crate::pipeline_features::Features,
    pub(crate) draw:
        HashMap<(FxBlend, u32, DrawKind, Look), crate::deferred::Deferred<wgpu::RenderPipeline>>,
    reachable: (usize, usize, Vec<(FxBlend, DrawKind, Look)>),
    pub(crate) draw_module: crate::deferred::Module,
    /// The draw module with an effect material's hook, by shader index.
    hook_modules: HashMap<usize, wgpu::ShaderModule>,
    frame_wgsl: String,
    draw_pl: wgpu::PipelineLayout,
    /// The half-resolution soft-particle draw pipeline (sample_count 1),
    /// made at first use.
    half_draw: Option<crate::deferred::Deferred<wgpu::RenderPipeline>>,
    /// The puffs' optical depth towards the sun, made with the first that
    /// casts, and its draws by whether they fill the planes and the hook.
    pub(crate) puffs: Option<crate::particles::puff_depth::PuffDepth>,
    puff_draw: HashMap<(bool, Option<usize>), crate::deferred::Deferred<wgpu::RenderPipeline>>,
    /// The systems' marks in the reactive target (post/reactive.rs), by
    /// kind and look (the blend is the system's uniform's).
    reactive: crate::post::reactive::Pipelines<(DrawKind, Look)>,
    /// The device the reactive pipelines are made on.
    device: wgpu::Device,
    /// Half-res depth downsample and depth-aware bilateral upsample composite.
    pub(crate) half_res: crate::particles::half_res::HalfResFx,
    /// Standalone instanced effect mesh renderer sharing `draw_pl` and `effects`.
    pub(crate) effect_meshes: crate::particles::effect_mesh::EffectMeshRenderer,
    /// The effect materials (group 3 of every particle, effect mesh and strip draw).
    pub(crate) effects: crate::effect::EffectRenderer,
    /// Draw-only emitter dynamic uniform buffer (`EMITTER_DRAW_STRIDE`).
    emitter_draw_buffer: wgpu::Buffer,
    emitter_draw_gen: u64,
    emitter_draw_bytes: Vec<u8>,
    draw_entries: Vec<EmitterDrawGpu>,
    /// Global Mega-Pool for GPU simulation, trails, points, compaction & indirect args.
    pool: ParticlePool,
    /// Cached draw bind groups keyed by `(view_buffer, depth_view, scene_color, draw_gen)`.
    draw_groups: Mutex<DrawGroupCache>,
    /// Every CPU-path system's drawn slots and trails this frame, one
    /// after another ([`Packed`]): one write a frame, not one a system.
    cpu_vertices: wgpu::Buffer,
    cpu_bytes: Vec<u8>,
    /// What `cpu_vertices` holds: the bytes last written to it.
    cpu_written: Vec<u8>,
    pub view_buffer: wgpu::Buffer,
    /// The scene's colliders as `scene_colliders.rs` packs them.
    colliders: crate::scene_colliders::ColliderBuffer,
    /// The og.ForceFields as `pack_fields` lays them out.
    fields: wgpu::Buffer,
    fields_gen: u64,
    systems: HashMap<u64, SystemState>,
    scene_id: u64,
    points: HashMap<EmitterKey, PointsTable>,
    frame: u64,
    /// Compute's live counts on their way back (`count.rs`).
    alive: Mutex<AliveReadback>,
    /// The last frame's counts ([`Self::counts`]).
    counts: Mutex<Vec<ParticleCount>>,
}

fn uniform_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    dynamic: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: dynamic,
            min_binding_size: None,
        },
        count: None,
    }
}

fn depth_entry(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: false },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

fn storage_entry(binding: u32, read_only: bool) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// Which of a camera's 3D systems and effect meshes a draw takes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ParticlePart {
    /// Every system and effect mesh, in one place (views and probes).
    All,
    /// Full-resolution main-pass particles without OIT.
    Main { skip_half: bool, skip_distort: bool },
    /// Solid opaque mesh particles (debris, depth-writing).
    Before,
    /// Alpha billboards, trails, effect-material mesh particles and instanced
    /// alpha effect meshes into the OIT pass.
    Oit,
    /// Large soft-depth billboards rendered into the half-resolution target (`fx.half`).
    Half,
    /// Non-solid, non-OIT draws after OIT resolve.
    After { skip_half: bool, skip_distort: bool },
    /// Distortion particles drawn after the post-transparent `scene-copy`.
    Distort,
    /// Their marks in the reactive target (post/reactive.rs): every draw
    /// but the debris, which writes depth, and those the OIT pass (`oit`)
    /// and the half-resolution pass (`skip_half`) mark for themselves.
    Reactive { oit: bool, skip_half: bool },
    /// The medium billboards from the sun (puff_depth.rs): the span they
    /// fill, then (`planes`) their optical depth at the planes in it.
    Sun { planes: bool },
}

impl ParticlePart {
    fn draws(self, s: &FrameSystem) -> bool {
        match self {
            ParticlePart::All => true,
            ParticlePart::Main {
                skip_half,
                skip_distort,
            } => !(skip_half && s.half_res) && !(skip_distort && s.kind == DrawKind::Distort),
            ParticlePart::Before => solid_mesh(s),
            ParticlePart::Oit => in_oit(s),
            ParticlePart::Half => s.half_res,
            ParticlePart::After {
                skip_half,
                skip_distort,
            } => {
                !solid_mesh(s)
                    && !in_oit(s)
                    && !(skip_half && s.half_res)
                    && !(skip_distort && s.kind == DrawKind::Distort)
            }
            ParticlePart::Distort => s.kind == DrawKind::Distort,
            ParticlePart::Sun { .. } => {
                s.kind == DrawKind::Billboard && matches!(s.fx, FxLook::Medium { .. })
            }
            ParticlePart::Reactive { oit, skip_half } => {
                !solid_mesh(s) && !(oit && in_oit(s)) && !(skip_half && s.half_res)
            }
        }
    }
}

/// Debris: surface-look mesh particles without an effect material, which
/// write depth (every other look blends without it).
fn solid_mesh(s: &FrameSystem) -> bool {
    s.look.solid
}

/// OIT pipeline source for a particle system that joins the OIT pass: an
/// ordered look ([`FxBlend::Ordered`]), not debris. Systems routed to the
/// half-resolution soft pass are never drawn in OIT too.
pub(crate) fn oit_source_of(s: &FrameSystem) -> Option<crate::oit::Source> {
    if s.fx.blend() != FxBlend::Ordered || s.half_res || solid_mesh(s) {
        return None;
    }
    let kind = match s.kind {
        DrawKind::Billboard => crate::oit::ParticleOit::Billboard,
        DrawKind::Trail => crate::oit::ParticleOit::Trail,
        DrawKind::Mesh => crate::oit::ParticleOit::Mesh,
        _ => return None,
    };
    let double_sided = kind == crate::oit::ParticleOit::Mesh && s.look.double_sided;
    Some(crate::oit::Source::Particles(
        kind,
        double_sided,
        s.look.hook,
    ))
}

/// Whether a system's particles join the order-independent passes.
fn in_oit(s: &FrameSystem) -> bool {
    oit_source_of(s).is_some()
}

impl ParticleFrame {
    /// Whether this frame has any 3D particle systems or instanced effect meshes.
    pub fn has_draws(&self) -> bool {
        !self.systems.is_empty() || !self.effect_meshes.batches.is_empty()
    }

    /// Whether any 3D system on `mask` is routed to the half-resolution soft pass.
    pub fn has_half_res(&self, mask: u32) -> bool {
        self.systems
            .iter()
            .any(|s| s.layers & mask != 0 && s.half_res)
    }

    /// OIT pipeline sources needed by particles and effect meshes on `mask`.
    pub fn oit_sources(&self, mask: u32) -> Vec<crate::oit::Source> {
        let mut out = Vec::new();
        for s in &self.systems {
            if s.layers & mask != 0
                && let Some(src) = oit_source_of(s)
                && !out.contains(&src)
            {
                out.push(src);
            }
        }
        for b in &self.effect_meshes.batches {
            if b.layers & mask != 0 && b.in_oit() {
                let src = b.oit_source();
                if !out.contains(&src) {
                    out.push(src);
                }
            }
        }
        out
    }
}

/// One [`SpriteParamsGpu`] slot (the dynamic offset's alignment).
const SPRITE_PARAMS_STRIDE: u64 = 256;

/// The sprite-mode instances' module (compute).
pub(crate) fn sprites_source() -> String {
    format!(
        "{}{COMMON_WGSL}{DRAW_COMMON_WGSL}{SPRITES_WGSL}",
        crate::LIBRARY_WGSL
    )
}

/// The particle simulation's module (compute).
pub(crate) fn sim_source() -> String {
    format!(
        "{}{COMMON_WGSL}{COLLIDERS_WGSL}{}{MOTOR_WGSL}{SIM_WGSL}",
        crate::LIBRARY_WGSL,
        crate::wind::WIND_COMMON_WGSL
    )
}

/// The alive-particle compaction & indirect-args module (compute).
pub(crate) fn compact_source() -> String {
    format!("{COMMON_WGSL}{COMPACT_WGSL}")
}

/// Opposing motors can cancel at the emitter while carrying particles apart.
fn air_peak(e: &ParticleEmitter, air: &og_env::air::Air) -> f32 {
    let share = e.wind_share();
    if share == 0.0 {
        return 0.0;
    }
    let peak = air
        .motors
        .iter()
        .map(|m| m.strength.abs())
        .filter(|s| s.is_finite())
        .sum::<f32>();
    (air.wind.length() * (1.0 + air.gusts.amount) + peak) * share
}

/// The strongest acceleration `forces` give anywhere (m/s²), for a bound.
fn fields_peak(forces: &og_env::force::Forces) -> f32 {
    forces
        .fields
        .iter()
        .map(|f| f.strength.abs())
        .filter(|s| s.is_finite())
        .sum()
}

/// The vec4s of one field in the force-field buffer (`force_field_at`).
const FIELD_ROWS: usize = 6;

/// The force fields as `force_field_at` reads them.
pub(crate) fn pack_fields(forces: &og_env::force::Forces) -> Vec<[f32; 4]> {
    use og_env::force::FieldKind;
    let mut out = vec![[0.0; 4]];
    for f in forces.fields.iter().filter(|f| f.strength.is_finite()) {
        let kind = match f.kind {
            FieldKind::Directional => 0.0,
            FieldKind::Radial => 1.0,
            FieldKind::Vortex => 2.0,
        };
        let v = f.volume;
        out.extend([
            f.at.position.extend(kind).to_array(),
            f.at.quaternion.normalize().to_array(),
            f.at.scale.extend(f.strength).to_array(),
            f.direction.extend(v.is_some() as u32 as f32).to_array(),
            v.map_or([0.0; 4], |v| v.size.extend(v.radius).to_array()),
            [v.map_or(0.0, |v| v.fade), 0.0, 0.0, 0.0],
        ]);
    }
    out[0][0] = ((out.len() - 1) / FIELD_ROWS) as f32;
    out
}

fn cpu_vertex_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("particles (cpu)"),
            size,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

fn field_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("particle force fields"),
            size,
            usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

/// The box a system's particles can reach in their longest life, in the
/// world: a local-space system's pulls act in its own units, which its
/// transform scales as a world-space system's are scaled at the step.
/// Also the fastest they move then (world m/s).
fn reach(
    e: &ParticleEmitter,
    transform: Mat4,
    tick_rate: f32,
    shape_radius: f32,
    inherit_speed: f32,
) -> (Vec3, Vec3, f32) {
    let scale = transform
        .to_scale_rotation_translation()
        .0
        .abs()
        .max_element();
    let shape = match e.shape {
        EmitterShape::Point => 0.0,
        EmitterShape::Sphere { radius, .. }
        | EmitterShape::Points { radius }
        | EmitterShape::Line { half: radius } => radius,
        EmitterShape::Cone { radius, .. } | EmitterShape::Ring { radius, .. } => radius,
        EmitterShape::Box { half_extents } => half_extents.length(),
        EmitterShape::Mesh { .. } => shape_radius.max(0.5),
        EmitterShape::Spline { points, count, .. } => points[..count as usize]
            .iter()
            .map(|p| p.length())
            .fold(0.0, f32::max),
    } * scale;
    let life = e.max_lifetime() + 1.0 / tick_rate;
    if e.blade > 0.0 {
        // It glides to one side and back, and comes down no faster than it
        // falls edge on.
        let (glides, falls) = (Vec3::splat(shape + 5.0), 2.5 * life);
        let at = transform.w_axis.truncate();
        return (at - glides - Vec3::Y * falls, at + glides, 4.0);
    }
    let peak =
        |c: &crate::particles::Curve| c.keys.iter().map(|k| k.1.abs()).fold(0.0_f32, f32::max);
    let speed_mul = e.speed_over_life.as_ref().map_or(1.0, |c| peak(c).max(1.0));
    let speed = (e.speed[0].abs().max(e.speed[1].abs()) * scale + inherit_speed) * speed_mul;
    let field = match &e.field {
        Some(crate::particles::VectorField::Curl { strength, .. }) => strength.abs(),
        Some(crate::particles::VectorField::Grid {
            strength, vectors, ..
        }) => strength.abs() * vectors.iter().map(|v| v.length()).fold(0.0, f32::max),
        None => 0.0,
    };
    let pull = (e.gravity.length()
        + e.noise.strength.abs()
        + field
        + e.attractors
            .iter()
            .map(|a| a.strength.abs() + a.swirl.abs())
            .sum::<f32>())
        * scale
        * speed_mul;
    let side = e.size[0].abs().max(e.size[1].abs())
        * peak(&e.size_over_life).max(e.height_over_life.as_ref().map_or(0.0, peak));
    let stretch = match e.align {
        ParticleAlign::Velocity { stretch } => speed * stretch.abs(),
        _ => 0.0,
    };
    let pivot_pad = 0.5 + e.pivot[0].abs().max(e.pivot[1].abs());
    let extent = (pivot_pad * (side + stretch) * scale).max(0.5);
    let r = (shape + speed * life + 0.5 * pull * life * life + extent).min(500.0);
    let at = transform.w_axis.truncate();
    (
        at - Vec3::splat(r),
        at + Vec3::splat(r),
        speed + pull * life,
    )
}

/// Where a system's particles are after its tick, and where its
/// sub-emitters' living particles were born.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Swept {
    /// The box its own particles stay inside.
    pub bound: (Vec3, Vec3),
    /// The box its particles were inside over the longest of its
    /// sub-emitters' lifetimes too: where a child still alive was born
    /// (one outlives the parent that fired it, wherever the emitter was).
    pub births: (Vec3, Vec3),
    /// The fastest its particles move (world m/s): the most a child
    /// inherits.
    pub speed: f32,
}

/// Where a system's particles (and its sub-emitters', `subs`) can be
/// after its tick; `path`: the emitter's recent places, kept across ticks.
#[allow(clippy::too_many_arguments)]
pub(crate) fn swept_bound(
    e: &ParticleEmitter,
    subs: &[Option<&ParticleEmitter>],
    sys: &crate::particles::ParticleSystem,
    tick_rate: f32,
    clock: &crate::particles::ParticleClock,
    path: &mut std::collections::VecDeque<(f64, Vec3)>,
    pull: f32,
    shape_radius: f32,
) -> Swept {
    let at = sys.transform.w_axis.truncate();
    let pad = 2.0 / f64::from(tick_rate.max(1e-3));
    let life = f64::from(e.max_lifetime()) + pad;
    let family = f64::from(crate::particles::family_lifetime(e, subs)) + pad;
    let inherit_speed = if e.space == SimulationSpace::World && e.inherit_velocity.abs() > 0.0 {
        let now = clock.at(sys.tick + 1, 1.0 / f64::from(tick_rate.max(1e-3)));
        path.back().map_or(0.0, |&(pt, pp)| {
            let dt = (now - pt) as f32;
            if dt > 1e-4 {
                ((at - pp).length() / dt) * e.inherit_velocity.abs()
            } else {
                0.0
            }
        })
    } else {
        0.0
    };
    let (lo, hi, speed) = reach(e, sys.transform, tick_rate, shape_radius, inherit_speed);
    let air_speed = air_peak(e, &sys.air);
    let air = (air_speed * life as f32 + 0.5 * pull * (life * life) as f32).min(500.0);
    let (mut lo, mut hi) = (lo - Vec3::splat(air), hi + Vec3::splat(air));
    if e.seek.is_some() {
        // On the way to its target and about it.
        let target = sys.transform.transform_point3(sys.target);
        let about = (hi - lo).min_element().min(1.0);
        (lo, hi) = (lo.min(target - about), hi.max(target + about));
    }
    // The emitter's places over the family's lifetime: a world-space
    // system's particles stay where they were born, and every child does.
    let now = clock.at(sys.tick + 1, 1.0 / f64::from(tick_rate.max(1e-3)));
    if path.back().is_some_and(|p| p.0 > now) {
        path.clear();
    }
    if path.back().is_none_or(|p| p.1 != at) {
        path.push_back((now, at));
    }
    while path.len() > 1 && path[1].0 <= now - family.max(life) {
        path.pop_front();
    }
    let (below, above) = (at - lo, hi - at);
    // The places since `since` seconds ago (and the one the emitter was at then).
    let over = |since: f64| {
        let (mut l, mut h) = (lo, hi);
        for (i, &(_, p)) in path.iter().enumerate() {
            if path.get(i + 1).is_none_or(|n| n.0 > now - since) {
                l = l.min(p - below);
                h = h.max(p + above);
            }
        }
        (l, h)
    };
    let bound = match e.space {
        SimulationSpace::World => over(life),
        SimulationSpace::Local => (lo, hi),
    };
    Swept {
        bound,
        births: over(family),
        speed: speed + air_speed + pull * life as f32,
    }
}

/// What the particle draw modules start with: the frame group, the light
/// tables and the lighting (`frame_wgsl`: `fluid_shared_source`), and where
/// a puff's light around it is gathered and a streak of mist lit: at its corners
/// where the vertex stage reads the irradiance field (`vertex_storage`:
/// [`crate::Caps::VERTEX_STORAGE`]), else at each fragment.
pub(crate) fn frame_source(frame_wgsl: &str, vertex_storage: bool) -> String {
    let around = if vertex_storage {
        "let p = corner_point(corner, center); return vec4<f32>(medium_around(p, toward_eye(p), vec2<f32>(0.0), AROUND_FIELD), 1.0);"
    } else {
        "return vec4<f32>(0.0);"
    };
    let streak = if vertex_storage {
        "let light = medium_ends(p, toward_eye(p), frag, emitter.look.y, 0.0, 0.0, 0.0, radius, AROUND_OPEN, vec4<f32>(0.0)); \
         let middle = mix(light.thin, light.dense, clamp(c.a, 0.0, 1.0)); \
         let air = effect_media(p, frag); \
         return MediumEnds(exposed(c.rgb * light.thin * air.through + air.light), exposed(c.rgb * middle * air.through + air.light));"
    } else {
        "return MediumEnds(vec3<f32>(0.0), vec3<f32>(0.0));"
    };
    format!(
        "{frame_wgsl}\nfn corner_around(corner: ParticleOut, center: vec3<f32>) -> vec4<f32> {{ {around} }}\n\
         const STREAK_CORNERS: bool = {vertex_storage};\n\
         fn streak_ends(p: vec3<f32>, frag: vec2<f32>, radius: f32, c: vec4<f32>) -> MediumEnds {{ {streak} }}\n"
    )
}

/// The particle draw module after [`frame_source`].
pub(crate) fn draw_source(frame_wgsl: &str, hook: Option<&crate::MaterialShader>) -> String {
    crate::assemble(
        &[
            frame_wgsl,
            crate::oit::OIT_WGSL,
            crate::oit::ARENA_WGSL,
            COMMON_WGSL,
            DRAW_COMMON_WGSL,
            crate::effect::EFFECT_WGSL,
            &crate::effect::hooks_source(hook),
            crate::particles::blend::FX_LOOK_WGSL,
            crate::particles::blend::FX_LIGHT_WGSL,
            og_render_data::WEATHER_RAIN_WGSL,
            LEE_WGSL,
            DRAW_WGSL,
            BILLBOARD_WGSL,
            MESH_WGSL,
            TRAIL_WGSL,
            FS_WGSL,
            DISTORT_WGSL,
        ],
        &[crate::Capability::ScreenAo],
    )
}
