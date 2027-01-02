//! Typed resource, pass, layout-key, and error definitions for RenderGraph v2.

use super::compile::GraphPlan;
use crate::post::FramePass;
use std::fmt;

/// Strongly-typed texture target handle in the render graph (replaces all
/// string literals and `post/plan/names.rs`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GraphTarget {
    // Imported persistent targets
    Cascades,
    LocalShadows,
    Views,
    Output,
    Particles,
    Froxels,
    Air,
    HistoryRead,
    HistoryWrite,
    HistoryDepthRead,
    HistoryDepthWrite,
    Ssr,
    DepthMips,
    SmaaRead,
    SmaaWrite,
    GiRead,
    GiWrite,
    BloomDown,
    BloomUp,
    Exposure,
    // Core HDR / depth / prepass transients
    Hdr,
    SceneCopy,
    /// The lit opaque scene the joints between objects are drawn from.
    JoinCopy,
    /// The scene with the bodies of water in it: what a 3D fluid over them is
    /// seen through onto.
    WaterCopy,
    HdrMsaa,
    FogDepth,
    OitAccum,
    OitReveal,
    OitFront,
    OitEmit,
    FxHalfDepth,
    FxHalf,
    // The light under skin, spread over the screen (shading/diffusion.rs).
    DiffusedLight,
    DiffusedAlbedo,
    DiffusedReach,
    DiffusedLightMsaa,
    DiffusedReachMsaa,
    DiffusedAcross,
    DiffusedSum,
    DiffusedHalfLight,
    DiffusedHalfAcross,
    DiffusedHalfSum,
    Reactive,
    Depth,
    DepthResolved,
    PreDepth,
    GBuffer,
    LinDepth,
    OutlineId,
    MotionDepth,
    ObjectSpace,
    UnderDepth,
    /// The depth the water's prepass is tested against and writes.
    WaterDepth,
    /// The irradiance field gathered on the water's surface.
    WaterLight,
    // AO / GI
    AoRaw,
    AoBlur,
    Ao,
    AoLayer(u8),
    // Composed scene targets
    Lightmap,
    Lightdir,
    Metaballs(u8),
    FluidDepth,
    FluidZbuf,
    FluidThick,
    FluidWhite,
    FluidBlur,
    FluidSmooth,
    FluidWithin,
    Reflection(u8),
    ReflectionDepth(u8),
    ReflectionMsaa(u8),
    /// A mirror's clouds, their depths, and which of its texels the water reads.
    ReflectionClouds(u8),
    ReflectionCloudsDepth(u8),
    ReflectionCloudsRead(u8),
    /// A mirror's view depth, which the effects in it end and fade at.
    ReflectionViewDepth(u8),
    Glow,
    Clouds,
    CloudsDepth,
    CloudsQuarter,
    CloudsQuarterDepth,
    // Post & stylise chain targets
    TaaMovingTiles,
    TaaMoving,
    Ldr(u8),
    SmaaEdges,
    SmaaWeights,
    HdrBands,
    DepthRange(u8),
    HdrSight,
    OutlineJfaA,
    OutlineJfaB,
    HdrOutline,
    HdrWide,
    HdrDof,
    HdrMb,
    HdrBlur,
    HdrLensRain,
    Zoom(u8),
    DofCoc,
    DofGather,
    DofBlur,
    MotionX,
    MotionTile,
    MotionNeighbor,
    CustomPost(u8),
    Luminance(u8),
    Bloom(u8),
    GlareRaw,
    Glare,
    FlareRaw,
    FlareX,
    Flare,
    FlareVis,
    /// Arbitrary typed target handle for unit tests or custom sub-graphs.
    Custom(u16),
}

