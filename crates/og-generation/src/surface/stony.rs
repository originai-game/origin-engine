//! Loose stones on bare ground: broken, not rounded, of every size from grit
//! to a fist, each turned its own way and lying apart, in crowds and alone,
//! with the soil they lie in open between them.

use super::Grain;
use og_core::hash::splitmix64;
use og_core::math::{Vec2, sin_cos, smoothstep};
use std::f32::consts::TAU;

/// Stones of one size.
struct Size {
    key: u32,
    /// Metres from one place for a stone to the next, whatever the repeat.
    apart: f32,
    /// The share of places that has one where they crowd and where they do not.
    share: [f32; 2],
    /// How high they stand, of the relief.
    stand: f32,
}

const SIZES: [Size; 5] = [
    Size {
        key: 0x51,
        apart: 0.22,
        share: [0.34, 0.06],
        stand: 0.62,
    },
    Size {
        key: 0x52,
        apart: 0.125,
        share: [0.92, 0.35],
        stand: 0.37,
    },
    Size {
        key: 0x53,
        apart: 0.055,
        share: [0.95, 0.55],
        stand: 0.15,
    },
    Size {
        key: 0x54,
        apart: 0.029,
        share: [0.92, 0.6],
        stand: 0.05,
    },
    Size {
        key: 0x55,
        apart: 0.016,
        share: [0.8, 0.6],
        stand: 0.02,
    },
];

/// The corners a stone is broken to.
const FACES: u32 = 6;

/// A number from 0 to 1 out of `lot`, another for each `k`.
fn own(lot: u64, k: u32) -> f32 {
    (splitmix64(lot ^ u64::from(k).wrapping_mul(0x9e37_79b9_7f4a_7c15)) >> 40) as f32
        / (1u32 << 24) as f32
}

/// The highest stone over a point.
#[derive(Clone, Copy, Default)]
struct Over {
    height: f32,
    /// 0 off it, 1 on it.
    on: f32,
    lot: u64,
    /// 1 when it is among the smallest: of the rock the soil is of.
    grit: f32,
}

/// The ground at `u`, `v` of a repeat of `size` metres. `crowd` (-1 to 1) is
/// how thick the stones lie there, `loose` and `fine` the soil's own noise,
/// `age` how far the stones are worn and varnished.
pub(super) fn sample(
    seed: u32,
    [u, v]: [f32; 2],
    size: Vec2,
    crowd: f32,
    [loose, fine]: [f32; 2],
    age: f32,
) -> Grain {
    let crowd = smoothstep(-0.28, 0.32, crowd);
    let (mut over, mut shade) = (Over::default(), 0.0f32);
    for s in &SIZES {
        let n = [size.x, size.y].map(|m| (m / s.apart).round().max(1.0));
        let (x, y) = (u * n[0], v * n[1]);
        let (i, j) = (x.floor(), y.floor());
        let share = s.share[1] + (s.share[0] - s.share[1]) * crowd;
        for k in 0..9 {
            let cell = [i + (k % 3) as f32 - 1.0, j + (k / 3) as f32 - 1.0];
            let [cx, cy] = [cell[0].rem_euclid(n[0]), cell[1].rem_euclid(n[1])];
            let place = (cx as u64) << 20 | cy as u64;
            let lot = splitmix64(u64::from(seed ^ s.key) << 40 ^ place);
            if own(lot, 0) > share {
                continue;
            }
            // Few are as large as their size allows.
            let big = own(lot, 1);
            let long = 0.2 + 0.32 * big * big;
            let short = long * (0.66 + 0.32 * own(lot, 2));
            let (sin, cos) = sin_cos(TAU * own(lot, 3));
            let at = [x - cell[0] - own(lot, 4), y - cell[1] - own(lot, 5)];
            if at[0] * at[0] + at[1] * at[1] > 1.7 * long * long {
                continue;
            }
            let p = [
                (at[0] * cos + at[1] * sin) / long,
                (at[1] * cos - at[0] * sin) / short,
            ];
            // Broken sides, their corners a little worn.
            let flat = (0..FACES).fold(0.0f32, |m, f| {
                let turn = (f as f32 + 0.7 * (own(lot, 10 + f) - 0.5)) / FACES as f32;
                let (s, c) = sin_cos(TAU * turn);
                m.max((p[0] * c + p[1] * s) / (0.72 + 0.26 * own(lot, 20 + f)))
            });
            let round = (p[0] * p[0] + p[1] * p[1]).sqrt();
            let away = flat + (round - flat) * (0.25 + 0.3 * age) + 0.05 * fine;
            // A small one shades little.
            let dim = (0.06 + 1.7 * s.stand).min(1.0);
            shade = shade.max(dim * (1.0 - smoothstep(0.96, 1.22, away)));
            let on = 1.0 - smoothstep(0.93, 1.0, away);
            if on <= 0.0 {
                continue;
            }
            // Its top is a face too, sloping some way of its own.
            let slope = [own(lot, 6) - 0.5, own(lot, 7) - 0.5];
            let top = 0.8 + 0.5 * (slope[0] * p[0] + slope[1] * p[1]);
            // Steepest where it goes into the soil, as no mound is, but no
            // steeper than the ground's triangles can follow.
            let flank = ((away - 0.25 - 0.2 * own(lot, 8)) / 0.6).clamp(0.0, 1.0);
            let side = 1.0 - flank * flank * flank;
            let height = s.stand * (0.5 + 1.1 * long) * side * top;
            if height > over.height {
                over = Over {
                    height,
                    on,
                    lot,
                    grit: 1.0 - smoothstep(0.04, 0.2, s.stand),
                };
            }
        }
    }
    let Over {
        height,
        on,
        lot,
        grit,
    } = over;
    // Stones of several rocks: most darker than the soil with varnish, or none
    // would show with the sun behind one, and a few pale.
    let kind = own(lot, 30);
    let dark = smoothstep(0.24, 0.9, kind) * (0.36 + 0.3 * age) * (1.0 - 0.7 * grit);
    let pale = 0.5 * (1.0 - smoothstep(0.1, 0.16, kind));
    let value = 0.64 + 0.36 * own(lot, 31) + 0.3 * grit + pale - dark + 0.1 * fine;
    let warm = 0.34 * (own(lot, 32) - 0.62) * (1.0 - 0.5 * grit);
    let stone = [value * (1.0 + warm), value, value * (1.0 - warm)];
    let soil = (1.12 + 0.2 * loose + 0.25 * fine) * (1.0 - 0.5 * shade);
    Grain {
        height: 0.31 + 0.03 * loose + 0.01 * fine + height * on,
        tint: stone.map(|c| soil + (c - soil) * on),
        roughness: 0.96 - 0.14 * on + 0.06 * fine,
        metal: 0.0,
    }
}
