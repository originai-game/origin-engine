//! What a face collects: freckles, moles, spots and lines.
use super::plane::{Plane, along};
use super::{Skin, Zones, ramp, uneven};
use glam::DVec2;
use og_core::math::double::{exp, hypot, sin, sin_cos};
use og_core::rng::Rng;
use std::f64::consts::PI;

pub(super) struct Marks {
    /// Melanin over the skin's own.
    pub pigment: Plane,
    /// Metres over the skin's own.
    pub raised: Plane,
    /// How deep a line of age runs, about 1 at a fold's middle.
    pub creases: Plane,
}

pub(super) fn marks(s: &Skin, zones: &Zones, side: usize, rng: &Rng) -> Marks {
    let mut out = Marks {
        pigment: Plane::new(side),
        raised: Plane::new(side),
        creases: Plane::new(side),
    };
    let on = |p: &Plane, at: DVec2| f64::from(p.linear(at.x, at.y));
    let lips = |at| on(&zones.lips, at);

    // Freckles crowd the cheeks and the nose and thin away from them.
    let mut r = rng.fork("freckles");
    for _ in 0..(31_000.0 * s.freckles) as u32 {
        let at = DVec2::new(r.range(0.25, 0.75), r.range(0.22, 0.67));
        let crowd = 1.1 * on(&zones.cheeks, at)
            + 0.9 * on(&zones.nose, at)
            + 0.18 * on(&zones.face, at) * (1.0 - lips(at));
        let (kept, size, ink) = (r.next_f64(), r.next_f64(), r.range(0.12, 0.5));
        let stretch = r.range(0.8, 1.25);
        if kept < 0.4 * crowd.min(1.0) {
            let radius = 0.0009 + 0.0016 * size * size * size.sqrt();
            let ink = ink * (1.0 - 0.4 * s.tone);
            spot(&mut out.pigment, at, radius, stretch, |d, v| {
                *v = v.max((ink * f64::from(1.0 - ramp(0.45, 1.25, d))) as f32);
            });
        }
    }

    let mut r = rng.fork("moles");
    let edge = r.next_u32();
    for _ in 0..s.moles {
        // Off the lips, the eyes and the nostrils.
        let clear = |at: &DVec2| {
            let out = (at.x - 0.5).abs();
            let eye = (0.345..0.40).contains(&at.y) && (0.03..0.11).contains(&out);
            let nostril = (0.44..0.49).contains(&at.y) && out < 0.04;
            lips(*at) < 0.05 && !eye && !nostril
        };
        let at = std::iter::repeat_with(|| DVec2::new(r.range(0.3, 0.7), r.range(0.26, 0.74)))
            .take(50)
            .find(clear);
        let (radius, ink) = (r.range(0.0012, 0.0026), r.range(0.7, 1.2));
        let (stretch, lift) = (r.range(0.85, 1.2), r.range(0.0, 8e-5));
        let Some(at) = at else { continue };
        let shape = |d: f32, p: DVec2| 1.0 - ramp(0.6, 1.15, d + 0.12 * uneven(edge, p, 300.0));
        spot(&mut out.pigment, at, radius, stretch, |d, v| {
            *v += ink as f32 * shape(d, at);
        });
        spot(&mut out.raised, at, radius, stretch, |d, v| {
            *v += lift as f32 * shape(d, at);
        });
    }

    let old = ((s.age - 0.25) / 0.75).max(0.0);
    if old > 0.0 {
        let mut r = rng.fork("spots");
        let edge = r.next_u32();
        for _ in 0..(34.0 * old * old) as u32 {
            let at = DVec2::new(r.range(0.27, 0.73), r.range(0.22, 0.64));
            let (radius, ink) = (r.range(0.002, 0.0065), r.range(0.08, 0.26));
            let stretch = r.range(0.7, 1.3);
            let ink = ink * (1.0 - lips(at));
            out.pigment.near(&[at], 2.2 * radius, |p, v| {
                let d = hypot((p.x - at.x) * stretch, p.y - at.y) / radius;
                let d = d as f32 + 0.25 * uneven(edge, p, 45.0) + 0.2 * uneven(edge, p, 160.0);
                *v += ink as f32 * (1.0 - ramp(0.5, 1.2, d));
            });
        }
        let mut r = rng.fork("lines");
        for (points, width, depth) in lines(&mut r) {
            line(&mut out.creases, &points, width, depth * old, &mut r);
        }
    }
    out
}

/// Calls `f` round `at` with the distance in `radius`es.
fn spot(plane: &mut Plane, at: DVec2, radius: f64, stretch: f64, mut f: impl FnMut(f32, &mut f32)) {
    plane.near(&[at], 1.6 * radius, |p, v| {
        f(
            (hypot((p.x - at.x) * stretch, p.y - at.y) / radius) as f32,
            v,
        );
    });
}

