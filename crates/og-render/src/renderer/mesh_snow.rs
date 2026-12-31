//! Near-field snow on ordinary opaque meshes. The shelter pass computes
//! the cover once, before any light; no caster samples its own attachment.

use super::*;
use crate::gpu::bundle::Encode;
mod bed;
mod geometry;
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
    caster_bounds: Option<(Vec3, Vec3)>,
}

struct Gpu {
    samples: u32,
    made: crate::deferred::Deferred<Pipelines>,
    vertices: wgpu::Buffer,
    indices: wgpu::Buffer,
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
        [frame, fx]: &[wgpu::BindGroupLayout; 2],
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
        let fill = crate::traffic::create_compute_pipeline(
            device,
            &wgpu::ComputePipelineDescriptor {
                label: Some("mesh snow"),
                layout: None,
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
        let vertices = buffer(
            geometry::MAX_POINTS as u64 * VERTICES.array_stride,
            wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::STORAGE,
        );
        // A surface has about two triangles a point, its skirts included.
        let indices = buffer(
            (geometry::MAX_POINTS * 6 * size_of::<u32>()) as u64,
            wgpu::BufferUsages::INDEX,
        );
        let layouts = [r.shared.frame_layout.clone(), r.shared.fx_layout.clone()];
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
            vertices,
            indices,
        }
    }
}

impl Renderer {
    pub(super) fn prepare_mesh_snow(&mut self, scene: &RenderScene, eye: Vec3) {
        let snow = &mut self.world.mesh_snow;
        snow.caster_bounds = None;
        if self.info.tier != Tier::Full
            || !self.info.caps.contains(Caps::COMPUTE | Caps::MRT)
            || self.info.without.contains(LitFeatures::SURFACE_WEATHER)
            || !scene
                .atmosphere
                .surface_weather
                .is_some_and(|w| w.snow > 0.0 && w.snow_depth > 0.0)
        {
            snow.shell.indices.clear();
            snow.shell.beds.waiting = false;
            snow.shell.casting = 0;
            return;
        }
        snow.shell.build(scene, eye, &self.rw.cache.meshes);
        if !snow.active() {
            return;
        }
        if snow.shell.casting > 0 {
            let mut lo = Vec3::splat(f32::INFINITY);
            let mut hi = Vec3::splat(f32::NEG_INFINITY);
            for v in &snow.shell.points {
                let p = Vec3::from_slice(&v[0]);
                lo = lo.min(p);
                hi = hi.max(p);
            }
            snow.caster_bounds = Some((lo, hi + Vec3::Y * 0.1));
        }
        if snow
            .gpu
            .as_ref()
            .is_none_or(|gpu| gpu.samples != self.samples)
        {
            self.world.mesh_snow.gpu = Some(Gpu::new(self));
        }
        // A display frame shows it once its pipelines are made. Until then
        // what it lies on is as white, and flat.
        let snow = &mut self.world.mesh_snow;
        if (snow.gpu.as_ref()).is_some_and(|gpu| gpu.made.ready().is_none()) {
            snow.shell.indices.clear();
            snow.shell.casting = 0;
            snow.caster_bounds = None;
            return;
        }
        let snow = &self.world.mesh_snow;
        let gpu = snow.gpu.as_ref().expect("snow prepared");
        crate::traffic::write_buffer(
            &self.queue,
            &gpu.vertices,
            0,
            bytemuck::cast_slice(&snow.shell.points),
        );
        crate::traffic::write_buffer(
            &self.queue,
            &gpu.indices,
            0,
            bytemuck::cast_slice(&snow.shell.indices),
        );
    }

    pub(super) fn fill_mesh_snow(&self, encoder: &mut crate::Encoder) {
        let snow = &self.world.mesh_snow;
        if !snow.active() {
            return;
        }
        let gpu = snow.gpu.as_ref().expect("snow prepared");
        let made = gpu.made.poll().expect("snow prepared");
        let n = snow.shell.points.len();
        let group = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("mesh snow"),
            layout: &made.fill.get_bind_group_layout(0),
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
        !self.shell.indices.is_empty()
    }
    pub(super) fn casts(&self, f: &Frustum) -> bool {
        self.caster_bounds
            .is_some_and(|(lo, hi)| f.intersects_box(lo, hi))
    }
    pub(super) fn draw(&self, pass: &mut impl Encode, draw: Draw) {
        let gpu = self.gpu.as_ref().expect("snow prepared");
        let made = gpu.made.poll().expect("snow prepared");
        let count = self.shell.indices.len() as u32;
        let (pipeline, count) = match draw {
            Draw::Lit => (&made.lit, count),
            Draw::Depth => (&made.depth, count),
            Draw::Shadow => (&made.shadow, self.shell.casting),
        };
        pass.set_pipeline(pipeline);
        pass.set_vertex_buffer(0, gpu.vertices.slice(..));
        pass.set_index_buffer(gpu.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..count, 0, 0..1);
    }
}
