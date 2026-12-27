//! Seams with the ground: where an object with a material of its own stands
//! in the terrain, the band at its foot ([`crate::InstanceFx::seam`] of its
//! material's `seamWidth`) is shaded again as the ground and blended over
//! the lit scene (seam_ground.wgsl).
//!
//! The prepass marks each such object's pixels in its outline target
//! (common.wgsl `seam_bytes`). A compute pass lists the 2x2 tiles holding a
//! pixel of the band and the main pass draws those alone; a device whose
//! vertex stage reads no storage draws the whole screen and drops the rest
//! by pixel. Main camera only, and only in a frame with a prepass: a frame
//! without one, the reflections, the views and the probes keep hard edges.

use super::*;
use std::cell::RefCell;

/// A tile's side in pixels (seam_band.wgsl `SEAM_TILE`).
const TILE: u32 = 2;

pub(crate) struct SeamGround {
    /// The draw's group 2: the prepass's depth and marks, and the tiles.
    pub layout: wgpu::BindGroupLayout,
    tiles: Option<Tiles>,
    sets: RefCell<Vec<Set>>,
}

/// The tiles' pick, where the vertex stage can read what it lists.
struct Tiles {
    frame: wgpu::BindGroupLayout,
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::ComputePipeline>,
}

/// One terrain's buffers and groups, for the targets they were made of.
struct Set {
    key: [wgpu::TextureView; 2],
    draw: wgpu::BindGroup,
    /// The arguments its draw reads, with the groups that fill them.
    picked: Option<(wgpu::Buffer, [wgpu::BindGroup; 2])>,
}

fn target(binding: u32, visibility: wgpu::ShaderStages) -> wgpu::BindGroupLayoutEntry {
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

fn storage(
    binding: u32,
    visibility: wgpu::ShaderStages,
    read_only: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    }
}

impl SeamGround {
    pub(super) fn new(
        device: &wgpu::Device,
        terrain: &wgpu::BindGroupLayout,
        vertex_storage: bool,
    ) -> Self {
        let (v, f, c) = (
            wgpu::ShaderStages::VERTEX,
            wgpu::ShaderStages::FRAGMENT,
            wgpu::ShaderStages::COMPUTE,
        );
        let group = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        // The quads' corners need the targets' size.
        let mut entries = vec![target(2, v | f), target(3, f)];
        if vertex_storage {
            entries.push(storage(4, v, true));
        }
        let tiles = vertex_storage.then(|| {
            let frame = group("seam tiles frame", &[crate::uniform_entry(0, c)]);
            let layout = group(
                "seam tiles",
                &[
                    target(2, c),
                    target(3, c),
                    storage(5, c, false),
                    storage(6, c, false),
                ],
            );
            let pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("seam tiles"),
                bind_group_layouts: &[Some(&frame), Some(terrain), Some(&layout)],
                immediate_size: 0,
            });
            let module = crate::deferred::module(device, "seam tiles", seam_tiles_source());
            let device = device.clone();
            Tiles {
                frame,
                layout,
                pipeline: Deferred::anywhere(move || {
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("seam tiles"),
                            layout: Some(&pl),
                            module: module.module(),
                            entry_point: Some("pick_seam_tiles"),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                }),
            }
        });
        Self {
            layout: group("terrain seams", &entries),
            tiles,
            sets: RefCell::default(),
        }
    }

    pub(super) fn start(&self) {
        if let Some(t) = &self.tiles {
            crate::deferred::Start::start(&t.pipeline);
        }
    }

    pub(super) fn compiling(&self) -> bool {
        self.tiles
            .as_ref()
            .is_some_and(|t| t.pipeline.asked() && t.pipeline.poll().is_none())
    }

    fn set(
        &self,
        device: &wgpu::Device,
        frame: &wgpu::Buffer,
        [depth, marks]: [&wgpu::TextureView; 2],
    ) -> Set {
        let texture = |binding, view| wgpu::BindGroupEntry {
            binding,
            resource: wgpu::BindingResource::TextureView(view),
        };
        let group = |label, layout, entries: &[wgpu::BindGroupEntry]| {
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some(label),
                layout,
                entries,
            })
        };
        let mut entries = vec![texture(2, depth), texture(3, marks)];
        let size = depth.texture().size();
        let buffers = self.tiles.as_ref().map(|_| {
            let make = |label, size, usage| {
                crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some(label),
                        size,
                        usage: wgpu::BufferUsages::STORAGE | usage,
                        mapped_at_creation: false,
                    },
                )
            };
            let count =
                u64::from(size.width.div_ceil(TILE)) * u64::from(size.height.div_ceil(TILE));
            (
                make("seam tiles", count * 4, wgpu::BufferUsages::empty()),
                make(
                    "seam tile draws",
                    16,
                    wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                ),
            )
        });
        if let Some((list, _)) = &buffers {
            entries.push(wgpu::BindGroupEntry {
                binding: 4,
                resource: list.as_entire_binding(),
            });
        }
        let draw = group("terrain seams", &self.layout, &entries);
        let picked = self.tiles.as_ref().zip(buffers).map(|(t, (list, args))| {
            let camera = group(
                "seam tiles frame",
                &t.frame,
                &[wgpu::BindGroupEntry {
                    binding: 0,
                    resource: frame.as_entire_binding(),
                }],
            );
            let write = group(
                "seam tiles",
                &t.layout,
                &[
                    texture(2, depth),
                    texture(3, marks),
                    wgpu::BindGroupEntry {
                        binding: 5,
                        resource: list.as_entire_binding(),
                    },
                    wgpu::BindGroupEntry {
                        binding: 6,
                        resource: args.as_entire_binding(),
                    },
                ],
            );
            (args, [camera, write])
        });
        Set {
            key: [depth.clone(), marks.clone()],
            draw,
            picked,
        }
    }
}

