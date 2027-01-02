//! The frame uniform and its copies: the camera's, the shadow passes' slots
//! (cascades, local faces, the weather's shelter map), the live sky's and
//! the due probe faces', and each planar reflection's, written in that
//! order.

use super::*;

pub(super) struct WriteFrameUniformsInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub light: &'a crate::DirectionalLight,
    pub to_light: Vec3,
    pub taa: bool,
    pub volume_reach: f32,
    /// The underwater view, if the camera is under a surface.
    pub underwater: Option<water::Underwater>,
    pub scene_water: &'a [crate::WaterBody],
    pub lights_gpu: &'a [frame::LightGpu],
    pub cascades: &'a [Cascade],
    /// Where the puffs' depth towards the sun lies (pass_puff_depth.rs).
    pub puffs: [[f32; 4]; 4],
    /// The point the cascades are nested round (`shadow_fit.rs`).
    pub cascade_anchor: Vec3,
    /// The sun's far static view past them (pass_far_shadow.rs).
    pub far: Option<&'a shadow_fit::FarView>,
    pub local_shadows: &'a [frame::LocalShadow],
    pub shelter: &'a Option<(Mat4, Frustum, u64, bool)>,
    pub shelter_sway: Option<[Vec2; 2]>,
    pub lee: &'a Option<(Mat4, Frustum, u64, bool)>,
    /// The grounded ground's height map (ground_heights.rs).
    pub ground: &'a Option<(Mat4, Frustum, u64, bool)>,
    pub probe_frame: &'a probes::ProbeFrame,
    pub active_probes: &'a [probes::ReflectionProbe],
    pub probe_faces: &'a [[frame::CameraFrame; 6]],
    pub reflections: &'a [camera::PlanarReflection],
    pub ssr: Option<&'a ssr::ScreenSpaceReflections>,
    pub volumetric_froxels: bool,
    /// The air's volume pass runs (pass_aerial.rs): the main camera's opaque
    /// surfaces take the air and the fog from it.
    pub aerial_volume: bool,
}

pub(super) struct WriteFrameUniformsOutputs {
    pub uniform: frame::FrameUniform,
    /// The frame's clock row (`atmosphere.time`).
    pub time: [f32; 4],
}