impl GraphTarget {
    /// Human-readable label for diagnostics, errors, and GPU debug markers.
    pub fn label(self) -> String {
        match self {
            Self::Cascades => "cascades".into(),
            Self::LocalShadows => "local-shadows".into(),
            Self::Views => "views".into(),
            Self::Output => "output".into(),
            Self::Particles => "particles".into(),
            Self::Froxels => "froxels".into(),
            Self::Air => "air".into(),
            Self::HistoryRead => "history-read".into(),
            Self::HistoryWrite => "history-write".into(),
            Self::HistoryDepthRead => "history-depth-read".into(),
            Self::HistoryDepthWrite => "history-depth-write".into(),
            Self::Ssr => "ssr".into(),
            Self::DepthMips => "depth-mips".into(),
            Self::SmaaRead => "smaa-read".into(),
            Self::SmaaWrite => "smaa-write".into(),
            Self::GiRead => "gi-read".into(),
            Self::GiWrite => "gi-write".into(),
            Self::BloomDown => "bloom.spd.down".into(),
            Self::BloomUp => "bloom.spd.up".into(),
            Self::Exposure => "exposure".into(),
            Self::Hdr => "hdr".into(),
            Self::SceneCopy => "scene-copy".into(),
            Self::JoinCopy => "join-copy".into(),
            Self::WaterCopy => "water-copy".into(),
            Self::HdrMsaa => "hdr-msaa".into(),
            Self::FogDepth => "fog-depth".into(),
            Self::OitAccum => "oit.accum".into(),
            Self::OitReveal => "oit.reveal".into(),
            Self::OitFront => "oit.front".into(),
            Self::OitEmit => "oit.emit".into(),
            Self::FxHalfDepth => "fx.half_depth".into(),
            Self::FxHalf => "fx.half".into(),
            Self::DiffusedLight => "diffused.light".into(),
            Self::DiffusedAlbedo => "diffused.albedo".into(),
            Self::DiffusedReach => "diffused.reach".into(),
            Self::DiffusedLightMsaa => "diffused.light-msaa".into(),
            Self::DiffusedReachMsaa => "diffused.reach-msaa".into(),
            Self::DiffusedAcross => "diffused.across".into(),
            Self::DiffusedSum => "diffused.sum".into(),
            Self::DiffusedHalfLight => "diffused.half-light".into(),
            Self::DiffusedHalfAcross => "diffused.half-across".into(),
            Self::DiffusedHalfSum => "diffused.half-sum".into(),
            Self::Reactive => "reactive".into(),
            Self::Depth => "depth".into(),
            Self::DepthResolved => "depth.resolved".into(),
            Self::PreDepth => "pre-depth".into(),
            Self::GBuffer => "gbuffer".into(),
            Self::LinDepth => "lindepth".into(),
            Self::OutlineId => "outline-id".into(),
            Self::MotionDepth => "motion-depth".into(),
            Self::ObjectSpace => "object-space".into(),
            Self::UnderDepth => "under-depth".into(),
            Self::WaterDepth => "water-depth".into(),
            Self::WaterLight => "water-light".into(),
            Self::AoRaw => "ao.raw".into(),
            Self::AoBlur => "ao.blur".into(),
            Self::Ao => "ao".into(),
            Self::AoLayer(i) => format!("ao.layer.{i}"),
            Self::Lightmap => "lightmap".into(),
            Self::Lightdir => "lightdir".into(),
            Self::Metaballs(0) => "metaballs".into(),
            Self::Metaballs(i) => format!("metaballs.{i}"),
            Self::FluidDepth => "fluid.depth".into(),
            Self::FluidZbuf => "fluid.zbuf".into(),
            Self::FluidThick => "fluid.thick".into(),
            Self::FluidWhite => "fluid.white".into(),
            Self::FluidBlur => "fluid.blur".into(),
            Self::FluidSmooth => "fluid.smooth".into(),
            Self::FluidWithin => "fluid.within".into(),
            Self::Reflection(0) => "reflection".into(),
            Self::Reflection(k) => format!("reflection.{k}"),
            Self::ReflectionDepth(0) => "reflection-depth".into(),
            Self::ReflectionDepth(k) => format!("reflection.{k}-depth"),
            Self::ReflectionMsaa(0) => "reflection-msaa".into(),
            Self::ReflectionMsaa(k) => format!("reflection.{k}-msaa"),
            Self::ReflectionClouds(k) => format!("reflection.{k}-clouds"),
            Self::ReflectionCloudsDepth(k) => format!("reflection.{k}-clouds-depth"),
            Self::ReflectionCloudsRead(k) => format!("reflection.{k}-clouds-read"),
            Self::ReflectionViewDepth(k) => format!("reflection.{k}-view-depth"),
            Self::Glow => "glow".into(),
            Self::Clouds => "clouds".into(),
            Self::CloudsDepth => "clouds.depth".into(),
            Self::CloudsQuarter => "clouds.quarter".into(),
            Self::CloudsQuarterDepth => "clouds.quarter_depth".into(),
            Self::TaaMovingTiles => "taa.moving.tiles".into(),
            Self::TaaMoving => "taa.moving".into(),
            Self::Ldr(i) => format!("ldr.{i}"),
            Self::SmaaEdges => "smaa.edges".into(),
            Self::SmaaWeights => "smaa.weights".into(),
            Self::HdrBands => "hdr.bands".into(),
            Self::DepthRange(i) => format!("depth.range{i}"),
            Self::HdrSight => "hdr.sight".into(),
            Self::OutlineJfaA => "outline-jfa.a".into(),
            Self::OutlineJfaB => "outline-jfa.b".into(),
            Self::HdrOutline => "hdr.outline".into(),
            Self::HdrWide => "hdr.wide".into(),
            Self::HdrDof => "hdr.dof".into(),
            Self::HdrMb => "hdr.mb".into(),
            Self::HdrBlur => "hdr.blur".into(),
            Self::HdrLensRain => "hdr.lens-rain".into(),
            Self::Zoom(i) => format!("zoom.{i}"),
            Self::DofCoc => "dof.coc".into(),
            Self::DofGather => "dof.gather".into(),
            Self::DofBlur => "dof.blur".into(),
            Self::MotionX => "motion.x".into(),
            Self::MotionTile => "motion.tile".into(),
            Self::MotionNeighbor => "motion.neighbor".into(),
            Self::CustomPost(i) => format!("hdr.post.{i}"),
            Self::Luminance(i) => format!("luminance.{i}"),
            Self::Bloom(i) => format!("bloom.{i}"),
            Self::GlareRaw => "glare.raw".into(),
            Self::Glare => "glare".into(),
            Self::FlareRaw => "flare.raw".into(),
            Self::FlareX => "flare.x".into(),
            Self::Flare => "flare".into(),
            Self::FlareVis => "flare.vis".into(),
            Self::Custom(id) => format!("custom.target.{id}"),
        }
    }
}

