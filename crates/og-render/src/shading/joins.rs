//! Joints between objects: where two that join ([`crate::InstanceFx::join`])
//! run into each other, each side of the line takes some of the other's lit
//! colour (`join_draw.wgsl`), over a copy of the lit opaque scene.
//!
//! The prepass marks each such object's pixels in its outline target
//! (common.wgsl `join_bits`). A compute pass lists the 8x8 tiles near a line
//! and the main pass draws those alone; a device whose vertex stage reads no
//! storage looks at the whole screen. Main camera only, and only in a frame
//! with a prepass: the rest keeps hard edges. A frame that shows nothing
//! that joins has neither the copy nor the passes.

use crate::deferred::{Deferred, Start};
use crate::particles::blend::KEEP_ALPHA;
use std::cell::RefCell;

/// A tile's side in pixels (join_marks.wgsl `JOIN_TILE`).
const TILE: u32 = 8;

/// The other side's colour by its share.
const BLEND: wgpu::BlendState = wgpu::BlendState {
    color: wgpu::BlendState::ALPHA_BLENDING.color,
    alpha: KEEP_ALPHA,
};

pub(crate) fn draw_source(vertex_storage: bool) -> String {
    use og_gpu::shader_composer::{ShaderComposeRequest, ShaderDefines, compose};
    let source = wgsl!("join_draw.wgsl");
    let draw = compose(&ShaderComposeRequest {
        source,
        defines: ShaderDefines::NONE.with(ShaderDefines::VERTEX_STORAGE, vertex_storage),
        ..ShaderComposeRequest::new(source)
    })
    .expect("valid join_draw WGSL composition");
    format!("{}{}{draw}", crate::FRAME_WGSL, wgsl!("join_marks.wgsl"))
}

pub(crate) fn tiles_source() -> String {
    let (marks, tiles) = (wgsl!("join_marks.wgsl"), wgsl!("join_tiles.wgsl"));
    format!("{}{marks}{tiles}", crate::FRAME_WGSL)
}

/// The images a frame's joints are drawn from.
#[derive(Clone, Copy)]
pub(crate) struct Images<'a> {
    /// The prepass's view depth and its outline target.
    pub depth: &'a wgpu::TextureView,
    pub marks: &'a wgpu::TextureView,
    /// The copy of the lit opaque scene.
    pub scene: &'a wgpu::TextureView,
}

struct Tiles {
    layout: wgpu::BindGroupLayout,
    pipeline: Deferred<wgpu::ComputePipeline>,
}

/// The buffers of the tiles listed: the list, its draw's arguments and
/// whether each tile is in it.
struct Listed([wgpu::Buffer; 3]);

struct Set {
    key: [wgpu::TextureView; 3],
    draw: wgpu::BindGroup,
    listed: Option<(Listed, wgpu::BindGroup)>,
}

/// The joints' pipelines, for a scene of `samples`.
pub(crate) struct Joins {
    pub samples: u32,
    /// Whether this frame draws them.
    pub on: bool,
    layout: wgpu::BindGroupLayout,
    camera: wgpu::BindGroup,
    tiles: Option<Tiles>,
    pipeline: Deferred<wgpu::RenderPipeline>,
    set: RefCell<Option<Set>>,
}

