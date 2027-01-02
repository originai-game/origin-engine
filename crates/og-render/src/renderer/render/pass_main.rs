//! Main render pass.

use super::*;

pub(super) struct MainPlan<'f> {
    pub(super) scene: &'f RenderScene,
    pub(super) water_draws: &'f [water::WaterDraw],
    pub(super) fluid_frame: &'f Option<fluid3d::Fluid3dFrame>,
    pub(super) transmission_view: Option<(&'f wgpu::TextureView, &'f mips::MipChain)>,
    /// The water refracts a blurred copy (`WaterQuality::refraction_blur`).
    pub(super) water_blur: bool,
    pub(super) taa: bool,
    pub(super) frame_bind_group: &'f wgpu::BindGroup,
    pub(super) fx_group: &'f wgpu::BindGroup,
    pub(super) main_list: &'f DrawList,
    pub(super) batches: &'f [Batch],
    pub(super) physical_fx: Option<(&'f wgpu::BindGroup, &'f wgpu::BindGroup)>,
    pub(super) backface_fx: Option<&'f wgpu::BindGroup>,
    pub(super) skinned_visible: &'f [Batch],
    pub(super) lit_skinned: &'f [Option<&'f wgpu::RenderPipeline>],
    pub(super) terrain_indices: Option<&'f wgpu::Buffer>,
    pub(super) terrain_draws: &'f [terrain::TerrainDraw],
    pub(super) view_frustum: &'f Frustum,
    pub(super) scatter_batches: &'f scatter::ScatterBatches,
    /// Where the crowds' cards come from in this pass.
    pub(super) cards: crowd_card::CardSource<'f>,
    pub(super) grass_frame: &'f blades::GrassFrame,
    pub(super) blended_list: &'f DrawList,
    pub(super) sprite_frame: &'f sprites::SpriteFrame,
    pub(super) sprite_fx_group: &'f wgpu::BindGroup,
    pub(super) particle_group: &'f Option<wgpu::BindGroup>,
    pub(super) half_particle_group: &'f Option<wgpu::BindGroup>,
    pub(super) particle_frame: &'f particles_gpu::ParticleFrame,
    pub(super) ribbon_frame: &'f ribbons::RibbonFrame,
    pub(super) line_frame: &'f lines::LineFrame,
    pub(super) metaball_groups: &'f [wgpu::BindGroup],
    pub(super) volumetric_fog: Option<crate::volumetric::Medium>,
    /// The blended surfaces' order-independent pass (oit.rs), or `None`:
    /// sorted back to front.
    pub(super) oit: Option<oit::Oit>,
    /// How the pass marks the reactive target (post/reactive.rs).
    pub(super) reactive: crate::post::reactive::Marking,
    /// The linked lists' frame group (binding 14, the arena).
    pub(super) oit_frame_group: Option<&'f wgpu::BindGroup>,
    /// The lit image copied for the next frame's GI (`gi-write`).
    pub(super) gi_copy: bool,
    /// The light under its surfaces is spread over the screen.
    pub(super) diffusion: Option<crate::diffusion::Spread>,
}

impl Renderer {
    /// The clustered batches lit view `view` of the meshlet dispatch
    /// draws (meshlet_gpu.rs; 0: none) into a reflection's, a view's or a
    /// probe face's lit pass, whose groups 0 and 2 are bound. Returns the
    /// draws made.
    pub(super) fn draw_meshlets(
        &self,
        pass: &mut impl Encode,
        batches: &[Batch],
        view: u32,
    ) -> u32 {
        match self.rw.visibility.meshlet.as_ref() {
            Some(m) if view > 0 => m.draw(
                pass,
                batches,
                view,
                Some(self.samples),
                self.frame_features,
                |b| &self.rw.cache.materials[b.material].bind_group,
            ),
            _ => 0,
        }
    }

