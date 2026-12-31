//! The frame's effects decisions: which screen-space effects run (AO, GI,
//! contact shadows, bent normals, outlines, depth of field, motion and
//! screen blur, lens flare, SSR, custom posts, depth bands), who
//! reads the motion vectors, and whether the depth prepass runs.

use super::*;

pub(super) struct DecideEffectsInputs<'a> {
    pub scene: &'a RenderScene,
    pub cam: &'a frame::CameraFrame,
    pub batches: &'a [Batch],
    pub skinned_batches: &'a [Batch],
    pub skinned: &'a SkinnedFrame,
    pub skinned_motion: Option<bool>,
    pub temporal: bool,
    pub taa_on: bool,
    pub volumetric_fog: &'a Option<crate::volumetric::Medium>,
    pub particle_frame: &'a particles_gpu::ParticleFrame,
    pub scene_water: &'a [crate::WaterBody],
    /// An instance's previous transform is not its own
    /// ([`instances::Sorted::objects_moved`]).
    pub objects_moved: bool,
}

pub(super) struct FrameEffects {
    pub ao: Option<AmbientOcclusion>,
    pub gi: Option<crate::ssgi::ScreenSpaceGlobalIllumination>,
    pub ao_target: bool,
    pub contact: bool,
    /// Some pass writes a layer of the AO's array, which the lit passes bind.
    pub ao_array: bool,
    /// The camera's opaque surfaces read the field's light from the screen
    /// (`post/probe_light.rs`).
    pub probe_light: bool,
    /// The water in the prepass reads it so too.
    pub water_light: bool,
    pub bent: bool,
    pub outline: bool,
    /// The widest outline the frame can draw, in pixels.
    pub outline_widest: f32,
    pub dof: Option<DepthOfField>,
    pub motion_blur: Option<MotionBlur>,
    pub screen_blur: Option<ScreenBlur>,
    pub lens_rain: Option<crate::LensRain>,
    pub lens_flare: Option<crate::LensFlare>,
    pub flare_sources_on: bool,
    pub fluids_3d: bool,
    pub depth_bands: Option<DepthBands>,
    /// The scene's fog of war is drawn (`post/sight.rs`).
    pub fog_of_war: bool,
    pub ssr: Option<ssr::ScreenSpaceReflections>,
    pub custom_posts: Vec<usize>,
    pub motion_read: bool,
    pub ui_depth: bool,
    pub prepass: bool,
    /// Under TAA or motion blur, whether an instance moved since the frame
    /// before (its previous transform is not its own, or debris moves):
    /// without, its previous records are the instances' own and are not
    /// built (draw_frame.rs `previous_valid`).
    pub instances_moved: bool,
    /// The effects drawn as a lit medium read the froxel light grid
    /// (froxel_light.rs, froxel_light.wgsl `froxel_light`): the volumetric
    /// pass fills it where it can (pass_volumetric.rs), with no fog too.
    pub froxel_light: bool,
}

fn gtao(ao: Option<AmbientOcclusion>) -> bool {
    !matches!(
        ao.map(|a| a.method),
        Some(AoMethod::Ssao | AoMethod::Screen)
    )
}

impl FrameEffects {
    pub(super) fn gtao(&self) -> bool {
        gtao(self.ao)
    }

    pub(super) fn ao_resolution(&self) -> Option<AoResolution> {
        self.gi
            .map(|g| g.resolution)
            .or(self.ao.map(|a| a.resolution))
    }
}

impl Renderer {
    /// Whether the AO passes draw bent normals for `ao` and `gi`.
    fn bends(
        &self,
        ao: Option<AmbientOcclusion>,
        gi: Option<crate::ssgi::ScreenSpaceGlobalIllumination>,
    ) -> bool {
        gi.is_none()
            && ao.is_some_and(|a| matches!(a.method, AoMethod::Auto | AoMethod::Gtao))
            && !self.info.without.contains(LitFeatures::GI)
    }

