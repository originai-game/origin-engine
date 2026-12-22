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
/// The volumetric layers' Beer shadow maps (two layers each) and skies.
const LIGHTS: u32 = 6;
/// The longest step of a bake's ray, of the scale (250 m at the default):
/// a storm's thin anvil and a tower's lobes, stepped over at twice that,
/// shadowed its lit face in bands along the sun.
const BAKE_STEP: f32 = 1.0 / 36.0;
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

/// The maps the frame groups bind and the ones the sky group binds (each a
/// texel of nothing until a frame's clouds cast a shadow), what bakes
/// them, and what they hold.
pub(crate) struct CloudShadow {
    /// The layers' shadows.
    pub view: wgpu::TextureView,
    /// The Beer shadow maps and the skies.
    pub light: wgpu::TextureView,
    /// The layers' bounds.
    pub bounds: CloudBounds,
    pass: Option<BakePass>,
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

/// How far the clouds' envelopes moved from `from` to `to`, 1 as far as the
/// bounds' margin holds (cloud_shadow_bake.wgsl CLOUD_BOUNDS_MARGIN, less
/// the clouds' life): 50 m up or down, 0.06 of the cover or of a form.
fn moved(from: &[CloudLayer; 2], to: &[CloudLayer; 2]) -> f32 {
    let layer = |a: &CloudLayer, b: &CloudLayer| match (a.drawn(), b.drawn()) {
        (false, false) => 0.0,
        (true, true) => ((a.base - b.base).abs() / 50.0)
            .max((a.base + a.height() - b.base - b.height()).abs() / 50.0)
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
        _ => 1.0,
    };
    layer(&from[0], &to[0]).max(layer(&from[1], &to[1]))
}

struct BakePass {
    /// Compiling on a worker from the frame that makes it until its first
    /// bake is recorded ([`CloudShadow::encode`]).
    pipeline: crate::deferred::Deferred<wgpu::ComputePipeline>,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    frame: wgpu::BindGroup,
    group_cache: Option<(wgpu::TextureView, wgpu::BindGroup)>,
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
        // A step of [`BAKE_STEP`] of the scale along the ray at most, in a
        // whole number of eighths of the height (the Beer map's depths).
        let along = height * (1.0 + run.length_squared()).sqrt();
        let steps = ((along / (BAKE_STEP * scale) / 8.0).ceil() * 8.0).clamp(16.0, 64.0);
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
            pass: None,
            baked: None,
            layers: None,
            pending: None,
            drawn: false,
            rows: None,
        }
    }

    /// Whether the full map exists (the frame groups must be made again the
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
            self.view = texture(device, SIDE, SHADOWS, FORMAT);
            self.light = texture(device, SIDE, LIGHTS, LIGHT_FORMAT);
            self.bounds = CloudBounds::new(device, queue);
            self.pass = Some(BakePass::new(device, frame));
        }
        let pass = self.pass.as_ref().expect("made above");
        let layers = [clouds.low, clouds.middle];
        let moved = self.layers.map_or(1.0, |was| moved(&was, &layers));
        self.layers = Some(layers);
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
        // The maps hold a bake, or this frame's is recorded before its
        // passes (encode).
        let held = self.drawn
            || (pass.pipeline.ready().is_some() && self.bounds.ready() && noise.drawing());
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

    /// Records the bake [`CloudShadow::update`] planned: nothing without one.
    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        noise: &CloudNoise,
        encoder: &mut crate::Encoder,
    ) {
        let (Some(rows), Some(pass)) = (self.pending, self.pass.as_mut()) else {
            return;
        };
        // Its pipelines are not ready, or the noise it reads is not drawn:
        // baked by a later frame (gpu/deferred.rs).
        if pass.pipeline.ready().is_none() || !self.bounds.ready() || !noise.drawn() {
            return;
        }
        let height = match rows {
            Rows::Whole => SIDE,
            Rows::Band { count, .. } => count * SIDE / BAKE_BANDS,
        };
        self.pending = rows.advance();
        self.drawn = true;
        if pass
            .group_cache
            .as_ref()
            .is_none_or(|(v, _)| *v != noise.view)
        {
            let bg = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("cloud shadow"),
                layout: &pass.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: pass.uniform.as_entire_binding(),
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
                        resource: wgpu::BindingResource::TextureView(&self.view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&self.light),
                    },
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: wgpu::BindingResource::TextureView(&self.bounds.first),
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
            pass.group_cache = Some((noise.view.clone(), bg));
        }
        let group = &pass.group_cache.as_ref().expect("populated above").1;
        let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloud shadow"),
            timestamp_writes: None,
        });
        compute.set_pipeline(pass.pipeline.wait());
        compute.set_bind_group(0, &pass.frame, &[]);
        compute.set_bind_group(1, group, &[]);
        compute.dispatch_workgroups(SIDE / 8, height / 8, SHADOWS);
        drop(compute);
        // Rebuild bounds on every sweep, including the final partial one.
        if self.pending.is_none() || matches!(self.pending, Some(Rows::Band { next: 0, .. })) {
            self.bounds.encode(encoder);
        }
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
    fn new(device: &wgpu::Device, frame: &wgpu::Buffer) -> BakePass {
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
        let pipeline = {
            let device = device.clone();
            crate::deferred::Deferred::anywhere(move || {
                crate::deferred::note(|| "cloud shadow".into());
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("cloud shadow"),
                        source: wgpu::ShaderSource::Wgsl(bake_source().into()),
                    },
                );
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("cloud shadow"),
                        layout: Some(&pipeline_layout),
                        module: &module,
                        entry_point: Some("main"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        crate::deferred::Start::start(&pipeline);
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
            pipeline,
            layout,
            uniform,
            frame,
            group_cache: None,
        }
    }
}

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
