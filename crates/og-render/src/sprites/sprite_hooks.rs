use crate::effects::SpriteBlend;
use crate::hooks::{MAX_SHADER_PARAMS, MaterialShader};
pub use og_render_data::sprite_hooks::*;
use std::collections::HashMap;
use std::hash::{Hash, Hasher};

/// `struct SpriteMaterial` in sprite_hooks.wgsl.
#[repr(C)]
#[derive(Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
struct Uniform {
    custom: [[f32; 4]; MAX_SHADER_PARAMS],
}

/// The device's answer on a pipeline's error scope, while it has not
/// given it (the web answers on a later frame).
#[cfg(not(target_arch = "wasm32"))]
type Pending = std::pin::Pin<Box<dyn std::future::Future<Output = Option<wgpu::Error>> + Send>>;
#[cfg(target_arch = "wasm32")]
type Pending = std::pin::Pin<Box<dyn std::future::Future<Output = Option<wgpu::Error>>>>;

/// One shader's lazy pipelines: 3 shadow-filter buckets (Hard/Soft/Layered)
/// × 3 blend slots (alpha, additive, untonemapped) × 2 reactive modes (plain,
/// marked) × 2 cleanEdge specializations, or why the device refused the shader.
struct Pipelines {
    key: u64,
    sprite: Result<[[crate::deferred::Deferred<wgpu::RenderPipeline>; 12]; 3], String>,
    pending: Option<Pending>,
}

/// Polls `pending` once: `Err` when the device refused, `Ok(None)` when it
/// accepted, `Ok(Some)` while it has not answered.
fn poll(mut pending: Pending) -> Result<Option<Pending>, String> {
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    match pending.as_mut().poll(&mut cx) {
        std::task::Poll::Ready(Some(e)) => Err(e.to_string()),
        std::task::Poll::Ready(None) => Ok(None),
        std::task::Poll::Pending => Ok(Some(pending)),
    }
}

/// One material's parameters and group.
struct Group {
    params: [[f32; 4]; MAX_SHADER_PARAMS],
    buffer: wgpu::Buffer,
    group: wgpu::BindGroup,
}

/// The layouts, pipelines by shader and parameter groups by material.
pub(crate) struct SpriteHooks {
    layout: wgpu::BindGroupLayout,
    pipeline_layout: wgpu::PipelineLayout,
    samples: u32,
    /// The lit features its modules are made without (`RenderDesc::without`).
    off: crate::pipeline_features::Features,
    pipelines: HashMap<usize, Pipelines>,
    groups: HashMap<usize, Group>,
}

/// What a shader's pipelines are built from: its code, parameters and
/// mode (a reloaded shader at the same index builds again).
fn key_of(shader: &MaterialShader) -> u64 {
    let mut h = std::collections::hash_map::DefaultHasher::new();
    shader.code.hash(&mut h);
    shader.mode.hash(&mut h);
    for p in &shader.params {
        p.name.hash(&mut h);
        p.kind.hash(&mut h);
    }
    h.finish()
}

