//! A creature's paint: its tones, marks, scales, feather vanes and eye rings
//! as images over each part's uvs. What is painted is asked where a texel
//! lies on its limb, never where it lies in the image, so nothing shows at a
//! chart's cut or where one limb runs into another.

use super::blade::Laid;
use super::body::{Blob, STEPS, Strand};
use super::desc::{Creature, Look, Mark, Scales, Tone};
use super::field::{Field, Tiles, blob};
use super::skin::{near, unroll};
use super::{Maps, Part};
use glam::{DVec2, DVec3};
use og_core::color::linear_to_srgb8;
use og_core::hash::{mix64, unit24_of64};
use og_core::math::double::{acos, atan2, cos, exp, sin, tan};
use og_core::noise::perlin3;
use std::ops::RangeInclusive;

const PI: f64 = core::f64::consts::PI;
/// How far past its triangles a chart is painted (texels).
const MARGIN: f64 = 6.0;
/// The steps round half a section its girth is measured in.
const ROUND: usize = 32;
/// What is not painted.
const BARE: Look = Look {
    color: DVec3::ONE,
    roughness: 0.5,
    metalness: 0.0,
    opacity: 1.0,
};

fn ease(a: f64, b: f64, x: f64) -> f64 {
    let t = if b > a {
        ((x - a) / (b - a)).clamp(0.0, 1.0)
    } else {
        f64::from(u8::from(x >= a))
    };
    t * t * (3.0 - 2.0 * t)
}

impl Look {
    fn mix(self, o: Look, t: f64) -> Look {
        Look {
            color: self.color.lerp(o.color, t),
            roughness: self.roughness + (o.roughness - self.roughness) * t,
            metalness: self.metalness + (o.metalness - self.metalness) * t,
            opacity: self.opacity + (o.opacity - self.opacity) * t,
        }
    }
}

/// A random stream's `n`th number for one cell of a pattern (0..1).
fn chance(seed: u64, i: i64, j: i64, n: u64) -> f64 {
    let h = mix64(mix64(seed ^ (i as u64)) ^ (j as u64).rotate_left(29) ^ (n << 57));
    f64::from(unit24_of64(h))
}

/// The tone at a place: eased round the keys at each `at`, then between them.
fn tone(tones: &[Tone], at: f64, around: f64) -> Look {
    if tones.is_empty() {
        return BARE;
    }
    let round = |ring: &[Tone]| {
        let k = ring.partition_point(|t| t.around <= around);
        if k == 0 || k == ring.len() {
            return ring[k.min(ring.len() - 1)].look;
        }
        let (a, b) = (&ring[k - 1], &ring[k]);
        a.look.mix(b.look, ease(a.around, b.around, around))
    };
    let mut last: Option<(f64, Look)> = None;
    for ring in tones.chunk_by(|a, b| a.at == b.at) {
        let here = (ring[0].at, round(ring));
        if ring[0].at >= at {
            return last.map_or(here.1, |l| l.1.mix(here.1, ease(l.0, here.0, at)));
        }
        last = Some(here);
    }
    last.map_or(BARE, |l| l.1)
}

/// A place on a limb or a row, for a pattern.
#[derive(Clone, Copy, Debug)]
struct Spot {
    at: f64,
    /// Metres along; metres round from the back, below 0 on the right; and
    /// how far that is to the belly.
    along: f64,
    round: f64,
    half: f64,
    /// Where at rest, for noise.
    rest: DVec3,
}

/// Where a pattern lies: metres along, and round from the back.
#[derive(Clone, Copy, Debug)]
struct Range {
    from: DVec2,
    to: DVec2,
    /// Whether it runs on over the limb's rounded root and tip.
    open: [bool; 2],
}

impl Range {
    /// How much of what is `near` its edges is left at `p`: all of it inside,
    /// none past them. An edge at the back or the belly has no other side.
    fn fade(&self, p: DVec2, near: DVec2, half: f64) -> f64 {
        let side = |open: bool, d: f64, near: f64| if open { 1.0 } else { ease(0.0, near, d) };
        side(self.open[0], p.x - self.from.x, near.x)
            * side(self.open[1], self.to.x - p.x, near.x)
            * side(self.from.y <= 0.0, p.y - self.from.y, near.y)
            * side(self.to.y >= half - 1e-9, self.to.y - p.y, near.y)
    }