impl Renderer {
    /// Builds and writes the frame uniform, its shadow slots and its per-view copies.
    #[allow(clippy::too_many_lines)]
    pub(super) fn write_frame_uniforms(
        &mut self,
        WriteFrameUniformsInputs {
            scene,
            camera,
            cam,
            light,
            to_light,
            taa,
            volume_reach,
            underwater,
            scene_water,
            lights_gpu,
            cascades,
            cascade_anchor,
            far,
            local_shadows,
            shelter,
            shelter_sway,
            lee,
            ground,
            probe_frame,
            active_probes,
            probe_faces,
            reflections,
            ssr,
            volumetric_froxels,
            aerial_volume,
            puffs,
        }: WriteFrameUniformsInputs<'_>,
    ) -> WriteFrameUniformsOutputs {
        // The dither's turn (common.wgsl `dither_cut`): the frames drawn
        // since the last capture, the TAA jitter's clock.
        let dither = self.phase() as u32;
        // The caustics' grid the water's fields fill this frame.
        let caustic_grid = self.world.water.get().is_some_and(|w| {
            w.caustic_grid_drawn(
                scene_water,
                &water::WaterQuality::preset(scene.frame.quality.water),
            )
        });
        // Uniforms.
        let mut uniform = frame::FrameUniform {
            view_proj: cam.jittered_view_proj.to_cols_array_2d(),
            inv_view_proj: cam.jittered_view_proj.inverse().to_cols_array_2d(),
            view_pos: camera
                .position
                .extend(if cam.orthographic { 1.0 } else { 0.0 })
                .to_array(),
            light_dir: to_light.extend(cascades.len() as f32).to_array(),
            light_color: (light.color * light.intensity)
                .extend(scene.frame.debug.lit_code())
                .to_array(),
            params: [
                scene.lighting.environment.intensity,
                (self.lights.reflections.layers.levels() - 1) as f32,
                lights_gpu.len() as f32,
                self.height as f32,
            ],
            view_forward: cam.forward.extend(0.0).to_array(),
            cascade_view_proj: [[[0.0; 4]; 4]; CASCADES],
            cascade_bias: [[0.0; 4]; CASCADES],
            cascade_anchor: [0.0; 4],
            far_view_proj: [[0.0; 4]; 4],
            far_shadow: [0.0; 4],
            cluster: self.lights.clusters.params,
            atmosphere: atmosphere::AtmosphereGpu::new(
                scene.atmosphere.fog.as_ref(),
                (scene.lighting.background() == Background::Procedural)
                    .then_some(&scene.lighting.environment.sky),
                scene
                    .atmosphere
                    .clouds
                    .as_ref()
                    .map(|c| (c, scene.sky_captured(), &scene.frame.quality)),
                crate::clouds::CloudDrift::drawn(scene, self.temporal.history.cloud_drift).as_ref(),
                scene.atmosphere.aurora.as_ref(),
                (
                    scene.atmosphere.weather().as_ref(),
                    !scene.objects.worn.is_empty(),
                ),
                scene.atmosphere.shade,
                scene.frame.tick,
                scene.frame.tick_rate,
                scene.frame.render_time_s(),
                {
                    let eye = (scene.frame.origin + scene.frame.camera.position).as_dvec3();
                    glam::DVec2::new(eye.x, eye.z)
                },
            ),
            caustics: water::caustics(
                scene_water,
                scene.frame.origin,
                scene.frame.camera.position,
                caustic_grid,
            ),
            shores: water::shores(
                scene_water,
                scene.atmosphere.wind.as_ref(),
                scene.frame.camera.position,
            ),
            wet_faces: self
                .world
                .water
                .get()
                .filter(|_| !scene_water.is_empty())
                .map_or([[0.; 4]; 8], water::WaterRenderer::wet_faces),
            river_shores: water::river_shores(scene_water, scene.frame.camera.position),
            shadow: {
                let (softness, fill, cone) = light.shadow_penumbra_and_fill();
                [
                    if cascades.is_empty() { 0.0 } else { softness },
                    cone,
                    fill,
                    // The shadow filters' discs turn per drawn frame under
                    // TAA (shadow_filter.wgsl shadow_turn).
                    if taa {
                        1.0 + (self.phase() % 16) as f32
                    } else {
                        0.0
                    },
                ]
            },
            stylise: crate::Retro3d::uniform(scene.look.stylise.retro, self.width, self.height),
            shadow_tint: {
                let m = &scene.look.stylise.material;
                let a = m.shadow_tint_amount.clamp(0.0, 1.0);
                [m.shadow_tint[0], m.shadow_tint[1], m.shadow_tint[2], a]
            },
            outline_style: [
                scene.look.stylise.material.outline_distance.max(0.0),
                scene.look.stylise.material.shadow_darkness.clamp(0.0, 1.0),
                // The terrain's toon (terrain_lit.wgsl): it has no material to carry it.
                f32::from(u8::from(scene.look.stylise.material.toon)),
                scene.look.stylise.material.outline_near_cap.clamp(1.0, 4.0),
            ],
            style_line: [
                f32::from(scene.look.stylise.prints_shadow()),
                0.0,
                0.0,
                scene.look.stylise.material.outline_width.clamp(0.0, 31.0),
            ],
            view_right: Vec3::from_slice(&cam.axes().0).extend(1.0).to_array(),
            view_up: cam.axes().1,
            material_surface: scene.look.stylise.material.surface_uniform(),
            origin: scene.frame.origin.extend(0.0).to_array(),
            env_dome: crate::GroundProjection::gpu(scene.lighting.environment.ground),
            foliage_wind: crate::foliage::foliage_winds(
                scene,
                self.temporal.history.previous_wind,
                self.world.wind_field.grids(),
            )
            .1,
            toon: [
                scene.look.stylise.material.toon_softness.clamp(0.0, 4.0),
                scene.look.stylise.material.toon_ambient.clamp(0.0, 1.0),
                f32::from(u8::from(scene.look.stylise.material.flat_shading)),
                scene.look.stylise.material.toon_blend.clamp(0.0, 0.5),
            ],
            ssr: ssr::ScreenSpaceReflections::frame_row(ssr),
            // The stamp a material's shader parameter change carries in
            // this frame (`sync_assets`; engine s100).
            drawn: [
                self.temporal.frame_index as u32,
                u32::from(scene.frame.debug == crate::DebugView::Lod),
                0,
                dither,
            ],
            sightlines: [[0.0; 4]; 3],
            leaf_year: crate::foliage::LeafCalendar::gpu(scene.atmosphere.leaves),
            view_rays: frame::view_rays(cam.jittered_view_proj),
            vol_froxel: if volumetric_froxels
                && let Some((_, dist, slices)) = self.volumetric.froxel_info()
            {
                [
                    dist,
                    slices as f32,
                    1.0 / self.width.max(1) as f32,
                    1.0 / self.height.max(1) as f32,
                ]
            } else {
                [0.0; 4]
            },
            shore_mask: water::shore_mask(scene_water),
            shore_trains: water::shore_trains(scene_water, water::seconds(scene)),
            texture_lod: [1.0, 0.0, self.samples as f32, 0.0],
            aerial: crate::aerial::frame_row(crate::aerial::wanted(scene), &scene.frame.quality),
            vol_light: match self.volumetric.light_reach() {
                Some(reach) if volumetric_froxels => [
                    reach,
                    0.0,
                    1.0 / self.width.max(1) as f32,
                    1.0 / self.height.max(1) as f32,
                ],
                _ => [0.0; 4],
            },
            exposure: frame::UNEXPOSED,
            puffs,
            lee: [[0.0; 4]; 5],
            window_light: scene.atmosphere.window_light.extend(0.0).to_array(),
        };
        if let Some(water) = &underwater {
            water.fog(&mut uniform.atmosphere);
        }
        uniform.atmosphere.time[3] = self
            .temporal
            .history
            .previous_time
            .unwrap_or(uniform.atmosphere.time[0]);
        // The shadow passes' clock, and the scene's origin for the hooks
        // (`h.origin`, `origin.rs`).
        let t = uniform.atmosphere.time;
        let shadow_time = [
            t[0],
            scene.frame.origin.x,
            scene.frame.origin.y,
            scene.frame.origin.z,
        ];
        let pass_params = [
            crate::shadow_atlas::SLOPE_BIAS,
            (dither % 64) as f32,
            0.0,
            f32::from(u8::from(scene.look.stylise.material.toon)),
        ];
        // A map drawn again only when its key changes holds its foliage at rest.
        let mut rest_params = pass_params;
        rest_params[2] = 1.0;
        let mut shadow_slots = vec![bytemuck::Zeroable::zeroed(); SHADOW_SLOTS];
        uniform.cascade_anchor = cascade_anchor.extend(0.0).to_array();
        for (i, c) in cascades.iter().enumerate() {
            uniform.cascade_view_proj[i] = c.view_proj.to_cols_array_2d();
            uniform.cascade_bias[i] = [c.normal_offset, c.depth_bias, c.split_far, c.blend_start];
            shadow_slots[i] = ShadowPassUniform {
                view_proj: c.view_proj.to_cols_array_2d(),
                light: [0.0; 4],
                time: shadow_time,
                params: pass_params,
                foliage_wind: uniform.foliage_wind[0],
            };
        }
        // The far static view: its view, its texel and its square of the
        // atlas (shadow_atlas.rs `far_square`), and its pass's slot.
        if let Some((f, (layer, side))) = far.zip(self.shadows.atlas.far_square()) {
            uniform.far_view_proj = f.view_proj.to_cols_array_2d();
            uniform.far_shadow = [
                f.normal_offset,
                f.depth_bias,
                side as f32 / self.shadows.atlas.side as f32,
                layer as f32,
            ];
            shadow_slots[FAR_SLOT] = ShadowPassUniform {
                view_proj: f.view_proj.to_cols_array_2d(),
                light: [0.0; 4],
                time: shadow_time,
                params: pass_params,
                foliage_wind: uniform.foliage_wind[0],
            };
        }
        for ls in local_shadows {
            for face in &ls.faces {
                let Some(slot) = face.slot else { continue };
                shadow_slots[CASCADES + slot] = ShadowPassUniform {
                    view_proj: face.view_proj.to_cols_array_2d(),
                    light: ls.position.extend(ls.range).to_array(),
                    time: shadow_time,
                    params: pass_params,
                    foliage_wind: uniform.foliage_wind[0],
                };
            }
        }
        // The clouds' shadow this frame casts (clouds/shadow.rs), in the
        // clouds' block: only with clouds the sky draws.
        if let Some((row, held)) = self.sky.cloud_shadow.rows()
            && crate::clouds::on(&uniform.atmosphere.clouds)
        {
            uniform.atmosphere.clouds[crate::clouds::SHADOW_ROW] = row;
            uniform.atmosphere.clouds[crate::clouds::MARCH_ROW][0] = held;
        }
        // The weather occlusion map: its view and its layer of the atlas.
        if let Some(((view_proj, ..), layer)) =
            shelter.as_ref().zip(self.shadows.atlas.shelter_layer())
        {
            let side = self.info.shadow_map_size as f32;
            let s = scene.atmosphere.shelter().expect("filtered above");
            uniform.atmosphere.shelter = [
                view_proj.x_axis.to_array(),
                view_proj.y_axis.to_array(),
                view_proj.z_axis.to_array(),
                view_proj.w_axis.to_array(),
                [
                    layer as f32 + 1.0,
                    weather::drip_edge_texels(s.side, side),
                    side,
                    // 5 cm along the fall, in the map's depth.
                    0.05 / (2.0 * s.reach),
                ],
                shelter_sway.map_or([0.0; 4], |[a, b]| [a.x, a.y, b.x, b.y]),
            ];
            for (i, view) in (weather::shelter_views(*view_proj, shelter_sway).iter()).enumerate() {
                shadow_slots[SHELTER_SLOT + i] = ShadowPassUniform {
                    view_proj: view.to_cols_array_2d(),
                    light: [0.0; 4],
                    time: shadow_time,
                    params: rest_params,
                    foliage_wind: uniform.foliage_wind[0],
                };
            }
        }
        // The map along the wind.
        if let Some(((view_proj, ..), layer)) = lee.as_ref().zip(self.shadows.atlas.lee_layer()) {
            let s = scene.atmosphere.lee(None).expect("filtered above");
            uniform.lee = [
                view_proj.x_axis.to_array(),
                view_proj.y_axis.to_array(),
                view_proj.z_axis.to_array(),
                view_proj.w_axis.to_array(),
                [
                    layer as f32 + 1.0,
                    scene.atmosphere.lee_strength(),
                    4.0 * s.reach / s.side,
                    0.05 / (2.0 * s.reach),
                ],
            ];
            shadow_slots[LEE_SLOT] = ShadowPassUniform {
                view_proj: view_proj.to_cols_array_2d(),
                light: [0.0; 4],
                time: shadow_time,
                params: rest_params,
                foliage_wind: uniform.foliage_wind[0],
            };
        }
        // The grounded ground's maps: how dark the ground takes the shadows
        // and the maps' half side (frame.wgsl `env_dome`, sky_ground.wgsl),
        // and the heights' view.
        if let Some(((view_proj, ..), g)) = ground.as_ref().zip(scene.lighting.environment.ground) {
            uniform.env_dome[1][1] = g.shadows.clamp(0.0, 1.0);
            uniform.env_dome[1][3] = ground_heights::ground_half(&g);
            self.sky.ground.write(&self.queue, &g);
            shadow_slots[GROUND_SLOT] = ShadowPassUniform {
                view_proj: view_proj.to_cols_array_2d(),
                light: [0.0; 4],
                time: shadow_time,
                params: rest_params,
                foliage_wind: uniform.foliage_wind[0],
            };
        }
        // The main camera's own copy reads its material maps for the output
        // it resolves into; every other copy (the live sky's, the probe
        // faces', the planar reflections', the views') at its own size.
        let mut lod = texture_lod((self.width, self.height), self.history_size(), taa);
        lod[2] = self.samples as f32;
        lod[3] = f32::from(scene.frame.quality.terrain > crate::TerrainQuality::Low);
        let main = frame::FrameUniform {
            sightlines: scene.frame.sightlines,
            texture_lod: lod,
            aerial: [
                if aerial_volume {
                    2.0
                } else {
                    uniform.aerial[0]
                },
                uniform.aerial[1],
                uniform.aerial[2],
                volume_reach,
            ],
            // Only here is the exposure a lamp is judged by known.
            window_light: (scene.atmosphere.window_light)
                .extend(scene.lighting.light_cutoff)
                .to_array(),
            ..uniform
        };
        crate::traffic::write_buffer(
            &self.queue,
            &self.lights.frame_buffer,
            0,
            bytemuck::bytes_of(&main),
        );
        // The live sky's faces due this frame see the sky as it is drawn.
        LiveSkyPass::write(
            &self.sky.sky_capture,
            &self.queue,
            &uniform,
            camera,
            scene.frame.quality.sky_capture_sliced,
            match scene.lighting.background() {
                Background::Procedural => {
                    let clear = crate::sky_clear::stored_scale(&scene.lighting.environment.sky);
                    // The LUT contains only clear air. The capture also
                    // contains cloud emission: a night LUT's scale can
                    // saturate half floats even for a modest cloud flash.
                    match scene.atmosphere.clouds {
                        Some(c) if c.flash.w > 0.0 => {
                            let fours = (0.5 * (32768.0 / c.flash.w).log2()).floor();
                            clear.min((2.0 * fours.clamp(-14.0, 14.0)).exp2())
                        }
                        _ => clear,
                    }
                }
                _ => 1.0,
            },
        );
        let probe_positions: Vec<Vec3> = probe_frame
            .due
            .iter()
            .map(|&(_, i)| active_probes[i].position)
            .collect();
        // Each due face's own light list (a probe's capture has no clusters).
        let face_lights = self.lights.clusters.face_lights(
            &scene.lighting.lights,
            probe_faces
                .iter()
                .flatten()
                .map(|f| Frustum::from_view_proj(f.view_proj)),
        );
        clusters::write_face_lights(&self.queue, &self.lights.light_tables, &face_lights);
        if self.sky.cloud_shadow.is_pending()
            || self.sky.sky_capture.as_ref().is_some_and(|s| s.active())
        {
            self.probes.sky_epoch = self.probes.sky_epoch.wrapping_add(1);
        }
        self.probes.write(
            &self.queue,
            scene,
            self.sky.sky_lut.baked_altitude_km(),
            &uniform,
            probe_faces,
            &probe_positions,
            &face_lights,
        );
        self.aerial.prepare_mirror(
            &self.device,
            &self.shared.frame_layout,
            aerial_volume && self.samples == 1 && !reflections.is_empty(),
        );
        for (k, (_, mirrored, f, view_proj, size)) in reflections.iter().enumerate() {
            let mut u = uniform;
            if self.aerial.mirror_active {
                u.aerial[0] = 2.0;
            }
            u.params[3] = size.1 as f32;
            u.view_proj = view_proj.to_cols_array_2d();
            // The sky's view rays: the mirrored camera's own projection
            // (the oblique one tilts its far plane through the sky).
            u.inv_view_proj = f.view_proj.inverse().to_cols_array_2d();
            u.view_rays = frame::view_rays(f.view_proj);
            u.view_pos = mirrored.position.extend(0.0).to_array();
            u.view_forward = f.forward.extend(u.view_forward[3]).to_array();
            (u.view_right, u.view_up) = f.axes();
            u.view_right[3] = (2 + k) as f32;
            // Evaluate reflected clouds from the mirror's world XZ and water
            // plane height (`drawn.z == 2`, `origin.w`) so elevated cameras
            // reflecting a lake never put the cloud ray origin underground.
            crate::clouds::shift_viewer_xz(
                &mut u.atmosphere.clouds,
                glam::DVec2::new(
                    f64::from(mirrored.position.x - uniform.view_pos[0]),
                    f64::from(mirrored.position.z - uniform.view_pos[2]),
                ),
            );
            u.drawn[2] = 2;
            u.origin[3] = 0.5 * (camera.position.y + mirrored.position.y) + scene.frame.origin.y;
            u.caustics = [[0.0; 4]; 4];
            u.cluster = self.reflections.reflection_clusters[k].params;
            u.ssr = [0.0; 4];
            // Suppress the sun disc in planar reflections: `water_glints` and
            // analytic lighting draw the shadowed sun highlight directly.
            u.atmosphere.sky[2][0] = 0.0;
            u.vol_froxel = [0.0; 4];
            u.vol_light = [0.0; 4];
            crate::traffic::write_buffer(
                &self.queue,
                &self.reflections.reflection_buffer[k],
                0,
                bytemuck::bytes_of(&u),
            );
        }
        // Each slot at its stride (`SHADOW_SLOT_STRIDE`).
        let mut slots = vec![0u8; (SHADOW_SLOT_STRIDE as usize) * SHADOW_SLOTS];
        for (i, slot) in shadow_slots.iter().enumerate() {
            let at = i * SHADOW_SLOT_STRIDE as usize;
            slots[at..at + std::mem::size_of::<ShadowPassUniform>()]
                .copy_from_slice(bytemuck::bytes_of(slot));
        }
        crate::traffic::write_buffer(&self.queue, &self.shadows.shadow_buffer, 0, &slots);
        WriteFrameUniformsOutputs { uniform, time: t }
    }
}