impl Joins {
    pub(crate) fn new(
        device: &wgpu::Device,
        frame: &wgpu::Buffer,
        samples: u32,
        vertex_storage: bool,
    ) -> Self {
        let (v, f, c) = (
            wgpu::ShaderStages::VERTEX,
            wgpu::ShaderStages::FRAGMENT,
            wgpu::ShaderStages::COMPUTE,
        );
        let texture = |binding, visibility| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let storage = |binding, visibility, read_only| wgpu::BindGroupLayoutEntry {
            binding,
            visibility,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Storage { read_only },
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        };
        let group = |label, entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some(label),
                entries,
            })
        };
        let camera_layout = group("joins frame", &[crate::uniform_entry(0, f | c)]);
        // The quads' corners need the targets' size.
        let mut entries = vec![texture(0, v | f), texture(1, f), texture(2, f)];
        if vertex_storage {
            entries.push(storage(3, v, true));
        }
        let layout = group("joins", &entries);
        let pipeline_layout = |layout: &wgpu::BindGroupLayout| {
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("joins"),
                bind_group_layouts: &[Some(&camera_layout), Some(layout)],
                immediate_size: 0,
            })
        };
        let tiles = vertex_storage.then(|| {
            let layout = group(
                "join tiles",
                &[
                    texture(0, c),
                    texture(1, c),
                    storage(2, c, false),
                    storage(3, c, false),
                    storage(4, c, false),
                ],
            );
            let pl = pipeline_layout(&layout);
            let module = crate::deferred::module(device, "join tiles", tiles_source());
            let device = device.clone();
            Tiles {
                layout,
                pipeline: Deferred::anywhere(move || {
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("join tiles"),
                            layout: Some(&pl),
                            module: module.get(),
                            entry_point: Some("pick_join_tiles"),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                }),
            }
        });
        let pipeline = {
            let (device, pl) = (device.clone(), pipeline_layout(&layout));
            let module = crate::deferred::module(&device, "joins", draw_source(vertex_storage));
            Deferred::anywhere(move || {
                crate::hdr_pipeline(
                    &device,
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label: "joins",
                        layout: &pl,
                        module: module.get(),
                        vs: "vs_join",
                        fs: "fs_join",
                        buffers: &[],
                        cull: None,
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::Always,
                        blend: Some(BLEND),
                        samples,
                    },
                )
            })
        };
        pipeline.start();
        if let Some(t) = &tiles {
            t.pipeline.start();
        }
        let camera = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("joins frame"),
            layout: &camera_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: frame.as_entire_binding(),
            }],
        });
        Self {
            samples,
            on: false,
            layout,
            camera,
            tiles,
            pipeline,
            set: RefCell::default(),
        }
    }

    /// Whether every pipeline is made: a frame draws the whole of it or none.
    pub(crate) fn ready(&self) -> bool {
        let tiles = self.tiles.as_ref();
        self.pipeline.get().is_some() && tiles.is_none_or(|t| t.pipeline.get().is_some())
    }

    /// Makes the groups over `images` where the last frame's do not hold.
    pub(crate) fn bind(&self, device: &wgpu::Device, images: Images<'_>) {
        let key = [images.depth, images.marks, images.scene].map(Clone::clone);
        let mut set = self.set.borrow_mut();
        if set.as_ref().is_some_and(|s| s.key == key) {
            return;
        }
        let group = |layout, resources: &[wgpu::BindingResource<'_>]| {
            let entries: Vec<_> = (resources.iter().enumerate())
                .map(|(binding, resource)| wgpu::BindGroupEntry {
                    binding: binding as u32,
                    resource: resource.clone(),
                })
                .collect();
            device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("joins"),
                layout,
                entries: &entries,
            })
        };
        let view = wgpu::BindingResource::TextureView;
        let listed = self.tiles.as_ref().map(|t| {
            let size = images.depth.texture().size();
            let count =
                u64::from(size.width.div_ceil(TILE)) * u64::from(size.height.div_ceil(TILE));
            let make = |label, size, usage| {
                crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some(label),
                        size,
                        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST | usage,
                        mapped_at_creation: false,
                    },
                )
            };
            let none = wgpu::BufferUsages::empty();
            let buffers = [
                make("join tiles", count * 4, none),
                make("join tile draws", 16, wgpu::BufferUsages::INDIRECT),
                make("join tiles listed", count * 4, none),
            ];
            let [list, args, held] = buffers.each_ref().map(|b| b.as_entire_binding());
            let write = group(
                &t.layout,
                &[view(images.depth), view(images.marks), list, args, held],
            );
            (Listed(buffers), write)
        });
        let mut resources = vec![view(images.depth), view(images.marks), view(images.scene)];
        if let Some((Listed([list, ..]), _)) = &listed {
            resources.push(list.as_entire_binding());
        }
        let draw = group(&self.layout, &resources);
        *set = Some(Set { key, draw, listed });
    }

    /// Lists the tiles near a line, before the main pass.
    pub(crate) fn pick(&self, queue: &wgpu::Queue, encoder: &mut crate::Encoder) {
        let set = self.set.borrow();
        let Some((s, (Listed([_, args, held]), write))) =
            (set.as_ref()).and_then(|s| Some((s, s.listed.as_ref()?)))
        else {
            return;
        };
        let Some(pipeline) = self.tiles.as_ref().and_then(|t| t.pipeline.get()) else {
            return;
        };
        crate::traffic::write_buffer(queue, args, 0, bytemuck::cast_slice(&[6u32, 0, 0, 0]));
        encoder.clear_buffer(held, 0, None);
        let size = s.key[0].texture().size();
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("join tiles"),
            timestamp_writes: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.camera, &[]);
        pass.set_bind_group(1, write, &[]);
        pass.dispatch_workgroups(size.width.div_ceil(TILE), size.height.div_ceil(TILE), 1);
    }

    /// Draws the joints over the lit opaque scene, whose copy
    /// [`Images::scene`] is. Leaves its own groups 0 and 1 bound. Returns the
    /// draws made.
    pub(crate) fn draw(&self, pass: &mut wgpu::RenderPass) -> u32 {
        let set = self.set.borrow();
        let (Some(s), Some(pipeline)) = (set.as_ref(), self.pipeline.get()) else {
            return 0;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, &self.camera, &[]);
        pass.set_bind_group(1, &s.draw, &[]);
        match &s.listed {
            Some((Listed([_, args, _]), _)) => pass.draw_indirect(args, 0),
            None => pass.draw(0..3, 0..1),
        }
        1
    }
}
