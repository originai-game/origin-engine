//! The cloud pass's wiring (render/pass_clouds.rs): its targets' sizes and
//! formats and its pipelines, the march at half or a quarter of the frame's size and the
//! resolve of its history (clouds/temporal.rs).

use super::temporal::CloudsTemporal;

/// Format of the cloud depth target (`x`: effective ray distance in metres,
/// `y`: scene truncation bound; non-filterable, read via `textureLoad`) on a
/// device with `caps`: two 32-bit channels where it can draw into them,
/// else four (the compatibility and GL tiers' ceilings).
pub(crate) fn cloud_depth_format(caps: crate::Caps) -> wgpu::TextureFormat {
    if caps.contains(crate::Caps::RG32_RENDERABLE) {
        wgpu::TextureFormat::Rg32Float
    } else {
        wgpu::TextureFormat::Rgba32Float
    }
}

/// The main camera's clouds, and each mirror's, marched at the frame's size (the mirror's) over [`crate::RenderQuality::cloud_texel`] (half or a quarter;
/// render/pass_clouds.rs, sky.wgsl `fs_clouds_low`): a march is the sky's whole cost and a cloud has no edge a pixel
/// wide. A frame that has the frame before's clouds
/// marches one texel of each two by two and reprojects the rest ([`CloudsTemporal`]); a mirror marches them all.
pub(crate) struct CloudsLow {
    /// The cloud target's group in the sky's draw (group 2).
    pub layout: wgpu::BindGroupLayout,
    /// Group 2 for bilateral over-opaque compositing (`clouds`, `scene_depth`, `clouds.depth`).
    pub over_opaque_layout: wgpu::BindGroupLayout,
    /// The march into the cloud target, or into the quarter target in a frame that reprojects.
    pub march: CloudsDraw,
    /// The march in a frame with a prepass: skips foreground-occluded texels and truncates rays at scene surfaces.
    pub march_depth: CloudsDraw,
    /// The history reprojected around this frame's quarter march, into the cloud target.
    pub resolve: CloudsDraw,
    /// The procedural sky drawn at the frame's size under the cloud target's clouds, in place of
    /// `SkyState::sky_look_pipeline`.
    pub sky: crate::deferred::Sampled<wgpu::RenderPipeline>,
    /// Cached group 2 binding the low-res cloud target for `sky`.
    pub sky_cache: std::cell::RefCell<crate::gpu::bind_cache::SingleBindCache<wgpu::TextureView>>,
    /// Depth-aware bilateral composite drawing clouds OVER opaque/water pixels (`depth_compare: Less`).
    pub over_opaque: crate::deferred::Sampled<wgpu::RenderPipeline>,
    pub over_opaque_cache: std::cell::RefCell<
        crate::gpu::bind_cache::SingleBindCache<(
            wgpu::TextureView,
            wgpu::TextureView,
            wgpu::TextureView,
        )>,
    >,
    pub temporal: CloudsTemporal,
}

/// A draw of the cloud pass (a march or the resolve) into its colour and its depth: one pipeline writing both where
/// the device draws into more than one colour target ([`crate::Caps::MRT`]), else one pipeline for each (sky.wgsl
/// `CLOUDS_PART`), drawn in turn. Every tier marches the same texels and resolves them alike.
pub(crate) struct CloudsDraw(pub Vec<crate::deferred::Deferred<wgpu::RenderPipeline>>);

impl CloudsDraw {
    /// Its pipelines, once all are made.
    pub fn get(&self) -> Option<Vec<&wgpu::RenderPipeline>> {
        self.0.iter().map(crate::deferred::Deferred::get).collect()
    }

    /// Draws `pipelines` ([`CloudsDraw::get`]) over the whole of `targets`, the colour and the depth: in one pass with
    /// a pipeline that writes both, or one pass a target with a pipeline for each. `groups` are bound from 0.
    /// The passes drawn.
    pub fn draw(
        pipelines: &[&wgpu::RenderPipeline],
        encoder: &mut crate::Encoder,
        targets: [&wgpu::TextureView; 2],
        groups: [Option<&wgpu::BindGroup>; 3],
        label: &str,
    ) -> u32 {
        let attachments = Self::cleared(targets);
        for (k, pipeline) in pipelines.iter().enumerate() {
            let color_attachments = if pipelines.len() == 1 {
                &attachments[..]
            } else {
                &attachments[k..=k]
            };
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some(label),
                color_attachments,
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_pipeline(pipeline);
            for (i, group) in (0..).zip(groups) {
                if let Some(group) = group {
                    pass.set_bind_group(i, group, &[]);
                }
            }
            pass.draw(0..3, 0..1);
        }
        pipelines.len() as u32
    }

    /// Leaves no cloud in `targets`: the frame's while its pipelines are being made. The graph lends their memory to
    /// other targets, so what an undrawn one holds is another pass's.
    pub fn clear(encoder: &mut crate::Encoder, targets: [&wgpu::TextureView; 2]) {
        for attachment in Self::cleared(targets) {
            encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("no clouds"),
                color_attachments: &[attachment],
                ..Default::default()
            });
        }
    }

    /// The colour and the depth as attachments, cleared to an open sky.
    fn cleared(
        targets: [&wgpu::TextureView; 2],
    ) -> [Option<wgpu::RenderPassColorAttachment<'_>>; 2] {
        let clear = [[0.0, 0.0, 0.0, 1.0], [0.0, -1.0, 0.0, 0.0]];
        std::array::from_fn(|k| {
            let [r, g, b, a] = clear[k];
            Some(wgpu::RenderPassColorAttachment {
                view: targets[k],
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color { r, g, b, a }),
                    store: wgpu::StoreOp::Store,
                },
            })
        })
    }
}

impl crate::deferred::Start for CloudsDraw {
    fn start(&self) {
        for p in &self.0 {
            crate::deferred::Start::start(p);
        }
    }
}

impl crate::deferred::Warm for CloudsDraw {
    fn warm(&self) -> bool {
        self.0.iter().any(crate::deferred::Warm::warm)
    }
}

/// The cloud target's size for a frame of `width` x `height` whose cloud
/// texel spans `texel` pixels each way.
pub(crate) fn low_size(width: u32, height: u32, texel: u32) -> (u32, u32) {
    ((width / texel).max(1), (height / texel).max(1))
}

/// A mirror's pixels a texel of its clouds spans each way, at every quality:
/// it marches every texel each frame, and the water's ripples blur them.
pub(crate) const MIRROR_TEXEL: u32 = 4;

/// The frame's pixels a cloud texel spans each way at `quality`
/// ([`crate::RenderQuality::cloud_texel`]).
pub(crate) fn texel_of(quality: &crate::RenderQuality) -> u32 {
    quality.cloud_texel.clamp(2, 4)
}

/// The quarter march's target for a cloud target of `size`: one texel of each two by two.
pub(crate) fn quarter_size((w, h): (u32, u32)) -> (u32, u32) {
    (w.div_ceil(2), h.div_ceil(2))
}
