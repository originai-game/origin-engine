//! The cover field as what reads it binds it: what covers the ground and
//! the sky over it around the camera, one picture the ground, the blades
//! and the far canopy read (cover_field.wgsl `cover_at`). The cover
//! system writes it (`systems/cover/field.rs`: its levels, its texels and
//! their update); the terrain reads it through here, so neither names
//! the other.
//!
//! A reader binds two entries in a group of its own: the field's view
//! (where each level's window sits) and its texels, read-only storage
//! ([`reader_layout_entries`], [`CoverRead::entries`]), declared by
//! [`reader_wgsl`]. A field with no level answers 0.

/// The texels' format: one `rgba32uint` a level, its values as bytes.
pub(crate) const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba32Uint;

/// The tallest canopy the field holds (m): its height byte's whole
/// (`COVER_TALLEST` in the writer's and readers' WGSL).
pub(crate) const TALLEST: f32 = 64.0;

/// The nearest reach a texel tells (m) and the octaves past it
/// (cover_field.wgsl `cover_reach`).
pub(crate) const REACH_NEAR: f32 = 16.0;
pub(crate) const REACH_OCTAVES: f32 = 12.0;

/// The share of its reach past which a cover's copies dither out, and
/// over which the field's far canopy comes in for them.
pub(crate) const FADE: f32 = 0.15;

/// The reader's bindings `first` (the view) and `first + 1` (the
/// texels), visible to `stages`.
pub(crate) fn reader_layout_entries(
    first: u32,
    stages: wgpu::ShaderStages,
) -> [wgpu::BindGroupLayoutEntry; 2] {
    [
        wgpu::BindGroupLayoutEntry {
            binding: first,
            visibility: stages,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: false,
                min_binding_size: None,
            },
            count: None,
        },
        wgpu::BindGroupLayoutEntry {
            binding: first + 1,
            visibility: stages,
            ty: wgpu::BindingType::StorageTexture {
                access: wgpu::StorageTextureAccess::ReadOnly,
                format: FORMAT,
                view_dimension: wgpu::TextureViewDimension::D2Array,
            },
            count: None,
        },
    ]
}

/// The reader's declarations at `group`, bindings `first` on, and
/// cover_field.wgsl.
pub(crate) fn reader_wgsl(group: u32, first: u32) -> String {
    format!(
        "const COVER_TALLEST: f32 = {TALLEST:?};\n\
         const COVER_REACH_NEAR: f32 = {REACH_NEAR:?};\n\
         const COVER_REACH_OCTAVES: f32 = {REACH_OCTAVES:?};\n\
         const COVER_FADE: f32 = {FADE:?};\n\
         @group({group}) @binding({first}) var<uniform> cover_view: CoverFieldView;\n\
         @group({group}) @binding({}) var cover_field: texture_storage_2d_array<rgba32uint, read>;\n{}",
        first + 1,
        wgsl!("cover_field.wgsl"),
    )
}

/// A field as a reader binds it: its view's uniform and its texels.
#[derive(Clone, Copy)]
pub(crate) struct CoverRead<'a> {
    pub view: &'a wgpu::Buffer,
    pub texels: &'a wgpu::TextureView,
}

impl<'a> CoverRead<'a> {
    /// The reader's group entries `first` and `first + 1`.
    pub(crate) fn entries(&self, first: u32) -> [wgpu::BindGroupEntry<'a>; 2] {
        [
            wgpu::BindGroupEntry {
                binding: first,
                resource: self.view.as_entire_binding(),
            },
            wgpu::BindGroupEntry {
                binding: first + 1,
                resource: wgpu::BindingResource::TextureView(self.texels),
            },
        ]
    }
}
