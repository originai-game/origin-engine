//! The meshlet path's pipelines and bind groups, made when first drawn.

use super::*;
use crate::deferred::{Deferred, Priority};
use crate::pipeline_features::{Features, Variants};

impl MeshletGpu {
    /// Drops lit and visibility-buffer resolve pipelines so they rebuild at a
    /// new MSAA sample count (`Renderer::set_samples`).
    pub(crate) fn clear_lit_pipelines(&mut self) {
        self.lit.clear();
        self.vis_buffer.clear_pipelines();
    }

    pub(crate) fn settle(&mut self) {
        for v in self.lit.values_mut() {
            v.settle();
        }
        self.vis_buffer.settle();
    }

    /// [`Variants::start_drawn`] for each lit pipeline.
    pub(crate) fn start_drawn(&self, features: Features) {
        for v in self.lit.values() {
            v.start_drawn(features);
        }
    }

    pub(crate) fn compiling(&self, features: Features) -> bool {
        self.lit.values().any(|v| v.compiling(features))
            || self.prepass.values().any(|v| v.compiling(features))
            || self.vis_buffer.compiling(features)
            || (self.shadow.values())
                .chain(self.depth_pipelines.values())
                .any(|p| p.asked() && p.poll().is_none())
    }

    /// Whether every pass can draw the clusters of `b`: none is waited for,
    /// and the cull's own are asked for.
    pub(crate) fn made(&self, b: &Batch, prepass: bool, samples: u32, features: Features) -> bool {
        let has = |v: Option<&Variants<Deferred<wgpu::RenderPipeline>>>| {
            v.is_some_and(|v| v.poll(b.camera_features(false, features)).is_some())
        };
        let shadow = self.shadow.get(&(b.faces, b.dissolve));
        (self.cull.ahead() & self.compact.pipelines.ahead())
            && has((self.lit).get(&(b.faces, b.effects, b.lit_discard(samples))))
            && (!prepass || has(self.prepass.get(&(b.faces, b.lit_discard(1)))))
            && (!b.cast || shadow.is_some_and(|p| p.poll().is_some()))
    }

    pub(crate) fn warm_full(&self, features: Features) -> bool {
        use crate::deferred::Warm;
        self.lit.values().any(|v| v.full_for(features).warm())
            || self.vis_buffer.warm_full(features)
    }

