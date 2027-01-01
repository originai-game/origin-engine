//! Volumetric fog: fog lit as a participating medium.
//!
//! Where the quality draws it ([`crate::RenderQuality::volumetric_fog`]),
//! for a perspective camera above water, the scene's [`crate::Fog`] is
//! lit within this volume using the same column as media.wgsl
//! `media_between`. The medium (volumetric.wgsl): a density per metre plus
//! height fog, scattering its albedo of the sun's and the local lights'
//! light with a Henyey-Greenstein phase, out to [`FOG_REACH`] metres of
//! view depth; light from every side comes from the environment and, where
//! present, probe GI. Unlit air does not glow. Past the reach the fog
//! goes on to what the pixel shows without the grid (`media_between`),
//! with ambient light and cloud-shadowed sunlight, and
//! over the sky as far as the scene's fog covers it ([`crate::Fog::sky`]),
//! the same closed form the fog takes where no volume is drawn.
//! A [`FogVolume`]'s colour is an albedo alone: it takes the light from
//! every side from the environment (the probe GI's where it reaches),
//! evenly.
//!
//! - [`VolumetricMethod::Froxel`] (the default): the graph pass `volumetric`
//!   (two compute dispatches after the shadow passes) lights a froxel grid
//!   over the view by the sun through its cascades and by the clustered
//!   point and rect lights through their shadows and cookies, then sums it
//!   front to back. The grid is one froxel per [`froxel_tile`] pixels of
//!   the frame each way ([`FROXEL_TILE`] at the quality's volumetric step
//!   scale 1: 160 × 90 over 1920 × 1080) and [`FROXEL_SLICES`] slices deep,
//!   made again when the frame's size or the quality changes it. Each
//!   froxel's light is the mean of two depth-stratified samples, jittered
//!   per froxel and per frame, blended into the grid's history (90% kept,
//!   clamped to the neighbouring froxels').
//!   Spots resolve on the pixel ray, with sixteen samples clipped to the
//!   finite cone and drawn equi-angularly about the light (Kulla and
//!   Fajardo 2012), taking extinction from the grid. A subfroxel beam
//!   retains its silhouette instead of disappearing or lighting whole
//!   cuboids.
//! - [`VolumetricMethod::Raymarch`] (asked for with
//!   `RenderDesc::volumetric`): no compute pass; the apply pass marches
//!   each pixel's view ray in 24 jittered steps, lit by the sun through its
//!   cascades and by the first [`RAYMARCH_LIGHTS`] point, spot and rect
//!   lights of each step's cluster through their shadows and cookies. It
//!   has no froxel grid to fill and no slice blur, at the cost of fewer
//!   lights per sample and a per-pixel loop.
//!
//! The scene's fog lies in patches where it asks for them
//! ([`crate::FogPatches`]): a density noise of mean 1 held by the air
//! (volumetric.wgsl `air_density`), which og.Wind carries along and the
//! simulated wind field's gusts, eddies and motors push about, thin and
//! gather (`fields/wind_field.rs`). Near the volume's reach the patches
//! settle to their mean, which is what the closed form draws past it.
//!
//! The froxel grid's inject also fills the light grid the effects' lit
//! media read (froxel_light.rs) where the frame asks for it, alone where no
//! fog is drawn.
//!
//! Both methods composite over opaque surfaces and the sky, before
//! transparents evaluate their media at the depth of each fragment.
//! The bodies of water are in the prepass depth (their own prepass,
//! systems/water/draw.rs), so the fog ends at their surfaces.
//!
//! Under water the same pass draws the water the eye is in
//! ([`Medium::Water`]) instead: the sun's light in it, which the waves
//! focus and whatever stands in the water shadows (volumetric.wgsl
//! `water_in`), reaches the eye as light shafts.

use glam::{DVec2, DVec3, Vec3};

/// How far the volume lights the scene's fog from the eye at least, in view
/// depth: within it the sun's shafts and the local lights; past the frame's
/// reach ([`fog_reach`]) the fog goes on lit in closed form (media.wgsl
/// `media_between`).
pub const FOG_REACH: f32 = 48.0;

/// The farthest a frame's volume reaches, in view depth.
const REACH_LIMIT: f32 = 400.0;

/// How far the volume lights the scene's fog under `sun`, for a camera that
/// draws to `far`: as far as the sun's shadows are drawn
/// ([`crate::DirectionalLight::max_shadow_distance`]), so the fog a shadow
/// crosses is in that shadow wherever the ground under it is; under a sun
/// without shadows, [`FOG_REACH`].
pub(crate) fn fog_reach(sun: &crate::DirectionalLight, far: f32) -> f32 {
    if sun.cast_shadows && sun.intensity > 0.0 {
        sun.max_shadow_distance
            .min(far)
            .clamp(FOG_REACH, REACH_LIMIT)
    } else {
        FOG_REACH
    }
}

/// Fog inside a region (og.FogVolume): its extinction and colour added to
/// the frame's volumetric medium where its shape reaches, lit as that
/// medium is (the sun through its cascades, the local lights through
/// their shadows).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FogVolume {
    /// Where its entity puts it (frame coordinates).
    pub at: og_env::volume::Placement,
    /// Its shape; `None`: no bounds, the fog is everywhere.
    pub volume: Option<og_env::volume::Volume>,
    /// The fog's colour (its albedo's tint).
    pub color: Vec3,
    /// Extinction per metre inside the shape.
    pub density: f32,
    /// The share of the light a scattering event sends on.
    pub scattering: f32,
}

/// The most [`FogVolume`]s one frame draws: the nearest the camera.
pub const FOG_VOLUMES: usize = 16;

impl FogVolume {
    /// A radius about the entity that holds all of it, fade included
    /// (infinite without bounds).
    pub(crate) fn reach(&self) -> f32 {
        let scale = self.at.scale.abs();
        self.volume.map_or(f32::INFINITY, |v| {
            let body = if v.radius > 0.0 {
                v.radius * scale.max_element()
            } else {
                (v.size.abs() * scale * 0.5).length()
            };
            body + v.fade.max(0.0)
        })
    }

    /// Its record in the volume's uniform (volumetric.wgsl `FogVolume`):
    /// the shape as `og_env::volume::Volume::outside` reads it, so the
    /// shader's weight is that function's.
    fn record(&self) -> [[f32; 4]; 4] {
        let scale = self.at.scale.abs();
        let (radius, half, fade) = match self.volume {
            None => (-1.0, Vec3::ZERO, 0.0),
            Some(v) if v.radius > 0.0 => (v.radius * scale.max_element(), Vec3::ZERO, v.fade),
            Some(v) => (0.0, v.size.abs() * scale * 0.5, v.fade),
        };
        [
            self.at.position.extend(radius).to_array(),
            self.at.quaternion.normalize().inverse().to_array(),
            half.extend(fade.max(0.0)).to_array(),
            (self.color.max(Vec3::ZERO) * self.scattering.max(0.0))
                .extend(self.density.max(0.0))
                .to_array(),
        ]
    }
}

/// The volumes of `all` a frame draws from `eye` out to `distance`: those
/// that reach into it, the nearest [`FOG_VOLUMES`], and how many more did.
pub(crate) fn nearest_volumes(
    all: &[FogVolume],
    eye: Vec3,
    distance: f32,
) -> (Vec<FogVolume>, usize) {
    let mut near: Vec<(f32, &FogVolume)> = all
        .iter()
        .filter(|v| v.density > 0.0)
        .map(|v| (((v.at.position - eye).length() - v.reach()).max(0.0), v))
        .filter(|(d, _)| *d < distance)
        .collect();
    near.sort_by(|a, b| a.0.total_cmp(&b.0));
    let dropped = near.len().saturating_sub(FOG_VOLUMES);
    (
        near.into_iter()
            .take(FOG_VOLUMES)
            .map(|(_, v)| *v)
            .collect(),
        dropped,
    )
}

