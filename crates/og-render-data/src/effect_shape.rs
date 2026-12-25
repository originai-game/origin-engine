//! Shapes generated for effect meshes ([`EffectShape`]): spires that break
//! out of the ground, cracks that run over it, spirals and crescents, and
//! rays of light. Each is a pure function of its numbers and its seed.
//!
//! One UV convention for all: u runs from a piece's root (0) to its tip
//! (1), v across it, offset by the piece's index (`floor(v)` tells one from
//! the next, `fract(v)` is the place across), so a material can taper,
//! grow (`u < amount`) and vary its pieces without knowing the shape.

use crate::{MeshData, Vertex};
use glam::{Quat, Vec2, Vec3};
use std::f32::consts::{PI, TAU};

/// Pieces in one shape at most.
pub const MAX_PIECES: u32 = 64;

/// A generated effect shape; lengths are metres at scale 1.
#[derive(Clone, Copy, Debug, PartialEq, serde::Serialize, serde::Deserialize)]
pub enum EffectShape {
    /// Jagged, faceted spires standing on the xz plane in a fan about +z,
    /// tallest in its middle (a whole circle mixes them).
    Spikes {
        count: u32,
        /// Degrees the fan opens (360 all round).
        spread: f32,
        /// How far from the origin they stand, nearest and farthest.
        radius: [f32; 2],
        /// The lowest and the tallest.
        height: [f32; 2],
        /// Across the base of the lowest and of the tallest.
        width: [f32; 2],
        /// Degrees they lean outwards: in the fan's middle, at its edge.
        lean: [f32; 2],
        /// How far the facets and the axis leave a clean cone (0 to 1).
        jag: f32,
        /// From whole and pointed (0) to thick, snapped off aslant at the
        /// top and split into ledges down its sides (1).
        broken: f32,
        seed: u32,
    },
    /// Cracks over the xz plane from the origin, in a fan about +z, their
    /// branches included; u is the distance over the longest reach, so one
    /// threshold makes them all run outwards together.
    Cracks {
        count: u32,
        spread: f32,
        length: [f32; 2],
        /// The band's width at its root; it narrows to nothing at the tip.
        width: f32,
        /// How sharply they turn (0 straight, 1 up to a right angle).
        jag: f32,
        /// Side cracks on each.
        branches: u32,
        seed: u32,
    },
    /// Bands wound about +y, thickest `peak` of the way along: part of a
    /// turn is a crescent, several turns a helix.
    Spiral {
        count: u32,
        turns: f32,
        /// At the root and at the tip.
        radius: [f32; 2],
        height: [f32; 2],
        width: f32,
        peak: f32,
        /// Degrees the band's width leans from upright (0) to flat (90).
        tilt: f32,
    },
    /// Thin flat spikes of light from the origin in the xy plane.
    Rays {
        count: u32,
        /// Degrees of a fan about +X, its longest rays in its middle; 360 is
        /// all round, the long ones anywhere.
        spread: f32,
        /// Where they start, from the origin.
        inner: f32,
        length: [f32; 2],
        width: f32,
        seed: u32,
    },
    /// The side of an upright column on the xz plane, its vertex alpha
    /// rising from 0 at the foot and falling to 0 at the top. u goes round
    /// it and back (0 to 1 to 0, so nothing drawn on it has a seam), v up it.
    Column {
        /// At the foot and at the top.
        radius: [f32; 2],
        height: f32,
        /// The shares of its height it comes in over and goes out over.
        fade: [f32; 2],
    },
}

