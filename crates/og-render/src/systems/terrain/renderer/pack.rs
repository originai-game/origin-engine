//! A terrain's layer maps packed into two texture arrays of the renderer's
//! own (`MipGenerator::record_data`): the albedos (sRGB RGBA8, the height in alpha)
//! and the normal maps (RGBA8 as their texture holds them, the cell id in
//! alpha; a map of x and y alone keeps its layer's bit, terrain_layers.wgsl
//! `layer_normal_texel`). Each layer's texture is drawn into its slice at
//! the array's size: the largest of its textures, rounded up to a power of
//! two, at most [`MAX_PACKED_SIZE`]. Then every level of every slice is
//! filled from the level above. A layer without a texture has no slice
//! (its colour alone); layers naming the same texture share one. The
//! arrays are packed again only when a layer's texture or its revision
//! changes ([`MapsKey`]), and are freed with the terrain's slot.

use super::*;

/// The largest side a packed slice has: a 2048² sRGB slice with its mips
/// is 21 MiB, sixteen of them 341 MiB per array.
pub(in super::super) const MAX_PACKED_SIZE: u32 = 2048;

/// What a terrain's arrays were packed from: each layer's albedo, then
/// each layer's normal map, as (texture, its revision).
pub(in super::super) type MapsKey = [Option<(TextureHandle, u64)>; 2 * MAX_TERRAIN_LAYERS];

/// The slices a layer's maps are in, and how its normal map encodes tangent XY
/// (`two_channel`: BC5/EAC RG11 in `.rg`; `normal_ra`: dual-plane ASTC/BC7/ETC2 in `.ra`).
#[derive(Clone, Copy, Debug, Default)]
pub(in super::super) struct LayerSlices {
    pub albedo: Option<u32>,
    pub normal: Option<u32>,
    pub two_channel: bool,
    pub normal_ra: bool,
}

/// A terrain's packed layer maps.
pub(in super::super) struct LayerMaps {
    pub key: MapsKey,
    /// The arrays as bound (`D2Array`): packed, or the one-slice stand-in
    /// when no layer has a map of that kind.
    pub albedo: wgpu::TextureView,
    pub normal: wgpu::TextureView,
    pub layers: [LayerSlices; MAX_TERRAIN_LAYERS],
}

pub(in super::super) struct LayerPacker {
    sampler: wgpu::Sampler,
    /// Stand-ins bound where no layer has a map: white, and the flat normal.
    white: wgpu::TextureView,
    flat: wgpu::TextureView,
}

/// The albedo array's format and the normal array's.
const FORMATS: [wgpu::TextureFormat; 2] = [
    wgpu::TextureFormat::Rgba8UnormSrgb,
    wgpu::TextureFormat::Rgba8Unorm,
];