/// How far the volume must reach from `eye` to hold every one of `all`
/// (a scene with fog volumes and no volumetric fog of its own): to the far
/// side of the farthest, at least [`FOG_REACH`].
pub(crate) fn volumes_distance(all: &[FogVolume], eye: Vec3) -> f32 {
    all.iter()
        .map(|v| match v.reach() {
            r if r.is_finite() => (v.at.position - eye).length() + r,
            _ => FOG_REACH,
        })
        .fold(4.0, f32::max)
        .min(REACH_LIMIT)
}

/// How a renderer draws volumetric fog, on every backend (WebGPU, Metal,
/// Vulkan, DX12).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumetricMethod {
    /// A froxel grid lit and integrated in compute (the default).
    Froxel,
    /// A per-pixel raymarch in the apply pass's fragment shader.
    Raymarch,
}

/// The froxel grid's slices deep at
/// [`crate::RenderQuality::volumetric_step_scale`] 1.
pub const FROXEL_SLICES: u32 = 64;
/// The frame's pixels one froxel spans across and down at
/// [`crate::RenderQuality::volumetric_step_scale`] 1 ([`froxel_tile`]): 160
/// × 90 froxels over 1920 × 1080.
pub const FROXEL_TILE: u32 = 12;

/// The frame's pixels one froxel spans each way at `step_scale`
/// ([`crate::RenderQuality::volumetric_step_scale`]): [`FROXEL_TILE`] over
/// the scale's square root (the slices deep take the scale itself), within
/// 10 to 24.
pub(crate) fn froxel_tile(step_scale: f32) -> u32 {
    let scale = if step_scale.is_finite() && step_scale > 0.0 {
        step_scale
    } else {
        1.0
    };
    (FROXEL_TILE as f32 / scale.sqrt())
        .round()
        .clamp(10.0, 24.0) as u32
}

/// The froxel grid over a frame of `size` at `quality`: across, down
/// ([`froxel_tile`] pixels each) and deep
/// ([`crate::RenderQuality::froxel_slices`]).
fn froxel_grid((width, height): (u32, u32), quality: &crate::RenderQuality) -> [u32; 3] {
    let tile = froxel_tile(quality.volumetric_step_scale);
    [
        width.div_ceil(tile).max(1),
        height.div_ceil(tile).max(1),
        quality.froxel_slices(),
    ]
}
/// The raymarch's steps per pixel (at
/// [`crate::RenderQuality::volumetric_step_scale`] 1).
pub const RAYMARCH_STEPS: u32 = 24;
/// The most point, spot and rect lights of a step's cluster that light the
/// raymarch's fog (the first of the cluster's, which keeps the brightest
/// at the camera first): each step evaluates them with their shadows and
/// cookies, so 24 steps × 8 lights bound the fragment's work.
pub const RAYMARCH_LIGHTS: u32 = 8;

/// The lights one sample of the fog is lit by, by method
/// ([`crate::RenderInfo::volumetric_lights`]).
pub(crate) fn lights(method: VolumetricMethod) -> u32 {
    match method {
        VolumetricMethod::Froxel => crate::MAX_CLUSTER_LIGHTS as u32,
        VolumetricMethod::Raymarch => RAYMARCH_LIGHTS,
    }
}

/// What the volumetric pass draws in a frame.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Medium {
    /// The scene's fog, above water (a fog of no density: its fog
    /// volumes' medium), lit out to `reach` metres of view depth.
    Fog { reach: f32 },
    /// The water the eye is under (the frame's fog: `water::Underwater`),
    /// `clearest` what the colour it lets through farthest loses a metre
    /// (`water::Underwater::taken`). The frame's fog draws the water's even
    /// light and dims what is seen through it; the volume adds the sun's own
    /// share of that light as far as it reaches, lit through the waves and
    /// the sun's shadows, and the local lights'.
    Water { clearest: f32 },
}

/// How far the water's volume reaches, in extinction lengths of its
/// clearest colour (what lies past it reaches the eye at under 5 %).
const WATER_REACH: f32 = 3.0;

impl Medium {
    /// The pipeline constants of the fog's pipelines (`water` false) or
    /// the water's: `VOL_WATER` in volumetric.wgsl.
    fn constants(water: bool) -> &'static [(&'static str, f64)] {
        if water {
            &[("VOL_WATER", 1.0)]
        } else {
            &[("VOL_WATER", 0.0)]
        }
    }

    /// Depth through which the main view resolves local light and extinction.
    pub(crate) fn reach(&self) -> f32 {
        match *self {
            Medium::Fog { reach } => reach.max(1.0),
            Medium::Water { clearest } => (WATER_REACH / clearest.max(1e-3)).clamp(4.0, 96.0),
        }
    }
}

/// What the froxels read of the light from every side (volumetric.wgsl
/// `env_in`, `ambient_in`): the irradiance field's buffer, which holds the
/// sky's harmonics and the field's probes, its moments atlas, and the frame
/// group's IBL sampler the cookies and the moments are read with.
pub(crate) struct FroxelAmbient<'a> {
    pub sampler: &'a wgpu::Sampler,
    pub probes: &'a wgpu::Buffer,
    pub moments: &'a wgpu::TextureView,
}

const FROXEL_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct VolUniform {
    extent: [f32; 4],
    grid: [f32; 4],
    local: [u32; 4],
    /// Previous frame unjittered view-projection relative to current origin.
    prev_view_proj: [[f32; 4]; 4],
    /// x: temporal EMA weight (0 when invalid), y: previous max distance,
    /// z: active spot light count (`spot_indices`), w: unused.
    temporal: [f32; 4],
    /// Compact list of active spot light indices (4 x u8 packed per u32, up to
    /// 256 indices), eliminating per-pixel scans over non-spot lights.
    spot_indices: [[u32; 4]; 16],
    air: AirGpu,
    volumes: [[[f32; 4]; 4]; FOG_VOLUMES],
}

/// The air the frame's fog lies in (volumetric.wgsl `Air`): the patches of
/// each fog in it, those that show first, and the simulated field that
/// pushes them about ([`crate::wind_field::WindGrid`]).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct AirGpu {
    patches: [PatchesGpu; crate::FOG_KINDS],
    grid: crate::wind_field::WindGrid,
}

/// volumetric.wgsl `Patches`.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct PatchesGpu {
    /// x: their share of the medium, y: their amount, z: cells per metre
    /// along the ground, w: up.
    shape: [f32; 4],
    /// xyz: the cell the frame's origin lies in.
    at: [f32; 4],
    /// xy: their lean along the ground (x, z), per metre up, z: 1 for dust
    /// the wind blows along.
    lean: [f32; 4],
}

/// The patches' noise repeats after this many cells (volumetric.wgsl
/// AIR_PERIOD): several times the volume's reach.
const AIR_PERIOD: usize = 8;
/// Its texels a cell.
const AIR_TEXELS: usize = 4;
/// Its values' standard deviation (volumetric.wgsl AIR_SPREAD squared).
const AIR_SPREAD: f32 = 0.25;
/// How long a patch takes to become another shape in still air (s).
const AIR_TURNOVER: f64 = 40.0;

/// Where one fog's patches are held. Their noise is a function of cells
/// kilometres of wind away from the world's zero, so a change of their size
/// or lean is taken about the eye: what is round it stays where it is.
#[derive(Clone, Copy, Debug)]
struct HeldPatches {
    id: u32,
    /// Metres a cell along the ground and up.
    size: [f64; 2],
    lean: DVec2,
    /// The cells their changes have added up to.
    base: DVec3,
}