    /// Whether one whose middle is `p` belongs to it, along and round.
    fn holds(&self, p: DVec2) -> [bool; 2] {
        [
            (self.open[0] || p.x >= self.from.x) && (self.open[1] || p.x <= self.to.x),
            (self.from.y..=self.to.y).contains(&p.y),
        ]
    }
}

/// Lays a pattern over `look`, whole wherever its middle is in `range`; the
/// height it adds.
fn mark(m: &Mark, seed: u64, s: &Spot, range: &Range, look: &mut Look) -> f64 {
    let middle = (range.from + range.to) * 0.5;
    // Asked of both sides: one over the back or the belly is whole.
    let mut nearest = f64::INFINITY;
    for (side, round) in [
        (0, s.round),
        (1, -s.round),
        (0, s.round - 2.0 * s.half),
        (0, s.round + 2.0 * s.half),
        (1, -s.round - 2.0 * s.half),
        (1, -s.round + 2.0 * s.half),
    ] {
        let reach = m.size.y * (1.0 + m.stray) * (1.0 + m.ring + m.ragged);
        if round < -reach || round > s.half + reach {
            continue;
        }
        // The places near enough to show here: an axis without a spacing has
        // one, in the middle.
        let near = |v: f64, size: f64, spacing: f64, step: f64| {
            if spacing <= 0.0 {
                return 0..=0;
            }
            let wide = size * (1.0 + 0.5 * m.stray) * (1.0 + m.ring + m.ragged) / spacing;
            let (v, wide) = (v / spacing - step, wide + 0.5 * m.stray);
            (v - wide).ceil() as i64..=(v + wide).floor() as i64
        };
        for j in near(round, m.size.y, m.spacing.y, 0.5) {
            // Every other row starts half a step on.
            let step = 0.5 * (j.rem_euclid(2) as f64) + 0.25;
            for i in near(s.along, m.size.x, m.spacing.x, step) {
                let key = seed ^ (side << 40);
                let r = |n| chance(key, i, j, n);
                let stray = DVec2::new(r(1) - 0.5, r(2) - 0.5) * m.stray;
                let place = |cell: i64, step: f64, middle: f64, spacing: f64| {
                    if spacing > 0.0 {
                        (cell as f64 + step) * spacing
                    } else {
                        middle
                    }
                };
                let at = DVec2::new(
                    place(i, step + stray.x, middle.x, m.spacing.x),
                    place(j, 0.5 + stray.y, middle.y, m.spacing.y),
                );
                let [along, about] = range.holds(at);
                if (m.spacing.x > 0.0 && !along) || (m.spacing.y > 0.0 && !about) || r(0) >= m.fill
                {
                    continue;
                }
                let size = m.size * (1.0 + m.stray * (r(3) - 0.5));
                let d = ((DVec2::new(s.along, round) - at) / size).length();
                nearest = nearest.min(d);
            }
        }
        // A blade has no other side.
        if s.half.is_infinite() {
            break;
        }
    }
    // The noise reaches three halves of its share.
    if nearest > 1.0 + m.ring.max(0.3 * m.soft) + 1.5 * m.ragged {
        return 0.0;
    }
    let wobble = if m.ragged > 0.0 {
        let f = 1.3 / m.size.min_element();
        let p = (s.rest * f).as_vec3();
        let k = seed as u32;
        let n =
            perlin3(k, p.x, p.y, p.z) + 0.5 * perlin3(k ^ 0x9e37, 2.1 * p.x, 2.1 * p.y, 2.1 * p.z);
        m.ragged * f64::from(n)
    } else {
        0.0
    };
    let d = nearest + wobble;
    let cover = m.look.opacity * (1.0 - ease(1.0 - m.soft, 1.0 + 0.3 * m.soft, d));
    if m.ring > 0.0 {
        let halo = m.look.opacity * (1.0 - ease(1.0 + 0.6 * m.ring, 1.0 + m.ring, d));
        look.color = look.color.lerp(m.halo, halo);
    }
    let own = Look {
        opacity: look.opacity,
        ..m.look
    };
    *look = look.mix(own, cover);
    m.relief * (1.0 - ease(0.2, 1.0, d))
}

