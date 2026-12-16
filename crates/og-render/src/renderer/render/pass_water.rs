//! The water's prepass: the prepass's view depth copied into
//! `under-depth` (what lies under the bodies of water, which the main
//! pass's water reads), then the bodies drawn into the prepass's targets
//! over its depth (systems/water/draw.rs `draw_prepass`): their normals,
//! velocities, view depth and roughness, so the screen's reflections trace
//! them and every pass that reads the view depth ends at them.

use super::*;

pub(super) struct WaterPrepassPlan<'f> {
    pub(super) water_draws: &'f [water::WaterDraw],
    pub(super) frame_bind_group: &'f wgpu::BindGroup,
}

impl Renderer {
    fn encode_water_prepass(&self, plan: &WaterPrepassPlan<'_>, cx: &mut EncodeCx<'_, '_>) {
        let (encoder, stats) = (&mut *cx.encoder, &mut *cx.stats);
        let size = wgpu::Extent3d {
            width: self.width,
            height: self.height,
            depth_or_array_layers: 1,
        };
        encoder.copy_texture_to_texture(
            self.graph
                .view(GraphTarget::LinDepth)
                .texture()
                .as_image_copy(),
            self.graph
                .view(GraphTarget::UnderDepth)
                .texture()
                .as_image_copy(),
            size,
        );
        let stored = |name| {
            if self.graph.used_after(FramePass::WaterPrepass, name) {
                wgpu::StoreOp::Store
            } else {
                wgpu::StoreOp::Discard
            }
        };
        let attachment = |view, store| {
            let load = if store == wgpu::StoreOp::Discard {
                wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
            } else {
                wgpu::LoadOp::Load
            };
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations { load, store },
            })
        };
        let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("water prepass"),
            color_attachments: &[
                attachment(self.graph.view(GraphTarget::GBuffer), wgpu::StoreOp::Store),
                attachment(self.graph.view(GraphTarget::LinDepth), wgpu::StoreOp::Store),
                attachment(
                    self.graph.view(GraphTarget::OutlineId),
                    stored(GraphTarget::OutlineId),
                ),
                attachment(
                    self.graph.view(GraphTarget::MotionDepth),
                    stored(GraphTarget::MotionDepth),
                ),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: self.graph.view(post::prepass_depth(self.samples)),
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    // The main pass goes on in a single-sampled prepass's
                    // depth (post::shares_prepass_depth).
                    store: if self.samples == 1 {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        p.set_bind_group(0, plan.frame_bind_group, &[]);
        stats.draw_calls += self
            .world
            .water
            .get()
            .map_or(0, |w| w.draw_prepass(&mut p, plan.water_draws));
    }
}

pub(super) struct WaterPrepassPass;

impl Pass for WaterPrepassPass {
    /// The prepass's four colour targets.
    const DESC: PassDesc = PassDesc {
        pass: FramePass::WaterPrepass,
        name: "water prepass",
        needs: Caps::MRT,
    };
    type State = ();
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    /// What the frame's shared stages made for it, in a frame that draws
    /// water into a prepass.
    type BindIn<'f> = Option<WaterPrepassPlan<'f>>;
    type Plan<'f> = WaterPrepassPlan<'f>;

    fn state(_: &Renderer) -> &Self::State {
        &()
    }

    fn bind<'f>(
        _: &'f Renderer,
        _: &'f mut (),
        plan: Option<WaterPrepassPlan<'f>>,
    ) -> Option<WaterPrepassPlan<'f>> {
        plan
    }

    fn encode<'f>(
        _: &Self::State,
        plan: &WaterPrepassPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        cx.ctx.r.encode_water_prepass(plan, cx);
    }
}