impl HeldPatches {
    /// The cell at the world point `p`, the wind having carried the air
    /// `drift` metres.
    fn cell(&self, p: DVec3, drift: DVec2) -> DVec3 {
        let ground = (DVec2::new(p.x, p.z) - drift - self.lean * p.y) / self.size[0];
        self.base + DVec3::new(ground.x, p.y / self.size[1], ground.y)
    }
}

/// The patches held from frame to frame, by fog.
#[derive(Clone, Debug, Default)]
pub(crate) struct HeldAir(Vec<HeldPatches>);

impl HeldAir {
    /// The frame's air: `patches` seen from `eye` (world), the frame's
    /// origin at `origin`, the wind's drift so far `drift` and the clock
    /// `time` (s).
    fn air(
        &mut self,
        patches: &[crate::FogPatches; crate::FOG_KINDS],
        (eye, origin): (DVec3, DVec3),
        drift: DVec2,
        time: f64,
        grid: crate::wind_field::WindGrid,
    ) -> AirGpu {
        let mut air: AirGpu = bytemuck::Zeroable::zeroed();
        air.grid = grid;
        let mut held = Vec::new();
        let shown = patches.iter().filter(|p| p.shows());
        for (p, gpu) in shown.zip(&mut air.patches) {
            let size = f64::from(p.size.max(1.0));
            let mut now = HeldPatches {
                id: p.id,
                size: [size, size * f64::from(p.tall.max(0.05))],
                lean: p.lean.as_dvec2(),
                base: DVec3::ZERO,
            };
            if let Some(was) = self.0.iter().find(|h| h.id == p.id) {
                now.base = was.cell(eye, drift) - now.cell(eye, drift);
            }
            // (Turning over is a slow rise through the noise.)
            let turned = DVec3::Y * (time / AIR_TURNOVER);
            let at = now.cell(origin, drift) + turned;
            let at = at
                .to_array()
                .map(|c| c.rem_euclid(AIR_PERIOD as f64) as f32);
            *gpu = PatchesGpu {
                shape: [
                    p.share.min(1.0),
                    p.amount.min(1.0),
                    now.size[0].recip() as f32,
                    now.size[1].recip() as f32,
                ],
                at: [at[0], at[1], at[2], 0.0],
                lean: [p.lean.x, p.lean.y, f32::from(p.blown), 0.0],
            };
            held.push(now);
        }
        self.0 = held;
        air
    }
}

/// The patches' noise: one octave of gradient noise, repeating every
/// [`AIR_PERIOD`] cells, about 0 with [`AIR_SPREAD`]. Read from a texture:
/// computed at each froxel it cost as much as the fog's light.
fn air_noise() -> Vec<i8> {
    const SIDE: usize = AIR_PERIOD * AIR_TEXELS;
    let grad = |cell: [usize; 3]| {
        let [x, y, z] = cell.map(|c| (c % AIR_PERIOD) as u32);
        let h = og_core::hash::pcg(x | y << 8 | z << 16);
        let up = 2.0 * og_core::hash::unit24(h) - 1.0;
        let turn = std::f32::consts::TAU * og_core::hash::unit24(og_core::hash::pcg(h));
        let flat = (1.0 - up * up).sqrt();
        Vec3::new(flat * turn.cos(), up, flat * turn.sin())
    };
    let at = |x: usize, y: usize, z: usize| {
        let texel = [x, y, z];
        let f = Vec3::from_array(texel.map(|t| (t % AIR_TEXELS) as f32 + 0.5)) / AIR_TEXELS as f32;
        let u = f * f * f * (f * (f * 6.0 - 15.0) + 10.0);
        (0..8).fold(0.0, |sum, k| {
            let corner = [k & 1, k >> 1 & 1, k >> 2];
            let away = f - Vec3::from_array(corner.map(|c| c as f32));
            let near =
                Vec3::ONE - u + (2.0 * u - Vec3::ONE) * Vec3::from_array(corner.map(|c| c as f32));
            let cell = std::array::from_fn(|i| texel[i] / AIR_TEXELS + corner[i]);
            sum + grad(cell).dot(away) * near.element_product()
        })
    };
    let values: Vec<f32> = (0..SIDE * SIDE * SIDE)
        .map(|i| at(i % SIDE, i / SIDE % SIDE, i / SIDE / SIDE))
        .collect();
    let n = values.len() as f32;
    let mean = values.iter().sum::<f32>() / n;
    let spread = (values.iter().map(|v| (v - mean).powi(2)).sum::<f32>() / n).sqrt();
    let scale = 127.0 * AIR_SPREAD / spread;
    values.iter().map(|v| ((v - mean) * scale) as i8).collect()
}

/// What the patches are read from (volumetric.wgsl `air_density`): the
/// simulated wind field's texture (`fields/wind_field.rs`), their noise and
/// the sampler of both.
struct AirMaps {
    wind: wgpu::TextureView,
    noise: wgpu::TextureView,
    sampler: wgpu::Sampler,
}

impl AirMaps {
    fn new(device: &wgpu::Device, queue: &wgpu::Queue, wind: wgpu::TextureView) -> AirMaps {
        let side = (AIR_PERIOD * AIR_TEXELS) as u32;
        let noise = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("fog patches"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: side,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: wgpu::TextureFormat::R8Snorm,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        crate::traffic::write_texture(
            queue,
            noise.as_image_copy(),
            bytemuck::cast_slice(&air_noise()),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(side),
                rows_per_image: Some(side),
            },
            noise.size(),
        );
        AirMaps {
            wind,
            noise: noise.create_view(&Default::default()),
            sampler: device.create_sampler(&wgpu::SamplerDescriptor {
                label: Some("fog patches"),
                address_mode_u: wgpu::AddressMode::Repeat,
                address_mode_v: wgpu::AddressMode::Repeat,
                address_mode_w: wgpu::AddressMode::Repeat,
                mag_filter: wgpu::FilterMode::Linear,
                min_filter: wgpu::FilterMode::Linear,
                ..Default::default()
            }),
        }
    }

    fn layout(stage: wgpu::ShaderStages) -> [wgpu::BindGroupLayoutEntry; 3] {
        let sampler = wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering);
        [
            entry(9, stage, texture_ty(wgpu::TextureViewDimension::D2, true)),
            entry(10, stage, texture_ty(wgpu::TextureViewDimension::D3, true)),
            entry(11, stage, sampler),
        ]
    }

    fn resources(&self) -> [(u32, wgpu::BindingResource<'_>); 3] {
        [
            (9, wgpu::BindingResource::TextureView(&self.wind)),
            (10, wgpu::BindingResource::TextureView(&self.noise)),
            (11, wgpu::BindingResource::Sampler(&self.sampler)),
        ]
    }
}

#[derive(Clone, PartialEq)]
struct FroxelFrameKey {
    frame: wgpu::Buffer,
    atlas: wgpu::TextureView,
    cookies: wgpu::TextureView,
    sampler: wgpu::Sampler,
    tables: wgpu::Buffer,
    probes: wgpu::Buffer,
    moments: wgpu::TextureView,
    caustics: wgpu::Buffer,
    cloud_shadow: wgpu::TextureView,
}

/// The inject pipelines (volumetric_froxel.wgsl), by what they fill: the
/// fog's grid (`inject`), the water's (`inject` with `VOL_WATER`), the
/// fog's and the light grid from the same samples (`inject_lit`), the light
/// grid alone (`inject_light`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Inject {
    Fog,
    Water,
    FogLit,
    Light,
}

impl Inject {
    const ALL: usize = 4;

