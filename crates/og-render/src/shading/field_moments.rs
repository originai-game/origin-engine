//! The irradiance field's live probes' visibility (field.rs): each probe's
//! normalized distance moments (mean/range, (mean/range)²) on a
//! [`MOMENTS`]² octahedral map, in a tile of one texture the lit passes
//! sample at frame binding 4 (gi_common.wgsl `gi_tile_origin`,
//! gi_sample.wgsl `gi_moments_along`): [`TILE`] texels a side, the map
//! inside a border of one texel that repeats it folded over the
//! octahedron's edges, so one hardware bilinear read with the frame's IBL
//! sampler is the filtered moments along a direction. The probe GI's
//! blend (gi_blend.wgsl) writes the tiles as a storage texture from the
//! moments' history it keeps for itself.
//!
//! An Rgba16Float 2D array (filterable, and a storage format on every
//! device with compute; an Rg16Float one is not), [`TILES_ROW`]² tiles a
//! layer, as many layers as the live probes need. A device without
//! compute traces no probe and binds a one-texel placeholder, as does a
//! frame with none live: a baked region's probes are read without it.

/// A probe's map's texels a side (`GI_MOMENTS`), its tile's with the
/// border (`GI_TILE`), and the tiles a layer's row holds and a layer
/// (`GI_TILES_ROW`, `GI_TILES_LAYER`).
pub(crate) const MOMENTS: usize = 8;
const TILE: u32 = 10;
const TILES_ROW: u32 = 32;
const TILES_LAYER: usize = (TILES_ROW * TILES_ROW) as usize;
const _: () = assert!(TILE as usize == MOMENTS + 2);

pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba16Float;

/// The moments atlas.
pub(crate) struct MomentAtlas {
    pub texture: wgpu::Texture,
    /// Every layer (frame binding 4; the blend's storage binding).
    pub view: wgpu::TextureView,
    /// The tiles it holds (0: the placeholder).
    tiles: usize,
    /// Whether the device runs the blend that writes it.
    compute: bool,
}

impl MomentAtlas {
    pub fn new(device: &wgpu::Device, compute: bool) -> MomentAtlas {
        Self::made(device, compute, 0)
    }

    fn made(device: &wgpu::Device, compute: bool, tiles: usize) -> MomentAtlas {
        let layers = tiles.div_ceil(TILES_LAYER).max(1) as u32;
        let side = if tiles == 0 { 1 } else { TILES_ROW * TILE };
        let mut usage = wgpu::TextureUsages::TEXTURE_BINDING;
        if compute {
            usage |= wgpu::TextureUsages::STORAGE_BINDING
                | wgpu::TextureUsages::COPY_SRC
                | wgpu::TextureUsages::COPY_DST;
        }
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("field moments"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: layers,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: FORMAT,
            usage,
            view_formats: &[],
            // Bound as an array however many layers it has (WebGPU
            // compatibility mode infers `2d` for one).
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        let view = texture.create_view(&wgpu::TextureViewDescriptor {
            label: Some("field moments"),
            dimension: Some(wgpu::TextureViewDimension::D2Array),
            ..Default::default()
        });
        MomentAtlas {
            texture,
            view,
            tiles: if tiles == 0 {
                0
            } else {
                layers as usize * TILES_LAYER
            },
            compute,
        }
    }

    /// Makes it hold `tiles` (it never shrinks); true when it was made
    /// again, its tiles empty (the probes start again) and every group
    /// binding it to be made again.
    pub fn fit(&mut self, device: &wgpu::Device, tiles: usize) -> bool {
        if tiles <= self.tiles || !self.compute {
            return false;
        }
        *self = Self::made(device, self.compute, tiles);
        true
    }

    /// The GPU memory it holds, in bytes.
    pub fn bytes(&self) -> u64 {
        let s = self.texture.size();
        u64::from(s.width) * u64::from(s.height) * u64::from(s.depth_or_array_layers) * 8
    }
}

/// Its sampled entry at `binding` for `visibility`.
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

/// The blend's storage entry at `binding`.
pub(crate) fn storage_layout_entry(binding: u32) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: wgpu::ShaderStages::COMPUTE,
        ty: wgpu::BindingType::StorageTexture {
            access: wgpu::StorageTextureAccess::WriteOnly,
            format: FORMAT,
            view_dimension: wgpu::TextureViewDimension::D2Array,
        },
        count: None,
    }
}
