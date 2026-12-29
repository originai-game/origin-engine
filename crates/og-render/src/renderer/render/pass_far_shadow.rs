//! The sun's far static view (shadow_fit.rs `fit_far`): past the cascades,
//! the static casters round the camera in a square of the shadow atlas
//! (shadow_atlas.rs `far_square`), kept by the static cache as a layer
//! with no overlay, so it is drawn only when the camera crosses one of
//! its cells or a static caster in it changes, and read by every lit
//! surface past the cascades (shadow_sun.wgsl `far_shadow`).

use super::shadow_encode::{Casting, ShadowView};
use super::*;
use pass_shadows::{CascadeFrame, Casters};

/// A frame's far static view: its view, its casters and cache plan, and
/// its meshlet view (0: none); no view where the frame has none.
#[derive(Default)]
pub(super) struct FarFrame {
    pub view: Option<shadow_fit::FarView>,
    pub lists: [DrawList; 2],
    pub plan: crate::shadow_cache::Plan,
    pub meshlets: [u32; 2],
}

impl FarFrame {
    /// Whether the frame draws the view (the schedule's pass).
    pub(super) fn drawn(&self) -> bool {
        self.view.is_some() && self.plan.draw_static
    }
}

/// What the far view's plan reads: the frame's culling and casters, the
/// scene, the cascades it continues and the light's direction.
pub(super) struct FarIn<'a> {
    pub cull: &'a mut FrameCulling,
    pub casters: &'a Casters<'a>,
    pub scene: &'a RenderScene,
    pub cascades: &'a CascadeFrame,
    pub orthographic: bool,
    pub to_light: Vec3,
}

/// What the far view's encode reads.
pub(super) struct FarPlan<'f> {
    pub frame: &'f FarFrame,
    pub view: &'f shadow_fit::FarView,
}

pub(super) struct FarShadowPass;

impl Pass for FarShadowPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::FarShadow,
        name: "far-shadow",
        needs: Caps::NONE,
    };
    type State = ShadowAtlas;
    type Frame = FarFrame;
    type PlanIn<'a> = FarIn<'a>;
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = FarPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.shadows.atlas
    }

    /// The view round the cascades' anchor, where the atlas keeps its
    /// square and the cascades leave the scene's casters to it (a
    /// perspective camera's), its cache plan (static casters alone, no
    /// overlay) and, when it is drawn again, its lists.
    fn plan(
        r: &mut Renderer,
        FarIn {
            cull,
            casters,
            scene,
            cascades,
            orthographic,
            to_light,
        }: FarIn<'_>,
    ) -> FarFrame {
        let Some((_, side)) = r.shadows.atlas.far_square() else {
            return FarFrame::default();
        };
        let Some(last) = cascades.cascades.last().filter(|_| !orthographic) else {
            return FarFrame::default();
        };
        let Some(view) = shadow_fit::fit_far(
            &mut r.shadows.sun_grids[crate::frame::CASCADES],
            cascades.anchor,
            to_light,
            cascades.bounds,
            side,
            last.split_far,
            scene.frame.origin,
        ) else {
            return FarFrame::default();
        };
        let (dynamic, swaying) = casters.kept_in(&view.frustum, Some(view.normal_offset));
        let key = crate::shadow_cache::view_key(
            &view.view_proj.to_cols_array_2d(),
            [0.0; 4],
            scene.frame.origin,
            side,
        );
        let plan = r.shadows.shadow_cache.plan(
            FAR_SLOT,
            key,
            &view.frustum,
            false,
            false,
            false,
            u64::from(side).pow(2),
            0,
            swaying,
        );
        let (lists, meshlets) =
            casters.layer_lists(r, cull, &view.frustum, view.view_proj, side, &plan, dynamic);
        FarFrame {
            view: Some(view),
            lists,
            plan,
            meshlets,
        }
    }

    fn bind<'f>(_: &'f Renderer, frame: &'f mut FarFrame, _: ()) -> Option<FarPlan<'f>> {
        let frame = &*frame;
        frame
            .view
            .as_ref()
            .filter(|_| frame.plan.draw_static)
            .map(|view| FarPlan { frame, view })
    }

    fn encode<'f>(st: &Self::State, plan: &FarPlan<'f>, _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let (layer, side) = st.far_square().expect("planned with the atlas's square");
        cx.ctx.shadow_pass(
            cx.encoder,
            ShadowView {
                layer: &st.layers[layer as usize],
                square: Some([0, 0, side, side]),
                parts: None,
            },
            FAR_SLOT,
            &plan.frame.lists,
            plan.frame.plan,
            &plan.view.frustum,
            plan.frame.meshlets,
            cx.stats,
            Casting::Far,
            f32::INFINITY,
        );
    }
}