/// Lays scales over `look`; the height they add. `row` counts rows along.
fn scale(m: &Scales, seed: u64, s: &Spot, row: f64, look: &mut Look) -> f64 {
    // How far a scale's free edge runs past the middle of its row, and how
    // wide the round of it is, in rows and scales.
    const REACH: f64 = 1.5;
    const WIDE: f64 = 0.62;
    const BARBS: f64 = 13.0;
    let across = (0.5 + 0.5 * s.round / s.half) * f64::from(m.rows);
    let from = row.floor() as i64 - 2;
    for j in from..from + 5 {
        let half = 0.5 * j.rem_euclid(2) as f64;
        let i = (across - half).round();
        let d = (across - half - i) / WIDE;
        let own = |n| chance(seed, (i as i64).rem_euclid(m.rows.into()), j, n) - 0.5;
        // Its barbs lean out from its middle to its edge.
        let out = (row - j as f64) / (REACH + 0.5);
        let x = (d / (0.55 + 0.45 * out.clamp(0.0, 1.0)) + 1.0) * BARBS;
        let (k, t) = (x.floor(), x - x.floor());
        let barb = |k: f64| own(16 + k.rem_euclid(3.0 * BARBS) as u64);
        let barb = barb(k) + (barb(k + 1.0) - barb(k)) * ease(0.0, 1.0, t);
        let edge = j as f64 + REACH * (1.0 - d * d).max(0.0).sqrt() + 0.9 * m.fray * barb;
        let under = edge - row;
        if under <= 0.0 {
            continue;
        }
        let rim = m.rim * exp(-under / 0.16);
        look.color *= (1.0 + 0.5 * m.glint * own(1)) * (1.0 - 0.8 * rim);
        look.color *= 1.0 + 0.5 * m.fray * barb;
        look.color = look.color.clamp(DVec3::ZERO, DVec3::ONE);
        look.metalness = (look.metalness * (1.0 + m.glint * own(2)) * (1.0 - rim)).clamp(0.0, 1.0);
        look.roughness = (look.roughness * (1.0 + 0.6 * m.glint * own(3))).clamp(0.04, 1.0);
        // It lifts to its free edge, a little domed, each at its own tilt.
        let lift = 1.0 - (under / (REACH + 0.5)).min(1.0);
        let tilt = m.glint * own(4) * (d * 0.8);
        return m.relief * (lift + tilt - 0.25 * d * d + 0.5 * m.fray * barb);
    }
    0.0
}

/// A strand's sections measured round: how far each angle from the back is.
struct Girth {
    /// Per ring, metres at each of `ROUND` steps from back to belly.
    round: Vec<[f64; ROUND + 1]>,
    /// Per ring, for each of its limb's scales, the rows so far.
    rows: Vec<Vec<f64>>,
}

impl Girth {
    fn of(s: &Strand, scales: &[Scales]) -> Girth {
        let round: Vec<[f64; ROUND + 1]> = s
            .rings
            .iter()
            .map(|r| {
                let at = |k: usize| {
                    let a = PI * k as f64 / ROUND as f64;
                    DVec2::new(r.width * sin(a), r.height * cos(a))
                };
                let mut out = [0.0; ROUND + 1];
                for k in 1..=ROUND {
                    out[k] = out[k - 1] + (at(k) - at(k - 1)).length();
                }
                out
            })
            .collect();
        let rows = scales
            .iter()
            .map(|m| {
                let long = |k: usize| 2.0 * round[k][ROUND] / f64::from(m.rows) * m.aspect;
                let mut out = vec![0.0];
                for k in 1..s.rings.len() {
                    let step = s.rings[k].arc - s.rings[k - 1].arc;
                    out.push(out[k - 1] + step * 2.0 / (long(k) + long(k - 1)));
                }
                out
            })
            .collect();
        Girth { round, rows }
    }

    /// Metres from the back to `around` and to the belly, `at` bones along.
    fn measure(&self, at: f64, around: f64) -> (f64, f64) {
        let x = (at * STEPS as f64).clamp(0.0, (self.round.len() - 1) as f64);
        let k = (x as usize).min(self.round.len() - 2);
        let y = (around / PI).clamp(0.0, 1.0) * ROUND as f64;
        let j = (y as usize).min(ROUND - 1);
        let (t, u) = (x - k as f64, y - j as f64);
        let on = |k: usize| self.round[k][j] + (self.round[k][j + 1] - self.round[k][j]) * u;
        let all = |k: usize| self.round[k][ROUND];
        (
            on(k) + (on(k + 1) - on(k)) * t,
            all(k) + (all(k + 1) - all(k)) * t,
        )
    }

