//! Soil relief and indexed ground details. The caller owns placement and samples
//! the final terrain, so a trail, an imported heightfield and a tiled world share the generators.
use og_api::wire::{self, GroundMesh, GroundReliefDesc, GroundSitesDesc};
use og_core::glam::{Vec2, Vec3};
use og_core::math::{exp, pow, sin_cos};
use og_core::rng::Rng;
use std::collections::BTreeMap;
use std::f32::consts::TAU;

fn ease(t: f32) -> f32 {
    t * t * (3. - 2. * t)
}

pub fn og_procgen_ground_relief(desc: Option<&[u8]>) -> Result<Vec<f32>, String> {
    let d: GroundReliefDesc = wire::decode(desc, "desc")?;
    let cols = d.columns as usize;
    let mut h = d.heights;
    if !(2..=4096).contains(&cols)
        || !(2..=4096).contains(&(h.len() / cols))
        || !h.len().is_multiple_of(cols)
        || !h.iter().all(|x| x.is_finite())
        || ![d.step, d.radius, d.depth, d.strength]
            .iter()
            .all(|v| v.is_finite() && *v >= 0.)
        || d.step == 0.
        || d.radius == 0.
    {
        return Err("groundRelief needs a finite 2..4096 grid, positive spacing and radius, nonnegative depth and strength".into());
    }
    if let Some(track) = &d.track {
        if track.len() != h.len() || !track.iter().all(|x| x.is_finite()) {
            return Err("track needs one finite distance per height".into());
        }
        for (y, x) in h.iter_mut().zip(track) {
            let distance = x / d.radius;
            *y -= d.depth * exp(-distance * distance);
        }
    }
    let mut rng = Rng::new(d.seed);
    for (size, amplitude) in [(0.8, 0.046), (0.25, 0.019), (0.1, 0.009), (0.05, 0.005)] {
        let step = ((size / d.step).round() as usize).clamp(1, 4096);
        let stride = cols / step + 2;
        let noise: Vec<_> = (0..stride * (h.len() / cols / step + 2))
            .map(|_| rng.range_f32(-amplitude, amplitude) * d.strength)
            .collect();
        for (i, y) in h.iter_mut().enumerate() {
            let (x, z) = (i % cols, i / cols);
            let j = z / step * stride + x / step;
            let (u, v) = (
                (x % step) as f32 / step as f32,
                (z % step) as f32 / step as f32,
            );
            let (u, v) = (ease(u), ease(v));
            let row = |k: usize| noise[k] * (1. - u) + noise[k + 1] * u;
            // Traffic compacts small clods, not the underlying landform.
            let loose = if size <= 0.1 && d.depth > 0. {
                d.track.as_ref().map_or(1., |track| {
                    let r = track[i] / d.radius;
                    1. - exp(-r * r) * (d.depth / size).min(1.)
                })
            } else {
                1.
            };
            *y += (row(j) * (1. - v) + row(j + stride) * v) * loose;
        }
    }
    if h.iter().any(|y| !y.is_finite()) {
        return Err("groundRelief overflow".into());
    }
    Ok(h)
}

fn sites(d: &GroundSitesDesc, limit: usize) -> Result<(), String> {
    if !(0. ..=1.).contains(&d.dry)
        || d.sites.is_empty()
        || d.sites.len() > 4 * limit
        || !d.sites.len().is_multiple_of(4)
        || d.sites
            .as_chunks::<4>()
            .0
            .iter()
            .any(|s| s[3] <= 0. || s.iter().any(|x| !x.is_finite() || x.abs() > 1e7))
    {
        return Err(format!(
            "expected 1..{limit} finite xyzw sites within 10^7 metres with positive size and dry in 0..1"
        ));
    }
    Ok(())
}

pub fn og_procgen_grass_tufts(desc: Option<&[u8]>) -> Result<GroundMesh, String> {
    grass(&wire::decode(desc, "desc")?, 0)
}

