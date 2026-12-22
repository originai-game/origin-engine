//! Physical counterpart of riparian scatter. Grade before sampling sites;
//! water, collision and shading all receive the same exposed rock triangles.
use crate::{place::pack, riparian};
use og_api::wire::{
    BasinCliff, GroundMesh, GroundSitesDesc, RiparianDesc, RiverbedResult, SplineMesh,
};
use og_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles};
use og_core::noise::perlin3;
use og_shape::generators::{Rock, rock};
use og_worldgen::place::Placed;
use std::collections::{BTreeMap, BTreeSet};

const LIMIT: usize = 1 << 20;

pub fn og_procgen_riverbed(desc: Option<&[u8]>) -> Result<RiverbedResult, String> {
    let mut d = riparian::validated(desc)?;
    let inundation = grade(&mut d)?;
    let mut sites = riparian::sites(&d, false)?;
    let boulders = deposit(&mut sites, d.seed)?;
    let mut moss = SplineMesh::default();
    let mut moss_colors = Vec::new();
    if let Some(wet) = &d.seepage {
        let sample = riparian::sampler(d.columns, d.size);
        let (east, south) = og_core::math::sin_cos(d.drying_azimuth.to_radians());
        for face in d.cliffs.iter().chain(&boulders) {
            skin(
                &face.mesh,
                &mut moss,
                &mut moss_colors,
                d.seed,
                |p, n, hollow| {
                    if p.xz().min_element() < 0.
                        || p.xz().cmpgt(d.size).any()
                        || p.y < sample(p.xz(), &d.heights).0 - 0.015
                    {
                        return -1.;
                    }
                    let streak = perlin3(d.seed, p.x * 2.4, p.y * 0.24, p.z * 2.4);
                    let grain = perlin3(d.seed ^ 91, p.x * 8., p.y * 9., p.z * 8.);
                    let exposure = n.x * east + n.z * south;
                    // Vertical rock drains even in shade. Keep seepage
                    // concentrated on upward shelves and in concave seams.
                    let drainage = if face.bed > 0. {
                        0.29 * (1. - n.y.max(0.)) * (1. - hollow.max(0.))
                    } else {
                        0.
                    };
                    let moisture = 0.39 + 0.5 * n.y + 0.38 * hollow - 0.29 * exposure - drainage;
                    sample(p.xz(), wet).0 * (moisture + 1.1 * streak + 0.67 * grain) - 0.4
                },
            )?;
        }
    }
    Ok(RiverbedResult {
        heights: d.heights,
        inundation,
        boulders,
        moss,
        moss_colors,
        gravel: (0..d.gravel_variants)
            .map(|i| pebble(d.seed.wrapping_add(i)))
            .collect::<Result<_, _>>()?,
        placement: pack(&sites, [0.; 3], 0.),
    })
}

// Abrade the closed fracture mesh with one Loop subdivision step. Shared
// edges have two opposite corners, each contributing an eighth of the new
// point. Use the same weights for colour and UV to keep the grain attached.
fn abrade(m: &mut GroundMesh) {
    let mut edges = BTreeMap::new();
    let mut rings = vec![Vec::new(); m.positions.len() / 3];
    let mut triangles = Vec::with_capacity(m.indices.len() * 4);
    for &[a, b, c] in m.indices.as_chunks::<3>().0 {
        let [x, y, z] = [(a, b, c), (b, c, a), (c, a, b)].map(|(u, v, w)| {
            rings[u as usize].push(v);
            let next = (rings.len() + edges.len()) as u32;
            let (id, opposite) = edges.entry((u.min(v), u.max(v))).or_insert((next, [w; 2]));
            opposite[1] = w;
            *id
        });
        triangles.extend([a, x, z, x, b, y, z, y, c, x, y, z]);
    }
    for (data, width) in [(&mut m.positions, 3), (&mut m.colors, 3), (&mut m.uvs, 2)] {
        let mut out = vec![0.; (rings.len() + edges.len()) * width];
        for k in 0..width {
            let at = |i: u32| data[i as usize * width + k];
            for (i, ring) in rings.iter().enumerate() {
                let weight = if ring.len() == 3 { 0.5625 } else { 0.375 };
                let mean = ring.iter().copied().map(at).sum::<f32>() / ring.len() as f32;
                out[i * width + k] = (1. - weight) * at(i as u32) + weight * mean;
            }
            for (&(a, b), &(i, [c, d])) in &edges {
                out[i as usize * width + k] = 0.375 * (at(a) + at(b)) + 0.125 * (at(c) + at(d));
            }
        }
        *data = out;
    }
    m.indices = triangles;
}

