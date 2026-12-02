//! A capture's filtering into an atlas layer: a reflection probe's and the
//! live sky's.

use super::*;

/// A capture's filtering (`probes.rs`, sky_capture.rs): its six faces
/// copied into its radiance cube's level 0 (`fs_probe_copy`), the
/// radiance's mips downsampled, with `sh` its harmonics projected
/// (`fs_sky_sh`), then each level of an atlas layer GGX-filtered from them
/// (`fs_oct_prefilter`), every pass's parameters written once. The layer is
/// given as its passes are recorded.
pub(crate) struct ProbeFilter {
    _params: wgpu::Buffer,
    /// The radiance's passes and the harmonics': (target, pipeline, group).
    chain: Vec<(wgpu::TextureView, usize, wgpu::BindGroup)>,
    /// Each atlas level's group, in level order.
    levels: Vec<wgpu::BindGroup>,
}

impl ProbeFilter {
    /// Its passes in order: six copies of the capture, six per lower
    /// radiance level, the harmonics when it has them, then one per atlas
    /// level.
    pub(crate) fn len(&self) -> usize {
        self.chain.len() + self.levels.len()
    }
}

impl IblGenerator {
    /// The filtering of a capture of face size `size` whose six faces are
    /// drawn into `capture` (one level), into `radiance` (a full chain),
    /// `sh` (the live sky's harmonics: sky_sh.rs; with them the capture's
    /// alpha is the inverse square root of the scale its radiance is stored with,
    /// which the filter keeps) and an atlas layer of side `atlas_size` and
    /// `atlas_levels` levels.
    #[allow(clippy::too_many_arguments)]
    pub(crate) fn probe_filter(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        capture: &wgpu::Texture,
        radiance: &wgpu::Texture,
        sh: Option<&wgpu::TextureView>,
        size: u32,
        (atlas_size, atlas_levels): (u32, u32),
    ) -> ProbeFilter {
        let mips = radiance.mip_level_count();
        let count = 6 * mips as usize + sh.is_some() as usize + atlas_levels as usize;
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("probe filter params"),
                size: SLOT * count as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut bytes = vec![0u8; SLOT as usize * count];
        let mut slot = 0;
        let mut group = |source: &wgpu::TextureView, p: Params| {
            let at = slot * SLOT as usize;
            bytes[at..at + std::mem::size_of::<Params>()].copy_from_slice(bytemuck::bytes_of(&p));
            let g = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("probe filter"),
                layout: &self.layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                            buffer: &params,
                            offset: slot as u64 * SLOT,
                            size: wgpu::BufferSize::new(std::mem::size_of::<Params>() as u64),
                        }),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: wgpu::BindingResource::Sampler(&self.views.sampler),
                    },
                    wgpu::BindGroupEntry {
                        binding: 3,
                        resource: wgpu::BindingResource::TextureView(source),
                    },
                    wgpu::BindGroupEntry {
                        binding: 4,
                        resource: wgpu::BindingResource::TextureView(&self.flat),
                    },
                ],
            });
            slot += 1;
            g
        };
        // The capture with harmonics is the live sky's, drawn in the
        // sky's stored scale with its inverse square root in the alpha.
        let base = Params {
            stored: [sh.is_some() as u32 as f32, 0.0, 0.0, 0.0],
            ..Params::of(size)
        };
        let mut chain = Vec::with_capacity(6 * mips as usize + 1);
        let captured = cube_view(capture, "probe capture");
        for face in 0..6 {
            chain.push((
                face_view(radiance, face, 0),
                PROBE_COPY,
                group(&captured, Params { face, ..base }),
            ));
        }
        for mip in 1..mips {
            let above = cube_view_mips(radiance, "probe above", mip - 1, 1);
            for face in 0..6 {
                chain.push((
                    face_view(radiance, face, mip),
                    DOWN,
                    group(&above, Params { face, ..base }),
                ));
            }
        }
        let full = cube_view(radiance, "probe radiance");
        if let Some(sh) = sh {
            chain.push((sh.clone(), SKY_SH, group(&full, base)));
        }
        let levels = (0..atlas_levels)
            .map(|level| group(&full, base.level(level, atlas_levels, atlas_size, 64)))
            .collect();
        crate::traffic::write_buffer(queue, &params, 0, &bytes);
        ProbeFilter {
            _params: params,
            chain,
            levels,
        }
    }

    /// Records `filter`'s passes, its levels into `layer` (an atlas layer's
    /// level targets: reflection_atlas.rs `AtlasLayers::layer`).
    pub(crate) fn record_probe_filter(
        &self,
        encoder: &mut crate::Encoder,
        filter: &ProbeFilter,
        layer: &[wgpu::TextureView],
    ) {
        self.record_filter_range(encoder, filter, 0..filter.len(), layer);
    }

    /// Records `filter`'s passes in `range` (the live sky spreads them over
    /// frames: sky_capture.rs), its levels into `layer`.
    pub(crate) fn record_filter_range(
        &self,
        encoder: &mut crate::Encoder,
        filter: &ProbeFilter,
        range: std::ops::Range<usize>,
        layer: &[wgpu::TextureView],
    ) {
        let first = filter.chain.len();
        let chain = filter
            .chain
            .iter()
            .map(|(t, p, g)| (t, *p, g))
            .chain(
                filter
                    .levels
                    .iter()
                    .zip(layer)
                    .map(|(g, t)| (t, OCT_PREFILTER, g)),
            )
            .enumerate()
            .filter(|(i, _)| range.contains(i))
            .map(|(_, (t, p, g))| (t, p, g, 0));
        debug_assert!(filter.len() - first == layer.len());
        record(encoder, &self.pipelines, chain);
    }
}