    /// `ao` and `gi` once every pipeline that draws them is made, until then
    /// those of the frame before. All the light but the lamps' and the sun's
    /// is multiplied by what these passes write, and a pass skipped leaves
    /// its target black.
    fn shown_ao(
        &mut self,
        ao: Option<AmbientOcclusion>,
        gi: Option<crate::ssgi::ScreenSpaceGlobalIllumination>,
    ) -> crate::renderer::history::AoShown {
        let waits = crate::deferred::waits();
        let resolution = gi.map(|g| g.resolution).or(ao.map(|a| a.resolution));
        let made = match resolution {
            Some(r) if self.awaiting_display || !waits => {
                (self.post).ao_ahead(r, gi.is_some(), self.bends(ao, gi), gtao(ao))
            }
            _ => true,
        };
        if made || waits {
            self.temporal.ao_shown = Some((ao, gi));
        }
        self.temporal.ao_shown.unwrap_or((ao, gi))
    }

    /// The water of the falls' mist the wind drove at a glass that looks along
    /// `forward` in the last frame (m³ to each m² and second): none where it
    /// blows the mist away from it.
    pub(super) fn lens_mist(&self, forward: glam::Vec3) -> f32 {
        let driven = self
            .world
            .water
            .get()
            .map_or(glam::Vec3::ZERO, |w| w.driven());
        (-driven.dot(forward)).max(0.0)
    }

    /// Whether water may strike the lens: it rains, or a fall's mist gathers
    /// on it into beads.
    pub(super) fn lens_struck(&self, scene: &RenderScene, forward: glam::Vec3) -> bool {
        let sky = &scene.atmosphere;
        sky.surface_weather
            .or(sky.falling)
            .is_some_and(|w| w.rain > 0.0)
            || crate::post::lens_rain::beads(self.lens_mist(forward))
    }

    /// The rain on the frame's lens: its drops land where the weather's rain
    /// does (post/lens_rain.rs). None on a dry one.
    pub(super) fn frame_lens_rain(
        &self,
        scene: &RenderScene,
        orthographic: bool,
        forward: glam::Vec3,
    ) -> Option<crate::LensRain> {
        scene.look.post.lens_rain.filter(|l| {
            l.amount > 0.0
                && !orthographic
                && self.info.tier == Tier::Full
                && self.info.caps.contains(Caps::COMPUTE)
                && (self.lens_struck(scene, forward)
                    || (self.post.lens_rain).wet(scene.frame.tick, scene.frame.tick_rate))
        })
    }

