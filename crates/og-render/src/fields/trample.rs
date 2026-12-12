//! The trample map (G3): where [`GrassPusher`]s (characters, horses, carts)
//! press what covers the ground, a camera-centred map of [`N`]² cells of
//! [`CELL`] metres records the push away from them, the lowest they reached,
//! and the seconds since each cell was last pressed
//! (`shaders/trample.wgsl`). og.CoverBlades blades bend away and flatten
//! under it and rise again over the field's `recovery`; scattered copies
//! part the same way; a terrain's lying snow and sand keep a track
//! (terrain_weather.wgsl `ground_track`). After Wohllaib, *Procedural Grass in
//! Ghost of Tsushima* (GDC 2021).
//!
//! Stepped once per tick on the GPU, like the wind field
//! ([`crate::fields`]): a frame at a tick already drawn steps
//! nothing. A renderer starting on a later tick knows nothing pressed
//! before it (the map is visual, not world state: the tick never reads it,
//! and nothing reads it back). Without compute it never runs and nothing
//! is pressed.

use crate::fields::catch_up::catch_up;
use crate::fields::window;
use crate::gpu::copy::GpuCopy;
use glam::{DVec2, DVec3, IVec2, Vec3};

/// Cells a side, and a cell (m): 64 m across.
pub const N: u32 = 256;
pub const CELL: f64 = 0.25;
/// The most pushers a tick presses with (the nearest the camera).
pub const MAX_PUSHERS: usize = 32;
/// The map's format: a pipeline with no texture slot left reads it as
/// read-only storage (`systems/terrain/fx.rs`).
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;

/// Something that presses the grass (og.CoverPusher): a vertical capsule
/// standing at `position` (its bottom), in the scene's space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct GrassPusher {
    /// What presses (og.CoverPusher's entity): a frame that steps several
    /// ticks presses each where this one stood at it, between where the
    /// last step left it and `position`.
    pub entity: u64,
    pub position: Vec3,
    /// Its reach on the ground (m).
    pub radius: f32,
    /// How tall it is (m): grass under a pusher floating higher than the
    /// blades is not touched.
    pub height: f32,
    /// How hard it presses, 0..1 (1 flattens).
    pub strength: f32,
}

/// trample_read.wgsl: what a reader of the map includes.
pub(crate) const READ_WGSL: &str = wgsl!("trample_read.wgsl");

pub(crate) fn source() -> String {
    wgsl!("trample.wgsl").to_string()
}

/// `Trample` in trample.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct TrampleGpu {
    corner: [f32; 4],
    shift: [f32; 4],
    count: [f32; 4],
    pushers: [[f32; 4]; 2 * MAX_PUSHERS],
}

const SLOT: u64 = 1280;
/// The most ticks one frame steps (a longer gap starts the map again).
const MAX_STEPS: u64 = crate::fields::MAX_CATCH_UP;

/// The map's first cell, in whole cells of the absolute world.
fn grid_cell(camera: DVec2) -> IVec2 {
    window::first_cell(camera, CELL, N)
}

struct Gpu {
    press: wgpu::ComputePipeline,
    store: wgpu::ComputePipeline,
    group: wgpu::BindGroup,
    uniform: wgpu::Buffer,
    /// The map's state and its step, kept for a presentation checkpoint's copy.
    buffers: [wgpu::Buffer; 2],
}

/// [`Trample::save`].
pub(crate) struct TrampleSave {
    copy: Option<GpuCopy>,
    last: Option<(u64, IVec2)>,
    stood: Vec<(u64, DVec3)>,
}

impl TrampleSave {
    pub(crate) fn bytes(&self) -> u64 {
        self.copy.as_ref().map_or(0, GpuCopy::bytes)
    }
}

/// The map: its GPU state, and the tick and grid it last stepped at.
pub(crate) struct Trample {
    layout: Option<wgpu::BindGroupLayout>,
    gpu: Option<Gpu>,
    _texture: wgpu::Texture,
    pub(crate) view: wgpu::TextureView,
    last: Option<(u64, IVec2)>,
    /// Where each pusher pressed at the last step (its entity, absolute).
    stood: Vec<(u64, DVec3)>,
    steps: u32,
    /// This frame's map for the fields: its min corner from the scene's
    /// origin (x, z), cell, cells a side (0: nothing pressed).
    grid: [f32; 4],
}

