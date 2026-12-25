//! The renderer's samplers (materials', sprites' anisotropic and nearest,
//! trilinear) and its shadow maps (the cascades' array and the local
//! lights'). The materials' is made again when the frame's quality asks
//! another anisotropy (`assets.rs`).

use super::*;

pub(super) struct SamplersAndShadowMapsInputs<'a> {
    pub device: &'a wgpu::Device,
    pub info: &'a RenderInfo,
    /// The materials' sampler's (`RenderQuality::anisotropy`).
    pub material_anisotropy: u16,
    pub shadow_size: u32,
    pub cascades: u32,
}

pub(super) struct SamplersAndShadowMapsOutputs {
    pub material_sampler: wgpu::Sampler,
    pub sprite_sampler: wgpu::Sampler,
    pub trilinear_sampler: wgpu::Sampler,
    pub sprite_sampler_nearest: wgpu::Sampler,
    pub shadow_atlas: ShadowAtlas,
}

impl Renderer {
    /// Makes the samplers and the shadow maps.
    #[allow(clippy::too_many_lines)]
    pub(super) fn samplers_and_shadow_maps(
        SamplersAndShadowMapsInputs {
            device,
            info,
            material_anisotropy,
            shadow_size,
            cascades,
        }: SamplersAndShadowMapsInputs<'_>,
    ) -> SamplersAndShadowMapsOutputs {
        // Samplers and fixed-size targets.
        let material_sampler = material_sampler(device, material_anisotropy);
        // Sprites and the UI's images filter anisotropically where the
        // device can (RenderInfo::sprite_anisotropy): a nine-slice's middle
        // squeezed along one axis reads its mip level by the other one.
        let sprite_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprite"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            anisotropy_clamp: info.sprite_anisotropy,
            ..Default::default()
        });
        // Trilinear and clamped: the font atlases (an MSDF distance field
        // averaged along a squeezed axis loses its edge: the ink spreads and
        // thins), the decal atlas and the 2D lightmap (sampled as the
        // surfaces under them are, by the material sampler's filter).
        let trilinear_sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("trilinear"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let sprite_sampler_nearest = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("sprite (nearest)"),
            address_mode_u: wgpu::AddressMode::ClampToEdge,
            address_mode_v: wgpu::AddressMode::ClampToEdge,
            mag_filter: wgpu::FilterMode::Nearest,
            min_filter: wgpu::FilterMode::Nearest,
            mipmap_filter: wgpu::MipmapFilterMode::Nearest,
            ..Default::default()
        });
        // The default quality's cascades and far static view and room for
        // two point lights' views; a frame that asks for more makes it
        // again (`fit_shadow_atlas`). On a software adapter start minimal so
        // 2D and lightweight scenes avoid allocating large shadow arrays.
        let shadow_atlas = if info.software() {
            ShadowAtlas::new(device, shadow_size, 1, (false, false), false, 0)
        } else {
            ShadowAtlas::new(
                device,
                shadow_size,
                cascades.min(crate::RenderQuality::default().shadow_cascades),
                (false, false),
                crate::RenderQuality::default().far_shadows,
                12,
            )
        };
        SamplersAndShadowMapsOutputs {
            material_sampler,
            sprite_sampler,
            trilinear_sampler,
            sprite_sampler_nearest,
            shadow_atlas,
        }
    }
}

/// The materials' sampler: repeating, trilinear, and filtering grazing-angle
/// footprints along both axes with up to `anisotropy` samples
/// (`RenderQuality::anisotropy`: the device's cap is the sprites' rule,
/// RenderInfo::sprite_anisotropy, so a software rasterizer, whose
/// anisotropic filter sampled every texture black, stays at 1).
pub(crate) fn material_sampler(device: &wgpu::Device, anisotropy: u16) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("material"),
        address_mode_u: wgpu::AddressMode::Repeat,
        address_mode_v: wgpu::AddressMode::Repeat,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        mipmap_filter: wgpu::MipmapFilterMode::Linear,
        anisotropy_clamp: anisotropy,
        ..Default::default()
    })
}
