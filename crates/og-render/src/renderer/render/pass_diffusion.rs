//! The surfaces that light spreads under, in the main pass
//! (shading/diffusion.rs): which they are, and their part of it.

use super::*;
use crate::diffusion::{Diffusion, Images, Spread};

/// The main pass's opaque draws in two: what is lit whole, then the surfaces
/// that leave their light to be spread.
pub(super) struct Parted<'a> {
    pub(super) whole: DrawList,
    pub(super) whole_skinned: Vec<Option<&'a wgpu::RenderPipeline>>,
    pub(super) spread: DrawList,
    pub(super) spread_skinned: Vec<Option<&'a wgpu::RenderPipeline>>,
}

impl Renderer {
    /// Whether the camera spreads the light under a batch over the screen,
    /// where the frame has the images for it ([`Renderer::plan_diffusion`]).
    /// A lightmap's pipelines and a crowd's, whose place on the screen only
    /// the GPU knows, blur it by the surface's curvature.
    pub(crate) fn diffuses(&self, b: &Batch) -> bool {
        b.physical
            && self.rw.cache.materials[b.material].scatter > 0.0
            && b.crowd.is_none()
            && self.lights.lightmaps.uvs(b.mesh).is_none()
            && self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND)
    }

    /// Whether this frame spreads light, and where: its surfaces are in view,
    /// near enough, and every pipeline it takes is made.
    pub(crate) fn plan_diffusion(
        &mut self,
        scene: &RenderScene,
        cam: &crate::frame::CameraFrame,
        batches: &[Batch],
        main_list: &DrawList,
        skinned_visible: &[Batch],
        prepass: bool,
    ) -> Option<Spread> {
        if self.lit.physical.is_none() || !prepass || scene.frame.debug != DebugView::None {
            return None;
        }
        let rigid: Vec<&Batch> = (main_list.ranges.iter())
            .map(|r| &batches[r.0 as usize])
            .filter(|b| self.diffuses(b))
            .collect();
        let skinned: Vec<&Batch> = (skinned_visible.iter())
            .filter(|b| self.diffuses(b))
            .collect();
        if rigid.is_empty() && skinned.is_empty() {
            return None;
        }
        let (rect, near) =
            self.screen_reach(scene, rigid.iter().copied(), skinned.iter().copied())?;
        let scatter = |b: &&Batch| self.rw.cache.materials[b.material].scatter;
        let widest = rigid
            .iter()
            .chain(&skinned)
            .map(scatter)
            .fold(0.0, f32::max);
        // Metres across a pixel, at a metre of depth where the view narrows.
        let metres = 2.0 / (cam.proj.y_axis.y * self.height as f32);
        let depth = if cam.orthographic {
            1.0
        } else {
            near.max(1e-4)
        };
        let spread = Spread::new(rect, 3.0 * widest / (metres * depth))?;
        let over = post::shares_prepass_depth(prepass, self.samples);
        // A frame on display lights them whole until every one is made.
        let _skipping = crate::deferred::Skipping::open();
        let made = (rigid.iter()).all(|b| {
            let over = self.over_prepass(b, over) && self.prepass_pipeline_of(b, false).is_some();
            let over = over && b.lit_discard(self.samples);
            self.lit_pipeline_of(b, false, true, over, true, true)
                .is_some()
        }) && (skinned.iter()).all(|b| {
            self.lit_pipeline_of(b, true, true, false, true, true)
                .is_some()
        });
        if (self.lit.diffusion.as_ref()).is_none_or(|d| d.samples != self.samples) {
            self.lit.diffusion = Some(Diffusion::new(&self.device, self.samples));
        }
        let diffusion = self.lit.diffusion.as_ref().filter(|d| made && d.ready())?;
        let size = (self.width, self.height);
        diffusion.write(&self.queue, &spread, size, metres, cam.orthographic);
        Some(spread)
    }

    /// The frame's opaque draws, parted.
    pub(super) fn part_diffused<'a>(
        &'a self,
        batches: &[Batch],
        list: &DrawList,
        skinned: &[Batch],
        lit_skinned: &[Option<&'a wgpu::RenderPipeline>],
    ) -> Parted<'a> {
        let (spread, whole) =
            (list.ranges.iter()).partition(|r| self.diffuses(&batches[r.0 as usize]));
        let of = |ranges| DrawList {
            ranges,
            indirect: list.indirect,
            ..DrawList::default()
        };
        // A skinned draw is found by its place among them: none is left out,
        // one without a pipeline is not drawn.
        let (whole_skinned, spread_skinned) = (skinned.iter().zip(lit_skinned))
            .map(|(b, &lit)| match self.diffuses(b) {
                true => (None, self.lit_pipeline_of(b, true, true, false, true, true)),
                false => (lit, None),
            })
            .unzip();
        Parted {
            whole: of(whole),
            whole_skinned,
            spread: of(spread),
            spread_skinned,
        }
    }

    /// The images a frame that spreads light has.
    pub(super) fn diffusion_images(&self) -> Images<'_> {
        Images {
            light: self.graph.view(GraphTarget::DiffusedLight),
            reach: self.graph.view(GraphTarget::DiffusedReach),
            across: self.graph.view(GraphTarget::DiffusedAcross),
            sum: self.graph.view(GraphTarget::DiffusedSum),
            half: post::DIFFUSED_HALF.map(|t| self.graph.view(t)),
            albedo: self.graph.view(GraphTarget::DiffusedAlbedo),
            depth: self.graph.view(GraphTarget::LinDepth),
        }
    }

    /// Opens the pass those surfaces are lit in, over the scene and its depth
    /// so far.
    pub(super) fn begin_diffused(&self, encoder: &mut crate::Encoder) -> wgpu::RenderPass<'static> {
        let msaa = self.samples > 1;
        let to = |target, resolve: Option<GraphTarget>, load, store| {
            Some(wgpu::RenderPassColorAttachment {
                view: self.graph.view(target),
                depth_slice: None,
                resolve_target: resolve.map(|t| self.graph.view(t)),
                ops: wgpu::Operations { load, store },
            })
        };
        let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
        let (keep, drop) = (wgpu::StoreOp::Store, wgpu::StoreOp::Discard);
        let image = |target, samples| match msaa {
            true => to(samples, Some(target), clear, drop),
            false => to(target, None, clear, keep),
        };
        let scene = match msaa {
            true => GraphTarget::HdrMsaa,
            false => GraphTarget::Hdr,
        };
        encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("main: diffused"),
                color_attachments: &[
                    to(scene, None, wgpu::LoadOp::Load, keep),
                    image(GraphTarget::DiffusedLight, GraphTarget::DiffusedLightMsaa),
                    to(GraphTarget::DiffusedAlbedo, None, clear, keep),
                    image(GraphTarget::DiffusedReach, GraphTarget::DiffusedReachMsaa),
                ],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.graph.view(GraphTarget::Depth),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        store: keep,
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            })
            .forget_lifetime()
    }
}
