// Advanced Terrain Erosion Filter and Phacelle Noise copyright (c) 2025 Rune Skovbo Johansen
// Converted to burstable C# by Luke Mitchell, 2026
// This Source Code Form is subject to the terms of the Mozilla Public
// License, v. 2.0. If a copy of the MPL was not distributed with this
// file, You can obtain one at https://mozilla.org/MPL/2.0/.

use og_core::glam::Vec2;
use og_core::hash::mix64;
use og_core::math::{exp, sin_cos};
use std::f32::consts::{FRAC_PI_2, TAU};

const CELL: f32 = 0.8;

// Blend stripe phases from jittered cells. A cell outside the 4x4 footprint
// cannot reach the sample even with the full half-cell of jitter.
fn phacelle(p: Vec2, side: Vec2, seed: u32) -> Vec2 {
    let grid = p.floor();
    let frac = p - grid;
    let mut phase = Vec2::ZERO;
    let mut sum = 0.0;
    for x in -1..=2 {
        for y in -1..=2 {
            let id = ((grid.x as i64 + x) as u64) << 32 | (grid.y as i64 + y) as u32 as u64;
            let bits = mix64(id ^ u64::from(seed));
            let jitter = Vec2::new(bits as u32 as f32, (bits >> 32) as f32) / 4294967296.0 - 0.5;
            let d = frac - Vec2::new(x as f32, y as f32) - jitter;
            let r2 = d.length_squared();
            if r2 >= 2.25 {
                continue;
            }
            let weight = (exp(-2.0 * r2) - 0.01111).max(0.0);
            let (sin, cos) = sin_cos(d.dot(side) + FRAC_PI_2);
            sum += weight;
            phase += Vec2::new(cos, sin) * weight;
        }
    }
    phase / phase.length().max(0.5 * sum)
}

fn ease(t: f32) -> f32 {
    let v = 1.0 - t.clamp(0.0, 1.0);
    1.0 - v * v
}

fn rounded(t: f32, width: f32) -> f32 {
    ease(if t >= width {
        t - 0.5 * width
    } else {
        0.5 * t * t / width
    })
}

/// Height delta and signed ridge map. Keep the direction at full strength
/// even where the visible stripes fade into a larger ridge or crease.
pub(super) fn sample(
    p: Vec2,
    slope: Vec2,
    seed: u32,
    scale: f32,
    strength: f32,
    octaves: u32,
) -> (f32, f32) {
    let grade = slope.length();
    if grade == 0.0 {
        return (0.0, 0.0);
    }
    let mut direction = slope.lerp(slope / grade * 0.55, 0.5);
    let mut frequency = 1.0 / (scale * CELL);
    let mut amplitude = strength * scale;
    let mut mask = rounded(grade * 1.6, 0.28);
    let mut ridge_mask = ease(grade * 2.0);
    let (mut delta, mut target, mut ridge) = (0.0, 0.0, 0.0);
    for _ in 0..octaves {
        let side = direction.normalize_or_zero().perp() * (CELL * TAU);
        let wave = phacelle(p * frequency, side, seed);
        direction -= side * (frequency * wave.y.signum() * amplitude);
        target += (wave.x - target) * mask;
        delta += target * amplitude;
        mask = ease(mask) * rounded(wave.y.abs() * 1.3, 0.38 - 0.2 * wave.x);
        ridge += (wave.x - ridge) * ridge_mask;
        ridge_mask *= ease(wave.y.abs() * 1.25);
        frequency *= 2.0;
        amplitude *= 0.46;
    }
    (delta, ridge * (1.0 - ridge_mask))
}
