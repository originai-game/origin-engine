//! The shadow atlas: one `Depth32Float` array that
//! every light's casters are drawn into and every lit shader reads through
//! a comparison sampler (frame.wgsl `shadow_atlas`, shadow_filter.wgsl), so
//! each read is a hardware 2x2 PCF and the lit pipelines spend one texture
//! slot on every shadow there is.
//!
//! - Layers `0..cascades`: the sun's cascades, a whole layer each.
//! - While the scene's surface weather has shelter, the next two layers: the
//!   near and far occlusion maps (weather.rs `shelter_view`), read by the rain
//!   and snow (weather_rain.wgsl). While the ground is wet, one more: the four
//!   it sways to, a quarter each. While dust blows, one more: the map along
//!   the wind (weather_lee.wgsl).
//! - Past those: the local lights' views, tiles a quarter of the layer's
//!   side ([`TILES_ACROSS`]² a layer), handed out in the order the frame's
//!   shadowed lights list them; the array grows by whole layers when a
//!   frame draws more. With the far static view (shadow_fit.rs
//!   `fit_far`), the first of those layers keeps its corner's [`FAR_TILES`]
//!   tiles for it: a square half the layer's side.
//!
//! A shadow pass writes depth alone: a caster has no fragment stage unless
//! it cuts texels (an alpha test, a dissolve, a card's surface), and the
//! casters' slope-scaled depth bias keeps a lit surface off its own depth
//! under the filters' kernels. A local light's view is the light tables'
//! [`TileGpu`] (clusters.rs `shadow_tile`): its view and projection, its
//! square in the atlas and its texel's angle.

use crate::frame::CASCADES;
use crate::shadows::MAX_SHADOWED_LIGHTS;

/// The atlas's format: the casters' depth, read with a comparison sampler.
pub(crate) const SHADOW_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Local tiles across (and down) one layer: a tile is a quarter of the
/// cascades' side (512 texels at the default 2048).
pub(crate) const TILES_ACROSS: u32 = 4;
const TILES_PER_LAYER: usize = (TILES_ACROSS * TILES_ACROSS) as usize;

/// The tiles the far static view's square takes, two by two in the first
/// local layer's corner, and the cells of that layer left to local views
/// in their order.
const FAR_TILES: usize = 4;
const BESIDE_FAR: [usize; FAR_TILES] = [2, 3, 6, 7];

/// The casters' slope-scaled depth bias, in multiples of the triangle's
/// depth change per texel: two texels' worth, the reach of the soft
/// filter's tent, so a surface tilted from the light keeps clear of its
/// own depth across it. Constant bias is the receiver's (a texel towards the
/// light, shadow_sun.wgsl and shadow_local.wgsl).
pub(crate) const SLOPE_BIAS: f32 = 2.0;

/// A local light's shadow view in the light tables (clusters.rs
/// `ShadowTile`): its view and projection, `rect` its square in the atlas
/// (xy the corner's uv, z the side in uv, 0 for a view not drawn this
/// frame; w its layer) and `lens` (x the metres a texel spans per metre
/// from the light).
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub(crate) struct TileGpu {
    pub view_proj: [[f32; 4]; 4],
    pub rect: [f32; 4],
    pub lens: [f32; 4],
}

const _: () =
    assert!(std::mem::size_of::<TileGpu>() == og_render_data::clusters::SHADOW_TILE_VEC4S * 16);
const _: () = assert!(og_render_data::clusters::SHADOW_TILES >= MAX_SHADOWED_LIGHTS * 7);

/// The atlas: its texture, the whole array (the lit shaders' binding),
/// one view per layer (a pass's attachment) and its layout.
pub(crate) struct ShadowAtlas {
    pub(crate) texture: wgpu::Texture,
    pub(crate) array_view: wgpu::TextureView,
    pub(crate) layers: Vec<wgpu::TextureView>,
    /// A layer's side in texels.
    pub(crate) side: u32,
    /// The cascades' layers, the first ones.
    pub(crate) cascades: u32,
    /// How many layers of the weather occlusion map follow them.
    pub(crate) shelter: u32,
    /// Whether the map along the wind's follows those.
    pub(crate) lee: bool,
    /// Whether the far static view's square is kept in the first local
    /// layer.
    pub(crate) far: bool,
}

