//! The clouds' shadows and their sky, baked over one period of the cloud
//! field (cloud_shadow_bake.wgsl), each layer over its own field:
//!
//! - each layer's shadow (an array of three: low, middle, high): how much
//!   of the sun's beam it lets through, read by every lit surface with the
//!   sun's own shadow (lighting.wgsl `cloud_shadow`, the frame group's
//!   `cloud_shadow_map`: their product) and by the sky's march for the
//!   layers under it (sky.wgsl `cloud_over_through`);
//! - each volumetric layer's shadow on itself, a Beer shadow map (Hillaire
//!   2020): the depth of the cloud along the
//!   ray towards the sun from each eighth of the layer's height to its top,
//!   which the march reads for the cloud between a sample and the sun past
//!   its own near samples (sky.wgsl `cloud_beer_past`);
//! - each volumetric layer's sky: the moments of its cloud straight up,
//!   which the march reads for the cloud over and under a sample that the
//!   sky's and the ground's light cross (sky.wgsl `cloud_slab`; the Beer
//!   maps, two layers each, and the skies are the six layers of the sky
//!   group's `cloud_light`);
//! - each volumetric layer's bounds' first level (clouds/bounds.rs): the
//!   heights its cloud's envelope stands between in each column, which the
//!   march strides over empty air by.
//!
//! The field repeats every four tiles of the scale, so the maps tile over
//! the world: the wind's drift and the eye's place only shift where they
//! are read, and they are baked again only when the layers, the sun's
//! height or the clouds' life move them a step.

use super::bounds::CloudBounds;
use super::{CLOUD_VEC4S, CloudLayer, CloudNoise, CloudQuality, Clouds};
use glam::{Vec2, Vec3};

/// The maps' side in texels: a texel is half a texel of the noise at the
/// shapes' own scale, and the fine erosion is below it.
pub(crate) const SIDE: u32 = 512;
// frame.wgsl's cloud_through wraps the four bilinear taps with a mask.
const _: () = assert!(SIDE.is_power_of_two());
/// A storage format a shader may read without a texture slot (frame.wgsl).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The Beer shadow map's: filtered by the sky's march.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The steepest ray the map is baked along and read at, as its run per
/// metre it rises (a sun 9.5° up): lower, the shadows keep that slant.
const RUN: f32 = 6.0;

/// The layers' shadows: the low, the middle and the high.
const SHADOWS: u32 = 3;
// The puffs' layers follow: frame.wgsl PUFF_LAYER, a quarter layer of
// PUFF_SIDE texels a side for each pair of values.
const _: () = assert!(SHADOWS == 3 && SIDE == 2 * crate::particles::puff_depth::SIDE);
/// The volumetric layers' Beer shadow maps (two layers each) and skies.
const LIGHTS: u32 = 6;
/// The longest step of a bake's ray, of the scale (250 m at the default):
/// a storm's thin anvil and a tower's lobes, stepped over at twice that,
/// shadowed its lit face in bands along the sun.
const BAKE_STEP: f32 = 1.0 / 36.0;
/// The longest step across the field (110 m at the default): under a low
/// sun a ray runs six metres across for each it rises, and stepping over a
/// cloud's lobes at twice that, every ray missed them at the same heights
/// and an evening's clouds lay in level bands of light and shade.
const BAKE_ACROSS: f32 = 1.0 / 80.0;
/// The most steps a bake takes (cloud_shadow_bake.wgsl CLOUD_SHADOW_STEPS).
const BAKE_STEPS: f32 = 128.0;
/// The steps of the clouds' life the maps are baked at.
const LIFE_STEPS: f64 = 512.0;
/// The bands of rows a bake after the first is spread over, one a frame:
/// a whole bake marches each column of two layers some hundred times, a
/// dozen frames' worth of the sky's own march in one frame; in bands it
/// is done in half a second, long before the clouds' life moves the next
/// step (some two seconds at the default lifetime). Between two steps the
/// clouds hardly change, so the band of the next bake meets the last's
/// with no seam. Clouds that change faster (a weather closing in, a deck
/// sinking) are baked more bands a frame, and all at once when they jump
/// ([`Rows::refresh`]): the march strides over the air the bounds say is
/// clear, so maps of a deck since sunk below them drew none of it.
const BAKE_BANDS: u32 = 32;
/// How long the shadow on the world takes to come two thirds of the way to
/// a new bake while the clouds change, in seconds. A weather that turns in
/// seconds sweeps the edge of a deck over kilometres in a few frames, and a
/// deck a hundred metres thick is as dark as a whole one: read as baked, the
/// ground went from shade to full sun in one frame.
const FOLLOW: f64 = 0.35;