/// Strongly-typed GPU buffer handle modeled by the render graph for exact
/// dependency ordering and `wgpu-flash` barrier synthesis.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum GraphBuffer {
    OitArena,
    GpuCullCommands,
    GpuCullCounts,
    CrowdVisible,
    WindField,
    WaterFields,
    Trails,
    SkyLut,
    CloudShadow,
    VisualSim,
    Surfaces,
    TerrainCorners,
    CoverField,
    GrassBlades,
    GrassLight,
    CoatLight,
    ScatterDraw,
    SeamTiles,
    ParticleState,
    GiProbes,
    ExposureHistogram,
    Custom(u16),
}

/// Execution kind of a render graph pass.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PassKind {
    Compute,
    Raster,
    Copy,
}

/// How a pass accesses a GPU buffer.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BufferAccess {
    Uniform,
    StorageRead,
    StorageWrite,
    StorageReadWrite,
    Indirect,
    Vertex,
    Index,
    CopySrc,
    CopyDst,
}

impl BufferAccess {
    #[inline]
    pub const fn is_write(self) -> bool {
        matches!(
            self,
            Self::StorageWrite | Self::StorageReadWrite | Self::CopyDst
        )
    }

    #[inline]
    pub const fn to_wgpu_uses(self) -> wgpu::BufferUses {
        match self {
            Self::Uniform => wgpu::BufferUses::UNIFORM,
            Self::StorageRead => wgpu::BufferUses::STORAGE_READ_ONLY,
            Self::StorageWrite | Self::StorageReadWrite => wgpu::BufferUses::STORAGE_READ_WRITE,
            Self::Indirect => wgpu::BufferUses::INDIRECT,
            Self::Vertex => wgpu::BufferUses::VERTEX,
            Self::Index => wgpu::BufferUses::INDEX,
            Self::CopySrc => wgpu::BufferUses::COPY_SRC,
            Self::CopyDst => wgpu::BufferUses::COPY_DST,
        }
    }
}

/// Strongly-typed pass identifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum PassKey {
    Frame(FramePass),
    Custom(u16),
}