    /// What the frame fills: its medium's grid (`Some(water)`), and with
    /// `light` the light grid (never under water).
    fn of(medium: Option<bool>, light: bool) -> Option<Inject> {
        match (medium, light) {
            (Some(true), _) => Some(Inject::Water),
            (Some(false), false) => Some(Inject::Fog),
            (Some(false), true) => Some(Inject::FogLit),
            (None, true) => Some(Inject::Light),
            (None, false) => None,
        }
    }

    fn entry_point(self) -> &'static str {
        match self {
            Inject::Fog | Inject::Water => "inject",
            Inject::FogLit => "inject_lit",
            Inject::Light => "inject_light",
        }
    }

    fn fog(self) -> bool {
        self != Inject::Light
    }

    fn light(self) -> bool {
        matches!(self, Inject::FogLit | Inject::Light)
    }
}

/// The fog's volumes at one size: the scatter volumes, double-buffered for
/// their temporal reprojection, the sum the apply pass reads, and the
/// groups that bind them.
struct FogVolumes {
    scatter: [wgpu::TextureView; 2],
    sum: wgpu::TextureView,
    inject_group: [wgpu::BindGroup; 2],
    integrate_group: [wgpu::BindGroup; 2],
}

struct Froxels {
    frame_layout: wgpu::BindGroupLayout,
    inject_layout: wgpu::BindGroupLayout,
    integrate_layout: wgpu::BindGroupLayout,
    /// The pipeline layout of each [`Inject`]: the fog's group 1, with the
    /// light grid's group 2 where it fills that, and for the light grid
    /// alone `light_vol` as group 1.
    inject_pipeline: [wgpu::PipelineLayout; Inject::ALL],
    /// The inject pipeline of each [`Inject`], made on the first frame
    /// that fills it.
    inject: [Option<Compute>; Inject::ALL],
    integrate: Compute,
    /// The fog's volumes, made on the first frame that draws fog.
    fog: Option<FogVolumes>,
    /// The light grid (froxel_light.rs).
    light: crate::froxel_light::LightGrid,
    /// `inject_light`'s group 1: the volume's uniform and the history's
    /// sampler.
    light_vol: wgpu::BindGroup,
    /// What this frame fills.
    now: Option<Inject>,
    /// Active ping-pong index (0 or 1) of the fog's scatter written this
    /// frame.
    phase: usize,
    prev_distance: f32,
    /// The frame the fog's volumes were last drawn in, and whether they
    /// held the water.
    fog_drawn: Option<(u64, bool)>,
    frame_cache: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<FroxelFrameKey>>,
    /// The volumes' size ([`froxel_grid`]).
    grid: [u32; 3],
    sampler: wgpu::Sampler,
}

type Compute = crate::deferred::Deferred<wgpu::ComputePipeline>;
pub(super) type Apply = crate::deferred::Deferred<wgpu::RenderPipeline>;

/// Aerial perspective and fog both blend transmittance and scattered light
/// directly into Main, keeping its depth and reactive attachments intact.
pub(super) fn apply_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    (label, vs, fs): (&'static str, &'static str, &'static str),
    constants: &[(&'static str, f64)],
    attached_samples: Option<u32>,
) -> Apply {
    use crate::deferred::{OwnedFragmentState, OwnedRenderPipelineDesc, Start};
    // colour × transmittance + in-scattered light.
    let blend = Some(wgpu::BlendState {
        color: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::One,
            dst_factor: wgpu::BlendFactor::SrcAlpha,
            operation: wgpu::BlendOperation::Add,
        },
        alpha: wgpu::BlendComponent {
            src_factor: wgpu::BlendFactor::Zero,
            dst_factor: wgpu::BlendFactor::One,
            operation: wgpu::BlendOperation::Add,
        },
    });
    // Beside the reactive target, which the fog leaves (post/reactive.rs).
    let (samples, reactive) = crate::post::reactive::split(attached_samples.unwrap_or(1), blend);
    let targets = [
        Some(wgpu::ColorTargetState {
            format: crate::HDR_FORMAT,
            blend,
            write_mask: wgpu::ColorWrites::ALL,
        }),
        reactive.clone(),
    ];
    let pipeline = Apply::from_render_desc(
        device,
        OwnedRenderPipelineDesc {
            label: label.into(),
            layout: Some(layout.clone()),
            vertex_module: module.clone(),
            vertex_entry: vs.into(),
            vertex_buffers: vec![],
            vertex_overrides: vec![],
            primitive: Default::default(),
            // Runs directly inside the open Main render pass (which binds
            // DEPTH_FORMAT) without ending and reopening the MSAA HDR pass.
            depth_stencil: attached_samples.map(|_| wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(false),
                depth_compare: Some(wgpu::CompareFunction::Always),
                stencil: wgpu::StencilState::default(),
                bias: wgpu::DepthBiasState::default(),
            }),
            multisample: wgpu::MultisampleState {
                count: samples,
                ..Default::default()
            },
            fragment: Some(OwnedFragmentState {
                module: module.clone(),
                entry_point: fs.into(),
                overrides: constants.iter().map(|&(k, v)| (k.into(), v)).collect(),
                targets: targets[..1 + usize::from(reactive.is_some())].to_vec(),
            }),
            multiview_mask: None,
        },
    );
    pipeline.start();
    pipeline
}

/// A froxel compute pipeline at `entry_point` of the module.
fn compute_pipeline(
    device: &wgpu::Device,
    module: &wgpu::ShaderModule,
    layout: &wgpu::PipelineLayout,
    label: &'static str,
    entry_point: &'static str,
    constants: &[(&'static str, f64)],
) -> Compute {
    Compute::from_compute_desc(
        device,
        crate::deferred::OwnedComputePipelineDesc {
            label: label.into(),
            layout: Some(layout.clone()),
            module: module.clone(),
            entry_point: entry_point.into(),
            overrides: constants.iter().map(|&(k, v)| (k.into(), v)).collect(),
        },
    )
}

impl Froxels {
    /// The grid's layouts and the integrate pipeline (the inject pipelines
    /// are made as frames fill them: [`Volumetric::ensure`]; the volumes as
    /// frames draw them).
    fn new(
        device: &wgpu::Device,
        module: &wgpu::ShaderModule,
        uniform: &wgpu::Buffer,
        grid: [u32; 3],
    ) -> Froxels {
        let compute = wgpu::ShaderStages::COMPUTE;
        let table_ty = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only: true },
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let frame_layout_c = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("volumetric frame"),
            entries: &[
                entry(0, compute, uniform_ty()),
                // The shadow atlas, its comparison sampler and the cookies
                // (shadow_atlas.rs, area.rs).
                crate::shadow_atlas::atlas_layout_entry(1, compute),
                crate::shadow_atlas::compare_layout_entry(2, compute),
                crate::area::cookie_layout_entry(compute),
                // The field's moments (field_moments.rs, `ambient_in`).
                crate::field_moments::layout_entry(4, compute),
                entry(
                    6,
                    compute,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                // The light tables (clusters.rs) and the light from every side
                // (volumetric.wgsl `env_in`, `ambient_in`): the probe buffer
                // with the sky's harmonics and the probe GI.
                entry(7, compute, table_ty),
                entry(8, compute, table_ty),
                // The water's light (caustics.wgsl `water_focus`).
                entry(10, compute, uniform_ty()),
                // The clouds' shadow (frame.wgsl `cloud_shadow`).
                crate::clouds::CloudShadow::layout_entry(12, compute),
            ],
        });
        let inject_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("volumetric inject"),
            entries: &{
                let [wind, noise, air_sampler] = AirMaps::layout(compute);
                [
                    entry(0, compute, uniform_ty()),
                    storage_3d(1),
                    entry(7, compute, texture_ty(wgpu::TextureViewDimension::D3, true)),
                    entry(
                        8,
                        compute,
                        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    ),
                    wind,
                    noise,
                    air_sampler,
                ]
            },
        });
        let integrate_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("volumetric integrate"),
            entries: &[
                entry(0, compute, uniform_ty()),
                entry(
                    2,
                    compute,
                    texture_ty(wgpu::TextureViewDimension::D3, false),
                ),
                storage_3d(3),
            ],
        });
        // `inject_light`'s group 1: the uniform and the history's sampler.
        let light_vol_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("volumetric light"),
            entries: &[
                entry(0, compute, uniform_ty()),
                entry(
                    8,
                    compute,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let light = crate::froxel_light::LightGrid::new(device);
        let layout = |label, groups: &[&wgpu::BindGroupLayout]| {
            let layouts: Vec<_> = std::iter::once(&frame_layout_c)
                .chain(groups.iter().copied())
                .map(Some)
                .collect();
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some(label),
                bind_group_layouts: &layouts,
                immediate_size: 0,
            })
        };
        let inject_pipeline = [
            layout("volumetric inject", &[&inject_layout]),
            layout("volumetric inject", &[&inject_layout]),
            layout("volumetric inject lit", &[&inject_layout, &light.layout]),
            layout(
                "volumetric inject light",
                &[&light_vol_layout, &light.layout],
            ),
        ];
        // The integrate pass reads no medium.
        let integrate = compute_pipeline(
            device,
            module,
            &layout("volumetric integrate", &[&integrate_layout]),
            "volumetric integrate",
            "integrate",
            &[],
        );
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("froxels"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        let light_vol = bind_at(
            device,
            "volumetric light",
            &light_vol_layout,
            &[
                (0, uniform.as_entire_binding()),
                (8, wgpu::BindingResource::Sampler(&sampler)),
            ],
        );
        Froxels {
            frame_layout: frame_layout_c,
            inject_layout,
            integrate_layout,
            inject_pipeline,
            inject: [None, None, None, None],
            integrate,
            fog: None,
            light,
            light_vol,
            now: None,
            phase: 0,
            prev_distance: 0.0,
            fog_drawn: None,
            frame_cache: Default::default(),
            grid,
            sampler,
        }
    }
}

