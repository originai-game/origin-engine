//! Custom and built-in GPU UI materials over retained subtrees
//! (ui_material.wgsl's prelude and `LayerParams`). Targets and pipelines
//! survive unchanged frames.

use super::*;
use og_draw::paint::PaintMaterial;
use og_draw::ui::UiBuiltin;
use og_gpu::deferred::{Deferred, Priority};
use og_render_data::ui::{
    LayerParams, UiMaterialShader, ui_builtin_module_source, ui_material_module_source,
};
use std::collections::HashMap;

/// Disjoint cache key for the shared built-in material pipeline.
const BUILTIN_KEY: usize = usize::MAX;

#[derive(Default)]
pub(super) struct Materials {
    group1_layout: Option<wgpu::BindGroupLayout>,
    pipelines: HashMap<usize, (UiMaterialShader, Deferred<wgpu::RenderPipeline>)>,
    builtin_pipeline: Option<Deferred<wgpu::RenderPipeline>>,
    targets: Vec<Option<Target>>,
}

struct Target {
    size: (u32, u32),
    view: wgpu::TextureView,
    uniform: wgpu::Buffer,
    /// Cached bind group keyed by `(shader_key, source_view)` so unchanged
    /// frames do not recreate a `BindGroup` per draw.
    bind: Option<(usize, wgpu::TextureView, wgpu::BindGroup)>,
}

/// Discriminant matching `ui_builtin.wgsl`'s `switch kind`.
fn builtin_code(b: UiBuiltin) -> f32 {
    match b {
        UiBuiltin::None => 0.0,
        UiBuiltin::Dissolve => 1.0,
        UiBuiltin::Shine => 2.0,
        UiBuiltin::Hologram => 3.0,
        UiBuiltin::Glitch => 4.0,
        UiBuiltin::Ripple => 5.0,
        UiBuiltin::Pixelate => 6.0,
        UiBuiltin::ColorAdjust => 7.0,
        UiBuiltin::Outline => 8.0,
        UiBuiltin::Blur => 9.0,
        UiBuiltin::ColorMatrix => 10.0,
        UiBuiltin::DropShadow => 11.0,
    }
}

/// Whether `builtin` reads `m.time` with `params` (so its output animates each frame).
pub(super) fn is_time_animated_builtin(builtin: UiBuiltin, params: &[[f32; 4]; 4]) -> bool {
    match builtin {
        UiBuiltin::Hologram | UiBuiltin::Glitch | UiBuiltin::Ripple => true,
        UiBuiltin::Shine => params[0][0] < 0.0,
        _ => false,
    }
}

impl Materials {
    pub(super) fn prune(&mut self, len: usize) {
        self.targets.truncate(len);
    }

    pub(super) fn holds(&self, view: &wgpu::TextureView) -> bool {
        self.targets.iter().flatten().any(|t| t.view == *view)
    }

    /// Whether `binding`'s pipeline is made from `shader`: a result drawn
    /// through it is what that shader draws.
    pub(super) fn drawn_with(&self, shader: &UiMaterialShader, binding: PaintMaterial) -> bool {
        self.pipelines
            .get(&binding.shader.index())
            .is_some_and(|(made, _)| made == shader)
    }

    /// Whether the shared built-in material pipeline has finished compiling.
    pub(super) fn builtin_ready(&self) -> bool {
        self.builtin_pipeline
            .as_ref()
            .is_some_and(|p| p.ready().is_some())
    }

    fn group1_layout(&mut self, device: &wgpu::Device) -> wgpu::BindGroupLayout {
        self.group1_layout
            .get_or_insert_with(|| create_group1_layout(device))
            .clone()
    }

    /// Starts compiling the built-in material pipeline in the background once.
    pub(super) fn warm_builtin(&mut self, device: &wgpu::Device) {
        if self.builtin_pipeline.is_none() {
            let group1 = self.group1_layout(device);
            let pipeline = make_pipeline(
                device,
                group1,
                "retained UI builtin material",
                ui_builtin_module_source(),
            );
            pipeline.start_at(Priority::Background);
            self.builtin_pipeline = Some(pipeline);
        }
    }