/// The maps the frame groups bind and the ones the sky group binds (each a
/// texel of nothing until a frame's clouds cast a shadow), what bakes
/// them, and what they hold.
pub(crate) struct CloudShadow {
    /// The layers' shadows, as the world is lit by them.
    pub view: wgpu::TextureView,
    /// The Beer shadow maps and the skies.
    pub light: wgpu::TextureView,
    /// The layers' bounds.
    pub bounds: CloudBounds,
    /// Whether `view` is the full map, with the puffs' layers after the
    /// clouds' (particles/puff_depth.rs), and not a texel of nothing.
    full: bool,
    pass: Option<BakePass>,
    /// How `view` comes to the newest bake.
    follow: Follow,
    /// What the map was last baked from.
    baked: Option<Bake>,
    /// The layers it was planned for.
    layers: Option<[CloudLayer; 2]>,
    /// The frame's bake, planned ([`CloudShadow::update`]) and not yet
    /// recorded ([`CloudShadow::encode`]): all its rows at once (`Whole`),
    /// or its band of rows this frame.
    pending: Option<Rows>,
    /// Whether the maps hold a bake.
    drawn: bool,
    /// The frame uniform's rows for this frame's shadow, when it has one
    /// ([`CloudShadow::rows`]).
    rows: Option<([f32; 4], f32)>,
}

/// The rows of the maps a frame bakes ([`BAKE_BANDS`]).
#[derive(Clone, Copy, PartialEq)]
enum Rows {
    Whole,
    /// Keep the cursor across changes. Resetting it to zero on every
    /// change starves the other bands under a continuously moving sun.
    Band {
        next: u32,
        remaining: u32,
        /// How many bands this frame bakes: a power of two, `next` a
        /// multiple of it.
        count: u32,
    },
}

impl Rows {
    /// The rows to bake of clouds that moved `moved` since the last frame
    /// ([`moved`]). The bounds are made again once a sweep of the bands, so
    /// they are up to two sweeps old: as many bands a frame as keep what
    /// moved in that time under 1.
    fn refresh(pending: Option<Self>, moved: f32) -> Self {
        let count = ((2 * BAKE_BANDS) as f32 * moved).ceil() as u32;
        let count = count.clamp(1, BAKE_BANDS).next_power_of_two();
        let next = match pending {
            Some(Self::Whole) => return Self::Whole,
            _ if count == BAKE_BANDS => return Self::Whole,
            Some(Self::Band { next, .. }) => next / count * count,
            None => 0,
        };
        Self::Band {
            next,
            remaining: BAKE_BANDS,
            count,
        }
    }

    fn advance(self) -> Option<Self> {
        match self {
            Self::Band {
                next,
                remaining,
                count,
            } if remaining > count => Some(Self::Band {
                next: (next + count) % BAKE_BANDS,
                remaining: remaining - count,
                count,
            }),
            _ => None,
        }
    }
}

/// How the shadow on the world follows the bakes: as they are while the
/// clouds hold still or jump, over [`FOLLOW`] while they change.
#[derive(Clone, Copy, Default)]
struct Follow {
    /// The last frame's time, and when the clouds last changed.
    last: Option<f64>,
    changed: Option<f64>,
    /// The share of the way this frame brings it.
    share: f32,
}

