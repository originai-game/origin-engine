//! The clouds' shadow, baked over one period of the cloud field
//! (cloud_shadow_bake.wgsl) into two maps of one march towards the sun:
//!
//! - their shadow on the world: how much of the sun's beam the layer lets
//!   through, read by every lit surface with the sun's own shadow
//!   (lighting.wgsl `cloud_shadow`, the frame group's `cloud_shadow_map`);
//! - their shadow on themselves, a Beer shadow map (Hillaire 2020;
//!   `third_party/nubis-clouds.md`): where the cloud along the ray begins
//!   and ends and its optical depth, which the sky's march reads for the
//!   cloud between a sample and the sun past its own near samples (sky.wgsl
//!   `cloud_light_depth`, the sky group's `cloud_light`).
//!
//! The field repeats every four tiles of the scale, so the maps tile over
//! the world: the wind's drift and the eye's place only shift where they
//! are read, and they are baked again only when the layer, the sun's
//! height or the shapes' turning over move them a step.

use super::{CloudNoise, Clouds};
use glam::{Vec2, Vec3};

/// The map's side in texels: a texel is half a texel of the noise at the
/// shapes' own scale, and the fine erosion is below it.
pub(crate) const SIDE: u32 = 512;
/// A storage format a shader may read without a texture slot (frame.wgsl).
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::R32Float;
/// The Beer shadow map's: filtered by the sky's march.
const LIGHT_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;
/// The steepest ray the map is baked along and read at, as its run per
/// metre it rises (a sun 9.5° up): lower, the shadows keep that slant.
const RUN: f32 = 6.0;

/// The map the frame groups bind and the one the sky group binds (each a
/// texel of nothing until a frame's clouds cast a shadow), what bakes
/// them, and what they hold.
pub(crate) struct CloudShadow {
    pub view: wgpu::TextureView,
    /// The Beer shadow map.
    pub light: wgpu::TextureView,
    pass: Option<BakePass>,
    /// What the map was last baked from.
    baked: Option<Bake>,
    /// The frame's bake, planned ([`CloudShadow::update`]) and not yet
    /// recorded ([`CloudShadow::encode`]).
    pending: bool,
    /// Whether the maps hold a bake.
    drawn: bool,
    /// The frame uniform's rows for this frame's shadow, when it has one:
    /// `(run.xz, [side, strength, held])` (leaving `clouds[11][3]` wind heading intact).
    rows: Option<([f32; 2], [f32; 3])>,
}

struct BakePass {
    /// Compiling on a worker from the frame that makes it until its first
    /// bake is recorded ([`CloudShadow::encode`]).
    pipeline: crate::deferred::Deferred<wgpu::ComputePipeline>,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    frame: wgpu::BindGroup,
}

/// What a bake is a function of: the layer (as the frame uniform holds it,
/// including `kind`, `detail`, and `seed`) and the bake's own uniform.
#[derive(Clone, Copy, PartialEq)]
struct Bake {
    layer: [u32; 8],
    ray: [f32; 4],
}

impl Bake {
    /// The bake for `clouds` at `seconds` under a sun along `run` (its run
    /// per metre it rises): the ray through the layer rounded to half a
    /// texel's shear across its thickness, the shapes' turning over to a
    /// thirty-second of the noise's texel, so the map holds still between
    /// steps too small to see and is the same whatever was drawn before.
    fn of(clouds: &Clouds, seconds: f64, run: Vec2) -> Bake {
        let scale = clouds.scale.clamp(500.0, 200_000.0);
        let thickness = clouds.thickness.max(1.0);
        let texel = 4.0 * scale / SIDE as f32;
        let step = (0.5 * texel / thickness).clamp(0.005, 0.25);
        let run = (run / step).round() * step;
        let lift = scale / 2048.0;
        let period = f64::from(scale) * 4.0;
        let turned = (f64::from(clouds.wind.y) * seconds).rem_euclid(period);
        let turned = ((turned / f64::from(lift)).round() * f64::from(lift)) as f32;
        let steps = (12.0 * (1.0 + run.length_squared()).sqrt())
            .ceil()
            .clamp(12.0, 64.0);
        Bake {
            layer: [
                clouds.coverage.clamp(0.0, 1.0).to_bits(),
                clouds.density.max(0.0).to_bits(),
                clouds.base.to_bits(),
                clouds.thickness.max(0.0).to_bits(),
                scale.to_bits(),
                clouds.detail.clamp(0.0, 1.0).to_bits(),
                clouds.kind as u32,
                clouds.seed,
            ],
            ray: [run.x, turned, run.y, steps],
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
        if self.thickness <= 0.0 || self.density <= 0.0 || self.coverage <= 0.0 {
            return 0.0;
        }
        self.shadows.clamp(0.0, 1.0)
    }
}

impl CloudShadow {
    pub(crate) fn placeholder(device: &wgpu::Device) -> CloudShadow {
        CloudShadow {
            view: texture(device, 1, FORMAT),
            light: texture(device, 1, LIGHT_FORMAT),
            pass: None,
            baked: None,
            pending: false,
            drawn: false,
            rows: None,
        }
    }

