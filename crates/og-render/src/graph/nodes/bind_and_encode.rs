//! Stage 5 node: pre-graph compute encoding, frame stats, bind group assembly,
//! pass plan binding, graph execution, and frame submission.

use super::super::*;

impl Renderer {
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(in crate::renderer::render) fn node_bind_and_encode(
        &mut self,
        scene: &RenderScene,
        target: &RenderTarget<'_>,
        prep: ScenePrepBoard,
        fx: EffectsBoard,
        cw: CullWorldBoard,
        mut ug: UploadGraphBoard,
        mut frames: PassFrames,
        early_plans: FramePlans<'_>,
        stages: &mut Stages,
    ) -> Result<FrameStats, RenderError> {
        let post_fx = &scene.look.post;
        self.sky.cloud_noise.submit(&self.device, &self.queue);
        let mut encoder = self.open_frame_encoder();
        self.lights
            .ibl
            .sh
            .publish(&mut encoder, &self.lights.field.buffer);
        let mut pass_queries: Vec<(String, std::ops::Range<u32>)> = Vec::new();
        let pre_graph = PreGraphInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            view_frustum: &prep.view_frustum,
            cascades: &frames.cascade.cascades,
            crowd_frame: &prep.crowd_frame,
            crowd_previous: prep.crowd_previous,
            vis: &cw.frame_cull.vis,
            gpu_cull: cw.cull.gpu_cull,
            skinned: &prep.skinned,
            skinned_motion: prep.skinned_motion,
            skinned_section: prep.skinned_section,
            joint_matrices: &prep.joint_matrices,
            prev_joint_matrices: &prep.prev_joint_matrices,
            terrain_draws: &cw.world_frame.terrain_draws,
            grass_frame: &cw.world_frame.grass_frame,
            cover_frame: &cw.world_frame.cover_frame,
            batches: &prep.batches,
        };
        if super::super::settings::gpu_serial(self.temporal.frame_index) {
            self.queue.submit(
                ug.instance_uploads
                    .debris_commands
                    .take()
                    .into_iter()
                    .chain(std::mem::take(&mut ug.instance_uploads.cull_commands)),
            );
        }
        self.execute_pre_graph(&mut encoder, &pre_graph, &mut pass_queries);
        stages.end("compute before the graph");

        if let Some(s) = self.world.scatter.get_mut() {
            s.poll_counts();
        }
        let FrameStatsOutputs { mut stats } = self.frame_stats(FrameStatsInputs {
            scene,
            batches: &prep.batches,
            instance_upload_bytes: ug.instance_uploads.instance_upload_bytes,
            culled: cw.culled,
            main_list: &cw.main_list,
            blended_list: &cw.blended_list,
            local_shadows: &cw.lights_frame.local_shadows,
            shadowed_dropped: cw.lights_frame.shadowed_dropped,
            sprite_frame: &fx.arenas.sprite_frame,
            particle_frame: &fx.particle_frame,
            ribbon_frame: &fx.arenas.ribbon_frame,
            line_frame: &fx.line_frame,
            decals: ug.fx_frame.decals,
            decals_dropped: ug.fx_frame.decals_dropped,
            lights_2d: ug.written_2d,
            joints_drawn: prep.joints_drawn,
            taa_blend: ug.taa_blend,
            oit_mode: cw.oit_mode,
            gpu_counts: ug.instance_uploads.gpu_counts,
            overlay_frame: &fx.overlay_frame,
            skinned_visible: &prep.skinned_visible,
            skinned_gpu: cw.cull.skinned_gpu,
        });
        if let Some(w) = self
            .world
            .water
            .get()
            .filter(|_| !ug.water_fluids.water_draws.is_empty())
        {
            stats.foam_steps = w.foam_steps;
        }
        self.lights.frame_groups.get_mut().begin_frame();
        self.world.metaballs.begin_frame();

