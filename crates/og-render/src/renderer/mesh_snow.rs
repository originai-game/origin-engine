//! Near-field snow on ordinary opaque meshes. The shelter pass computes
//! the cover once, before any light; no caster samples its own attachment.

use super::*;
use crate::gpu::bundle::Encode;
mod bed;
mod geometry;
mod laid;
mod settle;
mod top;

pub(super) fn source() -> String {
    let shading = crate::Shading::lit().rain().effects(2).decals();
    crate::assemble(
        &[
            crate::FRAME_WGSL,
            &shading.text(),
            wgsl!("weather_layers.wgsl"),
            wgsl!("mesh_snow.wgsl"),
        ],
        &crate::Capability::OPAQUE_SURFACE,
    )
}

pub(super) fn shadow_source() -> String {
    [
        crate::LIBRARY_WGSL,
        crate::SHADOW_PASS_WGSL,
        wgsl!("mesh_snow_shadow.wgsl"),
    ]
    .concat()
}

#[derive(Default)]
pub(crate) struct MeshSnow {
    shell: geometry::Shell,
    gpu: Option<Gpu>,
    /// Whether this frame draws it, and the box of what of it casts a shadow.
    shown: bool,
    caster_bounds: Option<(Vec3, Vec3)>,
}

struct Gpu {
    samples: u32,
    made: crate::deferred::Deferred<Pipelines>,
    fill_layout: wgpu::BindGroupLayout,
    /// The snow's points before any has fallen, its faces and how much of it
    /// lies (laid.rs); and its points where it stands, the shader's to write.
    laid: wgpu::Buffer,
    indices: wgpu::Buffer,
    shares: wgpu::Buffer,
    vertices: wgpu::Buffer,
    /// Nothing is written to them yet.
    blank: bool,
}

struct Pipelines {
    fill: wgpu::ComputePipeline,
    lit: wgpu::RenderPipeline,
    depth: wgpu::RenderPipeline,
    shadow: wgpu::RenderPipeline,
}

const VERTICES: wgpu::VertexBufferLayout<'static> = wgpu::VertexBufferLayout {
    array_stride: size_of::<geometry::Point>() as u64,
    step_mode: wgpu::VertexStepMode::Vertex,
    attributes: &wgpu::vertex_attr_array![0 => Float32x4, 1 => Float32x4, 2 => Float32x4],
};

impl Pipelines {
    fn new(
        device: &wgpu::Device,
        [frame, fx, fill]: &[wgpu::BindGroupLayout; 3],
        shadow_layout: &wgpu::PipelineLayout,
        source: String,
        filter: (&'static str, f64),
        samples: u32,
    ) -> Self {
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh snow"),
            bind_group_layouts: &[Some(frame), None, Some(fx)],
            immediate_size: 0,
        });
        let module = crate::shader(device, "mesh snow", source);
        let fill_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("mesh snow fill"),
            bind_group_layouts: &[Some(fill)],
            immediate_size: 0,
        });
        let fill = crate::traffic::create_compute_pipeline(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("mesh snow"),
                // (A browser compiles one without a layout at once, on the
                // task that shows every window's frames.)
                layout: Some(&fill_layout),
                module: &module,
                entry_point: Some("accumulate"),
                compilation_options: Default::default(),
                cache: crate::pipeline_cache::of(device).as_ref(),
            },
        );
        let lit = crate::hdr_pipeline_with(
            device,
            &[filter],
            crate::HdrPipeline {
                label: "mesh snow",
                layout: &layout,
                module: &module,
                vs: "vs_snow",
                fs: "lit_snow",
                buffers: &[Some(VERTICES)],
                cull: None,
                depth_write: true,
                depth_compare: crate::LIT_DEPTH_COMPARE,
                blend: None,
                samples,
                alpha_to_coverage: false,
            },
        );
        let raster = |label,
                      layout: &wgpu::PipelineLayout,
                      module: &wgpu::ShaderModule,
                      vs,
                      fs,
                      depth,
                      targets: &[Option<wgpu::ColorTargetState>]| {
            crate::traffic::create_render_pipeline(
                device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some(label),
                    layout: Some(layout),
                    vertex: wgpu::VertexState {
                        module,
                        entry_point: Some(vs),
                        compilation_options: Default::default(),
                        buffers: &[Some(VERTICES)],
                    },
                    primitive: Default::default(),
                    depth_stencil: Some(depth),
                    multisample: Default::default(),
                    fragment: Some(wgpu::FragmentState {
                        module,
                        entry_point: Some(fs),
                        compilation_options: Default::default(),
                        targets,
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(device).as_ref(),
                },
            )
        };
        let depth = raster(
            "mesh snow depth",
            &layout,
            &module,
            "vs_snow",
            "depth_snow",
            wgpu::DepthStencilState {
                format: crate::DEPTH_FORMAT,
                depth_write_enabled: Some(true),
                depth_compare: Some(wgpu::CompareFunction::Greater),
                stencil: Default::default(),
                bias: Default::default(),
            },
            &[
                crate::post::GBUFFER_FORMAT,
                crate::post::LINDEPTH_FORMAT,
                crate::post::OUTLINE_FORMAT,
                crate::post::MOTION_DEPTH_FORMAT,
            ]
            .map(|format| {
                Some(wgpu::ColorTargetState {
                    format,
                    blend: None,
                    write_mask: wgpu::ColorWrites::ALL,
                })
            }),
        );
        let shadow = raster(
            "mesh snow shadow",
            shadow_layout,
            &crate::shader(device, "mesh snow shadow", shadow_source()),
            "vs_shadow",
            "fs_shadow",
            crate::caster_depth(),
            &[],
        );
        Self {
            fill,
            lit,
            depth,
            shadow,
        }
    }
}

