//! Texture checks and uploads.

use super::*;

impl Renderer {
    /// Checks a texture before it is uploaded: its data, its format on this
    /// adapter and its size against the device's limit.
    pub(crate) fn check_texture(
        &self,
        index: usize,
        source: &TextureSource,
    ) -> Result<(), RenderError> {
        match source {
            TextureSource::Rgba(texture) => {
                let expected = texture.width as usize * texture.height as usize * 4;
                if texture.width == 0 || texture.height == 0 || texture.rgba.len() != expected {
                    return Err(RenderError::InvalidData(format!(
                        "texture {index}: {}x{} with {} bytes (expected {expected})",
                        texture.width,
                        texture.height,
                        texture.rgba.len()
                    )));
                }
            }
            TextureSource::Encoded(upload) => {
                let desc = &upload.desc;
                desc.validate(&upload.levels)
                    .map_err(|e| RenderError::InvalidData(format!("texture {index}: {e}")))?;
                if !self.info.texture_formats.supported.contains(&desc.format) {
                    return Err(RenderError::Unsupported(format!(
                        "texture {index}: {:?} on {} {:?} (supported: {:?}; transcode to RenderInfo::texture_formats)",
                        desc.format,
                        self.info.adapter,
                        self.info.backend,
                        self.info.texture_formats.supported
                    )));
                }
            }
            TextureSource::Target(_) => {}
        }
        let (width, height) = source.size();
        let max = self.device.limits().max_texture_dimension_2d;
        if width > max || height > max {
            return Err(RenderError::Unsupported(format!(
                "texture {index}: {width}x{height} exceeds this device's {max}x{max} (resize it, or cook a smaller level 0)"
            )));
        }
        Ok(())
    }