impl ShadowAtlas {
    /// An atlas of `side` texels a layer with `cascades` cascade layers, the
    /// weather's with `shelter` and `lee`, the far static view's square with `far`
    /// and room for `tiles` local views.
    pub(crate) fn new(
        device: &wgpu::Device,
        side: u32,
        cascades: u32,
        (shelter, lee): (u32, bool),
        far: bool,
        tiles: usize,
    ) -> ShadowAtlas {
        let cascades = cascades.min(CASCADES as u32);
        let cells = tiles + if far { FAR_TILES } else { 0 };
        let weather = shelter + u32::from(lee);
        let count = cascades + weather + cells.div_ceil(TILES_PER_LAYER).max(1) as u32;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("shadow atlas"),
            size: wgpu::Extent3d {
                width: side,
                height: side,
                depth_or_array_layers: count,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format: SHADOW_FORMAT,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
            view_formats: &[],
            texture_binding_view_dimension: Some(wgpu::TextureViewDimension::D2Array),
        });
        ShadowAtlas {
            array_view: texture.create_view(&wgpu::TextureViewDescriptor {
                label: Some("shadow atlas"),
                dimension: Some(wgpu::TextureViewDimension::D2Array),
                ..Default::default()
            }),
            layers: (0..count)
                .map(|layer| {
                    texture.create_view(&wgpu::TextureViewDescriptor {
                        label: Some("shadow atlas layer"),
                        dimension: Some(wgpu::TextureViewDimension::D2),
                        base_array_layer: layer,
                        array_layer_count: Some(1),
                        ..Default::default()
                    })
                })
                .collect(),
            side,
            cascades,
            shelter,
            lee,
            far,
            texture,
        }
    }

    /// The same layers at another side.
    pub(crate) fn resized(&self, device: &wgpu::Device, side: u32) -> ShadowAtlas {
        ShadowAtlas::new(
            device,
            side,
            self.cascades,
            (self.shelter, self.lee),
            self.far,
            self.tiles(),
        )
    }

    /// The weather occlusion map's layer, with one.
    pub(crate) fn shelter_layer(&self) -> Option<u32> {
        (self.shelter > 0).then_some(self.cascades)
    }

    /// The layer of the map along the wind, with one.
    pub(crate) fn lee_layer(&self) -> Option<u32> {
        self.lee.then(|| self.cascades + self.shelter)
    }

    /// The first local tiles' layer.
    fn first_tile_layer(&self) -> u32 {
        self.cascades + self.shelter + u32::from(self.lee)
    }

    /// The local views the atlas has room for.
    pub(crate) fn tiles(&self) -> usize {
        (self.layers.len() - self.first_tile_layer() as usize) * TILES_PER_LAYER
            - if self.far { FAR_TILES } else { 0 }
    }

    /// The far static view's square: its layer and side in texels (half
    /// the layer's), its corner the layer's; none without it.
    pub(crate) fn far_square(&self) -> Option<(u32, u32)> {
        self.far
            .then(|| (self.first_tile_layer(), self.side / TILES_ACROSS * 2))
    }

    /// A local tile's side in texels.
    pub(crate) fn tile_side(&self) -> u32 {
        self.side / TILES_ACROSS
    }

    /// Local tile `slot`'s layer and its square's corner in texels: past
    /// the far static view's square, where the atlas keeps one.
    pub(crate) fn tile_at(&self, slot: usize) -> (u32, [u32; 2]) {
        let cell = match (self.far, slot) {
            (false, _) => slot,
            (true, s) if s < FAR_TILES => BESIDE_FAR[s],
            (true, s) => s + FAR_TILES,
        };
        let layer = self.first_tile_layer() + (cell / TILES_PER_LAYER) as u32;
        let k = (cell % TILES_PER_LAYER) as u32;
        let t = self.tile_side();
        (layer, [(k % TILES_ACROSS) * t, (k / TILES_ACROSS) * t])
    }

    /// Local tile `slot`'s `TileGpu::rect`.
    pub(crate) fn tile_rect(&self, slot: usize) -> [f32; 4] {
        let (layer, [x, y]) = self.tile_at(slot);
        let s = self.side as f32;
        [
            x as f32 / s,
            y as f32 / s,
            1.0 / TILES_ACROSS as f32,
            layer as f32,
        ]
    }
}