/// Where faces fold: each fold's way over the uv layout, its half width and
/// its depth against the deepest.
fn lines(r: &mut Rng) -> Vec<(Vec<DVec2>, f64, f64)> {
    let mut out = Vec::new();
    for (i, y) in [0.252, 0.270, 0.288, 0.304].into_iter().enumerate() {
        let w = 0.105 - 0.012 * i as f64;
        let way = [
            (-w, 0.012),
            (-0.5 * w, -0.003),
            (0.0, 0.003),
            (0.5 * w, -0.003),
            (w, 0.012),
        ];
        let way = way.map(|(x, d)| DVec2::new(0.5 + x, y + d));
        out.push((way.to_vec(), 0.0017, r.range(0.5, 1.0)));
    }
    for side in [-1.0, 1.0] {
        let mut fold = |way: &[(f64, f64)], width, depth| {
            let way = way.iter().map(|&(x, y)| DVec2::new(0.5 + side * x, y));
            out.push((way.collect(), width, depth));
        };
        // Between the brows, then fanning from the eye's outer corner.
        fold(&[(0.014, 0.317), (0.011, 0.345)], 0.0016, 0.7);
        for (k, angle) in [-0.42, -0.1, 0.22, 0.5].into_iter().enumerate() {
            let (y, x) = sin_cos(angle);
            let from = 0.362 + 0.006 * k as f64;
            let end = (0.112 + 0.034 * x, from + 0.034 * y);
            fold(&[(0.112, from), end], 0.0013, 0.65);
        }
        // From the nose round the mouth, below it, and under the eye.
        let cheek = [
            (0.050, 0.455),
            (0.068, 0.478),
            (0.082, 0.505),
            (0.086, 0.530),
        ];
        fold(&cheek, 0.0032, 1.3);
        fold(
            &[(0.058, 0.533), (0.066, 0.555), (0.066, 0.578)],
            0.0024,
            0.7,
        );
        fold(
            &[(0.040, 0.396), (0.065, 0.408), (0.095, 0.401)],
            0.0022,
            0.7,
        );
        fold(
            &[(0.045, 0.404), (0.070, 0.418), (0.098, 0.410)],
            0.0016,
            0.45,
        );
    }
    out
}

/// Folds the skin along `way`: a valley between two low swells, wandering a
/// little and fading at both ends.
fn line(creases: &mut Plane, way: &[DVec2], width: f64, depth: f64, r: &mut Rng) {
    const STEPS: usize = 40;
    let wander = r.next_u32();
    // A long fold wanders, a short one hardly.
    let length: f64 = way.windows(2).map(|w| (w[1] - w[0]).length()).sum();
    let stray = 0.0011 * (length / 0.12).min(1.0) * (length / 0.12).min(1.0);
    let points: Vec<DVec2> = (0..=STEPS)
        .map(|i| {
            let t = i as f64 / STEPS as f64;
            let p = curve(way, t);
            p + DVec2::new(
                0.0,
                stray * f64::from(uneven(wander, DVec2::new(t, 0.5), 7.0)),
            )
        })
        .collect();
    creases.near(&points, 5.0 * width, |p, v| {
        let mut best = (f64::INFINITY, 0.0);
        for (i, ends) in points.windows(2).enumerate() {
            let (t, d) = along(p, ends[0], ends[1]);
            if d < best.0 {
                best = (d, (i as f64 + t) / STEPS as f64);
            }
        }
        let z = best.0 / width;
        if z < 5.0 {
            let ends = sin(PI * best.1).max(0.0).sqrt();
            let broken = 1.0 + 0.35 * f64::from(uneven(wander, p, 45.0));
            let swell = (z - 2.1) / 1.1;
            let shape = exp(-z * z) - 0.32 * exp(-swell * swell);
            *v += (depth * ends * broken * shape) as f32;
        }
    });
}

/// A smooth way through every point, by Catmull and Rom.
pub(super) fn curve(way: &[DVec2], t: f64) -> DVec2 {
    let last = way.len() - 1;
    let x = t.clamp(0.0, 1.0) * last as f64;
    let i = (x.floor() as usize).min(last - 1);
    let f = x - i as f64;
    let (b, c) = (way[i], way[i + 1]);
    let a = if i > 0 { way[i - 1] } else { b * 2.0 - c };
    let d = if i + 2 <= last {
        way[i + 2]
    } else {
        c * 2.0 - b
    };
    0.5 * (b * 2.0
        + (c - a) * f
        + (a * 2.0 - b * 5.0 + c * 4.0 - d) * (f * f)
        + (b * 3.0 - a - c * 3.0 + d) * (f * f * f))
}
