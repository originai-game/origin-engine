//! The frame's render graph prepared for its pass list (post/graph.rs):
//! its targets' sizes and formats from the frame's decisions, and the
//! tables and textures its post passes bind (the grading table, the
//! stylise palette, canvas and conformed colours).

use super::*;

pub(super) struct PrepareGraphInputs<'a> {
    pub scene: &'a RenderScene,
    pub effects: &'a FrameEffects,
    pub fog_depth: bool,
    pub passes: Vec<FramePass>,
    pub taa: bool,
    pub reactive: bool,
    pub lightmap_size: (u32, u32),
    pub lightdir_on: bool,
    pub gtao: bool,
    pub scene_water: &'a [crate::WaterBody],
    pub distortion: bool,
    pub transmission: bool,
    pub fluids: usize,
    pub reflections: &'a [camera::PlanarReflection],
    pub object_space: bool,
    pub oit_mode: Option<oit::Oit>,
    pub fx_half: bool,
    pub diffusion: bool,
    pub adjusted: bool,
    pub lut_index: Option<usize>,
    pub stylise_key: u64,
}

impl Renderer {
    /// Prepares the render graph for the frame's passes.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_graph(
        &mut self,
        PrepareGraphInputs {
            scene,
            effects,
            fog_depth,
            passes,
            taa,
            reactive,
            lightmap_size,
            lightdir_on,
            gtao,
            scene_water,
            distortion,
            transmission,
            fluids,
            reflections,
            object_space,
            oit_mode,
            fx_half,
            diffusion,
            adjusted,
            lut_index,
            stylise_key,
        }: PrepareGraphInputs<'_>,
    ) -> Result<(), RenderError> {
        let st = &scene.look.stylise;
        let FrameEffects {
            gi,
            ssr,
            bent,
            fluids_3d,
            ui_depth,
            prepass,
            ..
        } = *effects;
        // The fog of war's cells, before the graph binds their texture.
        if let Some(fog) = scene.look.fog_of_war.as_ref().filter(|f| f.drawn()) {
            self.post.sight.update(&self.device, &self.queue, fog);
        }
        // The grading table bound: the adjusted one, the scene's, or none.
        let (lut_key, lut_view) = match (self.post.adjusted_lut().filter(|_| adjusted), lut_index) {
            (Some(view), _) => (Some((0, 0)), view),
            (None, Some(i)) => (
                Some((scene.id(), i)),
                &self.rw.cache.luts[i].as_ref().expect("checked above").0,
            ),
            (None, None) => (None, &self.post.identity_lut),
        };
        // The stylise passes' palette and canvas.
        let palette_view = st
            .quantize
            .and_then(|q| q.palette)
            .and_then(|p| self.rw.cache.palettes.get(p.index()))
            .and_then(Option::as_ref)
            .unwrap_or(&self.shared.default_white);
        let canvas_view = st
            .paint
            .and_then(|p| p.canvas)
            .and_then(|t| self.rw.cache.textures.get(t.index()))
            .map_or(&self.shared.default_white, |g| &g.view);
        self.graph
            .prepare(
                &self.device,
                passes,
                &post::GraphConfig {
                    width: self.width,
                    height: self.height,
                    post: self.history_size(),
                    chain_format: self.post.chain_format(),
                    cloud_depth_format: crate::clouds::cloud_depth_format(self.info.caps),
                    cloud_texel: crate::clouds::texel_of(&scene.frame.quality),
                    rgb_hdr_format: self.post.rgb_hdr_format,
                    samples: self.samples,
                    taa,
                    fsr: self.will_use_fsr(scene, taa),
                    reactive,
                    lightmap: lightmap_size,
                    lightdir: lightdir_on,
                    gtao,
                    gi: gi.is_some(),
                    ssr: ssr.is_some(),
                    bent,
                    seams: self.world.terrain.get().is_some_and(|t| t.seams),
                    joins: self.joins().is_some(),
                    water: !scene_water.is_empty() || fluids_3d || distortion,
                    water_bodies: !scene_water.is_empty(),
                    fog_depth,
                    transmission,
                    motion_tile: effects.motion_blur.map_or(1, |m| {
                        (m.max_pixels * 0.5)
                            .ceil()
                            .clamp(1.0, self.history_size().0.max(self.history_size().1) as f32)
                            as u32
                    }),
                    zoom_blur: effects.screen_blur.is_some_and(|b| {
                        b.kind == crate::ScreenBlurKind::Zoom && b.strength.abs() < 1.0
                    }),
                    fluid_fields: fluids as u32,
                    reflection: [
                        reflections.first().map(|r| r.4),
                        reflections.get(1).map(|r| r.4),
                    ],
                    object_space,
                    ui_depth: ui_depth && prepass,
                    oit: oit_mode,
                    lindepth_storage: self.info.caps.contains(Caps::RG32_STORAGE)
                        && self.samples == 1
                        && (!scene.world.scatters.is_empty()
                            || !scene.objects.impostors.is_empty()
                            || !scene.objects.crowds.is_empty()),
                    fx_half,
                    diffusion,
                    compute_bloom: self.info.caps.contains(Caps::COMPUTE),
                },
                &self.post,
                &self.temporal.persistent,
                (&self.lights.field.buffer, &self.lights.field.moments.view),
                (lut_key, lut_view),
                (palette_view, canvas_view, &self.rw.conformed.1, stylise_key),
            )
            .map_err(|e| RenderError::Graph(e.to_string()))?;
        Ok(())
    }
}
