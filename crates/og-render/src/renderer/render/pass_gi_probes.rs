//! The probe GI's pass (gi_probes.rs): the due probes' relighting (its
//! cascades' and its regions', the realtime light volumes), in compute,
//! into the light volumes' probe buffer.

use super::*;

pub(super) struct GiProbesPass;

impl Pass for GiProbesPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::GiProbes,
        name: "gi-probes",
        needs: Caps::COMPUTE,
    };
    type State = Option<crate::gi_probes::GiProbes>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.gi_probes
    }

    /// The pass runs when probes are due.
    fn bind<'f>(r: &'f Renderer, _: &'f mut (), _: ()) -> Option<()> {
        Self::state(r)
            .as_ref()
            .is_some_and(|g| g.due())
            .then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        let g = st.as_ref().expect("planned with it");
        let ibl = r.lights.ibl.views();
        g.record(
            &r.device,
            cx.encoder,
            &r.lights.frame_buffer,
            (&r.shadows.atlas.array_view, &r.shadows.compare),
            (&r.lights.reflections.view, &ibl.sampler),
            &r.lights.light_tables,
            &r.lights.lightmaps.probe_buffer,
            &r.sky.cloud_shadow.view,
        );
    }
}

impl Renderer {
    /// The probe GI this frame draws on this renderer: the cascades it
    /// requests (within the quality's count and rays; none, with regions
    /// alone) and its realtime light volumes, the regions; none when it
    /// has neither or the quality's GI switch or a 2D build says so.
    pub(in crate::renderer) fn frame_gi_probes<'s>(
        &self,
        scene: &'s RenderScene,
    ) -> Option<(
        crate::ProbeGlobalIllumination,
        &'s [crate::RealtimeLightVolume],
    )> {
        let q = &scene.frame.quality;
        if !self.runs(FramePass::GiProbes)
            || !q.global_illumination
            || self.info.without.contains(LitFeatures::GI)
        {
            return None;
        }
        let regions = &scene.lighting.light_volumes[..];
        let desc = match scene.look.post.gi_probes {
            Some(g) => crate::ProbeGlobalIllumination {
                cascades: g.cascades.min(q.gi_cascades.max(1)),
                rays: g.rays.min(q.gi_rays.max(32)),
                ..g
            },
            None if !regions.is_empty() => crate::ProbeGlobalIllumination {
                cascades: 0,
                rays: crate::ProbeGlobalIllumination::default()
                    .rays
                    .min(q.gi_rays.max(32)),
                ..Default::default()
            },
            None => return None,
        };
        Some((desc, regions))
    }

    /// The probe GI's frame (gi_probes.rs): off where the quality's GI
    /// switch or a 2D build says so; then the static lights' far field
    /// (static_far.rs) after its region. The probe buffer grows to hold
    /// both before the frame groups that bind it are made.
    pub(super) fn prepare_gi_probes(&mut self, scene: &RenderScene) {
        let desc = self.frame_gi_probes(scene);
        if desc.is_none()
            && let Some(g) = &mut self.gi_probes
        {
            g.disable();
        }
        let region = crate::lightmap::PROBE_CAPACITY;
        let far_at = region
            + desc
                .as_ref()
                .map_or(0, |(d, r)| crate::gi_probes::region_vec4s(d, r));
        let far = crate::static_far::far_lights(scene, self.lights.clusters.skip_rects);
        let need = far_at
            + if far.is_empty() {
                0
            } else {
                crate::static_far::VEC4S
            };
        if self
            .lights
            .lightmaps
            .ensure_capacity(&self.device, &self.queue, need)
        {
            // The groups binding the buffer: the frame's and the effect
            // passes' (the screen GI reads the probes).
            self.lights.environment = None;
            self.graph.invalidate();
            if let Some(g) = &mut self.gi_probes {
                g.restart();
            }
            self.lights.static_far.reset();
        }
        if let Some((desc, regions)) = desc {
            let g = self
                .gi_probes
                .get_or_insert_with(|| crate::gi_probes::GiProbes::new(&self.device));
            g.prepare(&self.device, &self.queue, scene, desc, regions, region);
        }
        let lightmaps = &mut self.lights.lightmaps;
        lightmaps.far_header = self.lights.static_far.prepare(
            &self.queue,
            &lightmaps.probe_buffer,
            scene,
            &far,
            far_at,
        );
    }
}
