//! The cover field: what covers the ground and the sky over it around the
//! camera, as one picture the ground, the blades and the far canopy all
//! read (cover_field.wgsl `cover_at`), so a meadow, a forest and the
//! ground under them read as one surface from near to the horizon.
//!
//! **Clipmap.** [`FieldSize::levels`] levels of [`FieldSize::side`]²
//! texels around the camera, each [`FieldSize::ratio`] times coarser than
//! the one inside it. Each level is a torus fixed to the world: world
//! texel `w` lives in slot `w mod side`, so as the camera moves only the
//! texels that come into a level's window are written, and a reader
//! reads it at the world position's place on the torus. Every
//! frame also rewrites [`BAND_ROWS`] rows of each level (the year turning,
//! the ground's tiles streaming in), and everything when the covers change.
//!
//! **Texels** (cover_field_update.wgsl): each cover's chance there by the
//! kernel's rules (the same `cover_chance` the copies and blades grow by,
//! read from the terrain's tiles at the pyramid level matching the
//! texel), times how much of the ground or the sky its growth covers; from
//! those the premultiplied mean colours of the ground's cover and of the
//! canopy (each through the year), the canopy's height, how damp the
//! ground is and how dry its cover, and the ground's height.
//!
//! **Storage.** One `rgba32uint` texel a level, its values as bytes (the
//! colours' square roots), read-only storage to the readers and filtered
//! in cover_field.wgsl: the
//! readers' sampled-texture slots (16 a stage on the compatibility floor)
//! are spent.
//!
//! **Readers** bind it in their own group ([`CoverField::reader_entries`],
//! [`reader_layout_entries`], [`reader_wgsl`]); without compute, or with
//! nothing growing, the field holds no level and `cover_at` answers 0.
//!
//! **The far canopy** (`cover_canopy_far`): past the distance the trees'
//! copies hand over at ([`FieldCover::handoff`]), the ground's surface
//! takes the canopy's colour and light, one continuous canopy to the
//! horizon in place of the copies.

use super::field_inputs::{CoverGpu, FieldCover, MAX_COVERS, NO_AREA, covers_of};
use super::ground::ground_of;
use crate::ground::{GroundDraw, GroundGpu};
use glam::{Mat4, Vec3};
use std::hash::{Hash, Hasher};

/// The most levels a field holds.
pub(crate) const MAX_LEVELS: usize = 4;
/// Rows of each level rewritten every frame.
const BAND_ROWS: u32 = 32;
/// The tallest canopy the field holds (m): its height byte's whole
/// (`COVER_TALLEST` in the writer's and readers' WGSL).
const TALLEST: f32 = 64.0;
/// Where the far canopy starts with no tree to hand over from (m).
const NEVER: f32 = 1e30;
/// The update's uniform slot (the dynamic offset's alignment).
const SLOT: u64 = 256;

/// A field's extent: its levels, their texels per side, the finest
/// level's texel (m) and each level's over the one inside it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct FieldSize {
    pub levels: u32,
    pub side: u32,
    pub finest: f32,
    pub ratio: f32,
}

impl FieldSize {
    /// The field `quality` draws ([`VegetationBudget`]'s levels and side),
    /// from 1 m texels, each level 8 times coarser (at 256²: windows of
    /// 256 m, 2 km and 16 km).
    ///
    /// [`VegetationBudget`]: super::budget::VegetationBudget
    pub(crate) fn of(quality: &crate::RenderQuality) -> FieldSize {
        let b = super::budget::VegetationBudget::of(quality.vegetation);
        FieldSize {
            levels: b.field_levels.min(MAX_LEVELS as u32),
            side: b.field_size.max(1),
            finest: 1.0,
            ratio: 8.0,
        }
    }

    fn texel(&self, level: u32) -> f32 {
        self.finest * self.ratio.powi(level as i32)
    }

    /// No field: one texel, no level.
    const NONE: FieldSize = FieldSize {
        levels: 0,
        side: 1,
        finest: 1.0,
        ratio: 8.0,
    };
}

