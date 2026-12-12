//! Read the full leaf mesh and its material for the shared crown fit.

use super::GltfSource;
use og_render_data::crown::LeafImage;

pub(super) fn leaf_surface(src: &GltfSource, prim: &gltf::Primitive) -> (f32, [f32; 3]) {
    let m = prim.material();
    let pbr = m.pbr_metallic_roughness();
    let factor = pbr.base_color_factor();
    let cut = (m.alpha_mode() == gltf::material::AlphaMode::Mask)
        .then(|| m.alpha_cutoff().unwrap_or(0.5));
    let image = pbr.base_color_texture().and_then(|t| {
        src.images
            .get(t.texture().source().index())
            .and_then(|b| crate::cook::formats::texture::decode(b).ok())
            .filter(|i| i.width > 0 && i.height > 0)
    });
    let reader = prim.reader(|b| Some(&src.buffers[b.index()].0[..]));
    let Some(positions) = reader.read_positions().map(Iterator::collect::<Vec<_>>) else {
        return (1.0, [0.0; 3]);
    };
    let uvs: Vec<[f32; 2]> = reader.read_tex_coords(0).map_or_else(
        || vec![[0.0; 2]; positions.len()],
        |t| t.into_f32().collect(),
    );
    let colors: Vec<[f32; 4]> = reader.read_colors(0).map_or_else(
        || vec![[1.0; 4]; positions.len()],
        |c| c.into_rgba_f32().collect(),
    );
    let indices: Vec<u32> = reader.read_indices().map_or_else(
        || (0..positions.len() as u32).collect(),
        |i| i.into_u32().collect(),
    );
    og_render_data::crown::leaf_surface(
        &positions,
        &uvs,
        &colors,
        &indices,
        factor,
        cut,
        image.as_ref().map(|i| LeafImage {
            width: i.width,
            height: i.height,
            rgba: &i.rgba,
        }),
    )
}