/// What the shader that stands the snow binds (mesh_snow.wgsl `accumulate`),
/// the frame and its shelter map at their places in frame.wgsl.
fn fill_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    use crate::shadow_atlas::{atlas_layout_entry, compare_layout_entry};
    let compute = wgpu::ShaderStages::COMPUTE;
    let storage = |binding, read_only| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: compute,
        ty: wgpu::BindingType::Buffer {
            ty: wgpu::BufferBindingType::Storage { read_only },
            has_dynamic_offset: false,
            min_binding_size: None,
        },
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("mesh snow fill"),
        entries: &[
            crate::uniform_entry(0, compute),
            atlas_layout_entry(1, compute),
            compare_layout_entry(2, compute),
            storage(24, false),
            storage(25, true),
            storage(26, true),
        ],
    })
}

impl Gpu {
    fn new(r: &Renderer) -> Self {
        let device = &r.device;
        let buffer = |size, usage| {
            crate::traffic::create_buffer(
                device,
                &wgpu::BufferDescriptor {
                    label: Some("mesh snow"),
                    size,
                    usage: usage | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        };
        let points = geometry::MAX_POINTS as u64 * VERTICES.array_stride;
        let storage = wgpu::BufferUsages::STORAGE;
        let laid = buffer(points, storage);
        let vertices = buffer(points, wgpu::BufferUsages::VERTEX | storage);
        let indices = buffer(
            (laid::MAX_INDICES * size_of::<u32>()) as u64,
            wgpu::BufferUsages::INDEX,
        );
        let shares = buffer((laid::PAGES * size_of::<f32>()) as u64, storage);
        let fill_layout = fill_layout(device);
        let layouts = [
            r.shared.frame_layout.clone(),
            r.shared.fx_layout.clone(),
            fill_layout.clone(),
        ];
        let shadow_layout = r.shadows.shadow_layouts[0].clone();
        let (features, full) = (r.info.without.features(), r.info.tier == Tier::Full);
        let (filter, samples) = (r.frame_features.filter_constant(), r.samples);
        let device = device.clone();
        Self {
            samples,
            made: crate::deferred::Deferred::anywhere(move || {
                let source = features.compose_lit(source(), full);
                Pipelines::new(&device, &layouts, &shadow_layout, source, filter, samples)
            }),
            fill_layout,
            laid,
            indices,
            shares,
            vertices,
            blank: true,
        }
    }
}

impl Renderer {
    fn snows_on_meshes(&self) -> bool {
        self.info.tier == Tier::Full
            && self.info.caps.contains(Caps::COMPUTE | Caps::MRT)
            && !self.info.without.contains(LitFeatures::SURFACE_WEATHER)
    }

    fn mesh_snow_gpu(&mut self) -> &mut Gpu {
        let made = self.world.mesh_snow.gpu.take();
        let gpu = made.filter(|g| g.samples == self.samples);
        let gpu = gpu.unwrap_or_else(|| Gpu::new(self));
        self.world.mesh_snow.gpu.insert(gpu)
    }

    /// Asks for what the snow is drawn with where the weather may bring some
    /// ([`crate::WeatherAhead`]): behind the frames, until some lies.
    pub(super) fn ask_mesh_snow(&mut self, scene: &RenderScene) {
        use crate::deferred::Priority;
        let ahead = scene.atmosphere.weather_ahead.filter(|w| w.lies);
        if let Some(w) = ahead.filter(|_| self.snows_on_meshes()) {
            let made = &self.mesh_snow_gpu().made;
            made.start_at(Priority::Background);
            if w.due {
                made.start_at(Priority::Frame);
            }
        }
    }

    pub(super) fn prepare_mesh_snow(&mut self, scene: &RenderScene, eye: Vec3) {
        let draws = self.snows_on_meshes();
        let snow = &mut self.world.mesh_snow;
        snow.caster_bounds = None;
        snow.shown = false;
        if !draws
            || !scene
                .atmosphere
                .surface_weather
                .is_some_and(|w| w.snow > 0.0 && w.snow_depth > 0.0)
        {
            snow.shell.laid.place(Vec::new());
            snow.shell.beds.waiting = false;
            return;
        }
        snow.shell.build(scene, eye, &self.rw.cache.meshes);
        if snow.shell.laid.is_empty() {
            return;
        }
        let new = std::mem::take(&mut self.mesh_snow_gpu().blank);
        let snow = &mut self.world.mesh_snow;
        let gpu = snow.gpu.as_ref().expect("snow prepared");
        let buffers = [&gpu.laid, &gpu.indices, &gpu.shares];
        snow.shell.laid.upload(&self.queue, buffers, new);
        // A display frame shows it once its pipelines are made. Until then
        // what it lies on is as white, and flat.
        snow.shown = gpu.made.ready().is_some();
        if snow.shown {
            let casters = snow.shell.laid.casters();
            snow.caster_bounds = casters.map(|(lo, hi)| (lo, hi + Vec3::Y * 0.1));
        }
    }

    pub(super) fn fill_mesh_snow(&self, encoder: &mut crate::Encoder) {
        let snow = &self.world.mesh_snow;
        if !snow.active() {
            return;
        }
        let gpu = snow.gpu.as_ref().expect("snow prepared");
        let made = gpu.made.poll().expect("snow prepared");
        let n = snow.shell.laid.points();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh snow"),
            layout: &gpu.fill_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: self.lights.frame_buffer.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::TextureView(&self.shadows.atlas.array_view),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::Sampler(&self.shadows.compare),
                },
                wgpu::BindGroupEntry {
                    binding: 24,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &gpu.vertices,
                        offset: 0,
                        size: wgpu::BufferSize::new(n as u64 * VERTICES.array_stride),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 25,
                    resource: gpu.laid.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 26,
                    resource: gpu.shares.as_entire_binding(),
                },
            ],
        });
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("mesh snow"),
            timestamp_writes: None,
        });
        pass.set_pipeline(&made.fill);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups((n as u32).div_ceil(64), 1, 1);
    }
}

