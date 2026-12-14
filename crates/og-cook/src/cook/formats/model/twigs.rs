//! Subpixel wood in authored foliage levels. Keep every shoot, including
//! its bends and taper. The leaf stream and its wind bindings stay intact.

use glam::Vec3;
use std::ops::Range;

struct Shoot {
    vertices: Range<usize>,
    indices: Range<usize>,
    stride: usize,
}

/// Recognise independent, seam-split tubes before tangent splitting or
/// cache optimisation. Validate the entire partition before editing: a
/// later face could otherwise use a ring we thought belonged to one shoot.
fn tubes(indices: &[u32]) -> Option<Vec<Shoot>> {
    let mut shoots = Vec::new();
    let mut start = 0;
    while start < indices.len() {
        let first = indices[start] as usize;
        let stride = (*indices.get(start + 5)? as usize).checked_sub(first)?;
        if stride < 4 || stride > indices.len() / 6 + 1 {
            return None;
        }
        let mut end = start;
        let mut row = first;
        while indices.get(end).copied() == Some(row as u32) {
            for i in row..row + stride - 1 {
                let (a, b) = (i as u32, (i + stride) as u32);
                if indices.get(end..end + 6)? != [a, a + 1, b + 1, a, b + 1, b] {
                    return None;
                }
                end += 6;
            }
            row += stride;
        }
        if indices
            .get(end)
            .is_some_and(|&i| (i as usize) < row + stride)
        {
            return None;
        }
        shoots.push(Shoot {
            vertices: first..row + stride,
            indices: start..end,
            stride,
        });
        start = end;
    }
    Some(shoots)
}

struct Ring {
    centre: Vec3,
    perimeter: f32,
    x: Vec3,
    y: Vec3,
}

fn ring(row: &[[f32; 3]]) -> Option<Ring> {
    let p = |i: usize| Vec3::from(row[i]);
    let sides = row.len() - 1;
    let centre = (0..sides).map(p).sum::<Vec3>() / sides as f32;
    let perimeter = (0..sides).map(|i| p(i).distance(p(i + 1))).sum::<f32>();
    if p(0).distance(p(sides)) > perimeter * 1e-4 {
        return None;
    }
    let x = (p(1) - p(0)).try_normalize()?;
    let y = (centre - p(0)).reject_from_normalized(x).try_normalize()?;
    Some(Ring {
        centre,
        perimeter,
        x,
        y,
    })
}

pub(super) fn proxy(
    positions: &mut [[f32; 3]],
    normals: &mut [[f32; 3]],
    wind: &[[f32; 8]],
    indices: &mut Vec<u32>,
    error: f32,
) {
    let Some(shoots) = tubes(indices) else { return };
    let mut out = Vec::with_capacity(indices.len());
    for shoot in shoots {
        let rows = &positions[shoot.vertices.clone()];
        let bindings = &wind[shoot.vertices.clone()];
        let rings = rows
            .chunks_exact(shoot.stride)
            .map(ring)
            .collect::<Option<Vec<_>>>();
        let Some(rings) = rings.filter(|_| bindings.iter().all(|v| *v == bindings[0])) else {
            out.extend_from_slice(&indices[shoot.indices]);
            continue;
        };
        // Mean projected width of a convex section is perimeter / π.
        // A single ribbon has mean 2w / π; a cross has 2√2 w / π.
        // Keep the solid tube above one pixel and angular support down
        // to a quarter pixel, where even an edge-on miss is subpixel.
        let width = rings.iter().map(|r| r.perimeter).fold(0., f32::max) / std::f32::consts::PI;
        if width > error
            || rings.windows(2).any(|pair| {
                let axis = pair[1].centre - pair[0].centre;
                pair.iter()
                    .any(|r| axis.dot(r.x.cross(r.y)) <= 0.5 * axis.length())
                    || pair[0].x.dot(pair[1].x) <= 0.
                    || pair[0].y.dot(pair[1].y) <= 0.
            })
        {
            out.extend_from_slice(&indices[shoot.indices]);
            continue;
        }
        let planes = if width <= 0.25 * error { 1 } else { 2 };
        for (i, r) in rings.iter().enumerate() {
            let base = shoot.vertices.start + i * shoot.stride;
            let half = r.perimeter / (4. * (planes as f32).sqrt());
            for (j, (dir, normal)) in [(r.x, -r.y), (r.y, r.x)]
                .into_iter()
                .take(planes)
                .enumerate()
            {
                let a = base + 2 * j;
                for (k, sign) in [-1., 1.].into_iter().enumerate() {
                    positions[a + k] = (r.centre + sign * half * dir).into();
                    normals[a + k] = normal.into();
                }
                if i + 1 < rings.len() {
                    let (a, b) = (a as u32, (a + shoot.stride) as u32);
                    out.extend([a, a + 1, b + 1, a, b + 1, b]);
                }
            }
        }
    }
    *indices = out;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tapered_shoot_preserves_axis_and_mean_silhouette_at_both_scales() {
        let mut tube = Vec::new();
        for z in [0., 1., 2.] {
            let r = 0.01 * (3. - z);
            for (x, y) in [(-r, -r), (r, -r), (r, r), (-r, r), (-r, -r)] {
                tube.push([x, y, z]);
            }
        }
        let faces: Vec<_> = (0..4)
            .chain(5..9)
            .flat_map(|a| [a, a + 1, a + 6, a, a + 6, a + 5])
            .collect();
        let mut wind = [[0.; 8]; 15];
        let mut normals = [[0.; 3]; 15];
        for (error, planes) in [(0.1, 2), (0.4, 1)] {
            let mut positions = tube.clone();
            let mut indices = faces.clone();
            proxy(&mut positions, &mut normals, &wind, &mut indices, error);
            assert_eq!(indices.len(), 12 * planes);
            for (z, row) in positions.as_chunks::<5>().0.iter().enumerate() {
                let section = &row[..2 * planes];
                for p in section.as_chunks::<2>().0 {
                    assert_eq!(
                        (Vec3::from(p[0]) + Vec3::from(p[1])) * 0.5,
                        Vec3::Z * z as f32
                    );
                }
                let mean = |points: &[[f32; 3]]| {
                    (0..360)
                        .map(|i| {
                            let (s, c) = (i as f32).to_radians().sin_cos();
                            points
                                .iter()
                                .map(|[x, y, _]| (x * c + y * s).abs())
                                .fold(0., f32::max)
                                * 2.
                        })
                        .sum::<f32>()
                        / 360.
                };
                assert!((mean(section) - mean(&tube[5 * z..5 * z + 4])).abs() < 1e-5);
            }
        }
        // A pivot change inside a shoot blocks replacement of the whole grid.
        wind[7][0] = 1.;
        let mut positions = tube.clone();
        let mut indices = faces.clone();
        proxy(&mut positions, &mut normals, &wind, &mut indices, 0.4);
        assert_eq!(indices, faces);
        assert_eq!(positions, tube);
    }
}