// Undo its burial and aspect here: river instances carry those in metres.
fn pebble(seed: u32) -> Result<GroundMesh, String> {
    let mut m = crate::ground::gravel(
        GroundSitesDesc {
            sites: vec![0., 0., 0., 0.5],
            seed,
            dry: 0.,
        },
        0.88,
    )?;
    abrade(&mut m);
    let vertices = m.positions.as_chunks_mut::<3>().0;
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = -lo;
    for &p in vertices.iter() {
        lo = lo.min(p.into());
        hi = hi.max(p.into());
    }
    for p in vertices {
        *p = ((Vec3::from(*p) - lo) / (hi - lo) - 0.5).to_array();
    }
    Ok(m)
}

// Diffuse a step across the bank, never across the lip of a fall. Take the
// maximum influence first so a bend isn't smoothed once per station.
fn grade(d: &mut RiparianDesc) -> Result<Vec<f32>, String> {
    let n = d.columns as usize;
    let cells = Vec2::new((n - 1) as f32, (d.heights.len() / n - 1) as f32);
    let step = d.size / cells;
    let mut mask = vec![0f32; d.heights.len()];
    let mut flood = vec![f32::NEG_INFINITY; d.heights.len()];
    let mut visits = 0;
    for river in &d.rivers {
        let falls: BTreeSet<_> = river.falls.iter().copied().collect();
        for (j, pair) in river.stations.as_chunks::<8>().0.windows(2).enumerate() {
            let (a, b) = (pair[0], pair[1]);
            let end = Vec2::new(b[0], b[2]);
            let pool = falls.contains(&(j as u32));
            let start = if pool { end } else { Vec2::new(a[0], a[2]) };
            let delta = end - start;
            let radius = Vec2::splat(0.5 * a[3].max(b[3]) + 2.);
            let lo = ((start.min(end) - radius) / step)
                .max(Vec2::ZERO)
                .ceil()
                .as_ivec2();
            let hi = ((start.max(end) + radius) / step)
                .min(cells)
                .floor()
                .as_ivec2();
            if lo.cmpgt(hi).any() {
                continue;
            }
            visits += (hi.x - lo.x + 1) as u64 * (hi.y - lo.y + 1) as u64;
            if visits > 16_777_216 {
                return Err("too many bank visits".into());
            }
            for z in lo.y..=hi.y {
                for x in lo.x..=hi.x {
                    let i = z as usize * n + x as usize;
                    let q = Vec2::new(x as f32, z as f32) * step - start;
                    let t = if pool {
                        1.
                    } else {
                        (q.dot(delta) / delta.length_squared().max(1e-8)).clamp(0., 1.)
                    };
                    let width = a[3] + t * (b[3] - a[3]);
                    let bank = (q - t * delta).length() - 0.5 * width;
                    let level = a[1] + t * (b[1] - a[1]);
                    let rise = d.heights[i] - level;
                    // A high lip must not flood the pool below it. Lateral
                    // distance outside the channel increases drainage.
                    if rise >= -a[4].max(b[4]).max(1.) && bank < 2. {
                        flood[i] = flood[i].max(level - 0.32 * bank.max(0.));
                    }
                    if x == 0 || z == 0 || x as usize == n - 1 || i + n >= d.heights.len() {
                        continue;
                    }
                    let w = ((bank + 0.32 * width) / (0.32 * width).max(1e-6))
                        .min((2. - bank) / 1.5)
                        .min((2. - rise.abs()) / 0.75)
                        .clamp(0., 1.);
                    mask[i] = mask[i].max(w * w * (3. - 2. * w));
                }
            }
        }
    }
    let mut next = d.heights.clone();
    let weights = (Vec2::splat(0.25) / step).min(Vec2::ONE) * 0.22;
    for _ in 0..6 {
        let h = &d.heights;
        for (i, &w) in mask.iter().enumerate() {
            if w == 0. {
                continue;
            }
            let diff = |k: usize| {
                let v = h[k] - h[i];
                if v.abs() > 1.8 { 0. } else { v }
            };
            next[i] = h[i]
                + w * (weights.x * (diff(i - 1) + diff(i + 1))
                    + weights.y * (diff(i - n) + diff(i + n)));
        }
        std::mem::swap(&mut d.heights, &mut next);
    }
    for (level, height) in flood.iter_mut().zip(&d.heights) {
        *level = 1. - og_core::math::smoothstep(0., 0.85, height - *level);
    }
    Ok(flood)
}