        let mut pass_ms: Vec<PassTiming> = Vec::new();
        {
            let mut plans = FramePlans {
                ssr: early_plans.ssr,
                metaballs: early_plans.metaballs,
                volumetric: early_plans.volumetric,
                aerial: early_plans.aerial,
                live_sky: early_plans.live_sky,
                clouds: early_plans.clouds,
                gi_probes: early_plans.gi_probes,
                grass_light: early_plans.grass_light,
                coat_light: early_plans.coat_light,
                light_2d: early_plans.light_2d,
                ..FramePlans::default()
            };
            let transmission_view = self
                .transmission
                .as_ref()
                .filter(|_| cw.transmission)
                .map(|(_, view, chain)| (view, chain));
            let destination: &wgpu::TextureView = match target {
                RenderTarget::Offscreen => &self.temporal.persistent.offscreen_view,
                RenderTarget::View(v) => v,
                RenderTarget::Surface => &ug.surface_frame.as_ref().expect("acquired above").1,
            };
            let composed = self.display.is_some() && matches!(target, RenderTarget::Surface);
            let output = if composed {
                &self.temporal.persistent.offscreen_view
            } else {
                destination
            };
            let output_texture = (composed || matches!(target, RenderTarget::Offscreen))
                .then_some(&self.temporal.persistent.offscreen);
            let overlay_view = match target {
                _ if self.output_format.has_srgb_suffix() || self.display.is_some() => None,
                RenderTarget::Offscreen => self.temporal.persistent.offscreen_linear.as_ref(),
                RenderTarget::Surface => ug.surface_frame.as_ref().and_then(|f| f.2.as_ref()),
                RenderTarget::View(_) => None,
            };
            let paint_view = match target {
                _ if ui::paint::encoded_format(self.output_format) == self.output_format => {
                    Some(output)
                }
                _ if self.display.is_some() => None,
                RenderTarget::Offscreen => self.temporal.persistent.offscreen_encoded.as_ref(),
                RenderTarget::Surface => ug.surface_frame.as_ref().and_then(|f| f.2.as_ref()),
                RenderTarget::View(_) => None,
            };

            let binds = self.bind_frame(BindFrameInputs {
                batches: &prep.batches,
                oit_mode: cw.oit_mode,
                probe_frame: &prep.probe_frame,
                skinned_visible: &prep.skinned_visible,
                ao_array: fx.effects.ao_array,
                transmission_view,
                particle_frame: &fx.particle_frame,
            });
            let SkinnedPipelines {
                lit: lit_skinned,
                lit_standard: lit_skinned_standard,
                shadow: shadow_skinned,
                prepass: prepass_skinned,
            } = self.skinned_pipelines(
                &prep.skinned_visible,
                &prep.skinned_batches,
                fx.effects.prepass,
                !prep.reflections.is_empty(),
                ug.diffusion.is_some(),
            );
            let culled_gpu = self
                .rw
                .visibility
                .gpu_cull
                .as_ref()
                .filter(|_| cw.cull.gpu_cull);
            let crowd_cull = self.world.crowd_gpu.as_ref().filter(|_| prep.crowd_gpu);
            let physical_fx = binds
                .physical_fx_group
                .as_ref()
                .map(|p| (binds.fx_group, p));
            plans.reflection = ReflectionPass::bind(
                self,
                &mut frames.reflection,
                ReflectionBindIn {
                    scene,
                    reflections: &prep.reflections,
                    batches: &prep.batches,
                    skinned_visible: &prep.skinned_visible,
                    lit_skinned_standard: &lit_skinned_standard,
                    terrain_draws: &cw.world_frame.terrain_draws,
                    scatter_batches: &cw.world_frame.scatter_batches,
                    grass_frame: &cw.world_frame.grass_frame,
                    particle_frame: &fx.particle_frame,
                    ribbons: &fx.arenas.mirror_ribbons,
                },
            );
            plans.probes = ProbesPass::bind(
                self,
                &mut frames.probes,
                ProbesBindIn {
                    scene,
                    batches: &prep.batches,
                    probe_frame: &prep.probe_frame,
                    face_depth: fx.face_depth,
                    face_water: &ug.water_fluids.face_water,
                    face_fluids: &ug.water_fluids.face_fluids,
                    probe_faces: &prep.probe_faces,
                    active_probes: &prep.active_probes,
                    face_groups: &binds.face_groups,
                    fx_group: binds.fx_group,
                    glow_fx_group: binds.glow_fx_group,
                    probe_skinned: &prep.probe_skinned,
                    terrain_draws: &cw.world_frame.terrain_draws,
                    scatter_batches: &cw.world_frame.scatter_batches,
                    face_boards: &fx.arenas.face_boards,
                    face_sprites: &fx.arenas.face_sprites,
                    particle_frame: &fx.particle_frame,
                    line_frame: &fx.line_frame,
                },
            );
            plans.view = ViewPass::bind(
                self,
                &mut frames.view,
                ViewBindIn {
                    scene,
                    batches: &prep.batches,
                    view_plans: &prep.view_plans,
                    lights_2d: ug.lights_2d,
                    view_skinned: &prep.view_skinned,
                    terrain_draws: &cw.world_frame.terrain_draws,
                    view_boards: &fx.arenas.view_boards,
                    particle_frame: &fx.particle_frame,
                    view_ribbons: &fx.arenas.view_ribbons,
                    line_frame: &fx.line_frame,
                    view_sprites: &fx.arenas.view_sprites,
                    view_glow_runs: &fx.arenas.view_glow_runs,
                    post_fx,
                },
            );
            let fx_leans: Vec<(&wgpu::BindGroup, &wgpu::BindGroup)> =
                std::iter::once((binds.fx_group, binds.fx_lean))
                    .chain(plans.reflection.iter().flat_map(|p| {
                        p.reflection_fx_group
                            .iter()
                            .zip(p.reflection_fx_lean.iter().map(Option::as_ref))
                    }))
                    .chain(
                        plans
                            .view
                            .iter()
                            .flat_map(|p| p.view_groups.iter().map(|g| (&g.1, g.2.as_ref()))),
                    )
                    .filter_map(|(fx_g, lean)| Some((fx_g, lean?)))
                    .collect();
            let palette_group = self.rw.instances.palette.bind_group.as_ref();
            let ctx = DrawCtx {
                r: self,
                scene,
                batches: &prep.batches,
                culled_gpu,
                crowd_cull,
                fx_leans: &fx_leans,
                palette_group,
                skinned_gpu: cw.cull.skinned_gpu,
                sprite_frame: &fx.arenas.sprite_frame,
                blended_list: &cw.blended_list,
                main_list: &cw.main_list,
                skinned_visible: &prep.skinned_visible,
                lit_skinned: &lit_skinned,
                physical_fx,
                fx_group: binds.fx_group,
                sprite_fx_group: binds.sprite_fx_group,
                glow_fx_group: binds.glow_fx_group,
                terrain_indices: self.world.terrain.get().and_then(|t| t.index_buffer()),
                terrain_draws: &cw.world_frame.terrain_draws,
                scatter_batches: &cw.world_frame.scatter_batches,
                grass_frame: &cw.world_frame.grass_frame,
                shadow_skinned: &shadow_skinned,
                skinned_batches: &prep.skinned_batches,
                terrain_casters: cw.world_frame.terrain_casters,
            };
            let camera_cards = ctx.card_source(
                cw.frame_cull
                    .vis
                    .cull_passes
                    .iter()
                    .position(|p| p.kind == cull_gpu::PassKind::Main)
                    .map(|g| g as u32),
            );
            let terrain_indices = ctx.terrain_indices;
            stages.end("draw lists and binds");

            plans.cascade = CascadePass::bind(self, &mut frames.cascade, ());
            plans.far_shadow = FarShadowPass::bind(self, &mut frames.far_shadow, ());
            plans.shelter = ShelterPass::bind(self, &mut frames.shelter, &cw.shadow_inputs.shelter);
            plans.lee = LeePass::bind(self, &mut frames.lee, &cw.shadow_inputs.lee);
            plans.ground_heights =
                GroundHeightsPass::bind(self, &mut frames.ground_heights, &cw.shadow_inputs.ground);
            plans.local_face = LocalFacePass::bind(self, &mut frames.local_face, ());
            plans.particles = ParticlesPass::bind(
                self,
                &mut frames.particles,
                ParticlesPlan {
                    frame: &fx.particle_frame,
                    sprites: &fx.arenas.gpu_sprites,
                },
            );
            plans.puff_depth =
                PuffDepthPass::bind(self, &mut frames.puff_depth, (scene, &fx.particle_frame));
            plans.fluid_3d = Fluid3dPass::bind(
                self,
                &mut frames.fluid_3d,
                (fx.effects.fluids_3d, ug.water_fluids.fluid_frame.as_ref()),
            );
            plans.prepass = PrepassPass::bind(
                self,
                &mut frames.prepass,
                fx.effects.prepass.then_some(PrepassPlan {
                    object_space: fx.object_space,
                    frame_bind_group: binds.frame_bind_group,
                    fx_group: binds.prepass_fx_group,
                    main_list: &cw.main_list,
                    culled_gpu,
                    object_motion: cw.cull.object_motion,
                    batches: &prep.batches,
                    skinned_visible: &prep.skinned_visible,
                    prepass_skinned: &prepass_skinned,
                    terrain_indices,
                    terrain_draws: &cw.world_frame.terrain_draws,
                    view_frustum: &prep.view_frustum,
                    scatter_batches: &cw.world_frame.scatter_batches,
                    cards: camera_cards,
                    grass_frame: &cw.world_frame.grass_frame,
                }),
            );
            plans.water_prepass = WaterPrepassPass::bind(
                self,
                &mut frames.water_prepass,
                self.graph
                    .order()
                    .contains(&FramePass::WaterPrepass)
                    .then_some(WaterPrepassPlan {
                        water_draws: &ug.water_fluids.water_draws,
                        frame_bind_group: binds.frame_bind_group,
                    }),
            );
            plans.seam_tiles = SeamTilesPass::bind(self, &mut frames.seam_tiles, ());
            plans.main = MainPass::bind(
                self,
                &mut frames.main,
                MainPlan {
                    scene,
                    water_draws: &ug.water_fluids.water_draws,
                    fluid_frame: &ug.water_fluids.fluid_frame,
                    transmission_view,
                    water_blur: cw.water_blur,
                    taa: prep.temporal,
                    frame_bind_group: binds.frame_bind_group,
                    fx_group: binds.fx_group,
                    main_list: &cw.main_list,
                    batches: &prep.batches,
                    physical_fx,
                    backface_fx: binds.backface_fx_group.as_ref(),
                    skinned_visible: &prep.skinned_visible,
                    lit_skinned: &lit_skinned,
                    terrain_indices,
                    terrain_draws: &cw.world_frame.terrain_draws,
                    view_frustum: &prep.view_frustum,
                    scatter_batches: &cw.world_frame.scatter_batches,
                    cards: camera_cards,
                    grass_frame: &cw.world_frame.grass_frame,
                    blended_list: &cw.blended_list,
                    sprite_frame: &fx.arenas.sprite_frame,
                    sprite_fx_group: binds.sprite_fx_group,
                    particle_group: &binds.particle_group,
                    half_particle_group: &binds.half_particle_group,
                    particle_frame: &fx.particle_frame,
                    ribbon_frame: &fx.arenas.ribbon_frame,
                    line_frame: &fx.line_frame,
                    metaball_groups: &binds.metaball_groups,
                    volumetric_fog: prep.volumetric_fog,
                    oit: cw.oit_mode,
                    reactive: self.marking,
                    oit_frame_group: binds.oit_frame_group.as_ref(),
                    gi_copy: ug.gi_copy,
                    diffusion: ug.diffusion,
                },
            );
            plans.glow = GlowPass::bind(
                self,
                &mut frames.glow,
                (fx.glow, fx.arenas.sprite_frame.glow_runs.as_slice()),
            );
            plans.custom_post = CustomPostPass::bind(
                self,
                &mut frames.custom_post,
                CustomPostPlan {
                    scene,
                    posts: &fx.effects.custom_posts,
                    inv_view_proj: prep.cam.jittered_view_proj.inverse().to_cols_array_2d(),
                    camera_pos: prep
                        .camera
                        .position
                        .extend(if prep.cam.orthographic { 1.0 } else { 0.0 })
                        .to_array(),
                },
            );
            let finished = FinishedFrame {
                routed: fx.routed,
                overlay_view,
                paint_view,
                output,
                output_texture,
            };
            plans.viewport_views = ViewportViewsPass::bind(
                self,
                &mut frames.viewport_views,
                ViewportViewsPlan {
                    tonemap: (scene.look.post.tonemap, scene.look.post.agx),
                    hdr_curve: ug.hdr_curve,
                    view_plans: &prep.view_plans,
                    viewport_format: ug.viewport_format,
                    to: finished,
                },
            );
            plans.overlay = OverlayPass::bind(
                self,
                &mut frames.overlay,
                OverlayPlan {
                    scene,
                    cam: &prep.cam,
                    overlay_frame: fx.overlay_frame.as_ref(),
                    line_frame: &fx.line_frame,
                    color_filter: fx.color_filter,
                    to: finished,
                },
            );
            plans.hdr_output = HdrOutputPass::bind(
                self,
                &mut frames.hdr_output,
                (output, destination, scene.look.range_limit),
            );
            self.execute_graph(GraphRun {
                ctx: &ctx,
                plans: &plans,
                encoder: &mut encoder,
                stats: &mut stats,
                frame_bind_group: binds.frame_bind_group,
                scene_depth: binds.scene_depth,
                sky_group: binds.sky_group,
                slot: ug.slot,
                fsr: ug.fsr,
                routed: fx.routed,
                output,
                gtao: ug.gtao,
                pass_ms: &mut pass_ms,
                pass_queries: &mut pass_queries,
            });
        }
        stages.end("graph encode");
        encoder.expect(self.info.caps, self.info.caps);
        let retry = (scene.frame.prepare_scripted || self.awaiting_display)
            && crate::deferred::skipped_now() > 0;
        if retry {
            self.views.stale = true;
        }
        if frames.probes.complete.get() {
            for (&(slot_idx, i), faces) in prep.probe_frame.due.iter().zip(&prep.probe_frame.faces)
            {
                let probe = prep.probe_frame.active[i].0;
                let slot = &mut self.probes.slots[slot_idx];
                if faces.end < 6 {
                    if !retry {
                        slot.refresh.drawn = faces.end;
                    }
                    continue;
                }
                if probe.mode == crate::ProbeMode::Baked {
                    self.probes.captures += 1;
                }
                let (sky, lit) = slot.refresh.begun;
                slot.refresh.finish(&probe, scene);
                slot.captured = (!retry).then_some(probes::Captured {
                    tick: scene.frame.tick,
                    sky,
                    view: probe.capture_view(scene),
                    lit,
                });
            }
        }
        self.submit_frame(SubmitFrameInputs {
            scene,
            target,
            cam: &prep.cam,
            encoder,
            surface_frame: ug.surface_frame,
            debris_commands: ug.instance_uploads.debris_commands,
            cull_commands: ug.instance_uploads.cull_commands,
            pass_ms,
            pass_queries,
            oit_mode: cw.oit_mode,
            gpu_cull: cw.cull.gpu_cull,
            temporal: prep.temporal,
            gi_copy: ug.gi_copy,
            t: ug.frame_uniforms.time,
            stats: &mut stats,
            sorted: (prep.revisions.instances, prep.sorted_still),
            shelter: (cw.shadow_inputs.shelter_layers.held)
                .zip(cw.shadow_inputs.shelter.as_ref().map(|s| s.3)),
            lee: cw.shadow_inputs.lee.as_ref().map(|s| (s.2, s.3)),
            ground: cw.shadow_inputs.ground.as_ref().map(|s| (s.2, s.3)),
        });
        self.world.crowd_tables = prep.crowd_frame;
        self.overlay.kept = fx.kept_key.zip(fx.overlay_frame);
        stages.end("submit");
        Ok(stats)
    }
}
