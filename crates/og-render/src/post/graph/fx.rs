//! The effect passes of fxpost.wgsl: one layout (a uniform, two images,
//! the view depth and the gbuffer) and one pipeline per entry point. A
//! family names what each of its passes binds ([`ao`], [`outline`],
//! [`screen`]) and which entry draws it into which target.

use super::*;

impl BindCx<'_> {
    /// An effect group: images `a` and `b`, full-res depth `d`, optional
    /// half..sixteenth depth pyramid `d_mips`, sized by `uniform`.
    fn fx_in(
        &self,
        uniform: &wgpu::Buffer,
        a: &wgpu::TextureView,
        d: &wgpu::TextureView,
        d_mips: &wgpu::TextureView,
        b: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.group(
            "fx post",
            &self.passes.fx_layout,
            &[
                uniform.as_entire_binding(),
                self.sampler(),
                tex(a),
                tex(d),
                tex(self.gbuffer()),
                tex(b),
                wgpu::BindingResource::Sampler(&self.passes.nearest_sampler),
                self.field.0.as_entire_binding(),
                tex(d_mips),
                tex(self.field.1),
                tex(&self.passes.exposure.incident.view),
            ],
        )
    }

    /// An effect group with full-res depth `d` and half..sixteenth pyramid `d_mips`
    /// (the outlines' colours, for them).
    pub fn fx_ao(
        &self,
        a: &wgpu::TextureView,
        d: &wgpu::TextureView,
        d_mips: &wgpu::TextureView,
        b: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.fx_in(&self.passes.fx_buffer, a, d, d_mips, b)
    }

    /// An effect group with `d` in the depth's slot.
    pub fn fx_depth(
        &self,
        a: &wgpu::TextureView,
        d: &wgpu::TextureView,
        b: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.fx_in(&self.passes.fx_buffer, a, d, &self.passes.far_depth, b)
    }

    /// An effect group over the prepass's depth.
    pub fn fx(&self, a: &wgpu::TextureView, b: &wgpu::TextureView) -> wgpu::BindGroup {
        self.fx_depth(a, self.depth(), b)
    }

    /// An effect group after TAA: the frame it resolved (the output's
    /// size under TAAU), with its own uniform's screen, over its resolved
    /// depth when it keeps one ([`BindCx::after_depth`]), else the
    /// prepass's.
    pub fn fx_after(&self, a: &wgpu::TextureView, b: &wgpu::TextureView) -> wgpu::BindGroup {
        let depth = self
            .graph
            .try_view(GraphTarget::DepthResolved)
            .unwrap_or_else(|| self.depth());
        self.fx_after_depth(a, depth, &self.passes.far_depth, b)
    }

    /// An effect group after TAA with explicit depth `d` and auxiliary depth `d_mips`.
    pub fn fx_after_depth(
        &self,
        a: &wgpu::TextureView,
        d: &wgpu::TextureView,
        d_mips: &wgpu::TextureView,
        b: &wgpu::TextureView,
    ) -> wgpu::BindGroup {
        self.fx_in(&self.passes.fx_after_buffer, a, d, d_mips, b)
    }
}

/// An effect pass: its entry point and the target it draws into.
pub(super) type Draw = (&'static str, GraphTarget);

/// The effect passes' bind groups.
pub(super) struct Fx {
    groups: HashMap<FramePass, Pair>,
    zoom: Option<[Pair; 2]>,
}

impl Fx {
    pub fn bind(cx: &BindCx) -> Fx {
        let groups = cx
            .frame
            .iter()
            .filter_map(|&p| {
                let groups = ao::groups(cx, p)
                    .or_else(|| outline::groups(cx, p))
                    .or_else(|| screen::groups(cx, p))?;
                Some((p, groups))
            })
            .collect();
        let zoom = (cx.has(FramePass::ScreenBlur) && cx.cfg.zoom_blur).then(|| {
            [
                cx.pair(|_| cx.fx_after(cx.view(GraphTarget::Zoom(0)), &cx.passes.black)),
                cx.pair(|slot| {
                    cx.fx_after(
                        cx.view(GraphTarget::Zoom(1)),
                        cx.stage(cx.targets.after_mb, slot),
                    )
                }),
            ]
        });
        Fx { groups, zoom }
    }

    /// Records `pass` when it is an effect pass; its draws.
    pub fn encode(
        &self,
        encoder: &mut crate::Encoder,
        cx: &PostCx,
        pass: FramePass,
    ) -> Option<u32> {
        // One logical/timed pass includes all three stages, so the
        // screen-blur GPU cost cannot hide auxiliary work.
        if pass == FramePass::ScreenBlur
            && let Some(zoom) = &self.zoom
        {
            for (entry, target, group) in [
                (
                    "fs_zoom_fine",
                    GraphTarget::Zoom(0),
                    &self.groups[&pass][cx.slot],
                ),
                ("fs_zoom_middle", GraphTarget::Zoom(1), &zoom[0][cx.slot]),
                ("fs_zoom_coarse", GraphTarget::HdrBlur, &zoom[1][cx.slot]),
            ] {
                fullscreen_pass(
                    encoder,
                    entry,
                    cx.graph.view(target),
                    CLEAR,
                    cx.passes.fx[entry].get(),
                    group,
                );
            }
            return Some(3);
        }
        let (entry, target) = ao::draw(cx, pass)
            .or_else(|| outline::draw(pass))
            .or_else(|| screen::draw(pass))?;
        fullscreen_pass(
            encoder,
            entry,
            cx.graph.view(target),
            CLEAR,
            cx.passes.fx[entry].get(),
            &self.groups[&pass][cx.slot],
        );
        Some(1)
    }
}