/// Tufts of eight folded blades. Coarser levels are flat ribbons along the
/// same blades, first in a few steps and then every other one, twice as wide.
pub(crate) fn grass(d: &GroundSitesDesc, level: usize) -> Result<GroundMesh, String> {
    sites(d, 8192)?;
    let edges: &[f32] = if level == 0 {
        &[-1., 0., 1.]
    } else {
        &[-1., 1.]
    };
    let mut rng = Rng::new(d.seed);
    let mut m = GroundMesh::default();
    for &[x, y, z, length] in d.sites.as_chunks::<4>().0 {
        let phase = rng.range_f32(0., TAU);
        let habit = sin_cos(phase).1;
        for b in 0..8 {
            let (dz, dx) = sin_cos(phase + 2.4 * b as f32 + rng.range_f32(0., 0.6));
            let dry = rng.range_f32(0., 1.) < d.dry;
            let arc = if dry { 1.7 } else { 0.35 } + rng.range_f32(0., 1.55);
            let twist = rng.range_f32(-1.35, 1.35);
            // A tuft shares a blade habit, while older outer leaves are
            // broader and start losing chlorophyll at the tip first.
            let age = b as f32 / 7.;
            let width = length * rng.range_f32(0.008, 0.015) * (0.85 + 0.3 * age + 0.22 * habit);
            let size = length * rng.range_f32(0.57, 1.12);
            let tint = rng.range_f32(0.58, 1.09);
            if level == 2 && b % 2 == 1 {
                continue;
            }
            let width = if level == 2 { 2. * width } else { width };
            let (mut u, mut h, mut v) = (
                x + dx * length * 0.03,
                y - length * 0.06,
                z + dz * length * 0.03,
            );
            // Bound the turn between chords even at the curling tip, where
            // the derivative of arc * t^1.45 reaches 1.45 * arc.
            let steps = (arc * 1.45 / 0.16).ceil().max(12.) as u32;
            let dt = 1. / steps as f32;
            let rows = [steps, 4, 2][level];
            let mut row = 0;
            for k in 0..=steps {
                let t = k as f32 / steps as f32;
                let (sin, cos) = sin_cos(arc * pow(t, 1.45));
                let (s, c) = sin_cos(twist * t);
                if k > 0 {
                    let (rise_out, rise_up) = sin_cos(arc * pow(t - 0.5 * dt, 1.45));
                    u += dx * size * rise_out * dt;
                    v += dz * size * rise_out * dt;
                    h += size * rise_up * dt;
                }
                if k * rows < row * steps {
                    continue;
                }
                row += 1;
                let sheath = (t * 4.).min(1.);
                let w = width * (0.18 + 0.82 * ease(sheath)) * (1. - 0.98 * t * t);
                for &edge in edges {
                    let p = (m.positions.len() / 3) as u32;
                    let fold = edge.abs() * w * (0.68 - 0.46 * t);
                    // Twist the entire folded section around the local tangent,
                    // not world up: a horizontal blade must not lose its width.
                    let across = edge * w * c + fold * s;
                    let down = fold * c - edge * w * s;
                    m.positions.extend([
                        u - dz * across + dx * down * cos,
                        h - down * sin,
                        v + dx * across + dz * down * cos,
                    ]);
                    m.uvs.extend([0.5 + edge * 0.5, 1. - t]);
                    let l = tint
                        * (0.17 + t)
                        * match (level, edge) {
                            (0, 0.) => 1.24,
                            (0, _) => 1.,
                            _ => 1.12,
                        };
                    let straw = if dry {
                        1.
                    } else {
                        ease(((t - 1.) * 5. + age * d.dry).max(0.))
                    };
                    let green = [0.041 + t * t * 0.096, 0.066 + 0.103 * t, 0.021];
                    for (a, b) in green.into_iter().zip([0.29, 0.178, 0.048]) {
                        m.colors.push(l * (a + (b - a) * straw));
                    }
                    if k > 0 && edge > -1. {
                        let n = edges.len() as u32;
                        m.indices.extend([p - n - 1, p - n, p, p - n - 1, p, p - 1]);
                    }
                }
            }
        }
    }
    Ok(m)
}

/// What a plant drops.
pub(crate) struct Shed {
    /// Half its leaf's width, a share of its length, at [`SHED_ROWS`] even
    /// steps from its stem; `None` for needles.
    pub margin: Option<Vec<f32>>,
    /// How far its leaves turn before they fall, and between what colours.
    pub turns: f32,
    pub autumn: [[f32; 3]; 2],
}

/// Steps along a [`Shed`] leaf: a lobe takes several.
pub(crate) const SHED_ROWS: usize = 40;

