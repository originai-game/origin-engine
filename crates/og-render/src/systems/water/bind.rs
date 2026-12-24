//! The bodies' group 1 (water_surface.wgsl and its parts): its layout, the
//! one-texel textures bound where a body has nothing to read, its samplers
//! and each body's group.
//!
//! | binding | resource | stages |
//! |---|---|---|
//! | 0 | `water`: the body's uniform (uniform.rs `WaterGpu`) | V+F |
//! | 1 | `water_waves`: its wave field's cascades (filterable array, mipped) | V+F |
//! | 2 | `water_foam`: the foam field's levels and micro-structure (filterable array) | F |
//! | 3 | `scene_color`: the frame drawn so far (filterable) | F |
//! | 4 | `under_depth`: the view depth under the surfaces (r: rg32float, r32float without a prepass) | F |
//! | 5 | `reflection_tex`: the planar reflection (filterable) | F |
//! | 6 | `form_map`: a seabed or a river's flow (read with textureLoad) | V+F |
//! | 7 | `disturbance`: (height, slopes, foam) about the camera (filterable) | V+F |
//! | 8 | `heights`: og.WaterSurface's heights (r32float) | V+F |
//! | 9 | `water_repeat`: linear, repeating, mipped | V+F |
//! | 10 | `water_clamp`: linear, clamped | V+F |
//! | 11 | `clip_grid`: the clipmap's displaced points (rgba32float array) | V |
//! | 12 | `water_gathered`: the irradiance field's light on the surface, gathered on the screen (filterable) | F |

/// What a body's group binds besides its uniform.
pub(crate) struct BodyViews<'a> {
    pub uniform: &'a wgpu::Buffer,
    pub waves: &'a wgpu::TextureView,
    pub foam: &'a wgpu::TextureView,
    pub scene_color: &'a wgpu::TextureView,
    pub under_depth: &'a wgpu::TextureView,
    pub reflection: Option<&'a wgpu::TextureView>,
    pub form_map: Option<&'a wgpu::TextureView>,
    pub disturbance: Option<&'a wgpu::TextureView>,
    pub heights: Option<&'a wgpu::TextureView>,
    pub clip_grid: Option<&'a wgpu::TextureView>,
    pub gathered: Option<&'a wgpu::TextureView>,
}

/// The group's layout, its samplers and the textures bound in place of
/// what a body lacks.
pub(crate) struct WaterBinds {
    pub layout: wgpu::BindGroupLayout,
    repeat: wgpu::Sampler,
    clamp: wgpu::Sampler,
    /// A filterable rgba16float texel (no planar reflection, no
    /// disturbance, no light gathered on the screen) and a non-filterable
    /// one of each kind the group reads with textureLoad: a form map,
    /// heights, a clip grid.
    color: wgpu::TextureView,
    form: wgpu::TextureView,
    heights: wgpu::TextureView,
    grid: wgpu::TextureView,
}

fn entry(
    binding: u32,
    visibility: wgpu::ShaderStages,
    ty: wgpu::BindingType,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility,
        ty,
        count: None,
    }
}

fn texture(filterable: bool, array: bool) -> wgpu::BindingType {
    wgpu::BindingType::Texture {
        sample_type: wgpu::TextureSampleType::Float { filterable },
        view_dimension: if array {
            wgpu::TextureViewDimension::D2Array
        } else {
            wgpu::TextureViewDimension::D2
        },
        multisampled: false,
    }
}

/// A one-texel texture of `format` holding `texel` (its bytes), viewed as
/// an array when `array`.
fn texel(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    format: wgpu::TextureFormat,
    bytes: &[u8],
    array: bool,
) -> wgpu::TextureView {
    use wgpu::util::DeviceExt;
    let dimension = if array {
        wgpu::TextureViewDimension::D2Array
    } else {
        wgpu::TextureViewDimension::D2
    };
    device
        .create_texture_with_data(
            queue,
            &wgpu::TextureDescriptor {
                label: Some("water placeholder"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: Some(dimension),
            },
            wgpu::util::TextureDataOrder::LayerMajor,
            bytes,
        )
        .create_view(&wgpu::TextureViewDescriptor {
            label: Some("water placeholder"),
            dimension: Some(dimension),
            ..Default::default()
        })
}

impl WaterBinds {
    pub fn new(device: &wgpu::Device, queue: &wgpu::Queue) -> WaterBinds {
        use wgpu::ShaderStages as S;
        let vf = S::VERTEX_FRAGMENT;
        let layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("water"),
            entries: &[
                entry(
                    0,
                    vf,
                    wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Uniform,
                        has_dynamic_offset: false,
                        min_binding_size: None,
                    },
                ),
                entry(1, vf, texture(true, true)),
                entry(2, vf, texture(true, true)),
                entry(3, S::FRAGMENT, texture(true, false)),
                entry(4, S::FRAGMENT, texture(false, false)),
                entry(5, S::FRAGMENT, texture(true, false)),
                entry(6, vf, texture(false, false)),
                entry(7, vf, texture(true, false)),
                entry(8, vf, texture(false, false)),
                entry(
                    9,
                    vf,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(
                    10,
                    vf,
                    wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                ),
                entry(11, S::VERTEX, texture(false, true)),
                entry(12, S::FRAGMENT, texture(true, false)),
            ],
        });
        let repeat = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water repeat"),
            address_mode_u: wgpu::AddressMode::Repeat,
            address_mode_v: wgpu::AddressMode::Repeat,
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let clamp = device.create_sampler(&wgpu::SamplerDescriptor {
            label: Some("water clamp"),
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            mipmap_filter: wgpu::MipmapFilterMode::Linear,
            ..Default::default()
        });
        let zero16 = [0u8; 8];
        let zero32 = [0u8; 16];
        WaterBinds {
            layout,
            repeat,
            clamp,
            color: texel(
                device,
                queue,
                wgpu::TextureFormat::Rgba16Float,
                &zero16,
                false,
            ),
            form: texel(
                device,
                queue,
                wgpu::TextureFormat::Rgba32Float,
                &zero32,
                false,
            ),
            heights: texel(device, queue, wgpu::TextureFormat::R32Float, &[0; 4], false),
            grid: texel(
                device,
                queue,
                wgpu::TextureFormat::Rgba32Float,
                &zero32,
                true,
            ),
        }
    }

    /// Body `views`' group.
    pub fn group(&self, device: &wgpu::Device, views: &BodyViews<'_>) -> wgpu::BindGroup {
        use wgpu::BindingResource::{Sampler, TextureView};
        let resources = [
            views.uniform.as_entire_binding(),
            TextureView(views.waves),
            TextureView(views.foam),
            TextureView(views.scene_color),
            TextureView(views.under_depth),
            TextureView(views.reflection.unwrap_or(&self.color)),
            TextureView(views.form_map.unwrap_or(&self.form)),
            TextureView(views.disturbance.unwrap_or(&self.color)),
            TextureView(views.heights.unwrap_or(&self.heights)),
            Sampler(&self.repeat),
            Sampler(&self.clamp),
            TextureView(views.clip_grid.unwrap_or(&self.grid)),
            TextureView(views.gathered.unwrap_or(&self.color)),
        ];
        let entries: Vec<wgpu::BindGroupEntry> = resources
            .into_iter()
            .enumerate()
            .map(|(i, resource)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource,
            })
            .collect();
        device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("water"),
            layout: &self.layout,
            entries: &entries,
        })
    }
}
