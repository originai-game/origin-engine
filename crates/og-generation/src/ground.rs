//! Soil relief and indexed ground details. The caller owns placement and samples
//! the final terrain, so a trail, an imported heightfield and a tiled world share the generators.
use og_api::wire::{self, GroundMesh, GroundReliefDesc, GroundSitesDesc};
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
    grass(wire::decode(desc, "desc")?)
}

pub(crate) fn grass(d: GroundSitesDesc) -> Result<GroundMesh, String> {
    sites(&d, 8192)?;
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
            let (mut u, mut h, mut v) = (
                x + dx * length * 0.03,
                y - length * 0.06,
                z + dz * length * 0.03,
            );
            // Bound the turn between chords even at the curling tip, where
            // the derivative of arc * t^1.45 reaches 1.45 * arc.
            let steps = (arc * 1.45 / 0.16).ceil().max(12.) as u32;
            let dt = 1. / steps as f32;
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
                let sheath = (t * 4.).min(1.);
                let w = width * (0.18 + 0.82 * ease(sheath)) * (1. - 0.98 * t * t);
                for edge in [-1_f32, 0., 1.] {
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
                    let l = tint * (0.17 + t) * if edge == 0. { 1.24 } else { 1. };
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
                        m.indices.extend([p - 4, p - 3, p, p - 4, p, p - 1]);
                    }
                }
            }
        }
    }
    Ok(m)
}

/// The one leaf or twig in `m`, as [`debris`] lays it out, on every few of its
/// vertices, and how far that strays from it as a share of its size: 16
/// triangles of a leaf, whose stalk goes, 24 of a twig.
pub(crate) fn coarse_debris(m: &GroundMesh, twig: bool) -> (GroundMesh, f32) {
    let mut out = GroundMesh::default();
    if m.positions.is_empty() {
        return (out, 0.);
    }
    let mut strip = |base: usize, wide: usize, down: &[usize], over: [usize; 3], closed: bool| {
        let first = (out.positions.len() / 3) as u32;
        let across = over.len() as u32;
        for (j, row) in down.iter().enumerate() {
            for (i, column) in over.into_iter().enumerate() {
                let k = base + row * wide + column;
                out.positions.extend(&m.positions[3 * k..3 * k + 3]);
                out.colors.extend(&m.colors[3 * k..3 * k + 3]);
                out.uvs.extend(&m.uvs[2 * k..2 * k + 2]);
                if j == 0 || i == 0 && !closed {
                    continue;
                }
                let i = i as u32;
                let row = first + j as u32 * across;
                // A tube's faces look out, a leaf's up.
                let (a, b) = if closed {
                    (row + (i + 1) % across, row + i)
                } else {
                    (row + i - 1, row + i)
                };
                out.indices
                    .extend([a - across, b - across, b, a - across, b, a]);
            }
        }
    };
    if twig {
        for fork in 0..2 {
            strip(fork * 72, 8, &[0, 4, 8], [0, 3, 6], true);
        }
        (out, 0.02)
    } else {
        strip(0, 9, &[0, 5, 10, 15, 20], [0, 4, 8], false);
        (out, 0.06)
    }
}

pub(crate) fn debris(d: GroundSitesDesc, twig: bool) -> Result<GroundMesh, String> {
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
        if !twig {
            for j in 0..=20 {
                let t = j as f32 / 20.;
                let u = t - 0.5;
                let w = width * (0.016 + 4. * t * (1. - t)).sqrt() * (1.28 - 0.64 * t);
                for i in 0..=8 {
                    let a = i as f32 * 0.25 - 1.;
                    let edge = if i == 0 || i == 8 {
                        rng.range_f32(0.77, 1.)
                    } else {
                        1.
                    };
                    let v = w * a * edge;
                    let rib = if i == 4 { 0.009 } else { 0. };
                    let h = 0.018 + curl * (u * u * 2. + a * a * 0.6) + bend * u * v * 3. + rib;
                    let k = (m.positions.len() / 3) as u32;
                    m.positions.extend(point(u, h, v + bend * u * u));
                    m.uvs.extend([0.5 + 0.49 * a, 1. - t]);
                    let decay = og_core::noise::perlin2(d.seed, a * 2.7, t * 6.4);
                    let l = tone
                        * edge
                        * (0.66 + rib * 51. + decay * 0.55 + rng.range_f32(0., 0.26)).max(0.16);
                    m.colors.extend([
                        (0.102 + 0.082 * d.dry) * l,
                        (0.054 + 0.031 * d.dry) * l,
                        0.027 * l,
                    ]);
                    if i > 0 && j > 0 {
                        m.indices.extend([k - 10, k - 9, k, k - 10, k, k - 1]);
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
