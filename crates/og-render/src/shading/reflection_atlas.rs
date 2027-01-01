//! The reflection atlas (reflect.wgsl): what every lit surface reflects,
//! the environment's light and every reflection probe's capture, in one 2D
//! array at frame binding 3, so the lit pipelines spend one texture slot on
//! all of them and a draw binds no group of its own for its probe.
//!
//! - Layer 0 is the environment (the sky, a cooked map or the live sky's
//!   capture: ibl.rs, sky_capture.rs), each further layer a probe's
//!   capture (probes.rs). Every layer is an octahedral map of the sphere,
//!   y up, GGX-prefiltered into the array's levels, level `m` at roughness
//!   [`level_roughness`] (reflect.wgsl `prefilter_lod`'s inverse).
//! - The map takes [`CONTENT`] of a layer's side; the rest is a border in
//!   which the map is folded over its edges (ibl.wgsl `oct_texel_dir`),
//!   one texel wide at the smallest level ([`SMALLEST`] texels), so a
//!   bilinear or trilinear read never crosses a seam and every level is
//!   read at the same coordinates.
//! - One layer more, the last, holds what a room's layer held while its new
//!   capture comes in (probes.rs).
//! - The probes a fragment takes are found per pixel in the probe table
//!   ([`probe_table`]), rows of the probe buffer's header (frame binding 8,
//!   lightmap.rs) written each frame: no draw is split by probe.
//! - Its layers and side are the frame's quality's
//!   ([`crate::RenderQuality::reflection_layers`],
//!   [`crate::RenderQuality::reflection_size`]) within the tier's
//!   ([`layer_cap`]); a probe past the layers is not drawn. Changing either
//!   makes the atlas again, and with it the environment, the probes'
//!   captures and the live sky's.

use crate::HDR_FORMAT;
use crate::probes::ReflectionProbe;
use glam::Vec3;

/// The octahedral map's share of a layer's side (reflect.wgsl
/// `REFLECT_CONTENT`): a border of a sixteenth on each side.
pub(crate) const CONTENT: f32 = 1.0 - 2.0 / SMALLEST as f32;
/// The smallest level's side: its border one texel.
const SMALLEST: u32 = 16;
/// The sides a layer may take.
pub(crate) const MIN_SIZE: u32 = 32;
pub(crate) const MAX_SIZE: u32 = 1024;

/// Where the sky's harmonics sit in the probe buffer's header
/// (sky_sh.wgsl `SKY_SH_AT`): [`crate::sky_sh::ROWS`] after the irradiance field's
/// (field.rs).
pub(crate) const SKY_SH_AT: usize = crate::field::HEADER_ROWS;
const _: () = assert!(SKY_SH_AT == 38, "SKY_SH_AT in sky_sh.wgsl");
/// Where the probe table sits (reflect.wgsl `REFLECT_AT`): two rows of
/// the probes' reach, then three a probe, and three for one's last capture.
pub(crate) const REFLECT_AT: usize = SKY_SH_AT + crate::sky_sh::ROWS;
pub(crate) const REFLECT_ROWS: usize = 2 + 3 * (crate::MAX_REFLECTION_PROBES + 1);
const _: () = assert!(REFLECT_AT == 50, "REFLECT_AT in reflect.wgsl");

/// The most probe layers a tier draws: 16 on a full device, 8 in WebGPU's
/// compatibility mode and the mini-game tier, 4 on GL.
pub(crate) fn layer_cap(tier: crate::Tier) -> u32 {
    match tier {
        crate::Tier::Full => crate::MAX_REFLECTION_PROBES as u32,
        crate::Tier::Compat | crate::Tier::MiniGame => 8,
        crate::Tier::Gl => 4,
    }
}

/// The levels of a layer of side `size`: down to [`SMALLEST`] texels.
pub(crate) fn levels(size: u32) -> u32 {
    (size / SMALLEST).max(1).ilog2() + 1
}

/// The perceptual roughness level `level` of `levels` holds: reflect.wgsl's
/// `prefilter_lod` inverted (evenly spaced, 0 to 1).
pub(crate) fn level_roughness(level: u32, levels: u32) -> f32 {
    (level as f32 / (levels.max(2) - 1) as f32).min(1.0)
}

/// The GGX samples a texel of level `level` of `levels` takes: one for
/// level 0 (roughness 0: the radiance's own direction), else up to
/// `samples`, fewer for a smooth level (twice its roughness of them, at
/// least a quarter), each read at the level of its own solid angle
/// (ibl.wgsl `ggx_prefilter`'s filtered importance sampling).
pub(crate) fn level_samples(level: u32, levels: u32, samples: u32) -> u32 {
    if level == 0 {
        return 1;
    }
    let scaled = (2.0 * level_roughness(level, levels) * samples as f32).round() as u32;
    scaled.clamp((samples / 4).max(1), samples)
}

/// A texture of `layers` atlas layers of side `size`, every level of each a
/// render target: the atlas itself, or the live sky's layer it fills
/// before the copy into the atlas (sky_capture.rs).
pub(crate) struct AtlasLayers {
    pub texture: wgpu::Texture,
    /// Per layer, its levels as render targets.
    targets: Vec<Vec<wgpu::TextureView>>,
    pub size: u32,
}