pub(super) enum Draw {
    Lit,
    Depth,
    Shadow,
}

impl MeshSnow {
    /// Whether an object near the eye has yet to carry all the snow it will
    /// ([`crate::FrameStats::snow_pending`]).
    pub(super) fn pending(&self) -> bool {
        self.shell.beds.waiting
    }
    pub(super) fn active(&self) -> bool {
        self.shown
    }
    pub(super) fn casts(&self, f: &Frustum) -> bool {
        self.caster_bounds
            .is_some_and(|(lo, hi)| f.intersects_box(lo, hi))
    }
    pub(super) fn draw(&self, pass: &mut impl Encode, draw: Draw) {
        let gpu = self.gpu.as_ref().expect("snow prepared");
        let made = gpu.made.poll().expect("snow prepared");
        let [casting, still] = self.shell.laid.draws();
        let (pipeline, still) = match draw {
            Draw::Lit => (&made.lit, still),
            Draw::Depth => (&made.depth, still),
            Draw::Shadow => (&made.shadow, 0..0),
        };
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        pass.set_index_buffer(gpu.indices.slice(..), wgpu::IndexFormat::Uint32);
        for range in [casting, still].into_iter().filter(|r| !r.is_empty()) {
            pass.draw_indexed(range, 0, 0..1);
        }
    }
}
