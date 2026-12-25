//! Dedicated instanced [`crate::EffectMesh`] renderer: batches effect meshes
//! sharing `(mesh, material, blend, double_sided, hook, layers)` into single
//! instanced `draw_indexed` calls with full OIT support and zero per-mesh
//! particle uniform overhead; each instance carries its look
//! (`FxLook::gpu`).

use crate::RenderError;
use crate::deferred::Deferred;
use crate::particles::blend::{FX_LIGHT_WGSL, FX_LOOK_WGSL, blend_state};
use crate::particles::hash_seed;
use crate::particles_gpu::{MESH_LAYOUT, ParticlePart};
use crate::scene::RenderScene;
use glam::Vec3;
use og_render_data::{FxBlend, FxLook};
use std::collections::HashMap;

const EFFECT_MESH_WGSL: &str = wgsl!("effect_mesh.wgsl");
const COMMON_WGSL: &str = wgsl!("particle_common.wgsl");

/// Per-instance vertex data for [`EffectMeshRenderer`] (`EffectMeshInst` in
/// `effect_mesh.wgsl`).
#[repr(C)]
#[derive(Clone, Copy, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct EffectMeshInstance {
    pub col0: [f32; 4],
    pub col1: [f32; 4],
    pub col2: [f32; 4],
    pub col3: [f32; 4],
    pub color: [f32; 4],
    /// x: life (0..1), y: hue (rad), z: its look's kind, w: instance clock seconds (<0 uses frame time).
    pub life_hue: [f32; 4],
    /// x: hashed seed, y: flags (bit 0: billboard, bit 1: soft enabled), z/w: its look's
    /// parameters (f32 bits).
    pub seed_flags: [u32; 4],
}

const INSTANCE_STRIDE: u64 = std::mem::size_of::<EffectMeshInstance>() as u64;

pub(crate) const EFFECT_MESH_INSTANCE_LAYOUT: wgpu::VertexBufferLayout<'static> =
    wgpu::VertexBufferLayout {
        array_stride: INSTANCE_STRIDE,
        step_mode: wgpu::VertexStepMode::Instance,
        attributes: &[
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 0,
                shader_location: 0,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 16,
                shader_location: 1,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 32,
                shader_location: 2,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 48,
                shader_location: 3,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 64,
                shader_location: 4,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Float32x4,
                offset: 80,
                shader_location: 9,
            },
            wgpu::VertexAttribute {
                format: wgpu::VertexFormat::Uint32x4,
                offset: 96,
                shader_location: 10,
            },
        ],
    };

