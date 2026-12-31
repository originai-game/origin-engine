//! The hair's share of the irradiance field (coat_light.wgsl `gather`):
//! gathered over every coat the scene draws, in compute, after the probe GI
//! has relit the field for the frame (pass_gi_probes.rs) and before the
//! passes that draw the coats lit.

use super::*;

pub(super) struct CoatLightPass;

impl Pass for CoatLightPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::CoatLight,
        name: "coat light",
        needs: Caps::COMPUTE,
    };
    type State = Option<crate::strands::StrandPipelines>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.world.strands
    }

    /// The pass runs while the scene draws a coat and the field has probes.
    fn bind<'f>(r: &'f Renderer, _: &'f mut (), _: ()) -> Option<()> {
        Self::state(r)
            .as_ref()
            .is_some_and(|s| s.gathers())
            .then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        st.as_ref()
            .expect("planned with it")
            .encode_gather(cx.encoder);
    }
}
