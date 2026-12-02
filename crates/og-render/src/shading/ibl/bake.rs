//! Cooked-map cubes made on the GPU: an uncooked equirectangular image
//! prefiltered as the cook would, and a radiance cube prefiltered into a
//! map's levels (a reflection probe's capture read back for `og bake
//! probes`).

use super::*;

impl IblGenerator {
    /// Prefilters an uncooked equirectangular image into a map the IBL
    /// passes read as they read a cooked one: the image resampled into a
    /// radiance cube of `image.size` (2x2 samples per texel, as the cook's
    /// bake), its mips box-filtered, and level `m` of the result
    /// GGX-filtered from them at roughness [`prefilter_roughness`]`(m)`
    /// with the cook's 256 samples (level 0 the radiance itself), every
    /// pass on the GPU.
    pub(crate) fn bake_equirect(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        image: &crate::EnvironmentEquirect,
    ) -> (wgpu::Texture, wgpu::TextureView) {
        let extent = wgpu::Extent3d {
            width: image.width,
            height: image.height,
            depth_or_array_layers: 1,
        };
        let flat = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("environment equirect"),
            size: extent,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: wgpu::TextureFormat::Rgb9e5Ufloat,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        crate::traffic::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture: &flat,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            bytemuck::cast_slice(&image.texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(4 * image.width),
                rows_per_image: Some(image.height),
            },
            extent,
        );
        let flat_view = flat.create_view(&Default::default());
        let n = image.size;
        let mips = n.ilog2() + 1;
        let radiance = cube_texture(device, "environment radiance", n, mips);
        let out = cube_texture(device, "environment map", n, PREFILTER_MIPS);
        let mut draws = Vec::new();
        // The equirect passes sample no cube: any will do.
        for face in 0..6 {
            draws.push(Draw {
                target: face_view(&radiance, face, 0),
                pipeline: EQUIRECT,
                source: self.views.sky.clone(),
                params: Params {
                    face,
                    ..Params::of(n)
                },
            });
        }
        self.radiance_chain(&radiance, n, &mut draws);
        self.cube_levels(
            &radiance,
            &out,
            n,
            |mip| if mip == 0 { 1 } else { 256 },
            &mut draws,
        );
        self.record_draws(device, queue, "environment bake", &flat_view, &draws);
        let view = cube_view(&out, "environment map");
        (out, view)
    }

    /// `radiance` (`size` a face, its level 0 drawn) GGX-prefiltered into a
    /// new cube of a cooked map's [`PREFILTER_MIPS`] levels at their
    /// roughness ([`prefilter_roughness`]), of side `side`: a reflection
    /// probe's capture as `og bake probes` keeps it (probes.rs `read_back`).
    pub(crate) fn prefilter_cube(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        radiance: &wgpu::Texture,
        size: u32,
        side: u32,
    ) -> wgpu::Texture {
        let out = cube_texture(device, "probe read back", side, PREFILTER_MIPS);
        let mut draws = Vec::new();
        self.cube_levels(
            radiance,
            &out,
            size,
            |mip| prefilter_samples(mip, 64),
            &mut draws,
        );
        self.record_draws(device, queue, "probe read back", &self.flat, &draws);
        out
    }

    /// The draws of `radiance`'s lower levels, each box-filtered from the
    /// one above.
    fn radiance_chain(&self, radiance: &wgpu::Texture, size: u32, draws: &mut Vec<Draw>) {
        for mip in 1..radiance.mip_level_count() {
            let above = cube_view_mips(radiance, "radiance above", mip - 1, 1);
            for face in 0..6 {
                draws.push(Draw {
                    target: face_view(radiance, face, mip),
                    pipeline: DOWN,
                    source: above.clone(),
                    params: Params {
                        face,
                        ..Params::of(size)
                    },
                });
            }
        }
    }

    /// The draws of `out`'s levels from `radiance` (`size` a face), level
    /// `m` at roughness [`prefilter_roughness`]`(m)` with `samples(m)`
    /// samples a texel.
    fn cube_levels(
        &self,
        radiance: &wgpu::Texture,
        out: &wgpu::Texture,
        size: u32,
        samples: impl Fn(u32) -> u32,
        draws: &mut Vec<Draw>,
    ) {
        let full = cube_view(radiance, "radiance");
        for mip in 0..out.mip_level_count() {
            for face in 0..6 {
                draws.push(Draw {
                    target: face_view(out, face, mip),
                    pipeline: PREFILTER,
                    source: full.clone(),
                    params: Params {
                        face,
                        roughness: prefilter_roughness(mip),
                        sample_count: samples(mip),
                        ..Params::of(size)
                    },
                });
            }
        }
    }

    /// Records and submits `draws`, `flat` the equirect image they read.
    fn record_draws(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        flat: &wgpu::TextureView,
        draws: &[Draw],
    ) {
        let params = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size: SLOT * draws.len() as u64,
                usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        let mut bytes = vec![0u8; SLOT as usize * draws.len()];
        for (i, d) in draws.iter().enumerate() {
            let at = i * SLOT as usize;
            bytes[at..at + std::mem::size_of::<Params>()]
                .copy_from_slice(bytemuck::bytes_of(&d.params));
        }
        crate::traffic::write_buffer(queue, &params, 0, &bytes);
        let groups: Vec<wgpu::BindGroup> = draws
            .iter()
            .map(|d| {
                Self::group_over(
                    device,
                    &self.layout,
                    &params,
                    &self.views.sampler,
                    &d.source,
                    &d.source,
                    flat,
                )
            })
            .collect();
        let mut encoder =
            device.create_command_encoder(&wgpu::CommandEncoderDescriptor { label: Some(label) });
        record(
            &mut encoder,
            &self.pipelines,
            draws
                .iter()
                .zip(&groups)
                .enumerate()
                .map(|(i, (d, g))| (&d.target, d.pipeline, g, (i as u64 * SLOT) as u32)),
        );
        queue.submit(Some(encoder.finish()));
    }
}

/// One pass of a bake: its target, pipeline, source cube and parameters.
struct Draw {
    target: wgpu::TextureView,
    pipeline: usize,
    source: wgpu::TextureView,
    params: Params,
}