impl FogVolumes {
    /// The fog's volumes at `grid` and their groups.
    fn new(
        device: &wgpu::Device,
        f: &Froxels,
        uniform: &wgpu::Buffer,
        air: &AirMaps,
    ) -> FogVolumes {
        let scatter = [
            froxel_volume(device, "froxel scatter 0", f.grid),
            froxel_volume(device, "froxel scatter 1", f.grid),
        ];
        let sum = froxel_volume(device, "froxel sum", f.grid);
        let inject_group = std::array::from_fn(|p| {
            let [wind, noise, air_sampler] = air.resources();
            bind_at(
                device,
                "volumetric inject",
                &f.inject_layout,
                &[
                    (0, uniform.as_entire_binding()),
                    (1, wgpu::BindingResource::TextureView(&scatter[p])),
                    (7, wgpu::BindingResource::TextureView(&scatter[1 - p])),
                    (8, wgpu::BindingResource::Sampler(&f.sampler)),
                    wind,
                    noise,
                    air_sampler,
                ],
            )
        });
        let integrate_group = std::array::from_fn(|p| {
            bind_at(
                device,
                "volumetric integrate",
                &f.integrate_layout,
                &[
                    (0, uniform.as_entire_binding()),
                    (2, wgpu::BindingResource::TextureView(&scatter[p])),
                    (3, wgpu::BindingResource::TextureView(&sum)),
                ],
            )
        });
        FogVolumes {
            scatter,
            sum,
            inject_group,
            integrate_group,
        }
    }
}

/// A froxel volume of `grid` (across, down, deep).
fn froxel_volume(device: &wgpu::Device, label: &str, grid: [u32; 3]) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: grid[0],
                height: grid[1],
                depth_or_array_layers: grid[2],
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D3,
            format: FROXEL_FORMAT,
            usage: wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
}

/// Saved froxel temporal histories and the fog's held patches, for [`crate::Renderer::save_state`].
#[derive(Default)]
pub(crate) struct VolumetricSave {
    fog: Option<crate::GpuCopy>,
    fog_water: bool,
    phase: usize,
    prev_distance: f32,
    light: Option<crate::GpuCopy>,
    held: HeldAir,
}

impl VolumetricSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.fog.as_ref().map_or(0, crate::GpuCopy::bytes)
            + self.light.as_ref().map_or(0, crate::GpuCopy::bytes)
    }
}

/// The renderer's volumetric fog: made on the first frame that has it.
pub(crate) struct Volumetric {
    pub method: VolumetricMethod,
    uniform: wgpu::Buffer,
    /// The simulated wind field's texture (`fields/wind_field.rs`).
    wind: wgpu::TextureView,
    /// Made with the module.
    air: Option<AirMaps>,
    held: HeldAir,
    froxels: Option<Froxels>,
    apply_layout: wgpu::BindGroupLayout,
    apply_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(wgpu::TextureView, Option<wgpu::TextureView>)>,
    >,
    /// The module and the apply pipeline's layout, made on first use.
    module: Option<(wgpu::ShaderModule, wgpu::PipelineLayout)>,
    /// The apply pipeline of the fog and of the water, indexed by
    /// `[water as usize][marked as usize]` (`marked` binds reactive slot 1
    /// with `ColorWrites::EMPTY` so `MainTargetConfig::HdrWithReactive` stays
    /// open continuously across water + volumetric fog + overlays).
    apply: [[Option<Apply>; 2]; 2],
    /// Sample count the `apply` pipelines were compiled for.
    apply_samples: u32,
    /// How far the last prepared frame's volume draws its medium (0: not drawn).
    froxel_distance: f32,
    /// The light grid's reach this frame (0: not filled).
    light_reach: f32,
    /// Whether the frame's medium is the water.
    water: bool,
    /// The lit features the renderer is made without (pipeline_features.rs).
    off: crate::pipeline_features::Features,
    /// Whether it has said that more fog volumes reach the view than it draws.
    warned_volumes: bool,
}

/// A bind group of `(binding, resource)` pairs (layouts whose bindings
/// skip numbers).
pub(crate) fn bind_at(
    device: &wgpu::Device,
    label: &str,
    layout: &wgpu::BindGroupLayout,
    resources: &[(u32, wgpu::BindingResource)],
) -> wgpu::BindGroup {
    let entries: Vec<_> = resources
        .iter()
        .map(|(binding, r)| wgpu::BindGroupEntry {
            binding: *binding,
            resource: r.clone(),
        })
        .collect();
    device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: Some(label),
        layout,
        entries: &entries,
    })
}

fn storage_3d(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FROXEL_FORMAT,
            view_dimension: wgpu::TextureViewDimension::D3,
        },
        count: None,
    }
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn uniform_ty() -> wgpu::BindingType {
    wgpu::BindingType::Buffer {
        ty: wgpu::BufferBindingType::Uniform,
        has_dynamic_offset: false,
        min_binding_size: None,
    }
}

fn texture_ty(dim: wgpu::TextureViewDimension, filterable: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: dim,
        multisampled: false,
    }
}

/// The module's source for a method (`froxel`: the froxel entry points,
/// else the raymarch's).
pub(crate) fn source(froxel: bool) -> String {
    format!(
        "{}{}{}{}{}{}{}{}{}",
        crate::FRAME_WGSL,
        crate::clusters::wgsl(),
        crate::LIGHTING_WGSL,
        crate::AREA_WGSL,
        og_render_data::shader_source::NO_CONTACT,
        wgsl!("water_lamps.wgsl"),
        wgsl!("weather_lee.wgsl"),
        wgsl!("volumetric.wgsl"),
        if froxel {
            wgsl!("volumetric_froxel.wgsl").to_string()
        } else {
            format!(
                "const RAYMARCH_LIGHTS: u32 = {RAYMARCH_LIGHTS}u;\n{}",
                wgsl!("volumetric_raymarch.wgsl")
            )
        }
    )
}