fn deposit(sites: &mut Vec<Placed>, seed: u32) -> Result<Vec<BasinCliff>, String> {
    let mut occupied: BTreeMap<[i32; 3], Vec<(Vec3, f32)>> = BTreeMap::new();
    let mut rocks = Vec::new();
    let mut blanks = BTreeMap::new();
    let mut total = 0;
    for site in sites.iter().filter(|s| s.kind == 1) {
        let p = site.at.map(|x| x as f32);
        let centre = Vec3::from(p);
        let scale = Vec3::from(site.scale);
        let radius = scale.max_element() * 0.5;
        // The largest diameter is 0.89*(0.82+0.44+0.38) < 1.5 m.
        let [x, y, z] = (centre / 1.5).floor().as_ivec3().to_array();
        let mut overlap = false;
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for k in z - 1..=z + 1 {
                    if let Some(near) = occupied.get(&[i, j, k]) {
                        overlap |= near.iter().any(|&(q, r)| centre.distance(q) < radius + r);
                    }
                }
            }
        }
        if overlap {
            continue;
        }
        occupied
            .entry([x, y, z])
            .or_default()
            .push((centre, radius));
        let variant = og_core::hash::hash_words(p.map(|v| u64::from(v.to_bits()))) as u32 % 16;
        let blank = match blanks.entry(variant) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) => e.insert(rock(&Rock {
                seed: seed ^ variant,
                size: Vec3::ONE.as_dvec3(),
                anisotropy: 0.15,
                ledges: 0,
                chips: 2,
                detail: 2,
                crease: 1.35,
                ..Default::default()
            })?),
        };
        total += blank.positions.len();
        if total > LIMIT {
            return Err("too many river rock vertices".into());
        }
        let rotation = Quat::from_array(site.rotation);
        let mut mesh = SplineMesh {
            indices: blank.indices.clone(),
            ..Default::default()
        };
        let mut lo = Vec3::splat(f32::INFINITY);
        let mut hi = -lo;
        for &v in &blank.positions {
            lo = lo.min(v.into());
            hi = hi.max(v.into());
        }
        let origin = (lo + hi) * 0.5;
        // Abrasion pulls a jointed blank towards a rounded envelope. Apply
        // the same radial deformation on both sides of every UV split.
        let wear = 0.42 + 0.21 * (variant as f32 / 15.);
        let worn = |v: [f32; 3]| {
            let p = Vec3::from(v) - origin;
            p.lerp(p.normalize_or_zero() * 0.44, wear) * scale
        };
        let extent = blank
            .positions
            .iter()
            .map(|&p| worn(p).length())
            .fold(0f32, f32::max);
        for (&v, &n) in blank.positions.iter().zip(&blank.normals) {
            let q = centre + rotation * (worn(v) * (radius / extent));
            mesh.positions.extend(q.to_array());
            let radial = (Vec3::from(v) - origin).normalize_or_zero();
            let normal = Vec3::from(n).lerp(radial, wear);
            mesh.normals
                .extend((rotation * (normal / scale).normalize()).to_array());
        }
        mesh.uvs
            .extend(blank.uvs.iter().flatten().map(|u| u * scale.x));
        rocks.push(BasinCliff {
            layer: Some(0),
            bed: 0.,
            mesh,
        });
    }
    sites.retain(|s| s.kind != 1);
    Ok(rocks)
}

