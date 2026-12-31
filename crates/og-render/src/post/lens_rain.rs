//! Rain on the camera's lens ([`crate::LensRain`]): a population of drops
//! on the front glass, stepped on the GPU once a tick
//! (lens_rain_step.wgsl), and drawn over the lit image as the small lenses
//! they are (lens_rain.wgsl), after the camera's own effects and before
//! exposure and bloom, so what a drop shows of a lamp still blooms.
//!
//! The drops fall where the drawn rain strikes the glass: none under a roof
//! (the weather's shelter map), few on a lens held away from the rain's
//! slant. A fall's mist wets it too, where the wind drives it at the glass
//! (`FallsFrame::driven`) thick enough to bead ([`beads`]). A cut of the
//! camera is to another lens, which starts dry. Presentation only: nothing
//! reads them back. Glass no water has struck for [`DRIES`] costs nothing:
//! its pass is not drawn.

use super::{HDR_FORMAT, deferred_fullscreen, float_texture, fullscreen_source, layout_entry};
use crate::deferred::Deferred;
use glam::Vec3;

/// As many as a heavy rain keeps on the glass.
const DROPS: u64 = 1024;
/// The seconds after which the largest drop (lens_rain_step.wgsl `join`'s
/// 0.032) has dried to nothing (`run`: 0.00025 a second, to 0.0012).
const DRIES: f32 = 124.0;
/// The least mist worth stepping the drops for (m³ to each m² and second): on
/// a 16:9 frame a hundred beads of the least size a second (lens_rain_step.wgsl
/// `LENS_BEAD_LEAST`, `LENS_HIGH`), a quarter of the rate they grow past. Each
/// dries in under a second and is three pixels wide at 1080p, so they cover a
/// few ten thousandths of the glass: in a light breeze a fall sends some
/// fifteen a second to a camera beside it, and nobody sees one.
const BEADS: f32 = 100.0 * 0.8 * 0.0014 * 0.0014 * 0.0014 * (0.001 * 150.0) / (16.0 / 9.0);

/// Whether `mist` that strikes the glass gathers into beads that show.
pub(crate) fn beads(mist: f32) -> bool {
    mist > BEADS
}

/// `Drop` in the shaders.
const DROP_BYTES: u64 = 32;

const DROP: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: DROP_BYTES,
    step_mode: wgpu::VertexStepMode::Instance,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4],
};

/// What each of the step's entry points binds (lens_rain_step.wgsl), the
/// frame and its shelter map at their places in frame.wgsl.
fn step_layouts(device: &wgpu::Device) -> [wgpu::BindGroupLayout; 3] {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty,
        count: None,
    };
    let buffer = |binding, ty| {
        entry(
            binding,
            wgpu::BindingType::Buffer {
                ty,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
        )
    };
    let uniform = |binding| buffer(binding, wgpu::BufferBindingType::Uniform);
    let written = |binding| {
        buffer(
            binding,
            wgpu::BufferBindingType::Storage { read_only: false },
        )
    };
    let shelter = entry(
        1,
        wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
    );
    let compare = entry(
        2,
        wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
    );
    [
        vec![
            uniform(0),
            shelter,
            compare,
            written(24),
            written(25),
            uniform(27),
        ],
        vec![written(25), written(26)],
        vec![written(24), written(25), written(26)],
    ]
    .map(|entries| {
        device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lens rain step"),
            entries: &entries,
        })
    })
}

/// The step's module, for validation too.
pub(crate) fn step_source() -> String {
    let shading = crate::Shading::lit().rain();
    crate::assemble(
        &[
            crate::FRAME_WGSL,
            &shading.text(),
            wgsl!("lens_rain_step.wgsl"),
        ],
        &crate::Capability::OPAQUE_SURFACE,
    )
}

pub(crate) const DRAW_WGSL: &str = wgsl!("lens_rain.wgsl");

/// `Lens` in lens_rain_step.wgsl.
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
struct LensGpu {
    step: [f32; 4],
    /// x and y the pull along the glass, z the mist's water that strikes it.
    pull: [f32; 4],
}

