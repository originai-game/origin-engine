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
/// The map's format: a pipeline with no texture slot left reads
/// [`Trample::stored`] as read-only storage (`systems/terrain/fx.rs`).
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
    response: [f32; 4],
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

/// Where each pusher stood (its entity, absolute).
type Stood = Vec<(u64, DVec3)>;

/// [`Trample::save`].
pub(crate) struct TrampleSave {
    copy: Option<GpuCopy>,
    last: Option<(u64, IVec2)>,
    stood: Stood,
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
    /// What `view` and `stored` show, kept for a presentation checkpoint's copy.
    textures: [wgpu::Texture; 2],
    /// Current and previous map, sampled.
    pub(crate) view: wgpu::TextureView,
    /// The current map, read as storage. A texture of its own: DX12 reads
    /// storage in the writable state, which no sampled read may share, so
    /// one texture read both ways in a pass loses the device.
    pub(crate) stored: wgpu::TextureView,
    last: Option<(u64, IVec2)>,
    /// Where each pusher pressed at the last step (its entity, absolute).
    stood: Stood,
    /// `last` and `stood` once this frame's steps are recorded: a frame
    /// planned and left leaves them to the next.
    pending: Option<((u64, IVec2), Stood)>,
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
                    &self.textures.each_ref(),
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
            (Some(c), Some(g)) => c.back(
                encoder,
                &self.textures.each_ref(),
                &[&g.buffers[0], &g.buffers[1]],
            ),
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
        let texture = |label, width, usage| {
            device.create_texture(&wgpu::TextureDescriptor {
                label: Some(label),
                size: wgpu::Extent3d {
                    width,
                    height: side,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: FORMAT,
                usage: usage
                    | if compute {
                        wgpu::TextureUsages::STORAGE_BINDING
                            | wgpu::TextureUsages::COPY_SRC
                            | wgpu::TextureUsages::COPY_DST
                    } else {
                        wgpu::TextureUsages::empty()
                    },
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
        };
        let textures = [
            // Current and previous presentation, in the same grid.
            texture(
                "grass trample",
                2 * side,
                wgpu::TextureUsages::TEXTURE_BINDING,
            ),
            // Terrain binds the absent map as read-only storage too.
            texture(
                "grass trample stored",
                side,
                wgpu::TextureUsages::STORAGE_BINDING,
            ),
        ];
        let [view, stored] = textures
            .each_ref()
            .map(|t| t.create_view(&Default::default()));
        let layout = compute.then(|| {
            let c = wgpu::ShaderStages::COMPUTE;
            let presented = |binding| wgpu::BindGroupLayoutEntry {
                binding,
                visibility: c,
                ty: wgpu::BindingType::StorageTexture {
                    access: wgpu::StorageTextureAccess::WriteOnly,
                    format: FORMAT,
                    view_dimension: wgpu::TextureViewDimension::D2,
                },
                count: None,
            };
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
                    presented(3),
                    presented(4),
                ],
            })
        });
        Trample {
            layout,
            gpu: None,
            textures,
            view,
            stored,
            last: None,
            stood: Vec::new(),
            pending: None,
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
                wgpu::BindGroupEntry {
                    binding: 4,
                    resource: wgpu::BindingResource::TextureView(&self.stored),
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
        self.pending = None;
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
            present.response[3] = N as f32;
            present.count = [0.0, origin.y as f32, 0.0, 1.0];
            crate::traffic::write_buffer(queue, &uniform, 0, bytemuck::bytes_of(&present));
            self.steps = 1;
            return;
        }
        let previous = last.map_or(cell, |l| l.1);
        let pushers = nearest(scene, eye);
        let dt = 1.0 / scene.frame.tick_rate.max(1e-3);
        let history = if restart { &[] } else { self.stood.as_slice() };
        let motion = step_motion(&pushers, history, dt, count);
        // Full drag at 10 m/s; turn towards the contact direction at 30/s.
        let response = [10.0 * dt, 1.0 - (-30.0 * dt).exp(), CELL as f32, N as f32];
        let mut bytes = vec![0u8; (SLOT * count) as usize];
        for k in 0..count {
            let d = if k == 0 { cell - previous } else { IVec2::ZERO };
            let t = TrampleGpu {
                response,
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
                pushers: rows(&pushers, &motion, count - k - 1, corner),
            };
            let at = (SLOT * k) as usize;
            bytes[at..at + std::mem::size_of::<TrampleGpu>()]
                .copy_from_slice(bytemuck::bytes_of(&t));
        }
        crate::traffic::write_buffer(queue, &uniform, 0, &bytes);
        self.steps = count as u32;
        let stood = pushers.iter().map(|(p, at)| (p.entity, *at)).collect();
        self.pending = Some(((first + count - 1, cell), stood));
    }