    /// Rows of its limb's `m`th scales up to `at`.
    fn row(&self, m: usize, at: f64) -> f64 {
        let rows = &self.rows[m];
        let x = (at * STEPS as f64).clamp(0.0, (rows.len() - 1) as f64);
        let k = (x as usize).min(rows.len() - 2);
        rows[k] + (rows[k + 1] - rows[k]) * (x - k as f64)
    }
}

/// Images being painted.
struct Canvas {
    side: usize,
    look: Vec<Look>,
    /// Metres off the skin, and whether it is painted.
    height: Vec<f64>,
    done: Vec<bool>,
}

impl Canvas {
    fn new(side: u32) -> Canvas {
        let side = side as usize;
        Canvas {
            side,
            look: vec![BARE; side * side],
            height: vec![0.0; side * side],
            done: vec![false; side * side],
        }
    }

    /// `texel` is how far one reaches across and down there (m).
    fn finish(mut self, texel: impl Fn(usize, usize) -> DVec2) -> Maps {
        let n = self.side;
        // What no triangle reads takes the mean, for the smaller mips.
        let painted = self.done.iter().filter(|d| **d).count().max(1) as f64;
        let sum = |f: &dyn Fn(&Look) -> f64| {
            let all = self.look.iter().zip(&self.done);
            all.filter(|p| *p.1).map(|p| f(p.0)).sum::<f64>() / painted
        };
        let mean = Look {
            color: DVec3::new(
                sum(&|l| l.color.x),
                sum(&|l| l.color.y),
                sum(&|l| l.color.z),
            ),
            roughness: sum(&|l| l.roughness),
            metalness: sum(&|l| l.metalness),
            opacity: 1.0,
        };
        for (l, done) in self.look.iter_mut().zip(&self.done) {
            if !done {
                *l = mean;
            }
        }
        let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut maps = Maps {
            side: n as u32,
            color: Vec::with_capacity(4 * n * n),
            normal: Vec::with_capacity(4 * n * n),
            orm: Vec::with_capacity(4 * n * n),
        };
        for y in 0..n {
            for x in 0..n {
                let k = y * n + x;
                let l = &self.look[k];
                let c = l.color.to_array().map(|v| linear_to_srgb8(v as f32));
                maps.color.extend([c[0], c[1], c[2], byte(l.opacity)]);
                maps.orm
                    .extend([255, byte(l.roughness), byte(l.metalness), 255]);
                // Across the painted neighbours, over what a texel spans.
                let slope = |back: Option<usize>, on: Option<usize>| {
                    let at = |i: Option<usize>| i.filter(|&i| self.done[i]).unwrap_or(k);
                    let (a, b) = (at(back), at(on));
                    let steps = usize::from(a != k) + usize::from(b != k);
                    (self.height[b] - self.height[a]) / steps.max(1) as f64
                };
                let u = slope((x > 0).then(|| k - 1), (x + 1 < n).then_some(k + 1));
                let v = slope(k.checked_sub(n), (y + 1 < n).then_some(k + n));
                let size = texel(x, y);
                let normal = DVec3::new(-u / size.x, v / size.y, 1.0).normalize();
                let c = normal.to_array().map(|v| byte(0.5 + 0.5 * v));
                maps.normal.extend([c[0], c[1], c[2], 255]);
            }
        }
        maps
    }
}

/// Where a vertex falls on one limb.
#[derive(Clone, Copy)]
struct Place {
    strand: usize,
    share: f64,
    at: f64,
    along: f64,
    /// Round it from its back, its section's own angle (radians).
    around: f64,
}

/// A triangle's corners on an image `n` texels a side.
fn corners(part: &Part, t: [usize; 3], n: usize) -> [DVec2; 3] {
    t.map(|i| DVec2::from(part.mesh.uvs[i].map(f64::from)) * n as f64)
}

/// The texels a triangle and its margin may cover, across and down.
fn reach(uv: [DVec2; 3], n: usize) -> (RangeInclusive<usize>, RangeInclusive<usize>) {
    let low = uv[0].min(uv[1]).min(uv[2]) - DVec2::splat(MARGIN);
    let high = uv[0].max(uv[1]).max(uv[2]) + DVec2::splat(MARGIN);
    let clamp = |v: f64| v.clamp(0.0, n as f64 - 1.0) as usize;
    (clamp(low.x)..=clamp(high.x), clamp(low.y)..=clamp(high.y))
}

