//! The sky's light on surfaces (sky_sh.wgsl): the environment's irradiance
//! over π as order-2 spherical harmonics (nine coefficients a channel) and
//! what of it comes from below the horizon (three), in
//! the probe buffer's header (frame binding 8) that every lit pipeline
//! binds already, so the environment's diffuse light takes no texture slot
//! and its vertex-free readers (the fog's froxels, the probe GI's trace)
//! read the same light as the surfaces.
//!
//! The coefficients live on the GPU: a 12 × 1 target the IBL generator
//! projects the sky into (ibl.wgsl `fs_sky_sh`), or that a cooked map's own
//! harmonics are written to, turned by its rotation ([`turned`]); each
//! frame copies it into the header ([`SkySh::publish`]), as the probe
//! buffer's header is rewritten when its volumes change. Nothing is read
//! back.

use glam::Vec3;

/// The target's format: a float per channel, as the header is.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Float;
/// The header rows, an rgba32 texel each: the nine harmonics, then the light
/// from below the horizon (sky_sh.wgsl `sky_below`).
pub(crate) const ROWS: usize = 12;
const BYTES: u64 = ROWS as u64 * 16;

/// The sky's harmonics on the GPU: one texel per coefficient (rgb).
pub(crate) struct SkySh {
    pub texture: wgpu::Texture,
    /// The target the projection draws.
    pub target: wgpu::TextureView,
    /// The texels as the header holds them, copied from the texture at
    /// offset 0 and on into the header buffer to buffer: a texture's copy
    /// into a buffer at the header's offset (not a multiple of
    /// 256) lands short of it on Metal.
    staging: wgpu::Buffer,
}

impl SkySh {
    pub fn new(device: &wgpu::Device, label: &str) -> SkySh {
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: ROWS as u32,
                height: 1,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                | wgpu::TextureUsages::TEXTURE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
            // As an atlas layer is bound (sky_ease.wgsl).
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let target = texture.create_view(&Default::default());
        let staging = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size: BYTES,
                usage: wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        );
        SkySh {
            texture,
            target,
            staging,
        }
    }

    /// Writes `sh` (irradiance over π, the cook's basis and order). A map's
    /// ground is taken for an even one, as bright as its light from below.
    pub fn write(&self, queue: &wgpu::Queue, sh: &[[f32; 3]; 9]) {
        let [mean, zenith] = [0.282_095, 0.488_603];
        let half: [f32; 3] =
            std::array::from_fn(|c| 0.5 * (sh[0][c] * mean - sh[1][c] * zenith).max(0.0));
        let texels: Vec<[f32; 4]> = (sh.iter().copied())
            .chain([half, half.map(|v| -v), [0.0; 3]])
            .map(|c| [c[0], c[1], c[2], 0.0])
            .collect();
        crate::traffic::write_texture(
            queue,
            self.texture.as_image_copy(),
            bytemuck::cast_slice(&texels),
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: None,
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: ROWS as u32,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Copies the coefficients into `other`'s (the live sky's into the
    /// environment's when its capture is complete).
    pub fn copy_into(&self, encoder: &mut crate::Encoder, other: &SkySh) {
        encoder.copy_texture_to_texture(
            self.texture.as_image_copy(),
            other.texture.as_image_copy(),
            self.texture.size(),
        );
    }

    /// Copies the coefficients into the probe buffer's header (sky_sh.wgsl
    /// `SKY_SH_AT`), before the frame's passes read it.
    pub fn publish(&self, encoder: &mut crate::Encoder, probes: &wgpu::Buffer) {
        encoder.copy_texture_to_buffer(
            self.texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &self.staging,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: None,
                    rows_per_image: None,
                },
            },
            self.texture.size(),
        );
        encoder.copy_buffer_to_buffer(
            &self.staging,
            0,
            probes,
            (crate::reflection_atlas::SKY_SH_AT * 16) as u64,
            BYTES,
        );
    }
}

/// The standard real spherical harmonics of order 2 at unit `d`, in the
/// cook's order (sky_sh.wgsl `sky_irradiance`).
fn basis(d: Vec3) -> [f32; 9] {
    [
        0.282_095,
        0.488_603 * d.y,
        0.488_603 * d.z,
        0.488_603 * d.x,
        1.092_548 * d.x * d.y,
        1.092_548 * d.y * d.z,
        0.315_392 * (3.0 * d.z * d.z - 1.0),
        1.092_548 * d.x * d.z,
        0.546_274 * (d.x * d.x - d.y * d.y),
    ]
}

/// The harmonics `sh` of a map seen turned by `rotation` radians about +y
/// (what was at +x is seen at -z after a quarter turn, as ibl.wgsl
/// `env_turned` reads the map): evaluated at the directions of a spherical
/// Fibonacci set and projected again. Turning keeps each band, so the
/// projection is exact up to the set's quadrature.
pub(crate) fn turned(sh: &[[f32; 3]; 9], rotation: f32) -> [[f32; 3]; 9] {
    if rotation == 0.0 {
        return *sh;
    }
    const N: usize = 1024;
    let (s, c) = rotation.sin_cos();
    let mut out = [[0.0f32; 3]; 9];
    for i in 0..N {
        let z = 1.0 - (2.0 * i as f32 + 1.0) / N as f32;
        let r = (1.0 - z * z).max(0.0).sqrt();
        let phi = std::f32::consts::TAU * (i as f32 * 0.618_034).fract();
        let d = Vec3::new(r * phi.cos(), r * phi.sin(), z);
        let m = Vec3::new(c * d.x - s * d.z, d.y, s * d.x + c * d.z);
        let at = basis(m);
        let mut e = [0.0f32; 3];
        for (k, b) in at.iter().enumerate() {
            for ch in 0..3 {
                e[ch] += sh[k][ch] * b;
            }
        }
        for (k, b) in basis(d).iter().enumerate() {
            for ch in 0..3 {
                out[k][ch] += e[ch] * b;
            }
        }
    }
    let w = 4.0 * std::f32::consts::PI / N as f32;
    out.map(|c| c.map(|v| v * w))
}