impl Follow {
    /// A frame at `seconds` whose clouds moved `moved` ([`moved`]) since the
    /// last.
    fn step(&mut self, seconds: f64, moved: f32) {
        let dt = self.last.map_or(-1.0, |last| seconds - last);
        self.last = Some(seconds);
        if dt < 0.0 || moved >= 1.0 {
            self.changed = None;
        } else if moved * (2 * BAKE_BANDS) as f32 > 1.0 {
            self.changed = Some(seconds);
        }
        // (Within a hundredth of the bake five times that long after.)
        self.changed = self.changed.filter(|at| seconds - at < 5.0 * FOLLOW);
        self.share = if self.changed.is_some() {
            (1.0 - (-dt / FOLLOW).exp()) as f32
        } else {
            1.0
        };
    }
}

/// How far the clouds' envelopes moved from `from` to `to`, 1 as far as the
/// bounds' margins hold (cloud_shadow_bake.wgsl CLOUD_BOUNDS_UNDER and OVER,
/// less the clouds' life): 50 m of the base, 150 m of the tops, 0.06 of the
/// cover or of a form.
fn moved(from: &[CloudLayer; 2], to: &[CloudLayer; 2]) -> f32 {
    let layer = |a: &CloudLayer, b: &CloudLayer| match (a.drawn(), b.drawn()) {
        (false, false) => 0.0,
        (true, true) => ((a.base - b.base).abs() / 50.0)
            .max((a.base + a.height() - b.base - b.height()).abs() / 150.0)
            .max((a.coverage - b.coverage).abs() / 0.06)
            .max((a.second() - b.second()).abs() / 0.06)
            .max(if b.second() < 1.0 {
                a.form.apart(&b.form)
            } else {
                0.0
            })
            .max(if b.second() > 0.0 {
                a.mix_form.apart(&b.mix_form)
            } else {
                0.0
            }),
        _ => (if a.drawn() { a.coverage } else { b.coverage }) / 0.06,
    };
    layer(&from[0], &to[0]).max(layer(&from[1], &to[1]))
}

struct BakePass {
    /// The bake's and the following's ([`Follow`]), compiling on a worker
    /// from the frame that makes them until the first bake is recorded
    /// ([`CloudShadow::encode`]).
    pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 2]>,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    frame: wgpu::BindGroup,
    group_cache: Option<(wgpu::TextureView, wgpu::BindGroup)>,
    /// The layers' shadows as the bake writes them.
    baked: wgpu::TextureView,
    follow: wgpu::BindGroup,
    follow_uniform: wgpu::Buffer,
}

/// What a bake is a function of: the layers (as the frame uniform holds
/// them, with what moves with the clock and the eye left out) and the
/// bake's own uniform.
#[derive(Clone, Copy, PartialEq)]
struct Bake {
    layers: [[u32; 4]; CLOUD_VEC4S],
    seed: u32,
    ray: [f32; 4],
}

impl Bake {
    /// The bake for `clouds` at `seconds` drawn at `quality` under a sun
    /// along `run` (its run per metre it rises): the ray through the low
    /// layer rounded to half a texel's shear across its height, the
    /// clouds' life to a 512th, so the maps hold still between steps too
    /// small to see and are the same whatever was drawn before.
    fn of(clouds: &Clouds, seconds: f64, run: Vec2, quality: CloudQuality) -> Bake {
        let scale = clouds.scale.clamp(500.0, 200_000.0);
        let height = clouds.low.height().max(clouds.middle.height()).max(1.0);
        let texel = 4.0 * scale / SIDE as f32;
        let step = (0.5 * texel / height).clamp(0.005, 0.25);
        let run = (run / step).round() * step;
        let life =
            ((clouds.phase(seconds) * LIFE_STEPS).round() / LIFE_STEPS).rem_euclid(1.0) as f32;
        // Steps of at most [`BAKE_STEP`] of the scale along the ray and
        // [`BAKE_ACROSS`] across the field, in a whole number of eighths of
        // the height (the Beer map's depths).
        let along = height * (1.0 + run.length_squared()).sqrt() / BAKE_STEP;
        let across = height * run.length() / BAKE_ACROSS;
        let steps = ((along.max(across) / scale / 8.0).ceil() * 8.0).clamp(16.0, BAKE_STEPS);
        let mut block = clouds.gpu(0.0, None, 0.0, glam::DVec2::ZERO, quality);
        super::block::still(&mut block);
        block[super::block::ROW_FLASH] = [0.0; 4];
        Bake {
            layers: block.map(|row| row.map(f32::to_bits)),
            seed: clouds.seed,
            ray: [run.x, life, run.y, steps],
        }
    }
}

