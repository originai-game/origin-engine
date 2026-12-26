//! Physical counterpart of riparian scatter. Grade before sampling sites;
//! water, collision and shading all receive the same exposed rock triangles.
use crate::{place::pack, riparian};
use og_api::wire::{
    BasinCliff, CliffAging, Color, GroundMesh, GroundSitesDesc, RiparianDesc, RiverBlocksDesc,
    RiverbedResult, SplineMesh,
};
use og_core::glam::{Quat, Vec2, Vec3, Vec3Swizzles, Vec4};
use og_core::math::smoothstep;
use og_core::noise::perlin3;
use og_core::rng::Rng;
use og_shape::generators::{Rock, rock};
use og_worldgen::place::Placed;
use std::collections::{BTreeMap, BTreeSet};

const LIMIT: usize = 1 << 20;
/// The alphaTest `RiverbedResult::moss_colors` are made for.
const MOSS_CUT: f32 = 0.15;

pub fn og_procgen_riverbed(desc: Option<&[u8]>) -> Result<RiverbedResult, String> {
    let mut d = riparian::validated(desc)?;
    let inundation = grade(&mut d)?;
    let mut sites = riparian::sites(&d, false)?;
    let boulders = {
        let sample = riparian::sampler(d.columns, d.size);
        let ground = |p| sample(p, &d.heights).0;
        let water = |p| riparian::level_beside(&d, p);
        deposit(&mut sites, d.seed, d.blocks.as_ref(), ground, water)?
    };
    let mut moss = SplineMesh::default();
    let mut moss_colors = Vec::new();
    if let Some(wet) = &d.seepage {
        let sample = riparian::sampler(d.columns, d.size);
        let (east, south) = og_core::math::sin_cos(d.drying_azimuth.to_radians());
        let blocks = d.blocks.as_ref().map_or(0, |_| boulders.len());
        for (k, face) in d.cliffs.iter().chain(&boulders).enumerate() {
            // A block is a body of its own: its sides drain, its top holds.
            let block = k >= d.cliffs.len() + boulders.len() - blocks;
            skin(
                &face.mesh,
                &mut moss,
                &mut moss_colors,
                d.seed,
                d.moss_fringe,
                block,
                |p, n, hollow| {
                    if p.xz().min_element() < 0.
                        || p.xz().cmpgt(d.size).any()
                        || p.y < sample(p.xz(), &d.heights).0 - 0.015
                    {
                        return -1.;
                    }
                    let wet = sample(p.xz(), wet).0;
                    if wet <= 0. {
                        return -1.;
                    }
                    // Patches some 0.4 m across, a little drawn out by the
                    // water that runs down through them.
                    let streak = perlin3(d.seed, p.x * 2.4, p.y * 1.5, p.z * 2.4);
                    let grain = perlin3(d.seed ^ 91, p.x * 8., p.y * 9., p.z * 8.);
                    let exposure = n.x * east + n.z * south;
                    // Vertical rock drains even in shade. Keep seepage
                    // concentrated on upward shelves and in concave seams.
                    let drainage = if face.bed > 0. {
                        0.29 * (1. - n.y.max(0.)) * (1. - hollow.max(0.))
                    } else {
                        0.
                    };
                    let moisture = if block {
                        0.72 - 1.1 * (1. - n.y) - 0.15 * exposure
                    } else {
                        0.39 + 0.5 * n.y + 0.62 * hollow - 0.29 * exposure - drainage
                    };
                    wet * (moisture + 0.7 * streak + 0.6 * grain) - 0.4
                },
            )?;
        }
    }
    let shoots = shoots(&moss, &moss_colors, d.moss_shoots, d.seed)?;
    Ok(RiverbedResult {
        heights: d.heights,
        inundation,
        boulders,
        moss,
        moss_colors,
        moss_shoots: pack(&shoots, [0.; 3], 0.),
        gravel: (0..d.gravel_variants)
            .map(|i| pebble(d.seed.wrapping_add(i)))
            .collect::<Result<_, _>>()?,
        placement: pack(&sites, [0.; 3], 0.),
    })
}

