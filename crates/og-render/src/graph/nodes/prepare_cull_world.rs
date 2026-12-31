//! Stage 3 node: shadow inputs, GPU/CPU culling plans, camera draw lists,
//! transmission, reflection/probe/view pass plans, world (terrain/scatter/grass),
//! local lights, volumetric/aerial, and shadow pass planning + upload.

use super::super::*;

impl Renderer {
    #[allow(clippy::too_many_lines)]
    pub(in crate::renderer::render) fn node_prepare_cull_world<'f>(
        &mut self,
        scene: &'f RenderScene,
        prep: &mut ScenePrepBoard,
        fx: &EffectsBoard,
        frames: &mut PassFrames,
        plans: &mut FramePlans<'f>,
        stages: &mut Stages,
    ) -> Result<CullWorldBoard, RenderError> {
        let previous_valid = (fx.effects.instances_moved || prep.batches.iter().any(|b| b.foliage))
            && !scene.objects.previous_transforms.is_empty()
            && scene.objects.previous_transforms.len() == scene.objects.instances.len();
        let blur_motion = fx.effects.motion_blur.is_some() && previous_valid;
        // A body whose pipeline is not made is left out of every pass, as a
        // rigid instance is (`SortedInstances::withholds`): emptied, for the
        // GPU's draws go by a batch's place. A crowd's count is the GPU's, so
        // it only casts nothing.
        self.rw.instances.withholds_skinned = false;
        if self.withholds() {
            let bodies = prep.skinned_batches.iter_mut();
            for b in bodies.chain(prep.skinned_visible.iter_mut()) {
                if (b.count == 0 && b.crowd.is_none()) || (!b.left_out && self.skinned_made(b)) {
                    continue;
                }
                (b.count, b.cast) = (0, false);
                self.rw.instances.withholds_skinned = true;
            }
        }
        let sorted = prep.transforms.len() as u32;
        let skinned_n = prep
            .skinned_batches
            .iter()
            .map(|b| b.first + b.count)
            .max()
            .unwrap_or(0);
        let mut shadow_inputs = self.prepare_shadow_inputs(PrepareShadowInputsInputs {
            scene,
            camera: &prep.camera,
            batches: &prep.batches,
            sorted,
            submission: &prep.submission,
            sorted_revisions: prep.revisions.instances,
            sorted_changed: prep.sorted_changed.as_deref(),
            transforms: &prep.transforms,
            spheres: &prep.spheres,
            debris_instances: &prep.debris_instances,
        });
        let mut cull = self.plan_culling(PlanCullingInputs {
            scene,
            batches: &prep.batches,
            view_plans: &prep.view_plans,
            reflections: &prep.reflections,
            shelter_redraw: shadow_inputs.shelter_redraw,
            lee_redraw: shadow_inputs.lee_redraw,
            ground_redraw: shadow_inputs.ground_redraw,
            sorted,
            spheres: &prep.spheres,
            submission: &prep.submission,
            view_frustum: &prep.view_frustum,
            skinned_n,
            crowd_gpu: prep.crowd_gpu,
            object_space: fx.object_space,
            prepass: fx.effects.prepass,
            skinned_batches: &prep.skinned_batches,
            skinned_visible: &mut prep.skinned_visible,
            skinned_culled: &mut prep.skinned_culled,
            previous_valid,
            blur_motion,
            temporal: prep.temporal,
        });
        let in_meshlet =
            |b: &Batch| b.count > 0 && cull.meshlet_firsts.binary_search(&b.first).is_ok();
        let on_layers = |mask: u32| -> Vec<u32> {
            cull.meshlet_all
                .iter()
                .copied()
                .filter(|&b| prep.batches[b as usize].layers & mask != 0)
                .collect()
        };
        let mut transforms = std::mem::take(&mut prep.transforms);
        let mut origins = std::mem::take(&mut prep.origins);
        let camera_lists = self.plan_camera_lists(PlanCameraListsInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            view_frustum: &prep.view_frustum,
            batches: &prep.batches,
            gpu_cull: cull.gpu_cull,
            cull_n: cull.cull_n,
            meshlet_items: cull.meshlet_items,
            meshlet_max: cull.meshlet_max,
            meshlet_taken: std::mem::take(&mut cull.meshlet_taken),
            spheres: &prep.spheres,
            transforms: &mut transforms,
            origins: &mut origins,
            submission: &prep.submission,
            sprite_frame: &fx.arenas.sprite_frame,
            skinned_visible: &prep.skinned_visible,
            skinned_culled: prep.skinned_culled,
            oit_frame: fx.oit.oit_frame,
            oit_candidates: fx.oit.oit_candidates,
        });
        let water_blur = prep.water_visible
            && water::WaterQuality::preset(scene.frame.quality.water).refraction_blur;
        let transmission = self.prepare_transmission(
            &prep.batches,
            &camera_lists.blended_list,
            &prep.skinned_visible,
            water_blur,
        );
        let mut frame_cull = FrameCulling {
            vis: camera_lists.vis,
            transforms,
            origins,
            cull_inside: camera_lists.cull_inside,
        };
        let seen = CullFrame {
            batches: &prep.batches,
            spheres: &prep.spheres,
            submission: &prep.submission,
            gpu_cull: cull.gpu_cull,
            cull_n: cull.cull_n,
            in_meshlet: &in_meshlet,
            on_layers: &on_layers,
        };
        frames.reflection = ReflectionPass::plan(
            self,
            ReflectionIn {
                cull: &mut frame_cull,
                seen,
                reflections: &prep.reflections,
                mask: camera_lists.mask,
            },
        );
        frames.probes = ProbesPass::plan(
            self,
            ProbesIn {
                cull: &mut frame_cull,
                dynamic: &shadow_inputs.shadow_split.dynamic,
                seen,
                probe_faces: &prep.probe_faces,
                active_probes: &prep.active_probes,
                probe_frame: &prep.probe_frame,
                face_depth: fx.face_depth,
                meshlet_all: &cull.meshlet_all,
                face_boards: &fx.arenas.face_boards,
            },
        );
        frames.view = ViewPass::plan(
            self,
            ViewIn {
                cull: &mut frame_cull,
                seen,
                view_plans: &prep.view_plans,
                view_boards: &fx.arenas.view_boards,
                particle_frame: &fx.particle_frame,
            },
        );
        stages.end("culling plans");

        let world_frame = self.prepare_world(PrepareWorldInputs {
            scene,
            prepass: fx.effects.prepass,
            secondary: !prep.reflections.is_empty()
                || !prep.probe_frame.due.is_empty()
                || !prep.view_plans.is_empty(),
            probes: &prep.probe_frame,
            camera: &prep.camera,
            cam: &prep.cam,
            view_frustum: &prep.view_frustum,
            crowd_frame: &prep.crowd_frame,
            cpu_cards: &prep.cpu_cards,
        })?;
        self.plan_shelter(scene, &world_frame.scatter_batches, &mut shadow_inputs);
        let light = &scene.lighting.light;
        let to_light = light.direction_to_light.normalize_or(Vec3::Y);
        let shadow_size = self.info.shadow_map_size;
        let has_casters = prep
            .batches
            .iter()
            .chain(&prep.skinned_batches)
            .any(|b| b.cast)
            || world_frame.terrain_casters
            || world_frame.grass_frame.casts()
            || world_frame.scatter_batches.casts();
        let sun_contact =
            fx.effects.contact && has_casters && light.cast_shadows && light.intensity > 0.0;
        let lights_frame = self.prepare_lights(PrepareLightsInputs {
            scene,
            camera: &prep.camera,
            cam: &prep.cam,
            view_frustum: &prep.view_frustum,
            contact: fx.effects.contact,
            sun_contact,
            reflections: &prep.reflections,
        });
        let perspective = !matches!(prep.camera.projection, Projection::Orthographic { .. });
        // Only a split can attach the reactive target before fog. Glass alone
        // splits after aerial perspective, unlike water (pass_main.rs).
        let water_copy = prep.water_visible || fx.effects.fluids_3d;
        let marked_samples = self.marking.samples(self.samples);
        frames.volumetric = VolumetricPass::plan(
            self,
            (
                prep.volumetric_fog.as_ref(),
                fx.effects.froxel_light && prep.underwater.is_none(),
                scene,
                world_frame.prev_view_proj,
                perspective,
                if water_copy || transmission {
                    marked_samples
                } else {
                    self.samples
                },
            ),
        );
        plans.volumetric = VolumetricPass::bind(self, &mut frames.volumetric, ());
        frames.aerial = AerialPass::plan(
            self,
            (
                scene,
                perspective && prep.underwater.is_none(),
                fx.effects.prepass,
                if water_copy {
                    marked_samples
                } else {
                    self.samples
                },
            ),
        );
        plans.aerial = AerialPass::bind(self, &mut frames.aerial, ());
        let noise = (fx.effects.froxel_light)
            .then(|| self.volumetric.noise(&self.device, &self.queue).clone());
        self.particles.gpu.effects.set_froxel(
            &self.device,
            self.volumetric.froxel_info().map(|(v, _, _)| v),
            self.volumetric.light_grid(),
            noise.as_ref(),
        );
        let mut parts: Vec<crate::shadow_cache::Part> = world_frame
            .terrain_draws
            .iter()
            .flat_map(|d| d.shadow_parts.iter().copied())
            .collect();
        if let Some(x) = self.world.scatter.get() {
            let cache = &self.rw.cache;
            parts.extend(
                x.still_shadow_parts(&world_frame.scatter_batches, |mesh, material| {
                    [
                        mesh.and_then(|m| cache.meshes.get(m)).map(|m| m.revision),
                        material
                            .and_then(|m| cache.materials.get(m))
                            .map(|m| m.cast_revision()),
                    ]
                }),
            );
        }
        self.shadows.shadow_cache.terrain(parts);
        let casters = Casters::new(
            seen,
            &cull.meshlet_casters,
            &shadow_inputs.shadow_split,
            &prep.skinned_batches,
            &prep.skinned.boxes,
            &world_frame.scatter_batches,
            self.world.scatter.get(),
            &world_frame.grass_frame,
            world_frame.terrain_casters,
            &world_frame.terrain_draws,
            &shadow_inputs.sway,
        );
        frames.cascade = CascadePass::plan(
            self,
            CascadeIn {
                cull: &mut frame_cull,
                casters: &casters,
                scene,
                camera: &prep.camera,
                cam: &prep.cam,
                light,
                has_casters,
                sphere_box: prep.sphere_box,
                to_light,
                shadow_size,
                aspect: prep.aspect,
            },
        );
        frames.far_shadow = FarShadowPass::plan(
            self,
            FarIn {
                cull: &mut frame_cull,
                casters: &casters,
                scene,
                cascades: &frames.cascade,
                orthographic: prep.cam.orthographic,
                to_light,
            },
        );
        frames.shelter = ShelterPass::plan(
            self,
            (
                &mut frame_cull,
                &casters,
                &shadow_inputs.shelter,
                &shadow_inputs.shelter_layers,
            ),
        );
        frames.lee = LeePass::plan(self, (&mut frame_cull, &casters, &shadow_inputs.lee));
        frames.ground_heights =
            GroundHeightsPass::plan(self, (&mut frame_cull, &casters, &shadow_inputs.ground));
        frames.local_face = LocalFacePass::plan(
            self,
            (
                &mut frame_cull,
                &casters,
                scene,
                &lights_frame.local_shadows,
            ),
        );
        self.rw.visibility.cull_inside = std::mem::take(&mut frame_cull.cull_inside);
        CascadePass::upload(self, &mut frames.cascade, shadow_size);
        LocalFacePass::upload(self, &mut frames.local_face, ());
        ShelterPass::upload(self, &mut frames.shelter, ());
        stages.end("world, lights, shadows");

        Ok(CullWorldBoard {
            previous_valid,
            sorted,
            shadow_inputs,
            cull,
            main_list: camera_lists.main_list,
            blended_list: camera_lists.blended_list,
            culled: camera_lists.culled,
            oit_mode: camera_lists.oit_mode,
            water_blur,
            transmission,
            frame_cull,
            world_frame,
            to_light,
            sun_contact,
            lights_frame,
        })
    }
}