impl Clouds {
    /// How much of the layer's shadow falls on the world: all of
    /// [`Clouds::shadows`], none without a layer. The shadow's
    /// transmittance multiplies the sun [`Clouds::light`] has dimmed by
    /// what the closing deck hides; weakened as the deck closed as well,
    /// the closing counted twice, and the ground under a storm's opaque
    /// tower kept a fifth of the sun (up to a quarter at half closed).
    pub(crate) fn shadow(&self) -> f32 {
        if !(self.low.drawn() || self.middle.drawn() || self.high.drawn()) {
            return 0.0;
        }
        self.shadows.clamp(0.0, 1.0)
    }
}

impl CloudShadow {
    pub(crate) fn placeholder(device: &wgpu::Device) -> CloudShadow {
        CloudShadow {
            view: texture(device, 1, SHADOWS, FORMAT),
            light: texture(device, 1, LIGHTS, LIGHT_FORMAT),
            bounds: CloudBounds::placeholder(device),
            full: false,
            pass: None,
            follow: Follow::default(),
            baked: None,
            layers: None,
            pending: None,
            drawn: false,
            rows: None,
        }
    }

    /// Makes the full map for what casts into it (the clouds, or the puffs
    /// without any): true the first time, when the frame groups must be made
    /// again.
    pub(crate) fn hold(&mut self, device: &wgpu::Device) -> bool {
        if self.full {
            return false;
        }
        let layers = SHADOWS + crate::particles::puff_depth::LAYERS;
        self.view = texture(device, SIDE, layers, FORMAT);
        self.full = true;
        true
    }

    /// Whether the clouds' maps exist (the frame groups must be made again the
    /// frame it does).
    pub(crate) fn made(&self) -> bool {
        self.pass.is_some()
    }

    /// The frame uniform's rows while this frame's clouds have maps: its
    /// shadow row (frame.wgsl CLOUD_SHADOW: the ray's run per metre it
    /// rises, the maps' side, 0 where no shadow falls on the world, that
    /// shadow's strength), and whether the maps hold this frame's clouds
    /// (CLOUD_MARCH.x).
    pub(crate) fn rows(&self) -> Option<([f32; 4], f32)> {
        self.rows
    }

    /// The reference sky reads the layers' light and bounds on its first
    /// frame. Keep a finished bake, but finish any sweep or fade at once
    /// and treat a new set of layers as a jump, even if only time changed.
    pub(crate) fn settle(&mut self) {
        if self.pending.is_some() || self.follow.changed.is_some() {
            self.pending = Some(Rows::Whole);
        }
        self.layers = None;
    }