/// Each corner's share of a texel's middle; one below 0 is past the side
/// across from it.
fn shares(uv: [DVec2; 3], x: usize, y: usize) -> [f64; 3] {
    let p = DVec2::new(x as f64 + 0.5, y as f64 + 0.5);
    let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
    [
        (uv[1] - p).perp_dot(uv[2] - p) / area,
        (uv[2] - p).perp_dot(uv[0] - p) / area,
        (uv[0] - p).perp_dot(uv[1] - p) / area,
    ]
}

/// The triangle each texel is painted from: the one it is in, or the nearest
/// within `MARGIN` texels.
fn owners(part: &Part, n: usize) -> Vec<u32> {
    let mut best = vec![(MARGIN as f32, u32::MAX); n * n];
    for (i, t) in part.mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let uv = corners(part, t.map(|i| i as usize), n);
        let area = (uv[1] - uv[0]).perp_dot(uv[2] - uv[0]);
        if area.abs() < 1e-9 {
            continue;
        }
        // From a share to texels off that side.
        let tall: [f64; 3] =
            core::array::from_fn(|k| area.abs() / (uv[(k + 2) % 3] - uv[(k + 1) % 3]).length());
        let (across, down) = reach(uv, n);
        for y in down {
            for x in across.clone() {
                let w = shares(uv, x, y);
                let out = (0..3).map(|k| -w[k] * tall[k]).fold(0.0, f64::max) as f32;
                let to = &mut best[y * n + x];
                if out < to.0 {
                    *to = (out, i as u32);
                }
            }
        }
    }
    best.into_iter().map(|b| b.1).collect()
}