/// The rows and columns of cells a leaf is laid on.
fn leaf_cells(shed: bool) -> [usize; 2] {
    if shed { [SHED_ROWS, 4] } else { [20, 8] }
}

impl Shed {
    /// The colour of one leaf, `dry` of the way from its fall to brown.
    fn colour(&self, rng: &mut Rng, dry: f32) -> [f32; 3] {
        let (between, own) = (rng.range_f32(0., 1.), rng.range_f32(-0.3, 0.3));
        // Some of them sooner than others, none before it falls.
        let browned = dry + 2. * own * dry.min(1. - dry);
        let brown = 1. - self.turns * (1. - browned);
        // Dead needles stay paler and redder than a broad leaf.
        let dead = if self.margin.is_some() {
            [0.17, 0.081, 0.027]
        } else {
            [0.2, 0.098, 0.038]
        };
        std::array::from_fn(|k| {
            let [a, b] = self.autumn.map(|c| c[k]);
            let turned = a + (b - a) * between;
            turned + (dead[k] - turned) * brown
        })
    }
}

/// Needles lying anyhow, [`NEEDLES`] to a site within a length and a half of
/// it, those over 3 cm in pairs from one sheath. Only every `stride`th is
/// drawn, as many times as wide.
pub(crate) fn needles(
    d: &GroundSitesDesc,
    shed: &Shed,
    stride: usize,
) -> Result<GroundMesh, String> {
    const NEEDLES: usize = 36;
    sites(d, 8192)?;
    let mut rng = Rng::new(d.seed);
    let mut m = GroundMesh::default();
    let steps = if stride > 1 { 1 } else { 3 };
    for &[x, y, z, size] in d.sites.as_chunks::<4>().0 {
        // A needle is a millimetre or two across whatever its length.
        let half = 0.5 * (0.0016 / size).clamp(0.02, 0.1) * stride as f32;
        let paired = size > 0.03;
        let mut sheath = [0.; 4];
        for k in 0..NEEDLES {
            let around = rng.range_f32(0., TAU);
            let away = rng.range_f32(0., 1.).sqrt();
            let own = [
                around,
                away,
                rng.range_f32(0., TAU),
                rng.range_f32(0.01, 0.12),
            ];
            let spread = rng.range_f32(0.12, 0.6);
            let (bend, tilt) = (rng.range_f32(-0.12, 0.12), rng.range_f32(-0.06, 0.1));
            let long = rng.range_f32(0.75, 1.);
            let c = shed.colour(&mut rng, d.dry);
            let tone = rng.range_f32(0.55, 1.25);
            if paired && k % 2 == 1 {
                sheath[2] += spread;
            } else {
                sheath = own;
            }
            if k % stride != 0 {
                continue;
            }
            let (s, o) = sin_cos(sheath[0]);
            let (dz, dx) = sin_cos(sheath[2]);
            let first = (m.positions.len() / 3) as u32;
            for j in 0..=steps {
                let t = j as f32 / steps as f32;
                // From its middle, or the sheath a pair shares.
                let u = long * if paired { t } else { t - 0.5 };
                let side = bend * (t * t - t);
                let w = half * if j == steps && stride == 1 { 0.35 } else { 1. };
                for edge in [-1., 1.] {
                    let v = side + edge * w;
                    m.positions.extend([
                        x + size * (sheath[1] * o + u * dx - v * dz),
                        y + size * (sheath[3] + tilt * t).max(0.004),
                        z + size * (sheath[1] * s + u * dz + v * dx),
                    ]);
                    m.uvs.extend([0.5 + 0.5 * edge, 1. - t]);
                    m.colors.extend(c.map(|c| c * tone * (0.8 + 0.2 * t)));
                }
                if j > 0 {
                    let p = first + 2 * j as u32;
                    m.indices.extend([p - 2, p - 1, p + 1, p - 2, p + 1, p]);
                }
            }
        }
    }
    Ok(m)
}

/// How far [`needles`] of `size` stray when only every third and every ninth
/// is drawn: as far as the gaps they leave, or as half a ninth's width.
pub(crate) fn needles_stray(size: f32) -> [f32; 2] {
    [0.06 * size, (0.18 * size).max(0.0072)]
}