impl EffectShape {
    /// What is wrong with its numbers, and what to write instead.
    pub fn wrong(&self) -> Option<&'static str> {
        let (count, lengths, rest) = match *self {
            EffectShape::Spikes {
                count,
                spread,
                radius,
                height,
                width,
                lean,
                jag,
                broken,
                ..
            } => (
                count,
                [radius, height, width].concat(),
                vec![spread, lean[0], lean[1], jag, broken],
            ),
            EffectShape::Cracks {
                count,
                spread,
                length,
                width,
                jag,
                branches,
                ..
            } => {
                if branches > 8 {
                    return Some("cracks with too many branches: write 0 to 8");
                }
                (count, vec![length[0], length[1], width], vec![spread, jag])
            }
            EffectShape::Spiral {
                count,
                turns,
                radius,
                height,
                width,
                peak,
                tilt,
            } => (
                count,
                vec![radius[0], radius[1], width],
                vec![turns, height[0], height[1], peak, tilt],
            ),
            EffectShape::Rays {
                count,
                spread,
                inner,
                length,
                width,
                ..
            } => (
                count,
                vec![inner, length[0], length[1], width],
                vec![spread],
            ),
            EffectShape::Column {
                radius,
                height,
                fade,
            } => (
                1,
                vec![radius[0], radius[1], height, fade[0], fade[1]],
                vec![],
            ),
        };
        if !(1..=MAX_PIECES).contains(&count) {
            Some("a shape of no pieces or too many: write a count of 1 to 64")
        } else if !lengths.iter().all(|v| v.is_finite() && *v >= 0.0) {
            Some("a shape with a negative or non-finite size: write metres of 0 or more")
        } else if !rest.iter().all(|v| v.is_finite()) {
            Some("a shape with a non-finite field: write numbers")
        } else {
            None
        }
    }
}

/// A sequence of values 0 to 1 from a seed.
struct Random(u64);

impl Random {
    fn next(&mut self) -> f32 {
        self.0 = self.0.wrapping_add(1);
        og_core::hash::unit24_of64(og_core::hash::splitmix64(self.0))
    }

    fn between(&mut self, [a, b]: [f32; 2]) -> f32 {
        a + (b - a) * self.next()
    }

    /// -1 to 1.
    fn signed(&mut self) -> f32 {
        self.next() * 2.0 - 1.0
    }
}

fn lerp([a, b]: [f32; 2], t: f32) -> f32 {
    a + (b - a) * t
}

/// The unit vector `degrees` from +z towards +x on the xz plane.
fn bearing(degrees: f32) -> Vec2 {
    let (s, c) = og_core::math::sin_cos(degrees.to_radians());
    Vec2::new(s, c)
}

/// Piece `i` of `count`'s bearing in a fan of `spread` degrees, a little
/// off its even place, and how far it is from the fan's middle (0 to 1).
fn fan(i: u32, count: u32, spread: f32, r: &mut Random) -> (f32, f32) {
    let whole = spread >= 359.0;
    let step = spread / if whole { count } else { count.max(2) - 1 } as f32;
    let even = if count == 1 {
        0.0
    } else {
        i as f32 * step - spread * 0.5
    };
    let at = even + r.signed() * step * 0.28;
    let edge = if whole {
        r.next()
    } else {
        (at.abs() / (spread * 0.5).max(1e-3)).min(1.0)
    };
    (at, edge)
}

fn vertex(position: Vec3, normal: Vec3, uv: [f32; 2]) -> Vertex {
    Vertex {
        position: position.to_array(),
        normal: normal.to_array(),
        uv,
        color: [1.0; 4],
        tangent: [0.0; 4],
    }
}

/// Appends a flat triangle with its own normal, counter-clockwise seen from
/// the side it faces.
fn facet(m: &mut MeshData, points: [(Vec3, [f32; 2]); 3]) {
    let [a, b, c] = points.map(|(p, _)| p);
    let n = (b - a).cross(c - a).normalize_or_zero();
    let first = m.vertices.len() as u32;
    m.vertices.extend(points.map(|(p, uv)| vertex(p, n, uv)));
    m.indices.extend([first, first + 1, first + 2]);
}

/// Appends a band along `line` (centre, half its width as a vector, u) as
/// piece `piece`, wound counter-clockwise seen from the side `normal` faces.
fn band(m: &mut MeshData, line: &[(Vec3, Vec3, f32)], piece: u32, normal: impl Fn(usize) -> Vec3) {
    let first = m.vertices.len() as u32;
    let v = piece as f32;
    for (k, &(p, half, u)) in line.iter().enumerate() {
        let n = normal(k);
        // Short of the next piece's whole number, which floor would read.
        m.vertices.push(vertex(p - half, n, [u, v]));
        m.vertices.push(vertex(p + half, n, [u, v + 0.999]));
    }
    for k in 0..line.len() as u32 - 1 {
        let a = first + k * 2;
        let ((p, half, _), (q, half_on, _)) = (line[k as usize], line[k as usize + 1]);
        let faces = (half + half_on).cross(q - p).dot(normal(k as usize)) >= 0.0;
        m.indices.extend(match faces {
            true => [a, a + 1, a + 3, a, a + 3, a + 2],
            false => [a, a + 3, a + 1, a, a + 2, a + 3],
        });
    }
}

