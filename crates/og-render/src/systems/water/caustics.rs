//! The caustics under a body of water: the sun's light its waves focus on
//! what lies below it (caustics.wgsl `water_focus`, read by every lit
//! shader and by the underwater shafts). The frame follows the nearest
//! body with caustics ([`caustics`]): its short waves' lines are drawn
//! procedurally per pixel (caustics.wgsl `ripple_caustics`), bent and
//! moved by the curvature of its drawn waves, a grid about the camera
//! (`shaders/water_caustics.wgsl`: the Hessian of its drawn waves,
//! `WaveSystem::field`, [`CausticsPass`]) where the quality has it.

use super::body::{WaterBody, WaterForm};
use super::extent::{surface, surface_near};
use super::waves::WavesGpu;
use crate::fields::window;
use glam::{Vec2, Vec3};

/// The caustics' grid (`shaders/water_caustics.wgsl`, caustics.wgsl
/// `wave_hessian`): [`CAUSTIC_RES`]² texels of [`CAUSTIC_TEXEL`] metres
/// about the camera, each the drawn surface's Hessian in one word; then
/// the surface's height on a grid of half as many texels an edge, each
/// [`CAUSTIC_WIDE`] of those, two to a word.
pub(crate) const CAUSTIC_RES: u32 = 60;
pub(crate) const CAUSTIC_TEXEL: f64 = 0.4;
const CAUSTIC_WIDE: u32 = 6;
/// Both grids' bytes: the downlevel limit of a uniform binding the renderer
/// asks for.
const CAUSTIC_BYTES: u64 = 16384;
const _: () = assert!(
    (CAUSTIC_RES * CAUSTIC_RES + CAUSTIC_RES * CAUSTIC_RES / 8) as u64 * 4 <= CAUSTIC_BYTES
);

/// The cells per metre of the short waves' lines (caustics.wgsl
/// `ripple_caustics`: a breeze's wavelets, a metre or two long).
const RIPPLE_SCALE: f32 = 0.6;

/// The cells a lake's ripples repeat over (caustics.wgsl `ripple_light`:
/// whole cycles across 16 cells, times two per octave, of which the
/// longest is the fifth up).
const RIPPLE_TILE: f64 = 512.0;

/// The grid's buffer, a uniform in the frame group (bound in every frame
/// group, written by the caustics' pass).
pub(crate) fn caustic_buffer(device: &wgpu::Device) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("water caustics"),
            size: CAUSTIC_BYTES,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::STORAGE,
            mapped_at_creation: false,
        },
    )
}

pub(crate) fn caustic_layout_entry() -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding: 10,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Uniform,
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

/// The caustics grid about the camera at `eye` (frame) in a scene whose
/// frame's zero lies at `origin`: its texel (0, 0)'s centre in the frame's
/// xz, snapped to whole texels of the heights' grid in the absolute world
/// (so neither swims as the camera moves), the texel, the texels along an
/// edge.
pub(crate) fn caustic_grid(eye: Vec3, origin: Vec3) -> [f32; 4] {
    let origin = glam::DVec2::new(f64::from(origin.x), f64::from(origin.z));
    let camera = glam::DVec2::new(f64::from(eye.x), f64::from(eye.z)) + origin;
    let wide = CAUSTIC_TEXEL * f64::from(CAUSTIC_WIDE);
    let first = window::first_cell(camera, wide, CAUSTIC_RES / CAUSTIC_WIDE);
    let corner = window::corner_from(first, wide, origin);
    [corner.x, corner.y, CAUSTIC_TEXEL as f32, CAUSTIC_RES as f32]
}

