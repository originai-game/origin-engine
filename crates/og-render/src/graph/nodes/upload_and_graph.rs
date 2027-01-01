//! Stage 4 node: instance/skinned/sprite/UI uploads, frame/fx/view/post
//! uniforms, data-driven pre-graph predicate evaluation, render graph
//! compilation, FSR, surface acquisition, and water/fluids prep.

use super::super::*;

impl Renderer {
    #[allow(clippy::too_many_arguments, clippy::too_many_lines)]
    pub(in crate::renderer::render) fn node_upload_and_graph<'f>(
        &mut self,
        scene: &'f RenderScene,
        target: &RenderTarget<'_>,
        prep: &mut ScenePrepBoard,
        fx: &mut EffectsBoard,
        cw: &mut CullWorldBoard,
        frames: &mut PassFrames,
        plans: &mut FramePlans<'f>,
        stages: &mut Stages,
    ) -> Result<UploadGraphBoard, RenderError> {
        let post_fx = &scene.look.post;
        let scene_water: &[crate::WaterBody] = &scene.world.water;
        let light = &scene.lighting.light;
        if cw.cull.skinned_gpu {
            Self::drop_unseen_pre_skin(
                &mut prep.skinned,
                &prep.skinned_batches[..prep.skinned_plain],
                &mut prep.skinned_data,
                &cw.frame_cull.vis.cull_passes,
            );
        }
        let transforms = std::mem::take(&mut cw.frame_cull.transforms);
        let spheres = std::mem::take(&mut prep.spheres);
        let submission = std::mem::take(&mut prep.submission);
        let instance_uploads = self.upload_instances(UploadInstancesInputs {
            scene,
            cam: &prep.cam,
            batches: &prep.batches,
            ahead: &prep.ahead,
            transforms,
            spheres,
            submission,
            origins: &cw.frame_cull.origins,
            debris_instances: &prep.debris_instances,
            debris_saved_spheres: &prep.debris_saved_spheres,
            sorted: cw.sorted,
            vis: &cw.frame_cull.vis,
            gpu_cull: cw.cull.gpu_cull,
            max_passes: cw.cull.max_passes,
            auxiliary_instances: cw.cull.auxiliary_instances,
            previous_valid: cw.previous_valid,
            object_motion: cw.cull.object_motion,
            objects_moved: prep.objects_moved,
            sorted_still: prep.sorted_still,
            sorted_revisions: prep.revisions.instances,
            sorted_changed: prep.sorted_changed.as_deref(),
            prepass: fx.effects.prepass,
            skinned_gpu: cw.cull.skinned_gpu,
            skinned_batches: &prep.skinned_batches,
            skinned_plain: prep.skinned_plain,
            skinned_data: &prep.skinned_data,
            skinned: &prep.skinned,
            blended_list: &mut cw.blended_list,
            content: prep.sorted_content,
        });
        self.rw.instances.origins_scratch = std::mem::take(&mut cw.frame_cull.origins);
        stages.end("instance records");

        self.particles
            .gpu
            .upload(&self.device, &self.queue, &fx.particle_frame)?;
        let moved = ListsMoved {
            gpu_cull: cw.cull.gpu_cull,
            sorted: cw.sorted,
        };
        ReflectionPass::upload(self, &mut frames.reflection, moved);
        ProbesPass::upload(self, &mut frames.probes, moved);
        ViewPass::upload(self, &mut frames.view, moved);

        self.upload_frame(UploadFrameInputs {
            scene,
            target,
            crowd_gpu: prep.crowd_gpu,
            skinned_data: &prep.skinned_data,
            palette_slots: prep.palette_slots + prep.crowd_frame.previous.len(),
            joint_matrices: &prep.joint_matrices,
            prev_joint_matrices: prep
                .skinned_motion
                .map(|_| (prep.skinned_section, prep.prev_joint_matrices.as_slice())),
            crowd_previous_slot: prep
                .crowd_previous
                .filter(|_| !prep.crowd_frame.previous.is_empty()),
            crowd_frame: &prep.crowd_frame,
            scatter_batches: &mut cw.world_frame.scatter_batches,
            ribbon_frame: &fx.arenas.ribbon_frame,
            sprite_instances: &fx.arenas.sprite_instances,
            overlay_frame: &fx.overlay_frame,
            overlay_fresh: fx.overlay_fresh,
            light_slots: &fx.arenas.light_slots,
        });
        self.sprite.scratch.instances = std::mem::take(&mut fx.arenas.sprite_instances);
        stages.end("skinned and sprite uploads");

        ParticlesPass::upload(
            self,
            &mut frames.particles,
            ParticlesPlan {
                frame: &fx.particle_frame,
                sprites: &fx.arenas.gpu_sprites,
            },
        );
        frames.light_2d = Light2dPass::plan(self, (scene, &fx.arenas.light_slots));
        Light2dPass::upload(
            self,
            &mut frames.light_2d,
            (scene, &prep.cam, &prep.view_plans, &fx.arenas.light_slots),
        );

        // What the volume draws this frame, not what the scene asks of it: the
        // fog's closed form and the water's even light take the rest.
        let volume_reach = prep
            .volumetric_fog
            .as_ref()
            .map_or(0.0, |_| self.volumetric.reach());
        let submerged = prep.underwater.is_some();
        let underwater = prep.underwater.map(|mut water| {
            if volume_reach == 0.0 {
                water.shafts = 0.0;
            }
            water
        });
        frames.puff_depth = PuffDepthPass::plan(
            self,
            PuffDepthInputs {
                scene,
                particles: &fx.particle_frame,
                to_light: cw.to_light,
                shadows: !frames.cascade.cascades.is_empty(),
            },
        );
        let frame_uniforms = self.write_frame_uniforms(WriteFrameUniformsInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            light,
            to_light: cw.to_light,
            taa: prep.taa,
            volume_reach,
            underwater,
            scene_water,
            lights_gpu: &cw.lights_frame.lights_gpu,
            cascades: &frames.cascade.cascades,
            cascade_anchor: frames.cascade.anchor,
            far: frames.far_shadow.view.as_ref(),
            local_shadows: &cw.lights_frame.local_shadows,
            shelter: &cw.shadow_inputs.shelter,
            shelter_sway: cw.shadow_inputs.shelter_layers.sway,
            lee: &cw.shadow_inputs.lee,
            ground: &cw.shadow_inputs.ground,
            probe_frame: &prep.probe_frame,
            active_probes: &prep.active_probes,
            probe_faces: &prep.probe_faces,
            reflections: &prep.reflections,
            ssr: fx.effects.ssr.as_ref(),
            volumetric_froxels: plans.volumetric.is_some(),
            aerial_volume: plans.aerial.is_some(),
            puffs: frames.puff_depth.rows(),
        });
        // An offscreen draw goes to SDR readback even when the display
        // composes in float. Roll highlights off before grading, not by
        // clipping the display's extended range in the 8-bit capture.
        let hdr_curve = self
            .display
            .as_ref()
            .filter(|_| !matches!(target, RenderTarget::Offscreen))
            .map_or([0.0; 4], |d| d.curve(scene.look.range_limit));
        self.write_sun_and_post(WriteSunAndPostInputs {
            hdr_curve,
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            aspect: prep.aspect,
            light,
            to_light: cw.to_light,
            uniform: &frame_uniforms.uniform,
            post_fx,
            lens_flare: fx.effects.lens_flare,
            lens_rain: fx.effects.lens_rain,
            flare_sources_on: fx.effects.flare_sources_on,
            glow: fx.glow,
            taa: prep.taa,
            submerged,
            sprite_frame: &fx.arenas.sprite_frame,
        });
        let fx_frame = self.write_fx_uniforms(WriteFxUniformsInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            view_frustum: &prep.view_frustum,
            prev_view_proj: cw.world_frame.prev_view_proj,
            motion_read: fx.effects.motion_read,
            sun_contact: cw.sun_contact,
            probe_light: fx.effects.probe_light,
            skinned_motion: prep.skinned_motion,
            skinned_section: prep.skinned_section,
            ao_target: fx.effects.ao_target,
            ao: fx.effects.ao,
            gi: fx.effects.gi.is_some(),
            bent: fx.effects.bent,
            reflection: prep.reflections.first(),
            reflections: &prep.reflections,
        });
        let WriteViewUniformsOutputs { viewport_format } =
            self.write_view_uniforms(WriteViewUniformsInputs {
                scene,
                target,
                view_plans: &prep.view_plans,
                uniform: &frame_uniforms.uniform,
                fx_uniform: &fx_frame.fx_uniform,
                lights_on: !cw.lights_frame.lights_gpu.is_empty(),
                light_slots: &fx.arenas.light_slots,
                fluids: fx.arenas.fluids,
                particle_soft: fx.particle_frame.soft,
                post_fx,
                view_glow_runs: &fx.arenas.view_glow_runs,
            });
        // Fluids and glass write the depth after the prepass; where the
        // glass stands, the arena holds.
        let puffs_reach = fx.effects.prepass
            && !fx.effects.fluids_3d
            && (!cw.transmission
                || (cw.oit_mode.is_some_and(|m| m.arena())
                    && self.oit.arena.as_ref().is_some_and(oit::Arena::glass)));
        let FramePostHistory { gi_copy, taa_blend } =
            self.write_frame_post_uniforms(WriteFramePostUniformsInputs {
                cam: &prep.cam,
                camera: &prep.camera,
                post_fx,
                scene,
                untonemapped: fx.arenas.sprite_frame.untonemapped
                    || self.has_plate(scene)
                    || self.authored_environment(scene),
                ao: fx.effects.ao,
                gi: fx.effects.gi,
                dof: fx.effects.dof,
                motion_blur: fx.effects.motion_blur,
                depth_bands: fx.effects.depth_bands,
                screen_blur: fx.effects.screen_blur,
                contact: cw.lights_frame.contact_rows,
                ssr: fx.effects.ssr.as_ref(),
                taa: prep.taa,
                temporal: prep.temporal,
                prepass: fx.effects.prepass,
                puffs_reach,
            });
        if CloudsPass::runs(scene)
            && let Some(clouds) = &scene.atmosphere.clouds
        {
            let phase = self.phase();
            let seconds = scene.frame.render_time_s();
            let sun_dir = clouds.key_direction(scene);
            self.sky.clouds_low.temporal.prepare(
                &self.device,
                &self.queue,
                (self.width, self.height),
                crate::clouds::texel_of(&scene.frame.quality),
                phase,
                prep.cam.jittered_view_proj,
                scene.frame.origin,
                seconds,
                clouds,
                crate::clouds::CloudDrift::at(clouds, seconds, self.temporal.history.cloud_drift),
                sun_dir,
                scene.frame.camera_cut,
            );
        }
        let slot = (self.temporal.frame_index % 2) as usize;
        let gtao = fx.effects.gtao();
        let lens = post_fx.lens_distortion.filter(|l| l.amount != 0.0);
        plans.live_sky = LiveSkyPass::bind(self, &mut frames.live_sky, ());
        plans.clouds = CloudsPass::bind(self, &mut frames.clouds, scene);
        if let Some(g) = &mut self.gi_probes {
            // The sky and the shadows drawn again, as clouds drift, leaves
            // sway and the camera changes levels of detail, only stir the
            // light. A sun that changed and a traced mesh that moved say so
            // themselves (gi_probes.rs `Illumination`, `GiProbes::prepare`).
            let stirred = plans.live_sky.is_some()
                || self.sky.cloud_shadow.is_pending()
                || (frames.cascade.plans.iter()).any(|p| *p != Default::default());
            g.relight(
                &self.queue,
                &frame_uniforms.uniform,
                &scene.lighting.lights,
                self.lights.baked_environment,
                (self.sky.sky_capture.as_ref()).is_some_and(|c| c.came_late()),
                stirred,
            );
        }
        plans.gi_probes = GiProbesPass::bind(self, &mut frames.gi_probes, ());
        if plans.gi_probes.is_some() {
            self.lights.field.bump();
        }
        plans.grass_light =
            GrassLightPass::bind(self, &mut frames.grass_light, &cw.world_frame.grass_frame);
        plans.coat_light = CoatLightPass::bind(self, &mut frames.coat_light, ());
        plans.light_2d = Light2dPass::bind(self, &mut frames.light_2d, scene);
        let Light2dFrame {
            size: lightmap_size,
            lightdir: lightdir_on,
            written: written_2d,
        } = frames.light_2d;
        let lights_2d = written_2d.lights;

        // Data-driven pre-graph compute activation predicates (0 active in pure 2D scenes).
        let has_visual_meshes = self.world.visual.is_some()
            && self
                .rw
                .cache
                .surfaces
                .iter()
                .flatten()
                .any(|s| s.visual.is_some());
        let has_deforming_surfaces = self.rw.cache.surfaces.iter().any(Option::is_some)
            || self.rw.cache.strands.iter().any(Option::is_some);
        let pre_graph = PreGraphPredicates::evaluate(
            scene,
            PreGraphRuntimeFlags {
                crowd_cull: prep.crowd_gpu,
                cull_counts: cw.cull.gpu_cull,
                wind_active: self.world.wind_field.has_work(),
                trample_active: self.world.trample.has_work(),
                gpu_trails_active: self.strips.gpu_trails.is_some()
                    && !scene.effects.trails.is_empty(),
                sky_lut_pending: self.sky.sky_lut.is_pending(),
                cloud_shadow_pending: self.sky.cloud_shadow.has_work(),
                visual_active: has_visual_meshes || self.world.visual_fluids.is_some(),
                surfaces_active: has_deforming_surfaces
                    || (self.world.garments.is_some() && !prep.skinned.garments.is_empty())
                    || (self.world.pre_skin.is_some() && !prep.skinned.pre_skin.is_empty()),
                terrain_draws_active: !cw.world_frame.terrain_draws.is_empty(),
                cover_field_active: cw.world_frame.cover_frame.has_work(),
                grass_active: self.world.grass.get().is_some() && !scene.world.grass.is_empty(),
                scatter_active: self.world.scatter.get().is_some()
                    && (!scene.world.scatters.is_empty() || !scene.objects.crowds.is_empty()),
            },
        );

        let water_visible = prep.water_visible;
        let visible_water: &[crate::WaterBody] = if water_visible { scene_water } else { &[] };

        let passes = self.plan_pass_list(PassListInputs {
            scene,
            camera: &prep.camera,
            effects: &fx.effects,
            pre_graph,
            live_sky: plans.live_sky.is_some(),
            gi_probes: plans.gi_probes.is_some(),
            grass_light: plans.grass_light.is_some(),
            coat_light: plans.coat_light.is_some(),
            particles: fx.particle_frame.any_gpu,
            puff_depth: frames.puff_depth.fit.is_some(),
            light_2d: plans.light_2d.is_some(),
            metaballs: plans.metaballs.is_some(),
            froxels: plans.volumetric.is_some(),
            aerial: plans.aerial.is_some(),
            cascades: frames.cascade.cascades.len() as u32,
            far_shadow: frames.far_shadow.drawn(),
            shelter_redraw: cw.shadow_inputs.shelter_redraw,
            lee_redraw: cw.shadow_inputs.lee_redraw,
            ground_redraw: cw.shadow_inputs.ground_redraw,
            local_shadows: &cw.lights_frame.local_shadows,
            probes: !prep.probe_frame.due.is_empty(),
            reflections: prep.reflections.len() as u8,
            views: prep.view_plans.len() as u32,
            glow: fx.glow,
            clouds: plans.clouds.is_some(),
            taa: prep.taa,
            smaa_t2x: prep.smaa_t2x,
            after: schedule::AfterGraph {
                viewport_views: prep
                    .view_plans
                    .iter()
                    .any(|p| matches!(p.dest, views::Dest::Viewport(_))),
                overlay: (fx.routed && self.glass_targets.is_some())
                    || fx.line_frame.overlay.1 > 0
                    || !scene.ui.paint.is_empty()
                    || fx
                        .overlay_frame
                        .as_ref()
                        .is_some_and(|of| !of.runs.is_empty()),
                hdr_output: self.display.is_some() && matches!(target, RenderTarget::Surface),
            },
            water_visible,
        });
        self.prepare_frame_stylise(PrepareFrameStyliseInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            pixel: prep.pixel,
            lens,
            prepass: fx.effects.prepass,
        });
        let adjusted = self.prepare_colour_lut(scene);
        if self.temporal.persistent.ensure_history_storage(
            &self.device,
            self.history_size(),
            self.temporal(),
            self.fsr_history(scene),
        ) {
            self.graph.invalidate_plan();
            self.temporal.history.taa_history = None;
        }
        let has_prepass = passes.contains(&FramePass::Prepass);
        if prep.taa
            && post::needs_resolved_depth(&passes, has_prepass)
            && self
                .temporal
                .persistent
                .ensure_resolved_depth(&self.device, self.history_size())
        {
            self.graph.invalidate_plan();
        }
        let fx_half = fx.particle_frame.has_half_res(scene.frame.camera_layers) && has_prepass;
        let reactive = water_visible
            || fx.effects.fluids_3d
            || cw.oit_mode.is_some()
            || fx_half
            || fx.particle_frame.has_draws()
            || !fx.arenas.ribbon_frame.runs.is_empty()
            || !fx.arenas.sprite_frame.billboards.is_empty()
            || !fx.arenas.sprite_frame.billboard_shadows.is_empty()
            || fx.particle_frame.distortion
            || self.has_reactive_sprite_runs(&fx.arenas.sprite_frame.runs);
        let diffusion = self.plan_diffusion(
            scene,
            &prep.cam,
            &prep.batches,
            &cw.main_list,
            &prep.skinned_visible,
            has_prepass,
        );
        self.prepare_graph(PrepareGraphInputs {
            scene,
            effects: &fx.effects,
            fog_depth: (prep.volumetric_fog.is_some() && !has_prepass)
                || (fx.effects.fluids_3d
                    && (passes.contains(&FramePass::Aerial) || prep.volumetric_fog.is_some())),
            passes,
            taa: prep.taa,
            reactive,
            lightmap_size,
            lightdir_on,
            gtao,
            scene_water: visible_water,
            distortion: fx.particle_frame.distortion,
            transmission: cw.transmission,
            fluids: fx.arenas.fluids,
            reflections: &prep.reflections,
            reflection_depth: self.mirror_view_depth(&prep.reflections, &fx.particle_frame),
            object_space: fx.object_space,
            oit_mode: cw.oit_mode,
            fx_half,
            diffusion: diffusion.is_some(),
            adjusted,
            lut_index: fx.lut_index,
        })?;
        let fsr = self.prepare_fsr(PrepareFsrInputs {
            scene,
            cam: &prep.cam,
            taa: prep.taa,
            slot,
        });
        // The paint's depth rounds read the graph's view depth.
        let depth = self
            .graph
            .try_view(GraphTarget::LinDepth)
            .unwrap_or(&self.post.far_depth);
        self.paint.set_scene_depth(&self.device, Some(depth));
        stages.end("graph targets");
        // Browsers can display a canvas even if its frame is never submitted.
        // Only acquire it once we know this isn't an upload or planning turn.
        let surface_frame = self.acquire_surface_frame(target, cw.cull.gpu_cull)?;
        if cfg!(target_arch = "wasm32") {
            stages.end("acquire surface");
        }
        self.update_fx_groups(scene, fx.effects.ao_array, !prep.reflections.is_empty());
        let water_fluids = self.prepare_water_and_fluids(PrepareWaterAndFluidsInputs {
            scene,
            cam: &prep.cam,
            scene_water: visible_water,
            reflections: &prep.reflections,
            prev_view_proj: cw.world_frame.prev_view_proj,
            water_blur: cw.water_blur && cw.transmission,
            probe_frame: &prep.probe_frame,
            probe_faces: &prep.probe_faces,
            fluids_3d: fx.effects.fluids_3d,
            face_fluid: fx.face_fluid,
        });
        stages.end("uniforms and binds");

        Ok(UploadGraphBoard {
            instance_uploads,
            frame_uniforms,
            fx_frame,
            hdr_curve,
            viewport_format,
            gi_copy,
            diffusion,
            taa_blend,
            slot,
            gtao,
            written_2d,
            lights_2d,
            fsr,
            surface_frame,
            water_fluids,
        })
    }

    pub(in crate::renderer::render) fn acquire_surface_frame(
        &mut self,
        target: &RenderTarget<'_>,
        gpu_cull: bool,
    ) -> Result<Option<SurfaceFrame>, RenderError> {
        let RenderTarget::Surface = target else {
            return Ok(None);
        };
        if let Some(frame) = self.pending_surface.take() {
            return Ok(Some(frame));
        }
        let (surface, config) = self.surface.as_ref().ok_or_else(|| {
            RenderError::Unsupported(
                "RenderTarget::Surface on a renderer created without one".into(),
            )
        })?;
        if self.surface_suboptimal {
            self.surface_suboptimal = false;
            surface.configure(&self.device, config);
        }
        let asked = self.timing.clock.map(|c| c());
        let current = surface.get_current_texture();
        if let (Some(c), Some(t0)) = (self.timing.clock, asked) {
            self.timing
                .surface_wait_ms
                .set(self.timing.surface_wait_ms.get() + c() - t0);
        }
        match current {
            wgpu::CurrentSurfaceTexture::Success(t) => {
                let view = t.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(config.format),
                    ..Default::default()
                });
                let twin = config.view_formats.first().map(|&format| {
                    t.texture.create_view(&wgpu::TextureViewDescriptor {
                        format: Some(format),
                        ..Default::default()
                    })
                });
                Ok(Some((t, view, twin)))
            }
            wgpu::CurrentSurfaceTexture::Suboptimal(t) => {
                self.surface_suboptimal = true;
                let view = t.texture.create_view(&wgpu::TextureViewDescriptor {
                    format: Some(config.format),
                    ..Default::default()
                });
                let twin = config.view_formats.first().map(|&format| {
                    t.texture.create_view(&wgpu::TextureViewDescriptor {
                        format: Some(format),
                        ..Default::default()
                    })
                });
                Ok(Some((t, view, twin)))
            }
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                if let Some(gc) = self.rw.visibility.gpu_cull.as_mut().filter(|_| gpu_cull) {
                    gc.dropped();
                }
                Err(RenderError::SurfaceOccluded)
            }
            other @ (wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost) => {
                if let Some(gc) = self.rw.visibility.gpu_cull.as_mut().filter(|_| gpu_cull) {
                    gc.dropped();
                }
                if let Some(reason) = self.lost() {
                    return Err(RenderError::DeviceLost(reason));
                }
                surface.configure(&self.device, config);
                Err(RenderError::Surface(format!("{other:?}")))
            }
            other => {
                if let Some(gc) = self.rw.visibility.gpu_cull.as_mut().filter(|_| gpu_cull) {
                    gc.dropped();
                }
                if let Some(reason) = self.lost() {
                    return Err(RenderError::DeviceLost(reason));
                }
                Err(RenderError::Surface(format!("{other:?}")))
            }
        }
    }
}
