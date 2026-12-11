//! Data textures: the arrays a vertex stage reads, as 2D textures of
//! 16-byte texels addressed by index (`common.wgsl` `data_at`), DATA_WIDTH
//! texels a row. WebGPU's compatibility mode allows no storage in the
//! vertex stage; a texture read with `textureLoad` works on every tier.
//! A writer fills one from the CPU ([`DataTexture::write`]) or with
//! `textureStore` in compute (made with `STORAGE_BINDING`).

/// Texels a row (`common.wgsl` `DATA_WIDTH`).
pub const DATA_WIDTH: u32 = 1024;
const ROW_BYTES: u64 = DATA_WIDTH as u64 * 16;

/// Capacity plan for growing a [`DataTexture`] without ever reallocating once
/// clamped to the device's `max_texture_dimension_2d * DATA_WIDTH` ceiling.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlannedCapacity {
    /// Target texels to allocate when [`Self::reallocate`] is true.
    pub target_texels: u32,
    /// Number of whole texels that fit within device limits (`<= max_texels`).
    pub clamped_texels: u32,
    /// Texels past the device ceiling that must be truncated.
    pub truncated_texels: u32,
    /// True iff `clamped_texels > current_texels` (false once already at ceiling).
    pub reallocate: bool,
}

/// Result of a retained upload into a [`DataTexture`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct WriteDataOutcome {
    /// True iff a new GPU texture was allocated (bind groups must rebuild).
    pub reallocated: bool,
    /// Non-zero when the payload exceeded the device ceiling and its tail was clamped.
    pub truncated_texels: u32,
}

pub struct DataTexture {
    pub texture: wgpu::Texture,
    pub view: wgpu::TextureView,
    /// The texels it holds: whole rows.
    pub texels: u32,
}

impl DataTexture {
    /// Maximum whole texels a data texture can hold for a given 2D dimension limit.
    #[inline]
    pub const fn max_texels_for_dim(max_texture_dimension_2d: u32) -> u32 {
        let rows = if max_texture_dimension_2d == 0 {
            1
        } else {
            max_texture_dimension_2d
        };
        rows.saturating_mul(DATA_WIDTH)
    }

    /// Maximum whole texels a data texture can hold on `device`.
    #[inline]
    pub fn max_texels(device: &wgpu::Device) -> u32 {
        Self::max_texels_for_dim(device.limits().max_texture_dimension_2d)
    }

    /// Computes a bounded growth plan for `required_texels` against `current_texels`
    /// and a 2D dimension ceiling `max_texture_dimension_2d`.
    #[inline]
    pub const fn planned_capacity_for_dim(
        max_texture_dimension_2d: u32,
        current_texels: u32,
        required_texels: u32,
    ) -> PlannedCapacity {
        let max_texels = Self::max_texels_for_dim(max_texture_dimension_2d);
        let clamped_texels = if required_texels < max_texels {
            required_texels
        } else {
            max_texels
        };
        let truncated_texels = required_texels.saturating_sub(max_texels);
        let reallocate = clamped_texels > current_texels;
        let target_texels = if reallocate {
            let next_pow2 = match clamped_texels.checked_next_power_of_two() {
                Some(v) => v,
                None => max_texels,
            };
            if next_pow2 < max_texels {
                next_pow2
            } else {
                max_texels
            }
        } else {
            current_texels
        };
        PlannedCapacity {
            target_texels,
            clamped_texels,
            truncated_texels,
            reallocate,
        }
    }

    /// Computes a bounded growth plan for `required_texels` on `device`.
    #[inline]
    pub fn planned_capacity(
        device: &wgpu::Device,
        current_texels: u32,
        required_texels: u32,
    ) -> PlannedCapacity {
        Self::planned_capacity_for_dim(
            device.limits().max_texture_dimension_2d,
            current_texels,
            required_texels,
        )
    }