/// Paints a part of flesh, if it is asked to have any.
pub(super) fn flesh(c: &Creature, field: &Field<'_>, part: &Part, cell: f64) -> Option<Maps> {
    if c.texels == 0 {
        return None;
    }
    let limb = |s: &Strand| &c.limbs[s.limb];
    let ringed = |b: &&Blob| !b.mass.rings.is_empty();
    let painted = field.strands.iter().any(|s| {
        let l = limb(s);
        !(l.tones.is_empty() && l.marks.is_empty() && l.scales.is_empty())
    });
    if !painted && !field.loose.iter().any(|b| ringed(b)) {
        return None;
    }
    // Eyeballs need fewer than a body.
    let own = !field.strands.is_empty();
    let mut canvas = Canvas::new(if own {
        c.texels
    } else {
        (c.texels / 4).max(32)
    });
    let points: Vec<DVec3> = part
        .mesh
        .positions
        .iter()
        .map(|p| DVec3::from(p.map(f64::from)))
        .collect();
    let girths: Vec<Girth> = field
        .strands
        .iter()
        .map(|s| Girth::of(s, &limb(s).scales))
        .collect();
    let places: Vec<Vec<Place>> = if own {
        let tiles = Tiles::of(field, &points, 8.0 * cell, field.band);
        let place = |p: &DVec3| {
            near(tiles.at(*p), *p, cell)
                .into_iter()
                .map(|n| {
                    let s = field.strands[n.strand];
                    let (_, _, along) = unroll(&n.hit, s.rings[s.rings.len() - 1].arc);
                    let r = &n.hit.ring;
                    Place {
                        strand: n.strand,
                        share: n.share,
                        at: n.hit.at,
                        along,
                        around: atan2(n.hit.across / r.width, n.hit.through / r.height),
                    }
                })
                .collect()
        };
        points.iter().map(place).collect()
    } else {
        Vec::new()
    };
    let inner: Vec<&Blob> = (field.hollows.iter().copied())
        .filter(|b| ringed(b))
        .collect();
    let n = canvas.side;
    let owner = owners(part, n);
    let key = |s: usize, k: usize, salt: u64| {
        let limb = field.strands[s].limb as u64;
        mix64(u64::from(c.seed) ^ (limb << 32) ^ ((k as u64) << 16) ^ salt)
    };
    for (i, t) in part.mesh.indices.as_chunks::<3>().0.iter().enumerate() {
        let t = t.map(|i| i as usize);
        let uv = corners(part, t, n);
        // Each limb any corner is on, unwrapped round the first.
        let mut limbs: Vec<[Place; 3]> = Vec::new();
        if own {
            for p in t.iter().flat_map(|&i| &places[i]) {
                if limbs.iter().any(|l| l[0].strand == p.strand) {
                    continue;
                }
                let corner = t.map(|i| {
                    let q = places[i].iter().find(|q| q.strand == p.strand);
                    let mut q = q.map_or(Place { share: 0.0, ..*p }, |q| *q);
                    q.around -= 2.0 * PI * ((q.around - p.around) / (2.0 * PI)).round();
                    q
                });
                limbs.push(corner);
            }
        }
        let (across, down) = reach(uv, n);
        for y in down {
            for x in across.clone() {
                let k = y * n + x;
                if owner[k] != i as u32 {
                    continue;
                }
                let w = shares(uv, x, y);
                let mix = |f: &dyn Fn(usize) -> f64| (0..3).map(|i| w[i] * f(i)).sum::<f64>();
                let rest = points[t[0]] * w[0] + points[t[1]] * w[1] + points[t[2]] * w[2];
                canvas.done[k] = true;
                if !own {
                    canvas.look[k] = ringed_look(field, rest);
                    continue;
                }
                let mut look = Look {
                    color: DVec3::ZERO,
                    roughness: 0.0,
                    metalness: 0.0,
                    opacity: 0.0,
                };
                let (mut height, mut total) = (0.0, 0.0);
                for l in &limbs {
                    let share = mix(&|i| l[i].share);
                    if share <= 1e-3 {
                        continue;
                    }
                    let i = l[0].strand;
                    let of = limb(field.strands[i]);
                    let end = field.strands[i].bones as f64;
                    let at = mix(&|k| l[k].at).clamp(0.0, end);
                    let mut turn = mix(&|k| l[k].around);
                    turn -= 2.0 * PI * (turn / (2.0 * PI)).round();
                    let around = turn.abs().min(PI);
                    let (round, half) = girths[i].measure(at, around);
                    let spot = Spot {
                        at,
                        along: mix(&|k| l[k].along),
                        round: if turn < 0.0 { -round } else { round },
                        half,
                        rest,
                    };
                    let mut own = tone(&of.tones, at, around);
                    let mut lift = 0.0;
                    let range = |from: f64, to: f64, above: f64, below: f64| {
                        let place = |at: f64, a: f64| {
                            let along = field.strands[i].ring(at).arc;
                            DVec2::new(along, girths[i].measure(spot.at, a).0)
                        };
                        Range {
                            from: place(from, above),
                            to: place(to, below),
                            open: [from <= 0.0, to >= end],
                        }
                    };
                    for (k, m) in of.marks.iter().enumerate() {
                        let r = range(m.from, m.to, m.above, m.below);
                        // Level at both ends, so it has no corner there.
                        let q = ((round - r.from.y) / (r.to.y - r.from.y)).clamp(0.0, 1.0);
                        let spot = Spot {
                            along: spot.along - m.arch * (0.5 - 0.5 * cos(2.0 * PI * q)),
                            ..spot
                        };
                        lift += mark(m, key(i, k, 1), &spot, &r, &mut own);
                    }
                    for (k, m) in of.scales.iter().enumerate() {
                        // They are small at their field's edge.
                        let wide = 2.0 * half / f64::from(m.rows);
                        let near = DVec2::new(5.0 * m.aspect, 4.0) * wide;
                        let on = range(m.from, m.to, m.above, m.below).fade(
                            DVec2::new(spot.along, round),
                            near,
                            half,
                        );
                        if on > 0.0 {
                            let row = girths[i].row(k, at) * if of.lay < 0.0 { -1.0 } else { 1.0 };
                            let mut scaled = own;
                            lift += on * scale(m, key(i, k, 2), &spot, row, &mut scaled);
                            own = own.mix(scaled, on);
                        }
                    }
                    look.color += own.color * share;
                    look.roughness += own.roughness * share;
                    look.metalness += own.metalness * share;
                    look.opacity += own.opacity * share;
                    height += lift * share;
                    total += share;
                }
                if total > 0.0 {
                    let mut look = Look {
                        color: look.color / total,
                        roughness: look.roughness / total,
                        metalness: look.metalness / total,
                        opacity: look.opacity / total,
                    };
                    for b in &inner {
                        let off = blob(b, rest).abs() / (b.mass.blend + 0.5 * cell);
                        look = look.mix(b.mass.rings[0].look, 1.0 - ease(0.3, 1.0, off));
                    }
                    canvas.look[k] = look;
                    canvas.height[k] = height / total;
                }
            }
        }
    }
    // Every chart is unrolled at one scale: what a texel spans is the whole
    // surface's.
    let (mut skin, mut image) = (0.0, 0.0);
    for t in part.mesh.indices.as_chunks::<3>().0 {
        let [a, b, c] = t.map(|i| points[i as usize]);
        let [d, e, f] = t.map(|i| DVec2::from(part.mesh.uvs[i as usize].map(f64::from)));
        skin += (b - a).cross(c - a).length();
        image += (e - d).perp_dot(f - d).abs();
    }
    let texel = DVec2::splat((skin / image.max(1e-18)).sqrt() / n as f64);
    Some(canvas.finish(|_, _| texel))
}