/// The one leaf or twig in `m`, as [`debris`] lays it out, on a few of its
/// vertices, then on fewer, and how far each strays from it in metres at its
/// `size`: a leaf without its stalk, on the rows that bound its lobes; a twig
/// on 24 triangles, then nothing.
pub(crate) fn coarse_debris(
    m: &GroundMesh,
    size: f32,
    twig: bool,
    shed: bool,
) -> [(GroundMesh, f32); 2] {
    if m.positions.is_empty() {
        return Default::default();
    }
    if !twig {
        let cells @ [_, columns] = leaf_cells(shed);
        let near = coarse_leaf(m, cells, &[0, columns / 2, columns], 10, 0.04 * size);
        let mut far = coarse_leaf(m, cells, &[0, columns], 3, 0.);
        far.1 = far.1.max(1.5 * near.1);
        return [near, far];
    }
    let mut out = GroundMesh::default();
    for fork in 0..2 {
        for (j, row) in [0, 4, 8].into_iter().enumerate() {
            for (i, column) in [0, 3, 6].into_iter().enumerate() {
                let k = copy_vertex(m, fork * 72 + row * 8 + column, &mut out);
                if j > 0 {
                    // Its faces look out.
                    let (a, b) = (k - i as u32 + (i as u32 + 1) % 3, k);
                    out.indices.extend([a - 3, b - 3, b, a - 3, b, a]);
                }
            }
        }
    }
    [(out, 0.02 * size), Default::default()]
}

/// Copies vertex `k` of `m` to the end of `out`, and says where it lies there.
fn copy_vertex(m: &GroundMesh, k: usize, out: &mut GroundMesh) -> u32 {
    out.positions.extend(&m.positions[3 * k..3 * k + 3]);
    out.colors.extend(&m.colors[3 * k..3 * k + 3]);
    out.uvs.extend(&m.uvs[2 * k..2 * k + 2]);
    (out.positions.len() / 3 - 1) as u32
}

/// The blade of `cells` rows and columns that `m` starts with, on its columns
/// `over` and on rows added where it strays most, until it strays less than
/// `within` or has `most` of them. It keeps the blade's area and mean colour.
fn coarse_leaf(
    m: &GroundMesh,
    [rows, columns]: [usize; 2],
    over: &[usize],
    most: usize,
    within: f32,
) -> (GroundMesh, f32) {
    let wide = columns + 1;
    let at = |row: usize, column: usize| {
        let k = 3 * (row * wide + column);
        Vec3::new(m.positions[k], m.positions[k + 1], m.positions[k + 2])
    };
    // A column's place on a row, its half of the blade `grown` as wide.
    let grown = |row: usize, column: usize, by: f32| {
        let middle = at(row, columns / 2);
        middle + (at(row, column) - middle) * by
    };
    let strays = |down: &[usize], by: f32| {
        let mut worst = (0f32, 0);
        for s in down.windows(2) {
            for row in s[0]..=s[1] {
                let t = (row - s[0]) as f32 / (s[1] - s[0]) as f32;
                for &c in over {
                    let on = grown(s[0], c, by).lerp(grown(s[1], c, by), t);
                    let off = on.distance(at(row, c));
                    if off > worst.0 {
                        worst = (off, row);
                    }
                }
            }
        }
        worst
    };
    let mut down = vec![0, rows];
    while down.len() <= most {
        let (off, row) = strays(&down, 1.);
        if off <= within || down.contains(&row) {
            break;
        }
        down.push(row);
        down.sort_unstable();
    }
    let area = |down: &[usize]| -> f32 {
        let across = |row| at(row, 0).distance(at(row, columns));
        down.windows(2)
            .map(|s| (across(s[0]) + across(s[1])) * (s[1] - s[0]) as f32)
            .sum()
    };
    let every: Vec<usize> = (0..=rows).collect();
    let by = area(&every) / area(&down);
    let mut out = GroundMesh::default();
    for (j, &row) in down.iter().enumerate() {
        for (i, &column) in over.iter().enumerate() {
            let k = copy_vertex(m, row * wide + column, &mut out);
            out.positions[3 * k as usize..].copy_from_slice(&grown(row, column, by).to_array());
            if j > 0 && i > 0 {
                let across = over.len() as u32;
                out.indices
                    .extend([k - across - 1, k - across, k, k - across - 1, k, k - 1]);
            }
        }
    }
    let mean = |colors: &[f32]| -> [f32; 3] {
        let of = colors.as_chunks::<3>().0;
        std::array::from_fn(|k| of.iter().map(|c| c[k]).sum::<f32>() / of.len() as f32)
    };
    let (whole, few) = (mean(&m.colors[..3 * (rows + 1) * wide]), mean(&out.colors));
    for c in out.colors.as_chunks_mut::<3>().0 {
        for k in 0..3 {
            c[k] *= whole[k] / few[k];
        }
    }
    let off = strays(&down, by).0;
    (out, off)
}