    /// At least `texels` (one row at least) of `format`, readable as a
    /// texture and with `usage`: a four-component 32-bit format
    /// (`Rgba32Uint`, `Rgba32Float`) for [`Self::write`], or a texel a
    /// shader stores (`R32Uint`).
    pub fn new(
        device: &wgpu::Device,
        label: &str,
        format: wgpu::TextureFormat,
        texels: u32,
        usage: wgpu::TextureUsages,
    ) -> Self {
        let max_rows = device.limits().max_texture_dimension_2d.max(1);
        let wanted_rows = texels.div_ceil(DATA_WIDTH).max(1);
        if wanted_rows > max_rows {
            log::error!(
                "DataTexture `{label}` requested {wanted_rows} rows ({texels} texels), clamping to device max_texture_dimension_2d={max_rows}"
            );
        }
        let rows = wanted_rows.min(max_rows);
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some(label),
            size: wgpu::Extent3d {
                width: DATA_WIDTH,
                height: rows,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: usage | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: None,
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
        DataTexture {
            texture,
            view,
            texels: rows * DATA_WIDTH,
        }
    }

    /// Writes `bytes` (whole texels) from the start, made again first
    /// (twice the texels, of its format and usage) when they do not fit;
    /// returns whether it was made again, so its bind groups must be too.
    pub fn grow_and_write(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        label: &str,
        bytes: &[u8],
    ) -> bool {
        let required_texels = u32::try_from(bytes.len() / 16).unwrap_or(u32::MAX);
        let plan = Self::planned_capacity(device, self.texels, required_texels);
        if plan.reallocate {
            *self = DataTexture::new(
                device,
                label,
                self.texture.format(),
                plan.target_texels,
                self.texture.usage(),
            );
        }
        if !bytes.is_empty() {
            self.write(queue, 0, bytes);
        }
        plan.reallocate
    }

    /// Writes `data` (whole 16-byte texels) from texel `first`: the rest
    /// of its row, whole rows, then the start of the last; made with
    /// `COPY_DST`.
    pub fn write(&self, queue: &wgpu::Queue, first: u32, data: &[u8]) {
        debug_assert!(data.len().is_multiple_of(16));
        if first >= self.texels {
            return;
        }
        let max_write = (self.texels - first) as usize * 16;
        let data = &data[..data.len().min(max_write)];
        let put = |at: u32, width: u32, height: u32, bytes: &[u8]| {
            if width == 0 || height == 0 {
                return;
            }
            crate::traffic::write_texture(
                queue,
                wgpu::TexelCopyTextureInfo {
                    texture: &self.texture,
                    mip_level: 0,
                    origin: wgpu::Origin3d {
                        x: at % DATA_WIDTH,
                        y: at / DATA_WIDTH,
                        z: 0,
                    },
                    aspect: wgpu::TextureAspect::All,
                },
                bytes,
                wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(width * 16),
                    rows_per_image: None,
                },
                wgpu::Extent3d {
                    width,
                    height,
                    depth_or_array_layers: 1,
                },
            );
        };
        let texels = (data.len() / 16) as u32;
        let head = texels.min((DATA_WIDTH - first % DATA_WIDTH) % DATA_WIDTH);
        put(first, head, 1, &data[..head as usize * 16]);
        let rest = &data[head as usize * 16..];
        let (at, whole) = (first + head, (texels - head) / DATA_WIDTH);
        let split = whole as usize * ROW_BYTES as usize;
        put(at, DATA_WIDTH, whole, &rest[..split]);
        put(
            at + whole * DATA_WIDTH,
            (texels - head) % DATA_WIDTH,
            1,
            &rest[split..],
        );
    }
}

/// A data texture's layout entry at `binding`, read in `visibility`:
/// `uint` for `texture_2d<u32>`, else `texture_2d<f32>` (unfilterable).
pub fn data_entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    uint: bool,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty: wgpu::BindingType::Texture {
            sample_type: if uint {
                wgpu::TextureSampleType::Uint
            } else {
                wgpu::TextureSampleType::Float { filterable: false }
            },
            view_dimension: wgpu::TextureViewDimension::D2,
            multisampled: false,
        },
        count: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn planned_capacity_grows_by_power_of_two_within_limit() {
        let plan = DataTexture::planned_capacity_for_dim(4096, DATA_WIDTH, 1500);
        assert!(plan.reallocate);
        assert_eq!(plan.target_texels, 2048);
        assert_eq!(plan.clamped_texels, 1500);
        assert_eq!(plan.truncated_texels, 0);

        let same = DataTexture::planned_capacity_for_dim(4096, 2048, 2048);
        assert!(!same.reallocate);
        assert_eq!(same.target_texels, 2048);
        assert_eq!(same.truncated_texels, 0);
    }

    #[test]
    fn planned_capacity_never_reallocates_in_loop_when_exceeding_max_texels() {
        // WebGPU Compat worst case: 4096 * 1024 = 4,194,304 texels (64 MiB).
        let max_dim = 4096;
        let max_texels = DataTexture::max_texels_for_dim(max_dim);
        let oversized = max_texels + 805_696;

        let mut current = DATA_WIDTH;
        let mut reallocations = 0;
        for _ in 0..10 {
            let plan = DataTexture::planned_capacity_for_dim(max_dim, current, oversized);
            assert_eq!(plan.clamped_texels, max_texels);
            assert_eq!(plan.truncated_texels, 805_696);
            if plan.reallocate {
                reallocations += 1;
                // Simulate DataTexture::new whole-row clamping.
                let rows = plan.target_texels.div_ceil(DATA_WIDTH).max(1).min(max_dim);
                current = rows * DATA_WIDTH;
            }
        }
        assert_eq!(
            reallocations, 1,
            "must allocate once at ceiling, never loop"
        );
        assert_eq!(current, max_texels);
    }

    #[test]
    fn planned_capacity_handles_non_pow2_dim_and_u32_max_without_overflow() {
        let non_pow2 = DataTexture::planned_capacity_for_dim(3000, DATA_WIDTH, u32::MAX);
        assert!(non_pow2.reallocate);
        assert_eq!(non_pow2.clamped_texels, 3000 * DATA_WIDTH);
        assert_eq!(non_pow2.target_texels, 3000 * DATA_WIDTH);
        assert_eq!(non_pow2.truncated_texels, u32::MAX - 3000 * DATA_WIDTH);

        let steady = DataTexture::planned_capacity_for_dim(3000, 3000 * DATA_WIDTH, u32::MAX);
        assert!(!steady.reallocate);
    }
}