/// `CoverFieldView` in cover_field.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
struct ViewGpu {
    info: [f32; 4],
    level: [[f32; 4]; MAX_LEVELS],
    wrap: [[f32; 4]; MAX_LEVELS],
}

/// `CoverFieldUpdate` in cover_field_update.wgsl.
#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct UpdateGpu {
    to_terrain: [[f32; 4]; 4],
    window: [i32; 4],
    shape: [f32; 4],
    rows: [u32; 4],
    corner: [f32; 4],
    ground: [f32; 4],
    year: [[f32; 4]; 2],
}

/// The update's pipeline and what it binds (made with compute).
struct Update {
    out_layout: wgpu::BindGroupLayout,
    out_group: wgpu::BindGroup,
    job_layout: wgpu::BindGroupLayout,
    pipeline: Option<crate::deferred::Deferred<wgpu::ComputePipeline>>,
    uniforms: wgpu::Buffer,
    slots: u64,
    density: wgpu::TextureView,
    /// Per drawn terrain, its job, covers and their group.
    jobs: Vec<Job>,
}

/// A drawn terrain's part of the update.
struct Planned {
    model: Mat4,
    size: glam::Vec2,
    cell: glam::Vec2,
    covers: u32,
}

struct Job {
    job: wgpu::Buffer,
    covers: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// A frame's update: per dispatch, the terrain draw it reads, its job and
/// its uniform's offset.
#[derive(Default)]
pub(crate) struct CoverFieldFrame {
    dispatches: Vec<(usize, usize, u32)>,
    groups: u32,
}

pub(crate) struct CoverField {
    size: FieldSize,
    texels: wgpu::TextureView,
    view: wgpu::Buffer,
    revision: u64,
    windows: [Option<[i32; 2]>; MAX_LEVELS],
    band: u32,
    inputs: u64,
    update: Option<Update>,
}

/// The field's texels: a layer a level.
fn texture(device: &wgpu::Device, size: FieldSize) -> wgpu::TextureView {
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("cover field"),
        size: wgpu::Extent3d {
            width: size.side,
            height: size.side,
            depth_or_array_layers: size.levels.max(1),
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::STORAGE_BINDING,
        view_formats: &[],
        texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
    });
    texture.create_view(&wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    })
}

/// The texels' format.
const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;

/// The reader's bindings `first` (the view) and `first + 1` (the
/// texels), visible to `stages`.
pub(crate) fn reader_layout_entries(
    first: u32,
    stages: wgpu::ShaderStages,
) -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: first,
            visibility: stages,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: first + 1,
            visibility: stages,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::ReadOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            },
            count: None,
        },
    ]
}

/// The reader's declarations at `group`, bindings `first` on, and
/// cover_field.wgsl.
pub(crate) fn reader_wgsl(group: u32, first: u32) -> String {
    format!(
        "const COVER_TALLEST: f32 = {TALLEST:?};\n\
         @group({group}) @binding({first}) var<uniform> cover_view: CoverFieldView;\n\
         @group({group}) @binding({}) var cover_field: texture_storage_2d_array<rgba32uint, read>;\n{}",
        first + 1,
        wgsl!("cover_field.wgsl"),
    )
}

/// The update's module (cover_field_update.wgsl and what it reads).
pub(crate) fn update_source() -> String {
    [
        &format!("const COVER_TALLEST: f32 = {TALLEST:?};\n"),
        crate::LIBRARY_WGSL,
        crate::foliage::WIND_WGSL,
        crate::foliage::WIND_LEAN_WGSL,
        crate::foliage::WGSL,
        crate::ground::TERRAIN_WGSL,
        &og_cover::gpu::wgsl::rules_source(2, 0, super::ground::WGSL),
        wgsl!("cover_field_update.wgsl"),
    ]
    .concat()
}

impl CoverField {
    /// An empty field; with `compute` its update can run.
    pub(crate) fn new(device: &wgpu::Device, compute: bool) -> CoverField {
        let size = FieldSize::NONE;
        let texels = self::texture(device, size);
        let view = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field view"),
                size: std::mem::size_of::<ViewGpu>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut field = CoverField {
            size,
            texels,
            view,
            revision: 0,
            windows: [None; MAX_LEVELS],
            band: 0,
            inputs: 0,
            update: None,
        };
        if compute {
            field.update = Some(Update::new(device, &field));
        }
        field
    }