impl Trample {
    /// The map as the last frame left it, copied for a presentation
    /// checkpoint (`renderer/history.rs`).
    pub(crate) fn save(
        &self,
        device: &wgpu::Device,
        encoder: &mut wgpu::CommandEncoder,
    ) -> TrampleSave {
        TrampleSave {
            copy: self.gpu.as_ref().map(|g| {
                GpuCopy::of(
                    device,
                    encoder,
                    &[&self._texture],
                    &[&g.buffers[0], &g.buffers[1]],
                )
            }),
            last: self.last,
            stood: self.stood.clone(),
        }
    }

    /// Brings back [`Trample::save`]'s map; true when it came back (or
    /// neither had one), else the map starts again.
    pub(crate) fn restore(
        &mut self,
        encoder: &mut wgpu::CommandEncoder,
        saved: &TrampleSave,
    ) -> bool {
        let back = match (&saved.copy, &self.gpu) {
            (Some(c), Some(g)) => {
                c.back(encoder, &[&self._texture], &[&g.buffers[0], &g.buffers[1]])
            }
            (None, None) => true,
            (None, Some(_)) => saved.last.is_none(),
            (Some(_), None) => false,
        };
        self.last = if back { saved.last } else { None };
        self.stood = if back {
            saved.stood.clone()
        } else {
            Vec::new()
        };
        back
    }