pub(crate) fn debris(
    d: GroundSitesDesc,
    twig: bool,
    shed: Option<&Shed>,
) -> Result<GroundMesh, String> {
    let margin = shed.and_then(|s| s.margin.as_deref());
    let [rows, columns] = leaf_cells(margin.is_some());
    sites(&d, 8192)?;
    let mut rng = Rng::new(d.seed);
    let mut m = GroundMesh::default();
    for &[x, y, z, size] in d.sites.as_chunks::<4>().0 {
        let (s, c) = sin_cos(rng.range_f32(0., TAU));
        let point = |u: f32, h: f32, v: f32| {
            [
                x + size * (u * c - v * s),
                y + size * h,
                z + size * (u * s + v * c),
            ]
        };
        let tone = rng.range_f32(0.54, 1.15) * (0.63 + 0.37 * d.dry);
        let bend = rng.range_f32(-0.19, 0.19);
        let width = rng.range_f32(0.12, 0.235);
        let curl = rng.range_f32(0.025, 0.12);
        let own = shed.map(|s| s.colour(&mut rng, d.dry));
        if !twig {
            for j in 0..=rows {
                let t = j as f32 / rows as f32;
                let u = t - 0.5;
                let w = match margin {
                    // Its blade shrinks a little as it dries, never to nothing.
                    Some(m) => (m[j] * (1. - curl)).max(0.008),
                    None => width * (0.016 + 4. * t * (1. - t)).sqrt() * (1.28 - 0.64 * t),
                };
                for i in 0..=columns {
                    let a = 2. * i as f32 / columns as f32 - 1.;
                    let edge = if i == 0 || i == columns {
                        rng.range_f32(if margin.is_some() { 0.93 } else { 0.77 }, 1.)
                    } else {
                        1.
                    };
                    let v = w * a * edge;
                    let rib = if 2 * i == columns { 0.009 } else { 0. };
                    let h = 0.018 + curl * (u * u * 2. + a * a * 0.6) + bend * u * v * 3. + rib;
                    let k = (m.positions.len() / 3) as u32;
                    m.positions.extend(point(u, h, v + bend * u * u));
                    m.uvs.extend([0.5 + 0.49 * a, 1. - t]);
                    let decay = og_core::noise::perlin2(d.seed, a * 2.7, t * 6.4);
                    let l = tone
                        * edge
                        * (0.66 + rib * 51. + decay * 0.55 + rng.range_f32(0., 0.26)).max(0.16);
                    let base = own.unwrap_or([0.102 + 0.082 * d.dry, 0.054 + 0.031 * d.dry, 0.027]);
                    m.colors.extend(base.map(|c| c * l));
                    if i > 0 && j > 0 {
                        let below = k - columns as u32 - 1;
                        m.indices.extend([below - 1, below, k, below - 1, k, k - 1]);
                    }
                }
            }
        }
        // The same tapered tube forms a leaf stalk or a branch with a lateral shoot.
        for fork in 0..=usize::from(twig) {
            let angle = if fork == 0 {
                0.
            } else {
                rng.range_f32(0.47, 1.25)
            };
            let (sin, cos) = sin_cos(angle);
            let (start, length, radius) = if !twig {
                (-0.66, 0.21, 0.009)
            } else if fork == 0 {
                (-0.5, 1., 0.026)
            } else {
                (0., 0.32, 0.014)
            };
            let base = (m.positions.len() / 3) as u32;
            for j in 0..=8 {
                let t = j as f32 / 8.;
                let u = start + length * t;
                let r = radius * (1. - 0.7 * t);
                let h = if twig {
                    0.022 + u * u * curl + 0.009 * sin_cos(13. * u).0
                } else {
                    0.018 + 0.5 * curl
                };
                for i in 0..8 {
                    let (a, b) = sin_cos(TAU * i as f32 / 8.);
                    let v = bend * u * u + r * b;
                    let k = (m.positions.len() / 3) as u32;
                    m.positions
                        .extend(point(u * cos - v * sin, h + r * a, u * sin + v * cos));
                    m.uvs.extend([i as f32 / 8., t]);
                    let l = tone * (0.78 + 0.22 * a) * rng.range_f32(0.74, 1.17);
                    m.colors.extend([0.125 * l, 0.063 * l, 0.029 * l]);
                    if j > 0 {
                        let next = if i == 7 { k - 7 } else { k + 1 };
                        m.indices.extend([k - 8, k, next, next, next - 8, k - 8]);
                    }
                }
            }
            for i in 1..7 {
                m.indices.extend([
                    base,
                    base + i,
                    base + i + 1,
                    base + 64,
                    base + 65 + i,
                    base + 64 + i,
                ]);
            }
        }
    }
    Ok(m)
}

