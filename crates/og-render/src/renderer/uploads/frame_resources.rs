//! The shadow atlas, the reflection atlas and the environment a frame's
//! scene asks for.

use super::*;

impl Renderer {
    /// Fits the shadow atlas (shadow_atlas.rs) and the light cookies'
    /// array to the frame of `scene`: the atlas's
    /// cascades ([`Self::frame_cascades`]), the weather occlusion map's
    /// layers while the scene's surface weather has shelter, the far static
    /// view's square with the quality's far shadows, and room for the
    /// local views its shadowed lights could take (never shrinking). The
    /// atlas is made again, and with it the views' caches and the frame
    /// groups, when that changes.
    pub(crate) fn fit_shadow_atlas(&mut self, scene: &RenderScene) {
        // The cookies' array, bound beside the atlas (area.rs).
        if self.shadows.cookies.fit(&self.device, scene) {
            self.lights.environment = None;
        }
        // Only the weather on surfaces reads it (RenderDesc::without).
        let shelter = scene
            .atmosphere
            .shelter()
            .filter(|_| !self.info.without.contains(LitFeatures::SURFACE_WEATHER))
            .map_or(0, |s| 2 + u32::from(s.sways));
        let lee = shelter > 0 && scene.atmosphere.lee(None).is_some();
        let cascades = self.frame_cascades(scene);
        let far = scene.frame.quality.far_shadows;
        // Every shadowed light of the scene's, within the frame's budget.
        let lights = scene
            .frame
            .quality
            .shadowed_lights
            .min(self.info.shadowed_lights) as usize;
        let views: Vec<usize> = scene
            .lighting
            .lights
            .iter()
            .filter(|l| l.cast_shadows && self.kept_kind(l))
            .map(|l| match l.kind {
                LightKind::Point => 6 + usize::from(l.range > crate::frame::CLOSE_FROM),
                LightKind::Spot { .. } => 1,
                LightKind::Rect { two_sided, .. } => 1 + two_sided as usize,
            })
            .collect();
        let tiles =
            crate::shadow_atlas::tiles_wanted(&views, lights).max(self.shadows.atlas.tiles());
        let atlas = &self.shadows.atlas;
        if (atlas.cascades, (atlas.shelter, atlas.lee), atlas.far)
            == (cascades, (shelter, lee), far)
            && atlas.tiles() == tiles
        {
            return;
        }
        self.shadows.atlas = ShadowAtlas::new(
            &self.device,
            atlas.side,
            cascades,
            (shelter, lee),
            far,
            tiles,
        );
        self.forget_shadow_atlas();
    }

    /// What was drawn into the shadow atlas is gone (it was made again):
    /// the views' caches, the shelter map's key and the frame groups that
    /// bound it.
    pub(crate) fn forget_shadow_atlas(&mut self) {
        self.shadows.shelter_held = None;
        self.shadows.lee_key = None;
        self.shadows.shadow_cache.forget_layers();
        self.shadows.shadow_cache_maps.clear();
        self.lights.environment = None;
    }

    /// Fits the reflection atlas (reflection_atlas.rs) to the frame's
    /// quality: its probe layers and side. The atlas is made again when
    /// they change, and with it the environment and the frame groups, every
    /// probe's capture and the live sky's.
    pub(crate) fn fit_reflection_atlas(&mut self, scene: &RenderScene) {
        let (probes, size) =
            reflection_atlas::ReflectionAtlas::fit(&scene.frame.quality, &self.info);
        let atlas = &self.lights.reflections;
        if (atlas.probes, atlas.layers.size) == (probes, size) {
            return;
        }
        self.lights.reflections =
            reflection_atlas::ReflectionAtlas::new(&self.device, probes, size);
        self.probes.forget_layers();
        self.sky.sky_capture = None;
        self.lights.baked_environment = None;
        self.lights.environment = None;
    }

    /// The cascades a frame of `scene` draws: its quality's count within
    /// the renderer's ([`crate::RenderInfo::shadow_cascades`]), at least one.
    pub(crate) fn frame_cascades(&self, scene: &RenderScene) -> u32 {
        scene
            .frame
            .quality
            .shadow_cascades
            .min(self.info.shadow_cascades)
            .max(1)
    }