    pub(crate) fn new(device: &wgpu::Device, compute: bool) -> Trample {
        let side = if compute { N } else { 1 };
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("grass trample"),
            size: wgpu::Extent3d {
                // Current and previous presentation, in the same grid.
                width: 2 * side,
                height: side,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            // Terrain binds the absent map as read-only storage too.
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::STORAGE_BINDING
                | if compute {
                    wgpu::TextureUsages::COPY_SRC | wgpu::TextureUsages::COPY_DST
                } else {
                    wgpu::TextureUsages::empty()
                },
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&Default::default());
        let layout = compute.then(|| {
            let c = wgpu::ShaderStages::COMPUTE;
            let storage = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: c,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Storage { read_only: false },
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            };
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("grass trample"),
                entries: &[
                    wgpu::BindGroupLayoutEntry {
                        binding: 0,
                        visibility: c,
                        ty: wgpu::BindingType::Buffer {
                            ty: wgpu::BufferBindingType::Uniform,
                            has_dynamic_offset: true,
                            min_binding_size: wgpu::BufferSize::new(
                                std::mem::size_of::<TrampleGpu>() as u64,
                            ),
                        },
                        count: None,
                    },
                    storage(1),
                    storage(2),
                    wgpu::BindGroupLayoutEntry {
                        binding: 3,
                        visibility: c,
                        ty: wgpu::BindingType::StorageTexture {
                            access: wgpu::StorageTextureAccess::WriteOnly,
                            format: FORMAT,
                            view_dimension: wgpu::TextureViewDimension::D2,
                        },
                        count: None,
                    },
                ],
            })
        });
        Trample {
            layout,
            gpu: None,
            _texture: texture,
            view,
            last: None,
            stood: Vec::new(),
            steps: 0,
            grid: [0.0; 4],
        }
    }

    /// This frame's map for the fields (`GrassGen.trample`).
    pub(crate) fn grid(&self) -> [f32; 4] {
        self.grid
    }

    fn gpu(&mut self, device: &wgpu::Device) -> Option<&Gpu> {
        let layout = self.layout.as_ref()?;
        if self.gpu.is_some() {
            return self.gpu.as_ref();
        }
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("grass trample"),
                source: wgpu::ShaderSource::Wgsl(source().into()),
            },
        );
        let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("grass trample"),
            bind_group_layouts: &[Some(layout)],
            immediate_size: 0,
        });
        let pipeline = |entry| {
            crate::traffic::create_compute_pipeline(
                device,
                &wgpu::ComputePipelineDescriptor {
                    label: Some("grass trample"),
                    layout: Some(&pl),
                    module: &module,
                    entry_point: Some(entry),
                    compilation_options: Default::default(),
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        };
        let cells = u64::from(N) * u64::from(N) * 16;
        let buffer = |label| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size: cells,
                    // Copied for a presentation checkpoint (renderer/history.rs).
                    usage: wgpu::BufferUsages::STORAGE
                        | wgpu::BufferUsages::COPY_SRC
                        | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let (state, scratch) = (buffer("grass trample"), buffer("grass trample step"));
        let uniform = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("grass trample"),
                size: SLOT * MAX_STEPS,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("grass trample"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &uniform,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<TrampleGpu>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: state.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: scratch.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(&self.view),
                },
            ],
        });
        self.gpu = Some(Gpu {
            press: pipeline("press"),
            store: pipeline("store"),
            group,
            uniform,
            buffers: [state, scratch],
        });
        self.gpu.as_ref()
    }

    /// Plans this frame's steps (one per tick since the last stepped) and
    /// writes their uniforms. Runs once a scene has pushers and grass or
    /// scatter to press, and keeps running while that holds (pressed grass
    /// recovers after its pushers leave).
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
    ) {
        self.steps = 0;
        let wanted = !scene.atmosphere.grass_pushers.is_empty() || self.last.is_some();
        let vegetation = !scene.world.grass.is_empty() || !scene.world.scatters.is_empty();
        // Snow or sand lying on a terrain keeps a track.
        let cover = !scene.world.terrains.is_empty()
            && scene
                .atmosphere
                .surface_weather
                .as_ref()
                .is_some_and(|w| w.snow > 0.0 || w.dust > 0.0);
        if self.layout.is_none() || !wanted || !(vegetation || cover) {
            self.grid = [0.0; 4];
            self.last = None;
            self.stood.clear();
            return;
        }
        self.step(device, queue, scene);
    }

    /// [`Trample::prepare`]'s steps once the map runs: its pipeline and
    /// buffers, made the first time, and the steps' uniforms.
    // A guarded entry into the engine's `render3d` module (wasm-modules.json).
    #[inline(never)]
    fn step(&mut self, device: &wgpu::Device, queue: &wgpu::Queue, scene: &crate::RenderScene) {
        let fresh = self.gpu.is_none();
        let Some(gpu) = self.gpu(device) else {
            self.grid = [0.0; 4];
            return;
        };
        let uniform = gpu.uniform.clone();
        let origin = scene.frame.origin.as_dvec3();
        let eye = scene.frame.camera.position.as_dvec3() + origin;
        let last = if fresh { None } else { self.last };
        let steps = catch_up(last.map(|l| l.0), scene.frame.tick, 1);
        let (restart, first, count) = (steps.restart, steps.first, steps.count);
        let cell = match last {
            Some((_, cell)) if count == 0 => cell,
            _ => grid_cell(DVec2::new(eye.x, eye.z)),
        };
        let corner = window::corner(cell, CELL);
        let rel = window::corner_from(cell, CELL, DVec2::new(origin.x, origin.z));
        self.grid = [rel.x, rel.y, CELL as f32, N as f32];
        // A repeated tick presents the same state in both halves, without
        // advancing recovery or moving the map under a new camera.
        if count == 0 {
            let mut present = <TrampleGpu as bytemuck::Zeroable>::zeroed();
            present.corner[3] = N as f32;
            present.count = [0.0, origin.y as f32, 0.0, 1.0];
            crate::traffic::write_buffer(queue, &uniform, 0, bytemuck::bytes_of(&present));
            self.steps = 1;
            return;
        }
        let previous = last.map_or(cell, |l| l.1);
        let pushers = nearest(scene, eye);
        let dt = 1.0 / scene.frame.tick_rate.max(1e-3);
        // Where each stood at the last step, when it came here by a path:
        // one new to the map, or gone further than anything runs, pressed
        // nothing on the way.
        let reach = FASTEST * f64::from(dt) * count as f64;
        let from: Vec<DVec3> = pushers
            .iter()
            .map(|(p, at)| {
                self.stood
                    .iter()
                    .find(|s| !restart && s.0 == p.entity)
                    .map(|s| s.1)
                    .filter(|was| was.distance(*at) <= reach)
                    .unwrap_or(*at)
            })
            .collect();
        let mut bytes = vec![0u8; (SLOT * count) as usize];
        for k in 0..count {
            let d = if k == 0 { cell - previous } else { IVec2::ZERO };
            let t = TrampleGpu {
                corner: [corner.x as f32, corner.y as f32, CELL as f32, N as f32],
                shift: [
                    d.x as f32,
                    d.y as f32,
                    f32::from(u8::from(restart && k == 0)),
                    dt,
                ],
                count: [
                    pushers.len() as f32,
                    origin.y as f32,
                    f32::from(u8::from(k == 0 && !restart)),
                    0.0,
                ],
                pushers: rows(&pushers, &from, (k + 1) as f64 / count as f64),
            };
            let at = (SLOT * k) as usize;
            bytes[at..at + std::mem::size_of::<TrampleGpu>()]
                .copy_from_slice(bytemuck::bytes_of(&t));
        }
        crate::traffic::write_buffer(queue, &uniform, 0, &bytes);
        self.steps = count as u32;
        self.last = Some((first + count - 1, cell));
        self.stood = pushers.iter().map(|(p, at)| (p.entity, *at)).collect();
    }

    /// Whether the trample map has GPU compute steps to encode this frame.
    #[inline]
    pub(crate) fn has_work(&self) -> bool {
        self.gpu.is_some() && self.steps > 0
    }

    /// Records this frame's steps, before the grass generates.
    pub(crate) fn encode(&self, encoder: &mut crate::Encoder) {
        let Some(gpu) = self.gpu.as_ref().filter(|_| self.steps > 0) else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("grass trample"),
            timestamp_writes: None,
        });
        let groups = N.div_ceil(8);
        for k in 0..self.steps {
            pass.set_bind_group(0, &gpu.group, &[(SLOT * u64::from(k)) as u32]);
            for p in [&gpu.press, &gpu.store] {
                pass.set_pipeline(p);
                pass.dispatch_workgroups(groups, groups, 1);
            }
        }
    }
}