    /// Asks for the pipeline of each of the scene's materials that has
    /// none yet (or whose source changed), in the background: the pack
    /// loads its materials (og-runtime's `pack_images`), and the first
    /// group drawn through one finds it made.
    pub(super) fn warm(&mut self, device: &wgpu::Device, materials: &[UiMaterialShader]) {
        for (key, shader) in materials.iter().enumerate() {
            if self
                .pipelines
                .get(&key)
                .is_some_and(|(made, _)| made == shader)
            {
                continue;
            }
            let group1 = self.group1_layout(device);
            let pipeline = make_pipeline(
                device,
                group1,
                "retained UI material",
                ui_material_module_source(shader),
            );
            pipeline.start_at(Priority::Background);
            self.pipelines.insert(key, (shader.clone(), pipeline));
            for t in self.targets.iter_mut().flatten() {
                if t.bind.as_ref().is_some_and(|(k, _, _)| *k == key) {
                    t.bind = None;
                }
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub(super) fn record(
        &mut self,
        encoder: &mut dyn crate::Passes,
        cx: &GroupCx<'_>,
        index: usize,
        binding: PaintMaterial,
        source: &wgpu::TextureView,
        size: (u32, u32),
        css_size: [f32; 2],
    ) -> Option<wgpu::TextureView> {
        let (key, pipeline, info_x) = if binding.builtin != UiBuiltin::None {
            self.warm_builtin(cx.device);
            let pipeline = self.builtin_pipeline.as_ref()?.ready()?.clone();
            (BUILTIN_KEY, pipeline, builtin_code(binding.builtin))
        } else {
            let shader = cx.materials.get(binding.shader.index())?;
            let key = binding.shader.index();
            let (made, pipeline) = self.pipelines.get(&key)?;
            if made != shader {
                return None;
            }
            (key, pipeline.ready()?.clone(), 0.0)
        };
        if self.targets.len() <= index {
            self.targets.resize_with(index + 1, || None);
        }
        if self.targets[index].as_ref().is_none_or(|t| t.size != size) {
            let texture = cx.device.create_texture(&wgpu::TextureDescriptor {
                label: Some("retained UI material"),
                size: wgpu::Extent3d {
                    width: size.0,
                    height: size.1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: LAYER_FORMAT,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            });
            self.targets[index] = Some(Target {
                size,
                view: texture.create_view(&Default::default()),
                uniform: og_gpu::traffic::create_buffer(
                    cx.device,
                    &wgpu::BufferDescriptor {
                        label: Some("retained UI material parameters"),
                        size: std::mem::size_of::<LayerParams>() as u64,
                        usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                        mapped_at_creation: false,
                    },
                ),
                bind: None,
            });
        }
        let group1_layout = self.group1_layout(cx.device);
        let target = self.targets[index].as_mut()?;
        let params = LayerParams {
            rect: [0.0, 0.0, css_size[0], css_size[1]],
            params: binding.params,
            info: [info_x, 0.0, cx.time, 0.0],
            sample_uv: [1.0, 1.0, 0.5 / size.0 as f32, 0.5 / size.1 as f32],
        };
        og_gpu::traffic::write_buffer(cx.queue, &target.uniform, 0, bytemuck::bytes_of(&params));
        if target
            .bind
            .as_ref()
            .is_none_or(|(k, v, _)| *k != key || *v != *source)
        {
            let group = cx.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("retained UI material"),
                layout: &group1_layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(cx.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: target.uniform.as_entire_binding(),
                    },
                ],
            });
            target.bind = Some((key, source.clone(), group));
        }
        let group = &target.bind.as_ref()?.2;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("retained UI material"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &target.view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(1, group, &[]);
        pass.draw(0..3, 0..1);
        Some(target.view.clone())
    }
}

fn create_group1_layout(device: &wgpu::Device) -> wgpu::BindGroupLayout {
    let entry = |binding, ty| wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::FRAGMENT,
        ty,
        count: None,
    };
    device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
        label: Some("retained UI material"),
        entries: &[
            entry(
                0,
                wgpu::BindingType::Texture {
                    sample_type: wgpu::TextureSampleType::Float { filterable: true },
                    view_dimension: wgpu::TextureViewDimension::D2,
                    multisampled: false,
                },
            ),
            entry(
                1,
                wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
            ),
            entry(
                2,
                wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
            ),
        ],
    })
}

/// Compiles `source` into a retained material render pipeline on a background
/// worker, sharing the host's pipeline cache.
fn make_pipeline(
    device: &wgpu::Device,
    group1: wgpu::BindGroupLayout,
    label: &'static str,
    source: String,
) -> Deferred<wgpu::RenderPipeline> {
    let device = device.clone();
    Deferred::anywhere(move || {
        let module = og_gpu::shader_module(
            &device,
            wgpu::ShaderModuleDescriptor {
                label: Some(label),
                source: wgpu::ShaderSource::Wgsl(source.as_str().into()),
            },
        );
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some(label),
            bind_group_layouts: &[None, Some(&group1)],
            immediate_size: 0,
        });
        og_gpu::traffic::create_render_pipeline(
            &device,
            &wgpu::RenderPipelineDescriptor {
                label: Some(label),
                layout: Some(&layout),
                vertex: wgpu::VertexState {
                    module: &module,
                    entry_point: Some("vs_paint_material"),
                    compilation_options: Default::default(),
                    buffers: &[],
                },
                primitive: Default::default(),
                depth_stencil: None,
                multisample: Default::default(),
                fragment: Some(wgpu::FragmentState {
                    module: &module,
                    entry_point: Some("fs_paint_material"),
                    compilation_options: Default::default(),
                    targets: &[Some(wgpu::ColorTargetState {
                        format: LAYER_FORMAT,
                        blend: None,
                        write_mask: wgpu::ColorWrites::ALL,
                    })],
                }),
                multiview_mask: None,
                cache: og_gpu::pipeline_cache::of(&device).as_ref(),
            },
        )
    })
}