    /// Schedules the lit and prepass pipelines for the frame's clustered
    /// batches asynchronously through [`Variants`] / [`Deferred`], and those
    /// of `ahead`, which it does not draw, at their priority.
    #[allow(clippy::too_many_arguments)]
    pub fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        planar: bool,
        info: &crate::RenderInfo,
        pbr: &crate::deferred::Module,
        batches: &[Batch],
        (ahead, later): (&[&Batch], Priority),
        prepass: bool,
        samples: u32,
        (features, gathers): (Features, bool),
    ) {
        if self.lit_module.as_ref().is_none_or(|(p, _)| *p != planar) {
            self.lit.clear();
            self.prepass.clear();
            self.vis_buffer.clear_pipelines();
            let module = if shares_pbr(info) {
                pbr.clone()
            } else {
                crate::deferred::module(
                    device,
                    "pbr meshlet",
                    info.without
                        .features()
                        .compose_lit(lit_source(planar), true),
                )
            };
            self.lit_module = Some((planar, module));
        }
        let module = &self.lit_module.as_ref().expect("made above").1;
        let soft: Vec<(bool, Features)> = self
            .frame
            .iter()
            .filter(|d| d.soft)
            .map(|d| &batches[d.batch as usize])
            .map(|b| (b.effects, b.camera_features(false, features)))
            .chain(self.soft_awaited.drain(..))
            .collect();
        if !soft.is_empty() {
            self.vis_buffer
                .ensure_pipelines(device, layouts, module, soft, prepass, samples, features);
        }
        let mut layout: Option<wgpu::PipelineLayout> = None;
        for i in 0..self.frame.len() + ahead.len() {
            let (b, view, at) = match self.frame.get(i) {
                Some(d) if d.lit => (&batches[d.batch as usize], d.view, Priority::Frame),
                Some(_) => continue,
                None => (ahead[i - self.frame.len()], 0, later),
            };
            let lit_key = (b.faces, b.effects, b.lit_discard(samples));
            self.ensure_lit(
                device,
                layouts,
                &mut layout,
                lit_key,
                samples,
                (b.view_features(view, features), at),
            );
            if gathers {
                self.lit[&lit_key].start_at(b.features(false, features), at);
            }
            if prepass {
                let key = (b.faces, b.lit_discard(1));
                self.ensure_prepass(device, layouts, &mut layout, key, (features, at));
            }
        }
    }

    /// With every pipeline drawn whole, the one its surfaces fade with: a
    /// clustered mesh's first fade then compiles nothing. True when this call
    /// asked for one ([`crate::Renderer::warm`]).
    pub(crate) fn warm_fades(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        samples: u32,
        (features, gathers): (Features, bool),
    ) -> bool {
        let mut layout = None;
        let lit = (self.lit.keys())
            .map(|&(faces, effects, _)| (faces, effects, true))
            .find(|k| !self.lit.contains_key(k));
        let prepass = (self.prepass.keys())
            .map(|&(faces, _)| (faces, true))
            .find(|k| !self.prepass.contains_key(k));
        let at = Priority::Frame;
        if let Some(key) = lit {
            self.ensure_lit(device, layouts, &mut layout, key, samples, (features, at));
            if gathers {
                self.lit[&key].start_at(features | Features::GI_OWN, at);
            }
        }
        if let Some(key) = prepass {
            self.ensure_prepass(device, layouts, &mut layout, key, (features, at));
        }
        lit.is_some() || prepass.is_some()
    }

    /// The prepass pipeline of a clustered batch's `(faces, discard)`, made
    /// when none is, asked for at the frame's features.
    fn ensure_prepass(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        layout: &mut Option<wgpu::PipelineLayout>,
        (faces, dissolve): (Faces, bool),
        (features, at): (Features, Priority),
    ) {
        if self.prepass.contains_key(&(faces, dissolve)) {
            return;
        }
        let pl = self.lit_layout(device, layouts, layout);
        let dev = device.clone();
        let module = (self.lit_module.as_ref())
            .expect("made with the frame's pipelines")
            .1
            .clone();
        let p = Variants::new(Features::PREPASS, move |f: Features| {
            let (dev, pl, module) = (dev.clone(), pl.clone(), module.clone());
            // (plan.rs `takes` leaves out what carries its own.)
            let constants = Features::prepass_constants(&f.constants(Features::PREPASS), false);
            Deferred::anywhere(move || {
                crate::prepass_pipeline(
                    &dev,
                    (&pl, &pl),
                    module.get(),
                    faces,
                    false,
                    dissolve,
                    None,
                    Some(("vs_prepass_meshlet", "fs_prepass", false)),
                    &constants,
                )
            })
        });
        p.start_at(features, at);
        self.prepass.insert((faces, dissolve), p);
    }

    /// The layout of the lit and prepass pipelines, made once a call.
    fn lit_layout(
        &self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        layout: &mut Option<wgpu::PipelineLayout>,
    ) -> wgpu::PipelineLayout {
        layout
            .get_or_insert_with(|| {
                device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("pbr meshlet"),
                    bind_group_layouts: &[
                        Some(layouts[0]),
                        Some(layouts[1]),
                        Some(layouts[2]),
                        Some(&self.draw_layout),
                    ],
                    immediate_size: 0,
                })
            })
            .clone()
    }

    /// The lit pipeline of a clustered batch's `(faces, effects, discard)`,
    /// made when none is, asked for at the frame's features.
    fn ensure_lit(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        layout: &mut Option<wgpu::PipelineLayout>,
        lit_key: (Faces, bool, bool),
        samples: u32,
        (features, at): (Features, Priority),
    ) {
        if self.lit.contains_key(&lit_key) {
            return;
        }
        let module = &self
            .lit_module
            .as_ref()
            .expect("made with the frame's pipelines")
            .1;
        let declared = module.declared.lit() & !Features::EFFECTS;
        let pl = self.lit_layout(device, layouts, layout);
        let (faces, effects, dissolve) = lit_key;
        let dev = device.clone();
        let module = module.clone();
        let v = Variants::new(declared, move |f: Features| {
            let dev = dev.clone();
            let pl = pl.clone();
            let module = module.clone();
            Deferred::anywhere(move || {
                let mut constants = f.constants(declared);
                // Match the standard lit pipeline's overrides: both default on.
                if !effects {
                    constants.push(("EFFECTS", 0.0));
                }
                if !dissolve {
                    constants.push(("DISCARD", 0.0));
                }
                crate::hdr_pipeline_facing(
                    &dev,
                    &constants,
                    faces.front(),
                    crate::HdrPipeline {
                        alpha_to_coverage: dissolve,
                        label: if dissolve {
                            "pbr meshlet cutout"
                        } else {
                            "pbr meshlet opaque"
                        },
                        layout: &pl,
                        module: module.get(),
                        vs: "vs_meshlet",
                        fs: "fs",
                        buffers: &[],
                        cull: faces.cull(),
                        depth_write: true,
                        depth_compare: crate::LIT_DEPTH_COMPARE,
                        blend: None,
                        samples,
                    },
                )
            })
        });
        v.start_at(features, at);
        self.lit.insert(lit_key, v);
    }

    /// With the effect shader turned on for every batch (decals, screen
    /// AO), the lit pipelines with it of the clustered batches drawn last
    /// frame without it, asked for before a pass waits for one: made only
    /// when the frame's clustered draws are planned (`encode_gpu_cull`),
    /// they would compile after the other pipelines a frame waits for.
    pub(crate) fn start_effects(
        &mut self,
        device: &wgpu::Device,
        layouts: [&wgpu::BindGroupLayout; 3],
        samples: u32,
        features: Features,
    ) {
        if self.lit_module.is_none() {
            return;
        }
        let drawn: Vec<_> = (self.lit.iter())
            .filter(|((_, effects, _), v)| !effects && v.drawn())
            .map(|(&(faces, _, discard), _)| (faces, true, discard))
            .collect();
        let mut layout = None;
        let features = (features, Priority::Frame);
        for lit_key in drawn {
            self.ensure_lit(device, layouts, &mut layout, lit_key, samples, features);
        }
    }

    /// The shadow casters' pipelines for the frame's shadow views: groups
    /// 0 the shadow pass's slot, 1 the material (alpha-tested and
    /// dissolving casters), 3 the meshlet draw group.
    pub fn ensure_shadow_pipelines(
        &mut self,
        device: &wgpu::Device,
        (pass, material): (&wgpu::BindGroupLayout, &wgpu::BindGroupLayout),
        batches: &[Batch],
        (ahead, later): (&[&Batch], Priority),
    ) {
        let keys = self
            .frame
            .iter()
            .filter(|d| !d.lit)
            .map(|d| (&batches[d.batch as usize], Priority::Frame))
            .chain(ahead.iter().filter(|b| b.cast).map(|b| (*b, later)))
            .map(|(b, at)| ((b.faces, b.dissolve), at));
        if keys.clone().all(|(k, _)| self.shadow.contains_key(&k)) {
            return;
        }
        let module = self
            .shadow_module
            .get_or_insert_with(|| {
                crate::deferred::module(device, "shadow meshlet", shadow_source())
            })
            .clone();
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("shadow meshlet"),
            bind_group_layouts: &[Some(pass), Some(material), None, Some(&self.draw_layout)],
            immediate_size: 0,
        });
        for (k, at) in keys {
            self.shadow.entry(k).or_insert_with(|| {
                let dev = device.clone();
                let layout = layout.clone();
                let module = module.clone();
                let p = Deferred::anywhere(move || {
                    crate::meshlet_shadow_pipeline(&dev, &layout, module.get(), k.0, k.1)
                });
                p.start_at(at);
                p
            });
        }
    }

    /// Whether the early phase's depth pipelines for `faces` are made,
    /// asked for where they are not and never waited for.
    pub(crate) fn depth_ready(
        &mut self,
        device: &wgpu::Device,
        faces: impl IntoIterator<Item = Faces>,
        samples: u32,
    ) -> bool {
        let mut ready = true;
        for f in faces {
            let key = (f, samples);
            if !self.depth_pipelines.contains_key(&key) {
                let pipeline = self.depth_pipeline(device, f, samples);
                self.depth_pipelines.insert(key, pipeline);
            }
            ready &= self.depth_pipelines[&key].poll().is_some();
        }
        ready
    }

    /// The early phase's depth pipeline for `faces` at `samples`.
    fn depth_pipeline(
        &self,
        device: &wgpu::Device,
        faces: Faces,
        samples: u32,
    ) -> Deferred<wgpu::RenderPipeline> {
        let dev = device.clone();
        let layout = self.depth_pipeline_layout.clone();
        let module = self.depth_module.clone();
        let p = Deferred::anywhere(move || {
            crate::traffic::create_render_pipeline(
                &dev,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("meshlet early depth"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_depth"),
                        compilation_options: Default::default(),
                        buffers: &[],
                    },
                    primitive: faces.primitive(faces.cull()),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: crate::DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Greater),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    fragment: None,
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(&dev).as_ref(),
                },
            )
        });
        p.start_at(Priority::Frame);
        p
    }

    /// Makes the draw groups of the frame's meshes: `instances` the
    /// sorted instances, `previous` their previous transforms at the same
    /// slots, `vertices(mesh)` a mesh's f32 vertex buffer.
    pub(super) fn ensure_groups<'a>(
        &mut self,
        device: &wgpu::Device,
        batches: &[Batch],
        (instances, previous): (&wgpu::Buffer, &wgpu::Buffer),
        vertices: impl Fn(usize) -> wgpu::BufferBinding<'a>,
    ) {
        let Some(pools) = self.pools.as_ref() else {
            return;
        };
        for d in &self.frame {
            let mesh = batches[d.batch as usize].mesh;
            let v = vertices(mesh);
            let bound = vec![
                instances.clone(),
                self.items.clone(),
                pools.clusters.buffer.clone(),
                pools.indices.buffer.clone(),
                v.buffer.clone(),
                previous.clone(),
                pools.vertices.buffer.clone(),
            ];
            let bound = (
                bound,
                (self.window, v.offset, v.size.map(std::num::NonZeroU64::get)),
            );
            if self
                .mesh_groups
                .get(&mesh)
                .is_some_and(|(b, _)| *b == bound)
            {
                continue;
            }
            let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("meshlet draw"),
                layout: &self.draw_layout,
                entries: &[
                    entry(8, &self.draw_params),
                    entry(9, instances),
                    wgpu::BindGroupEntry {
                        binding: 10,
                        // A window from the batch's first item (the
                        // dynamic offset), within the buffer for every one.
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &self.items,
                            offset: 0,
                            size: wgpu::BufferSize::new(self.window),
                        }),
                    },
                    entry(11, &pools.clusters.buffer),
                    entry(12, &pools.indices.buffer),
                    wgpu::BindGroupEntry {
                        binding: 13,
                        resource: wgpu::BindingResource::Buffer(v),
                    },
                    entry(14, previous),
                    entry(17, &pools.vertices.buffer),
                    wgpu::BindGroupEntry {
                        binding: 18,
                        resource: wgpu::BindingResource::TextureView(&self.wind_field),
                    },
                ],
            });
            self.mesh_groups.insert(mesh, (bound, group));
        }
    }
}
