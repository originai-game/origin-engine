//! The screen-space reflections' pass (ssr.rs): the main camera's
//! reflections, traced in compute through the prepass's depth and normals
//! over the previous frame's lit image.

use super::*;

pub(super) struct SsrPass;

impl Pass for SsrPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Ssr,
        name: "ssr",
        // It traces the prepass's depth.
        needs: Caps::COMPUTE.union(super::schedule::PREPASS),
    };
    type State = ssr::SsrRenderer;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    /// The frame's reflections ([`Renderer::frame_ssr`], decided with
    /// the frame's effects).
    type BindIn<'f> = Option<ssr::ScreenSpaceReflections>;
    type Plan<'f> = ssr::ScreenSpaceReflections;

    fn state(r: &Renderer) -> &Self::State {
        &r.ssr
    }

    fn bind<'f>(
        _: &'f Renderer,
        _: &'f mut (),
        ssr: Option<ssr::ScreenSpaceReflections>,
    ) -> Option<ssr::ScreenSpaceReflections> {
        ssr
    }

    fn encode<'f>(
        st: &Self::State,
        _: &ssr::ScreenSpaceReflections,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let r = cx.ctx.r;
        let (taa, slot) = (r.temporal() == TemporalResolve::Taa, cx.slot);
        // The previous frame's lit image: TAA's history, or
        // without TAA the main pass's copy (`gi-write`).
        let prev = match (&r.temporal.persistent.history, &r.temporal.persistent.gi) {
            (Some(h), _) if taa => &h[1 - slot],
            (_, Some((_, g))) if !taa => &g[1 - slot],
            _ => &r.post.black,
        };
        st.encode(
            &r.device,
            cx.encoder,
            r.graph.view(GraphTarget::LinDepth),
            r.graph.view(GraphTarget::GBuffer),
            prev,
            &r.post.exposure.incident.view,
            r.phase(),
        );
    }
}

impl Renderer {
    /// The frame's screen-space reflections (ssr.rs): a perspective 3D
    /// camera's only, as an orthographic view reflects nothing it shows.
    pub(in crate::renderer) fn frame_ssr(
        &self,
        scene: &RenderScene,
    ) -> Option<ssr::ScreenSpaceReflections> {
        let perspective = matches!(
            scene.frame.camera.projection,
            Projection::Perspective { .. } | Projection::PerspectiveShifted { .. }
        );
        scene
            .look
            .post
            .ssr
            .filter(|s| {
                self.runs(FramePass::Ssr)
                    && perspective
                    && scene.frame.quality.ssr
                    && s.intensity > 0.0
            })
            .map(|s| ssr::ScreenSpaceReflections {
                steps: scene.frame.quality.ssr_steps(s.steps),
                resolution: scene.frame.quality.ssr_resolution.unwrap_or(s.resolution),
                ..s
            })
    }

    /// The pass's uniforms for the frame's camera.
    pub(super) fn prepare_ssr(
        &mut self,
        s: &ssr::ScreenSpaceReflections,
        cam: &frame::CameraFrame,
        camera: &Camera,
        history_valid: bool,
    ) {
        self.ssr.prepare(
            &self.device,
            &self.queue,
            s,
            (self.width, self.height),
            &ssr::SsrCamera {
                view: cam.view,
                view_proj: cam.jittered_view_proj,
                jitter: if self.info.antialias.temporal() {
                    self.taa_jitter() / Vec2::new(self.width as f32, self.height as f32)
                } else {
                    Vec2::ZERO
                },
                unjittered_lit: self.temporal() == TemporalResolve::Taa,
                near: camera.near,
                far: camera.far,
            },
            self.phase(),
            history_valid,
            self.post.exposure.pre.metered(),
        );
    }
}
