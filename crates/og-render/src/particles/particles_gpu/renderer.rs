use super::*;
use crate::particles::blend::{HALF_RES_BLEND, blend_state};

impl FrameSystem {
    fn visible(&self, mask: u32, distort: bool, view: Option<&crate::frame::Frustum>) -> bool {
        self.layers & mask != 0
            && !self.held
            && self.kind != DrawKind::Sprite
            && (distort || self.kind != DrawKind::Distort)
            && view
                .zip(self.bound)
                .is_none_or(|(f, (lo, hi))| f.intersects_box(lo, hi))
    }

    // For a fixed pass this also distinguishes reactive layouts and hooks.
    // A reactive pipeline is a temporary handle, not a stable address.
    fn pipeline_key(&self, samples: u32) -> (FxBlend, u32, DrawKind, Look) {
        (self.fx.blend(), samples, self.kind, self.look)
    }
}

impl ParticleFrame {
    /// Effect meshes can also fade against the face's linear depth.
    pub(crate) fn probe_depth(&self, face: &crate::frame::Frustum) -> bool {
        self.soft
            && (!self.effect_meshes.batches.is_empty()
                || self.systems.iter().any(|s| {
                    s.slots.iter().any(|r| !r.is_empty()) && s.visible(u32::MAX, false, Some(face))
                }))
    }

    /// Whether a mirror that sees `mask` through `view` shows any of them.
    pub(crate) fn mirrored(&self, mask: u32, view: &crate::frame::Frustum) -> bool {
        (self.effect_meshes.batches.iter())
            .any(|b| b.layers & mask != 0 && b.layer.is_none() && b.blend != FxBlend::Distort)
            || (self.systems.iter()).any(|s| s.visible(mask, false, Some(view)))
    }
}

impl ParticleRenderer {
    pub(crate) fn set_shadow_filter(&mut self, features: crate::pipeline_features::Features) {
        self.draw.clear();
        self.half_draw = None;
        self.filter = features;
        self.effect_meshes.set_shadow_filter(features);
    }

    /// A loaded emitter need not have a running system. Waterfalls can
    /// also supply spray systems during frame preparation.
    pub(crate) fn ahead(&self, scene: &crate::RenderScene) -> bool {
        if scene.effects.particles.is_empty()
            && !scene.world.water.iter().any(|body| {
                matches!(&body.form, crate::WaterForm::River(r) if !r.course.falls().is_empty())
            })
        {
            return true;
        }
        self.kernels_ahead(
            (scene.emitters().iter()).any(|e| matches!(e.render, ParticleRender::Sprite { .. })),
        )
    }

    /// Asks for the compute pipelines a system steps with, and with
    /// `sprites` the 2D ones' own; whether they are made.
    pub(super) fn kernels_ahead(&self, sprites: bool) -> bool {
        self.sim.ahead()
            & self.compact_pipeline.ahead()
            & (!sprites || self.sprites_pipeline.ahead())
    }

    /// Makes one compute pipeline not yet made; false when all are
    /// ([`crate::Renderer::warm`]).
    pub(crate) fn warm(&self) -> bool {
        crate::deferred::warm_one(&[&self.sim, &self.compact_pipeline, &self.sprites_pipeline])
    }

    /// Makes what the half-resolution pass draws with, which the first splash
    /// reaches; false when it is made ([`crate::Renderer::warm`]).
    pub(crate) fn warm_half(&mut self, device: &wgpu::Device) -> bool {
        let missing = self.half_draw.is_none();
        if missing {
            self.make_half_draw(device);
            self.half_res.start();
        }
        missing
    }

    /// Reads what the scene's loaded emitters and effect materials can draw
    /// ([`reachable_draws`]), again only when either count changed.
    pub(crate) fn note_loaded(&mut self, scene: &crate::RenderScene) {
        let counts = (scene.emitters().len(), scene.effect_materials().len());
        if (self.reachable.0, self.reachable.1) != counts {
            self.reachable = (counts.0, counts.1, reachable_draws(scene));
            self.effect_meshes.note_loaded(scene.effect_materials());
        }
    }

    /// What the loaded emitters and effect materials draw in the
    /// order-independent pass ([`oit_source_of`]'s systems, the effect
    /// meshes of an ordered look): their OIT pipelines are warmed too.
    pub(crate) fn loaded_oit(&self) -> Vec<crate::oit::Source> {
        use crate::oit::{ParticleOit, Source};
        let ordered = |&&(b, _, l): &&(FxBlend, DrawKind, Look)| {
            b == FxBlend::Ordered && l.hook.is_none() && !l.solid
        };
        let particles = self
            .reachable
            .2
            .iter()
            .filter(ordered)
            .filter_map(|&(_, k, l)| {
                let kind = match k {
                    DrawKind::Billboard => ParticleOit::Billboard,
                    DrawKind::Trail => ParticleOit::Trail,
                    DrawKind::Mesh => ParticleOit::Mesh,
                    _ => return None,
                };
                Some(Source::Particles(
                    kind,
                    kind == ParticleOit::Mesh && l.double_sided,
                    None,
                ))
            });
        let mut out: Vec<Source> = Vec::new();
        for s in particles.chain(self.effect_meshes.loaded_oit()) {
            if !out.contains(&s) {
                out.push(s);
            }
        }
        out
    }