/// The main camera's material-map level of detail (`FrameUniform::texture_lod`):
/// under a temporal upscale (TAA or FSR resolving a `render`-sized scene into
/// a larger `history`) the gradients scaled by the render-to-output ratio, so
/// the maps are read at the level the output's pixels need, and half a level
/// sharper again, ramped in over the first quarter of the drop (FSR's advice
/// is a whole level), which the jittered history resolves. 1 (no bias)
/// otherwise: at full scale, supersampled, or without a temporal resolve.
fn texture_lod(render: (u32, u32), history: (u32, u32), taa: bool) -> [f32; 4] {
    let area = |(w, h): (u32, u32)| w.max(1) as f32 * h.max(1) as f32;
    let ratio = (area(render) / area(history)).sqrt();
    if !taa || ratio >= 1.0 {
        return [1.0, 0.0, 0.0, 0.0];
    }
    let bias = ratio.log2() - 0.5 * ((1.0 - ratio) * 4.0).min(1.0);
    [bias.exp2(), bias, 0.0, 0.0]
}

impl Renderer {
    /// The lit surfaces' shadow filter this frame: the quality's, soft at
    /// most on the compatibility tier (its sun's penumbra a fixed width).
    pub(super) fn shadow_filter(&self, scene: &RenderScene) -> crate::ShadowFilter {
        let f = scene.frame.quality.shadow_filter;
        if self.info.tier == crate::Tier::Full {
            f
        } else {
            f.min(crate::ShadowFilter::Soft)
        }
    }
}