/// The mesh of an [`EffectShape`].
pub fn effect_shape(shape: &EffectShape) -> MeshData {
    let mut m = MeshData {
        vertices: Vec::new(),
        indices: Vec::new(),
    };
    match *shape {
        EffectShape::Spikes {
            count,
            spread,
            radius,
            height,
            width,
            lean,
            jag,
            broken,
            seed,
        } => {
            let mut r = Random(u64::from(seed) << 32 | 1);
            for i in 0..count {
                let (at, edge) = fan(i, count, spread, &mut r);
                let tall =
                    ((1.0 - edge) * (0.8 + 0.2 * r.next()) + 0.12 * r.signed()).clamp(0.0, 1.0);
                let out = bearing(at);
                let base = out * r.between(radius);
                let (h, w) = (lerp(height, tall), lerp(width, tall));
                let tilt = (lerp(lean, edge) + r.signed() * 8.0 * jag).to_radians();
                let side = Vec3::new(out.y, 0.0, -out.x);
                let up = og_core::math::quat_from_axis_angle(side, tilt);
                spire(
                    &mut m,
                    Vec3::new(base.x, 0.0, base.y),
                    up,
                    h,
                    w,
                    jag,
                    broken.clamp(0.0, 1.0),
                    i,
                    &mut r,
                );
            }
        }
        EffectShape::Cracks {
            count,
            spread,
            length,
            width,
            jag,
            branches,
            seed,
        } => {
            let mut r = Random(u64::from(seed) << 32 | 2);
            // Each crack, how far along its parent it starts and its width.
            let mut cracks: Vec<(Vec<Vec2>, f32, f32)> = Vec::new();
            for i in 0..count {
                let (at, _) = fan(i, count, spread, &mut r);
                let main = crack(Vec2::ZERO, at, r.between(length), jag, &mut r);
                let long = path(&main);
                for b in 0..branches {
                    let k = 1 + (r.next() * (main.len() - 2) as f32) as usize;
                    let from = path(&main[..=k]);
                    let left = (long - from).max(0.0);
                    let side = if b % 2 == 0 { 1.0 } else { -1.0 };
                    let along = main[k] - main[k - 1];
                    let heading =
                        along.x.atan2(along.y).to_degrees() + side * (28.0 + 34.0 * r.next());
                    let reach = left * (0.35 + 0.4 * r.next());
                    let branch = crack(main[k], heading, reach, jag, &mut r);
                    cracks.push((branch, from, width * 0.55 * left / long.max(1e-4)));
                }
                cracks.push((main, 0.0, width));
            }
            let reach = cracks
                .iter()
                .map(|(line, from, _)| from + path(line))
                .fold(1e-3, f32::max);
            for (piece, (line, from, width)) in cracks.iter().enumerate() {
                crack_band(&mut m, line, *from, *width, reach, piece as u32);
            }
        }
        EffectShape::Spiral {
            count,
            turns,
            radius,
            height,
            width,
            peak,
            tilt,
        } => {
            let steps = ((turns.abs() * 40.0).ceil() as u32).clamp(12, 240);
            let peak = peak.clamp(0.02, 0.98);
            let (flat, upright) = og_core::math::sin_cos(tilt.to_radians());
            for i in 0..count {
                let start = i as f32 / count as f32 * TAU;
                let at = |u: f32| {
                    let (s, c) = og_core::math::sin_cos(start + u * turns * TAU);
                    let radial = Vec3::new(s, 0.0, c);
                    (radial * lerp(radius, u) + Vec3::Y * lerp(height, u), radial)
                };
                let line: Vec<_> = (0..=steps)
                    .map(|k| {
                        let u = k as f32 / steps as f32;
                        let (p, radial) = at(u);
                        // 0 at both ends, 1 at the peak, round between.
                        let x = if u < peak {
                            u / peak
                        } else {
                            (1.0 - u) / (1.0 - peak)
                        };
                        let thick = og_core::math::sin_cos(x * PI * 0.5).0;
                        let across = Vec3::Y * upright + radial * flat;
                        (p, across * (width * 0.5 * thick), u)
                    })
                    .collect();
                band(&mut m, &line, i, |k| {
                    let (_, radial) = at(k as f32 / steps as f32);
                    radial * upright - Vec3::Y * flat
                });
            }
        }
        EffectShape::Rays {
            count,
            spread,
            inner,
            length,
            width,
            seed,
        } => {
            let mut r = Random(u64::from(seed) << 32 | 3);
            let round = spread >= 359.0;
            for i in 0..count {
                let (a, edge) = if round {
                    ((i as f32 + r.signed() * 0.45) / count as f32 * TAU, 0.0)
                } else {
                    let (at, edge) = fan(i, count, spread, &mut r);
                    (at.to_radians(), edge)
                };
                let (s, c) = og_core::math::sin_cos(a);
                let along = Vec3::new(c, s, 0.0);
                // Few long rays among many short ones; in a fan, those in its middle.
                let x = r.next();
                let x = if round {
                    x * x * x
                } else {
                    (1.0 - edge) * (1.0 - edge) * (0.6 + 0.4 * x)
                };
                let long = lerp(length, x);
                let half = Vec3::new(-s, c, 0.0) * (width * 0.5 * (0.5 + 0.5 * r.next()));
                let line = [(0.0, 0.3), (0.12, 1.0), (0.45, 0.42), (1.0, 0.0)]
                    .map(|(u, w)| (along * (inner + long * u), half * w, u));
                band(&mut m, &line, i, |_| Vec3::Z);
            }
        }
        EffectShape::Column {
            radius,
            height,
            fade,
        } => {
            const ROUND: u32 = 48;
            const UP: u32 = 16;
            let ease = |x: f32| {
                let x = x.clamp(0.0, 1.0);
                x * x * (3.0 - 2.0 * x)
            };
            for k in 0..=UP {
                let v = k as f32 / UP as f32;
                let alpha = ease(v / fade[0].max(1e-3)) * ease((1.0 - v) / fade[1].max(1e-3));
                for i in 0..=ROUND {
                    let round = i as f32 / ROUND as f32;
                    let (s, c) = og_core::math::sin_cos(round * TAU);
                    let out = Vec3::new(s, 0.0, c);
                    let normal =
                        (out * height + Vec3::Y * (radius[0] - radius[1])).normalize_or(out);
                    m.vertices.push(Vertex {
                        position: (out * lerp(radius, v) + Vec3::Y * (height * v)).to_array(),
                        normal: normal.to_array(),
                        uv: [1.0 - (round * 2.0 - 1.0).abs(), v],
                        color: [1.0, 1.0, 1.0, alpha],
                        ..Default::default()
                    });
                }
            }
            for k in 0..UP {
                for i in 0..ROUND {
                    let a = k * (ROUND + 1) + i;
                    let b = a + ROUND + 1;
                    m.indices.extend_from_slice(&[a, a + 1, b + 1, a, b + 1, b]);
                }
            }
        }
    }
    m
}