    /// Plans the frame's shadow for `clouds` at `seconds` under a light
    /// towards `to_light`, and its bake when the maps hold another:
    /// [`CloudShadow::encode`] records it before any pass reads them.
    pub(crate) fn update(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        clouds: Option<(&Clouds, f64, Vec3, bool)>,
        quality: CloudQuality,
        noise: &CloudNoise,
        frame: &wgpu::Buffer,
    ) {
        self.rows = None;
        let Some((clouds, seconds, to_light, world)) = clouds else {
            return;
        };
        let to_light = to_light.normalize_or_zero();
        let level = Vec2::new(to_light.x, to_light.z);
        let layers = clouds.low.drawn() || clouds.middle.drawn() || clouds.high.drawn();
        if !layers || to_light == Vec3::ZERO || !noise.made {
            return;
        }
        let run = if to_light.y > 1e-3 {
            (level / to_light.y).clamp_length_max(RUN)
        } else {
            level.normalize_or_zero() * RUN
        };
        let bake = Bake::of(clouds, seconds, run, quality);
        if self.pass.is_none() {
            self.hold(device);
            self.light = texture(device, SIDE, LIGHTS, LIGHT_FORMAT);
            self.bounds = CloudBounds::new(device, queue);
            self.pass = Some(BakePass::new(device, frame, &self.view));
        }
        let pass = self.pass.as_ref().expect("made above");
        let layers = [clouds.low, clouds.middle];
        let was = self.layers.replace(layers);
        let mut moved = was.map_or(1.0, |was| moved(&was, &layers));
        self.follow.step(seconds, moved);
        if was.is_some_and(|was| [0, 1].iter().any(|&k| was[k].drawn() != layers[k].drawn())) {
            // The bounds hold nothing of a layer that has only now come.
            moved = 1.0;
        }
        if self.baked != Some(bake) {
            if self.baked.is_some_and(|prev| prev.seed != bake.seed) {
                // Seed changed: invalidate stale maps until new noise + bake run.
                self.drawn = false;
            }
            self.baked = Some(bake);
            // Maps of nothing (or of another seed) are baked whole at once;
            // maps that hold the last step, in bands.
            self.pending = Some(if self.drawn {
                Rows::refresh(self.pending, moved)
            } else {
                Rows::Whole
            });
        }
        if let Some(rows) = self.pending {
            let first = match rows {
                Rows::Whole => 0,
                Rows::Band { next, .. } => next * SIDE / BAKE_BANDS,
            };
            let uniform = [bake.ray, [first as f32, 0.0, 0.0, 0.0]];
            crate::traffic::write_buffer(queue, &pass.uniform, 0, bytemuck::cast_slice(&uniform));
        }
        if !self.drawn {
            self.follow.share = 1.0;
        }
        if self.follows() {
            let share = [self.follow.share, 0.0, 0.0, 0.0];
            crate::traffic::write_buffer(
                queue,
                &pass.follow_uniform,
                0,
                bytemuck::cast_slice(&share),
            );
        }
        // The maps hold a bake, or this frame's is recorded before its
        // passes (encode).
        let held = self.drawn
            || (pass.pipelines.ready().is_some() && self.bounds.ready() && noise.drawing());
        let strength = if world && to_light.y > 1e-3 {
            clouds.shadow()
        } else {
            0.0
        };
        let side = if strength > 0.0 && held {
            SIDE as f32
        } else {
            0.0
        };
        self.rows = Some(([run.x, run.y, side, strength], f32::from(u8::from(held))));
    }

    /// Whether the cloud shadow map has a pending bake band this frame.
    #[inline]
    pub(crate) fn is_pending(&self) -> bool {
        self.rows.is_some() && self.pending.is_some()
    }

    /// Whether it has work this frame: a bake, or the way to one.
    pub(crate) fn has_work(&self) -> bool {
        self.rows.is_some() && self.follows()
    }

    fn follows(&self) -> bool {
        self.pending.is_some() || (self.follow.changed.is_some() && self.follow.share > 0.0)
    }

    /// Records the bake [`CloudShadow::update`] planned, and brings the
    /// shadow on the world towards it.
    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        noise: &CloudNoise,
        encoder: &mut crate::Encoder,
    ) {
        let Some(pass) = self.pass.as_mut() else {
            return;
        };
        // Its pipelines are not ready, or the noise it reads is not drawn:
        // baked by a later frame (gpu/deferred.rs).
        if pass.pipelines.ready().is_none() || !self.bounds.ready() || !noise.drawn() {
            return;
        }
        if let Some(rows) = self.pending {
            self.pending = rows.advance();
            self.drawn = true;
            pass.bake(device, noise, &self.light, &self.bounds, rows, encoder);
            // Rebuild bounds on every sweep, including the final partial one.
            if self.pending.is_none() || matches!(self.pending, Some(Rows::Band { next: 0, .. })) {
                self.bounds.encode(encoder);
            }
        }
        let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloud shadow follow"),
            timestamp_writes: None,
        });
        compute.set_pipeline(&pass.pipelines.wait()[1]);
        compute.set_bind_group(0, &pass.follow, &[]);
        compute.dispatch_workgroups(SIDE / 8, SIDE / 8, SHADOWS);
    }

    /// The lit shaders' read of the shadows (the frame group's
    /// `cloud_shadow_map`, frame.wgsl), in `stages`.
    pub(crate) fn layout_entry(
        binding: u32,
        stages: wgpu::ShaderStages,
    ) -> wgpu::BindGroupLayoutEntry {
        wgpu::BindGroupLayoutEntry {
            binding,
            visibility: stages,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::ReadOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            },
            count: None,
        }
    }
}

