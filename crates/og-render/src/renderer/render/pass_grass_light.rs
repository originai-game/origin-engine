//! The grass's light (cover_blades_light.wgsl): the irradiance field
//! gathered over the ground its blades stand on, in compute, after the
//! probe GI has relit the field for the frame (pass_gi_probes.rs) and
//! before the passes that draw the blades lit.

use super::*;

pub(super) struct GrassLightPass;

impl Pass for GrassLightPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::GrassLight,
        name: "grass light",
        needs: Caps::COMPUTE,
    };
    type State = crate::renderer::resources::OnDemand<blades::GrassRenderer>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = &'f blades::GrassFrame;
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.world.grass
    }

    /// The pass runs when a field's grid is not of the light as it is.
    fn bind<'f>(r: &'f Renderer, _: &'f mut (), grass: &'f blades::GrassFrame) -> Option<()> {
        Self::state(r)
            .get()
            .is_some_and(|g| g.light_due(grass, r.lights.field.revision()))
            .then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        st.get().expect("planned with it").encode_light(
            cx.encoder,
            cx.ctx.grass_frame,
            cx.ctx.terrain_draws,
            cx.ctx.r.lights.field.revision(),
        );
    }
}