/// The fastest a pusher comes by a path (m/s): one further from where the
/// last step left it than this was put there, and pressed nothing between.
const FASTEST: f64 = 100.0;

/// The scene's pushers nearest the eye (world `eye`), at most
/// [`MAX_PUSHERS`], each with where it stands (absolute).
fn nearest(scene: &crate::RenderScene, eye: DVec3) -> Vec<(&GrassPusher, DVec3)> {
    let origin = scene.frame.origin.as_dvec3();
    let mut near: Vec<(&GrassPusher, DVec3)> = scene
        .atmosphere
        .grass_pushers
        .iter()
        .filter(|p| p.radius > 0.0 && p.strength > 0.0 && p.position.is_finite())
        .map(|p| (p, p.position.as_dvec3() + origin))
        .collect();
    near.sort_by(|a, b| {
        a.1.distance_squared(eye)
            .total_cmp(&b.1.distance_squared(eye))
    });
    near.truncate(MAX_PUSHERS);
    near
}

/// `pushers` as trample.wgsl's rows, each `share` of the way from where
/// the last step left it (`from`) to where it stands: a frame's steps
/// press where the pushers stood at each tick, as frames drawn at every
/// tick would have.
fn rows(
    pushers: &[(&GrassPusher, DVec3)],
    from: &[DVec3],
    share: f64,
) -> [[f32; 4]; 2 * MAX_PUSHERS] {
    let mut rows = [[0.0; 4]; 2 * MAX_PUSHERS];
    for (i, ((p, to), from)) in pushers.iter().zip(from).enumerate() {
        let at = from.lerp(*to, share);
        rows[2 * i] = [
            at.x as f32,
            at.z as f32,
            p.radius,
            p.strength.clamp(0.0, 1.0),
        ];
        rows[2 * i + 1] = [at.y as f32, at.y as f32 + p.height.max(0.0), 0.0, 0.0];
    }
    rows
}