    pub(super) fn encode_main(&self, plan: &MainPlan<'_>, cx: &mut EncodeCx<'_, '_>) {
        let &MainPlan {
            scene,
            water_draws,
            fluid_frame,
            transmission_view,
            water_blur,
            taa,
            frame_bind_group,
            fx_group,
            main_list,
            batches,
            physical_fx,
            backface_fx: _,
            skinned_visible,
            lit_skinned,
            terrain_indices,
            terrain_draws,
            view_frustum,
            scatter_batches,
            cards,
            grass_frame,
            blended_list,
            sprite_frame,
            sprite_fx_group,
            particle_group,
            half_particle_group,
            particle_frame,
            ribbon_frame,
            line_frame,
            metaball_groups,
            volumetric_fog,
            oit,
            reactive,
            oit_frame_group,
            gi_copy,
            diffusion,
        } = plan;
        let (ctx, encoder, stats, sky_group) =
            (cx.ctx, &mut *cx.encoder, &mut *cx.stats, cx.sky_group);
        // The background is drawn in the sky's place, a colour too: it is
        // held in the frame's pre-exposure, which only the shaders know.
        let clear = wgpu::Color::BLACK;
        let hdr = self.graph.view(GraphTarget::Hdr);
        let msaa = self.samples > 1;
        let shared_depth = post::shares_prepass_depth(
            self.graph.order().contains(&FramePass::Prepass),
            self.samples,
        );
        let load_depth = shared_depth
            || ctx.terrain_depth(
                encoder,
                self.graph.view(GraphTarget::Depth),
                frame_bind_group,
                view_frustum,
                (false, None),
                &mut stats.draw_calls,
            );
        // With water, a 3D fluid or transmissive materials, the pass splits
        // after the sky so they can refract the opaque scene (transmissive
        // ones later where more of it is still to come); distortion
        // particles split after transparents so heat haze refracts water,
        // volumetric fog, OIT smoke and strips too.
        let water_copy = !water_draws.is_empty() || fluid_frame.is_some();
        let overlays = self.world.water.get().filter(|x| x.has_over(water_draws));
        // What refracts the scene sees the water or fluid in it, the air and
        // the fog over it and its falls too, so its copy waits for them; the
        // water refracts one without itself.
        let glass_waits = (water_copy || volumetric_fog.is_some())
            && post_resources::refracts(batches, blended_list, skinned_visible);
        let split = water_copy || (transmission_view.is_some() && !glass_waits);
        let distort = particle_frame.distortion;
        // Part of the scene keeps its authored colour: what is composited
        // over it brings its own share of the tone curve.
        let authored = self.has_plate(scene) || self.authored_environment(scene);
        let share = self.oit_share(scene);
        let fog_depth = self.graph.try_view(GraphTarget::FogDepth);
        let resolve_depth = |encoder: &mut crate::Encoder, target: &wgpu::TextureView| {
            self.view_depth
                .get_or_init(|| water::UnderDepth::new(&self.device, &self.shared.frame_layout))
                .encode(
                    &self.device,
                    encoder,
                    frame_bind_group,
                    self.graph.view(GraphTarget::Depth),
                    self.samples,
                    target,
                );
        };
        let copy_scene = |encoder: &mut crate::Encoder, target: GraphTarget| {
            if let Some(copy) = self.graph.try_view(target) {
                encoder.copy_texture_to_texture(
                    hdr.texture().as_image_copy(),
                    copy.texture().as_image_copy(),
                    wgpu::Extent3d {
                        width: self.width,
                        height: self.height,
                        depth_or_array_layers: 1,
                    },
                );
            }
        };
        // Each part of the pass stores what a later part loads again: the
        // part before the water's copy, volumetric apply, OIT, or distortion
        // (`keep`). The parts after the opaque surfaces carry the reactive
        // target beside the HDR one when the frame attaches it (`marked`,
        // post/reactive.rs): cleared by the first such part, loaded by the
        // others.
        let reactive_view = self.graph.try_view(GraphTarget::Reactive);
        let reactive_written = std::cell::Cell::new(false);
        let main_pass_splits = std::cell::Cell::new(0u16);
        let begin = |encoder: &mut crate::Encoder,
                     first: bool,
                     keep: bool,
                     label: &'static str,
                     config: MainTargetConfig| {
            main_pass_splits.set(main_pass_splits.get().saturating_add(1));
            let marked = reactive_view.filter(|_| config.is_reactive()).map(|view| {
                let load = if reactive_written.replace(true) {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                };
                wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load,
                        store: wgpu::StoreOp::Store,
                    },
                }
            });
            let with_reactive = marked.is_some();
            let (view, resolve_target, store) = if msaa {
                (
                    self.graph.view(GraphTarget::HdrMsaa),
                    Some(hdr),
                    if keep {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                )
            } else {
                (hdr, None, wgpu::StoreOp::Store)
            };
            let attachments = [
                Some(wgpu::RenderPassColorAttachment {
                    view,
                    depth_slice: None,
                    resolve_target,
                    ops: wgpu::Operations {
                        load: if first {
                            wgpu::LoadOp::Clear(clear)
                        } else {
                            wgpu::LoadOp::Load
                        },
                        store,
                    },
                }),
                marked,
            ];
            encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &attachments[..1 + usize::from(with_reactive)],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: self.graph.view(GraphTarget::Depth),
                        depth_ops: Some(wgpu::Operations {
                            // The prepass's depth, when it is this pass's
                            // (post::shares_prepass_depth).
                            load: if first && !load_depth {
                                wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR)
                            } else {
                                wgpu::LoadOp::Load
                            },
                            // TAA and T2x reproject through the depth.
                            store: if taa
                                || keep
                                || (!self.graph.order().contains(&FramePass::Prepass)
                                    && self.graph.order().contains(&FramePass::Meter))
                            {
                                wgpu::StoreOp::Store
                            } else {
                                wgpu::StoreOp::Discard
                            },
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                })
                .forget_lifetime()
        };
        // Particles and instanced effect meshes, far systems first.
        // `marked`: in a part with the reactive target.
        let particles = |pass: &mut wgpu::RenderPass,
                         part: particles_gpu::ParticlePart,
                         oit_mode: Option<oit::Oit>,
                         group_override: Option<&wgpu::BindGroup>,
                         marked: bool| {
            let Some(group) = group_override.or(particle_group.as_ref()) else {
                return 0;
            };
            let groups = &self.rw.cache.sprite_groups;
            let white = &self.sprite.white_sprite_group;
            self.particles.gpu.draw(
                pass,
                particle_frame,
                if marked {
                    reactive.samples(self.samples)
                } else {
                    self.samples
                },
                group,
                scene.frame.camera_layers,
                true,
                Some(view_frustum),
                part,
                |src| oit_mode.and_then(|m| self.oit_pipeline(src, m, self.frame_features)),
                |t: Option<TextureHandle>| match t {
                    None => white,
                    Some(t) => groups[t.index()].as_ref().expect("made before the pass"),
                },
                |m: crate::MeshHandle| {
                    self.rw
                        .cache
                        .meshes
                        .get(m.index())
                        .filter(|g| g.full)
                        .map(|g| (g.vertex_slice(false), g.index_slice(), g.index_count))
                },
            )
        };
        // Half-resolution soft billboard clouds/smoke/fireballs render into
        // `fx.half` against the 2x2 downsampled linear depth (`fx.half_depth`)
        // before the main HDR pass opens, so bilateral compositing adds zero
        // extra full-resolution HDR/MSAA render pass splits.
        let half_ready =
            if let (Some(half_group), Some(full_depth), Some(half_depth), Some(half_view)) = (
                half_particle_group,
                self.graph.try_view(GraphTarget::LinDepth),
                self.graph.try_view(GraphTarget::FxHalfDepth),
                self.graph.try_view(GraphTarget::FxHalf),
            ) {
                let down = self.particles.gpu.half_res.encode_downsample(
                    &self.device,
                    encoder,
                    full_depth,
                    half_depth,
                );
                stats.draw_calls += down;
                if down > 0 {
                    let mut half_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("fx half particles"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: half_view,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                // Premultiplied radiance (0,0,0) and remaining
                                // background transmittance (1.0).
                                load: wgpu::LoadOp::Clear(wgpu::Color {
                                    r: 0.0,
                                    g: 0.0,
                                    b: 0.0,
                                    a: 1.0,
                                }),
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    half_pass.set_bind_group(0, frame_bind_group, &[]);
                    stats.draw_calls += particles(
                        &mut half_pass,
                        particles_gpu::ParticlePart::Half,
                        None,
                        Some(half_group),
                        false,
                    );
                    true
                } else {
                    false
                }
            } else {
                false
            };
        // The target for clouds depends on the actual water and fluid draws,
        // and in fluid-only scenes on which effects attach the reactive target.
        let reactive_attached = reactive_view.is_some() && reactive.attached();
        let attached = reactive_attached
            && (oit.is_some()
                || half_ready
                || particle_frame.has_draws()
                || !ribbon_frame.runs.is_empty()
                || self.has_reactive_sprite_runs(&sprite_frame.runs)
                || !sprite_frame.billboards.is_empty()
                || !sprite_frame.billboard_shadows.is_empty());
        let post_split_reactive =
            reactive_attached && (!water_draws.is_empty() || overlays.is_some() || attached);
        let clouds_view = self.graph.try_view(GraphTarget::Clouds);
        let has_clouds_low = clouds_view.is_some();
        let composite = clouds_view
            .zip(self.graph.try_view(GraphTarget::LinDepth))
            .map(|(clouds, depth)| {
                use crate::deferred::Start;
                let over = &self.sky.clouds_low.over_opaque;
                let pipeline = if water_copy && post_split_reactive {
                    over.extra()
                } else {
                    over.cell()
                };
                pipeline.start();
                (clouds, depth, pipeline)
            });
        // The surfaces light spreads under are drawn after the others.
        let parted =
            diffusion.map(|_| self.part_diffused(batches, main_list, skinned_visible, lit_skinned));
        let (whole_list, whole_skinned) = parted.as_ref().map_or((main_list, lit_skinned), |p| {
            (&p.whole, p.whole_skinned.as_slice())
        });
        // A serial frame (`set_gpu_serial`) draws each class of draw in a
        // render pass of its own, each waited for, so the perf record
        // reads the main pass's cost by what it draws (`"main: scatter"`,
        // timing.rs `split_queries`). Every pass loads and stores what
        // the one before it left: the image is the same.
        let serial = super::settings::gpu_serial(self.temporal.frame_index);
        let has_prepass = self.graph.order().contains(&FramePass::Prepass);
        let air = self.graph.order().contains(&FramePass::Aerial);
        let need_fog_resolve = fog_depth.is_some()
            && ((!has_prepass && volumetric_fog.is_some())
                || (fluid_frame.is_some() && ((air && water_copy) || volumetric_fog.is_some())));
        let keep_opaque =
            serial || split || glass_waits || need_fog_resolve || oit.is_some() || distort;
        let joins = self.joins();
        // The objects' seams with the ground (terrain/seam.rs), from what the
        // prepass left.
        let seams = (self.world.terrain.get())
            .filter(|t| t.seams && has_prepass)
            .inspect(|t| {
                t.bind_seams(
                    &self.device,
                    &self.lights.frame_buffer,
                    terrain_draws,
                    self.seam_targets(),
                );
            });
        // The cards take the surface the prepass found (scatter draw.rs).
        let has_scatter_cards = !scatter_batches.scatters.is_empty()
            || !scatter_batches.impostors.is_empty()
            || !scatter_batches.cards.is_empty();
        let card_depth = (shared_depth && has_scatter_cards)
            .then(|| self.graph.try_view(GraphTarget::LinDepth))
            .flatten()
            .and_then(|v| {
                self.world
                    .scatter
                    .get()
                    .and_then(|x| x.card_depth_group(&self.device, v))
            });
        // D3D12 has no resource state for a texture read both as storage, as
        // the cards read the view depth, and sampled, as the seams, the air,
        // the clouds, the fog and the effects do, and wgpu holds a pass's
        // textures in one state: those that follow the cards in their pass
        // draw in one of their own. Over water they already do.
        let depth_sampled = seams.is_some()
            || (!water_copy
                && (air
                    || composite.is_some()
                    || volumetric_fog.is_some()
                    || half_ready
                    || particle_frame.has_draws()
                    || !ribbon_frame.runs.is_empty()));
        let split_card_depth =
            depth_sampled && card_depth.is_some() && self.info.backend == wgpu::Backend::Dx12;
        let mut target_config = MainTargetConfig::HdrOnly {
            samples: self.samples,
        };
        let mut pass = begin(
            encoder,
            true,
            split_card_depth || diffusion.is_some() || joins.is_some() || keep_opaque,
            if serial { "main: opaque" } else { "main" },
            target_config,
        );
        pass.set_bind_group(0, frame_bind_group, &[]);
        pass.set_bind_group(2, fx_group, &[]);
        macro_rules! part {
            ($label:literal) => {
                if serial {
                    drop(pass);
                    self.serial_cut(encoder);
                    pass = begin(encoder, false, true, $label, target_config);
                    pass.set_bind_group(0, frame_bind_group, &[]);
                    pass.set_bind_group(2, fx_group, &[]);
                }
            };
        }
        // The opaque parts below draw the same commands frame after frame
        // while the scene stands still (GPU culling's counts are read by
        // the GPU), so each plays from its render bundle (gpu/bundle.rs).
        // A bundle starts with nothing bound: each part binds the pass's
        // groups 0 and 2 itself.
        let target = Target::of(
            &[Some(if msaa {
                self.graph.view(GraphTarget::HdrMsaa)
            } else {
                hdr
            })],
            Some((self.graph.view(GraphTarget::Depth), false)),
        );
        macro_rules! bundled {
            ($part:literal, |$d:ident| $draw:expr) => {{
                if !self.rw.bundles.supported() {
                    let $d = &mut pass;
                    $d.set_bind_group(0, frame_bind_group, &[]);
                    $d.set_bind_group(2, fx_group, &[]);
                    let out = $draw;
                    crate::gpu::bundle::Played::Direct.count(stats);
                    out
                } else {
                    let (out, played) = self.rw.bundles.play(
                        &self.device,
                        &mut pass,
                        ($part, 0),
                        &target,
                        self.temporal.frame_index,
                        |$d| {
                            $d.set_bind_group(0, frame_bind_group, &[]);
                            $d.set_bind_group(2, fx_group, &[]);
                            $draw
                        },
                    );
                    played.count(stats);
                    out
                }
            }};
        }
        let submissions = bundled!("main: instances", |d| ctx.draw_opaque(
            d,
            whole_list,
            shared_depth,
            false,
            physical_fx,
            fx_group,
        ));
        stats.draw_calls += submissions;
        stats.instance_draws += submissions;
        // The clustered batches (meshlet_gpu.rs), each one draw of its
        // visible clusters.
        if let Some(m) = self
            .rw
            .visibility
            .meshlet
            .as_ref()
            .filter(|m| !m.frame.is_empty())
        {
            part!("main: meshlets");
            let n = bundled!("main: meshlets", |d| {
                let n = m.draw(
                    d,
                    batches,
                    0,
                    Some(self.samples),
                    self.camera_features(),
                    |b| &self.rw.cache.materials[b.material].bind_group,
                );
                // The visibility buffer's pixels of each soft batch.
                n + m.draw_resolve(d, batches, false, self.camera_features(), |b| {
                    &self.rw.cache.materials[b.material].bind_group
                })
            });
            stats.draw_calls += n;
            stats.meshlet_draws += n;
        }
        if !skinned_visible.is_empty() {
            part!("main: skinned");
            let n = bundled!("main: skinned", |d| ctx.draw_skinned(
                d,
                skinned_visible,
                false,
                1,
                3,
                whole_skinned,
                physical_fx,
                main_list.indirect,
            ));
            stats.draw_calls += n;
            stats.skinned_draws += n;
        }
        if self.world.mesh_snow.active() {
            part!("main: mesh snow");
            bundled!("main: mesh snow", |d| self
                .world
                .mesh_snow
                .draw(d, mesh_snow::Draw::Lit));
            stats.draw_calls += 1;
        }
        if let Some(indices) = terrain_indices
            && let Some(t) = self.world.terrain.get()
        {
            part!("main: terrain");
            let (n, tris) = bundled!("main: terrain", |d| {
                d.set_bind_group(3, self.world.terrain_fx.group(true), &[]);
                terrain::draw_levels(
                    d,
                    terrain_draws,
                    t.passes(),
                    indices,
                    terrain::TerrainPass::Lit,
                    view_frustum,
                )
            });
            stats.draw_calls += n;
            stats.terrain_draws += n;
            stats.terrain_triangles += tris;
            stats.triangles += tris;
        }
        if has_scatter_cards && let Some(x) = self.world.scatter.get() {
            part!("main: scatter");
            let (n, copies) = bundled!("main: scatter", |d| x.draw(
                d,
                scatter::ScatterPass::Lit,
                scatter_batches,
                |m| ctx.scatter_material(m),
                |m| ctx.scatter_mesh(m),
                |c, r| view_frustum.intersects_sphere(c, r),
                Some(fx_group),
                scatter::ScatterView::Camera,
                shared_depth,
                card_depth.as_ref(),
                cards,
            ));
            stats.draw_calls += n;
            stats.scatter_draws += n;
            stats.scatter_copies += copies;
        }
        if !scene.world.grass.is_empty()
            && let Some(x) = self.world.grass.get()
        {
            part!("main: grass");
            let n = bundled!("main: grass", |d| x.draw(
                d,
                if shared_depth {
                    blades::GrassPass::LitOver
                } else {
                    blades::GrassPass::Lit
                },
                grass_frame,
                Some(fx_group),
                f32::INFINITY,
            ));
            stats.draw_calls += n;
            stats.grass_draws += n;
        }
        // The surfaces that scatter, lit once: what does not spread onto the
        // scene, the light under them onto an image, blurred and added back
        // before the sky and the air come over them.
        if let (Some(spread), Some(parts), Some(blurs)) = (&diffusion, &parted, &self.lit.diffusion)
        {
            drop(pass);
            if serial {
                self.serial_cut(encoder);
            }
            let mut lit = self.begin_diffused(encoder);
            lit.set_bind_group(0, frame_bind_group, &[]);
            lit.set_bind_group(2, fx_group, &[]);
            let n = ctx.draw_opaque(
                &mut lit,
                &parts.spread,
                shared_depth,
                true,
                physical_fx,
                fx_group,
            );
            stats.instance_draws += n;
            let skinned = ctx.draw_skinned(
                &mut lit,
                skinned_visible,
                false,
                1,
                3,
                &parts.spread_skinned,
                physical_fx,
                main_list.indirect,
            );
            stats.skinned_draws += skinned;
            drop(lit);
            if serial {
                self.serial_cut(encoder);
            }
            let images = self.diffusion_images();
            stats.draw_calls += n + skinned;
            stats.draw_calls += blurs.encode(&self.device, encoder, &images, spread);
            if serial {
                self.serial_cut(encoder);
            }
            pass = begin(
                encoder,
                false,
                joins.is_some() || keep_opaque,
                "main (after diffusion)",
                target_config,
            );
            let whole = (self.width, self.height);
            stats.draw_calls += blurs.add(&self.device, &mut pass, &images, spread, whole);
        }
        if split_card_depth {
            drop(pass);
            pass = begin(
                encoder,
                false,
                joins.is_some() || keep_opaque,
                "main (after cards)",
                target_config,
            );
        }
        // What follows draws on the pass's groups 0 and 2, which a bundle
        // leaves unbound.
        pass.set_bind_group(0, frame_bind_group, &[]);
        pass.set_bind_group(2, fx_group, &[]);
        if let Some(t) = seams {
            part!("main: seams");
            pass.set_bind_group(3, self.world.terrain_fx.group(true), &[]);
            stats.draw_calls += t.draw_seams(&mut pass, terrain_draws);
            pass.set_bind_group(2, fx_group, &[]);
        }
        // The objects' joints with each other (shading/joins.rs), over a copy
        // of all the opaque surfaces.
        if let Some(joins) = joins {
            drop(pass);
            if serial {
                self.serial_cut(encoder);
            }
            joins.bind(&self.device, self.join_images());
            copy_scene(encoder, GraphTarget::JoinCopy);
            pass = begin(encoder, false, keep_opaque, "main: joins", target_config);
            stats.draw_calls += joins.draw(&mut pass);
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(2, fx_group, &[]);
        }
        // A grounded ground that takes shadows (ground_heights.rs): its own
        // pipeline, the cloud pass's clouds and its openness as group 2.
        let ground = ground_heights::wanted(scene)
            .then(|| {
                let clouds = clouds_view.unwrap_or(&self.post.black);
                self.sky.ground.group(&self.device, clouds)
            })
            .flatten();
        let use_ground = matches!(scene.lighting.background(), Background::Sky) && ground.is_some();
        let sky = match scene.lighting.background() {
            Background::Sky if use_ground => self.sky.ground.pipeline.get(),
            _ if has_clouds_low => self.sky_under_clouds(),
            Background::Sky | Background::Color(_) => self.sky.sky_pipeline.get(),
            Background::Procedural => self.sky.sky_look_pipeline.get(),
        }
        .filter(|_| !scene.frame.plate.is_some_and(|p| p.active()));
        part!("main: sky");
        // A camera or flow's under-scene plate in the sky's place: the cover
        // sets every pixel's HDR alpha to 1, then the plate, at the far plane,
        // writes 0 where nothing covers it (plate.wgsl `fs_plate`), so
        // the sprites after it draw no cover of their own
        // (`frame_draw_sprites`).
        if let Some(group) = self.plate_group(scene)
            && let (Some(cover), Some(plate)) = (
                self.sprite.sprite_cover_pipeline.get(),
                self.sprite.plate_pipeline.get(),
            )
        {
            pass.set_pipeline(cover);
            pass.draw(0..3, 0..1);
            pass.set_pipeline(plate);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
            stats.draw_calls += 2;
        }
        let draw_clouds_over_opaque = |pass: &mut wgpu::RenderPass| -> u32 {
            let Some((clouds, depth_view, pipeline)) = composite else {
                return 0;
            };
            let clouds_depth = self.graph.view(GraphTarget::CloudsDepth);
            let Some(pipeline) = pipeline.get() else {
                return 0;
            };
            let mut cache = self.sky.clouds_low.over_opaque_cache.borrow_mut();
            let group = cache.get_or_insert_with(
                (clouds.clone(), depth_view.clone(), clouds_depth.clone()),
                || {
                    self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                        label: Some("clouds over opaque"),
                        layout: &self.sky.clouds_low.over_opaque_layout,
                        entries: &[
                            wgpu::BindGroupEntry {
                                binding: 0,
                                resource: wgpu::BindingResource::TextureView(clouds),
                            },
                            wgpu::BindGroupEntry {
                                binding: 1,
                                resource: wgpu::BindingResource::TextureView(depth_view),
                            },
                            wgpu::BindGroupEntry {
                                binding: 7,
                                resource: wgpu::BindingResource::TextureView(clouds_depth),
                            },
                        ],
                    })
                },
            );
            pass.set_pipeline(pipeline);
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(2, group, &[]);
            pass.draw(0..3, 0..1);
            pass.set_bind_group(2, fx_group, &[]);
            1
        };
        if let Some(sky) = sky {
            pass.set_pipeline(sky);
            pass.set_bind_group(1, sky_group, &[]);
            if use_ground && let Some(ground) = &ground {
                pass.set_bind_group(2, ground, &[]);
            } else if let Some(clouds) = clouds_view {
                let mut cache = self.sky.clouds_low.sky_cache.borrow_mut();
                let group = cache.get_or_insert_with(clouds.clone(), || {
                    bind_group(
                        &self.device,
                        "clouds low",
                        &self.sky.clouds_low.layout,
                        &[wgpu::BindingResource::TextureView(clouds)],
                    )
                });
                pass.set_bind_group(2, group, &[]);
            }
            pass.draw(0..3, 0..1);
            if has_clouds_low || use_ground {
                // The effects' back for what follows.
                pass.set_bind_group(2, fx_group, &[]);
            }
            stats.draw_calls += 1;
        }
        // The physical sky's air (aerial.rs) and the fog over the opaque
        // surfaces by their depth, before the clouds in front of them (which
        // bring their own air) and the lit fog.
        let draw_air =
            |pass: &mut wgpu::RenderPass, depth: &wgpu::TextureView, marked: bool| -> u32 {
                let n = self
                    .aerial
                    .draw_apply(&self.device, pass, frame_bind_group, depth, marked);
                pass.set_bind_group(0, frame_bind_group, &[]);
                pass.set_bind_group(2, fx_group, &[]);
                n
            };
        if air && !water_copy {
            stats.draw_calls += draw_air(&mut pass, self.graph.view(GraphTarget::LinDepth), false);
        }
        // Without water, composite depth-aware clouds over opaque terrain/meshes
        // before any transmission copy so glass canopies refract the cloud sea.
        if !water_copy && has_clouds_low {
            stats.draw_calls += draw_clouds_over_opaque(&mut pass);
        }
        let diagnostic = scene.frame.debug != DebugView::None;
        // The order-independent passes up to their resolve. `behind`: what
        // stands behind the surfaces that refract the scene, before it is
        // copied for them (oit_arena.wgsl), drawn in their pixels alone.
        let encode_oit = |encoder: &mut crate::Encoder,
                          mode: oit::Oit,
                          behind: Option<([u32; 4], f32)>|
         -> u32 {
            let mut draws = 0;
            // The blended surfaces in any order into the weighted
            // targets (and the arena's nodes or front layer), against
            // the depth.
            let arena = self.oit.arena.as_ref().filter(|_| mode.arena());
            // Automatic wgpu-flash raster storage barrier emission driven
            // by RenderGraph's synthesized `BarrierOp::RasterStorageBuffer`
            // + debug/`graph-validate` panic guard (replaces manual
            // `transition_resources` closures).
            let empty_barriers = crate::graph::PassBarriers::default();
            let main_barriers = self
                .graph
                .barriers_for(FramePass::Main)
                .unwrap_or(&empty_barriers);
            let mut barrier_guard = crate::graph::BarrierGuard::new("main (oit)", main_barriers);
            let emit_oit_barriers =
                |encoder: &mut crate::Encoder, guard: &mut crate::graph::BarrierGuard| {
                    guard.reset_emitted();
                    if arena.is_some() {
                        guard.emit_all(encoder, main_barriers, |buf| match buf {
                            crate::graph::GraphBuffer::OitArena => arena.map(|a| &a.buffer),
                            _ => None,
                        });
                        guard.verify_raster_storage_write(crate::graph::GraphBuffer::OitArena);
                    }
                };
            let within = |pass: &mut wgpu::RenderPass| {
                if let Some(([x, y, w, h], _)) = behind {
                    pass.set_scissor_rect(x, y, w, h);
                }
            };
            let frame_group = match (mode.arena(), oit_frame_group) {
                (true, Some(g)) => g,
                _ => frame_bind_group,
            };
            let depth = || {
                Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.graph.view(GraphTarget::Depth),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: wgpu::StoreOp::Store,
                    }),
                    stencil_ops: None,
                })
            };
            if let Some(a) = arena {
                if let Some((_, near)) = behind {
                    a.part(encoder, oit::GlassPart::Mark);
                    emit_oit_barriers(encoder, &mut barrier_guard);
                    let mut glass_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("main (oit glass)"),
                        color_attachments: &[],
                        depth_stencil_attachment: depth(),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    within(&mut glass_pass);
                    glass_pass.set_bind_group(0, frame_group, &[]);
                    glass_pass.set_bind_group(2, fx_group, &[]);
                    draws += ctx.draw_oit_part(&mut glass_pass, BlendedPart::Glass);
                    drop(glass_pass);
                    a.part(encoder, oit::GlassPart::Behind);
                    a.stand_behind(&self.queue, encoder, &self.particles.gpu.view_buffer, near);
                } else if a.glass() && ctx.glass_reach().is_some() {
                    a.part(encoder, oit::GlassPart::Before);
                } else {
                    a.clear(encoder);
                }
            }
            // The weighted mode's front layer: each pixel's nearest
            // fragment marked in the arena first (no colour), which
            // the OIT pass then keeps exact (oit_arena.wgsl). None behind
            // glass, which bends and blurs what it shows: the pass costs as
            // much there as the light does.
            if mode == oit::Oit::Front && behind.is_none() {
                let mark = oit::Oit::Mark;
                emit_oit_barriers(encoder, &mut barrier_guard);
                let mut mark_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("main (oit front)"),
                    color_attachments: &[],
                    depth_stencil_attachment: depth(),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                within(&mut mark_pass);
                mark_pass.set_bind_group(0, frame_group, &[]);
                mark_pass.set_bind_group(2, fx_group, &[]);
                draws += ctx.draw_oit_part(&mut mark_pass, BlendedPart::Oit(mark));
                draws += particles(
                    &mut mark_pass,
                    particles_gpu::ParticlePart::Oit,
                    Some(mark),
                    None,
                    false,
                );
                draws += self.frame_draw_strips(
                    &mut mark_pass,
                    &ribbon_frame.runs,
                    diagnostic,
                    StripPart::Oit(mark),
                    false,
                );
            }
            let target = |name, clear: f64| {
                Some(wgpu::RenderPassColorAttachment {
                    view: self.graph.view(name),
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear,
                            g: clear,
                            b: clear,
                            a: clear,
                        }),
                        // Read by the resolve (and TAA), never
                        // resolved: each sample's own sums.
                        store: wgpu::StoreOp::Store,
                    },
                })
            };
            emit_oit_barriers(encoder, &mut barrier_guard);
            let mut oit_pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(if behind.is_some() {
                    "main: behind glass"
                } else {
                    "main (oit)"
                }),
                color_attachments: &[
                    target(GraphTarget::OitAccum, 0.0),
                    target(GraphTarget::OitReveal, 1.0),
                    target(GraphTarget::OitFront, 0.0),
                    target(GraphTarget::OitEmit, 0.0),
                ],
                depth_stencil_attachment: depth(),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            within(&mut oit_pass);
            oit_pass.set_bind_group(0, frame_group, &[]);
            oit_pass.set_bind_group(2, fx_group, &[]);
            draws += ctx.draw_oit_part(&mut oit_pass, BlendedPart::Oit(mode));
            draws += particles(
                &mut oit_pass,
                particles_gpu::ParticlePart::Oit,
                Some(mode),
                None,
                false,
            );
            draws += self.frame_draw_strips(
                &mut oit_pass,
                &ribbon_frame.runs,
                diagnostic,
                StripPart::Oit(mode),
                false,
            );
            drop(oit_pass);
            if let (Some(a), Some(_)) = (arena, behind) {
                a.stand_anywhere(encoder, &self.particles.gpu.view_buffer);
            }
            draws
        };
        let copy_refracted = |encoder: &mut crate::Encoder| {
            if let Some((view, chain)) = transmission_view {
                encoder.copy_texture_to_texture(
                    hdr.texture().as_image_copy(),
                    view.texture().as_image_copy(),
                    wgpu::Extent3d {
                        width: self.width,
                        height: self.height,
                        depth_or_array_layers: 1,
                    },
                );
                self.mips.record_chain(encoder, chain);
            }
        };
        // What the surfaces that refract the scene see: all of it but what
        // the order-independent passes draw, then of that what stands
        // behind them.
        let copy_for_glass = |encoder: &mut crate::Encoder, stats: &mut FrameStats| {
            if let Some(mode) = oit.filter(|m| m.arena())
                && self.oit.arena.as_ref().is_some_and(oit::Arena::glass)
                && let Some((rect, near)) = ctx.glass_reach()
            {
                stats.draw_calls += encode_oit(encoder, mode, Some((rect, near)));
                let config = if attached {
                    MainTargetConfig::HdrWithReactive { samples: 1 }
                } else {
                    MainTargetConfig::HdrOnly {
                        samples: self.samples,
                    }
                };
                let marked = config.is_reactive();
                if mode == oit::Oit::List {
                    let reactive = reactive_view
                        .filter(|_| marked)
                        .map(|view| (view, !reactive_written.replace(true)));
                    stats.draw_calls +=
                        self.encode_oit_resolve(encoder, mode, reactive, Some(rect), share);
                    if msaa {
                        // Resolves the samples the copy below reads.
                        drop(begin(encoder, false, true, "main (behind glass)", config));
                    }
                } else {
                    let mut pass = begin(encoder, false, true, "main (behind glass)", config);
                    let [x, y, w, h] = rect;
                    pass.set_scissor_rect(x, y, w, h);
                    stats.draw_calls += self.draw_oit_resolve(&mut pass, mode, marked, share);
                }
            }
            copy_refracted(encoder);
        };
        // The part the pass is currently in carries the reactive target at slot 1
        // (`MainTargetConfig::HdrWithReactive`).
        let mut marked = false;
        let mut fog_depth_resolved = false;
        if split {
            drop(pass);
            if !glass_waits && transmission_view.is_some() {
                self.encode_transmission_surfaces(plan, ctx, encoder, stats);
            }
            if water_copy {
                copy_scene(encoder, GraphTarget::SceneCopy);
                if water_blur {
                    copy_refracted(encoder);
                }
            } else {
                copy_for_glass(encoder, stats);
            }
            // Without the water's prepass, the view depth under the water
            // from the depth drawn so far (systems/water/under_depth.rs).
            if !water_draws.is_empty()
                && !self.graph.order().contains(&FramePass::WaterPrepass)
                && let Some(target) = self.graph.try_view(GraphTarget::UnderDepth)
            {
                resolve_depth(encoder, target);
                stats.draw_calls += 1;
            }
            if serial {
                self.serial_cut(encoder);
            }
            // Coalesce water, 3D fluids, aerial, clouds-over-opaque, volumetric
            // fog, water overlays and effects under one continuous
            // `MainTargetConfig::HdrWithReactive` pass whenever reactive is
            // attached: non-reactive pipelines bind slot 1 with
            // `ColorWrites::EMPTY`, eliminating TBDR store/load round-trips.
            target_config = if post_split_reactive {
                MainTargetConfig::HdrWithReactive { samples: 1 }
            } else {
                MainTargetConfig::HdrOnly {
                    samples: self.samples,
                }
            };
            marked = target_config.is_reactive();
            let keep = serial
                || glass_waits
                || need_fog_resolve
                || oit.is_some()
                || distort
                || (reactive_attached && !marked);
            let over_water =
                fluid_frame.is_some() && self.graph.try_view(GraphTarget::WaterCopy).is_some();
            pass = begin(
                encoder,
                false,
                keep || over_water,
                if serial || !water_draws.is_empty() {
                    "main: water"
                } else {
                    "main (after water)"
                },
                target_config,
            );
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(2, fx_group, &[]);
            // Each body and the fluids, group 0 the frame's.
            stats.draw_calls += self.world.water.get().map_or(Default::default(), |x| {
                let gathered = self.graph.order().contains(&FramePass::WaterLight);
                x.draw(
                    &mut pass,
                    water_draws,
                    self.frame_features,
                    marked,
                    gathered,
                )
            });
            // A fluid over a body of water is seen through onto its surface.
            // Refracting the copy the water itself refracted, it would show
            // the bed there: a hole in the water, cut to its outline. The
            // curtains, drawn after it, keep the copy without the water.
            if over_water {
                drop(pass);
                copy_scene(encoder, GraphTarget::WaterCopy);
                pass = begin(encoder, false, keep, "main (fluid)", target_config);
                pass.set_bind_group(0, frame_bind_group, &[]);
                pass.set_bind_group(2, fx_group, &[]);
            }
            if let Some(f) = fluid_frame {
                stats.draw_calls += self
                    .world
                    .fluid3d
                    .get()
                    .map_or(Default::default(), |x| x.draw(&mut pass, f, marked));
            }
            // The air over the opaque surfaces and the water's, by the view
            // depth (which holds the water's surfaces): the scene copy the
            // water refracted holds none of it. Only when `water_copy` deferred
            // air past the scene copy (otherwise it already ran before the split).
            if air && water_copy {
                let depth = if fluid_frame.is_some()
                    && let Some(depth) = fog_depth
                {
                    drop(pass);
                    resolve_depth(encoder, depth);
                    stats.draw_calls += 1;
                    fog_depth_resolved = true;
                    let keep_after = serial
                        || glass_waits
                        || oit.is_some()
                        || distort
                        || (reactive_attached && !marked);
                    pass = begin(encoder, false, keep_after, "main (air)", target_config);
                    depth
                } else {
                    self.graph.view(GraphTarget::LinDepth)
                };
                stats.draw_calls += draw_air(&mut pass, depth, marked);
            }
            // With water, the depth-aware clouds over the opaque surfaces and
            // the water's (so what the water refracts stays clear).
            if water_copy && has_clouds_low {
                stats.draw_calls += draw_clouds_over_opaque(&mut pass);
            }
        }
        // Forward volumetric fog: when 3D froxels are active, apply the volume
        // to opaque surfaces, sky and water/fluids directly inside the open
        // Main pass (keeping `HdrWithReactive` open without spilling tiles).
        if volumetric_fog.is_some() {
            let depth = if (!has_prepass || fluid_frame.is_some())
                && let Some(depth) = fog_depth
            {
                if !fog_depth_resolved {
                    drop(pass);
                    resolve_depth(encoder, depth);
                    stats.draw_calls += 1;
                    let keep_after = serial
                        || glass_waits
                        || oit.is_some()
                        || distort
                        || (reactive_attached && !marked);
                    pass = begin(encoder, false, keep_after, "main (fog)", target_config);
                }
                depth
            } else {
                self.graph.view(GraphTarget::LinDepth)
            };
            self.volumetric
                .draw_apply(&self.device, &mut pass, frame_bind_group, depth, marked);
            stats.draw_calls += 1;
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(2, fx_group, &[]);
        }
        let composite_half_res = |pass: &mut wgpu::RenderPass, marked: bool| {
            let (Some(full_depth), Some(half_view), Some(half_depth)) = (
                self.graph.try_view(GraphTarget::LinDepth),
                self.graph.try_view(GraphTarget::FxHalf),
                self.graph.try_view(GraphTarget::FxHalfDepth),
            ) else {
                return 0;
            };
            let half_res = &self.particles.gpu.half_res;
            let mut draws = half_res.composite(
                &self.device,
                pass,
                full_depth,
                half_view,
                half_depth,
                marked,
            );
            if authored && draws > 0 {
                draws += half_res.draw_share(pass, marked);
            }
            draws
        };
        if let Some(water) = overlays {
            if reactive_attached && !marked {
                drop(pass);
                target_config = MainTargetConfig::HdrWithReactive { samples: 1 };
                marked = true;
                let has_lit_blended = !blended_list.ranges.is_empty()
                    || skinned_visible.iter().any(|b| b.transparent);
                let keep_over = serial || oit.is_some() || distort || has_lit_blended;
                pass = begin(
                    encoder,
                    false,
                    keep_over,
                    "main: water overlays",
                    target_config,
                );
                pass.set_bind_group(0, frame_bind_group, &[]);
                pass.set_bind_group(2, fx_group, &[]);
            }
            stats.draw_calls += water.draw_over(&mut pass, water_draws, marked);
        }
        if glass_waits {
            drop(pass);
            self.encode_transmission_surfaces(plan, ctx, encoder, stats);
            copy_for_glass(encoder, stats);
            // As the surfaces themselves are drawn.
            target_config = MainTargetConfig::HdrOnly {
                samples: self.samples,
            };
            marked = false;
            pass = begin(encoder, false, true, "main (glass)", target_config);
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(2, fx_group, &[]);
        }
        match oit {
            None => {
                // Transparent meshes and the billboards among them, back
                // to front over the opaque scene. When no lit blended meshes
                // draw, stay inside the open `HdrWithReactive` pass without
                // splitting.
                part!("main: blended");
                let has_lit_blended = !blended_list.ranges.is_empty()
                    || skinned_visible.iter().any(|b| b.transparent);
                if has_lit_blended {
                    if marked {
                        drop(pass);
                        target_config = MainTargetConfig::HdrOnly {
                            samples: self.samples,
                        };
                        marked = false;
                        pass = begin(
                            encoder,
                            false,
                            attached || distort,
                            "main (blended)",
                            target_config,
                        );
                        pass.set_bind_group(0, frame_bind_group, &[]);
                    }
                    pass.set_bind_group(2, fx_group, &[]);
                    stats.draw_calls += ctx.draw_blended(
                        &mut pass,
                        blended_list,
                        (&sprite_frame.billboards, &sprite_frame.billboard_shadows),
                        (fx_group, sprite_fx_group),
                        physical_fx,
                        false,
                        false,
                    );
                    stats.draw_calls += ctx.draw_skinned(
                        &mut pass,
                        skinned_visible,
                        true,
                        1,
                        3,
                        lit_skinned,
                        physical_fx,
                        main_list.indirect,
                    );
                    if attached {
                        drop(pass);
                        target_config = MainTargetConfig::HdrWithReactive { samples: 1 };
                        marked = true;
                        pass = begin(encoder, false, distort, "main (effects)", target_config);
                        pass.set_bind_group(0, frame_bind_group, &[]);
                        pass.set_bind_group(2, fx_group, &[]);
                    }
                } else {
                    if attached && !marked {
                        drop(pass);
                        target_config = MainTargetConfig::HdrWithReactive { samples: 1 };
                        marked = true;
                        pass = begin(encoder, false, distort, "main (effects)", target_config);
                        pass.set_bind_group(0, frame_bind_group, &[]);
                        pass.set_bind_group(2, fx_group, &[]);
                    } else {
                        pass.set_bind_group(2, fx_group, &[]);
                    }
                    stats.draw_calls += ctx.draw_blended(
                        &mut pass,
                        blended_list,
                        (&sprite_frame.billboards, &sprite_frame.billboard_shadows),
                        (fx_group, sprite_fx_group),
                        physical_fx,
                        false,
                        marked,
                    );
                }
                if half_ready {
                    stats.draw_calls += composite_half_res(&mut pass, marked);
                    pass.set_bind_group(0, frame_bind_group, &[]);
                    pass.set_bind_group(2, fx_group, &[]);
                }
                stats.draw_calls += particles(
                    &mut pass,
                    particles_gpu::ParticlePart::Main {
                        skip_half: half_ready,
                        skip_distort: distort,
                    },
                    None,
                    None,
                    marked,
                );
                // Trails, ribbons and beams (layered 2D trails go with the sprites).
                stats.draw_calls +=
                    ctx.draw_strips(&mut pass, &ribbon_frame.runs, StripPart::All, marked);
            }
            Some(mode) => {
                // The transmissive meshes (depth written, the scene copy
                // refracted) and the debris (depth written) first: the
                // blended surfaces test against them.
                let has_transmissive = ctx.has_oit_transmissive();
                if has_transmissive && marked {
                    drop(pass);
                    target_config = MainTargetConfig::HdrOnly {
                        samples: self.samples,
                    };
                    marked = false;
                    pass = begin(encoder, false, true, "main (transmissive)", target_config);
                    pass.set_bind_group(0, frame_bind_group, &[]);
                }
                pass.set_bind_group(2, fx_group, &[]);
                if has_transmissive {
                    stats.draw_calls += ctx.draw_oit_part(&mut pass, BlendedPart::Transmissive);
                }
                stats.draw_calls += particles(
                    &mut pass,
                    particles_gpu::ParticlePart::Before,
                    None,
                    None,
                    marked,
                );
                drop(pass);
                stats.draw_calls += encode_oit(encoder, mode, None);
                let arena = self.oit.arena.as_ref().filter(|_| mode.arena());
                if let Some(a) = arena.filter(|_| mode == oit::Oit::List) {
                    a.copy_count(encoder, self.temporal.frame_index);
                }
                target_config = if attached {
                    MainTargetConfig::HdrWithReactive { samples: 1 }
                } else {
                    MainTargetConfig::HdrOnly {
                        samples: self.samples,
                    }
                };
                marked = target_config.is_reactive();
                if mode == oit::Oit::List {
                    let reactive = reactive_view
                        .filter(|_| marked)
                        .map(|view| (view, !reactive_written.replace(true)));
                    stats.draw_calls +=
                        self.encode_oit_resolve(encoder, mode, reactive, None, share);
                }
                // Over the resolved scene: the billboards the OIT pass
                // cannot take, back to front, then half-res soft clouds,
                // then what adds light (never weighted down).
                pass = begin(encoder, false, distort, "main (after oit)", target_config);
                if mode != oit::Oit::List {
                    stats.draw_calls += self.draw_oit_resolve(&mut pass, mode, marked, share);
                }
                pass.set_bind_group(0, frame_bind_group, &[]);
                pass.set_bind_group(2, fx_group, &[]);
                stats.draw_calls += ctx.draw_oit_part(&mut pass, BlendedPart::Rest { marked });
                if half_ready {
                    stats.draw_calls += composite_half_res(&mut pass, marked);
                    pass.set_bind_group(0, frame_bind_group, &[]);
                    pass.set_bind_group(2, fx_group, &[]);
                }
                stats.draw_calls += particles(
                    &mut pass,
                    particles_gpu::ParticlePart::After {
                        skip_half: half_ready,
                        skip_distort: distort,
                    },
                    None,
                    None,
                    marked,
                );
                stats.draw_calls += self.frame_draw_strips(
                    &mut pass,
                    &ribbon_frame.runs,
                    diagnostic,
                    StripPart::After,
                    marked,
                );
            }
        }
        // Distortions (heat haze, shock fronts, a blade's wake): copy the post-water,
        // post-volumetric, post-OIT HDR scene so refraction bends everything
        // behind the shockwave instead of erasing water and smoke.
        if distort {
            drop(pass);
            copy_scene(encoder, GraphTarget::SceneCopy);
            pass = begin(encoder, false, false, "main (distortion)", target_config);
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(2, fx_group, &[]);
            stats.draw_calls += particles(
                &mut pass,
                particles_gpu::ParticlePart::Distort,
                None,
                None,
                marked,
            );
            stats.draw_calls += self.frame_draw_strips(
                &mut pass,
                &ribbon_frame.runs,
                diagnostic,
                StripPart::Distort,
                marked,
            );
        }
        // Lines, points and wireframes (lines.rs), with their own group 0.
        let n = self.lines.draw_scene(
            &mut pass,
            line_frame,
            scene.frame.camera_layers,
            &|m| &self.rw.cache.materials[m].bind_group,
            marked,
        );
        if n > 0 {
            stats.draw_calls += n;
            pass.set_bind_group(0, frame_bind_group, &[]);
        }
        // Sprites and text, blended over the scene in sorted order.
        stats.draw_calls += ctx.draw_sprites(
            &mut pass,
            &sprite_frame.runs,
            sprite_fx_group,
            metaball_groups,
            particle_group
                .as_ref()
                .map(|g| (g, &particle_frame.effect_meshes)),
            false,
            marked,
        );
        // Over-scene video plate (fullscreen interactive film, keyed alpha video,
        // or video <-> live-scene dissolve): drawn before Tonemap and Stylise so
        // footage inherits colour grading, LUT, vignette, grain and Stylise.
        if let Some(group) = self.plate_over_group(scene)
            && let Some(plate_over) =
                crate::post::reactive::pick(&self.sprite.plate_over_pipeline, marked)
        {
            let already_covered = sprite_frame.untonemapped
                || scene.look.stylise.prints_shadow()
                || self.plate_group(scene).is_some()
                || self.authored_environment(scene);
            if !already_covered
                && let Some(cover) =
                    crate::post::reactive::pick(&self.sprite.sprite_cover_pipeline, marked)
            {
                pass.set_pipeline(cover);
                pass.draw(0..3, 0..1);
                stats.draw_calls += 1;
            }
            pass.set_pipeline(plate_over);
            pass.set_bind_group(0, frame_bind_group, &[]);
            pass.set_bind_group(1, group, &[]);
            pass.draw(0..3, 0..1);
            stats.draw_calls += 1;
        }
        drop(pass);
        stats.main_pass_splits = main_pass_splits.get();
        // What it drew without a history of its own, marked for TAA in a
        // pass of its own when the parts above did not carry the target.
        self.encode_reactive(plan, encoder, stats, half_ready, reactive_written.get());
        // The lit image for the next frame's GI (`gi-write`).
        if let (true, Some((_, copies))) = (gi_copy, &self.temporal.persistent.gi) {
            encoder.copy_texture_to_texture(
                self.graph.view(GraphTarget::Hdr).texture().as_image_copy(),
                copies[cx.slot].texture().as_image_copy(),
                self.graph.view(GraphTarget::Hdr).texture().size(),
            );
        }
    }
}

pub(super) struct MainPass;

impl Pass for MainPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Main,
        name: "main",
        needs: Caps::NONE,
    };
    type State = LitPipelines;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    /// What the frame's shared stages made for it: its lists, its
    /// world's draws and the frame's groups.
    type BindIn<'f> = MainPlan<'f>;
    type Plan<'f> = MainPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.lit
    }

    /// Every frame draws its main pass.
    fn bind<'f>(_: &'f Renderer, _: &'f mut (), plan: MainPlan<'f>) -> Option<MainPlan<'f>> {
        Some(plan)
    }

    /// Order-independent transparency: its accumulation targets, each
    /// blended its own way; the reactive target beside the HDR one, blended
    /// by `max` (post/reactive.rs); the images of the light that spreads
    /// (shading/diffusion.rs).
    fn needs(plan: &MainPlan<'_>) -> Caps {
        if plan.oit.is_some() || plan.reactive.attached() || plan.diffusion.is_some() {
            Caps::MRT | Caps::INDEPENDENT_BLEND
        } else {
            terrain::depth_needs(plan.terrain_draws)
        }
    }

    fn encode<'f>(_: &Self::State, plan: &MainPlan<'f>, _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        cx.ctx.r.encode_main(plan, cx);
    }
}