/// The layer views a local light's tile is drawn through, and its square.
pub(crate) fn tile_viewport(atlas: &ShadowAtlas, slot: usize) -> (&wgpu::TextureView, [u32; 4]) {
    let (layer, [x, y]) = atlas.tile_at(slot);
    let t = atlas.tile_side();
    (&atlas.layers[layer as usize], [x, y, t, t])
}

/// The layout entry of the atlas where the lit shaders read it
/// (frame.wgsl `shadow_atlas`), in `stages`.
pub(crate) fn atlas_layout_entry(
    binding: u32,
    stages: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Texture {
            sample_type: wgpu::TextureSampleType::Depth,
            view_dimension: wgpu::TextureViewDimension::D2Array,
            multisampled: false,
        },
        count: None,
    }
}

/// The layout entry of its comparison sampler (frame.wgsl `shadow_compare`).
pub(crate) fn compare_layout_entry(
    binding: u32,
    stages: wgpu::ShaderStages,
) -> wgpu::BindGroupLayoutEntry {
    wgpu::BindGroupLayoutEntry {
        binding,
        visibility: stages,
        ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Comparison),
        count: None,
    }
}

/// The comparison sampler: lit where the reference is no deeper than the
/// caster, filtered bilinearly between the four texels round it.
pub(crate) fn compare_sampler(device: &wgpu::Device) -> wgpu::Sampler {
    device.create_sampler(&wgpu::SamplerDescriptor {
        label: Some("shadow compare"),
        address_mode_u: wgpu::AddressMode::ClampToEdge,
        address_mode_v: wgpu::AddressMode::ClampToEdge,
        mag_filter: wgpu::FilterMode::Linear,
        min_filter: wgpu::FilterMode::Linear,
        compare: Some(wgpu::CompareFunction::LessEqual),
        ..Default::default()
    })
}

/// The depth state of every caster pipeline: the nearest caster kept, with
/// the slope-scaled bias.
pub(crate) fn caster_depth() -> wgpu::DepthStencilState {
    wgpu::DepthStencilState {
        format: SHADOW_FORMAT,
        depth_write_enabled: Some(true),
        depth_compare: Some(wgpu::CompareFunction::LessEqual),
        stencil: Default::default(),
        bias: wgpu::DepthBiasState {
            constant: 0,
            slope_scale: SLOPE_BIAS,
            clamp: 0.0,
        },
    }
}

/// A caster pipeline's fragment stage: `entry` of `module` where the
/// caster cuts texels (or writes a card's depth), with no colour target;
/// none where it casts every texel it covers.
pub(crate) fn caster_fragment<'a>(
    module: &'a wgpu::ShaderModule,
    entry: Option<&'a str>,
) -> Option<wgpu::FragmentState<'a>> {
    entry.map(|entry| wgpu::FragmentState {
        module,
        entry_point: Some(entry),
        compilation_options: Default::default(),
        targets: &[],
    })
}

/// The faces a caster of `side` culls: its back faces, so a closed body's
/// lit side is what the atlas holds (a receiver is lifted off it by its
/// normal offset and the slope bias); a double-sided caster culls none.
pub(crate) fn caster_cull(side: crate::Side) -> Option<wgpu::Face> {
    match side {
        crate::Side::Front => Some(wgpu::Face::Back),
        crate::Side::Back => Some(wgpu::Face::Front),
        crate::Side::Double => None,
    }
}

/// The local views a scene's shadowed lights could take at most: of the
/// lights with `cast_shadows`, the `lights` that take the most views (the
/// frame keeps the brightest at the camera, which may be any of them), at
/// least a layer's worth, rounded up to whole layers so one more light
/// seldom grows the atlas again.
pub(crate) fn tiles_wanted(views: &[usize], lights: usize) -> usize {
    let mut most = views.to_vec();
    most.sort_unstable_by(|a, b| b.cmp(a));
    let needed: usize = most.iter().take(lights).sum();
    needed
        .max(1)
        .next_multiple_of(TILES_PER_LAYER)
        .min(og_render_data::clusters::SHADOW_TILES.next_multiple_of(TILES_PER_LAYER))
}