impl AtlasLayers {
    pub fn new(device: &wgpu::Device, label: &str, layers: u32, size: u32) -> AtlasLayers {
        let size = size.clamp(MIN_SIZE, MAX_SIZE).next_power_of_two();
        let levels = levels(size);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: size,
                height: size,
                depth_or_array_layers: layers,
            },
            mip_level_count: levels,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: HDR_FORMAT,
            // Copies: the live sky's layer into the atlas, a probe's levels
            // out of it.
            usage: wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            // An array however many layers (WebGPU compatibility mode infers
            // `2d` for one, `cube` for six).
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let targets = (0..layers)
            .map(|layer| {
                (0..levels)
                    .map(|level| {
                        texture.create_view(&wgpu::TextureViewDescriptor {
                            label: Some(label),
                            dimension: Some(wgpu::TextureViewDimension::D2),
                            base_mip_level: level,
                            mip_level_count: Some(1),
                            base_array_layer: layer,
                            array_layer_count: Some(1),
                            ..Default::default()
                        })
                    })
                    .collect()
            })
            .collect();
        AtlasLayers {
            texture,
            targets,
            size,
        }
    }

    /// Layer `layer`'s levels as render targets.
    pub fn layer(&self, layer: u32) -> &[wgpu::TextureView] {
        &self.targets[layer as usize]
    }

    pub fn levels(&self) -> u32 {
        self.texture.mip_level_count()
    }

    /// Copies layer `from` of `self` into layer `to` of `into`, every level
    /// (a layer of the same side).
    pub fn copy_layer(&self, encoder: &mut crate::Encoder, from: u32, into: &AtlasLayers, to: u32) {
        for level in 0..self.levels() {
            let side = self.size >> level;
            encoder.copy_texture_to_texture(
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: level,
                    origin: wgpu::Origin3d {
                        x: 0,
                        y: 0,
                        z: from,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                wgpu::TexelCopyTextureInfo {
                    texture: &into.texture,
                    mip_level: level,
                    origin: wgpu::Origin3d { x: 0, y: 0, z: to },
                    aspect: wgpu::TextureAspect::All,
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

/// The reflection atlas the frame groups bind.
pub(crate) struct ReflectionAtlas {
    pub layers: AtlasLayers,
    /// Every layer and level (frame binding 3).
    pub view: wgpu::TextureView,
    /// The probe layers, past the environment's and before the spare one.
    pub probes: u32,
}

impl ReflectionAtlas {
    /// An atlas of the environment, `probes` probe layers and a spare of side `size`
    /// (within [`MIN_SIZE`] and [`MAX_SIZE`], a power of two).
    pub fn new(device: &wgpu::Device, probes: u32, size: u32) -> ReflectionAtlas {
        let layers = AtlasLayers::new(device, "reflection atlas", probes + 2, size);
        let view = layers.texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("reflection atlas"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        ReflectionAtlas {
            layers,
            view,
            probes,
        }
    }

    /// The layer that holds a probe's last capture while its new one comes in.
    pub fn spare(&self) -> u32 {
        self.probes + 1
    }

    /// The atlas a frame of `quality` draws on the renderer of `info`: (its
    /// probe layers, its side).
    pub fn fit(quality: &crate::RenderQuality, info: &crate::RenderInfo) -> (u32, u32) {
        (
            quality.reflection_layers.min(info.reflection_probes),
            quality
                .reflection_size
                .clamp(MIN_SIZE, MAX_SIZE)
                .next_power_of_two(),
        )
    }

    pub fn bytes(&self) -> u64 {
        crate::gpu::texture::texture_bytes(&self.layers.texture)
    }
}

/// The frame layout's entry for the atlas.
pub(crate) fn layout_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Float { filterable: true },
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

/// The probe table's rows (reflect.wgsl `REFLECT_AT`) for `probes`, each
/// with its layer as the shader reads it (a probe whose last capture still
/// shows is here twice, the new one first): the least and greatest corners of
/// every probe's reach (w of the first: how many), then per probe, the
/// smallest box first (a cupboard's before its room's), half its box's size
/// (w: its layer), how the box is turned, a unit quaternion's x, y and z where
/// its w is not negative (w: its intensity), its capture point (w: its fade).
pub(crate) fn probe_table(probes: &[(ReflectionProbe, f32)]) -> [[f32; 4]; REFLECT_ROWS] {
    let mut rows = [[0.0; 4]; REFLECT_ROWS];
    let mut sorted: Vec<&(ReflectionProbe, f32)> = probes
        .iter()
        .take(crate::MAX_REFLECTION_PROBES + 1)
        .collect();
    let volume = |p: &ReflectionProbe| {
        let s = p.size.abs();
        s.x * s.y * s.z
    };
    sorted.sort_by(|a, b| {
        volume(&a.0)
            .total_cmp(&volume(&b.0))
            .then(a.0.id.cmp(&b.0.id))
    });
    let (mut lo, mut hi) = (Vec3::INFINITY, Vec3::NEG_INFINITY);
    for (i, (p, layer)) in sorted.iter().enumerate() {
        let (reach_lo, reach_hi) = p.reach();
        lo = lo.min(reach_lo);
        hi = hi.max(reach_hi);
        let at = 2 + 3 * i;
        let turn = p.rotation.normalize();
        let turn = turn.xyz() * if turn.w < 0.0 { -1.0 } else { 1.0 };
        rows[at] = (p.size.abs() * 0.5).extend(*layer).to_array();
        rows[at + 1] = turn.extend(p.intensity.max(0.0)).to_array();
        rows[at + 2] = p.position.extend(p.fade.max(0.0)).to_array();
    }
    if !sorted.is_empty() {
        rows[0] = lo.extend(sorted.len() as f32).to_array();
        rows[1] = hi.extend(0.0).to_array();
    }
    rows
}