impl Volumetric {
    /// GPU bytes of the froxel volumes and the light grid, when made.
    pub(crate) fn bytes(&self) -> u64 {
        self.froxels.as_ref().map_or(0, |f| {
            f.light.bytes()
                + f.fog.as_ref().map_or(0, |v| {
                    crate::gpu::texture::view_bytes(&v.scatter[0])
                        + crate::gpu::texture::view_bytes(&v.scatter[1])
                        + crate::gpu::texture::view_bytes(&v.sum)
                })
        })
    }
}

impl Volumetric {
    /// `off`: the lit features the renderer is made without
    /// (pipeline_features.rs), out of its module.
    pub fn new(
        device: &wgpu::Device,
        method: VolumetricMethod,
        off: crate::pipeline_features::Features,
        wind: wgpu::TextureView,
    ) -> Volumetric {
        let froxel = method == VolumetricMethod::Froxel;
        let fragment = wgpu::ShaderStages::FRAGMENT;
        let mut entries = vec![
            entry(0, fragment | wgpu::ShaderStages::COMPUTE, uniform_ty()),
            entry(
                4,
                fragment,
                texture_ty(wgpu::TextureViewDimension::D2, false),
            ),
        ];
        entries.extend(AirMaps::layout(fragment));
        if froxel {
            entries.push(entry(
                5,
                fragment,
                texture_ty(wgpu::TextureViewDimension::D3, true),
            ));
            entries.push(entry(
                6,
                fragment,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ));
        }
        let apply_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("volumetric apply"),
            entries: &entries,
        });
        Volumetric {
            method,
            uniform: crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("volumetric"),
                    size: std::mem::size_of::<VolUniform>() as u64,
                    usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            ),
            wind,
            air: None,
            held: HeldAir::default(),
            froxels: None,
            apply_layout,
            apply_cache: Default::default(),
            module: None,
            apply: [[None, None], [None, None]],
            apply_samples: 1,
            froxel_distance: 0.0,
            light_reach: 0.0,
            water: false,
            off,
            warned_volumes: false,
        }
    }

    /// The integrated 3D froxel volume view, max distance, and slice count when
    /// the froxel grid is available for forward volumetric fog sampling in FX.
    pub(crate) fn froxel_info(&self) -> Option<(&wgpu::TextureView, f32, u32)> {
        let f = self.froxels.as_ref()?;
        let fog = f.fog.as_ref()?;
        (self.froxel_distance > 0.0).then_some((&fog.sum, self.froxel_distance, f.grid[2]))
    }

    /// The air the scene's fog lies in this frame ([`HeldAir`]).
    pub(crate) fn air(
        &mut self,
        scene: &crate::RenderScene,
        previous: Option<crate::wind::WindSample>,
        grid: crate::wind_field::WindGrid,
    ) -> AirGpu {
        let origin = scene.frame.origin.as_dvec3();
        let eye = origin + scene.frame.camera.position.as_dvec3();
        let even = [crate::FogPatches::NONE; crate::FOG_KINDS];
        let patches = scene.atmosphere.fog.map_or(even, |f| f.patches);
        let drift = crate::wind::WindSample::drawn(scene, previous).drift();
        let time = scene.frame.render_time_s();
        self.held.air(&patches, (eye, origin), drift, time, grid)
    }

    /// How far the last prepared frame's volume draws its medium, in view
    /// depth: 0 where it draws none, as while its pipelines are being made.
    /// The closed form starts there (media.wgsl `volume_end`), so what the
    /// volume does not draw is never left without fog.
    pub(crate) fn reach(&self) -> f32 {
        self.froxel_distance
    }

    /// The patches' noise, made on first use: what a medium of the effects
    /// reads its own from (effect_noise.wgsl).
    pub(crate) fn noise(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
    ) -> &wgpu::TextureView {
        let wind = &self.wind;
        &(self.air)
            .get_or_insert_with(|| AirMaps::new(device, queue, wind.clone()))
            .noise
    }

    /// The light grid the effects' lit media read (froxel_light.rs), once
    /// made: what their group binds (froxel_light.wgsl `fx_light_grid`).
    pub(crate) fn light_grid(&self) -> Option<&wgpu::TextureView> {
        self.froxels.as_ref()?.light.view()
    }

    /// The light grid's reach in view depth when the last prepared frame
    /// fills it (the frame uniform's `vol_light`).
    pub(crate) fn light_reach(&self) -> Option<f32> {
        (self.light_reach > 0.0).then_some(self.light_reach)
    }

    /// Forgets the froxel and light-grid temporal histories (camera cut,
    /// resize, scene switch).
    pub(crate) fn reset(&mut self) {
        if let Some(f) = &mut self.froxels {
            f.fog_drawn = None;
            f.light.reset();
        }
    }

    /// Copies the froxel and light-grid histories on the GPU for `frame`.
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
        frame: u64,
    ) -> VolumetricSave {
        let Some(f) = &self.froxels else {
            return VolumetricSave {
                held: self.held.clone(),
                ..Default::default()
            };
        };
        let fog_water = f
            .fog_drawn
            .and_then(|(drawn, water)| (drawn + 1 == frame).then_some(water));
        let fog = fog_water.and_then(|_| {
            f.fog.as_ref().map(|v| {
                crate::GpuCopy::of(
                    device,
                    encoder,
                    &[v.scatter[0].texture(), v.scatter[1].texture()],
                    &[],
                )
            })
        });
        let light = f.light.save(device, encoder, frame);
        VolumetricSave {
            fog,
            fog_water: fog_water.unwrap_or(false),
            phase: f.phase,
            prev_distance: f.prev_distance,
            light,
            held: self.held.clone(),
        }
    }

    /// Restores [`Volumetric::save`]'s histories for `frame`; true when every
    /// saved volume came back (or none was saved).
    pub(crate) fn restore(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        saved: &VolumetricSave,
        frame: u64,
    ) -> bool {
        self.reset();
        self.held = saved.held.clone();
        let mut whole = true;
        if let Some(copy) = &saved.fog {
            if let Some(f) = &mut self.froxels
                && let Some(v) = &f.fog
                && copy.back(
                    encoder,
                    &[v.scatter[0].texture(), v.scatter[1].texture()],
                    &[],
                )
            {
                f.phase = saved.phase;
                f.prev_distance = saved.prev_distance;
                f.fog_drawn = Some((frame.wrapping_sub(1), saved.fog_water));
            } else {
                whole = false;
            }
        }
        if let Some(copy) = &saved.light {
            if let Some(f) = &mut self.froxels
                && f.light.restore_grid(encoder, copy)
            {
                f.prev_distance = saved.prev_distance;
                f.light.set_filled(Some(frame.wrapping_sub(1)));
            } else {
                whole = false;
            }
        }
        whole
    }

    /// Makes the module, the froxel grid's layouts (of `grid`) and the
    /// pipelines of the medium (`Some(water)`; `None`: no medium drawn) and
    /// of what the inject fills (`inject`) on first use; `frame_layout`:
    /// the lit frame group's.
    fn ensure(
        &mut self,
        (device, queue): (&wgpu::Device, &wgpu::Queue),
        frame_layout: &wgpu::BindGroupLayout,
        (medium, inject): (Option<bool>, Option<Inject>),
        samples: u32,
        grid: [u32; 3],
    ) {
        let froxel = self.method == VolumetricMethod::Froxel;
        if self.module.is_none() {
            let label = if froxel {
                "volumetric"
            } else {
                "volumetric raymarch"
            };
            let module = crate::unbounded_shader(device, label, self.off.leave_out(source(froxel)));
            let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("volumetric apply"),
                bind_group_layouts: &[Some(frame_layout), Some(&self.apply_layout)],
                immediate_size: 0,
            });
            self.noise(device, queue);
            if froxel {
                self.froxels = Some(Froxels::new(device, &module, &self.uniform, grid));
            }
            self.module = Some((module, layout));
        }
        let Some((module, layout)) = &self.module else {
            return;
        };
        let want_marked = samples & crate::post::reactive::MARKED != 0;
        let base_samples = samples & !crate::post::reactive::MARKED;
        if self.apply_samples != base_samples {
            self.apply = [[None, None], [None, None]];
            self.apply_samples = base_samples;
        }
        if let Some(water) = medium {
            let slot = &mut self.apply[water as usize];
            let entries = (
                "volumetric apply",
                "vs_volumetric",
                if froxel { "fs_froxel" } else { "fs_raymarch" },
            );
            if slot[0].is_none() {
                slot[0] = Some(apply_pipeline(
                    device,
                    module,
                    layout,
                    entries,
                    Medium::constants(water),
                    Some(base_samples),
                ));
            }
            if want_marked && slot[1].is_none() {
                slot[1] = Some(apply_pipeline(
                    device,
                    module,
                    layout,
                    entries,
                    Medium::constants(water),
                    Some(1 | crate::post::reactive::MARKED),
                ));
            }
        }
        if let (Some(f), Some(inject)) = (&mut self.froxels, inject)
            && f.inject[inject as usize].is_none()
        {
            f.inject[inject as usize] = Some(compute_pipeline(
                device,
                module,
                &f.inject_pipeline[inject as usize],
                "volumetric inject",
                inject.entry_point(),
                Medium::constants(inject == Inject::Water),
            ));
        }
    }

    /// Asks for what fog with something lit falling in it is drawn with at
    /// each of `samples`, as [`Self::prepare`] does for its frame.
    pub(crate) fn ask_fog(
        &mut self,
        on: (&wgpu::Device, &wgpu::Queue),
        frame_layout: &wgpu::BindGroupLayout,
        samples: &[u32],
        size: (u32, u32),
        quality: &crate::RenderQuality,
    ) {
        use crate::deferred::Start;
        let froxel = self.method == VolumetricMethod::Froxel;
        let inject = Inject::of(
            Some(false),
            froxel && quality.effects > crate::QualityPreset::Low,
        );
        let grid = froxel_grid(size, quality);
        for &samples in samples {
            let wanted = (Some(false), inject);
            self.ensure(on, frame_layout, wanted, samples, grid);
        }
        self.apply[0].iter().flatten().for_each(Start::start);
        if let Some(f) = &self.froxels {
            f.integrate.start();
            f.inject.iter().flatten().for_each(Start::start);
        }
    }

    /// Writes the frame's medium (`None`: none drawn), with the fog
    /// volumes of `local` nearest `eye` in the scene's fog (the air past
    /// the volume covers the sky by [`crate::Fog::sky`]), and with `light`
    /// fills the light grid (froxel_light.rs: on the froxel grid, never
    /// under water; out to [`FOG_REACH`] without a medium); `size`: the HDR
    /// target's. Another froxel grid at `size` and `quality`
    /// ([`froxel_grid`]) makes its volumes again. `frame` is the frame
    /// drawn, which says whether a history is the frame before's; `turn`
    /// turns the froxels' jitter ([`crate::Renderer::phase`]: a capture's
    /// starts at 0 whatever was drawn before it).
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        frame_layout: &wgpu::BindGroupLayout,
        (medium, light): (Option<&Medium>, bool),
        (local, eye, air): (&[FogVolume], Vec3, AirGpu),
        size: (u32, u32),
        samples: u32,
        (frame, turn): (u64, u64),
        quality: &crate::RenderQuality,
        prev_view_proj: glam::Mat4,
        temporal_ok: bool,
        spot_list: &[u8],
    ) {
        let water = medium.map(|m| matches!(m, Medium::Water { .. }));
        self.water = water == Some(true);
        let inject = Inject::of(water, light && self.method == VolumetricMethod::Froxel);
        let grid = froxel_grid(size, quality);
        self.ensure(
            (device, queue),
            frame_layout,
            (water, inject),
            samples,
            grid,
        );
        // Ask for every pipeline the frame's volume takes before touching
        // either temporal history. Until all are made it draws none of it
        // ([`Volumetric::reach`]), and the fog keeps its closed form from the
        // eye. A light-only frame needs neither the integration nor the apply.
        let apply_ready = water.is_none_or(|water| {
            self.apply[usize::from(water)]
                .iter()
                .flatten()
                .filter(|p| p.ready().is_none())
                .count()
                == 0
        });
        let kernels_ready = match (&self.froxels, inject) {
            (Some(f), Some(kind)) => {
                let inject = f.inject[kind as usize].as_ref().expect("ensured").ready();
                let integrate = !kind.fog() || f.integrate.ready().is_some();
                inject.is_some() && integrate
            }
            _ => true,
        };
        if !apply_ready || !kernels_ready {
            if let Some(f) = &mut self.froxels {
                f.now = None;
            }
            self.froxel_distance = 0.0;
            self.light_reach = 0.0;
            return;
        }
        let distance = medium.map_or(FOG_REACH, Medium::reach);
        self.froxel_distance = if medium.is_some() { distance } else { 0.0 };
        self.light_reach = 0.0;
        let mut temporal_blend = 0.0f32;
        let mut light_blend = 0.0f32;
        let mut prev_distance = distance;
        if let Some(f) = &mut self.froxels {
            if f.grid != grid {
                f.grid = grid;
                f.fog = None;
                f.fog_drawn = None;
            }
            f.now = inject;
            if inject.is_some_and(Inject::fog) {
                if f.fog.is_none() {
                    let air = self.air.as_ref().expect("made with the module");
                    let volumes = FogVolumes::new(device, f, &self.uniform, air);
                    f.fog = Some(volumes);
                }
                if temporal_ok && f.fog_drawn == Some((frame.wrapping_sub(1), self.water)) {
                    f.phase ^= 1;
                    temporal_blend = 0.90;
                }
                f.fog_drawn = Some((frame, self.water));
            }
            if inject.is_some_and(Inject::light) {
                f.light.ensure(device, grid);
                light_blend = f.light.fill(frame, temporal_ok);
                self.light_reach = distance;
            }
            // Either history is the frame before's, drawn at its distance.
            if temporal_blend > 0.0 || light_blend > 0.0 {
                prev_distance = f.prev_distance;
            }
            f.prev_distance = distance;
        }
        // The water's medium is the water alone.
        let (near, dropped) = match medium {
            Some(Medium::Fog { .. }) => nearest_volumes(local, eye, distance),
            _ => (Vec::new(), 0),
        };
        if dropped > 0 && !self.warned_volumes {
            self.warned_volumes = true;
            log::warn!(
                "og-render: {} og.FogVolume regions reach into the view; the nearest {FOG_VOLUMES} are drawn",
                near.len() + dropped
            );
        }
        let mut volumes = [[[0.0; 4]; 4]; FOG_VOLUMES];
        for (slot, v) in volumes.iter_mut().zip(&near) {
            *slot = v.record();
        }
        let mut spot_indices = [[0u32; 4]; 16];
        let spot_count = spot_list.len().min(256);
        for (k, &idx) in spot_list[..spot_count].iter().enumerate() {
            let word = k / 4;
            let shift = (k % 4) * 8;
            spot_indices[word / 4][word % 4] |= u32::from(idx) << shift;
        }
        let u = VolUniform {
            extent: [
                distance,
                quality.raymarch_steps() as f32,
                size.0 as f32,
                size.1 as f32,
            ],
            grid: [
                grid[0] as f32,
                grid[1] as f32,
                grid[2] as f32,
                (turn % 64) as f32,
            ],
            local: [near.len() as u32, 0, 0, 0],
            prev_view_proj: prev_view_proj.to_cols_array_2d(),
            temporal: [
                temporal_blend,
                prev_distance,
                spot_count as f32,
                light_blend,
            ],
            spot_indices,
            air,
            volumes,
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&u));
    }

    /// The froxel dispatches (nothing with the raymarch): after the
    /// shadow passes, whose maps they read. The fog's inject and integrate,
    /// or the light grid's inject alone, which then copies the grid it
    /// wrote over the one the effects read.
    #[allow(clippy::too_many_arguments)]
    pub fn encode_froxels(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame: &wgpu::Buffer,
        (atlas, compare, cookies): (&wgpu::TextureView, &wgpu::Sampler, &wgpu::TextureView),
        tables: &wgpu::Buffer,
        ambient: &FroxelAmbient<'_>,
        (caustics, cloud_shadow): (&wgpu::Buffer, &wgpu::TextureView),
    ) {
        let Some(f) = &self.froxels else {
            return;
        };
        let Some(inject) = f.now else {
            return;
        };
        let Some(inject_pipeline) = &f.inject[inject as usize] else {
            return;
        };
        let key = FroxelFrameKey {
            frame: frame.clone(),
            atlas: atlas.clone(),
            cookies: cookies.clone(),
            sampler: ambient.sampler.clone(),
            tables: tables.clone(),
            probes: ambient.probes.clone(),
            moments: ambient.moments.clone(),
            caustics: caustics.clone(),
            cloud_shadow: cloud_shadow.clone(),
        };
        let mut frame_cache = f.frame_cache.borrow_mut();
        let frame_group = frame_cache.get_or_insert_with(key, || {
            bind_at(
                device,
                "volumetric frame",
                &f.frame_layout,
                &[
                    (0, frame.as_entire_binding()),
                    (1, wgpu::BindingResource::TextureView(atlas)),
                    (2, wgpu::BindingResource::Sampler(compare)),
                    (4, wgpu::BindingResource::TextureView(ambient.moments)),
                    (6, wgpu::BindingResource::Sampler(ambient.sampler)),
                    (7, tables.as_entire_binding()),
                    (8, ambient.probes.as_entire_binding()),
                    (10, caustics.as_entire_binding()),
                    (12, wgpu::BindingResource::TextureView(cloud_shadow)),
                    (13, wgpu::BindingResource::TextureView(cookies)),
                ],
            )
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("volumetric"),
            timestamp_writes: None,
        });
        pass.set_bind_group(0, frame_group, &[]);
        pass.set_pipeline(inject_pipeline.wait());
        let fog = f.fog.as_ref().filter(|_| inject.fog());
        match fog {
            Some(fog) => pass.set_bind_group(1, &fog.inject_group[f.phase], &[]),
            None => pass.set_bind_group(1, &f.light_vol, &[]),
        }
        if inject.light()
            && let Some(group) = f.light.group()
        {
            pass.set_bind_group(2, group, &[]);
        }
        let [x, y, slices] = f.grid;
        pass.dispatch_workgroups(x.div_ceil(8), y.div_ceil(8), slices);
        if let Some(fog) = fog {
            pass.set_pipeline(f.integrate.wait());
            pass.set_bind_group(1, &fog.integrate_group[f.phase], &[]);
            pass.dispatch_workgroups(x.div_ceil(8), y.div_ceil(8), 1);
        }
        drop(pass);
        if inject.light() {
            f.light.copy(encoder);
        }
    }

    /// Blends the volume over the open Main pass's HDR attachment at the
    /// depths of `depth` (the prepass's view depth) without splitting the pass.
    pub fn draw_apply(
        &self,
        device: &wgpu::Device,
        pass: &mut wgpu::RenderPass<'_>,
        frame_group: &wgpu::BindGroup,
        depth: &wgpu::TextureView,
        marked: bool,
    ) {
        let Some(pipeline) = &self.apply[self.water as usize][usize::from(marked)] else {
            return;
        };
        if self.froxel_distance == 0.0 {
            return;
        }
        let Some(pipeline) = pipeline.ready() else {
            return;
        };
        let froxels = self
            .froxels
            .as_ref()
            .and_then(|f| Some((f.fog.as_ref()?, &f.sampler)));
        let key = (depth.clone(), froxels.map(|(fog, _)| fog.sum.clone()));
        let mut cache = self.apply_cache.borrow_mut();
        let group = cache.get_or_insert_with(key, || {
            let mut resources = vec![
                (0, self.uniform.as_entire_binding()),
                (4, wgpu::BindingResource::TextureView(depth)),
            ];
            resources.extend(self.air.iter().flat_map(AirMaps::resources));
            if let Some((fog, sampler)) = froxels {
                resources.push((5, wgpu::BindingResource::TextureView(&fog.sum)));
                resources.push((6, wgpu::BindingResource::Sampler(sampler)));
            }
            bind_at(device, "volumetric apply", &self.apply_layout, &resources)
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, frame_group, &[]);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
    }
}