    /// Bumped whenever the textures are made again: a reader's group
    /// made with [`Self::reader_entries`] is stale past it.
    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// The reader's group entries `first` and `first + 1`.
    pub(crate) fn reader_entries(&self, first: u32) -> [wgpu::BindGroupEntry<'_>; 2] {
        [
            wgpu::BindGroupEntry {
                binding: first,
                resource: self.view.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: first + 1,
                resource: wgpu::BindingResource::TextureView(&self.texels),
            },
        ]
    }

    /// Sizes the field for `scene` (before its readers bind it: a new size
    /// makes new texels and bumps [`Self::revision`]).
    pub(crate) fn resize(&mut self, device: &wgpu::Device, scene: &crate::RenderScene) {
        let grows = !scene.world.grass.is_empty() || !scene.world.scatters.is_empty();
        let want = if self.update.is_some() && grows && !scene.world.terrains.is_empty() {
            FieldSize::of(&scene.frame.quality)
        } else {
            FieldSize::NONE
        };
        if want.side == self.size.side && want.levels == self.size.levels {
            return;
        }
        self.texels = self::texture(device, want);
        self.size = want;
        self.revision += 1;
        self.windows = [None; MAX_LEVELS];
        if let Some(u) = &mut self.update {
            u.out_group = Update::out_group_with(device, &u.out_layout, &u.uniforms, &self.texels);
        }
    }