pub(crate) struct LensRainPasses {
    pub layout: wgpu::BindGroupLayout,
    glass: Deferred<wgpu::RenderPipeline>,
    drop: Deferred<wgpu::RenderPipeline>,
    drops: wgpu::Buffer,
    moved: wgpu::Buffer,
    joins: wgpu::Buffer,
    lens: wgpu::Buffer,
    /// Made when a frame first asks for them.
    step: Deferred<[wgpu::ComputePipeline; 3]>,
    /// The groups of the step's three passes.
    step_layouts: [wgpu::BindGroupLayout; 3],
    /// The tick the drops stand at (`None`: a dry lens).
    tick: Option<u64>,
    /// The last tick water struck it.
    struck: Option<u64>,
    /// The step this frame takes.
    due: Option<Step>,
}

struct Step {
    /// From a dry lens.
    dry: bool,
    passes: [(wgpu::ComputePipeline, wgpu::BindGroup); 3],
}

/// What the step reads of a frame.
pub(crate) struct LensFrame<'a> {
    pub amount: f32,
    /// The water of the falls' mist that strikes the glass (m³ to each m²
    /// and second).
    pub mist: f32,
    /// Whether any water may strike the glass in this frame.
    pub struck: bool,
    /// The camera cut to this frame.
    pub cut: bool,
    pub tick: u64,
    pub tick_rate: f32,
    pub view: glam::Mat4,
    /// The frame's width in heights.
    pub aspect: f32,
    pub frame: &'a wgpu::Buffer,
    /// The weather's shelter map and its comparison sampler.
    pub shelter: (&'a wgpu::TextureView, &'a wgpu::Sampler),
}

