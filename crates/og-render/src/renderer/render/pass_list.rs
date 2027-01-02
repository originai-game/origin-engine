//! The frame's pass list (schedule.rs `frame_passes`): what each pass's
//! run depends on this frame, decided from the effects, the plans and
//! the stylise, and the post chain's targets made for it.

use super::*;

pub(super) struct PassListInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub effects: &'a FrameEffects,
    /// Data-driven pre-graph compute activation predicates (0 in pure 2D scenes).
    pub pre_graph: crate::graph::PreGraphPredicates,
    pub live_sky: bool,
    pub gi_probes: bool,
    pub grass_light: bool,
    pub coat_light: bool,
    pub particles: bool,
    pub puff_depth: bool,
    pub light_2d: bool,
    pub metaballs: bool,
    pub froxels: bool,
    pub aerial: bool,
    pub cascades: u32,
    pub far_shadow: bool,
    pub shelter_redraw: bool,
    pub lee_redraw: bool,
    pub ground_redraw: bool,
    pub local_shadows: &'a [frame::LocalShadow],
    pub probes: bool,
    pub reflections: u8,
    pub views: u32,
    pub glow: bool,
    pub clouds: bool,
    pub taa: bool,
    pub smaa_t2x: bool,
    /// What is drawn over the finished frame (after_graph.rs).
    pub after: schedule::AfterGraph,
    pub water_visible: bool,
}

impl Renderer {
    /// Decides the frame's pass list and makes the post chain for it.
    #[allow(clippy::too_many_lines)]
    pub(super) fn plan_pass_list(
        &mut self,
        PassListInputs {
            scene,
            camera,
            effects,
            pre_graph,
            live_sky,
            gi_probes,
            grass_light,
            coat_light,
            particles,
            puff_depth,
            light_2d,
            metaballs,
            froxels,
            aerial,
            cascades,
            far_shadow,
            shelter_redraw,
            lee_redraw,
            ground_redraw,
            local_shadows,
            probes,
            reflections,
            views,
            glow,
            clouds,
            taa,
            smaa_t2x,
            after,
            water_visible,
        }: PassListInputs<'_>,
    ) -> Vec<FramePass> {
        let post_fx = &scene.look.post;
        let st = &scene.look.stylise;
        let auto_exposure = matches!(camera.exposure, Exposure::Auto { .. });
        let bloom =
            (scene.frame.quality.bloom && post_fx.bloom.is_some_and(|b| b.intensity > 0.0)) || glow;
        let lens = post_fx.lens_distortion.filter(|l| l.amount != 0.0);
        let joins = self.plan_joins(scene, effects.prepass);
        let passes = schedule::frame_passes(
            &schedule::PassDecisions {
                pre_graph,
                live_sky,
                gi_probes,
                grass_light,
                coat_light,
                cascades,
                far_shadow,
                shelter: shelter_redraw || self.world.mesh_snow.active(),
                lee: lee_redraw,
                ground_heights: ground_redraw,
                local_shadows,
                prepass: effects.prepass,
                water_prepass: water_visible,
                ao: effects.ao_resolution(),
                gi: effects.gi.is_some(),
                depth_mips: effects.gi.is_some()
                    || effects
                        .ao
                        .is_some_and(|a| matches!(a.method, AoMethod::Auto | AoMethod::Gtao)),
                contact: effects.contact,
                probe_light: effects.probe_light,
                water_light: effects.water_light,
                particles,
                puff_depth,
                light_2d,
                metaballs,
                fluid_3d: effects.fluids_3d,
                probes,
                reflections,
                views,
                froxels,
                aerial,
                ssr: effects.ssr.is_some(),
                seams: self.world.terrain.get().is_some_and(|t| t.seams),
                joins,
                clouds,
                depth_bands: effects.depth_bands.is_some(),
                depth_bands_fit: effects.depth_bands.is_some_and(|b| b.fit),
                fog_of_war: effects.fog_of_war,
                glow,
                outline: effects.outline,
                outline_outside: scene.look.stylise.material.outline_place
                    != crate::OutlinePlace::Inside,
                outline_folds: scene.look.stylise.material.outline_folds > 0.0,
                outline_widest: effects.outline_widest,
                taa,
                dof: effects.dof.is_some(),
                motion_blur: effects.motion_blur.is_some(),
                screen_blur: effects.screen_blur.is_some(),
                lens_rain: effects.lens_rain.is_some(),
                custom_posts: effects.custom_posts.len() as u32,
                auto_exposure,
                glare: scene.look.post.exposure_meter.outside > 0.0
                    && self.air_roof(scene).is_some(),
                #[cfg(not(feature = "publish"))]
                telemetry_meter: self.post.exposure_hist.telemetry_requested(),
                bloom,
                compute_bloom: self.info.caps.contains(Caps::COMPUTE),
                bloom_levels: {
                    let (pw, ph) = self.history_size();
                    post::bloom_levels(pw, ph)
                },
                lens_flare: effects.lens_flare.is_some(),
                flare_sources: effects.flare_sources_on,
                smaa_t2x,
                paint: st.paint.is_some_and(|p| p.paints()),
                watercolor: st.paint.is_some_and(|p| p.watercolor.active()),
                print_tone: st.hatching.is_some() || st.ink.is_some() || self.plate_ink(scene),
                lines: st.hatching.is_some()
                    || st.halftone.is_some()
                    || st.ink.is_some()
                    || self.plate_ink(scene),
                lens: lens.is_some(),
                quantize: st.quantize.is_some(),
                fxaa: self.info.antialias == Antialias::Fxaa
                    && st.pixel.is_none()
                    && st.quantize.is_none()
                    && st.retro.is_none(),
                smaa: self.info.antialias == Antialias::Smaa
                    && st.pixel.is_none()
                    && st.quantize.is_none()
                    && st.retro.is_none(),
                // Under TAAU the frame after TAA is already the output's size.
                upscale: self.history_size() != (self.out_width, self.out_height),
                after,
            },
            self.info.caps,
        );
        // A look whose colours are its own (pixel art, a palette, a retro
        // look, no tone curve): its chain keeps them without the dither.
        let exact = st.pixel.is_some()
            || st.quantize.is_some()
            || st.retro.is_some()
            || post_fx.tonemap == crate::Tonemap::None;
        self.post.ensure_chain(&self.device, &passes, exact);
        passes
    }
}