    /// Makes one draw pipeline a loaded emitter or effect material can
    /// reach and no frame has made yet, at each of `samples` (the frame's,
    /// and its twin with the reactive target where a played frame carries
    /// one); false when none is left.
    pub(crate) fn warm_loaded(&mut self, device: &wgpu::Device, samples: &[u32]) -> bool {
        if !self.reachable.2.is_empty() && self.warm() {
            return true;
        }
        let next = self
            .reachable
            .2
            .iter()
            .flat_map(|&(b, k, l)| samples.iter().map(move |&s| (b, s, k, l)))
            .find(|key| !self.draw.contains_key(key));
        match next {
            Some(key) => {
                self.make_draw(device, key, &[]);
                true
            }
            None => self
                .effect_meshes
                .warm_loaded(device, &self.draw_pl, samples),
        }
    }

    /// Asks for what falling weather steps with, and is drawn with at each of
    /// `samples`.
    pub(crate) fn ask_rain(&mut self, device: &wgpu::Device, samples: &[u32]) {
        use crate::deferred::Start;
        self.sim.start();
        self.compact_pipeline.start();
        for &s in samples {
            let key = (FxBlend::Ordered, s, DrawKind::Billboard, Look::default());
            if !self.draw.contains_key(&key) {
                self.make_draw(device, key, &[]);
            }
            self.draw[&key].start();
        }
    }

    /// Carries every system across a move of the render origin (`origin.rs`).
    pub(crate) fn shift(&mut self, d: Vec3) {
        let moved = |m: &mut Option<Mat4>| {
            if let Some(m) = m {
                m.w_axis += d.extend(0.0);
            }
        };
        for s in self.systems.values_mut() {
            s.shift += d;
            moved(&mut s.cpu.prev_transform);
            for p in &mut s.path {
                p.1 += d;
            }
            if let Some(g) = &mut s.gpu {
                moved(&mut g.prev_transform);
            }
        }
        let mut cache = self.pool.cache.lock().expect("particle sim cache");
        for c in &mut cache.pending_commits {
            moved(&mut c.prev_transform);
        }
    }

    pub fn new(
        device: &wgpu::Device,
        effects: crate::effect::EffectRenderer,
        frame_layout: &wgpu::BindGroupLayout,
        sprite_layout: &wgpu::BindGroupLayout,
        frame_wgsl: &str,
        samples: u32,
    ) -> ParticleRenderer {
        let sim_frame_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle sim frame"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::COMPUTE, true),
                uniform_entry(1, wgpu::ShaderStages::COMPUTE, false),
                depth_entry(2, wgpu::ShaderStages::COMPUTE),
                depth_entry(3, wgpu::ShaderStages::COMPUTE),
                storage_entry(4, true),
                storage_entry(5, true),
            ],
        });
        let sim_pool_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle sim pool"),
            entries: &[
                storage_entry(0, true),
                storage_entry(1, true),
                storage_entry(2, true),
                storage_entry(3, false),
                storage_entry(4, false),
                storage_entry(5, false),
            ],
        });
        let sim = {
            let (device, frame_l, pool_l) = (
                device.clone(),
                sim_frame_layout.clone(),
                sim_pool_layout.clone(),
            );
            Deferred::anywhere(move || {
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("particle sim"),
                        source: wgpu::ShaderSource::Wgsl(sim_source().into()),
                    },
                );
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("particle sim"),
                    bind_group_layouts: &[Some(&frame_l), Some(&pool_l)],
                    immediate_size: 0,
                });
                let pipeline = |entry: &str| {
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("particle sim"),
                            layout: Some(&layout),
                            module: &module,
                            entry_point: Some(entry),
                            compilation_options: Default::default(),
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                };
                SimPipelines {
                    simulate: pipeline("simulate"),
                    sub_scan: pipeline("sub_scan"),
                    sub_emit: pipeline("sub_emit"),
                    clear: pipeline("clear"),
                    shift: pipeline("shift"),
                }
            })
        };
        let compact_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle compact"),
            entries: &[
                storage_entry(0, false),
                storage_entry(1, true),
                storage_entry(2, true),
                storage_entry(3, false),
                storage_entry(4, false),
                storage_entry(5, false),
                uniform_entry(6, wgpu::ShaderStages::COMPUTE, false),
                uniform_entry(7, wgpu::ShaderStages::COMPUTE, false),
            ],
        });
        let compact_pipeline = {
            let (device, compact_layout) = (device.clone(), compact_layout.clone());
            Deferred::anywhere(move || {
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("particle compact"),
                    bind_group_layouts: &[Some(&compact_layout)],
                    immediate_size: 0,
                });
                let module = crate::gpu::shader_module(
                    &device,
                    wgpu::ShaderModuleDescriptor {
                        label: Some("particle compact"),
                        source: wgpu::ShaderSource::Wgsl(compact_source().into()),
                    },
                );
                ["count", "scan", "compact"].map(|entry| {
                    crate::traffic::create_compute_pipeline(
                        &device,
                        &wgpu::ComputePipelineDescriptor {
                            label: Some("particle compact"),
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
        let sprites_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle sprites"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::COMPUTE, true),
                storage_entry(1, true),
                uniform_entry(2, wgpu::ShaderStages::COMPUTE, true),
                storage_entry(3, false),
            ],
        });
        let sprites_pipeline = {
            let (device, sprites_layout) = (device.clone(), sprites_layout.clone());
            Deferred::anywhere(move || {
                crate::traffic::create_compute_pipeline(
                    &device,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some("particle sprites"),
                        layout: Some(&device.create_pipeline_layout(
                            &wgpu::PipelineLayoutDescriptor {
                                label: Some("particle sprites"),
                                bind_group_layouts: &[Some(&sprites_layout)],
                                immediate_size: 0,
                            },
                        )),
                        module: &crate::gpu::shader_module(
                            &device,
                            wgpu::ShaderModuleDescriptor {
                                label: Some("particle sprites"),
                                source: wgpu::ShaderSource::Wgsl(sprites_source().into()),
                            },
                        ),
                        entry_point: Some("expand"),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&device).as_ref(),
                    },
                )
            })
        };
        let sprites_params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("particle sprites"),
                size: SPRITE_PARAMS_STRIDE * 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("particle draw"),
            entries: &[
                uniform_entry(0, wgpu::ShaderStages::VERTEX_FRAGMENT, true),
                uniform_entry(1, wgpu::ShaderStages::VERTEX_FRAGMENT, false),
                // The vertex stage's too: a puff's corners take their light
                // before what hides them.
                depth_entry(2, wgpu::ShaderStages::VERTEX_FRAGMENT),
                wgpu::BindGroupLayoutEntry {
                    binding: 3,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let draw_module =
            crate::deferred::module(device, "particles", draw_source(frame_wgsl, None));
        let draw_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("particles"),
            bind_group_layouts: &[
                Some(frame_layout),
                Some(sprite_layout),
                Some(&draw_layout),
                Some(&effects.layout),
            ],
            immediate_size: 0,
        });
        let effect_meshes = crate::particles::effect_mesh::EffectMeshRenderer::new(
            device,
            [frame_layout, &draw_layout, &effects.layout],
        );
        let emitter_draw_buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("emitters (draw)"),
                size: EMITTER_DRAW_STRIDE * 16,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let view_buffer = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("particle view"),
                size: std::mem::size_of::<ParticleViewGpu>() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        ParticleRenderer {
            sprites_layout,
            sprites_pipeline,
            sprites_params,
            sprites_params_gen: 1,
            sim_frame_layout,
            sim_pool_layout,
            sim,
            compact_layout,
            compact_pipeline,
            draw_layout,
            draw: HashMap::new(),
            filter: Default::default(),
            reachable: (0, 0, Vec::new()),
            draw_module,
            hook_modules: HashMap::new(),
            frame_wgsl: frame_wgsl.to_string(),
            draw_pl,
            half_draw: None,
            puffs: None,
            puff_draw: HashMap::new(),
            reactive: Default::default(),
            device: device.clone(),
            half_res: crate::particles::half_res::HalfResFx::new(device, samples),
            effect_meshes,
            effects,
            emitter_draw_buffer,
            emitter_draw_gen: 1,
            emitter_draw_bytes: Vec::new(),
            draw_entries: Vec::new(),
            pool: ParticlePool::new(device),
            draw_groups: Mutex::new(Vec::new()),
            cpu_vertices: cpu_vertex_buffer(device, PARTICLE_STRIDE * 256),
            cpu_bytes: Vec::new(),
            cpu_written: Vec::new(),
            view_buffer,
            colliders: crate::scene_colliders::ColliderBuffer::new(device, "particle colliders")
                .in_cells(),
            fields: field_buffer(device, 256),
            fields_gen: 1,
            systems: HashMap::new(),
            scene_id: 0,
            points: HashMap::new(),
            frame: 0,
            alive: Mutex::default(),
            counts: Mutex::default(),
        }
    }
}