#[test]
fn a_fogs_patches_stay_round_the_eye_while_it_changes_shape() {
    let wind = DVec2::new(5.4, -2.6);
    let eye = DVec3::new(812.0, 31.0, -4_300.0);
    let fog = |id, share, size: f32, lean: f32, tall| crate::FogPatches {
        id,
        share,
        amount: 0.8,
        size,
        lean: glam::Vec2::new(lean, -0.3 * lean),
        tall,
        blown: false,
    };
    let none = crate::FogPatches::NONE;
    // Half an hour of wind, then the eye's fog leans and grows as another
    // comes in, the frame's origin moving under it.
    let mut held = HeldAir::default();
    let mut last: Option<DVec3> = None;
    for frame in 0..240 {
        let time = 1_800.0 + f64::from(frame) / 60.0;
        let t = frame as f32 / 240.0;
        let origin = if frame < 100 {
            DVec3::ZERO
        } else {
            DVec3::new(1_024.0, 0.0, -4_096.0)
        };
        let shown = [
            fog(7, 1.0 - 0.5 * t, 40.0 + 10.0 * t, t, 3.0),
            fog(9, 0.5 * t, 90.0, 0.0, 0.4),
            none,
        ];
        let air = held.air(
            &shown,
            (eye, origin),
            wind * time,
            time,
            bytemuck::Zeroable::zeroed(),
        );
        let p = air.patches[0];
        let rel = eye - origin;
        let [_, _, along, up] = p.shape.map(f64::from);
        let lean = DVec2::new(f64::from(p.lean[0]), f64::from(p.lean[1]));
        let ground = (DVec2::new(rel.x, rel.z) - lean * rel.y) * along;
        let at = DVec3::new(p.at[0].into(), p.at[1].into(), p.at[2].into())
            + DVec3::new(ground.x, rel.y * up, ground.y);
        // Metres of patch that went by the eye since the last frame.
        let size = DVec3::new(along, up, along).recip();
        if let Some(was) = last {
            let period = AIR_PERIOD as f64;
            let moved = (at - was)
                .to_array()
                .map(|c| c - period * (c / period).round());
            let moved = DVec3::from_array(moved) * size;
            let blown = -DVec3::new(wind.x, 0.0, wind.y) / 60.0;
            let turned = DVec3::Y * size.y / (AIR_TURNOVER * 60.0);
            assert!(
                (moved - blown - turned).length() < 0.01,
                "frame {frame}: {moved}"
            );
        }
        last = Some(at);
    }
}