// Weld UV and crease splits before interpolating the growth boundary.
// Box projection may split UVs again, but not the position or normal.
fn skin(
    src: &SplineMesh,
    out: &mut SplineMesh,
    colors: &mut Vec<f32>,
    seed: u32,
    growth: impl Fn(Vec3, Vec3, f32) -> f32,
) -> Result<(), String> {
    let mut weld = BTreeMap::new();
    let mut points = Vec::new();
    let mut normals = Vec::new();
    let mut ids = Vec::new();
    for &p in src.positions.as_chunks::<3>().0 {
        ids.push(*weld.entry(p.map(f32::to_bits)).or_insert_with(|| {
            points.push(Vec3::from(p));
            normals.push(Vec3::ZERO);
            points.len() - 1
        }));
    }
    let triangles = src
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| ids[i as usize]));
    for [a, b, c] in triangles.clone() {
        let n = (points[b] - points[a]).cross(points[c] - points[a]);
        for i in [a, b, c] {
            normals[i] += n;
        }
    }
    for n in &mut normals {
        *n = n.normalize_or_zero();
    }
    // Signed one-ring curvature: neighbouring rock above the tangent plane
    // holds water, while convex ridges drain. Weight by edge length.
    let mut bends = vec![Vec2::ZERO; points.len()];
    for [a, b, c] in triangles.clone() {
        for (i, j) in [(a, b), (b, c), (c, a)] {
            let e = points[j] - points[i];
            let len = e.length();
            bends[i] += Vec2::new(e.dot(normals[i]), len);
            bends[j] += Vec2::new(-e.dot(normals[j]), len);
        }
    }
    let mut hollows: Vec<_> = bends
        .into_iter()
        .map(|v| (4. * v.x / v.y.max(1e-6)).clamp(-1., 1.))
        .collect();
    let mut values: Vec<_> = (0..points.len())
        .map(|i| growth(points[i], normals[i], hollows[i]))
        .collect();
    // Share midpoint samples across wet edges before clipping. A dry neighbour
    // must use the same midpoint, even when only one side grows a cushion.
    let mut mids = BTreeMap::new();
    let mut edges = BTreeMap::new();
    let first = out.positions.len() / 3;
    let start = out.indices.len();
    let mut margins = Vec::new();
    for [a, b, c] in triangles {
        let mut parts = vec![[a, b, c]];
        for (i, j) in [(a, b), (b, c), (c, a)] {
            if values[i].max(values[j]) <= -0.3
                || points[i].distance_squared(points[j]) <= 0.04 * 0.04
            {
                continue;
            }
            let (u, v) = (i.min(j), i.max(j));
            if points.len() >= LIMIT {
                return Err("too many moss samples".into());
            }
            let mid = *mids.entry((u, v)).or_insert_with(|| {
                let p = (points[u] + points[v]) * 0.5;
                let n = (normals[u] + normals[v]).normalize_or_zero();
                let h = (hollows[u] + hollows[v]) * 0.5;
                points.push(p);
                normals.push(n);
                hollows.push(h);
                values.push(growth(p, n, h));
                points.len() - 1
            });
            for part in &mut parts {
                if let Some(k) = (0..3).find(|&k| part[k] == i && part[(k + 1) % 3] == j) {
                    let other = part[(k + 2) % 3];
                    *part = [i, mid, other];
                    parts.push([mid, j, other]);
                    break;
                }
            }
        }
        for [a, b, c] in parts {
            let mut polygon = [0; 4];
            let mut len = 0;
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let inside = values[i] > 0.;
                for (u, v) in [
                    inside.then_some((i, i)),
                    (inside != (values[j] > 0.)).then_some((i.min(j), i.max(j))),
                ]
                .into_iter()
                .flatten()
                {
                    polygon[len] = *edges.entry((u, v)).or_insert_with(|| {
                        let t = if u == v {
                            0.
                        } else {
                            values[u] / (values[u] - values[v])
                        };
                        let n = normals[u].lerp(normals[v], t).normalize_or_zero();
                        let density = if u == v {
                            (values[u] / 0.31).min(1.)
                        } else {
                            0.
                        };
                        let base = points[u].lerp(points[v], t);
                        // Sample in rock space so adjacent UV charts share a silhouette.
                        let tuft = perlin3(seed ^ 719, base.x * 7., base.y * 7., base.z * 7.);
                        let fuzz = perlin3(seed ^ 53, base.x * 24., base.y * 24., base.z * 24.);
                        let cushion = (0.036 + 0.014 * hollows[u] + 0.056 * tuft + 0.014 * fuzz)
                            .clamp(0.012, 0.071);
                        let thickness = 0.0005 + cushion * density * (2. - density);
                        let p = base + n * thickness;
                        // Density controls coverage only. Drying follows the
                        // exposed shoot tips in the surface, not the cut edge.
                        colors.extend([0.92, 0.95, 0.93, density]);
                        let index = (out.positions.len() / 3) as u32;
                        out.positions.extend(p.to_array());
                        out.normals.extend(n.to_array());
                        index
                    });
                    len += 1;
                }
            }
            if out.positions.len() > LIMIT * 3 || out.indices.len() > LIMIT * 9 {
                return Err("too much river moss".into());
            }
            if len >= 3 {
                out.indices.extend_from_slice(&polygon[..3]);
                for k in 0..len {
                    let i = polygon[k] as usize;
                    let j = polygon[(k + 1) % len] as usize;
                    if colors[4 * i + 3] == 0. && colors[4 * j + 3] == 0. {
                        margins.push((i, j));
                    }
                }
            }
            if len == 4 {
                out.indices.extend([polygon[0], polygon[2], polygon[3]]);
            }
        }
    }
    // The rock normals only describe the substrate. Light the rounded mat
    // from its displaced faces, retaining a contribution from the substrate
    // on folds where adjacent faces turn back on themselves.
    let mut sums = vec![Vec3::ZERO; out.positions.len() / 3 - first];
    let mut faces = Vec::new();
    let positions = out.positions.as_chunks::<3>().0;
    for &[a, b, c] in out.indices[start..].as_chunks::<3>().0 {
        let [p, q, r] = [a, b, c].map(|i| Vec3::from(positions[i as usize]));
        let normal = (q - p).cross(r - p);
        faces.push(normal);
        for i in [a, b, c] {
            sums[i as usize - first] += normal;
        }
    }
    for (n, sum) in out.normals.as_chunks_mut::<3>().0[first..]
        .iter_mut()
        .zip(sums)
    {
        let rock = Vec3::from(*n);
        if sum.dot(rock) > 0. {
            *n = (sum.normalize_or_zero() + 0.42 * rock)
                .normalize_or(rock)
                .to_array();
        }
    }
    // Choose the UV chart after displacement. At a cushion's steep rim the
    // substrate projection can be edge-on, stretching a texel up the wall.
    let mut charts = vec![[None; 3]; out.positions.len() / 3 - first];
    out.uvs.resize(out.positions.len() / 3 * 2, 0.);
    for (tri, normal) in out.indices[start..]
        .as_chunks_mut::<3>()
        .0
        .iter_mut()
        .zip(faces)
    {
        let axis = normal.abs().max_position();
        for index in tri {
            let i = *index as usize;
            let chart = &mut charts[i - first];
            if let Some(id) = chart[axis] {
                *index = id;
                continue;
            }
            if chart.iter().any(Option::is_some) {
                if out.positions.len() / 3 >= LIMIT {
                    return Err("too much river moss".into());
                }
                *index = (out.positions.len() / 3) as u32;
                out.positions.extend_from_within(3 * i..3 * i + 3);
                out.normals.extend_from_within(3 * i..3 * i + 3);
                colors.extend_from_within(4 * i..4 * i + 4);
                out.uvs.extend([0., 0.]);
            }
            chart[axis] = Some(*index);
            let p = Vec3::from(out.positions.as_chunks::<3>().0[i]);
            out.uvs.as_chunks_mut::<2>().0[*index as usize] =
                og_shape::boolean::fracture::box_uv(p.as_dvec3(), normal.as_dvec3(), 1.35);
        }
    }
    for (i, j) in margins {
        fringe(out, colors, seed, i, j)?;
    }
    Ok(())
}