/// An eyeball's colour: its rings, by the angle from the way it faces.
fn ringed_look(field: &Field<'_>, p: DVec3) -> Look {
    let off = |b: &Blob| {
        let v = p - b.at;
        DVec3::from(b.axes.map(|a| v.dot(a))) / b.radius
    };
    let nearest = field.loose.iter().min_by(|a, b| {
        let far = |b: &Blob| (off(b).length() - 1.0).abs();
        far(a).total_cmp(&far(b))
    });
    let Some(b) = nearest.filter(|b| !b.mass.rings.is_empty()) else {
        return BARE;
    };
    let out = DVec3::X * if b.mass.offset.x < 0.0 { -1.0 } else { 1.0 };
    let facing = b.mass.facing.normalize_or(out);
    let angle = acos(off(b).normalize_or(facing).dot(facing).clamp(-1.0, 1.0));
    let rings = &b.mass.rings;
    let k = rings.partition_point(|r| r.around < angle);
    if k == rings.len() {
        return rings[k - 1].look;
    }
    // Two degrees from one to the next.
    let edge = 0.035;
    let next = rings.get(k + 1).map_or(rings[k].look, |r| r.look);
    rings[k]
        .look
        .mix(next, ease(rings[k].around - edge, rings[k].around, angle))
}