    /// (Re)generates the image-based lighting when the sky, or the
    /// environment map that replaces it, changed.
    /// The environment map a frame draws with, when it is uploaded, and the
    /// map it blends towards (its index and drawn weight) while that is
    /// uploaded too and the weight moves off the first
    /// (`EnvironmentBlend::drawn_weight`).
    fn drawn_environment(
        &self,
        scene: &RenderScene,
    ) -> Option<(crate::EnvironmentMap, Option<(usize, f32)>)> {
        let live = |i: usize| {
            self.rw
                .cache
                .environment_maps
                .get(i)
                .is_some_and(Option::is_some)
        };
        let map = scene
            .lighting
            .environment_map
            .filter(|m| live(m.map.index()))?;
        let blend = map
            .blend
            .filter(|b| live(b.to.index()))
            .map(|b| (b.to.index(), b.drawn_weight()))
            .filter(|b| b.1 > 0.0);
        Some((map, blend))
    }

    /// What the lit image's alpha is times to be the fraction of a pixel to
    /// tone map, which `sprites` drawn as given, a camera's plate and a
    /// background of its own lower; 0: all of it. A halftone in the shade
    /// keeps the alpha's upper half (lighting.wgsl `sunlit_alpha`).
    pub(crate) fn tone_mapped(&self, scene: &RenderScene, sprites: bool) -> f32 {
        if !sprites && !self.has_plate(scene) && !self.authored_environment(scene) {
            0.0
        } else if scene.look.stylise.prints_shadow() {
            2.0
        } else {
            1.0
        }
    }

    /// The sky pass's uniform for this frame: the background's blurriness
    /// and the map it draws (`SkyParams`).
    pub(crate) fn authored_environment(&self, scene: &RenderScene) -> bool {
        matches!(scene.lighting.background(), Background::Sky)
            && self.drawn_environment(scene).is_some_and(|(m, blend)| {
                !scene.environment_maps()[m.map.index()]
                    .background
                    .is_empty()
                    || blend
                        .is_some_and(|(i, _)| !scene.environment_maps()[i].background.is_empty())
            })
    }

    pub(crate) fn write_sky_params(&mut self, scene: &RenderScene) {
        let map = self.drawn_environment(scene).map(|(m, blend)| SkyMap {
            rotation: m.rotation,
            scale: m.background_intensity.max(0.0),
            blend: blend.map_or(0.0, |b| b.1),
            tone_mapped: {
                let tone =
                    |i: usize| u32::from(scene.environment_maps()[i].background.is_empty()) as f32;
                let first = tone(m.map.index());
                blend.map_or(first, |(i, w)| first + (tone(i) - first) * w)
            },
            background_levels: {
                let levels = |i: usize| {
                    u32::BITS - scene.environment_maps()[i].background_size.leading_zeros()
                };
                [levels(m.map.index()), blend.map_or(0, |(i, _)| levels(i))]
            },
        });
        let mut params = SkyParams::new(&scene.lighting.environment, map);
        if !scene.lighting.reflection_probes.is_empty() {
            // The LUT tick is ignored on cube faces (sky.wgsl).
            self.probes.sky_params = crate::shadow_cache::hash_words(
                bytemuck::cast_slice::<_, u32>(std::slice::from_ref(&params))
                    .iter()
                    .copied(),
            );
        }
        params.lut = [
            self.sky.sky_lut.baked_altitude_km(),
            scene.frame.tick as f32,
            0.0,
            0.0,
        ];
        crate::traffic::write_buffer(
            &self.queue,
            &self.sky.sky_params,
            0,
            bytemuck::bytes_of(&params),
        );
    }