    /// Whether the full map exists (the frame groups must be made again the
    /// frame it does).
    pub(crate) fn made(&self) -> bool {
        self.pass.is_some()
    }

    /// The frame uniform's rows while this frame's clouds cast a shadow:
    /// the ray's run per metre it rises (`frame.clouds[10].zw`), and
    /// (`[11].xyz`) the world's map's side (0: no shadow falls on the world),
    /// that shadow's strength and whether the Beer shadow map holds this
    /// frame's clouds.
    pub(crate) fn rows(&self) -> Option<([f32; 2], [f32; 3])> {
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
        noise: &CloudNoise,
        frame: &wgpu::Buffer,
    ) {
        self.rows = None;
        let Some((clouds, seconds, to_light, world)) = clouds else {
            return;
        };
        let to_light = to_light.normalize_or_zero();
        let level = Vec2::new(to_light.x, to_light.z);
        let layer = clouds.thickness > 0.0 && clouds.density > 0.0 && clouds.coverage > 0.0;
        if !layer || to_light == Vec3::ZERO || !noise.made {
            return;
        }
        let run = if to_light.y > 1e-3 {
            (level / to_light.y).clamp_length_max(RUN)
        } else {
            level.normalize_or_zero() * RUN
        };
        let bake = Bake::of(clouds, seconds, run);
        if self.pass.is_none() {
            self.view = texture(device, SIDE, FORMAT);
            self.light = texture(device, SIDE, LIGHT_FORMAT);
            self.pass = Some(BakePass::new(device, frame));
        }
        let pass = self.pass.as_ref().expect("made above");
        if self.baked != Some(bake) {
            if self
                .baked
                .is_some_and(|prev| prev.layer[7] != bake.layer[7])
            {
                // Seed changed: invalidate stale shadow map until new noise + bake run.
                self.drawn = false;
            }
            crate::traffic::write_buffer(queue, &pass.uniform, 0, bytemuck::cast_slice(&bake.ray));
            self.baked = Some(bake);
            self.pending = true;
        }
        // The maps hold a bake, or this frame's is recorded before its
        // passes (encode).
        let held = self.drawn || (pass.pipeline.ready().is_some() && noise.drawing());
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
        self.rows = Some((run.to_array(), [side, strength, f32::from(u8::from(held))]));
    }

    /// Records the bake [`CloudShadow::update`] planned: nothing without one.
    pub(crate) fn encode(
        &mut self,
        device: &wgpu::Device,
        noise: &CloudNoise,
        encoder: &mut crate::Encoder,
    ) {
        let (true, Some(pass)) = (self.pending, &self.pass) else {
            return;
        };
        // Its pipeline is not ready, or the noise it reads is not drawn:
        // baked by a later frame (gpu/deferred.rs).
        if pass.pipeline.ready().is_none() || !noise.drawn() {
            return;
        }
        self.pending = false;
        self.drawn = true;
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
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
                    binding: 7,
                    resource: wgpu::BindingResource::TextureView(&noise.detail),
                },
                wgpu::BindGroupEntry {
                    binding: 8,
                    resource: wgpu::BindingResource::TextureView(&noise.map),
                },
            ],
        });
        let mut compute = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cloud shadow"),
            timestamp_writes: None,
        });
        compute.set_pipeline(pass.pipeline.wait());
        compute.set_bind_group(0, &pass.frame, &[]);
        compute.set_bind_group(1, &group, &[]);
        compute.dispatch_workgroups(SIDE / 8, SIDE / 8, 1);
    }

    /// The lit shaders' read of the map (the frame group's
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
                view_dimension: wgpu::TextureViewDimension::D2,
            },
            count: None,
        }
    }
}

fn texture(device: &wgpu::Device, side: u32, format: wgpu::TextureFormat) -> wgpu::TextureView {
    device
        .create_texture(&wgpu::TextureDescriptor {
            label: Some("cloud shadow"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: 1,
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
            texture_binding_view_dimension: None,
        })
        .create_view(&Default::default())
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
                        view_dimension: wgpu::TextureViewDimension::D2,
                    },
                ),
                entry(
                    4,
                    wgpu::BindingType::StorageTexture {
                        access: wgpu::StorageTextureAccess::WriteOnly,
                        format: LIGHT_FORMAT,
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                        view_dimension: wgpu::TextureViewDimension::D2,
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
                size: 16,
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
        }
    }
}

/// The bake's module: the frame, the clouds' shape, the bake.
pub(crate) fn bake_source() -> String {
    format!(
        "{}{}{}",
        crate::FRAME_WGSL,
        wgsl!("clouds_shape.wgsl"),
        wgsl!("cloud_shadow_bake.wgsl")
    )
}
