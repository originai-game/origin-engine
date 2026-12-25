//! The tiles where objects' feet blend into the ground (terrain/seam.rs),
//! and where objects blend into each other (shading/joins.rs), listed in
//! compute from what the prepass left, for the main pass to draw.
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
    type State = Renderer;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        r
    }

    fn bind<'f>(_: &'f Renderer, _: &'f mut (), _: ()) -> Option<()> {
        Some(())
    }

    fn encode<'f>(r: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        if let Some(joins) = r.joins() {
            joins.bind(&r.device, r.join_images());
            joins.pick(&r.queue, cx.encoder);
        }
        let Some(t) = r.world.terrain.get().filter(|t| t.seams) else {
            return;
        };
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
    /// Whether this frame blends objects into each other: some that join are
    /// drawn, and every pipeline it takes is made.
    pub(super) fn plan_joins(&mut self, scene: &RenderScene, prepass: bool) -> bool {
        let wanted = prepass && scene.frame.debug == DebugView::None && scene.has_joins();
        if wanted && (self.lit.joins.as_ref()).is_none_or(|j| j.samples != self.samples) {
            self.lit.joins = Some(joins::Joins::new(
                &self.device,
                &self.lights.frame_buffer,
                self.samples,
                self.info
                    .caps
                    .contains(Caps::COMPUTE | Caps::VERTEX_STORAGE),
            ));
        }
        let Some(joins) = &mut self.lit.joins else {
            return false;
        };
        joins.on = wanted && joins.ready();
        joins.on
    }

    /// What blends this frame's joints, where it has any.
    pub(super) fn joins(&self) -> Option<&joins::Joins> {
        self.lit.joins.as_ref().filter(|j| j.on)
    }

    pub(super) fn join_images(&self) -> joins::Images<'_> {
        let [depth, marks] = self.seam_targets();
        let scene = self.graph.view(GraphTarget::JoinCopy);
        joins::Images {
            depth,
            marks,
            scene,
        }
    }

    /// What the prepass left for the seams: its view depth and its marks.
    pub(super) fn seam_targets(&self) -> [&wgpu::TextureView; 2] {
        [GraphTarget::LinDepth, GraphTarget::OutlineId].map(|t| self.graph.view(t))
    }
}