    /// Whether the trample map has GPU compute steps to encode this frame.
    #[inline]
    pub(crate) fn has_work(&self) -> bool {
        self.gpu.is_some() && self.steps > 0
    }

    /// Records this frame's steps, before the grass generates.
    pub(crate) fn encode(&mut self, encoder: &mut crate::Encoder) {
        let Some(gpu) = self.gpu.as_ref().filter(|_| self.steps > 0) else {
            return;
        };
        if let Some((last, stood)) = self.pending.take() {
            self.last = Some(last);
            self.stood = stood;
        }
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

/// Per-tick displacements in absolute space. Reject the whole segment before
/// subdividing: a skipped frame must not turn a warp into several footprints.
/// Bound both speed (40 m/s) and the unobserved gap at low frame rates.
fn step_motion(
    pushers: &[(&GrassPusher, DVec3)],
    history: &[(u64, DVec3)],
    dt: f32,
    count: u64,
) -> Vec<DVec3> {
    let reach = (40.0 * f64::from(dt) * count as f64).min(4.0);
    pushers
        .iter()
        .map(|(p, at)| {
            history
                .iter()
                .find(|s| s.0 == p.entity)
                .map(|s| *at - s.1)
                .filter(|delta| delta.length_squared() <= reach * reach)
                .unwrap_or_default()
                / count as f64
        })
        .collect()
}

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

/// One swept segment per tick. Subtract the map corner before narrowing to
/// f32 so that a distant world's short strides still move across the grid.
fn rows(
    pushers: &[(&GrassPusher, DVec3)],
    motion: &[DVec3],
    remaining: u64,
    corner: DVec2,
) -> [[f32; 4]; 2 * MAX_PUSHERS] {
    let mut rows = [[0.0; 4]; 2 * MAX_PUSHERS];
    for (i, ((p, to), step)) in pushers.iter().zip(motion).enumerate() {
        let at = *to - *step * remaining as f64;
        rows[2 * i] = [
            (at.x - corner.x) as f32,
            (at.z - corner.y) as f32,
            p.radius,
            p.strength.clamp(0.0, 1.0),
        ];
        rows[2 * i + 1] = [
            at.y as f32,
            (at.y - step.y) as f32,
            step.x as f32,
            step.z as f32,
        ];
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missed_ticks_sweep_adjacent_segments_in_grid_space() {
        let p = GrassPusher::default();
        let start = DVec3::new(1e8, 2.0, -1e8);
        let end = start + DVec3::new(0.75, 0.375, -0.75);
        let pushers = [(&p, end)];
        let motion = step_motion(&pushers, &[(p.entity, start)], 1.0 / 60.0, 3);
        for k in 1..=3 {
            let r = rows(&pushers, &motion, 3 - k, DVec2::new(start.x, start.z));
            let t = k as f32;
            assert_eq!(&r[0][..2], &[0.25 * t, -0.25 * t]);
            assert_eq!(r[1], [2.0 + 0.125 * t, 1.875 + 0.125 * t, 0.25, -0.25]);
        }
    }

    #[test]
    fn spawn_restart_and_teleport_only_press_the_destination() {
        let p = GrassPusher::default();
        let pushers = [(&p, DVec3::ZERO)];
        let other = [(p.entity + 1, DVec3::X * 0.1)];
        let fast = [(p.entity, DVec3::X)];
        let gap = [(p.entity, DVec3::X * 5.0)];
        for (history, ticks) in [(&[][..], 1), (&other[..], 1), (&fast[..], 1), (&gap[..], 8)] {
            let motion = step_motion(&pushers, history, 1.0 / 60.0, ticks);
            assert_eq!(motion, [DVec3::ZERO]);
        }
    }
}
