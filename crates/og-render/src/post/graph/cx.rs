//! What the post families bind and encode with: the realized graph, the
//! post pipelines and the typed [`GraphTarget`] views every family reads.

use super::*;
use crate::graph::GraphTarget;

pub(in crate::post) fn tex(v: &wgpu::TextureView) -> wgpu::BindingResource<'_> {
    wgpu::BindingResource::TextureView(v)
}

pub(in crate::post) type Pair = [wgpu::BindGroup; 2];

pub(in crate::post) struct BindCx<'a> {
    pub device: &'a wgpu::Device,
    pub graph: &'a FrameGraph,
    pub passes: &'a PostPasses,
    pub persistent: &'a Persistent,
    pub field: (&'a wgpu::Buffer, &'a wgpu::TextureView),
    pub frame: &'a [FramePass],
    pub cfg: &'a GraphConfig,
    pub lut: &'a wgpu::TextureView,
    pub stylise: (
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
    ),
    pub targets: LitTargets,
}

impl<'a> BindCx<'a> {
    pub fn group(
        &self,
        label: &str,
        layout: &wgpu::BindGroupLayout,
        res: &[wgpu::BindingResource],
    ) -> wgpu::BindGroup {
        let entries: Vec<_> = res
            .iter()
            .enumerate()
            .map(|(i, r)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: r.clone(),
            })
            .collect();
        self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some(label),
            layout,
            entries: &entries,
        })
    }

    pub fn pair(&self, f: impl Fn(usize) -> wgpu::BindGroup) -> Pair {
        [f(0), f(1)]
    }

    pub fn sampler(&self) -> wgpu::BindingResource<'a> {
        wgpu::BindingResource::Sampler(&self.passes.sampler)
    }

    pub fn has(&self, p: FramePass) -> bool {
        self.frame.contains(&p)
    }

    pub fn view(&self, target: GraphTarget) -> &'a wgpu::TextureView {
        self.graph.view(target)
    }

    pub fn view_of(&self, pass: FramePass, target: GraphTarget) -> &'a wgpu::TextureView {
        if self.has(pass) {
            self.view(target)
        } else {
            &self.passes.black
        }
    }

    pub fn history(&self) -> Option<&'a [wgpu::TextureView; 2]> {
        self.persistent
            .history
            .as_ref()
            .filter(|_| self.has(FramePass::Taa))
    }

    pub fn stage(&self, target: Option<GraphTarget>, slot: usize) -> &'a wgpu::TextureView {
        match target {
            Some(t) => self.view(t),
            None => &self.history().expect("TAA history")[slot],
        }
    }

    pub fn source(&self, slot: usize) -> &'a wgpu::TextureView {
        self.stage(self.targets.last, slot)
    }

    pub fn metered(&self) -> &'a wgpu::TextureView {
        let target = if self.has(FramePass::Reduce(0)) {
            GraphTarget::Luminance((meter_levels() - 1) as u8)
        } else {
            GraphTarget::Luminance(0)
        };
        self.view_of(FramePass::Meter, target)
    }

    pub fn lum(&self, slot: usize) -> &'a wgpu::TextureView {
        if self.has(FramePass::Adapt) {
            &self.passes.exposure.views[slot]
        } else {
            self.metered()
        }
    }

    pub fn depth(&self) -> &'a wgpu::TextureView {
        self.graph
            .try_view(GraphTarget::LinDepth)
            .unwrap_or(&self.passes.far_depth)
    }

    pub fn after_depth(&self) -> &'a wgpu::TextureView {
        self.graph
            .try_view(GraphTarget::DepthResolved)
            .unwrap_or_else(|| self.depth())
    }

    pub fn gbuffer(&self) -> &'a wgpu::TextureView {
        self.graph
            .try_view(GraphTarget::GBuffer)
            .unwrap_or(&self.passes.black)
    }
}

pub(in crate::post) struct PostCx<'a> {
    pub graph: &'a FrameGraph,
    pub passes: &'a PostPasses,
    pub persistent: &'a Persistent,
    pub slot: usize,
    pub output: &'a wgpu::TextureView,
    pub gtao: bool,
    pub taa_blend: bool,
}

pub(in crate::post) const CLEAR: wgpu::LoadOp<wgpu::Color> =
    wgpu::LoadOp::Clear(wgpu::Color::BLACK);