impl LayerPacker {
    pub(super) fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> LayerPacker {
        // The layers repeat, so their edges filter across to the other side.
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("terrain pack"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let solid = |label, rgba: [u8; 4]| {
            wgpu::util::DeviceExt::create_texture_with_data(
                device,
                queue,
                &wgpu::TextureDescriptor {
                    label: Some(label),
                    size: wgpu::Extent3d {
                        width: 1,
                        height: 1,
                        depth_or_array_layers: 1,
                    },
                    mip_level_count: 1,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: wgpu::TextureFormat::Rgba8Unorm,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    // Bound as a 1-layer array (WebGPU compatibility mode infers `2d`).
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
                },
                wgpu::util::TextureDataOrder::LayerMajor,
                &rgba,
            )
            .create_view(&array_view())
        };
        LayerPacker {
            sampler,
            white: solid("terrain layers: no albedo", [255; 4]),
            flat: solid("terrain layers: no normal map", [128, 128, 255, 255]),
        }
    }

    /// Packs the maps `key` names, each texture's view as `textures`
    /// resolves it (checked by the caller), and records the passes on a
    /// command buffer of its own, submitted before the frame's.
    pub(super) fn pack<'t>(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        mips: &mut crate::mips::MipGenerator,
        key: MapsKey,
        textures: impl Fn(TextureHandle) -> Option<(&'t wgpu::TextureView, bool)>,
    ) -> LayerMaps {
        let mut layers = [LayerSlices::default(); MAX_TERRAIN_LAYERS];
        let (albedos, normals) = key.split_at(MAX_TERRAIN_LAYERS);
        // Each kind's distinct textures, in layer order: one slice each.
        let mut sources: [Vec<&wgpu::TextureView>; 2] = [Vec::new(), Vec::new()];
        for (kind, maps) in [albedos, normals].into_iter().enumerate() {
            let mut slices: Vec<TextureHandle> = Vec::new();
            for (i, map) in maps.iter().enumerate() {
                let Some((h, _)) = map else { continue };
                let Some((view, normal_ra)) = textures(*h) else {
                    continue;
                };
                let at = slices.iter().position(|s| s == h).unwrap_or_else(|| {
                    slices.push(*h);
                    sources[kind].push(view);
                    slices.len() - 1
                }) as u32;
                if kind == 0 {
                    layers[i].albedo = Some(at);
                } else {
                    layers[i].normal = Some(at);
                    layers[i].two_channel = two_channel(view.texture().format());
                    layers[i].normal_ra = normal_ra;
                }
            }
        }
        let mut encoder = crate::Encoder::untimed(device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("terrain pack"),
            },
        ));
        let [albedo, normal] = [0, 1]
            .map(|kind| self.pack_array(device, mips, &mut encoder, &sources[kind], FORMATS[kind]));
        queue.submit(Some(encoder.finish()));
        LayerMaps {
            key,
            albedo: albedo.unwrap_or_else(|| self.white.clone()),
            normal: normal.unwrap_or_else(|| self.flat.clone()),
            layers,
        }
    }

    /// One array of `sources` (none: no array), its slices drawn and its
    /// levels filled.
    fn pack_array(
        &self,
        device: &wgpu::Device,
        mips: &mut crate::mips::MipGenerator,
        encoder: &mut crate::Encoder,
        sources: &[&wgpu::TextureView],
        format: wgpu::TextureFormat,
    ) -> Option<wgpu::TextureView> {
        // Fast path: when all sources share the exact same compressed format,
        // dimensions, and mip chain, copy blocks directly into a compressed
        // D2Array without decompressing to RGBA8 or capping at MAX_PACKED_SIZE.
        if let Some(first) = sources.first() {
            let t0 = first.texture();
            let fmt = t0.format();
            let (w, h, mips) = (t0.width(), t0.height(), t0.mip_level_count());
            let direct_copy = fmt.is_compressed()
                && sources.iter().all(|v| {
                    let t = v.texture();
                    t.format() == fmt
                        && t.width() == w
                        && t.height() == h
                        && t.mip_level_count() == mips
                        && t.usage().contains(wgpu::TextureUsages::COPY_SRC)
                });
            if direct_copy {
                let texture = device.create_texture(&wgpu::TextureDescriptor {
                    label: Some("terrain layers (compressed)"),
                    size: wgpu::Extent3d {
                        width: w,
                        height: h,
                        depth_or_array_layers: sources.len() as u32,
                    },
                    mip_level_count: mips,
                    sample_count: 1,
                    dimension: wgpu::TextureDimension::D2,
                    format: fmt,
                    usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
                    view_formats: &[],
                    texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
                });
                let (bw, bh) = fmt.block_dimensions();
                for (slice, source) in sources.iter().enumerate() {
                    let src = source.texture();
                    for level in 0..mips {
                        let lw = (w >> level).max(1);
                        let lh = (h >> level).max(1);
                        let cw = lw.div_ceil(bw) * bw;
                        let ch = lh.div_ceil(bh) * bh;
                        encoder.copy_texture_to_texture(
                            wgpu::TexelCopyTextureInfo {
                                texture: src,
                                mip_level: level,
                                origin: wgpu::Origin3d::ZERO,
                                aspect: wgpu::TextureAspect::All,
                            },
                            wgpu::TexelCopyTextureInfo {
                                texture: &texture,
                                mip_level: level,
                                origin: wgpu::Origin3d {
                                    x: 0,
                                    y: 0,
                                    z: slice as u32,
                                },
                                aspect: wgpu::TextureAspect::All,
                            },
                            wgpu::Extent3d {
                                width: cw,
                                height: ch,
                                depth_or_array_layers: 1,
                            },
                        );
                    }
                }
                return Some(texture.create_view(&wgpu::TextureViewDescriptor {
                    label: Some("terrain layers (compressed)"),
                    dimension: Some(wgpu::TextureViewDimension::D2Array),
                    ..Default::default()
                }));
            }
        }
        let largest = sources
            .iter()
            .map(|v| {
                let t = v.texture();
                t.width().max(t.height())
            })
            .max()?;
        let size = largest
            .next_power_of_two()
            .min(MAX_PACKED_SIZE)
            .min(device.limits().max_texture_dimension_2d);
        let levels = crate::mips::mip_count(size, size);
        // WebGPU compatibility mode cannot sample a D2 slice of an array.
        // There only, build each chain in the same temporary 2D texture.
        let compat = cfg!(target_arch = "wasm32")
            && !device
                .features()
                .contains(wgpu::Features::CORE_FEATURES_AND_LIMITS);
        let desc = wgpu::TextureDescriptor {
            label: Some("terrain layers"),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: sources.len() as u32,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | if compat {
                    wgpu::TextureUsages::COPY_DST
                } else {
                    wgpu::TextureUsages::RENDER_ATTACHMENT
                },
            view_formats: &[],
            texture_binding_view_dimension: compat.then_some(wgpu::TextureViewDimension::D2Array),
        };
        let texture = device.create_texture(&desc);
        let scratch = compat.then(|| {
            device.create_texture(&wgpu::TextureDescriptor {
                size: wgpu::Extent3d {
                    depth_or_array_layers: 1,
                    ..desc.size
                },
                usage: wgpu::TextureUsages::TEXTURE_BINDING
                    | wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::COPY_SRC,
                texture_binding_view_dimension: None,
                ..desc
            })
        });
        for (slice, source) in sources.iter().enumerate() {
            let slice = slice as u32;
            let views: Vec<_> = (0..levels)
                .map(|level| {
                    scratch
                        .as_ref()
                        .unwrap_or(&texture)
                        .create_view(&wgpu::TextureViewDescriptor {
                            label: Some("terrain layers: slice"),
                            dimension: Some(wgpu::TextureViewDimension::D2),
                            base_mip_level: level,
                            mip_level_count: Some(1),
                            base_array_layer: if compat { 0 } else { slice },
                            array_layer_count: Some(1),
                            ..Default::default()
                        })
                })
                .collect();
            mips.record_data(device, encoder, source, &self.sampler, &views);
            if let Some(src) = &scratch {
                for mip_level in 0..levels {
                    let side = size >> mip_level;
                    encoder.copy_texture_to_texture(
                        wgpu::TexelCopyTextureInfo {
                            mip_level,
                            ..src.as_image_copy()
                        },
                        wgpu::TexelCopyTextureInfo {
                            mip_level,
                            origin: wgpu::Origin3d {
                                z: slice,
                                ..Default::default()
                            },
                            ..texture.as_image_copy()
                        },
                        wgpu::Extent3d {
                            width: side,
                            height: side,
                            depth_or_array_layers: 1,
                        },
                    );
                }
            }
        }
        Some(texture.create_view(&array_view()))
    }
}

/// Every slice and level of an array, bound as one.
fn array_view() -> wgpu::TextureViewDescriptor<'static> {
    wgpu::TextureViewDescriptor {
        dimension: Some(wgpu::TextureViewDimension::D2Array),
        ..Default::default()
    }
}

/// Whether a normal map of `format` holds x and y alone (BC5, EAC RG11:
/// what a `kind normal` texture transcodes to where the adapter has
/// them), its z left for the shader to rebuild.
fn two_channel(format: wgpu::TextureFormat) -> bool {
    matches!(
        format,
        wgpu::TextureFormat::Bc5RgUnorm | wgpu::TextureFormat::EacRg11Unorm
    )
}
