/// The most a drawn level's error may cover on the screen, in pixels of
/// the render target's height, at bias 1.
pub const LOD_PIXEL_ERROR: f32 = 1.0;

/// How many times [`LOD_PIXEL_ERROR`] the pieces of a thinned level may
/// move on the screen (a crown's leaves or needle cards, kept one in a few
/// and drawn larger): the level covers what the full mesh covers, so it
/// reads as the same crown until a piece's growth spans this many pixels.
/// The cook divides such a level's error by it.
pub const LOD_THINNED_PIXELS: f32 = 8.0;

/// How far past its threshold (a fraction of it) the projected error must
/// go before the level changes.
pub const LOD_HYSTERESIS: f32 = 0.15;

/// The most levels a chain keeps (the cook writes at most eight).
pub const MAX_LOD_LEVELS: usize = 8;

/// Triangles a mesh needs before [`levels`] reduces it: below this a
/// coarser level saves less than the draw it adds.
pub const LEVEL_MIN_TRIANGLES: usize = 512;

/// Each coarser level keeps this share of the triangles: two octaves of
/// screen size apart, so a copy changes level about every second halving.
pub const LEVEL_SHARE: [f32; 4] = [0.25, 0.0625, 0.015625, 0.00390625];

/// Triangles a level keeps at least: fewer save less than its draw.
const LEVEL_LEAST_TRIANGLES: usize = 64;

/// The coarser levels of a mesh that has none: for each share of
/// [`LEVEL_SHARE`], indices into the same vertices and the error it was
/// measured to add, in the mesh's units, for selection by projected size.
/// The surface is reduced by its points alone, so the texture charts and
/// creases that split a generated rock's vertices do not pin it; each
/// corner left then takes, of the vertices at its point, the one most like
/// the corner it was (its facing, then its place in the texture). No
/// triangle flips. Each level is reduced from the full mesh and kept only
/// when it draws at most three quarters of the one before; none for a mesh
/// under [`LEVEL_MIN_TRIANGLES`].
pub fn levels(vertices: &[crate::Vertex], indices: &[u32]) -> Vec<(Vec<u32>, f32)> {
    let mut out: Vec<(Vec<u32>, f32)> = Vec::new();
    if indices.len() / 3 < LEVEL_MIN_TRIANGLES
        || indices.len() % 3 != 0
        || indices.iter().any(|&i| i as usize >= vertices.len())
    {
        return out;
    }
    // One point per position, and the vertices at each.
    let mut at = std::collections::BTreeMap::new();
    let mut points: Vec<[f32; 3]> = Vec::new();
    let weld: Vec<u32> = vertices
        .iter()
        .map(|v| {
            let key = v.position.map(|x| (x + 0.0).to_bits());
            *at.entry(key).or_insert_with(|| {
                points.push(v.position);
                points.len() as u32 - 1
            })
        })
        .collect();
    let mut first = vec![0u32; points.len() + 1];
    for &w in &weld {
        first[w as usize + 1] += 1;
    }
    for k in 0..points.len() {
        first[k + 1] += first[k];
    }
    let mut wedges = vec![0u32; vertices.len()];
    let mut fill = first.clone();
    for (v, &w) in weld.iter().enumerate() {
        wedges[fill[w as usize] as usize] = v as u32;
        fill[w as usize] += 1;
    }
    // The triangles with three distinct points, and which each was.
    let mut kept = Vec::new();
    let mut solid = Vec::new();
    for (t, c) in indices.as_chunks::<3>().0.iter().enumerate() {
        let [a, b, d] = c.map(|i| weld[i as usize]);
        if a != b && b != d && a != d {
            kept.push(t);
            solid.extend([a, b, d]);
        }
    }
    let (lo, hi) = points
        .iter()
        .fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| {
            (
                std::array::from_fn(|k| lo[k].min(p[k])),
                std::array::from_fn(|k| hi[k].max(p[k])),
            )
        });
    // meshopt measures error over the largest side of the bounds.
    let extent = (0..3).map(|k| hi[k] - lo[k]).fold(0.0, f32::max);
    if solid.len() / 3 < LEVEL_MIN_TRIANGLES || !(extent > 0.0 && extent.is_finite()) {
        return out;
    }
    let like = |w: &crate::Vertex, o: &crate::Vertex| {
        let facing: f32 = (0..3).map(|k| w.normal[k] * o.normal[k]).sum();
        let uv = (w.uv[0] - o.uv[0]).hypot(w.uv[1] - o.uv[1]);
        (1.0 - facing) + uv
    };
    let mut scratch = vec![0u32; solid.len()];
    let mut source = vec![0u32; solid.len() / 3];
    for share in LEVEL_SHARE {
        let previous = out.last().map_or(indices.len(), |l| l.0.len());
        let target = (indices.len() as f32 * share) as usize / 3 * 3;
        if target / 3 < LEVEL_LEAST_TRIANGLES {
            break;
        }
        let mut error = 0.0;
        let count = meshopt_rs::simplify::simplify(
            &mut scratch,
            &solid,
            &points,
            target.min(solid.len()),
            1.0,
            Some(&mut error),
            Some(&mut source),
        );
        if count < 3 || count * 4 > previous * 3 {
            break;
        }
        let corners = (0..count)
            .map(|c| {
                let was = &vertices[indices[kept[source[c / 3] as usize] * 3 + c % 3] as usize];
                let p = scratch[c] as usize;
                let here = &wedges[first[p] as usize..first[p + 1] as usize];
                *here
                    .iter()
                    .min_by(|&&a, &&b| {
                        like(&vertices[a as usize], was)
                            .total_cmp(&like(&vertices[b as usize], was))
                    })
                    .expect("a point has a vertex")
            })
            .collect();
        out.push((corners, error * extent));
    }
    out
}

