//! The 2D fluids' field pass (metaballs.rs): each fluid's particles
//! splatted into its density field, which its sprites composite.

use super::*;

pub(super) struct MetaballsPass;

impl Pass for MetaballsPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Metaballs,
        name: "metaballs",
        needs: Caps::NONE,
    };
    type State = metaballs::MetaballRenderer;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    /// The fields the frame's 2D fluids draw into (sprite_arenas.rs).
    type BindIn<'f> = usize;
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.world.metaballs
    }

    fn bind<'f>(_: &'f Renderer, _: &'f mut (), fields: usize) -> Option<()> {
        (fields > 0).then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        let fields: Vec<&wgpu::TextureView> = post::FIELD_TARGETS
            .iter()
            .map_while(|&target| r.graph.try_view(target))
            .collect();
        st.encode_field(cx.encoder, &fields, cx.frame_bind_group);
        cx.stats.draw_calls += fields.len() as u32;
    }
}
