//! The live sky's pass (sky_capture.rs): the environment's due slice,
//! captured from the sky as it is drawn this frame.

use super::*;

pub(super) struct LiveSkyPass;

impl Pass for LiveSkyPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::LiveSky,
        name: "live-sky",
        needs: Caps::NONE,
    };
    type State = Option<crate::sky_capture::SkyCapture>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.sky.sky_capture
    }

    /// The pass runs while the scene's sky is live.
    fn bind<'f>(r: &'f Renderer, _: &'f mut (), _: ()) -> Option<()> {
        Self::state(r)
            .as_ref()
            .is_some_and(|c| c.active())
            .then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        let c = st.as_ref().expect("planned with it");
        // Its step's pipelines are not ready: the bound cubes stay as they
        // are, and a later frame takes the step (gpu/deferred.rs).
        let pipeline = r.sky.sky_look_pipeline.single_drawn();
        let (Some((pipeline, whole)), true) = (pipeline, r.lights.ibl.live_ready()) else {
            c.missed();
            return;
        };
        if !whole {
            c.left_out();
        }
        let frame = |uniform: wgpu::BindingResource| {
            r.cached_frame_group(
                "frame (live sky)",
                &r.shared.frame_layout,
                FrameGroupParts {
                    uniform,
                    lights: &r.lights.light_tables,
                    ssr: r.ssr.off_view(),
                },
            )
        };
        c.record(
            cx.encoder,
            pipeline,
            &r.lights.ibl,
            (&r.lights.reflections.layers, &r.lights.field.buffer),
            frame,
            cx.sky_group,
        );
    }
}

impl LiveSkyPass {
    /// The due faces' uniforms: the frame's, seen from each face, drawn
    /// in the scale `scale` (`sky_clear::stored_scale`; 1: as it is).
    pub(super) fn write(
        st: &<Self as Pass>::State,
        queue: &wgpu::Queue,
        uniform: &crate::frame::FrameUniform,
        camera: &Camera,
        sliced: bool,
        scale: f32,
    ) {
        if let Some(c) = st {
            c.write(queue, uniform, camera, sliced, scale);
        }
    }
}