#[cfg(test)]
mod tests {
    // A bumpy UV sphere: seams along a meridian and at both poles.
    fn sphere(radius: f32) -> (Vec<crate::Vertex>, Vec<u32>) {
        let (nu, nv) = (64usize, 32usize);
        let mut positions = Vec::new();
        for j in 0..=nv {
            for i in 0..=nu {
                let t = j as f32 / nv as f32 * std::f32::consts::PI;
                let f = i as f32 / nu as f32 * std::f32::consts::TAU;
                let r = radius * (1.0 + 0.05 * (5.0 * f).sin() * (3.0 * t).sin());
                positions.push(crate::Vertex {
                    position: [r * t.sin() * f.cos(), r * t.cos(), r * t.sin() * f.sin()],
                    normal: [t.sin() * f.cos(), t.cos(), t.sin() * f.sin()],
                    uv: [i as f32 / nu as f32, j as f32 / nv as f32],
                    ..Default::default()
                });
            }
        }
        let mut indices = Vec::new();
        for j in 0..nv {
            for i in 0..nu {
                let a = (j * (nu + 1) + i) as u32;
                let c = a + (nu + 1) as u32;
                indices.extend([a, c, a + 1, a + 1, c, c + 1]);
            }
        }
        (positions, indices)
    }

    #[test]
    fn levels_shrink_and_measure_their_error_in_the_mesh_units() {
        let (small, indices) = sphere(1.0);
        // A power of two scales every position exactly.
        let (large, _) = sphere(8.0);
        let near = super::levels(&small, &indices);
        let far = super::levels(&large, &indices);
        // 4096 triangles: a quarter, a sixteenth and the 64 a level keeps.
        assert_eq!(near.len(), 3);
        assert!(near[0].0.len() * 3 <= indices.len() && near[0].1 > 0.0);
        assert!((near.windows(2)).all(|l| l[1].0.len() < l[0].0.len() && l[1].1 > l[0].1));
        for ((a, e), (b, f)) in near.iter().zip(&far) {
            assert_eq!(a, b);
            assert_eq!(*f, e * 8.0);
        }
        assert!(super::levels(&small, &indices[..super::LEVEL_MIN_TRIANGLES * 3 - 3]).is_empty());
    }
}
