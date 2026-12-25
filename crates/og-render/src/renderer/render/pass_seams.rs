//! The tiles where objects' feet blend into the ground (terrain/seam.rs),
//! listed in compute from what the prepass left, for the main pass to draw.
//! A device without the compute draws the seams over the whole screen.

use super::*;

pub(super) struct SeamTilesPass;

impl Pass for SeamTilesPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::SeamTiles,
        name: "seam-tiles",
        needs: Caps::COMPUTE
            .union(Caps::VERTEX_STORAGE)
            .union(schedule::PREPASS),
    };
    type State = OnDemand<terrain::TerrainRenderer>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.world.terrain
    }

    fn bind<'f>(_: &'f Renderer, _: &'f mut (), _: ()) -> Option<()> {
        Some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let r = cx.ctx.r;
        let Some(t) = st.get() else { return };
        t.bind_seams(
            &r.device,
            &r.lights.frame_buffer,
            cx.ctx.terrain_draws,
            r.seam_targets(),
        );
        t.pick_seams(&r.queue, cx.encoder, cx.ctx.terrain_draws);
    }
}

impl Renderer {
    /// What the prepass left for the seams: its view depth and its marks.
    pub(super) fn seam_targets(&self) -> [&wgpu::TextureView; 2] {
        [GraphTarget::LinDepth, GraphTarget::OutlineId].map(|t| self.graph.view(t))
    }
}