    /// Decides the frame's effects and its depth prepass.
    #[allow(clippy::too_many_lines)]
    pub(super) fn decide_effects(
        &mut self,
        DecideEffectsInputs {
            scene,
            cam,
            batches,
            skinned_batches,
            skinned,
            skinned_motion,
            temporal,
            taa_on,
            volumetric_fog,
            particle_frame,
            scene_water,
            objects_moved,
        }: DecideEffectsInputs<'_>,
    ) -> FrameEffects {
        let post_fx = &scene.look.post;
        let fluids_3d = scene
            .world
            .fluids_3d
            .iter()
            .any(|f| !f.particles.is_empty() || f.visual.is_some());
        // Screen-space 3D passes (AO, GI, contact shadows, outlines, DoF, SSR)
        // read the depth/normal prepass; skip them on pure 2D / UI-only scenes
        // where no 3D geometry exists so they never force a 4-MRT prepass or
        // allocate fullscreen contact mask buffers.
        let has_3d_geometry = !batches.is_empty()
            || !skinned_batches.is_empty()
            || !scene.world.terrains.is_empty()
            || !scene.world.terrain_stamps.is_empty()
            || !scene.world.scatters.is_empty()
            || !scene.world.grass.is_empty()
            || !scene.objects.crowds.is_empty()
            || !scene.objects.impostors.is_empty()
            || !scene.objects.debris.is_empty()
            || !scene_water.is_empty()
            || fluids_3d;
        // The quality's resolution, where it sets one, over the scene's.
        let ao = post_fx
            .ao
            .filter(|a| {
                has_3d_geometry
                    && scene.frame.quality.ambient_occlusion
                    && a.intensity > 0.0
                    && a.radius > 0.0
            })
            .map(|a| AmbientOcclusion {
                resolution: scene.frame.quality.ao_resolution.unwrap_or(a.resolution),
                ..a
            });
        // Screen-space GI (ssgi.rs), the field's near-field bounce where
        // the quality draws it, in the AO passes' place: its targets hold
        // the AO too, at the GI's resolution when both are on. Its denoiser
        // is compute (gi_denoise.rs): a device without draws none.
        let gi = post_fx
            .gi
            .filter(|g| {
                has_3d_geometry
                    && scene.frame.quality.global_illumination
                    && scene.frame.quality.ssgi
                    && g.intensity > 0.0
                    && self.runs(FramePass::GiDenoise)
            })
            .map(|g| crate::ssgi::ScreenSpaceGlobalIllumination {
                intensity: g.intensity,
                resolution: scene
                    .frame
                    .quality
                    .ao_resolution
                    .or(post_fx.ao.map(|a| a.resolution))
                    .unwrap_or(AoResolution::Half),
            });
        let ao = ao.map(|a| AmbientOcclusion {
            resolution: gi.map_or(a.resolution, |g| g.resolution),
            ..a
        });
        let (ao, gi) = self.shown_ao(ao, gi);
        // The AO passes run (for the AO, the GI or both).
        let ao_target = ao.is_some() || gi.is_some();
        // Screen-space contact shadows for the sun and the shadowed point
        // and spot lights (contact.wgsl, `post/contact.rs`): they resolve the centimetres
        // where a caster meets its receiver, which a local shadow map's
        // texels (a few centimetres at a few metres) cannot. Their masks
        // use their own array layer, so GI never displaces the shadows.
        // The sun takes them too (lights_stage.rs).
        let sun = &scene.lighting.light;
        let contact = has_3d_geometry
            && self.runs(FramePass::Contact)
            && scene.frame.quality.contact_shadows
            && ((sun.cast_shadows && sun.intensity > 0.0)
                || scene
                    .frame
                    .quality
                    .shadowed_lights
                    .min(self.info.shadowed_lights)
                    > 0
                    && scene
                        .lighting
                        .lights
                        .iter()
                        .any(|l| l.cast_shadows && !matches!(l.kind, LightKind::Rect { .. })));
        // The field's light for the camera's opaque surfaces, gathered on
        // the screen where a prepass is drawn (below).
        let field = post_fx.gi.is_some_and(|g| g.intensity > 0.0)
            && scene.frame.quality.global_illumination
            && !self.info.without.contains(LitFeatures::GI);
        let water_light = field && !scene_water.is_empty() && self.runs(FramePass::WaterLight);
        // GTAO's bent normals for the field's gather (fxpost.wgsl
        // `fs_gtao_bent`): the AO layer holds them in gba, where screen
        // GI's bounce would be, so screen GI takes their place. Contact
        // shadows are separate.
        let bent = self.bends(ao, gi);
        // The style's outline also lines what no batch draws: the terrain
        // and scattered copies (lighting.wgsl outline_bytes).
        let summary = self.rw.phases.summary();
        let outline = has_3d_geometry
            && (post_fx.outline.is_some()
                || scene.look.stylise.material.outline_width > 0.0
                || summary.any_outline
                || skinned_batches
                    .iter()
                    .any(|b| !b.transparent && self.rw.cache.materials[b.material].outline));
        // The widest line, for the jump flood's reach (post::jfa_first): the
        // post outline's, the style's and each drawn material's, a styled
        // line grown up to its near cap (lighting.wgsl style_line_width).
        let style = &scene.look.stylise.material;
        let grow = if style.outline_distance > 0.0 {
            style.outline_near_cap.clamp(1.0, 4.0)
        } else {
            1.0
        };
        let material_widest = skinned_batches
            .iter()
            .filter(|b| !b.transparent)
            .map(|b| self.rw.cache.materials[b.material].outline_width)
            .fold(
                style
                    .outline_width
                    .clamp(0.0, 31.0)
                    .max(summary.widest_outline),
                f32::max,
            );
        let outline_widest = if outline {
            (material_widest * grow)
                .max(post_fx.outline.map_or(0.0, |o| o.width.max(0.0)))
                .min(31.875)
        } else {
            0.0
        };
        let dof = post_fx.depth_of_field.filter(|_| has_3d_geometry);
        let motion_blur = post_fx.motion_blur;
        let screen_blur = post_fx.screen_blur.filter(|b| b.strength != 0.0);
        let lens_rain = self
            .frame_lens_rain(scene, cam.orthographic, cam.forward)
            .filter(|_| self.post.lens_rain.shown());
        // Lens flare (post/flare.rs), after bloom. The sun's and the
        // lights' own flares, seen by a perspective 3D camera, read the
        // prepass depth for their occlusion.
        let lens_flare = post_fx.lens_flare.filter(|f| f.intensity > 0.0);
        let flare_sources_on = !cam.orthographic && lens_flare.is_some();
        let depth_bands = scene.look.stylise.depth_bands.filter(|b| b.count >= 2);
        let fog_of_war = scene.look.fog_of_war.as_ref().filter(|f| f.drawn());
        // On the ground it reads each pixel's surface from the prepass.
        let fog_depth = fog_of_war.is_some_and(|f| f.plane == crate::SightPlane::Ground);
        let fog_of_war = fog_of_war.is_some();
        // Ink or hatching on depth edges reads the prepass in the lines
        // pass, a canvas, hatching or halftone on surfaces in the paint or
        // lines pass.
        let ink_depth = scene.look.stylise.depth_edges();
        // Screen-space reflections, traced through the prepass before the
        // main pass (ssr.rs).
        let ssr = self.frame_ssr(scene).filter(|_| has_3d_geometry);
        // Custom post passes (post_custom.rs) that compiled; they read the
        // prepass's depth and normals.
        let custom_posts = self.custom_posts.prepare(&self.device, scene);
        // Whether anything reads the prepass's motion vectors this frame:
        // TAA (and the temporal upscalers), motion blur, the reflections'
        // temporal pass (ssr.wgsl `ssr_velocity`), screen-space GI's
        // reprojection (ssgi.wgsl) and a custom post pass, which binds the
        // whole prepass target.
        let motion_read = temporal
            || motion_blur.is_some()
            || ssr.is_some()
            || gi.is_some()
            || !custom_posts.is_empty();
        let ui_depth = scene
            .ui
            .paint
            .rounds
            .iter()
            .any(|r| r.invert == og_draw::paint::ROUND_DEPTH);
        // Walked once, every instance: a still town's 94,784 compared twice
        // a frame was a tenth of its render call. Open to SSR/SSGI too so
        // moving objects carry valid motion vectors even without TAA.
        let instances_moved = (taa_on || motion_blur.is_some() || ssr.is_some() || gi.is_some())
            && (objects_moved || crate::debris::moving(scene));
        let wind_animated = scene.atmosphere.wind.is_some_and(|w| w.strength > 0.0)
            && (!scene.world.grass.is_empty()
                || !scene.world.scatters.is_empty()
                || summary.any_foliage);
        let custom_displaced = summary.any_shader;
        let prepass = !custom_posts.is_empty()
            || ao_target
            || contact
            || ssr.is_some()
            // Volumetric fog reads each pixel's depth.
            || volumetric_fog.is_some()
            // So does the physical sky's air where its volume is drawn
            // (aerial.rs): the lit surfaces then march none of their own.
            || (crate::aerial::wanted(scene) && !cam.orthographic && self.runs(FramePass::Aerial))
            || depth_bands.is_some()
            || fog_depth
            || ink_depth
            || scene.look.stylise.on_surfaces()
            // The painterly filter's object edges and detail, and the
            // Ben-Day dots' facing (halftone_faces), where meshes
            // are drawn (a 2D scene's prepass would hold nothing).
            || ((scene.look.stylise.paint.is_some_and(|p| p.detail_aware())
                    // The watercolour wash's outer boundaries (object
                    // edges, silhouettes, creases), where its rim pools
                    // and its dry brush skips.
                    || scene.look.stylise.paint.is_some_and(|p| p.watercolor.edges())
                    || scene.look.stylise.halftone_faces())
                && !(batches.is_empty() && skinned_batches.is_empty()))
            || outline
            || dof.is_some()
            || motion_blur.is_some()
            || flare_sources_on
            || particle_frame.needs_depth
            // Water and 3D fluids read the depth below them.
            || !scene_water.is_empty()
            || fluids_3d
            // The UI paint's depth-tested rounds (paint::ROUND_DEPTH).
            || ui_depth
            // Depth-aware cloud raymarching and bilateral over-opaque compositing
            // need scene linear depth whenever clouds coexist with 3D geometry.
            || (CloudsPass::runs(scene)
                && !(batches.is_empty()
                    && skinned_batches.is_empty()
                    && scene.world.terrains.is_empty()))
            // TAA's motion vectors of what moved besides the camera (GPU
            // culling and the meshlet path carry the previous transforms
            // too: cull_gpu.rs `previous`).
            || (taa_on
                && (skinned_motion == Some(true)
                    || summary.any_simulated
                    || !skinned.garments.is_empty()
                    || skinned.baked_moved
                    || instances_moved
                    || wind_animated
                    || custom_displaced));
        // It follows the prepass rather than ask for one of its own: without
        // one the fragments gather.
        let probe_light = field && has_3d_geometry && prepass && self.runs(FramePass::ProbeLight);
        // Every effect below reads the prepass's depth, normals or motion:
        // a frame an opaque plate covers draws none of them, nor does a
        // device that cannot draw the prepass (schedule.rs `PASSES`).
        let prepass_runs = self.runs(FramePass::Prepass);
        if self.has_opaque_plate_over(scene) || !prepass_runs {
            return FrameEffects {
                ao: None,
                gi: None,
                ao_target: false,
                contact: false,
                ao_array: false,
                probe_light: false,
                water_light: false,
                bent: false,
                outline: false,
                outline_widest: 0.0,
                dof: None,
                motion_blur: None,
                screen_blur,
                lens_rain: None,
                lens_flare: None,
                flare_sources_on: false,
                fluids_3d: false,
                depth_bands: None,
                fog_of_war: false,
                ssr: None,
                custom_posts: if prepass_runs {
                    custom_posts
                } else {
                    Vec::new()
                },
                motion_read: false,
                ui_depth,
                prepass: ui_depth,
                instances_moved: false,
                froxel_light: particle_frame.effect_meshes.volumes(),
            };
        }
        FrameEffects {
            ao,
            gi,
            ao_target,
            contact,
            ao_array: ao_target || contact || probe_light,
            probe_light,
            water_light,
            bent,
            outline,
            outline_widest,
            dof,
            motion_blur,
            screen_blur,
            lens_rain,
            lens_flare,
            flare_sources_on,
            fluids_3d,
            depth_bands,
            fog_of_war,
            ssr,
            custom_posts,
            motion_read,
            ui_depth,
            prepass,
            instances_moved,
            froxel_light: particle_frame.effect_meshes.volumes(),
        }
    }
}
