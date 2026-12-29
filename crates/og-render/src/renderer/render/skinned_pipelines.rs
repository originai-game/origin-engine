//! The skinned batches' pipelines for the frame's passes: the lit ones
//! (physical where the main pass draws them so, standard for the planar
//! reflection), the shadow sets and the prepass ones.

use super::*;

/// The pipelines each skinned batch draws with, by pass.
pub(super) struct SkinnedPipelines<'a> {
    pub lit: Vec<Option<&'a wgpu::RenderPipeline>>,
    pub lit_standard: Vec<Option<&'a wgpu::RenderPipeline>>,
    pub shadow: Vec<Option<&'a wgpu::RenderPipeline>>,
    pub prepass: Vec<Option<&'a wgpu::RenderPipeline>>,
}

impl Renderer {
    /// Picks the skinned batches' pipelines for the frame's passes.
    pub(super) fn skinned_pipelines<'a>(
        &'a self,
        skinned_visible: &[Batch],
        skinned_batches: &[Batch],
        prepass: bool,
        mirrored: bool,
        diffusion: bool,
    ) -> SkinnedPipelines<'a> {
        // Selection happens before the passes open their skipping scopes: a
        // display frame leaves out here too what compiles, as when a body
        // first shows in a mirror, which draws it with the standard ones.
        let _skipping = crate::deferred::Skipping::open();
        // The main pass draws physical materials with their pipelines, but
        // those whose light it spreads (`part_diffused`), and a planar
        // reflection, with one, the standard ones.
        let lit_skinned: Vec<Option<&wgpu::RenderPipeline>> = skinned_visible
            .iter()
            .map(|b| match diffusion && self.diffuses(b) {
                true => None,
                false => self.lit_pipeline_of(b, true, b.physical, false, false, true),
            })
            .collect();
        let lit_skinned_standard: Vec<Option<&wgpu::RenderPipeline>> = skinned_visible
            .iter()
            .map(|b| mirrored.then(|| self.lit_pipeline_of(b, true, false, false, false, false))?)
            .collect();
        let shadow_skinned: Vec<Option<&wgpu::RenderPipeline>> = skinned_batches
            .iter()
            .map(|b| b.cast.then(|| self.skinned_shadow_pipeline_of(b))?)
            .collect();
        let prepass_skinned: Vec<Option<&wgpu::RenderPipeline>> = if prepass {
            skinned_visible
                .iter()
                .zip(&lit_skinned)
                .map(|(b, lit)| {
                    // Its depth alone would leave a hole in the picture.
                    if lit.is_none() && !(diffusion && self.diffuses(b)) {
                        return None;
                    }
                    let hooked = b.shader.and_then(|sh| {
                        self.rw.cache.hook_prepass_pipelines.get(&(
                            sh,
                            b.faces,
                            true,
                            b.lit_discard(1),
                            b.own_weather(true),
                        ))
                    });
                    let array = self
                        .lit
                        .array_maps
                        .as_ref()
                        .filter(|_| b.array)
                        .and_then(|a| {
                            a.prepass
                                .get(&(b.faces, true, b.lit_discard(1), b.own_weather(true)))
                        });
                    hooked
                        .or(array)
                        .map(|p| p.get(b.features(true, self.frame_features)))
                        .or_else(|| {
                            self.prepass
                                .prepass_pipelines
                                .get(&(b.faces, true, b.lit_discard(1)))
                                .map(|p| p.get(b.features(true, self.frame_features)))
                        })
                        .unwrap_or(lit_skinned[0])
                })
                .collect()
        } else {
            Vec::new()
        };
        SkinnedPipelines {
            lit: lit_skinned,
            lit_standard: lit_skinned_standard,
            shadow: shadow_skinned,
            prepass: prepass_skinned,
        }
    }
}