pub(crate) const EFFECT_MESH_BUFFERS: &[Option<wgpu::VertexBufferLayout<'static>>] =
    &[Some(EFFECT_MESH_INSTANCE_LAYOUT), Some(MESH_LAYOUT)];

/// One instanced draw batch of effect meshes sharing state.
#[derive(Clone, Copy, Debug)]
pub(crate) struct EffectMeshBatch {
    pub mesh: crate::MeshHandle,
    pub material: crate::EffectMaterialHandle,
    pub blend: FxBlend,
    pub double_sided: bool,
    pub hook: Option<usize>,
    pub layers: u32,
    /// A layered effect mesh's sprite layer ([`crate::EffectMesh::layer`]):
    /// a batch of its own, drawn among the sprites (`RunSource::EffectMesh`)
    /// rather than with the particles.
    pub layer: Option<i32>,
    pub depth: f32,
    pub first: u32,
    pub count: u32,
}

impl EffectMeshBatch {
    /// Drawn by the OIT pass under OIT (an ordered look, not layered).
    pub(crate) fn in_oit(&self) -> bool {
        self.blend == FxBlend::Ordered && self.layer.is_none()
    }

    pub(crate) fn oit_source(&self) -> crate::oit::Source {
        crate::oit::Source::EffectMesh(self.double_sided, self.hook)
    }
}

/// The instanced effect meshes prepared for this frame.
#[derive(Default)]
pub(crate) struct EffectMeshFrame {
    pub batches: Vec<EffectMeshBatch>,
}

/// WGSL source for the standalone instanced effect mesh module, after the
/// lit prelude (a medium mesh is lit).
pub(crate) fn source(hook: Option<&crate::MaterialShader>) -> String {
    crate::assemble(
        &[
            &crate::fluid_shared_source(),
            crate::oit::OIT_WGSL,
            crate::oit::ARENA_WGSL,
            COMMON_WGSL,
            crate::effect::EFFECT_WGSL,
            &crate::effect::hooks_source(hook),
            FX_LOOK_WGSL,
            FX_LIGHT_WGSL,
            EFFECT_MESH_WGSL,
        ],
        &[crate::Capability::ScreenAo],
    )
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
struct BatchKey {
    layers: u32,
    blend: u8,
    double_sided: bool,
    hook: Option<usize>,
    material: usize,
    mesh: usize,
}

pub(crate) struct EffectMeshRenderer {
    pub(crate) module: crate::deferred::Module,
    hook_modules: HashMap<usize, wgpu::ShaderModule>,
    pipelines: HashMap<(FxBlend, u32, bool, Option<usize>), Deferred<wgpu::RenderPipeline>>,
    filter: crate::pipeline_features::Features,
    /// Their marks in the reactive target (post/reactive.rs), by sides and
    /// hook (the blend is each instance's).
    reactive: crate::post::reactive::Pipelines<(bool, Option<usize>)>,
    reachable: Vec<(FxBlend, bool)>,
    instances: wgpu::Buffer,
    scratch: Vec<EffectMeshInstance>,
}

fn instance_buffer(device: &wgpu::Device, size: u64) -> wgpu::Buffer {
    crate::traffic::create_buffer(
        device,
        &wgpu::BufferDescriptor {
            label: Some("effect mesh instances"),
            size: size.max(INSTANCE_STRIDE * 16),
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        },
    )
}

impl EffectMeshRenderer {
    pub(crate) fn clear_hooked(&mut self) {
        self.hook_modules.clear();
        self.pipelines.retain(|k, _| k.3.is_none());
        self.reactive.retain(|k| k.1.is_none());
    }

    pub(crate) fn reset_scene(&mut self) {
        self.clear_hooked();
        self.reachable.clear();
    }

    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let module = crate::deferred::module(device, "effect meshes", source(None));
        EffectMeshRenderer {
            module,
            hook_modules: HashMap::new(),
            pipelines: HashMap::new(),
            filter: Default::default(),
            reactive: Default::default(),
            reachable: Vec::new(),
            instances: instance_buffer(device, INSTANCE_STRIDE * 64),
            scratch: Vec::new(),
        }
    }

    /// Returns the shader module for `hook` (creating and caching hooked
    /// modules on first use), shared with OIT pipeline creation.
    pub(crate) fn shader_module(
        &mut self,
        device: &wgpu::Device,
        hook: Option<usize>,
        shaders: &[crate::MaterialShader],
    ) -> wgpu::ShaderModule {
        match hook {
            None => self.module.get().clone(),
            Some(h) => self
                .hook_modules
                .entry(h)
                .or_insert_with(|| {
                    crate::gpu::shader_module(
                        device,
                        wgpu::ShaderModuleDescriptor {
                            label: Some("effect meshes (hook)"),
                            source: wgpu::ShaderSource::Wgsl(source(shaders.get(h)).into()),
                        },
                    )
                })
                .clone(),
        }
    }

    /// Prepares instanced batches from `scene.effects.effect_meshes` and
    /// uploads all instance records in one write.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        oit_order_free: bool,
        eye: Vec3,
        forward: Vec3,
        meshes_out: &mut Vec<usize>,
        needs_depth: &mut bool,
        soft_out: &mut bool,
        // Whether the frame's budget draws distortions, and set when one does.
        (bends, distortion_out): (bool, &mut bool),
    ) -> Result<EffectMeshFrame, RenderError> {
        self.scratch.clear();
        let src = &scene.effects.effect_meshes;
        if src.is_empty() {
            return Ok(EffectMeshFrame::default());
        }
        let diagnostic = scene.frame.debug != crate::DebugView::None;
        let soft_quality = scene.frame.quality.soft_particles;
        let mut items: Vec<(BatchKey, bool, f32, EffectMeshInstance)> =
            Vec::with_capacity(src.len());
        // The layered ones, in submission order (the sprite order keeps it).
        let mut layered: Vec<(BatchKey, i32, f32, EffectMeshInstance)> = Vec::new();

        for (i, m) in src.iter().enumerate() {
            let material = scene.effect_material(m.material).ok_or_else(|| {
                RenderError::InvalidHandle(format!(
                    "effect mesh {i}: effect material {}",
                    m.material.index()
                ))
            })?;
            if scene.mesh(m.mesh).is_none() {
                return Err(RenderError::InvalidHandle(format!(
                    "effect mesh {i}: mesh {}",
                    m.mesh.index()
                )));
            }
            meshes_out.push(m.mesh.index());
            let soft = soft_quality
                && material
                    .soft_depth
                    .map_or(m.billboard && m.layer.is_none(), |d| d > 0.0);
            *needs_depth |= soft || crate::effect::reads_gap(scene, material);
            *soft_out |= soft;
            let fx = if diagnostic {
                FxLook::Emissive {
                    opacity: 1.0,
                    exposure_weight: 1.0,
                }
            } else {
                material.look.unwrap_or(m.look)
            };
            if fx.blend() == FxBlend::Distort {
                // The sprite order has no copy of the scene to bend.
                if !bends || m.layer.is_some() {
                    continue;
                }
                *distortion_out = true;
                *needs_depth = true;
            }
            let look = fx.gpu();
            let cols = m.transform.to_cols_array_2d();
            let depth = (m.transform.w_axis.truncate() - eye).dot(forward);
            let order_sensitive = fx.blend() == FxBlend::Ordered && !oit_order_free;
            let key = BatchKey {
                layers: m.layers,
                blend: blend_order(fx.blend()),
                double_sided: material.double_sided,
                hook: material.shader.map(|h| h.index()),
                material: m.material.index(),
                mesh: m.mesh.index(),
            };
            let inst = EffectMeshInstance {
                col0: cols[0],
                col1: cols[1],
                col2: cols[2],
                col3: cols[3],
                color: m.color,
                life_hue: [
                    m.life.clamp(0.0, 1.0),
                    m.hue,
                    look[0],
                    m.time.unwrap_or(-1.0),
                ],
                seed_flags: [
                    hash_seed(m.seed),
                    u32::from(m.billboard) | (u32::from(soft) << 1),
                    look[1].to_bits(),
                    look[2].to_bits(),
                ],
            };
            match m.layer {
                Some(layer) => layered.push((key, layer, depth, inst)),
                None => items.push((key, order_sensitive, depth, inst)),
            }
        }

        // Order-independent batches (multiply, subtract, and the ordered
        // looks under OIT) group by state key so identical meshes collapse
        // into one draw; ordered looks without OIT sort back to front by
        // depth and merge adjacent runs.
        og_core::sort::sort_by(&mut items, |a, b| match (a.1, b.1) {
            (true, true) => b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)),
            (true, false) => std::cmp::Ordering::Less,
            (false, true) => std::cmp::Ordering::Greater,
            (false, false) => a.0.cmp(&b.0).then(b.2.total_cmp(&a.2)),
        });

        let mut batches: Vec<EffectMeshBatch> = Vec::new();
        for (key, _, depth, inst) in items {
            let idx = self.scratch.len() as u32;
            self.scratch.push(inst);
            let blend = blend_from_order(key.blend);
            match batches.last_mut() {
                Some(b)
                    if b.layers == key.layers
                        && b.blend == blend
                        && b.double_sided == key.double_sided
                        && b.hook == key.hook
                        && b.material.index() == key.material
                        && b.mesh.index() == key.mesh =>
                {
                    b.count += 1;
                    b.depth = b.depth.max(depth);
                }
                _ => batches.push(EffectMeshBatch {
                    mesh: crate::MeshHandle::from_index(key.mesh),
                    material: crate::EffectMaterialHandle(key.material as u32),
                    blend,
                    double_sided: key.double_sided,
                    hook: key.hook,
                    layers: key.layers,
                    layer: None,
                    depth,
                    first: idx,
                    count: 1,
                }),
            }
        }
        // Each layered one a batch of its own, placed in the sprite order.
        for (key, layer, depth, inst) in layered {
            batches.push(EffectMeshBatch {
                mesh: crate::MeshHandle::from_index(key.mesh),
                material: crate::EffectMaterialHandle(key.material as u32),
                blend: blend_from_order(key.blend),
                double_sided: key.double_sided,
                hook: key.hook,
                layers: key.layers,
                layer: Some(layer),
                depth,
                first: self.scratch.len() as u32,
                count: 1,
            });
            self.scratch.push(inst);
        }

        let bytes: &[u8] = bytemuck::cast_slice(&self.scratch);
        if bytes.len() as u64 > self.instances.size() {
            self.instances = instance_buffer(device, (bytes.len() as u64).next_power_of_two());
        }
        crate::traffic::write_buffer(queue, &self.instances, 0, bytes);
        Ok(EffectMeshFrame { batches })
    }

    pub(crate) fn set_shadow_filter(&mut self, features: crate::pipeline_features::Features) {
        self.pipelines.clear();
        self.filter = features;
    }

    pub(crate) fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        frame: &EffectMeshFrame,
        samples: u32,
        shaders: &[crate::MaterialShader],
        oit_only: bool,
    ) {
        for b in &frame.batches {
            if oit_only && b.in_oit() {
                continue;
            }
            let key = (b.blend, samples, b.double_sided, b.hook);
            if !self.pipelines.contains_key(&key) {
                self.make_pipeline(device, layout, key, shaders);
            }
        }
    }

    pub(crate) fn note_loaded(&mut self, materials: &[crate::EffectMaterial]) {
        self.reachable.clear();
        for m in materials {
            if m.shader.is_some() {
                continue;
            }
            let k = (
                m.look.map_or(FxBlend::Ordered, FxLook::blend),
                m.double_sided,
            );
            if !self.reachable.contains(&k) {
                self.reachable.push(k);
            }
        }
    }

    /// The loaded effect materials' sources in the order-independent pass.
    pub(crate) fn loaded_oit(&self) -> impl Iterator<Item = crate::oit::Source> + '_ {
        (self.reachable.iter())
            .filter(|(b, _)| *b == FxBlend::Ordered)
            .map(|&(_, double_sided)| crate::oit::Source::EffectMesh(double_sided, None))
    }

    pub(crate) fn warm_loaded(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        samples: &[u32],
    ) -> bool {
        let next = self
            .reachable
            .iter()
            .flat_map(|&(b, ds)| samples.iter().map(move |&s| (b, s, ds, None)))
            .find(|key| !self.pipelines.contains_key(key));
        match next {
            Some(key) => {
                self.make_pipeline(device, layout, key, &[]);
                true
            }
            None => false,
        }
    }

    fn make_pipeline(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        key: (FxBlend, u32, bool, Option<usize>),
        shaders: &[crate::MaterialShader],
    ) {
        let (blend_of, samples, double_sided, hook) = key;
        let module = self.shader_module(device, hook, shaders);
        let blend = blend_state(blend_of);
        let (device, layout) = (device.clone(), layout.clone());
        let filter = self.filter.filter_constant();
        let pipeline_samples = if samples & crate::post::reactive::MARKED != 0 {
            samples | crate::post::reactive::MARKS_ALL
        } else {
            samples
        };
        let p = Deferred::anywhere(move || {
            crate::hdr_pipeline_with(
                &device,
                &[filter],
                crate::HdrPipeline {
                    alpha_to_coverage: false,
                    label: "effect meshes",
                    layout: &layout,
                    module: &module,
                    vs: "vs_effect_mesh",
                    fs: "fs_effect_mesh",
                    buffers: EFFECT_MESH_BUFFERS,
                    cull: (!double_sided).then_some(wgpu::Face::Back),
                    depth_write: false,
                    depth_compare: wgpu::CompareFunction::GreaterEqual,
                    blend: Some(blend),
                    samples: pipeline_samples,
                },
            )
        });
        crate::deferred::Start::start(&p);
        self.pipelines.insert(key, p);
    }

    /// The reactive pipeline of a batch with `double_sided` faces and
    /// `hook` (post/reactive.rs), made on first use.
    fn reactive_pipeline(
        &self,
        device: &wgpu::Device,
        layout: &wgpu::PipelineLayout,
        double_sided: bool,
        hook: Option<usize>,
    ) -> Option<wgpu::RenderPipeline> {
        let module = match hook {
            None => self.module.get().clone(),
            Some(h) => self.hook_modules.get(&h)?.clone(),
        };
        let layout = layout.clone();
        self.reactive
            .get(device, (double_sided, hook), move |device| {
                crate::post::reactive::pipeline(
                    device,
                    &[],
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label: "effect meshes",
                        layout: &layout,
                        module: &module,
                        vs: "vs_effect_mesh",
                        fs: "fs_effect_mesh",
                        buffers: EFFECT_MESH_BUFFERS,
                        cull: (!double_sided).then_some(wgpu::Face::Back),
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::GreaterEqual,
                        blend: None,
                        samples: 1,
                    },
                )
            })
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw<'b>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &EffectMeshFrame,
        samples: u32,
        // The device and the particles' draw layout the reactive pipelines
        // are made with.
        (device, layout): (&wgpu::Device, &wgpu::PipelineLayout),
        group: &wgpu::BindGroup,
        white_sprite: &'b wgpu::BindGroup,
        effects: &crate::effect::EffectRenderer,
        mask: u32,
        part: ParticlePart,
        oit_lookup: &impl Fn(crate::oit::Source) -> Option<&'b wgpu::RenderPipeline>,
        mesh: &impl Fn(crate::MeshHandle) -> Option<(wgpu::BufferSlice<'b>, wgpu::BufferSlice<'b>, u32)>,
    ) -> u32 {
        if frame.batches.is_empty() || matches!(part, ParticlePart::Before | ParticlePart::Half) {
            return 0;
        }
        let mut draws = 0;
        let mut bound_shared = false;
        for b in &frame.batches {
            if b.layers & mask == 0 {
                continue;
            }
            // A layered one draws among the sprites (`draw_layered`); the
            // reactive mark, which has no order, marks it here.
            let wants = match part {
                // Without the scene's copy bound a distortion draws nothing.
                ParticlePart::All | ParticlePart::Main { .. } => {
                    b.layer.is_none() && b.blend != FxBlend::Distort
                }
                ParticlePart::Distort => b.layer.is_none() && b.blend == FxBlend::Distort,
                ParticlePart::Before | ParticlePart::Half | ParticlePart::Sun { .. } => false,
                ParticlePart::Oit => b.in_oit(),
                ParticlePart::After { .. } => {
                    !b.in_oit() && b.layer.is_none() && b.blend != FxBlend::Distort
                }
                ParticlePart::Reactive { oit, .. } => !(oit && b.in_oit()),
            };
            if !wants {
                continue;
            }
            let Some((vertices, indices, index_count)) = mesh(b.mesh) else {
                continue;
            };
            let reactive;
            let pipeline = match part {
                ParticlePart::Oit => oit_lookup(b.oit_source()),
                ParticlePart::Reactive { .. } => {
                    reactive = self.reactive_pipeline(device, layout, b.double_sided, b.hook);
                    reactive.as_ref()
                }
                _ => self
                    .pipelines
                    .get(&(b.blend, samples, b.double_sided, b.hook))
                    .and_then(|p| p.get()),
            };
            let Some(pipeline) = pipeline else {
                continue;
            };
            pass.set_pipeline(pipeline);
            if !bound_shared {
                pass.set_bind_group(1, white_sprite, &[]);
                pass.set_bind_group(2, group, &[0]);
                pass.set_vertex_buffer(0, self.instances.slice(..));
                bound_shared = true;
            }
            let (fx_group, offset) = effects.bind(Some(b.material));
            pass.set_bind_group(3, fx_group, &[offset]);
            pass.set_vertex_buffer(1, vertices);
            pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
            pass.draw_indexed(0..index_count, 0, b.first..b.first + b.count);
            draws += 1;
        }
        draws
    }

    /// Batch `i` of `frame`, a layered one (`RunSource::EffectMesh`), in
    /// the open sprite pass whose group 0 is the camera's: drawn as
    /// [`Self::draw`] draws it with the particles, `group` the camera's
    /// particle group. Leaves groups 1 to 3 and the pipeline changed;
    /// answers the draws made.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn draw_layered<'b>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        frame: &EffectMeshFrame,
        i: u32,
        samples: u32,
        group: &wgpu::BindGroup,
        white_sprite: &'b wgpu::BindGroup,
        effects: &crate::effect::EffectRenderer,
        mesh: &impl Fn(crate::MeshHandle) -> Option<(wgpu::BufferSlice<'b>, wgpu::BufferSlice<'b>, u32)>,
    ) -> u32 {
        let Some(b) = frame.batches.get(i as usize) else {
            return 0;
        };
        let Some((vertices, indices, index_count)) = mesh(b.mesh) else {
            return 0;
        };
        let Some(pipeline) = self
            .pipelines
            .get(&(b.blend, samples, b.double_sided, b.hook))
            .and_then(|p| p.get())
        else {
            return 0;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(1, white_sprite, &[]);
        pass.set_bind_group(2, group, &[0]);
        let (fx_group, offset) = effects.bind(Some(b.material));
        pass.set_bind_group(3, fx_group, &[offset]);
        pass.set_vertex_buffer(0, self.instances.slice(..));
        pass.set_vertex_buffer(1, vertices);
        pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
        pass.draw_indexed(0..index_count, 0, b.first..b.first + b.count);
        1
    }
}

/// A batch's blend as its sort key: ordered looks first (their depth
/// order matters without OIT), then multiply, then subtract.
fn blend_order(b: FxBlend) -> u8 {
    match b {
        FxBlend::Ordered => 0,
        FxBlend::Multiply => 1,
        FxBlend::Subtract => 2,
        FxBlend::Distort => 3,
    }
}

fn blend_from_order(v: u8) -> FxBlend {
    match v {
        0 => FxBlend::Ordered,
        1 => FxBlend::Multiply,
        2 => FxBlend::Subtract,
        _ => FxBlend::Distort,
    }
}