/// One spire standing at `base`: rings of an uneven polygon that narrow,
/// wander and twist up to a point, sunk a little into the ground. `broken`
/// keeps it thick, snaps its top off aslant and splits slabs from its
/// sides: above a split that side stands further in, over a ledge.
#[allow(clippy::too_many_arguments)]
fn spire(
    m: &mut MeshData,
    base: Vec3,
    up: Quat,
    h: f32,
    w: f32,
    jag: f32,
    broken: f32,
    piece: u32,
    r: &mut Random,
) {
    const RINGS: usize = 6;
    /// How far up a ledge rises over its own depth, a share of the height.
    const LEDGE: f32 = 0.012;
    let sides = 5 + (r.next() * 2.99) as usize;
    let mut spokes: Vec<f32> = (0..sides).map(|_| 1.0 - 0.45 * jag * r.next()).collect();
    let turn = r.next() * TAU;
    // The slabs that split off: the ring each starts over, its first side,
    // how many corners it takes and what is left of them.
    let slabs: Vec<(usize, usize, usize, f32)> = (0..(broken * 4.0).round() as usize)
        .map(|_| {
            (
                1 + (r.next() * (RINGS - 2) as f32) as usize,
                (r.next() * sides as f32) as usize,
                2 + (r.next() * 1.99) as usize,
                1.0 - broken * (0.2 + 0.25 * r.next()),
            )
        })
        .collect();
    // The snapped top's slope, up to steep.
    let (slope_x, slope_z) = (r.signed(), r.signed());
    let mut wander = Vec2::ZERO;
    let mut rings: Vec<(Vec3, Vec<Vec3>, f32)> = Vec::with_capacity(RINGS * 2 + 1);
    let ring = |u: f32, wide: f32, wander: Vec2, spokes: &[f32], r: &mut Random| {
        let centre = Vec3::new(wander.x, h * (u * 1.06 - 0.06), wander.y);
        let points: Vec<Vec3> = (0..sides)
            .map(|s| {
                let a = turn
                    + (s as f32 + 0.18 * jag * r.signed()) / sides as f32 * TAU
                    + u * 0.7 * jag;
                let (sin, cos) = og_core::math::sin_cos(a);
                let d = wide * spokes[s];
                // Deeper than it is wide: an edge to the light. A whole
                // spire is a blade, a broken one a block.
                let deep = 0.7 + 0.2 * broken;
                let rise = if u < 1.0 {
                    h * 0.035 * jag * r.signed()
                } else {
                    // Snapped along one plane, its rim splintered.
                    (cos * slope_x + sin * slope_z) * w * 0.45 * broken - r.next() * h * 0.05
                };
                base + up * (centre + Vec3::new(cos * d, rise, sin * d * deep))
            })
            .collect();
        (base + up * centre, points, u)
    };
    // A blade of rock: slow to narrow, then quick to its point. Broken, it
    // keeps over half its width to the top.
    let profile = |u: f32| (1.0 - u).powf(0.8).max(0.0);
    let block = |u: f32| 1.0 - 0.45 * u * u.sqrt();
    let wide_at = |u: f32| w * 0.5 * lerp([profile(u), block(u)], broken);
    for k in 0..RINGS {
        let u = k as f32 / RINGS as f32;
        let wide = wide_at(u)
            * if k == 0 {
                1.25
            } else {
                1.0 + 0.22 * jag * r.signed()
            };
        if k > 0 {
            wander += Vec2::new(r.signed(), r.signed()) * (w * 0.09 * jag);
        }
        rings.push(ring(u, wide, wander, &spokes, r));
        // The same corners again a little higher, the split ones further in.
        let mut left_of = vec![1.0; sides];
        for &(_, first, corners, left) in slabs.iter().filter(|s| s.0 == k) {
            for s in 0..corners {
                left_of[(first + s) % sides] *= left;
            }
        }
        if left_of.iter().any(|&l| l < 1.0) {
            let (centre, below, _) = &rings[rings.len() - 1];
            let rise = up * Vec3::Y * (h * LEDGE);
            let points = (below.iter().zip(&left_of))
                .map(|(&p, &left)| *centre + (p - *centre) * left + rise)
                .collect();
            rings.push((*centre + rise, points, u + LEDGE));
            (spokes.iter_mut().zip(&left_of)).for_each(|(s, left)| *s *= left);
        }
    }
    if broken > 0.0 {
        rings.push(ring(1.0, wide_at(1.0), wander, &spokes, r));
    }
    // Its point, or the middle of the break.
    let tip = if broken > 0.0 {
        let (_, rim, _) = &rings[rings.len() - 1];
        let middle = rim.iter().sum::<Vec3>() / sides as f32;
        middle + up * Vec3::Y * (w * 0.12 * broken * r.signed())
    } else {
        base + up * Vec3::new(wander.x, h, wander.y)
    };
    let v = |s: usize| piece as f32 + 0.999 * s as f32 / sides as f32;
    for s in 0..sides {
        let t = (s + 1) % sides;
        for pair in rings.windows(2) {
            let ((_, p0, u0), (_, p1, u1)) = (&pair[0], &pair[1]);
            let (low, low_next) = ((p0[s], [*u0, v(s)]), (p0[t], [*u0, v(s + 1)]));
            let (high, high_next) = ((p1[s], [*u1, v(s)]), (p1[t], [*u1, v(s + 1)]));
            facet(m, [low, high_next, low_next]);
            facet(m, [low, high, high_next]);
        }
        let (_, p, u) = &rings[rings.len() - 1];
        facet(
            m,
            [
                (p[s], [*u, v(s)]),
                (tip, [1.0, v(s)]),
                (p[t], [*u, v(s + 1)]),
            ],
        );
    }
}