/// Maps of `side` texels, `layers` of them.
fn texture(
    device: &wgpu::Device,
    side: u32,
    layers: u32,
    format: wgpu::TextureFormat,
) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("cloud shadow"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: if format == FORMAT {
                wgpu::TextureUsages::STORAGE_BINDING
            } else {
                wgpu::TextureUsages::STORAGE_BINDING | wgpu::TextureUsages::TEXTURE_BINDING
            },
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        })
        .create_view(&wgpu::TextureViewDescriptor {
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        })
}

impl BakePass {
    /// Records the bake of `rows`.
    fn bake(
        &mut self,
        device: &wgpu::Device,
        noise: &CloudNoise,
        light: &wgpu::TextureView,
        bounds: &CloudBounds,
        rows: Rows,
        encoder: &mut crate::Encoder,
    ) {
        let height = match rows {
            Rows::Whole => SIDE,
            Rows::Band { count, .. } => count * SIDE / BAKE_BANDS,
        };
        if self
            .group_cache
            .as_ref()
            .is_none_or(|(v, _)| *v != noise.view)
        {
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cloud shadow"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: self.uniform.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(&noise.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&noise.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(&self.baked),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(light),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&bounds.first),
                    },
                    wgpu::BindGroupEntry {
                        binding: 7,
                        resource: wgpu::BindingResource::TextureView(&noise.detail),
                    },
                    wgpu::BindGroupEntry {
                        binding: 8,
                        resource: wgpu::BindingResource::TextureView(&noise.map),
                    },
                ],
            });
            self.group_cache = Some((noise.view.clone(), bg));
        }
        let group = &self.group_cache.as_ref().expect("populated above").1;
        let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloud shadow"),
            timestamp_writes: None,
        });
        compute.set_pipeline(&self.pipelines.wait()[0]);
        compute.set_bind_group(0, &self.frame, &[]);
        compute.set_bind_group(1, group, &[]);
        compute.dispatch_workgroups(SIDE / 8, height / 8, SHADOWS);
    }

    /// `shown`: the shadow the world is lit by, which follows the bake's.
    fn new(device: &wgpu::Device, frame: &wgpu::Buffer, shown: &wgpu::TextureView) -> BakePass {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let uniform_ty = wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cloud shadow frame"),
            entries: &[entry(0, uniform_ty)],
        });
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cloud shadow"),
            entries: &[
                entry(0, uniform_ty),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    3,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                ),
                entry(
                    4,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: LIGHT_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                ),
                entry(
                    5,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: LIGHT_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                    },
                ),
                entry(
                    7,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D3,
                        multisampled: false,
                    },
                ),
                entry(
                    8,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cloud shadow"),
            bind_group_layouts: &[Some(&frame_layout), Some(&layout)],
            immediate_size: 0,
        });
        let baked = texture(device, SIDE, SHADOWS, FORMAT);
        let storage = |access| wgpu::BindingType::StorageTexture {
            access,
            format: FORMAT,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        };
        let follow_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cloud shadow follow"),
            entries: &[
                entry(0, uniform_ty),
                entry(1, storage(wgpu::StorageTextureAccess::ReadOnly)),
                entry(2, storage(wgpu::StorageTextureAccess::ReadWrite)),
            ],
        });
        let follow_uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cloud shadow follow"),
                size: 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let follow = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloud shadow follow"),
            layout: &follow_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: follow_uniform.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&baked),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(shown),
                },
            ],
        });
        let follow_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("cloud shadow follow"),
                bind_group_layouts: &[Some(&follow_layout)],
                immediate_size: 0,
            });
        let pipelines = {
            let device = device.clone();
            crate::deferred::Deferred::anywhere(move || {
                crate::deferred::note(|| "cloud shadow".into());
                [
                    ("cloud shadow", bake_source(), &pipeline_layout),
                    (
                        "cloud shadow follow",
                        FOLLOW_WGSL.to_string(),
                        &follow_pipeline_layout,
                    ),
                ]
                .map(|(label, source, layout)| {
                    let module = crate::gpu::shader_module(
                        &device,
                        wgpu::ShaderModuleDescriptor {
                            label: Some(label),
                            source: wgpu::ShaderSource::Wgsl(source.into()),
                        },
                    );
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some(label),
                            layout: Some(layout),
                            module: &module,
                            entry_point: Some("main"),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                })
            })
        };
        crate::deferred::Start::start(&pipelines);
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cloud shadow"),
                size: 32,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let frame = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cloud shadow frame"),
            layout: &frame_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        BakePass {
            pipelines,
            layout,
            uniform,
            frame,
            group_cache: None,
            baked,
            follow,
            follow_uniform,
        }
    }
}