pub fn og_procgen_gravel(desc: Option<&[u8]>) -> Result<GroundMesh, String> {
    gravel(wire::decode(desc, "desc")?, 0.)
}

// Abrade the closed fracture mesh with one Loop subdivision step. Shared
// edges have two opposite corners, each contributing an eighth of the new
// point. Use the same weights for colour and UV to keep the grain attached.
pub(crate) fn abrade(m: &mut GroundMesh) {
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

pub(crate) fn gravel(d: GroundSitesDesc, weathering: f32) -> Result<GroundMesh, String> {
    sites(&d, 65536)?;
    let mut rng = Rng::new(d.seed);
    let mut m = GroundMesh::default();
    for &[x, y, z, r] in d.sites.as_chunks::<4>().0 {
        let rock = rng.range_f32(0., 1.) >= d.dry;
        let tone = rng.range_f32(0., 1.);
        // A tint about one: the pigment is the material's, whose map this
        // multiplies.
        let shade = 0.95 + 0.4 * tone * tone;
        let depth = r * rng.range_f32(0.32, 0.78);
        let yaw = rng.range_f32(0., TAU);
        let (dz, dx) = sin_cos(yaw);
        let start = (m.positions.len() / 3) as u32;
        let aspect = rng.range_f32(0.48, 0.94);
        let tilt = rng.range_f32(-0.36, 0.36);
        // Its widest ring, a little over its middle, lies in the ground however
        // it tilts, or the stone would show a gap under its raised side.
        let buried = 0.12 + 1.16 * f32::abs(tilt) + rng.range_f32(0., 0.2);
        // Corresponding rings share their outline. Independently jittering
        // the latitude of every vertex can fold a shallow stone inside out.
        const SIDES: u32 = 8;
        let outline: [_; SIDES as usize] = std::array::from_fn(|k| {
            let (s, c) = sin_cos((k as f32 + rng.range_f32(-0.17, 0.17)) * TAU / SIDES as f32);
            let radius = rng.range_f32(0.8, 1.16);
            (c * radius, s * radius * aspect)
        });
        for (layer, (level, radius)) in [
            (-1., 0.37),
            (-0.45, 0.89),
            (0.12, 1.),
            (0.73, 0.76),
            (1., 0.32),
        ]
        .into_iter()
        .enumerate()
        {
            for (k, &(a, b)) in outline.iter().enumerate() {
                // Radially intersect the shell with oblique fracture planes.
                // Rays retain their cyclic order, so cuts cannot open seams.
                let cut = (0.54 + 0.26 * tone)
                    / (radius * a + 0.44 * level)
                        .max(-radius * b / aspect + 0.33 * level)
                        .max(0.81 * level - radius * a * 0.49)
                        .max(0.01);
                let scale = 1. - weathering * (1. - cut.min(1.));
                let u = r * (radius * a + 0.11 * level) * scale;
                let v = r * radius * b * scale;
                let exposure = (level - buried + tilt * radius * a) * scale;
                let h = depth * exposure;
                m.positions
                    .extend([x + u * dx - v * dz, y + h, z + u * dz + v * dx]);
                m.uvs
                    .extend([0.5 + 0.28 * dx + u * 4., 0.5 + 0.28 * dz + v * 4.]);
                let c = shade
                    * (0.6 + 0.4 * ease((exposure + 0.2).clamp(0., 1.)))
                    * rng.range_f32(0.78, 1.12);
                m.colors.extend(if rock {
                    [c * 1.03, c, c * 0.94]
                } else {
                    [c * 1.05, c * 0.82, c * 0.62]
                });
                let ring = start + layer as u32 * SIDES;
                let p = ring + k as u32;
                let q = ring + (k as u32 + 1) % SIDES;
                if layer > 0 {
                    m.indices.extend([p - SIDES, p, q, q, q - SIDES, p - SIDES]);
                }
                if k > 0 && k + 1 < SIDES as usize {
                    if layer == 0 {
                        m.indices.extend([ring, p, q]);
                    }
                    if layer == 4 {
                        m.indices.extend([ring, q, p]);
                    }
                }
            }
        }
    }
    Ok(m)
}

/// Blocks of bedded rock, one per site: a flat slab whose outline a pair of
/// joints and a few breaks have cut, a worn arris round its top and bottom.
/// Its faces share no vertices, so each is lit flat.
pub(crate) fn slabs(
    d: GroundSitesDesc,
    thickness: f32,
    aspect: f32,
    broken: f32,
    age: f32,
) -> Result<GroundMesh, String> {
    sites(&d, 65536)?;
    if !(0.05..=1.).contains(&thickness) {
        return Err("a slab's thickness goes from 0.05 to 1".into());
    }
    if !(0.1..=1.).contains(&aspect) || !(0. ..=1.).contains(&broken) || !(0. ..=1.).contains(&age)
    {
        return Err("a slab's aspect goes from 0.1 to 1, broken and age from 0 to 1".into());
    }
    let mut rng = Rng::new(d.seed);
    let mut m = GroundMesh {
        joins: true,
        ..Default::default()
    };
    for &[x, y, z, r] in d.sites.as_chunks::<4>().0 {
        let tone = 0.82 + 0.36 * rng.range_f32(0., 1.);
        let aspect = (aspect * rng.range_f32(0.69, 1.31)).min(1.);
        let skew = rng.range_f32(-0.35, 0.35);
        let mut outline: Vec<Vec2> = [[-1., -1.], [1., -1.], [1., 1.], [-1., 1.]]
            .map(|[a, b]: [f32; 2]| r * Vec2::new(0.8 * (a + skew * b), 0.8 * b * aspect))
            .to_vec();
        // A corner takes up to half of each side with it.
        for _ in 0..(4. * broken + rng.range_f32(0., 1.)) as usize {
            let k = (rng.range_f32(0., 1.) * outline.len() as f32) as usize % outline.len();
            let n = outline.len();
            let (before, at, after) = (outline[(k + n - 1) % n], outline[k], outline[(k + 1) % n]);
            let cut = [
                at.lerp(before, rng.range_f32(0.12, 0.5)),
                at.lerp(after, rng.range_f32(0.12, 0.5)),
            ];
            outline.splice(k..=k, cut);
        }
        let n = outline.len();
        let half = r * thickness * rng.range_f32(0.75, 1.25);
        // Joints stand nearly square to the bed; it parts a little out of level.
        let lean = Vec2::new(rng.range_f32(-0.22, 0.22), rng.range_f32(-0.22, 0.22));
        let slope = Vec2::new(rng.range_f32(-0.12, 0.12), rng.range_f32(-0.12, 0.12));
        let arris = (0.16 * half).min(0.05 * r);
        let middle = outline.iter().sum::<Vec2>() / n as f32;
        // From the bed below up: its floor, the two edges of its sides, its top.
        let rings = [(-1., true), (-1., false), (1., false), (1., true)].map(|(up, inset)| {
            let inner = if inset { arris } else { 0. };
            let height = up * (half - if inset { 0. } else { arris });
            (outline.iter())
                .map(|&q| {
                    let q = q - (q - middle).normalize_or_zero() * inner;
                    let p = q + lean * height;
                    Vec3::new(p.x, height + up.max(0.) * q.dot(slope), p.y)
                })
                .collect::<Vec<_>>()
        });
        let (dz, dx) = sin_cos(rng.range_f32(0., TAU));
        let mut face = |corners: &[Vec3]| {
            let normal = (corners[1] - corners[0]).cross(corners[2] - corners[0]);
            let first = (m.positions.len() / 3) as u32;
            let fresh = rng.range_f32(0., 1.);
            let shade = tone * (0.9 + 0.18 * fresh);
            // A break lays open pale rock; lichen, dust and iron darken it.
            let old = (age + 0.5 * (0.5 - fresh)).clamp(0., 1.);
            let color = Vec3::new(1.36, 1.28, 1.16).lerp(Vec3::new(0.64, 0.67, 0.67), old) * shade;
            for &p in corners {
                m.positions
                    .extend([x + p.x * dx - p.z * dz, y + p.y, z + p.x * dz + p.z * dx]);
                m.colors.extend(color.to_array());
                m.uvs.extend(og_shape::boolean::fracture::box_uv(
                    p.as_dvec3(),
                    normal.as_dvec3(),
                    2.,
                ));
            }
            for k in 2..corners.len() as u32 {
                m.indices.extend([first, first + k - 1, first + k]);
            }
        };
        for (low, high) in [(0, 1), (1, 2), (2, 3)] {
            for k in 0..n {
                let l = (k + 1) % n;
                face(&[rings[low][k], rings[high][k], rings[high][l], rings[low][l]]);
            }
        }
        face(&rings[0]);
        let top: Vec<_> = rings[3].iter().rev().copied().collect();
        face(&top);
    }
    Ok(m)
}

/// Tufts of moss: shoots leaning out of one foot, each a solid three-sided
/// spindle, dark where they crowd and pale at the tip. Coarser levels stand
/// fewer, stouter ones over as much ground.
pub(crate) fn shoots(d: &GroundSitesDesc, level: usize) -> Result<GroundMesh, String> {
    sites(d, 8192)?;
    let count = [20, 8, 2][level];
    let stout = [1., 1.6, 3.2][level];
    let mut rng = Rng::new(d.seed);
    let mut m = GroundMesh::default();
    for &[x, y, z, size] in d.sites.as_chunks::<4>().0 {
        for k in 0..count {
            // Spread evenly over a disc, leaning further the further out.
            let out = ((k as f32 + 0.5) / count as f32).sqrt();
            let (dz, dx) = sin_cos(2.4 * k as f32 + rng.range_f32(0., 0.8));
            let foot = Vec3::new(dx, 0., dz) * (0.75 * size * out);
            let lean = Vec3::new(dx, 0., dz) * (0.5 * out)
                + Vec3::new(rng.range_f32(-0.2, 0.2), 0., rng.range_f32(-0.2, 0.2));
            let up = (Vec3::Y + lean).normalize();
            let length = size * rng.range_f32(0.7, 1.) * (1. - 0.25 * out);
            let across = up.any_orthonormal_vector();
            let along = up.cross(across);
            let girth = 0.095 * size * stout;
            let tone = rng.range_f32(0.75, 1.2);
            let first = (m.positions.len() / 3) as u32;
            // Its foot, its widest whorl of leaves and its tip.
            let rings: &[(f32, f32)] = if level == 0 {
                &[(-0.15, 0.35), (0.45, 1.)]
            } else {
                &[(-0.15, 1.)]
            };
            let shade = |t: f32| [0.4 + 0.95 * t, 0.42 + 0.83 * t, 0.42 + 0.4 * t];
            let turn = rng.range_f32(0., TAU);
            for &(t, wide) in rings {
                for side in 0..3 {
                    let (s, c) = sin_cos(turn + side as f32 * TAU / 3.);
                    let p = foot + up * (t * length) + (across * c + along * s) * (girth * wide);
                    m.positions.extend([x + p.x, y + p.y, z + p.z]);
                    m.colors.extend(shade(t.max(0.)).map(|c| c * tone));
                    m.uvs.extend([side as f32 / 3., 1. - t.max(0.)]);
                }
            }
            let tip = foot + up * length;
            m.positions.extend([x + tip.x, y + tip.y, z + tip.z]);
            m.colors.extend(shade(1.).map(|c| c * tone));
            m.uvs.extend([0.5, 0.]);
            let last = 3 * (rings.len() as u32 - 1);
            for side in 0..3 {
                let next = (side + 1) % 3;
                for ring in (0..last).step_by(3) {
                    let [a, b] = [side, next].map(|s| first + ring + s);
                    m.indices.extend([a, b, a + 3, b, b + 3, a + 3]);
                }
                m.indices
                    .extend([first + last + side, first + last + next, first + last + 3]);
            }
        }
    }
    Ok(m)
}