impl SpriteHooks {
    /// `layouts`: the sprite pipelines' frame, texture and light-map
    /// groups (0, 1, 2).
    pub fn new(
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        samples: u32,
        off: crate::pipeline_features::Features,
    ) -> SpriteHooks {
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("sprite material"),
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX_FRAGMENT,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let pipeline_layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("sprite (material shader)"),
            bind_group_layouts: &[
                Some(layouts[0]),
                Some(layouts[1]),
                Some(layouts[2]),
                Some(&layout),
            ],
            immediate_size: 0,
        });
        SpriteHooks {
            layout,
            pipeline_layout,
            samples,
            off,
            pipelines: HashMap::new(),
            groups: HashMap::new(),
        }
    }

    /// Builds shader `index`'s lazy per-filter pipelines unless they are current.
    pub fn prepare_shader(&mut self, device: &wgpu::Device, index: usize, shader: &MaterialShader) {
        let key = key_of(shader);
        if let Some(p) = self.pipelines.get_mut(&index)
            && p.key == key
        {
            if let Some(pending) = p.pending.take() {
                match poll(pending) {
                    Ok(pending) => p.pending = pending,
                    Err(e) => p.sprite = Err(e),
                }
            }
            return;
        }
        if let Err(e) = shader.check() {
            self.pipelines.insert(
                index,
                Pipelines {
                    key,
                    sprite: Err(e),
                    pending: None,
                },
            );
            return;
        }
        let scope = device.push_error_scope(wgpu::ErrorFilter::Validation);
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("sprite (material shader)"),
                source: wgpu::ShaderSource::Wgsl(self.off.leave_out(source(shader)).into()),
            },
        );
        let additive = wgpu::BlendState {
            color: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::SrcAlpha,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
            alpha: wgpu::BlendComponent {
                src_factor: wgpu::BlendFactor::Zero,
                dst_factor: wgpu::BlendFactor::One,
                operation: wgpu::BlendOperation::Add,
            },
        };
        let specs: [(&'static str, &'static str, wgpu::BlendState, bool); 3] = [
            (
                "sprite (material shader)",
                "fs_hooked",
                wgpu::BlendState::ALPHA_BLENDING,
                true,
            ),
            (
                "sprite additive (material shader)",
                "fs_hooked",
                additive,
                true,
            ),
            (
                "sprite untonemapped (material shader)",
                "fs_hooked_untonemapped",
                crate::UNTONEMAPPED_BLEND,
                false,
            ),
        ];
        let base_samples = self.samples;
        let sprite: [[crate::deferred::Deferred<wgpu::RenderPipeline>; 12]; 3] =
            std::array::from_fn(|filter_idx| {
                let filter = ("OG_SHADOW_FILTER", filter_idx as f64);
                std::array::from_fn(|slot| {
                    let (label, fs, blend, uses_shadow_filter) = specs[slot / 4];
                    let marked = (slot / 2) % 2 == 1;
                    let clean_edge = slot % 2 == 1;
                    let samples = if marked {
                        1 | crate::post::reactive::MARKED
                    } else {
                        base_samples
                    };
                    let (device, layout, module) =
                        (device.clone(), self.pipeline_layout.clone(), module.clone());
                    crate::deferred::Deferred::anywhere(move || {
                        let clean_edge_const =
                            ("OG_SPRITE_CLEAN_EDGE", f64::from(u8::from(clean_edge)));
                        let with_filter = [filter, clean_edge_const];
                        let without_filter = [clean_edge_const];
                        let constants: &[(&str, f64)] = if uses_shadow_filter {
                            &with_filter
                        } else {
                            &without_filter
                        };
                        crate::hdr_pipeline_with(
                            &device,
                            constants,
                            crate::HdrPipeline {
                                alpha_to_coverage: false,
                                label,
                                layout: &layout,
                                module: &module,
                                vs: "vs_hooked",
                                fs,
                                buffers: crate::SPRITE_BUFFERS,
                                cull: None,
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::GreaterEqual,
                                blend: Some(blend),
                                samples,
                            },
                        )
                    })
                })
            });
        let (sprite, pending) = match poll(Box::pin(scope.pop())) {
            Ok(pending) => (Ok(sprite), pending),
            Err(e) => (Err(e), None),
        };
        self.pipelines.insert(
            index,
            Pipelines {
                key,
                sprite,
                pending,
            },
        );
    }

    /// The shaders whose sprite pipelines the device refused, by shader
    /// index, with its message.
    pub fn errors(&self) -> Vec<(usize, String)> {
        let mut out: Vec<_> = self
            .pipelines
            .iter()
            .filter_map(|(i, p)| p.sprite.as_ref().err().map(|e| (*i, e.clone())))
            .collect();
        out.sort();
        out
    }

    /// Material `index`'s group with `params`, written when they changed.
    pub fn prepare_material(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        index: usize,
        params: [[f32; 4]; MAX_SHADER_PARAMS],
    ) {
        // Sprites write no motion vectors: no previous parameters.
        let uniform = Uniform { custom: params };
        if let Some(g) = self.groups.get_mut(&index) {
            if g.params != params {
                crate::traffic::write_buffer(queue, &g.buffer, 0, bytemuck::bytes_of(&uniform));
                g.params = params;
            }
            return;
        }
        let buffer = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("sprite material"),
                contents: bytemuck::bytes_of(&uniform),
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            },
        );
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("sprite material"),
            layout: &self.layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: buffer.as_entire_binding(),
            }],
        });
        self.groups.insert(
            index,
            Group {
                params,
                buffer,
                group,
            },
        );
    }

    /// Shader `shader`'s pipeline for `blend`, tone mapped or not, with
    /// the reactive target (`marked`, post/reactive.rs) or not, and with
    /// `clean_edge` sampling enabled or specialized out: none while the
    /// device has not accepted the shader, or when it refused it.
    pub fn pipeline(
        &self,
        shader: usize,
        blend: SpriteBlend,
        tone_mapped: bool,
        marked: bool,
        clean_edge: bool,
        filter_idx: usize,
    ) -> Option<&wgpu::RenderPipeline> {
        let p = self
            .pipelines
            .get(&shader)
            .filter(|p| p.pending.is_none())?;
        let p = p.sprite.as_ref().ok()?;
        let blend_slot = match (blend, tone_mapped) {
            (SpriteBlend::Alpha, true) => 0,
            (SpriteBlend::Additive, _) => 1,
            (SpriteBlend::Alpha, false) => 2,
        };
        let slot = blend_slot * 4 + usize::from(marked) * 2 + usize::from(clean_edge);
        p[filter_idx.min(2)][slot].get()
    }

    /// Material `index`'s parameter group.
    pub fn group(&self, material: usize) -> Option<&wgpu::BindGroup> {
        self.groups.get(&material).map(|g| &g.group)
    }
}