// Directed cut edges have the cushion to their left. Grow short tapered
// shoots out over the bare rock, rooted on the actual clipped contour.
fn fringe(
    out: &mut SplineMesh,
    colors: &mut Vec<f32>,
    seed: u32,
    i: usize,
    j: usize,
) -> Result<(), String> {
    let [a, b] = [i, j].map(|k| Vec3::from(out.positions.as_chunks::<3>().0[k]));
    let edge = b - a;
    let count = (edge.length() / 0.006).round() as usize;
    if count == 0 {
        return Ok(());
    }
    if count > (LIMIT - out.positions.len() / 3) / 3 {
        return Err("too much river moss".into());
    }
    let [u, v] = [i, j].map(|k| Vec3::from(out.normals.as_chunks::<3>().0[k]));
    let tangent = edge.normalize();
    for k in 0..count {
        let t = (k as f32 + 0.5) / count as f32;
        let root = a.lerp(b, t);
        let n = u.lerp(v, t).normalize_or_zero();
        let side = tangent.cross(n).normalize_or_zero();
        let noise = perlin3(seed ^ 73, root.x * 93., root.y * 93., root.z * 93.);
        let length = (0.009 + 0.024 * noise).clamp(0.002, 0.021);
        let tip = root + length * (0.8 * n + 0.69 * side + 1.4 * noise * tangent);
        let width = tangent * (0.0035 + 0.0015 * noise);
        let index = (out.positions.len() / 3) as u32;
        for p in [root + width, root - width, tip] {
            out.positions.extend(p.to_array());
            out.normals.extend(n.to_array());
            out.uvs.extend(og_shape::boolean::fracture::box_uv(
                p.as_dvec3(),
                n.as_dvec3(),
                1.35,
            ));
            colors.extend([0.58, 0.64, 0.52, 1.]);
        }
        out.indices.extend([index, index + 1, index + 2]);
    }
    Ok(())
}