impl PassKey {
    pub fn label(self) -> String {
        match self {
            Self::Frame(p) => p.name(),
            Self::Custom(id) => format!("pass.{id}"),
        }
    }
}

/// A texture the graph allocates for one frame.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TargetDesc {
    pub width: u32,
    pub height: u32,
    /// Array layers; one for an ordinary 2D target.
    pub layers: u32,
    pub format: wgpu::TextureFormat,
    /// 1, or the MSAA sample count.
    pub samples: u32,
    pub usage: wgpu::TextureUsages,
}

impl TargetDesc {
    /// Whether two texture descriptions can share the same physical allocation
    /// by unioning their usage flags.
    ///
    /// `STORAGE_BINDING` is never merged onto a non-storage target: on Vulkan
    /// drivers, `VK_IMAGE_USAGE_STORAGE_BIT` disables delta color compression
    /// (DCC) across every pass that aliases the physical texture.
    pub(crate) fn compatible_with(self, other: TargetDesc) -> bool {
        self.width == other.width
            && self.height == other.height
            && self.layers == other.layers
            && self.format == other.format
            && self.samples == other.samples
            && self.usage.contains(wgpu::TextureUsages::STORAGE_BINDING)
                == other.usage.contains(wgpu::TextureUsages::STORAGE_BINDING)
    }
}

/// Structural key identifying when transient texture allocation & post `Bindings`
/// can be reused even if non-transient-writing passes (e.g. dynamic `LocalFace`,
/// `Cascade`, `Probes`, or pre-graph compute passes) are added or removed.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct TransientLayoutKey {
    pub transient_passes: Vec<FramePass>,
    /// What the passes bind that the graph does not make: the grading table,
    /// the look's palette, canvas and conformed colours, the fog of war's
    /// cells, the line colours. The views themselves, not where they are
    /// kept: a texture that arrives after its stand-in, or takes a freed
    /// slot, is another view in the same place.
    pub bound: Vec<wgpu::TextureView>,
}

impl TransientLayoutKey {
    /// Derives the structural key automatically from a compiled [`GraphPlan`]
    /// using each pass's computed `touches_transients` bit (zero manual
    /// `binds_nothing` enumeration).
    pub fn from_plan(
        passes: &[FramePass],
        plan: &GraphPlan,
        bound: Vec<wgpu::TextureView>,
    ) -> Self {
        let transient_passes = plan
            .order()
            .iter()
            .filter_map(|&idx| {
                let p = passes[idx];
                (plan.touches_transients(idx) || matches!(p, FramePass::BloomUp(_))).then_some(p)
            })
            .collect();
        Self {
            transient_passes,
            bound,
        }
    }
}

/// Why a graph does not compile.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraphError {
    DuplicateTarget(GraphTarget),
    DuplicateBuffer(GraphBuffer),
    DuplicatePass(PassKey),
    MissingTarget { pass: PassKey, target: GraphTarget },
    MissingBuffer { pass: PassKey, buffer: GraphBuffer },
    NeverWritten { target: GraphTarget, pass: PassKey },
    Cycle(Vec<PassKey>),
}

impl fmt::Display for GraphError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GraphError::DuplicateTarget(t) => {
                write!(f, "render graph: target '{}' is declared twice", t.label())
            }
            GraphError::DuplicateBuffer(b) => {
                write!(f, "render graph: buffer '{b:?}' is declared twice")
            }
            GraphError::DuplicatePass(p) => {
                write!(f, "render graph: pass '{}' is declared twice", p.label())
            }
            GraphError::MissingTarget { pass, target } => write!(
                f,
                "render graph: pass '{}' uses target '{}', which is not declared",
                pass.label(),
                target.label()
            ),
            GraphError::MissingBuffer { pass, buffer } => write!(
                f,
                "render graph: pass '{}' uses buffer '{buffer:?}', which is not declared",
                pass.label()
            ),
            GraphError::NeverWritten { target, pass } => write!(
                f,
                "render graph: pass '{}' reads transient target '{}', which no pass writes",
                pass.label(),
                target.label()
            ),
            GraphError::Cycle(passes) => {
                let names: Vec<String> = passes.iter().map(|p| p.label()).collect();
                write!(f, "render graph: cycle {}", names.join(" -> "))
            }
        }
    }
}

impl std::error::Error for GraphError {}
