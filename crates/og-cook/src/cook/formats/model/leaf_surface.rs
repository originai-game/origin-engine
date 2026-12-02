//! What a leaf primitive's material makes of its leaf cards, for the crown
//! they fill at runtime (og-bundle `CookedModel::mesh_foliage`): the share
//! of their area it covers and their mean albedo over that area. Both are
//! read where the cards' texture coordinates fall, so a card that reads one
//! tile of an atlas counts that tile's texels and no other.

use super::GltfSource;

/// The barycentric weights of the centres of a triangle cut into `n`²
/// equal ones (`n` along each side): where it reads the texture, each
/// point standing for an equal share of it.
fn samples(n: usize) -> impl Iterator<Item = [f32; 3]> {
    let f = n as f32;
    (0..n).flat_map(move |i| {
        (0..n - i).flat_map(move |j| {
            let (u, v) = (i as f32, j as f32);
            let up = Some([(u + 1.0 / 3.0) / f, (v + 1.0 / 3.0) / f]);
            let down = (i + j + 1 < n).then_some([(u + 2.0 / 3.0) / f, (v + 2.0 / 3.0) / f]);
            up.into_iter().chain(down).map(|[a, b]| [a, b, 1.0 - a - b])
        })
    })
}

/// Sub-triangles along each side of a triangle covering `texels` texels:
/// about one sample per 8 × 8 texels, 1 to 16.
fn subdivision(texels: f64) -> usize {
    ((texels.sqrt() / 8.0).ceil() as usize).clamp(1, 16)
}

/// The share of `prim`'s triangles' area its material covers (a cut-out
/// base colour texture's texels at or past the cut; all of it otherwise)
/// and their mean linear albedo over that covered area: vertex colour ×
/// base colour factor × base colour texture (sRGB texels made linear).
/// The texture is read at [`samples`] of each triangle, more the more
/// texels it spans ([`subdivision`]), the nearest texel, repeating; one that does not decode (the cook reports that where it
/// encodes it) reads white and opaque.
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
    // Per sample: whether it is covered and its texel's linear colour.
    let texel = |uv: [f32; 2]| -> (bool, [f32; 3]) {
        let Some(img) = &image else {
            return (cut.is_none_or(|c| factor[3] >= c), [1.0; 3]);
        };
        let (w, h) = (img.width as i64, img.height as i64);
        let x = ((f64::from(uv[0]) * w as f64).floor() as i64).rem_euclid(w);
        let y = ((f64::from(uv[1]) * h as f64).floor() as i64).rem_euclid(h);
        let t = &img.rgba[((y * w + x) * 4) as usize..][..4];
        let covered = cut.is_none_or(|c| f32::from(t[3]) / 255.0 * factor[3] >= c);
        (
            covered,
            std::array::from_fn(|k| og_core::color::srgb8_to_linear(t[k])),
        )
    };
    let (mut area, mut covered_area) = (0.0f64, 0.0f64);
    let mut albedo = [0.0f64; 3];
    for t in indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| i as usize);
        if [a, b, c].iter().any(|&i| i >= positions.len()) {
            continue;
        }
        let p = |i: usize| glam::Vec3::from(positions[i]);
        let tri = f64::from(0.5 * (p(b) - p(a)).cross(p(c) - p(a)).length());
        area += tri;
        let texels = image.as_ref().map_or(0.0, |img| {
            let uv = |i: usize| glam::DVec2::from(uvs[i].map(f64::from));
            let (e, f) = (uv(b) - uv(a), uv(c) - uv(a));
            0.5 * e.perp_dot(f).abs() * f64::from(img.width) * f64::from(img.height)
        });
        let n = subdivision(texels);
        let share = tri / (n * n) as f64;
        for w in samples(n) {
            let mix2 = |v: &[[f32; 2]]| {
                std::array::from_fn(|k| w[0] * v[a][k] + w[1] * v[b][k] + w[2] * v[c][k])
            };
            let (covered, rgb) = texel(mix2(&uvs));
            if !covered {
                continue;
            }
            covered_area += share;
            for k in 0..3 {
                let vc = w[0] * colors[a][k] + w[1] * colors[b][k] + w[2] * colors[c][k];
                albedo[k] += share * f64::from(vc * factor[k] * rgb[k]);
            }
        }
    }
    if area <= 0.0 {
        return (1.0, [0.0; 3]);
    }
    let mean = albedo.map(|s| (s / covered_area.max(1e-12)) as f32);
    ((covered_area / area) as f32, mean)
}