impl ParticleRenderer {
    /// Records the frame's batched simulation waves and alive-compaction pass.
    pub fn simulate(
        &self,
        device: &wgpu::Device,
        encoder: &mut crate::Encoder,
        frame: &ParticleFrame,
        depth: &wgpu::TextureView,
        gbuffer: &wgpu::TextureView,
    ) {
        // Carry over any grown Mega-Pool buffers before touching them.
        let pending = {
            let mut cache = self.pool.cache.lock().expect("particle sim cache");
            std::mem::take(&mut cache.pending)
        };
        if pending.any() {
            self.pool.encode_copies(encoder, &pending);
        }

        if !frame.gpu_plan.waves.is_empty() {
            let sim = self.sim.wait();
            let (frame_group, pool_group) = {
                let mut cache = self.pool.cache.lock().expect("particle sim cache");
                let fkey = (
                    depth.clone(),
                    gbuffer.clone(),
                    self.pool.sim_dispatch_gen,
                    self.colliders.generation,
                    self.fields_gen,
                );
                let fg = if let Some((k, g)) = &cache.sim_frame
                    && *k == fkey
                {
                    g.clone()
                } else {
                    let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("particle sim frame"),
                        layout: &self.sim_frame_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                                    buffer: &self.pool.sim_dispatch,
                                    offset: 0,
                                    size: wgpu::BufferSize::new(
                                        std::mem::size_of::<SimDispatchGpu>() as u64,
                                    ),
                                }),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: self.view_buffer.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: wgpu::BindingResource::TextureView(depth),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: wgpu::BindingResource::TextureView(gbuffer),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: self.colliders.buffer().as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 5,
                                resource: self.fields.as_entire_binding(),
                            },
                        ],
                    });
                    cache.sim_frame = Some((fkey, g.clone()));
                    g
                };
                let pkey = [
                    self.pool.sim_entries_gen,
                    self.pool.sim_tiles_gen,
                    self.pool.points_gen,
                    self.pool.particles_gen,
                    self.pool.trails_gen,
                    self.pool.sub_counters_gen,
                ];
                let pg = if let Some((k, g)) = &cache.sim_pool
                    && *k == pkey
                {
                    g.clone()
                } else {
                    let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("particle sim pool"),
                        layout: &self.sim_pool_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: self.pool.sim_entries.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: self.pool.sim_tiles.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: self.pool.points.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: self.pool.particles.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: self.pool.trails.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 5,
                                resource: self.pool.sub_counters.as_entire_binding(),
                            },
                        ],
                    });
                    cache.sim_pool = Some((pkey, g.clone()));
                    g
                };
                cache.committed = true;
                (fg, pg)
            };
            // Each wave gets its own compute pass so storage-buffer hazards
            // between dependent waves (shift -> clear -> children -> parents ->
            // sub_scan -> sub_emit) synchronize cleanly across all backends.
            for wave in &frame.gpu_plan.waves {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("particle sim"),
                    timestamp_writes: None,
                });
                let pipeline = match wave.kind {
                    SimWaveKind::Shift => &sim.shift,
                    SimWaveKind::Clear => &sim.clear,
                    SimWaveKind::Simulate => &sim.simulate,
                    SimWaveKind::SubScan => &sim.sub_scan,
                    SimWaveKind::SubEmit => &sim.sub_emit,
                };
                let (dx, dy) = dispatch_2d(wave.tile_count);
                pass.set_pipeline(pipeline);
                pass.set_bind_group(
                    0,
                    &frame_group,
                    &[(u64::from(wave.dispatch_slot) * SIM_DISPATCH_STRIDE) as u32],
                );
                pass.set_bind_group(1, &pool_group, &[]);
                pass.dispatch_workgroups(dx, dy, 1);
            }
        }

        if frame.gpu_plan.compact_tiles > 0 {
            let compact = self.compact_pipeline.wait();
            let group = {
                let key = [
                    self.pool.compact_tiles_gen,
                    self.pool.particles_gen,
                    self.pool.trails_gen,
                    self.pool.compact_particles_gen,
                    self.pool.compact_trails_gen,
                    self.pool.indirect_args_gen,
                ];
                let mut cache = self.pool.cache.lock().expect("particle sim cache");
                if let Some((k, g)) = &cache.compact
                    && *k == key
                {
                    g.clone()
                } else {
                    let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("particle compact"),
                        layout: &self.compact_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: self.pool.compact_tiles.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: self.pool.particles.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 2,
                                resource: self.pool.trails.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 3,
                                resource: self.pool.compact_particles.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 4,
                                resource: self.pool.compact_trails.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 5,
                                resource: self.pool.indirect_args.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 6,
                                resource: self.pool.compact_info.as_entire_binding(),
                            },
                            wgpu::BindGroupEntry {
                                binding: 7,
                                resource: self.view_buffer.as_entire_binding(),
                            },
                        ],
                    });
                    cache.compact = Some((key, g.clone()));
                    g
                }
            };
            let (tx, ty) = dispatch_2d(frame.gpu_plan.compact_tiles);
            let (sx, sy) = dispatch_2d(frame.gpu_plan.compact_indirect);
            let dispatches = [
                (&compact[0], tx, ty),
                (&compact[1], sx, sy),
                (&compact[2], tx, ty),
            ];
            for (pipeline, dx, dy) in dispatches {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("particle compact"),
                    timestamp_writes: None,
                });
                pass.set_pipeline(pipeline);
                pass.set_bind_group(0, &group, &[]);
                pass.dispatch_workgroups(dx, dy, 1);
            }
            // Development builds read the live counts back (count.rs).
            #[cfg(not(feature = "publish"))]
            self.alive.lock().unwrap_or_else(|e| e.into_inner()).copy(
                device,
                encoder,
                &self.pool.indirect_args,
                frame.gpu_plan.compact_indirect,
                self.frame,
                &frame.tallies,
            );
        }
    }

    /// After the frame's submit: maps the live counts it copied.
    pub fn after_submit(&self) {
        self.alive
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .after_submit();
    }

    /// The last prepared frame's particle systems ([`ParticleCount`]).
    pub fn counts(&self) -> Vec<ParticleCount> {
        self.counts
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone()
    }

    /// The draw bind group (emitter draw entries, view, scene depth): cached.
    pub fn draw_group(
        &self,
        device: &wgpu::Device,
        depth: &wgpu::TextureView,
        scene_color: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.draw_group_of(device, &self.view_buffer, depth, scene_color)
    }

    /// Cached draw bind group for any camera's [`ParticleViewGpu`] buffer.
    pub fn draw_group_of(
        &self,
        device: &wgpu::Device,
        view: &wgpu::Buffer,
        depth: &wgpu::TextureView,
        scene_color: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        let key = (
            view.clone(),
            depth.clone(),
            scene_color.clone(),
            self.emitter_draw_gen,
        );
        let mut cache = self.draw_groups.lock().expect("particle draw groups");
        if let Some((_, g)) = cache.iter().find(|(k, _)| *k == key) {
            return g.clone();
        }
        let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("particle draw"),
            layout: &self.draw_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: &self.emitter_draw_buffer,
                        offset: 0,
                        size: wgpu::BufferSize::new(std::mem::size_of::<EmitterDrawGpu>() as u64),
                    }),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: view.as_entire_binding(),
                },
                wgpu::BindGroupEntry {
                    binding: 2,
                    resource: wgpu::BindingResource::TextureView(depth),
                },
                wgpu::BindGroupEntry {
                    binding: 3,
                    resource: wgpu::BindingResource::TextureView(scene_color),
                },
            ],
        });
        if cache.len() >= 16 {
            cache.remove(0);
        }
        cache.push((key, group.clone()));
        group
    }

    /// Makes the draw pipelines the frame needs (by blend and sample count).
    pub fn ensure_pipelines(
        &mut self,
        device: &wgpu::Device,
        frame: &ParticleFrame,
        samples: u32,
        shaders: &[crate::MaterialShader],
        oit_only: bool,
    ) {
        let mut any_half = false;
        for s in frame.systems.iter().filter(|s| s.kind != DrawKind::Sprite) {
            // Secondary views and probe faces still use sorted blending.
            if oit_only && in_oit(s) {
                continue;
            }
            let key = s.pipeline_key(samples);
            if !self.draw.contains_key(&key) {
                self.make_draw(device, key, shaders);
            }
            if s.half_res {
                any_half = true;
            }
        }
        if any_half {
            if self.half_draw.is_none() {
                self.make_half_draw(device);
            }
            self.half_res.start();
        }
        self.effect_meshes.ensure_pipelines(
            device,
            &self.draw_pl,
            &frame.effect_meshes,
            samples,
            shaders,
            oit_only,
        );
    }

    /// Makes the half-resolution soft-particle pipeline (sample_count 1, no
    /// depth attachment: occlusion and the soft fade read `fx.half_depth`),
    /// premultiplied into `fx.half` ([`HALF_RES_BLEND`]).
    fn make_half_draw(&mut self, device: &wgpu::Device) {
        let module = self.draw_module.get().clone();
        let (device, layout) = (device.clone(), self.draw_pl.clone());
        let filter = self.filter.filter_constant();
        let p = crate::deferred::Deferred::anywhere(move || {
            crate::traffic::create_render_pipeline(
                &device,
                &wgpu::RenderPipelineDescriptor {
                    label: Some("particles (half res)"),
                    layout: Some(&layout),
                    vertex: wgpu::VertexState {
                        module: &module,
                        entry_point: Some("vs_half"),
                        compilation_options: Default::default(),
                        buffers: &[Some(PARTICLE_LAYOUT)],
                    },
                    primitive: wgpu::PrimitiveState::default(),
                    depth_stencil: None,
                    multisample: wgpu::MultisampleState::default(),
                    fragment: Some(wgpu::FragmentState {
                        module: &module,
                        entry_point: Some("fs_half"),
                        compilation_options: wgpu::PipelineCompilationOptions {
                            constants: &[filter],
                            ..Default::default()
                        },
                        targets: &[Some(wgpu::ColorTargetState {
                            format: HDR_FORMAT,
                            blend: Some(HALF_RES_BLEND),
                            write_mask: wgpu::ColorWrites::ALL,
                        })],
                    }),
                    multiview_mask: None,
                    cache: crate::pipeline_cache::of(&device).as_ref(),
                },
            )
        });
        crate::deferred::Start::start(&p);
        self.half_draw = Some(p);
    }

    /// Whether `s` draws weather that falls, and so no puff.
    fn falls(&self, s: &FrameSystem) -> bool {
        use og_render_data::PrecipitationLayer as Layer;
        let layer = self.draw_entries[s.draw_entry as usize].info[3];
        ![Layer::None as u32, Layer::Dust as u32].contains(&layer)
    }

    /// The boxes of the systems on `mask` that take the sun from what lies
    /// behind them ([`ParticlePart::Sun`]).
    pub(crate) fn puff_boxes(
        &self,
        frame: &ParticleFrame,
        mask: u32,
    ) -> impl Iterator<Item = (Vec3, Vec3)> {
        frame
            .systems
            .iter()
            .filter(move |s| s.visible(mask, false, None))
            .filter(|s| ParticlePart::Sun { planes: true }.draws(s) && !self.falls(s))
            .filter(|s| s.slots.iter().any(|r| !r.is_empty()))
            .filter_map(|s| s.bound)
    }

    /// Makes what the frame's puffs are drawn from the sun with; `map` holds
    /// what they leave.
    pub(crate) fn ensure_puffs(
        &mut self,
        device: &wgpu::Device,
        frame: &ParticleFrame,
        shaders: &[crate::MaterialShader],
        map: &wgpu::TextureView,
    ) {
        use crate::particles::puff_depth::{PuffDepth, draw_targets};
        if self.puffs.is_none() {
            self.puffs = Some(PuffDepth::new(device, map));
        }
        for s in &frame.systems {
            for planes in [false, true] {
                let key = (planes, s.look.hook);
                if !(ParticlePart::Sun { planes }).draws(s) || self.puff_draw.contains_key(&key) {
                    continue;
                }
                let module = match s.look.hook {
                    Some(h) => self.hook_module(device, h, shaders),
                    None => self.draw_module.get().clone(),
                };
                let (device, layout) = (device.clone(), self.draw_pl.clone());
                let p = crate::deferred::Deferred::anywhere(move || {
                    crate::traffic::create_render_pipeline(
                        &device,
                        &wgpu::RenderPipelineDescriptor {
                            label: Some("puff depth"),
                            layout: Some(&layout),
                            vertex: wgpu::VertexState {
                                module: &module,
                                entry_point: Some("vs_sun"),
                                compilation_options: Default::default(),
                                buffers: &[Some(PARTICLE_LAYOUT)],
                            },
                            primitive: wgpu::PrimitiveState::default(),
                            depth_stencil: None,
                            multisample: wgpu::MultisampleState::default(),
                            fragment: Some(wgpu::FragmentState {
                                module: &module,
                                entry_point: Some(if planes {
                                    "fs_sun_planes"
                                } else {
                                    "fs_sun_span"
                                }),
                                compilation_options: Default::default(),
                                targets: &draw_targets(planes),
                            }),
                            multiview_mask: None,
                            cache: crate::pipeline_cache::of(&device).as_ref(),
                        },
                    )
                });
                crate::deferred::Start::start(&p);
                self.puff_draw.insert(key, p);
            }
        }
    }

    /// Returns (and caches) the particle draw shader module compiled with effect
    /// hook shader `h`, shared by both direct and OIT particle pipelines.
    pub(crate) fn hook_module(
        &mut self,
        device: &wgpu::Device,
        h: usize,
        shaders: &[crate::MaterialShader],
    ) -> wgpu::ShaderModule {
        if let Some(m) = self.hook_modules.get(&h) {
            return m.clone();
        }
        let source = draw_source(&self.frame_wgsl, shaders.get(h));
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("particles (effect hook)"),
                source: wgpu::ShaderSource::Wgsl(source.into()),
            },
        );
        self.hook_modules.insert(h, module.clone());
        module
    }

    /// Makes the draw pipeline for `key`, (blend, samples, kind, look),
    /// started on the pipeline cache.
    fn make_draw(
        &mut self,
        device: &wgpu::Device,
        key: (FxBlend, u32, DrawKind, Look),
        shaders: &[crate::MaterialShader],
    ) {
        let (blend_of, samples, kind_of, look) = key;
        let blend = blend_state(blend_of);
        let mesh = kind_of == DrawKind::Mesh;
        let trail = kind_of == DrawKind::Trail;
        // Debris (a surface look without an effect material) writes depth.
        let solid = look.solid;
        let module = match look.hook {
            Some(h) => self.hook_module(device, h, shaders),
            None => self.draw_module.get().clone(),
        };
        let (device, layout) = (device.clone(), self.draw_pl.clone());
        let buffers = if mesh {
            vec![Some(PARTICLE_LAYOUT), Some(MESH_LAYOUT)]
        } else if trail {
            vec![Some(PARTICLE_LAYOUT), Some(TRAIL_LAYOUT)]
        } else {
            vec![Some(PARTICLE_LAYOUT)]
        };
        let (kind, double_sided) = (kind_of, look.double_sided);
        let filter = self.filter.filter_constant();
        let pipeline_samples = if samples & crate::post::reactive::MARKED != 0 {
            samples | crate::post::reactive::MARKS_ALL
        } else {
            samples
        };
        let p = crate::deferred::Deferred::anywhere(move || {
            crate::hdr_pipeline_with(
                &device,
                &[filter],
                crate::HdrPipeline {
                    alpha_to_coverage: false,
                    label: "particles",
                    layout: &layout,
                    module: &module,
                    vs: match kind {
                        DrawKind::Mesh => "vs_mesh",
                        DrawKind::Trail => "vs_trail",
                        _ => "vs",
                    },
                    fs: match kind {
                        DrawKind::Billboard | DrawKind::Trail => "fs",
                        DrawKind::Mesh => "fs_mesh",
                        DrawKind::Distort => "fs_distort",
                        DrawKind::Sprite => unreachable!("filtered above"),
                    },
                    buffers: &buffers,
                    cull: (mesh && !double_sided).then_some(wgpu::Face::Back),
                    depth_write: solid,
                    depth_compare: wgpu::CompareFunction::GreaterEqual,
                    blend: Some(blend),
                    samples: pipeline_samples,
                },
            )
        });
        crate::deferred::Start::start(&p);
        self.draw.insert(key, p);
    }

    /// The reactive pipeline of a system of `kind` and `look`
    /// (post/reactive.rs): its draw pipeline's vertex state, culling and
    /// depth test, its `*_reactive` fragment entry, made on first use.
    fn reactive_pipeline(&self, kind: DrawKind, look: Look) -> Option<wgpu::RenderPipeline> {
        let module = match look.hook {
            Some(h) => self.hook_modules.get(&h)?.clone(),
            None => self.draw_module.get().clone(),
        };
        let layout = self.draw_pl.clone();
        self.reactive
            .get(&self.device, (kind, look), move |device| {
                let mesh = kind == DrawKind::Mesh;
                let buffers = match kind {
                    DrawKind::Mesh => vec![Some(PARTICLE_LAYOUT), Some(MESH_LAYOUT)],
                    DrawKind::Trail => vec![Some(PARTICLE_LAYOUT), Some(TRAIL_LAYOUT)],
                    _ => vec![Some(PARTICLE_LAYOUT)],
                };
                crate::post::reactive::pipeline(
                    device,
                    &[],
                    crate::HdrPipeline {
                        alpha_to_coverage: false,
                        label: "particles",
                        layout: &layout,
                        module: &module,
                        vs: match kind {
                            DrawKind::Mesh => "vs_mesh",
                            DrawKind::Trail => "vs_trail",
                            _ => "vs",
                        },
                        fs: match kind {
                            DrawKind::Mesh => "fs_mesh",
                            DrawKind::Distort => "fs_distort",
                            _ => "fs",
                        },
                        buffers: &buffers,
                        cull: (mesh && !look.double_sided).then_some(wgpu::Face::Back),
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::GreaterEqual,
                        blend: None,
                        samples: 1,
                    },
                )
            })
    }

    /// Draws the frame's 3D systems and instanced effect meshes on a camera's
    /// layers (`mask`) that `part` selects, far to near.
    #[allow(clippy::too_many_arguments)]
    pub fn draw<'b>(
        &self,
        pass: &mut impl crate::gpu::bundle::Encode,
        frame: &ParticleFrame,
        samples: u32,
        group: &wgpu::BindGroup,
        mask: u32,
        distort: bool,
        view: Option<&crate::frame::Frustum>,
        part: ParticlePart,
        oit_lookup: impl Fn(crate::oit::Source) -> Option<&'b wgpu::RenderPipeline>,
        texture_group: impl Fn(Option<crate::TextureHandle>) -> &'b wgpu::BindGroup,
        mesh: impl Fn(crate::MeshHandle) -> Option<(wgpu::BufferSlice<'b>, wgpu::BufferSlice<'b>, u32)>,
    ) -> u32 {
        let mut draws = 0;
        let mut last_pipeline = None;
        let mut last_texture: Option<Option<crate::TextureHandle>> = None;
        let mut last_draw_entry: Option<u32> = None;
        let mut last_effect: Option<Option<crate::EffectMaterialHandle>> = None;
        let mut drew_impacts = false;
        for s in frame
            .systems
            .iter()
            .filter(|s| s.visible(mask, distort, view) && part.draws(s))
            .filter(|s| !matches!(part, ParticlePart::Sun { .. }) || !self.falls(s))
        {
            let key = s.pipeline_key(samples);
            let reactive;
            let Some(pipeline) = (match part {
                ParticlePart::Oit => oit_source_of(s).and_then(&oit_lookup),
                ParticlePart::Half => self.half_draw.as_ref().and_then(|p| p.get()),
                ParticlePart::Sun { planes } => self
                    .puff_draw
                    .get(&(planes, s.look.hook))
                    .and_then(|p| p.get()),
                ParticlePart::Reactive { .. } => {
                    reactive = self.reactive_pipeline(s.kind, s.look);
                    reactive.as_ref()
                }
                _ => self.draw.get(&key).and_then(|p| p.get()),
            }) else {
                continue;
            };
            if last_pipeline != Some(key) {
                pass.set_pipeline(pipeline);
                last_pipeline = Some(key);
            }
            if last_texture != Some(s.texture) {
                pass.set_bind_group(1, texture_group(s.texture), &[]);
                last_texture = Some(s.texture);
            }
            if last_draw_entry != Some(s.draw_entry) {
                pass.set_bind_group(
                    2,
                    group,
                    &[(u64::from(s.draw_entry) * EMITTER_DRAW_STRIDE) as u32],
                );
                last_draw_entry = Some(s.draw_entry);
            }
            if last_effect != Some(s.effect) {
                let (effect, offset) = self.effects.bind(s.effect);
                pass.set_bind_group(3, effect, &[offset]);
                last_effect = Some(s.effect);
            }

            // One field even when two rains crossfade. The extra quads use
            // the rain's billboard pipeline and appearance but no slot data:
            // vertex indices past the ordinary quad address the two 64²
            // grids directly (particle_billboard.wgsl), before either the
            // CPU upload or GPU compaction can change their order.
            if !drew_impacts
                && s.kind == DrawKind::Billboard
                && self.draw_entries[s.draw_entry as usize].info[3]
                    == og_render_data::PrecipitationLayer::Rain as u32
            {
                pass.set_vertex_buffer(0, self.cpu_vertices.slice(..));
                pass.draw(6..6 + 6 * 2 * 64 * 64, 0..1);
                draws += 1;
                drew_impacts = true;
            }

            // Distant rain is gathered for the main camera, and drawn drop by
            // drop for it alone. The views and probes have their own, each
            // particle one quad for all its drops: the one past them.
            let far = og_render_data::PrecipitationLayer::DistantRain;
            let rain = s.kind == DrawKind::Billboard
                && self.draw_entries[s.draw_entry as usize].info[3] == far as u32;
            let all = rain && part == ParticlePart::All;
            let quads = match (rain, all) {
                (false, _) => 0..1,
                (_, false) => 0..far.drops(),
                (_, true) => far.drops()..far.drops() + 1,
            };
            let source = match s.source {
                VertexSource::Compact(c) if all => {
                    let Some((particles, args)) = c.eyes else {
                        continue;
                    };
                    pass.set_vertex_buffer(0, self.pool.compact_particles.slice(particles..));
                    pass.draw_indirect(&self.pool.indirect_args, args);
                    draws += 1;
                    continue;
                }
                VertexSource::Cpu(Packed { rain: Some(r), .. }) => {
                    let (at, count) = r[usize::from(all)];
                    if count > 0 {
                        pass.set_vertex_buffer(0, self.cpu_vertices.slice(at..));
                        pass.draw(6 * quads.start..6 * quads.end, 0..count);
                        draws += 1;
                    }
                    continue;
                }
                VertexSource::Compact(c) if c.seen && part == ParticlePart::All => {
                    VertexSource::Pool(c.pool_fallback)
                }
                source => source,
            };
            if let VertexSource::Compact(c) = source {
                if s.kind == DrawKind::Trail {
                    pass.set_vertex_buffer(
                        0,
                        self.pool.compact_particles.slice(c.particles_offset..),
                    );
                    pass.set_vertex_buffer(1, self.pool.compact_trails.slice(c.trails_offset..));
                    pass.draw_indirect(&self.pool.indirect_args, c.indirect_offset);
                    draws += 1;
                    continue;
                }
                match s.mesh.map(&mesh) {
                    Some(Some((vertices, indices, count))) => {
                        pass.set_vertex_buffer(1, vertices);
                        pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
                        if count == c.index_count {
                            pass.set_vertex_buffer(
                                0,
                                self.pool.compact_particles.slice(c.particles_offset..),
                            );
                            pass.draw_indexed_indirect(&self.pool.indirect_args, c.indirect_offset);
                            draws += 1;
                        } else {
                            pass.set_vertex_buffer(
                                0,
                                self.pool
                                    .particles
                                    .slice(c.pool_fallback.particles_offset..),
                            );
                            for r in s.slots.iter().filter(|r| !r.is_empty()) {
                                pass.draw_indexed(0..count, 0, r.clone());
                                draws += 1;
                            }
                        }
                    }
                    Some(None) => continue,
                    None => {
                        pass.set_vertex_buffer(
                            0,
                            self.pool.compact_particles.slice(c.particles_offset..),
                        );
                        pass.draw_indirect(&self.pool.indirect_args, c.indirect_offset);
                        draws += 1;
                    }
                }
                continue;
            }

            let (buffer, trails, base_p, base_t) = match source {
                VertexSource::Cpu(_) => (&self.cpu_vertices, &self.cpu_vertices, 0u64, 0u64),
                VertexSource::Pool(ps) => (
                    &self.pool.particles,
                    &self.pool.trails,
                    ps.particles_offset,
                    ps.trails_offset,
                ),
                VertexSource::Compact(_) => unreachable!(),
            };
            let ranges = s.slots.iter().enumerate().filter(|(_, r)| !r.is_empty());
            let ranges = ranges.map(|(i, r)| match source {
                VertexSource::Cpu(p) => (p.particles[i], p.trails[i], 0..r.end - r.start),
                VertexSource::Pool(_) => (base_p, base_t, r.clone()),
                VertexSource::Compact(_) => unreachable!(),
            });
            if s.kind == DrawKind::Trail {
                for (at, trail_at, r) in ranges {
                    pass.set_vertex_buffer(0, buffer.slice(at..));
                    pass.set_vertex_buffer(1, trails.slice(trail_at..));
                    pass.draw(0..TRAIL_POINTS as u32 * 6, r);
                    draws += 1;
                }
                continue;
            }
            match s.mesh.map(&mesh) {
                Some(Some((vertices, indices, count))) => {
                    pass.set_vertex_buffer(1, vertices);
                    pass.set_index_buffer(indices, wgpu::IndexFormat::Uint32);
                    for (at, _, r) in ranges {
                        pass.set_vertex_buffer(0, buffer.slice(at..));
                        pass.draw_indexed(0..count, 0, r);
                        draws += 1;
                    }
                }
                Some(None) => continue,
                None => {
                    for (at, _, r) in ranges {
                        pass.set_vertex_buffer(0, buffer.slice(at..));
                        pass.draw(6 * quads.start..6 * quads.end, r);
                        draws += 1;
                    }
                }
            }
        }
        draws += self.effect_meshes.draw(
            pass,
            &frame.effect_meshes,
            samples,
            (&self.device, &self.draw_pl),
            group,
            texture_group(None),
            &self.effects,
            mask,
            part,
            &oit_lookup,
            &mesh,
        );
        draws
    }

    /// A copy of a system's particle slots (read back from the Mega-Pool),
    /// for tests and tools (native only).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn read(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        id: u64,
    ) -> Option<Vec<ParticleState>> {
        let state = self.systems.get(&id)?;
        let Some(g) = &state.gpu else {
            return Some(state.cpu.slots.clone());
        };
        let offset = u64::from(g.particle_base) * PARTICLE_STRIDE;
        let size = u64::from(state.max) * PARTICLE_STRIDE;
        let staging = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("particle readback"),
                size,
                usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
                mapped_at_creation: false,
            },
        );
        let mut encoder = device.create_command_encoder(&Default::default());
        encoder.copy_buffer_to_buffer(&self.pool.particles, offset, &staging, 0, size);
        queue.submit(Some(encoder.finish()));
        let slice = staging.slice(..);
        let mapped = std::sync::Arc::new(std::sync::Mutex::new(None));
        let mapped_cb = mapped.clone();
        crate::traffic::map_async(&slice, wgpu::MapMode::Read, move |res| {
            *mapped_cb.lock().unwrap_or_else(|e| e.into_inner()) = Some(res);
        });
        crate::traffic::poll(device, wgpu::PollType::wait_indefinitely()).ok()?;
        mapped
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()?
            .ok()?;
        let data = slice.get_mapped_range().ok()?;
        let slots = bytemuck::cast_slice::<u8, ParticleState>(&data).to_vec();
        drop(data);
        staging.unmap();
        Some(slots)
    }

    pub(crate) fn clear_hooked(&mut self) {
        self.hook_modules.clear();
        self.draw.retain(|k, _| k.3.hook.is_none());
        self.puff_draw.retain(|k, _| k.1.is_none());
        self.reactive.retain(|k| k.1.hook.is_none());
        self.effect_meshes.clear_hooked();
    }

    pub(crate) fn reset_scene(&mut self) {
        self.clear_hooked();
        self.reachable = (0, 0, Vec::new());
        self.effect_meshes.reset_scene();
    }
}

#[test]
fn reactive_pipeline_key_distinguishes_layouts_and_hooks() {
    let mut s = FrameSystem {
        id: 1,
        draw_entry: 0,
        fx: FxLook::MEDIUM,
        texture: None,
        depth: 1.0,
        layers: 1,
        child: None,
        slots: [0..1, 0..0],
        source: VertexSource::Cpu(Packed::default()),
        held: false,
        bound: None,
        kind: DrawKind::Billboard,
        mesh: None,
        effect: None,
        look: Look::default(),
        half_res: false,
    };
    let part = ParticlePart::Reactive {
        oit: false,
        skip_half: false,
    };
    let mut keys = std::collections::HashSet::new();
    for kind in [DrawKind::Billboard, DrawKind::Mesh, DrawKind::Trail] {
        s.kind = kind;
        for hook in [None, Some(0), Some(1)] {
            s.look.hook = hook;
            assert!(part.draws(&s));
            assert!(keys.insert(s.pipeline_key(1)));
        }
    }
}