    pub(crate) fn ensure_environment(&mut self, scene: &RenderScene) {
        let sky = &scene.lighting.environment.sky;
        let drawn = self.drawn_environment(scene);
        let map = drawn.map(|d| d.0);
        let blend = drawn.and_then(|d| d.1);
        // The per-pixel sky without an environment map is live: captured
        // as it is drawn, a slice a frame (sky_capture.rs).
        let live = map.is_none() && matches!(scene.lighting.background(), Background::Procedural);
        if !live {
            self.sky.sky_capture = None;
        }
        let key = match map {
            None if live => EnvironmentKey::Live,
            Some(m) => EnvironmentKey::Map {
                scene: scene.id(),
                map: m.map.index(),
                revision: self.rw.cache.environment_map_revisions[m.map.index()],
                rotation: m.rotation.to_bits(),
                background: m.background_intensity.to_bits(),
                blend: blend
                    .map(|(i, w)| (i, self.rw.cache.environment_map_revisions[i], w.to_bits())),
            },
            None => EnvironmentKey::Sky(*sky),
        };
        // Ensure cloud noise fields exist and match the current `Clouds.seed`
        // (submitted before the frame's commands in draw_frame.rs); rebuild
        // the sky bind group the first frame full textures are allocated.
        if let Some(c) = &scene.atmosphere.clouds {
            if self
                .sky
                .cloud_noise
                .ensure(&self.device, &self.queue, c.seed)
            {
                self.lights.environment = None;
            }
            // The seed changes the sampled textures, not the atmosphere rows.
            if !self.sky.cloud_noise.drawn()
                && let Some(capture) = &mut self.sky.sky_capture
            {
                capture.restart();
            }
        }
        if !scene.objects.worn.is_empty()
            && self.lights.worn.grow_and_write(
                &self.device,
                &self.queue,
                "worn things",
                bytemuck::cast_slice(&scene.objects.worn),
            )
        {
            self.lights.environment = None;
        }
        // The puffs' optical depth towards the sun lies in the same map
        // (particles/puff_depth.rs), with clouds or without.
        if self.runs(FramePass::PuffDepth)
            && crate::particles::puff_depth::wanted(scene)
            && self.sky.cloud_shadow.hold(&self.device)
        {
            self.lights.environment = None;
        }
        // The clouds' shadow on the world (clouds/shadow.rs): planned every
        // frame, baked when the layer or the sun moved it; the first frame
        // with one makes its map, and the frame groups again. Baked by
        // compute: without it the clouds cast none.
        {
            let render_s = scene.frame.render_time_s();
            let procedural = matches!(scene.lighting.background(), Background::Procedural);
            // The clouds' own shadow is baked under any sky; the world
            // takes it under the procedural one.
            let clouds = scene
                .atmosphere
                .clouds
                .as_ref()
                .filter(|_| self.info.caps.contains(crate::Caps::COMPUTE))
                .map(|c| (c, render_s, c.key_direction(scene), procedural));
            let made = self.sky.cloud_shadow.made();
            self.sky.cloud_shadow.update(
                &self.device,
                &self.queue,
                clouds,
                crate::clouds::CloudQuality::of(&scene.frame.quality),
                &self.sky.cloud_noise,
                &self.lights.frame_buffer,
            );
            if !made && self.sky.cloud_shadow.made() {
                self.lights.environment = None;
            }
        }
        // The aurora's curtains follow the clock every frame; the first
        // frame with one makes its texture, and the sky group again.
        if let Some(a) = &scene.atmosphere.aurora {
            let made = self.sky.aurora_map.made();
            self.sky
                .aurora_map
                .update(&self.device, &self.queue, a, scene);
            if !made {
                self.lights.environment = None;
            }
        }
        if self.info.caps.contains(crate::Caps::COMPUTE)
            && matches!(scene.lighting.background(), Background::Procedural)
        {
            let viewer_y = scene.frame.camera.position.y + scene.frame.origin.y;
            if self
                .sky
                .sky_lut
                .update(&self.device, &self.queue, sky, viewer_y)
            {
                self.lights.environment = None;
            }
        }
        let dirty = self.lights.baked_environment != Some(key);
        if !dirty
            && self
                .lights
                .environment
                .as_ref()
                .is_some_and(|(k, ..)| *k == key)
        {
            return;
        }
        // The bake's pipelines may not be ready: the frame groups are made
        // over the cubes as they are, and a later frame bakes them
        // (gpu/deferred.rs).
        let baking = dirty && self.lights.ibl.ready(map.is_some());
        let view = |i: usize| {
            &self.rw.cache.environment_maps[i]
                .as_ref()
                .expect("filtered above")
                .view
        };
        match map.filter(|_| baking) {
            Some(m) => {
                let first = &scene.environment_maps()[m.map.index()].irradiance;
                let irradiance = match blend {
                    Some((i, w)) => environment::mix_irradiance(
                        first,
                        &scene.environment_maps()[i].irradiance,
                        w,
                    ),
                    None => *first,
                };
                self.lights.ibl.generate_map(
                    &self.device,
                    &self.queue,
                    &self.lights.reflections.layers,
                    view(m.map.index()),
                    blend.map(|(i, w)| (view(i), w)),
                    &irradiance,
                    m.rotation,
                    m.background_intensity.max(0.0),
                )
            }
            None if baking => self.lights.ibl.generate(
                &self.device,
                &self.queue,
                &self.lights.reflections.layers,
                sky,
            ),
            None => {}
        }
        // The environment's layer and harmonics are the sky without its
        // clouds again: the live sky captures it whole the next frame.
        if baking {
            self.lights.baked_environment = Some(key);
            if let Some(c) = &mut self.sky.sky_capture {
                c.restart();
            }
        }
        let ibl = self.lights.ibl.views();
        let group = self.frame_group(
            "frame",
            &self.shared.frame_layout,
            FrameGroupParts {
                uniform: self.lights.frame_buffer.as_entire_binding(),
                lights: &self.lights.light_tables,
                // The main camera's reflections (ssr.rs; `Frame.ssr` switches
                // them, off in the planar reflections' uniforms).
                ssr: self.ssr.frame_view(),
            },
        );
        let reflection_group = (0..self.reflections.reflection_buffer.len()).map(|k| {
            self.frame_group(
                "frame (planar reflection)",
                &self.shared.frame_layout,
                FrameGroupParts {
                    uniform: self.reflections.reflection_buffer[k].as_entire_binding(),
                    lights: &self.reflections.reflection_light_tables[k],
                    ssr: self.ssr.frame_view(),
                },
            )
        });
        let reflection_group = reflection_group.collect();
        let background = |i: usize| {
            let gpu = self.rw.cache.environment_maps[i]
                .as_ref()
                .expect("loaded above");
            gpu.background.as_ref().map_or(&gpu.view, |(_, view)| view)
        };
        let sky_group = bind_group(
            &self.device,
            "sky",
            &self.sky.sky_layout,
            &[
                wgpu::BindingResource::TextureView(&ibl.sky),
                wgpu::BindingResource::TextureView(&self.sky.cloud_noise.view),
                wgpu::BindingResource::Sampler(&self.sky.cloud_noise.sampler),
                self.sky.sky_params.as_entire_binding(),
                wgpu::BindingResource::TextureView(
                    map.map_or(&ibl.sky, |m| background(m.map.index())),
                ),
                wgpu::BindingResource::TextureView(blend.map_or(&ibl.sky, |b| background(b.0))),
                wgpu::BindingResource::TextureView(&self.sky.aurora_map.view),
                wgpu::BindingResource::TextureView(&self.sky.cloud_noise.detail),
                wgpu::BindingResource::TextureView(&self.sky.cloud_noise.map),
                wgpu::BindingResource::TextureView(&self.sky.cloud_shadow.light),
                wgpu::BindingResource::TextureView(&self.sky.sky_lut.view),
                wgpu::BindingResource::TextureView(&self.sky.cloud_shadow.bounds.view),
            ],
        );
        self.lights.environment = Some((key, group, sky_group, reflection_group));
        if live && self.sky.sky_capture.is_none() {
            crate::deferred::Start::start(self.sky.sky_look_pipeline.single());
            self.sky.sky_capture = Some(crate::sky_capture::SkyCapture::new(
                &self.device,
                &self.queue,
                &self.lights.ibl,
                self.lights.reflections.layers.size,
            ));
        }
    }
}