/// A crack's points over the ground: straight runs of uneven length that
/// turn about its heading.
fn crack(from: Vec2, heading: f32, length: f32, jag: f32, r: &mut Random) -> Vec<Vec2> {
    let runs = ((length / 0.45).ceil() as usize).clamp(3, 24);
    let mut points = vec![from];
    let mut at = from;
    for k in 0..runs {
        let side = if k % 2 == 0 { 1.0 } else { -1.0 };
        let turn = side * jag * (12.0 + 60.0 * r.next());
        at += bearing(heading + turn) * (length / runs as f32 * (0.7 + 0.6 * r.next()));
        points.push(at);
    }
    points
}

/// How long a line of points is.
fn path(points: &[Vec2]) -> f32 {
    points.windows(2).map(|w| w[0].distance(w[1])).sum()
}

/// Appends a crack whose root lies `from` metres along its parent.
fn crack_band(m: &mut MeshData, points: &[Vec2], from: f32, width: f32, reach: f32, piece: u32) {
    let total = path(points);
    let mut gone = 0.0;
    let line: Vec<_> = (0..points.len())
        .map(|k| {
            let before = points[k.saturating_sub(1)];
            let after = points[(k + 1).min(points.len() - 1)];
            gone += before.distance(points[k]);
            let along = (after - before).normalize_or_zero();
            let half = width * 0.5 * (1.0 - gone / total.max(1e-4)).max(0.0).powf(0.7);
            let p = Vec3::new(points[k].x, 0.0, points[k].y);
            let u = ((from + gone) / reach).min(1.0);
            (p, Vec3::new(along.y, 0.0, -along.x) * half, u)
        })
        .collect();
    band(m, &line, piece, |_| Vec3::Y);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What a material relies on whichever shape it draws: finite
    /// vertices, u from 0 at the roots to 1 at the farthest tip, and a
    /// piece's whole number told from the next by floor(v).
    #[test]
    fn every_shape_keeps_the_uv_convention() {
        let shapes = [
            (
                EffectShape::Spikes {
                    count: 7,
                    spread: 160.0,
                    radius: [0.4, 1.0],
                    height: [1.0, 6.0],
                    width: [0.4, 1.4],
                    lean: [4.0, 50.0],
                    jag: 0.8,
                    broken: 0.7,
                    seed: 3,
                },
                7,
            ),
            (
                EffectShape::Cracks {
                    count: 5,
                    spread: 360.0,
                    length: [2.0, 4.0],
                    width: 0.3,
                    jag: 0.6,
                    branches: 2,
                    seed: 3,
                },
                15,
            ),
            (
                EffectShape::Spiral {
                    count: 3,
                    turns: 1.5,
                    radius: [2.0, 0.4],
                    height: [0.0, 2.5],
                    width: 0.3,
                    peak: 0.4,
                    tilt: 20.0,
                },
                3,
            ),
            (
                EffectShape::Spiral {
                    count: 2,
                    turns: -0.5,
                    radius: [1.0, 1.5],
                    height: [0.0, 0.0],
                    width: 0.3,
                    peak: 0.5,
                    tilt: 0.0,
                },
                2,
            ),
            (
                EffectShape::Rays {
                    count: 20,
                    spread: 360.0,
                    inner: 0.1,
                    length: [0.5, 4.0],
                    width: 0.1,
                    seed: 3,
                },
                20,
            ),
            (
                EffectShape::Rays {
                    count: 12,
                    spread: 70.0,
                    inner: 0.0,
                    length: [0.5, 4.0],
                    width: 0.1,
                    seed: 3,
                },
                12,
            ),
        ];
        for (shape, pieces) in shapes {
            let m = effect_shape(&shape);
            assert_eq!(
                m,
                effect_shape(&shape),
                "the same numbers make the same mesh"
            );
            assert!(m.indices.iter().all(|&i| (i as usize) < m.vertices.len()));
            assert!(
                m.vertices.iter().all(|v| v
                    .position
                    .iter()
                    .chain(&v.normal)
                    .all(|x| x.is_finite()))
            );
            let us = m.vertices.iter().map(|v| v.uv[0]);
            assert!(
                us.clone().fold(f32::MAX, f32::min) == 0.0,
                "{shape:?} starts at u 0"
            );
            assert!(us.clone().fold(0.0, f32::max) > 0.9 && us.fold(0.0, f32::max) <= 1.0);
            let last = m.vertices.iter().map(|v| v.uv[1].floor() as u32).max();
            assert_eq!(last, Some(pieces - 1), "{shape:?}");
            // Shown on the side its normals face: a one-sided material culls the other.
            for t in m.indices.chunks(3) {
                let corners = [t[0], t[1], t[2]].map(|i| &m.vertices[i as usize]);
                let [a, b, c] = corners.map(|v| Vec3::from_array(v.position));
                let wound = (b - a).cross(c - a);
                let normal: Vec3 = corners.map(|v| Vec3::from_array(v.normal)).iter().sum();
                assert!(wound.dot(normal) >= -1e-6, "{shape:?} faces away");
            }
        }
    }

    /// Culled from behind, a spire is closed only if each facet's winding
    /// agrees with its normal and faces away from the axis.
    #[test]
    fn spires_face_outwards() {
        let m = effect_shape(&EffectShape::Spikes {
            count: 1,
            spread: 0.0,
            radius: [0.0, 0.0],
            height: [5.0, 5.0],
            width: [1.0, 1.0],
            lean: [0.0, 0.0],
            jag: 0.0,
            broken: 0.0,
            seed: 1,
        });
        for t in m.indices.chunks(3) {
            let [a, b, c] =
                [t[0], t[1], t[2]].map(|i| Vec3::from_array(m.vertices[i as usize].position));
            let wound = (b - a).cross(c - a);
            assert!(wound.dot(Vec3::from_array(m.vertices[t[0] as usize].normal)) > 0.0);
            let mid = (a + b + c) / 3.0;
            assert!(wound.dot(Vec3::new(mid.x, 0.0, mid.z)) > 0.0);
        }
    }

    /// A broken spire is as closed as a whole one: every edge between two
    /// facets is walked once each way, so no gap shows and none is inside out.
    #[test]
    fn a_broken_spire_has_no_holes() {
        for seed in 0..60 {
            let m = effect_shape(&EffectShape::Spikes {
                count: 1,
                spread: 0.0,
                radius: [0.0, 0.0],
                height: [3.0, 3.0],
                width: [1.2, 1.2],
                lean: [10.0, 10.0],
                jag: 0.7,
                broken: 1.0,
                seed,
            });
            let key = |i: u32| m.vertices[i as usize].position.map(f32::to_bits);
            let mut edges = std::collections::BTreeMap::new();
            for t in m.indices.chunks(3) {
                for (a, b) in [(t[0], t[1]), (t[1], t[2]), (t[2], t[0])] {
                    *edges.entry((key(a), key(b))).or_insert(0) += 1;
                }
            }
            let open = edges
                .iter()
                .filter(|&(&(a, b), &n)| edges.get(&(b, a)) != Some(&n))
                .count();
            // Only the foot, in the ground, is open: one edge a side.
            assert!(open <= 7, "seed {seed}: {open} edges without a neighbour");
        }
    }
}
