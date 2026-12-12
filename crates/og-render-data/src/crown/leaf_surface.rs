//! What a leaf primitive's material makes of its leaf cards, for cooked
//! models and runtime-generated plants alike: the share
//! of their area it covers and their mean albedo over that area. Both are
//! read where the cards' texture coordinates fall, so a card that reads one
//! tile of an atlas counts that tile's texels and no other.

/// A leaf material's base colour image, straight RGBA8 in sRGB.
pub struct LeafImage<'a> {
    pub width: u32,
    pub height: u32,
    pub rgba: &'a [u8],
}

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

/// The share of the triangles' area their material covers (a cut-out
/// base colour texture's texels at or past the cut; all of it otherwise)
/// and their mean linear albedo over that covered area: vertex colour ×
/// base colour factor × base colour texture (sRGB texels made linear).
/// Sample the nearest repeating texel more often for larger UV footprints.
pub fn leaf_surface(
    positions: &[[f32; 3]],
    uvs: &[[f32; 2]],
    colors: &[[f32; 4]],
    indices: &[u32],
    factor: [f32; 4],
    cut: Option<f32>,
    image: Option<LeafImage<'_>>,
) -> (f32, [f32; 3]) {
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
    // Thousands of blades reuse the same four UV triangles but each has
    // its own tint. Integrate the texture against each corner's weight
    // once, then apply vertex colours and physical area per triangle.
    let integrate = |uvs: [[f32; 2]; 3]| {
        let texels = image.as_ref().map_or(0.0, |img| {
            let [a, b, c] = uvs.map(|uv| glam::DVec2::from(uv.map(f64::from)));
            let (e, f) = (b - a, c - a);
            0.5 * e.perp_dot(f).abs() * f64::from(img.width) * f64::from(img.height)
        });
        let n = subdivision(texels);
        let share = 1.0 / (n * n) as f64;
        let mut coverage = 0.0;
        let mut weights = [glam::DVec3::ZERO; 3];
        for w in samples(n) {
            let (covered, rgb) = texel(std::array::from_fn(|k| {
                w[0] * uvs[0][k] + w[1] * uvs[1][k] + w[2] * uvs[2][k]
            }));
            if !covered {
                continue;
            }
            coverage += share;
            let light = glam::DVec3::from(rgb.map(f64::from)) * share;
            for k in 0..3 {
                weights[k] += light * f64::from(w[k]);
            }
        }
        (coverage, weights)
    };
    let (mut area, mut covered_area) = (0.0f64, 0.0f64);
    let mut albedo = glam::DVec3::ZERO;
    let mut cache = Vec::new();
    for t in indices.as_chunks::<3>().0 {
        let indices = t.map(|i| i as usize);
        if indices.iter().any(|&i| i >= positions.len()) {
            continue;
        }
        let [a, b, c] = indices.map(|i| glam::Vec3::from(positions[i]));
        let tri = f64::from(0.5 * (b - a).cross(c - a).length());
        let uv = indices.map(|i| uvs[i]);
        let (coverage, weights) = match cache.iter().find(|(key, _)| *key == uv) {
            Some((_, value)) => *value,
            None => {
                let value = integrate(uv);
                // Bound storage and lookups for arbitrary imported meshes.
                if cache.len() < 8 {
                    cache.push((uv, value));
                }
                value
            }
        };
        area += tri;
        covered_area += tri * coverage;
        for (i, weight) in indices.into_iter().zip(weights) {
            albedo += glam::Vec3::from_slice(&colors[i]).as_dvec3() * weight * tri;
        }
    }
    if area <= 0.0 {
        return (1.0, [0.0; 3]);
    }
    let mean = (albedo / covered_area.max(1e-12)).as_vec3() * glam::Vec3::from_slice(&factor);
    ((covered_area / area) as f32, mean.to_array())
}

#[test]
fn repeated_leaf_uvs_keep_each_blades_area_and_tint() {
    // The right half of the texture cuts a quarter of each triangle.
    // The second blade has three times the area and a different colour.
    let mut rgba = [255; 16 * 16 * 4];
    for (i, pixel) in rgba.as_chunks_mut::<4>().0.iter_mut().enumerate() {
        if i % 16 >= 8 {
            pixel[3] = 0;
        }
    }
    let mut colors = [[1.0, 0.0, 0.0, 1.0]; 6];
    colors[3..].fill([0.0, 1.0, 0.0, 1.0]);
    let (coverage, albedo) = leaf_surface(
        &[
            [0.; 3],
            [1., 0., 0.],
            [0., 1., 0.],
            [0.; 3],
            [3., 0., 0.],
            [0., 1., 0.],
        ],
        &[[0., 0.], [1., 0.], [0., 1.]].repeat(2),
        &colors,
        &[0, 1, 2, 3, 4, 5],
        [1.0, 0.5, 1.0, 1.0],
        Some(0.5),
        Some(LeafImage {
            width: 16,
            height: 16,
            rgba: &rgba,
        }),
    );
    assert_eq!(coverage, 0.75);
    assert!((glam::Vec3::from(albedo) - glam::vec3(0.25, 0.375, 0.0)).length() < 1e-6);
}