/// The following's compute shader.
pub(crate) const FOLLOW_WGSL: &str = wgsl!("cloud_shadow_follow.wgsl");

/// The bake's module: the frame, the clouds' shape and the high sheet's, the bake.
pub(crate) fn bake_source() -> String {
    format!(
        "{}{}{}{}",
        crate::FRAME_WGSL,
        wgsl!("clouds_shape.wgsl"),
        wgsl!("clouds_cirrus.wgsl"),
        wgsl!("cloud_shadow_bake.wgsl")
    )
}

#[test]
fn moving_light_visits_every_band_and_settles_after_one_sweep() {
    let mut pending = None;
    for i in 0..BAKE_BANDS + 5 {
        let rows = Rows::refresh(pending, 0.0);
        assert!(matches!(rows, Rows::Band { next, .. } if next == i % BAKE_BANDS));
        pending = rows.advance();
    }
    for _ in 1..BAKE_BANDS {
        pending = pending.expect("an older band remains").advance();
    }
    assert!(pending.is_none());
}

#[test]
fn maps_of_clouds_that_jump_are_baked_whole_and_of_drifting_ones_in_bands() {
    let was = [Clouds::default().low, Clouds::default().middle];
    let sunk = |pending, by: f32| {
        let mut to = was;
        to[0].base -= by;
        Rows::refresh(pending, moved(&was, &to))
    };
    assert!(sunk(None, 400.0) == Rows::Whole);
    // Every row once a sweep, however fast the clouds move in it.
    for by in [0.0, 0.3, 3.0] {
        let mut baked = [0; BAKE_BANDS as usize];
        let mut pending = Some(sunk(
            Some(Rows::Band {
                next: 5,
                remaining: 9,
                count: 1,
            }),
            by,
        ));
        while let Some(rows) = pending {
            let Rows::Band { next, count, .. } = rows else {
                panic!("{by} m in a frame is no jump");
            };
            (next..next + count).for_each(|k| baked[k as usize] += 1);
            pending = rows.advance();
        }
        assert!(baked.iter().all(|n| *n == 1), "{by}: {baked:?}");
    }
}

#[test]
fn the_shadow_eases_through_a_change_and_cuts_with_a_jump() {
    let mut follow = Follow::default();
    let mut at = 0.0;
    let mut frame = |moved: f32| {
        follow.step(at, moved);
        at += 1.0 / 60.0;
        follow.share
    };
    assert_eq!(frame(1.0), 1.0, "the first bake");
    assert_eq!(frame(0.001), 1.0, "clouds that drift");
    // A deck sinking 2.5 km in ten seconds, and in one.
    for moved in [0.085, 0.85] {
        // From full shade to full sun on the ground: no frame jumps, and it
        // is there within two seconds of the last change.
        let mut left = 1.0;
        for _ in 0..60 {
            let share = frame(moved);
            assert!(share < 0.1);
            left *= 1.0 - share;
        }
        assert!(left < 0.1);
        for _ in 0..120 {
            left *= 1.0 - frame(0.0);
        }
        assert_eq!(left, 0.0);
    }
    frame(0.085);
    assert_eq!(frame(8.0), 1.0, "a weather cut to");
}