    /// Uploads a texture [`Renderer::check_texture`] accepted.
    /// Texture slot `index` on the GPU: its source uploaded, or for a
    /// removed slot the shared fallback (`default_white`, allocated once
    /// for the renderer): the slot's own texture is dropped and freed, and
    /// a stale material or a draw in flight still has something to sample.
    pub(crate) fn texture_for(
        &mut self,
        scene: &crate::RenderScene,
        index: usize,
        batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> Result<GpuTexture, RenderError> {
        if scene.texture_live(index) {
            let previous = self
                .rw
                .cache
                .textures
                .get(index)
                .map(|g| (g.format, g.view.texture().clone()));
            return Ok(self.upload_source(scene.texture_source(index)?, previous.as_ref(), batch));
        }
        Ok(GpuTexture {
            view: self.shared.default_white.clone(),
            format: TextureFormat::Rgba8,
            normal_ra: false,
            bytes: 0,
            target: false,
            alpha_bounds: FULL_UV,
        })
    }

    /// a deferred texture's shared 1x1 stand-in until a later frame uploads
    /// it: mid grey and transparent for colour, a flat normal for a
    /// two-channel or dual-plane normal map, white occlusion and roughness for
    /// another linear one.
    pub(crate) fn stand_in(&mut self, source: &TextureSource) -> GpuTexture {
        let (srgb, is_normal) = match source {
            TextureSource::Rgba(t) => (t.color_space == ColorSpace::Srgb, false),
            TextureSource::Encoded(u) => (
                u.desc.color_space == ColorSpace::Srgb,
                material::NormalEncoding::of(u.desc.format, u.desc.normal_ra)
                    != material::NormalEncoding::Xyz,
            ),
            TextureSource::Target(_) => (false, false),
        };
        let slot = if srgb {
            0
        } else if is_normal {
            1
        } else {
            2
        };
        let view = if let Some(cached) = &self.shared.stand_ins[slot] {
            cached.clone()
        } else {
            let rgba = match slot {
                0 => vec![128, 128, 128, 0],
                1 => vec![128, 128, 255, 255],
                _ => vec![255, 255, 0, 255],
            };
            let data = TextureData {
                width: 1,
                height: 1,
                rgba,
                color_space: if srgb {
                    ColorSpace::Srgb
                } else {
                    ColorSpace::Linear
                },
                mips: Mips::None,
            };
            let mut batch = crate::gpu::upload_budget::UploadBatch::new("stand-in texture", 1);
            let created = self.upload_texture(&data, &mut batch);
            batch.flush(&self.queue);
            self.shared.stand_ins[slot] = Some(created.clone());
            created
        };
        GpuTexture {
            view,
            format: TextureFormat::Rgba8,
            normal_ra: false,
            bytes: 0,
            target: false,
            alpha_bounds: FULL_UV,
        }
    }

    pub(crate) fn upload_source(
        &mut self,
        source: &TextureSource,
        previous: Option<&(TextureFormat, wgpu::Texture)>,
        batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> GpuTexture {
        match source {
            TextureSource::Rgba(texture) => GpuTexture {
                view: self.upload_texture(texture, batch),
                format: TextureFormat::Rgba8,
                normal_ra: false,
                bytes: rgba_texture_bytes(texture),
                target: false,
                alpha_bounds: rgba_alpha_bounds(texture),
            },
            TextureSource::Encoded(upload) => self.upload_encoded(upload, previous, batch),
            TextureSource::Target(t) => GpuTexture {
                view: targets::create(&self.device, *t).create_view(&Default::default()),
                format: TextureFormat::Rgba8,
                normal_ra: false,
                bytes: t.bytes(),
                target: true,
                alpha_bounds: FULL_UV,
            },
        }
    }

    fn upload_texture(
        &mut self,
        texture: &TextureData,
        batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> wgpu::TextureView {
        let format = match texture.color_space {
            ColorSpace::Srgb => wgpu::TextureFormat::Rgba8UnormSrgb,
            ColorSpace::Linear => wgpu::TextureFormat::Rgba8Unorm,
        };
        let mip_level_count = match texture.mips {
            Mips::Generate | Mips::Cutout { .. } => mips::mip_count(texture.width, texture.height),
            Mips::None => 1,
        };
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING
            | wgpu::TextureUsages::COPY_DST
            | wgpu::TextureUsages::COPY_SRC;
        if mip_level_count > 1 {
            usage |= wgpu::TextureUsages::RENDER_ATTACHMENT;
        }
        let size = wgpu::Extent3d {
            width: texture.width,
            height: texture.height,
            depth_or_array_layers: 1,
        };
        let tex = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture"),
            size,
            mip_level_count,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let write = |level: u32, rgba: &[u8]| {
            let (width, height) = ((size.width >> level).max(1), (size.height >> level).max(1));
            crate::traffic::write_texture(
                &self.queue,
                wgpu::TexelCopyTextureInfo {
                    texture: &tex,
                    mip_level: level,
                    origin: wgpu::Origin3d::ZERO,
                    aspect: wgpu::TextureAspect::All,
                },
                rgba,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 4),
                    rows_per_image: Some(height),
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        };
        write(0, &texture.rgba);
        if let Mips::Cutout { tiles } = texture.mips {
            for (level, rgba) in (1..).zip(og_render_data::cutout::levels(texture, tiles)) {
                write(level, &rgba);
            }
        } else if mip_level_count > 1 {
            // Batch mip generation across textures while capping passes per
            // command buffer below Metal's MAX_COMMAND_BUFFERS budget.
            let enc = batch.reserve_passes(&self.device, &self.queue, mip_level_count - 1);
            self.mips.generate(&self.device, enc, &tex);
        }
        tex.create_view(&Default::default())
    }

    /// A texture whose levels arrive encoded (no mip generation). When
    /// `desc.total_mip_levels > desc.mip_levels` (delta `#mips` streaming) and
    /// `previous` holds the resident GPU tail of matching format and size,
    /// uploads only top levels `0..desc.mip_levels` and splices the remaining
    /// tail levels on the GPU via `copy_texture_to_texture`.
    fn upload_encoded(
        &self,
        upload: &TextureUpload,
        previous: Option<&(TextureFormat, wgpu::Texture)>,
        batch: &mut crate::gpu::upload_budget::UploadBatch,
    ) -> GpuTexture {
        use crate::texture::TextureFormatGpu;
        let desc = &upload.desc;
        let format = desc.format.wgpu(desc.color_space).expect("checked");
        let total_mips = desc.total_mip_levels.max(desc.mip_levels);
        if total_mips > desc.mip_levels
            && let Some((prev_fmt, prev_tex)) = previous
        {
            let tail_mips = total_mips - desc.mip_levels;
            let tail_w = (desc.width >> desc.mip_levels).max(1);
            let tail_h = (desc.height >> desc.mip_levels).max(1);
            if *prev_fmt == desc.format
                && prev_tex.format() == format
                && prev_tex.width() == tail_w
                && prev_tex.height() == tail_h
                && prev_tex.mip_level_count() >= tail_mips
                && prev_tex.usage().contains(wgpu::TextureUsages::COPY_SRC)
            {
                let texture = self.device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("texture (encoded, spliced)"),
                    size: wgpu::Extent3d {
                        width: desc.width,
                        height: desc.height,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: total_mips,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING
                        | wgpu::TextureUsages::COPY_DST
                        | wgpu::TextureUsages::COPY_SRC,
                    view_formats: &[],
                    texture_binding_view_dimension: None,
                });
                write_encoded_levels(&self.queue, &texture, desc, format, &upload.levels);
                let (bw, bh) = format.block_dimensions();
                let encoder = batch.encoder(&self.device);
                for l in 0..tail_mips {
                    let lw = (tail_w >> l).max(1);
                    let lh = (tail_h >> l).max(1);
                    let cw = lw.div_ceil(bw) * bw;
                    let ch = lh.div_ceil(bh) * bh;
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            texture: prev_tex,
                            mip_level: l,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::TexelCopyTextureInfo {
                            texture: &texture,
                            mip_level: desc.mip_levels + l,
                            origin: wgpu::Origin3d::ZERO,
                            aspect: wgpu::TextureAspect::All,
                        },
                        wgpu::Extent3d {
                            width: cw,
                            height: ch,
                            depth_or_array_layers: 1,
                        },
                    );
                }
                let bytes = (0..total_mips)
                    .map(|l| desc.format.level_bytes(desc.width, desc.height, l) as u64)
                    .sum();
                return GpuTexture {
                    view: texture.create_view(&Default::default()),
                    format: desc.format,
                    normal_ra: desc.normal_ra,
                    bytes,
                    target: false,
                    alpha_bounds: FULL_UV,
                };
            }
        }
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: Some("texture (encoded)"),
            size: wgpu::Extent3d {
                width: desc.width,
                height: desc.height,
                depth_or_array_layers: 1,
            },
            mip_level_count: desc.mip_levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_DST
                | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        write_encoded_levels(&self.queue, &texture, desc, format, &upload.levels);
        GpuTexture {
            view: texture.create_view(&Default::default()),
            format: desc.format,
            normal_ra: desc.normal_ra,
            bytes: upload.levels.iter().map(|l| l.len() as u64).sum(),
            target: false,
            alpha_bounds: FULL_UV,
        }
    }
}

const FULL_UV: [f32; 4] = [0.0, 0.0, 1.0, 1.0];

/// Writes every encoded mip level directly via `traffic::write_texture`,
/// avoiding CPU-side mip concatenation copies.
fn write_encoded_levels(
    queue: &wgpu::Queue,
    texture: &wgpu::Texture,
    desc: &crate::TextureDesc,
    format: wgpu::TextureFormat,
    levels: &[crate::Texels],
) {
    let (bw, bh) = format.block_dimensions();
    let block_bytes = desc.format.block_bytes();
    for (level, data) in levels.iter().enumerate() {
        let lw = (desc.width >> level).max(1);
        let lh = (desc.height >> level).max(1);
        let blocks_w = lw.div_ceil(bw);
        let blocks_h = lh.div_ceil(bh);
        crate::traffic::write_texture(
            queue,
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: level as u32,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            &data.bytes(),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(blocks_w * block_bytes),
                rows_per_image: Some(blocks_h),
            },
            wgpu::Extent3d {
                width: blocks_w * bw,
                height: blocks_h * bh,
                depth_or_array_layers: 1,
            },
        );
    }
}