impl TerrainRenderer {
    /// Makes each drawn terrain's groups over `targets`, the prepass's view
    /// depth and outline target, where the last frame's do not hold.
    pub(crate) fn bind_seams(
        &self,
        device: &wgpu::Device,
        frame: &wgpu::Buffer,
        draws: &[TerrainDraw],
        targets: [&wgpu::TextureView; 2],
    ) {
        let mut sets = self.seam.sets.borrow_mut();
        sets.truncate(draws.len());
        for k in 0..draws.len() {
            let held = sets
                .get(k)
                .is_some_and(|s| s.key[0] == *targets[0] && s.key[1] == *targets[1]);
            if held {
                continue;
            }
            let made = self.seam.set(device, frame, targets);
            if k < sets.len() {
                sets[k] = made;
            } else {
                sets.push(made);
            }
        }
    }

    /// Lists the band's tiles of each terrain drawn, before the main pass.
    pub(crate) fn pick_seams(
        &self,
        queue: &wgpu::Queue,
        encoder: &mut crate::Encoder,
        draws: &[TerrainDraw],
    ) {
        let sets = self.seam.sets.borrow();
        let Some(pipeline) = self.seam.tiles.as_ref().map(|t| t.pipeline.wait()) else {
            return;
        };
        for (args, _) in sets.iter().filter_map(|s| s.picked.as_ref()) {
            crate::traffic::write_buffer(queue, args, 0, bytemuck::cast_slice(&[6u32, 0, 0, 0]));
        }
        let Some(size) = sets.first().map(|s| s.key[0].texture().size()) else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("seam tiles"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        for (d, s) in draws.iter().zip(sets.iter()) {
            let Some((_, [camera, write])) = &s.picked else {
                continue;
            };
            pass.set_bind_group(0, camera, &[]);
            pass.set_bind_group(1, &d.group, &[0]);
            pass.set_bind_group(2, write, &[]);
            pass.dispatch_workgroups(size.width.div_ceil(8), size.height.div_ceil(8), 1);
        }
    }

    /// Draws the bands over the lit opaque scene (groups 0 and 3: the
    /// frame's and the terrain's effects, bound by the caller). Returns the
    /// draws made.
    pub(crate) fn draw_seams(&self, pass: &mut wgpu::RenderPass, draws: &[TerrainDraw]) -> u32 {
        let sets = self.seam.sets.borrow();
        let mut calls = 0;
        for (d, s) in draws.iter().zip(sets.iter()) {
            let Some(pipeline) = self.passes.seam.get(d.features[0]) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &d.group, &[0]);
            pass.set_bind_group(2, &s.draw, &[]);
            match &s.picked {
                Some((args, _)) => pass.draw_indirect(args, 0),
                None => pass.draw(0..3, 0..1),
            }
            calls += 1;
        }
        calls
    }
}
