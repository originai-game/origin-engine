//! The physical sky's air pass (aerial.rs): the air from the eye through the
//! main camera's frustum, in compute, into the volume the main pass blends
//! over its opaque surfaces.

use super::*;

pub(super) struct AerialPass;

impl Pass for AerialPass {
    /// Compute, and the prepass's depth the main pass applies it at.
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Aerial,
        name: "aerial",
        needs: Caps::COMPUTE.union(schedule::PREPASS),
    };
    type State = crate::aerial::Aerial;
    /// Whether the pass runs.
    type Frame = bool;
    /// The frame's scene, whether its camera is a perspective one above
    /// water, whether the frame draws the prepass, and apply target samples.
    type PlanIn<'a> = (&'a RenderScene, bool, bool, u32);
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.aerial
    }

    /// Runs where the view has the air and the frame its prepass; makes the
    /// volume and its pipelines for the frame's quality and samples.
    fn plan(r: &mut Renderer, (scene, open_air, prepass, samples): Self::PlanIn<'_>) -> bool {
        if !(crate::aerial::wanted(scene) && open_air && prepass && r.runs(FramePass::Aerial)) {
            return false;
        }
        r.aerial.prepare(
            &r.device,
            &r.shared.frame_layout,
            (
                &r.lights.frame_buffer,
                &r.sky.cloud_shadow.view,
                crate::volumetric::FroxelAmbient {
                    sampler: &r.lights.ibl.views().sampler,
                    probes: &r.lights.field.buffer,
                    moments: &r.lights.field.moments.view,
                },
            ),
            &scene.frame.quality,
            samples,
        );
        true
    }

    fn bind<'f>(_: &'f Renderer, runs: &'f mut bool, _: ()) -> Option<()> {
        runs.then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        st.encode_fill(cx.encoder);
    }
}

impl Renderer {
    /// What a roof hides of the sky from a view's eye, for a frame with a field
    /// that tells it: for its air, and for the day its exposure meets outside
    /// (glare.wgsl).
    pub(super) fn air_roof(&self, scene: &RenderScene) -> Option<&crate::media::roof::Roof> {
        let auto = matches!(scene.frame.camera.exposure, crate::Exposure::Auto { .. });
        ((crate::aerial::wanted(scene) || auto) && self.lights.field.has_probes())
            .then_some(&self.aerial.roof)
    }
}