    /// Plans this frame's update over the drawn terrains `draws`, the
    /// camera at `eye` (the frame's coordinates) with `focal` pixels per
    /// unit of tangent. `crown(mesh)`: a mesh's crown radius and top when
    /// it is a tree's.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &crate::RenderScene,
        eye: Vec3,
        focal: f32,
        ground: &dyn GroundGpu,
        draws: &[impl GroundDraw],
        crown: &dyn Fn(crate::MeshHandle) -> Option<(f32, f32)>,
    ) -> CoverFieldFrame {
        let want = self.size;
        let mut view = ViewGpu::default();
        let mut frame = CoverFieldFrame::default();
        let origin = scene.frame.origin;
        view.info = [want.levels as f32, want.side as f32, 0.0, NEVER];
        let Some(update) = &mut self.update else {
            crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
            return frame;
        };
        if want.levels == 0 || draws.is_empty() {
            view.info[0] = 0.0;
            crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
            return frame;
        }
        // Each drawn terrain's covers as the kernel's job and the field's table.
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        let mut jobs: Vec<Option<Planned>> = Vec::new();
        update.jobs.truncate(draws.len());
        for (i, d) in draws.iter().enumerate() {
            let t = &scene.world.terrains[d.terrain()];
            let Some(layout) = ground.layout_of(t.terrain.index()) else {
                jobs.push(None);
                continue;
            };
            let covers: Vec<FieldCover> = covers_of(scene, d.terrain(), focal, crown);
            for c in &covers {
                view.info[3] = view.info[3].min(c.handoff);
            }
            let cg = ground_of(&layout, &t.layers);
            let rules: Vec<_> = covers.iter().map(|c| c.rule.clone()).collect();
            let Ok(job) = og_cover::gpu::job(&cg.ground, &rules, &cg.rasters, NO_AREA, NO_AREA)
            else {
                jobs.push(None);
                continue;
            };
            let mut table = [CoverGpu::default(); MAX_COVERS];
            for (n, c) in covers.iter().enumerate() {
                let k = job.order.iter().position(|o| *o == n).unwrap_or(n);
                table[n] = c.gpu(k);
            }
            format!("{covers:?}{:?}", t.transform).hash(&mut hasher);
            if update.jobs.len() <= i {
                update
                    .jobs
                    .push(Job::new(device, &update.job_layout, &update.density));
            }
            let j = &update.jobs[i];
            crate::traffic::write_buffer(queue, &j.job, 0, bytemuck::bytes_of(&job.gpu));
            crate::traffic::write_buffer(queue, &j.covers, 0, bytemuck::cast_slice(&table));
            let quads = glam::Vec2::new((layout.columns - 1) as f32, (layout.rows - 1) as f32);
            jobs.push(Some(Planned {
                model: t.transform,
                size: layout.size,
                cell: layout.size / quads,
                covers: covers.len() as u32,
            }));
        }
        let inputs = hasher.finish();
        let full = inputs != self.inputs;
        self.inputs = inputs;
        if update.pipeline.is_none() {
            let Some(layout) = ground.group_layout() else {
                crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
                return frame;
            };
            update.pipeline = Some(Update::pipeline(
                device,
                &update.out_layout,
                layout,
                &update.job_layout,
            ));
        }
        let year = crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves);
        let side = want.side as i32;
        let world = eye + origin;
        let mut rows = Vec::new();
        for l in 0..want.levels {
            let t = want.texel(l);
            let lo = [
                (f64::from(world.x) / f64::from(t)).floor() as i32 - side / 2,
                (f64::from(world.z) / f64::from(t)).floor() as i32 - side / 2,
            ];
            let old = self.windows[l as usize]
                .filter(|_| !full)
                .unwrap_or([i32::MIN / 2; 2]);
            self.windows[l as usize] = Some(lo);
            let span = f64::from(want.side) * f64::from(t);
            let inv = 1.0 / span;
            let half = span as f32 * 0.5;
            let corner = [
                (f64::from(lo[0]) * f64::from(t) - f64::from(origin.x)) as f32,
                (f64::from(lo[1]) * f64::from(t) - f64::from(origin.z)) as f32,
            ];
            view.level[l as usize] = [corner[0] + half, corner[1] + half, half, inv as f32];
            view.wrap[l as usize] = [
                (f64::from(origin.x) * inv).rem_euclid(1.0) as f32,
                (f64::from(origin.z) * inv).rem_euclid(1.0) as f32,
                0.0,
                0.0,
            ];
            let mut first = true;
            for (k, j) in jobs.iter().enumerate() {
                let Some(p) = j else { continue };
                // The pyramid level whose samples are as far apart as the texels.
                let along = crate::ground::horizontal_scale(p.model).max(1e-6);
                let lod = (t / (p.cell.x * along).max(1e-3)).log2().floor().max(0.0);
                rows.push(UpdateGpu {
                    to_terrain: p.model.inverse().to_cols_array_2d(),
                    window: [lo[0], lo[1], old[0], old[1]],
                    shape: [t, want.side as f32, l as f32, f32::from(u8::from(full))],
                    rows: [self.band % want.side, BAND_ROWS, u32::from(first), p.covers],
                    corner: [corner[0], corner[1], p.size.x, p.size.y],
                    ground: [lod, 0.0, p.cell.x, p.cell.y],
                    year,
                });
                first = false;
                frame.dispatches.push((k, k, 0));
            }
        }
        self.band = (self.band + BAND_ROWS) % want.side.max(1);
        crate::traffic::write_buffer(queue, &self.view, 0, bytemuck::bytes_of(&view));
        update.reserve(device, &self.texels, rows.len() as u64);
        for (n, r) in rows.iter().enumerate() {
            crate::traffic::write_buffer(
                queue,
                &update.uniforms,
                n as u64 * SLOT,
                bytemuck::bytes_of(r),
            );
            frame.dispatches[n].2 = (n as u64 * SLOT) as u32;
        }
        frame.groups = want.side.div_ceil(8);
        frame
    }

    /// Records the frame's update (before every pass that reads it).
    pub(crate) fn encode(
        &self,
        encoder: &mut crate::Encoder,
        frame: &CoverFieldFrame,
        draws: &[impl GroundDraw],
    ) {
        let Some(u) = &self.update else { return };
        let Some(pipeline) = u.pipeline.as_ref().map(|p| p.wait()) else {
            return;
        };
        if frame.dispatches.is_empty() {
            return;
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("cover field"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        for &(draw, job, offset) in &frame.dispatches {
            pass.set_bind_group(0, &u.out_group, &[offset]);
            pass.set_bind_group(1, draws[draw].group(), &[0]);
            pass.set_bind_group(2, &u.jobs[job].group, &[]);
            pass.dispatch_workgroups(frame.groups, frame.groups, 1);
        }
    }
}

impl Update {
    fn new(device: &wgpu::Device, field: &CoverField) -> Update {
        let cs = wgpu::ShaderStages::COMPUTE;
        let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
            binding,
            visibility: cs,
            ty,
            count: None,
        };
        let store = |format| wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        };
        let out_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover field"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: true,
                        min_binding_size: wgpu::BufferSize::new(
                            std::mem::size_of::<UpdateGpu>() as u64
                        ),
                    },
                ),
                entry(1, store(FORMAT)),
            ],
        });
        let job_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("cover field job"),
            entries: &[
                entry(
                    0,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    1,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(
                    2,
                    wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2Array,
                        multisampled: false,
                    },
                ),
            ],
        });
        // No cover reads a density map in the field yet: one empty layer.
        let density = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("cover field density"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R8Unorm,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
            })
            .create_view(&wgpu::TextureViewDescriptor {
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            });
        let uniforms = Self::uniforms(device, 16);
        let out_group = Self::out_group_with(device, &out_layout, &uniforms, &field.texels);
        Update {
            out_layout,
            out_group,
            job_layout,
            pipeline: None,
            uniforms,
            slots: 16,
            density,
            jobs: Vec::new(),
        }
    }

    fn uniforms(device: &wgpu::Device, slots: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("cover field update"),
                size: slots * SLOT,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    fn out_group_with(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        uniforms: &wgpu::Buffer,
        texels: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover field"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: uniforms,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<UpdateGpu>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(texels),
                },
            ],
        })
    }

    /// Room for `rows` dispatches' uniforms (the out group made again
    /// with a larger buffer).
    fn reserve(&mut self, device: &wgpu::Device, texels: &wgpu::TextureView, rows: u64) {
        if rows <= self.slots {
            return;
        }
        self.slots = rows.next_power_of_two();
        self.uniforms = Self::uniforms(device, self.slots);
        self.out_group = Self::out_group_with(device, &self.out_layout, &self.uniforms, texels);
    }

    fn pipeline(
        device: &wgpu::Device,
        out: &wgpu::BindGroupLayout,
        terrain: &wgpu::BindGroupLayout,
        job: &wgpu::BindGroupLayout,
    ) -> crate::deferred::Deferred<wgpu::ComputePipeline> {
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("cover field"),
                source: wgpu::ShaderSource::Wgsl(update_source().into()),
            },
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("cover field"),
            bind_group_layouts: &[Some(out), Some(terrain), Some(job)],
            immediate_size: 0,
        });
        let device = device.clone();
        let pipeline = crate::deferred::Deferred::anywhere(move || {
            crate::traffic::create_compute_pipeline(
                &device,
                &wgpu::ComputePipelineDescriptor {
                    label: Some("cover field"),
                    layout: Some(&layout),
                    module: &module,
                    entry_point: Some("cover_field_update"),
                    compilation_options: Default::default(),
                    cache: crate::pipeline_cache::of(&device).as_ref(),
                },
            )
        });
        crate::deferred::Start::start(&pipeline);
        pipeline
    }
}

impl Job {
    fn new(
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        density: &wgpu::TextureView,
    ) -> Job {
        let make = |label, size: u64, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some(label),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let job = make(
            "cover field job",
            std::mem::size_of::<og_cover::gpu::JobGpu>() as u64,
            wgpu::BufferUsages::STORAGE,
        );
        let covers = make(
            "cover field covers",
            (MAX_COVERS * std::mem::size_of::<CoverGpu>()) as u64,
            wgpu::BufferUsages::UNIFORM,
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("cover field job"),
            layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: job.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: covers.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(density),
                },
            ],
        });
        Job { job, covers, group }
    }
}