/// Paints a part's blades, if any of its rows is asked to have some.
pub(super) fn blades(c: &Creature, rows: &[Laid<'_>]) -> Option<Maps> {
    let painted = |r: &Laid| {
        let r = r.row;
        !(r.tones.is_empty() && r.marks.is_empty())
            || r.shaft.1 > 0.0
            || r.margin.1 > 0.0
            || r.barbs > 0.0
            || r.fray > 0.0
    };
    if c.texels == 0 || !rows.iter().any(painted) {
        return None;
    }
    let mut canvas = Canvas::new(c.texels);
    let n = canvas.side;
    // Each row's blades' middles across it, half way along.
    let middles: Vec<Vec<f64>> = rows
        .iter()
        .map(|r| {
            let mut pen = 0.0;
            let place = |k: usize| {
                let half = 0.5 * r.span(k, 0.5);
                pen += half;
                let at = pen;
                pen += half;
                at
            };
            (0..r.row.count).map(place).collect()
        })
        .collect();
    let find = |v: f64| {
        let k = rows.partition_point(|r| r.band[1] <= v);
        k.min(rows.len() - 1)
    };
    for y in 0..n {
        let v = (y as f64 + 0.5) / n as f64;
        let i = find(v);
        let r = &rows[i];
        let t = ((v - r.band[0]) / (r.band[1] - r.band[0])).clamp(0.0, 1.0);
        for x in 0..n {
            let u = (x as f64 + 0.5) / n as f64 * r.row.count as f64;
            let k = (u as usize).min(r.row.count - 1);
            let off = u - k as f64 - 0.5;
            let at = y * n + x;
            let seed = mix64(u64::from(c.seed) ^ ((r.limb as u64) << 32) ^ ((i as u64) << 8) ^ 3);
            (canvas.look[at], canvas.height[at]) = vane(r, &middles[i], k, off, t, seed);
            canvas.done[at] = true;
        }
    }
    Some(canvas.finish(|x, y| {
        let i = find((y as f64 + 0.5) / n as f64);
        let r = &rows[i];
        let t = (y as f64 + 0.5) / n as f64 - r.band[0];
        let k = (x * r.row.count / n).min(r.row.count - 1);
        let tall = (r.band[1] - r.band[0]) * n as f64;
        DVec2::new(
            r.span(k, t * n as f64 / tall) * r.row.count as f64 / n as f64,
            r.sizes[k][0] / tall,
        )
    }))
}

/// Blade `k` of a row, `off` its middle (-0.5..0.5 of its share) and `t` of
/// the way along: its look and its height.
fn vane(r: &Laid<'_>, middles: &[f64], k: usize, off: f64, t: f64, seed: u64) -> (Look, f64) {
    let row = r.row;
    let long = r.sizes[k][0];
    let web = row.web > 0.0;
    let (along, across) = (t * long, off * r.span(k, t));
    let mut look = tone(&row.tones, t, 0.0);
    let mut height = 0.0;
    // One pattern over a web; loose blades have one each.
    let (salt, round, whole) = if web {
        let last = middles[middles.len() - 1];
        (0, middles[k] + off * r.span(k, 0.5), last)
    } else {
        (k as u64 + 1, across, 0.0)
    };
    for (j, m) in row.marks.iter().enumerate() {
        let spot = Spot {
            at: t,
            along,
            round,
            half: f64::INFINITY,
            rest: DVec3::new(along, round, salt as f64 * 7.3),
        };
        let edge = 1e3 + whole;
        let range = Range {
            from: DVec2::new(m.from * long, 0.5 * whole - edge),
            to: DVec2::new(m.to * long, 0.5 * whole + edge),
            open: [false; 2],
        };
        let seed = mix64(seed ^ (salt << 20) ^ j as u64);
        height += mark(m, seed, &spot, &range, &mut look);
    }
    // How far in from its edge and its tip.
    let wide = r.span(k, t);
    let tip = (1.0 - t) * long;
    let edge = if web {
        tip
    } else {
        tip.min(0.5 * wide - across.abs())
    };
    if row.margin.1 > 0.0 {
        // A web's hem is a line; a feather's fringe wears out from its edge.
        let from = if web { 0.6 } else { 0.1 };
        let on = 1.0 - ease(from, 1.0, edge / (row.margin.1 * r.girth));
        look.color = look.color.lerp(row.margin.0, on * row.edge);
    }
    if row.barbs > 0.0 {
        let step = row.barbs * r.girth;
        let q = (along - across.abs() / tan(row.barb).max(1e-6)) / step;
        let comb = 0.5 - 0.5 * cos(2.0 * PI * q);
        // Barbs hook together in tufts, each a little higher, darker or
        // lighter than the next.
        let side = i64::from(across < 0.0);
        let tuft = |n: f64, salt: u64| {
            let (i, t) = ((q / n).floor(), (q / n).fract().rem_euclid(1.0));
            let one = |i: f64| chance(seed ^ salt, 2 * k as i64 + side, i as i64, 2);
            one(i) + (one(i + 1.0) - one(i)) * t * t * (3.0 - 2.0 * t)
        };
        height += row.relief * r.girth * (comb + if web { 0.0 } else { 2.0 * tuft(4.0, 21) });
        look.color *= 0.94 + 0.06 * comb;
        if !web {
            look.color *= 0.9 + 0.12 * tuft(2.0, 33) + 0.08 * tuft(7.0, 45);
        }
        if row.fray > 0.0 && (!web || t > row.web) {
            // Barbs of one tuft end together; here and there one parts.
            let tuft = (q / 3.0).floor() as i64;
            let cut = row.fray * chance(seed ^ 9, 2 * k as i64 + side, tuft, 0);
            let gap = chance(seed ^ 9, 2 * k as i64 + side, tuft, 1) < 0.12 * row.fray;
            let deep = cut * if gap { 0.45 } else { 0.1 } * wide;
            look.opacity *= ease(0.6 * deep, deep + 1e-9, edge);
        }
    }
    if row.shaft.1 > 0.0 {
        let thin = 0.5 * row.shaft.1 * r.girth * (1.0 - 0.75 * t);
        let on = 1.0 - ease(0.7, 1.3, across.abs() / thin);
        look.color = look.color.lerp(row.shaft.0, on);
        look.opacity += (1.0 - look.opacity) * on * (1.0 - ease(0.8, 0.94, t));
        height += 0.6 * thin * on;
    }
    (look, height)
}