/// Tufts strewn over the moss by area, `density` a square metre where it has
/// closed, upright on its faces.
fn shoots(
    moss: &SplineMesh,
    colors: &[f32],
    density: f32,
    seed: u32,
) -> Result<Vec<Placed>, String> {
    let mut tufts = Vec::new();
    if density <= 0. {
        return Ok(tufts);
    }
    let mut rng = Rng::new(seed ^ 0x6d6f_7373);
    let (points, normals) = (
        moss.positions.as_chunks::<3>().0,
        moss.normals.as_chunks::<3>().0,
    );
    for corners in moss.indices.as_chunks::<3>().0 {
        let corners = corners.map(|i| i as usize);
        let [a, b, c] = corners.map(|i| Vec3::from(points[i]));
        let area = 0.5 * (b - a).cross(c - a).length();
        for _ in 0..(area * density + rng.range_f32(0., 1.)) as usize {
            let (mut u, mut v) = (rng.range_f32(0., 1.), rng.range_f32(0., 1.));
            if u + v > 1. {
                (u, v) = (1. - u, 1. - v);
            }
            let share = [1. - u - v, u, v];
            let (mut up, mut cover) = (Vec3::ZERO, 0.);
            for (i, w) in corners.into_iter().zip(share) {
                up += w * Vec3::from(normals[i]);
                cover += w * colors[4 * i + 3];
            }
            let closed = smoothstep(0.25, 0.85, cover);
            let yaw = rng.range_f32(0., core::f32::consts::PI);
            let size = rng.range_f32(0.75, 1.25) * (0.6 + 0.4 * closed);
            if rng.range_f32(0., 1.) >= closed {
                continue;
            }
            if tufts.len() == LIMIT {
                return Err("over 1048576 tufts of river moss: lower mossShoots".into());
            }
            let (sin, cos) = og_core::math::sin_cos(yaw);
            let turn = og_core::math::quat_from_rotation_arc(Vec3::Y, up.normalize_or(Vec3::Y))
                * Quat::from_xyzw(0., sin, 0., cos);
            tufts.push(Placed {
                at: (a * share[0] + b * share[1] + c * share[2])
                    .as_dvec3()
                    .to_array(),
                rotation: turn.to_array(),
                scale: [size; 3],
                kind: 0,
                tags: 0,
            });
        }
    }
    Ok(tufts)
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
    crate::ground::abrade(&mut m);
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
        for (j, pair) in river.stations.as_chunks::<9>().0.windows(2).enumerate() {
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

/// Turns the sites of boulders into the rocks themselves, each sunk until no
/// part of its underside stands over the `ground`. One that would have to sink
/// out of sight for that lies on no bed and is left out.
fn deposit(
    sites: &mut Vec<Placed>,
    seed: u32,
    blocks: Option<&RiverBlocksDesc>,
    ground: impl Fn(Vec2) -> f32,
    water: impl Fn(Vec2) -> Option<f32>,
) -> Result<Vec<BasinCliff>, String> {
    let mut occupied: BTreeMap<[i32; 3], Vec<(Vec3, f32)>> = BTreeMap::new();
    let mut rocks = Vec::new();
    let mut blanks = BTreeMap::new();
    let mut total = 0;
    let mut beds: Vec<&Placed> = sites.iter().filter(|s| s.kind == 1).collect();
    // The largest first, the rest between them and against them.
    let (cell, apart) = blocks.map_or((1.5, 1.), |b| (1.5f32.max(b.size), 0.66));
    if blocks.is_some() {
        beds.sort_by(|a, b| b.scale[0].total_cmp(&a.scale[0]));
    }
    for site in beds {
        let p = site.at.map(|x| x as f32);
        let centre = Vec3::from(p);
        let scale = Vec3::from(site.scale);
        let radius = scale.max_element() * 0.5;
        // The largest diameter is 0.89*(0.82+0.44+0.38) < 1.5 m.
        let [x, y, z] = (centre / cell).floor().as_ivec3().to_array();
        let mut overlap = false;
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for k in z - 1..=z + 1 {
                    if let Some(near) = occupied.get(&[i, j, k]) {
                        overlap |= near
                            .iter()
                            .any(|&(q, r)| centre.distance(q) < apart * (radius + r));
                    }
                }
            }
        }
        if overlap {
            continue;
        }
        let variant = og_core::hash::hash_words(p.map(|v| u64::from(v.to_bits()))) as u32 % 16;
        // A small one needs no more than its corners.
        let small = blocks.is_some() && site.scale[0] < 0.35;
        let blank = match blanks.entry((variant, small)) {
            std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
            std::collections::btree_map::Entry::Vacant(e) if blocks.is_some() => {
                e.insert(rock(&Rock {
                    seed: seed ^ variant,
                    size: Vec3::ONE.as_dvec3(),
                    jointed: 0.75,
                    anisotropy: 0.3,
                    ledges: u32::from(!small && variant % 3 == 0),
                    chips: if small { 3 } else { 7 },
                    detail: u32::from(!small),
                    ..Default::default()
                })?)
            }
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
        let spread = variant as f32 / 15.;
        let wear = blocks.map_or(0.42 + 0.21 * spread, |b| {
            b.wear * (0.7 + 0.6 * spread).min(1.)
        });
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
        let vertices = mesh.positions.as_chunks_mut::<3>().0;
        // Its sides may bulge; what faces down is what a gap shows under.
        // A block's sides lean with it.
        let down = if blocks.is_some() { -0.6 } else { -0.2 };
        let under = |n: &[f32; 3]| n[1] < down;
        let gap = (vertices.iter().zip(mesh.normals.as_chunks::<3>().0))
            .filter(|(_, n)| under(n))
            .map(|(&[x, y, z], _)| y - ground(Vec2::new(x, z)))
            .fold(0., f32::max);
        for p in &mut *vertices {
            p[1] -= gap;
        }
        let shown = (vertices.iter())
            .map(|&[x, y, z]| y - ground(Vec2::new(x, z)))
            .fold(f32::MIN, f32::max);
        let [low, high] = (vertices.iter()).fold([f32::MAX, f32::MIN], |[low, high], p| {
            [low.min(p[1]), high.max(p[1])]
        });
        if shown < 0.25 * (high - low) {
            continue;
        }
        occupied
            .entry([x, y, z])
            .or_default()
            .push((centre, radius));
        let splash = blocks.map_or(0., |b| b.splash);
        let level = water(centre.xz()).filter(|_| splash > 0.);
        let aging = level.map(|level| wetted(&mesh, level, splash));
        rocks.push(BasinCliff {
            layer: Some(0),
            bed: 0.,
            rise: None,
            mesh,
            aging,
            tint: None,
        });
    }
    sites.retain(|s| s.kind != 1);
    Ok(rocks)
}

/// What the splash of water at `level` leaves on a block: wet as far up as it
/// reaches, and darkened by what grows where it never dries.
fn wetted(mesh: &SplineMesh, level: f32, splash: f32) -> CliffAging {
    let amounts = (mesh.positions.as_chunks::<3>().0.iter())
        .flat_map(|p| {
            let wet = 1. - smoothstep(0.35 * splash, splash, p[1] - level);
            [255. * wet, 200. * wet, 0., 0.].map(|v| v.round() as u8)
        })
        .collect();
    let color = |r, g, b| Color { r, g, b };
    CliffAging {
        amounts,
        patch: 0.6,
        patchiness: 0.6,
        fade: color(1., 1., 1.),
        stain: color(0.5, 0.49, 0.42),
        moss: color(1., 1., 1.),
    }
}

/// A face's rock as one surface: which point each vertex is, the points and
/// their normals, and how hollow the rock is about each (-1 to 1).
/// UV and crease splits are welded.
pub(super) struct Surface {
    pub ids: Vec<usize>,
    pub points: Vec<Vec3>,
    pub normals: Vec<Vec3>,
    pub hollows: Vec<f32>,
}

pub(super) fn surface(src: &SplineMesh) -> Surface {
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
    let hollows = bends
        .into_iter()
        .map(|v| (4. * v.x / v.y.max(1e-6)).clamp(-1., 1.))
        .collect();
    Surface {
        ids,
        points,
        normals,
        hollows,
    }
}

/// How the rock lies about a place, whatever blocks it is of: damp crosses a
/// joint, so moss must not end along one. Read off a grid laid over the faces.
struct Lie {
    cells: BTreeMap<[i32; 3], (Vec4, Vec3)>,
}

impl Lie {
    /// The grid's pitch (m): each place reads what lies within twice this.
    const PITCH: f32 = 0.3;

    fn near(p: Vec3) -> impl Iterator<Item = ([i32; 3], f32)> {
        let q = p / Lie::PITCH;
        let (at, on) = (q.floor(), q - q.floor());
        (0..8).map(move |k| {
            let far = Vec3::new((k & 1) as f32, (k >> 1 & 1) as f32, (k >> 2) as f32);
            let share = (1. - on) + far * (2. * on - 1.);
            ((at + far).as_ivec3().to_array(), share.element_product())
        })
    }

    fn new(points: &[Vec3], triangles: &[([usize; 3], Vec3)], damp: impl Fn(Vec3) -> bool) -> Lie {
        let mut cells: BTreeMap<[i32; 3], (Vec4, Vec3)> = BTreeMap::new();
        for &(t, n) in triangles {
            let [a, b, c] = t.map(|i| points[i]);
            if ![a, b, c, (a + b + c) / 3.].into_iter().any(&damp) {
                continue;
            }
            let area = (b - a).cross(c - a).length() * 0.5;
            let longest = a.distance(b).max(b.distance(c)).max(c.distance(a));
            let cuts = (longest / (0.5 * Lie::PITCH)).ceil().max(1.) as u32;
            let part = area / (cuts * cuts) as f32;
            for u in 0..cuts {
                for v in 0..cuts - u {
                    // The middles of the parts that point up, then down.
                    for third in [1. / 3., 2. / 3.] {
                        let on = (Vec2::new(u as f32, v as f32) + third) / cuts as f32;
                        if on.x + on.y > 1. {
                            continue;
                        }
                        let p = a + (b - a) * on.x + (c - a) * on.y;
                        for (cell, share) in Lie::near(p) {
                            let sum = cells.entry(cell).or_default();
                            sum.0 += n.extend(1.) * (part * share);
                            sum.1 += p * (part * share);
                        }
                    }
                }
            }
        }
        Lie { cells }
    }

    /// The way the rock about `p` faces, and how hollow it lies there (-1 to
    /// 1): how far in front of `p` the rest stands.
    fn at(&self, p: Vec3) -> Option<(Vec3, f32)> {
        let (mut facing, mut middle) = (Vec4::ZERO, Vec3::ZERO);
        for (cell, share) in Lie::near(p) {
            if let Some(sum) = self.cells.get(&cell) {
                facing += sum.0 * share;
                middle += sum.1 * share;
            }
        }
        let n = facing.truncate().try_normalize()?;
        let ahead = (middle / facing.w - p).dot(n);
        Some((n, (ahead / Lie::PITCH).clamp(-1., 1.)))
    }
}

// Interpolate the growth boundary over the welded surface.
// Box projection may split UVs again, but not the position or normal.
fn skin(
    src: &SplineMesh,
    out: &mut SplineMesh,
    colors: &mut Vec<f32>,
    seed: u32,
    fringe: f32,
    alone: bool,
    growth: impl Fn(Vec3, Vec3, f32) -> f32,
) -> Result<(), String> {
    let Surface {
        ids,
        mut points,
        mut normals,
        mut hollows,
    } = surface(src);
    let mut triangles: Vec<_> = src
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .map(|t| t.map(|i| ids[i as usize]))
        .map(|t| (t, flat(&points, t)))
        .collect();
    // What the rock does along each edge: the way it faces there and how
    // hollow it is. A level seam holds water; down an upright one it runs.
    let mut folds: BTreeMap<(usize, usize), (Vec3, f32)> = BTreeMap::new();
    let mut across = BTreeMap::new();
    for &([a, b, c], n) in &triangles {
        for (i, j, k) in [(a, b, c), (b, c, a), (c, a, b)] {
            let key = (i.min(j), i.max(j));
            let Some(m) = across.insert(key, n) else {
                continue;
            };
            let along = (points[j] - points[i]).normalize_or_zero();
            let arm = points[k] - points[i];
            let rise = arm.dot(m) / arm.reject_from(along).length().max(1e-6);
            let hollow = rise.clamp(-1., 1.) * (1. - 0.75 * along.y.abs());
            folds.insert(key, ((n + m).normalize_or(n), hollow));
        }
    }
    let lie = Lie::new(&points, &triangles, |p| growth(p, Vec3::Y, 1.) > -1.);
    // A seam still draws more moss than the face beside it, but by a share of
    // what the rock about them does.
    // Rock that lies `alone` has none beside it.
    let growth = |p: Vec3, n: Vec3, hollow: f32| match lie.at(p).filter(|_| !alone) {
        Some((wide, sheltered)) => growth(
            p,
            wide.lerp(n, 0.1).normalize_or(n),
            sheltered + 0.3 * (hollow - sheltered),
        ),
        None => growth(p, n, hollow),
    };
    let mut values: Vec<_> = (0..points.len())
        .map(|i| growth(points[i], normals[i], hollows[i]))
        .collect();
    // A block's face is one plane however large, so it is cut finer wherever
    // moss may stand. Neighbours share each edge's middle, and an edge is cut
    // for the wettest corner on either side. A triangle cut anywhere is cut
    // across its longest edge, and from there: so what is new is shorter than
    // that was, and the cutting comes to an end on the thinnest sliver.
    let key = |i: usize, j: usize| (i.min(j), i.max(j));
    // Where it thins out the pieces are short enough to follow it.
    let fringe = fringe.max(0.01);
    let fine = (0.9 * fringe).clamp(0.04, 0.12);
    loop {
        // The wettest and the driest corner beside each edge.
        let mut damp: BTreeMap<(usize, usize), (f32, f32)> = BTreeMap::new();
        for &([a, b, c], _) in &triangles {
            let wettest = values[a].max(values[b]).max(values[c]);
            let driest = values[a].min(values[b]).min(values[c]);
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let on = damp.entry(key(i, j)).or_insert((wettest, driest));
                *on = (on.0.max(wettest), on.1.min(driest));
            }
        }
        // Which corner each triangle's longest edge starts from. Ties go by
        // the edge, so neighbours agree.
        let longest: Vec<usize> = triangles
            .iter()
            .map(|&(t, _)| {
                let edge = |k: usize| {
                    let (i, j) = (t[k], t[(k + 1) % 3]);
                    (points[i].distance_squared(points[j]), key(i, j))
                };
                (1..3).fold(0, |k, l| {
                    let ((a, i), (b, j)) = (edge(k), edge(l));
                    if a.total_cmp(&b).then(i.cmp(&j)).is_lt() {
                        l
                    } else {
                        k
                    }
                })
            })
            .collect();
        let mut parted: BTreeSet<(usize, usize)> = damp
            .iter()
            .filter(|&(&(i, j), &(wettest, driest))| {
                let length = points[i].distance(points[j]);
                length > fine && wettest > -0.3 && driest < 0.3
                    || length > 0.12 && wettest > -0.2
                    || length > 0.25 && wettest > -0.75
            })
            .map(|(&edge, _)| edge)
            .collect();
        loop {
            let before = parted.len();
            for (&(t, _), &k) in triangles.iter().zip(&longest) {
                if (0..3).any(|k| parted.contains(&key(t[k], t[(k + 1) % 3]))) {
                    parted.insert(key(t[k], t[(k + 1) % 3]));
                }
            }
            if parted.len() == before {
                break;
            }
        }
        let mut mids = BTreeMap::new();
        let mut finer = Vec::with_capacity(triangles.len());
        for (&(t, n), &long) in triangles.iter().zip(&longest) {
            let mut cut = [None; 3];
            for k in 0..3 {
                let (i, j) = (t[k], t[(k + 1) % 3]);
                let key = key(i, j);
                if !parted.contains(&key) {
                    continue;
                }
                if points.len() >= LIMIT {
                    return Err("too many moss samples".into());
                }
                cut[k] = Some(*mids.entry(key).or_insert_with(|| {
                    let mid = points.len();
                    let (n, h) = match folds.get(&key).copied() {
                        Some(fold) => {
                            folds.insert((key.0, mid), fold);
                            folds.insert((key.1, mid), fold);
                            fold
                        }
                        None => (n, 0.),
                    };
                    let p = (points[key.0] + points[key.1]) * 0.5;
                    points.push(p);
                    normals.push(n);
                    hollows.push(h);
                    values.push(growth(p, n, h));
                    mid
                }));
            }
            // Four alike where every edge is cut, so none grows thinner. Else
            // from the longest edge's middle to the corner across from it, and
            // from there to the middle of the other edge that is cut.
            let [a, b, c] = std::array::from_fn(|k| t[(long + k) % 3]);
            let [ab, bc, ca] = std::array::from_fn(|k| cut[(long + k) % 3]);
            let Some(m) = ab else {
                finer.push((t, n));
                continue;
            };
            let parts = match (bc, ca) {
                (Some(bc), Some(ca)) => {
                    vec![[a, m, ca], [m, b, bc], [ca, bc, c], [m, bc, ca]]
                }
                (Some(bc), None) => vec![[a, m, c], [m, b, bc], [m, bc, c]],
                (None, Some(ca)) => vec![[a, m, ca], [m, c, ca], [m, b, c]],
                (None, None) => vec![[a, m, c], [m, b, c]],
            };
            finer.extend(parts.into_iter().map(|t| (t, n)));
        }
        triangles = finer;
        if mids.is_empty() {
            break;
        }
    }
    // Damp spreads a hand's width out of a seam and over an edge.
    for _ in 0..2 {
        let mut sums: Vec<_> = normals
            .iter()
            .zip(&hollows)
            .map(|(&n, &h)| (n.extend(h) * 0.1, 0.1))
            .collect();
        for &([a, b, c], _) in &triangles {
            for (i, j) in [(a, b), (b, c), (c, a)] {
                let w = (0.12 - points[i].distance(points[j])).max(0.);
                sums[i].0 += normals[j].extend(hollows[j]) * w;
                sums[j].0 += normals[i].extend(hollows[i]) * w;
                sums[i].1 += w;
                sums[j].1 += w;
            }
        }
        for (i, (sum, w)) in sums.into_iter().enumerate() {
            normals[i] = sum.truncate().normalize_or(normals[i]);
            hollows[i] = sum.w / w;
        }
    }
    for (i, v) in values.iter_mut().enumerate() {
        *v = growth(points[i], normals[i], hollows[i]);
    }
    // How far each place lies inside the outermost shoots (m): from the line
    // where damp meets need by how fast it changes there, so a mat thins out
    // over the same width whether its rock dries at once or little by little.
    // It is half open on that line.
    let mut steep = vec![(0f32, 0f32); points.len()];
    for &([a, b, c], _) in &triangles {
        let (e, f) = (points[b] - points[a], points[c] - points[a]);
        let (u, v) = (values[b] - values[a], values[c] - values[a]);
        let (ee, ef, ff) = (e.dot(e), e.dot(f), f.dot(f));
        let square = ee * ff - ef * ef;
        if square <= 1e-4 * ee * ff {
            continue;
        }
        let slope = ((ff * u * u - 2. * ef * u * v + ee * v * v) / square).sqrt();
        for i in [a, b, c] {
            steep[i].0 += slope * square.sqrt();
            steep[i].1 += square.sqrt();
        }
    }
    for (v, (slope, area)) in values.iter_mut().zip(steep) {
        // -1 is where none can stand.
        *v = if *v <= -1. {
            -0.35 * fringe
        } else {
            let slope = if area > 0. { slope / area } else { 4. };
            *v / slope.max(1e-3) + 0.35 * fringe
        };
    }
    let mut edges = BTreeMap::new();
    let first = out.positions.len() / 3;
    let start = out.indices.len();
    for ([a, b, c], _) in triangles {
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
                    // How far in from the last shoots, in fringes.
                    let inward = if u == v { values[u] / fringe } else { 0. };
                    let base = points[u].lerp(points[v], t);
                    // Sample in rock space so adjacent UV charts share a silhouette.
                    let tuft = perlin3(seed ^ 719, base.x * 7., base.y * 7., base.z * 7.);
                    let fuzz = perlin3(seed ^ 53, base.x * 24., base.y * 24., base.z * 24.);
                    let cushion = (0.036 + 0.014 * hollows[u] + 0.056 * tuft + 0.014 * fuzz)
                        .clamp(0.012, 0.071);
                    // The mat closes before it rises: what stands apart lies
                    // on the rock, with no rim to catch the light and no
                    // shadow under it.
                    let thickness = 0.0005 + cushion * smoothstep(0.5, 1.3, inward);
                    let p = base + n * thickness;
                    // Coverage only: what an alpha test of `MOSS_CUT` leaves of
                    // the moss map's shoots, whose heights lie 0.2 to 0.76,
                    // is `closed` of them, the tallest first.
                    // Drying follows the exposed shoot tips in the surface.
                    let closed = (inward / 0.7).min(1.);
                    let cover = if closed <= 0. || closed >= 1. {
                        closed
                    } else {
                        MOSS_CUT / (0.76 - 0.56 * closed)
                    };
                    colors.extend([0.92, 0.95, 0.93, cover]);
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
        }
        if len == 4 {
            out.indices.extend([polygon[0], polygon[2], polygon[3]]);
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
    Ok(())
}

/// The way a triangle faces.
fn flat(points: &[Vec3], [a, b, c]: [usize; 3]) -> Vec3 {
    (points[b] - points[a])
        .cross(points[c] - points[a])
        .normalize_or_zero()
}
