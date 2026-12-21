//! Split edges in attribute space, weld only for normal and displacement evaluation.
use og_api::wire::{self, BarkMesh, BarkReliefDesc};
use og_core::glam::Vec3;
use og_core::math::{cos, sin};
use std::collections::BTreeMap;

const LIMIT: usize = 3_000_000;

fn midpoint(a: u32, b: u32, values: &mut Vec<f32>, stride: usize) {
    for k in 0..stride {
        values.push(values[a as usize * stride + k].midpoint(values[b as usize * stride + k]));
    }
}

fn point(d: &BarkReliefDesc, i: u32) -> Vec3 {
    Vec3::from_slice(&d.positions[3 * i as usize..])
}

// Heights are samples at (column / width, row / height). Interpolate
// through the wrap, including negative UVs and single-row profiles.
fn height(map: &[f32], cols: usize, uv: &[f32]) -> f32 {
    let axis = |t: f32, count: usize| {
        let s = t.rem_euclid(1.) * count as f32;
        let i = s as usize % count;
        (i, (i + 1) % count, s.fract())
    };
    let (x, xx, u) = axis(uv[0], cols);
    let (y, yy, v) = axis(uv[1], map.len() / cols);
    let row = |j: usize| map[j * cols + x] * (1. - u) + map[j * cols + xx] * u;
    row(y) * (1. - v) + row(yy) * v
}

fn refine(d: &mut BarkReliefDesc) -> Result<(), String> {
    let mut mids = BTreeMap::new();
    let faces = std::mem::take(&mut d.indices);
    for face in faces.as_chunks::<3>().0 {
        let mut f = *face;
        let mut m = [None; 3];
        for i in 0..3 {
            let (a, b) = (f[i], f[(i + 1) % 3]);
            let (p, q) = (point(d, a), point(d, b));
            let limit = d.edge * (1. + 3. * ((p.y.min(q.y) - 2.) / 2.).clamp(0., 1.));
            if p.distance(q) > limit {
                m[i] = Some(*mids.entry((a.min(b), a.max(b))).or_insert_with(|| {
                    let id = (d.positions.len() / 3) as u32;
                    midpoint(a, b, &mut d.positions, 3);
                    if let Some(uv) = &mut d.uvs {
                        midpoint(a, b, uv, 2);
                    }
                    if let Some(c) = &mut d.colors {
                        midpoint(a, b, c, 4);
                    }
                    id
                }));
            }
        }
        // Put the contiguous run of split edges first, preserving winding.
        if let Some(i) = (0..3).find(|&i| m[i].is_some() && m[(i + 2) % 3].is_none()) {
            f.rotate_left(i);
            m.rotate_left(i);
        }
        let [a, b, c] = f;
        match m {
            [None, None, None] => d.indices.extend(f),
            [Some(x), None, None] => d.indices.extend([a, x, c, x, b, c]),
            [Some(x), Some(y), None] => d.indices.extend([a, x, c, x, y, c, x, b, y]),
            [Some(x), Some(y), Some(z)] => d.indices.extend([a, x, z, x, b, y, z, y, c, x, y, z]),
            _ => unreachable!(),
        }
        if d.indices.len() > LIMIT {
            return Err("barkRelief exceeds one million triangles".into());
        }
    }
    Ok(())
}

fn normals(d: &BarkReliefDesc, groups: &[usize], count: usize) -> Result<Vec<Vec3>, String> {
    let mut ns = vec![Vec3::ZERO; count];
    for &[a, b, c] in d.indices.as_chunks::<3>().0 {
        let p = point(d, a);
        let n = (point(d, b) - p).cross(point(d, c) - p);
        if n == Vec3::ZERO {
            return Err("degenerate bark triangle".into());
        }
        for i in [a, b, c] {
            ns[groups[i as usize]] += n;
        }
    }
    for n in &mut ns {
        *n = n.try_normalize().ok_or("unused or singular bark vertex")?;
    }
    Ok(ns)
}

pub fn og_procgen_bark_relief(desc: Option<&[u8]>) -> Result<BarkMesh, String> {
    let mut d: BarkReliefDesc = wire::decode(desc, "desc")?;
    let n = d.positions.len() / 3;
    let valid = |values: &[f32], size| values.len() == size && values.iter().all(|x| x.is_finite());
    if n > LIMIT
        || !valid(&d.positions, n * 3)
        || d.indices.is_empty()
        || d.indices.len() > LIMIT
        || !d.indices.len().is_multiple_of(3)
        || d.indices.iter().any(|&i| i as usize >= n)
        || d.uvs.as_ref().is_some_and(|v| !valid(v, n * 2))
        || d.colors.as_ref().is_some_and(|v| !valid(v, n * 4))
        || d.passes > 5
        || !d.edge.is_finite()
        || d.edge <= 0.
        || !d.depth.is_finite()
        || d.depth < 0.
    {
        return Err("invalid bark mesh or refinement settings".into());
    }
    let cols = d.columns as usize;
    if let Some(h) = &d.heights
        && (d.uvs.is_none()
            || cols == 0
            || h.is_empty()
            || !h.len().is_multiple_of(cols)
            || !h.iter().all(|x| (-1. ..=1.).contains(x)))
    {
        return Err("bark heights need UVs and complete rows of values in -1..1".into());
    }
    for _ in 0..d.passes {
        refine(&mut d)?;
    }
    let mut weld = BTreeMap::new();
    let mut groups = Vec::new();
    let mut depths: Vec<(f64, u32)> = Vec::new();
    for (i, &[x, y, z]) in d.positions.as_chunks::<3>().0.iter().enumerate() {
        let key = [x, y, z].map(|v| if v == 0. { 0 } else { v.to_bits() });
        let id = *weld.entry(key).or_insert_with(|| {
            depths.push((0., 0));
            depths.len() - 1
        });
        groups.push(id);
        let relief = if let (Some(uv), Some(map)) = (&d.uvs, &d.heights) {
            height(map, cols, &uv[2 * i..])
        } else {
            // Branching longitudinal fissures: warp the grain slowly up the
            // trunk and break the ridges with a finer, differently tilted grain.
            let drift = sin(3. * y + 13. * z) + 0.5 * cos(5. * y + 19. * x);
            let grain = sin(97. * x + drift) * cos(86. * z - 1.5 * drift);
            let groove = (1. - grain.abs() * 3.).max(0.);
            0.35 * grain + 0.2 * sin(208. * x - 151. * z + 9. * y + drift) - 0.65 * groove
        };
        let offset = (7. * relief + 2. * sin(61. * x + 43. * z + 4. * y)) / 9.
            * (1.4 - y * 0.22).clamp(0.19, 1.);
        depths[id].0 += f64::from(offset);
        depths[id].1 += 1;
    }
    let ns = normals(&d, &groups, depths.len())?;
    for (p, &id) in d.positions.as_chunks_mut::<3>().0.iter_mut().zip(&groups) {
        let (sum, count) = depths[id];
        let pos = Vec3::from_slice(p) + ns[id] * ((sum / f64::from(count)) as f32 * d.depth);
        p.copy_from_slice(&pos.to_array());
    }
    let ns = normals(&d, &groups, depths.len())?;
    Ok(BarkMesh {
        positions: d.positions,
        indices: d.indices,
        colors: d.colors,
        uvs: d.uvs,
        normals: groups
            .into_iter()
            .flat_map(|id| ns[id].to_array())
            .collect(),
    })
}