impl LensRainPasses {
    pub fn new(device: &wgpu::Device) -> LensRainPasses {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("lens rain"),
            entries: &[
                // The vertex stage reads its size.
                wgpu::BindGroupLayoutEntry {
                    visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                    ..layout_entry(0, float_texture(true))
                },
                layout_entry(
                    1,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
            ],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("lens rain"),
            bind_group_layouts: &[Some(&layout)],
            immediate_size: 0,
        });
        let module = crate::deferred::module(device, "lens rain", fullscreen_source(DRAW_WGSL));
        let glass = deferred_fullscreen(
            device,
            "lens rain glass",
            &module,
            "fs_lens_glass",
            &pipeline_layout,
            HDR_FORMAT,
            None,
        );
        let drop = {
            let module = module.clone();
            Deferred::from_render_desc_lazy(device, move || {
                use crate::deferred::AsModule;
                let mut desc = super::fullscreen_pipeline_desc(
                    "lens rain drop",
                    module.module(),
                    "fs_lens_drop",
                    &pipeline_layout,
                    HDR_FORMAT,
                    Some(wgpu::BlendState::ALPHA_BLENDING),
                    &[],
                );
                desc.vertex_entry = "vs_lens_drop".into();
                desc.vertex_buffers = vec![Some(DROP.into())];
                desc
            })
        };
        let buffer = |label, size, usage| {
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
        let storage = wgpu::BufferUsages::STORAGE;
        let step_layouts = step_layouts(device);
        let step = {
            let (device, layouts) = (device.clone(), step_layouts.clone());
            Deferred::anywhere(move || {
                let module = crate::shader(&device, "lens rain step", step_source());
                let made = [
                    ("run", &layouts[0]),
                    ("touch", &layouts[1]),
                    ("join", &layouts[2]),
                ];
                made.map(|(entry, layout)| {
                    let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                        label: Some("lens rain step"),
                        bind_group_layouts: &[Some(layout)],
                        immediate_size: 0,
                    });
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("lens rain step"),
                            layout: Some(&layout),
                            module: &module,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                })
            })
        };
        LensRainPasses {
            layout,
            glass,
            drop,
            drops: buffer(
                "lens rain",
                DROPS * DROP_BYTES,
                storage | wgpu::BufferUsages::VERTEX,
            ),
            moved: buffer("lens rain moved", DROPS * DROP_BYTES, storage),
            joins: buffer("lens rain joins", DROPS * 4, storage),
            lens: buffer(
                "lens rain step",
                size_of::<LensGpu>() as u64,
                wgpu::BufferUsages::UNIFORM,
            ),
            step,
            step_layouts,
            tick: None,
            struck: None,
            due: None,
        }
    }

    /// Readies this frame's step: `None` dries the lens. A frame drawn at
    /// the tick already stepped moves nothing.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        rain: Option<&LensFrame>,
    ) {
        self.due = None;
        let Some(rain) = rain else {
            (self.tick, self.struck) = (None, None);
            return;
        };
        if rain.cut {
            (self.tick, self.struck) = (None, None);
        }
        if rain.struck {
            self.struck = Some(rain.tick);
        }
        // First seen, cut to, or the world went back: a dry lens.
        let last = self.tick.filter(|&last| last <= rain.tick);
        let since = last.map_or(1, |last| rain.tick - last);
        self.tick = Some(rain.tick);
        if since == 0 {
            return;
        }
        // Down, along the glass: x to the frame's right, y to its bottom.
        let down = rain.view.transform_vector3(Vec3::NEG_Y);
        let lens = LensGpu {
            step: [
                rain.amount.clamp(0.0, 4.0),
                (since as f32 / rain.tick_rate.max(1.0)).min(1.0 / 15.0),
                rain.aspect,
                (rain.tick % (1 << 20)) as f32,
            ],
            pull: [down.x, -down.y, rain.mist, 0.0],
        };
        crate::traffic::write_buffer(queue, &self.lens, 0, bytemuck::bytes_of(&lens));
        self.due = Some(Step {
            dry: last.is_none(),
            passes: self.passes(device, rain),
        });
    }

    fn passes(
        &self,
        device: &wgpu::Device,
        rain: &LensFrame,
    ) -> [(wgpu::ComputePipeline, wgpu::BindGroup); 3] {
        let frame = (0, rain.frame.as_entire_binding());
        let shelter = (1, wgpu::BindingResource::TextureView(rain.shelter.0));
        let compare = (2, wgpu::BindingResource::Sampler(rain.shelter.1));
        let drops = (24, self.drops.as_entire_binding());
        let moved = (25, self.moved.as_entire_binding());
        let joins = (26, self.joins.as_entire_binding());
        let lens = (27, self.lens.as_entire_binding());
        // What each entry point reads (its layout holds only that).
        let reads = [
            vec![frame, shelter, compare, drops.clone(), moved.clone(), lens],
            vec![moved.clone(), joins.clone()],
            vec![drops, moved, joins],
        ];
        let mut reads = reads.into_iter().zip(&self.step_layouts);
        self.step.wait().each_ref().map(|pipeline| {
            let (entries, layout) = reads.next().expect("one list an entry point");
            let entries: Vec<_> = entries
                .into_iter()
                .map(|(binding, resource)| wgpu::BindGroupEntry { binding, resource })
                .collect();
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("lens rain step"),
                layout,
                entries: &entries,
            });
            (pipeline.clone(), group)
        })
    }

    /// Steps the drops: after the frame's shelter map, which it reads.
    fn step(&self, encoder: &mut crate::Encoder) {
        let Some(step) = &self.due else {
            return;
        };
        if step.dry {
            encoder.clear_buffer(&self.drops, 0, None);
        }
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("lens rain step"),
            timestamp_writes: None,
        });
        for (pipeline, group) in &step.passes {
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, group, &[]);
            pass.dispatch_workgroups((DROPS as u32).div_ceil(32), 1, 1);
        }
    }

    /// Steps the drops, then draws the image through the wet glass into
    /// `target`.
    pub fn draw(
        &self,
        encoder: &mut crate::Encoder,
        target: &wgpu::TextureView,
        group: &wgpu::BindGroup,
    ) -> u32 {
        self.step(encoder);
        super::fullscreen_pass(
            encoder,
            "lens rain",
            target,
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            self.glass.get(),
            group,
        );
        let Some(drop) = self.drop.get() else {
            return 1;
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("lens rain drops"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(drop);
        pass.set_bind_group(0, group, &[]);
        pass.set_vertex_buffer(0, self.drops.slice(..));
        pass.draw(0..6, 0..DROPS as u32);
        2
    }

    /// Whether the glass may still hold a drop at `tick`.
    pub fn wet(&self, tick: u64, tick_rate: f32) -> bool {
        self.struck.is_some_and(|struck| {
            tick >= struck && (tick - struck) as f32 <= DRIES * tick_rate.max(1.0)
        })
    }

    /// Asks for the step's pipelines; whether they are made.
    pub fn ahead(&self) -> bool {
        self.step.ahead()
    }

    /// Whether a frame draws the wet glass: on display once all it takes is
    /// made, the glass dry until then.
    pub fn shown(&self) -> bool {
        crate::deferred::waits()
            || (self.step.ready().is_some()
                & self.glass.ready().is_some()
                & self.drop.ready().is_some())
    }

    pub fn start(&self) {
        use crate::deferred::Start;
        self.glass.start();
        self.drop.start();
    }

    pub fn warm(&self) -> [&dyn crate::deferred::Warm; 3] {
        [&self.step, &self.glass, &self.drop]
    }
}