/// Computes the tight non-transparent UV box `[u0, v0, u1, v1]` of an RGBA8
/// texture, padded by one texel on each side so bilinear filtering outside the
/// box is guaranteed to sample zero alpha.
fn rgba_alpha_bounds(texture: &TextureData) -> [f32; 4] {
    let (w, h) = (texture.width, texture.height);
    if w < 4 || h < 4 || texture.rgba.len() < (w as usize) * (h as usize) * 4 {
        return FULL_UV;
    }
    let (mut min_x, mut min_y) = (w, h);
    let (mut max_x, mut max_y) = (0u32, 0u32);
    for y in 0..h {
        let row = (y as usize) * (w as usize) * 4;
        for x in 0..w {
            if texture.rgba[row + (x as usize) * 4 + 3] > 0 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    if min_x > max_x {
        return FULL_UV;
    }
    let u0 = min_x.saturating_sub(1) as f32 / w as f32;
    let v0 = min_y.saturating_sub(1) as f32 / h as f32;
    let u1 = (max_x + 2).min(w) as f32 / w as f32;
    let v1 = (max_y + 2).min(h) as f32 / h as f32;
    if (u1 - u0) * (v1 - v0) >= 0.98 {
        return FULL_UV;
    }
    [u0, v0, u1, v1]
}