/// The body the frame's caustics follow: the nearest to `eye` (frame) of
/// those with caustics.
pub(crate) fn caustic_body(bodies: &[WaterBody], eye: Vec3) -> Option<usize> {
    bodies
        .iter()
        .enumerate()
        .filter(|(_, b)| b.caustics > 0.0)
        .map(|(i, b)| {
            let (_, _, lo, hi) = surface(b);
            let p = Vec2::new(eye.x, eye.z);
            (i, (p.clamp(lo, hi) - p).length_squared())
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// The frame's caustics (`FrameUniform::caustics`): the nearest body's
/// with them, its surface near `eye` (height, strength, the lines' cells per metre, their fade
/// per metre of depth, the daylight's diffuse attenuation in its medium);
/// its xz rectangle; then where the scene's `origin` lies in the ripples'
/// tile, in cells, so the pattern stays put when it moves (`origin.rs`);
/// with the `grid` drawn this frame, the grid's place and then that place
/// again and a 1; beside it half a sea's significant height, how far its
/// level swings about its rest, or -1 for a river, whose reaches say where
/// it stands (`FrameUniform::river_shores`). Zero without a body with
/// caustics.
pub(crate) fn caustics(bodies: &[WaterBody], origin: Vec3, eye: Vec3, grid: bool) -> [[f32; 4]; 4] {
    let mut rows = [[0.0; 4]; 4];
    let Some(w) = caustic_body(bodies, eye).map(|i| &bodies[i]) else {
        return rows;
    };
    let within = |o: f32| (f64::from(o) * f64::from(RIPPLE_SCALE)).rem_euclid(RIPPLE_TILE) as f32;
    let (level, lo, hi) = surface_near(w, eye);
    let fade = super::underwater::DIFFUSE_SHARE * w.optics.seen_extinction();
    // The procedural short waves must follow the same shelter as the
    // lake's normals, or a mirror casts moving wavelets onto its bed.
    let exposure = match &w.form {
        WaterForm::Lake(lake) => lake.exposure.clamp(0.0, 1.0),
        _ => 1.0,
    };
    rows[0] = [level, w.caustics * exposure, RIPPLE_SCALE, fade];
    rows[1] = [lo.x, lo.y, hi.x, hi.y];
    let place = [within(origin.x), within(origin.z), 0.0, 0.0];
    if grid {
        rows[2] = caustic_grid(eye, origin);
        rows[3] = [place[0], place[1], 0.0, 1.0];
    } else {
        rows[2] = place;
    }
    rows[3][2] = match &w.form {
        WaterForm::Sea(sea) => {
            0.5 * og_env::ocean::SeaSpectrum::of(&sea.state)
                .significant_height()
                .max(0.0)
        }
        WaterForm::River(_) => -1.0,
        WaterForm::Lake(_) => 0.0,
    };
    rows
}

/// The grid's pass: the Hessian of the followed body's drawn surface, from
/// its wave field and its block (`shaders/water_caustics.wgsl`).
const CAUSTICS_WGSL: &str = wgsl_library!(
    "water_swash.wgsl",
    "water_waves.wgsl",
    "water_caustics.wgsl"
);

/// The caustics' own modules for [`crate::shader_sources`].
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("water caustics", CAUSTICS_WGSL.to_string());
}

/// `CausticBlock` in water_caustics.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct CausticGpu {
    waves: WavesGpu,
    grid: [f32; 4],
    seabed: [f32; 4],
    extent: [f32; 4],
}

/// The pass that writes the followed body's curvature into the caustics'
/// grid, a dispatch of [`CAUSTIC_RES`]² threads once a frame.
pub(crate) struct CausticsPass {
    pub(super) pipeline: super::Compute,
    layout: wgpu::BindGroupLayout,
    uniform: wgpu::Buffer,
    sampler: wgpu::Sampler,
    /// The frame's pass, planned ([`CausticsPass::prepare`]) and not yet
    /// recorded.
    cache: crate::gpu::bind_cache::SingleBindCache<(
        wgpu::TextureView,
        wgpu::TextureView,
        wgpu::Buffer,
    )>,
    armed: bool,
}

impl CausticsPass {
    pub fn new(device: &wgpu::Device) -> CausticsPass {
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: wgpu::ShaderStages::COMPUTE,
            ty,
            count: None,
        };
        let buffer = |ty| wgpu::BindingType::Buffer {
            ty,
            has_dynamic_offset: false,
            min_binding_size: None,
        };
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water caustics"),
            entries: &[
                entry(0, buffer(wgpu::BufferBindingType::Uniform)),
                entry(
                    1,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
                entry(
                    2,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    3,
                    buffer(wgpu::BufferBindingType::Storage { read_only: false }),
                ),
                entry(
                    4,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                ),
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("water caustics"),
                source: wgpu::ShaderSource::Wgsl(CAUSTICS_WGSL.into()),
            },
        );
        let pipeline = super::compute_pipeline(device, "water caustics", &layout, module, "main");
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("water caustics"),
                size: std::mem::size_of::<CausticGpu>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        // The cascades tile.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water caustics"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        CausticsPass {
            pipeline,
            layout,
            uniform,
            sampler,
            cache: crate::gpu::bind_cache::SingleBindCache::default(),
            armed: false,
        }
    }

    /// Plans the frame's pass over a body's wave `field` (`WaveSystem::field`:
    /// its cascades) with the texture of its `seabed` (a placeholder without
    /// a `shore`) and block `waves` into the grid `out` placed at `grid`
    /// ([`caustic_grid`]), for [`CausticsPass::encode`] to record after the
    /// field is transformed.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        (field, waves): (&wgpu::TextureView, &WavesGpu),
        (seabed, shore): (&wgpu::TextureView, Option<&super::body::WaterShore>),
        grid: [f32; 4],
        out: &wgpu::Buffer,
    ) {
        let block = CausticGpu {
            waves: *waves,
            grid,
            seabed: shore.map_or([0.0; 4], super::bodies::shore_map),
            extent: shore.map_or([0.0; 4], |s| {
                [s.field.columns as f32, s.field.rows as f32, 0.0, 0.0]
            }),
        };
        crate::traffic::write_buffer(queue, &self.uniform, 0, bytemuck::bytes_of(&block));
        let layout = &self.layout;
        let uniform = &self.uniform;
        let sampler = &self.sampler;
        self.cache
            .get_or_insert_with((field.clone(), seabed.clone(), out.clone()), || {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("water caustics"),
                    layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: uniform.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: wgpu::BindingResource::TextureView(field),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: wgpu::BindingResource::Sampler(sampler),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: out.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: wgpu::BindingResource::TextureView(seabed),
                        },
                    ],
                })
            });
        self.armed = true;
    }

    /// Records the pass [`CausticsPass::prepare`] planned: nothing without one.
    pub fn encode(&mut self, encoder: &mut crate::Encoder) {
        if !std::mem::take(&mut self.armed) {
            return;
        }
        let Some(group) = self.cache.get() else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("water caustics"),
            timestamp_writes: None,
        });
        pass.set_pipeline(self.pipeline.wait());
        pass.set_bind_group(0, group, &[]);
        pass.dispatch_workgroups(CAUSTIC_RES.div_ceil(8), CAUSTIC_RES.div_ceil(8), 1);
    }
}
