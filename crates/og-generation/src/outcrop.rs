//! Intersect horizontal beds with the two families of lattice edges. Select
//! one crossing per staggered joint cell, facing down the local gradient.
use crate::place::pack;
use og_api::wire::{self, OutcropDesc, PlaceResult};
use og_core::glam::Vec2;
use og_core::math::{atan2, sin_cos};
use og_core::rng::Rng;
use og_worldgen::place::Placed;
use std::collections::BTreeSet;

pub fn og_procgen_outcrop(desc: Option<&[u8]>) -> Result<PlaceResult, String> {
    let d: OutcropDesc = wire::decode(desc, "desc")?;
    let h = &d.heights;
    let cols = d.columns as usize;
    if !(2..=4097).contains(&cols)
        || !h.len().is_multiple_of(cols)
        || !(2..=4097).contains(&(h.len() / cols))
        || h.len() > 4_194_304
        || h.iter().any(|v| !v.is_finite() || v.abs() > 1e6)
        || ![d.spacing.x, d.spacing.y, d.bed, d.joint]
            .iter()
            .all(|v| (0.01..=1000.).contains(v))
        || !(1..=256).contains(&d.variants)
        || !(1. ..=89.).contains(&d.slope)
        || d.moisture
            .as_ref()
            .is_some_and(|m| m.len() != h.len() || m.iter().any(|v| !(0. ..=1.).contains(v)))
    {
        return Err("invalid outcrop grid, bedding, slope, variants or moisture".into());
    }
    let (s, c) = sin_cos(d.slope.to_radians());
    let mut cells = BTreeSet::new();
    let mut blocks = Vec::new();
    let mut visits = 0;
    for z in 0..h.len() / cols {
        for x in 0..cols {
            let i = z * cols + x;
            let start = Vec2::new(x as f32, z as f32) * d.spacing;
            let dx = if x + 1 < cols {
                h[i + 1] - h[i]
            } else {
                h[i] - h[i - 1]
            };
            let dz = if i + cols < h.len() {
                h[i + cols] - h[i]
            } else {
                h[i] - h[i - cols]
            };
            let gradient = Vec2::new(dx, dz) / d.spacing;
            if gradient.length() * c < s {
                continue;
            }
            for (step, axis) in [(1, Vec2::X), (cols, Vec2::Y)] {
                let j = i + step;
                if j >= h.len() || (step == 1 && x + 1 == cols) {
                    continue;
                }
                let first = (h[i].min(h[j]) / d.bed).ceil() as i32;
                let end = (h[i].max(h[j]) / d.bed).ceil() as i32;
                visits += end - first;
                if visits > 4_194_304 {
                    return Err("too many outcrop crossings".into());
                }
                for k in first..end {
                    let y = k as f32 * d.bed;
                    let t = (y - h[i]) / (h[j] - h[i]);
                    let point = start + axis * d.spacing * t;
                    let shift = og_core::hash::unit24_of64(og_core::hash::mix64(
                        k as u64 ^ u64::from(d.seed),
                    ));
                    let cell = (point / d.joint + Vec2::splat(shift)).floor().as_ivec2();
                    if !cells.insert((cell.x, cell.y, k)) {
                        continue;
                    }
                    if blocks.len() == 65536 {
                        return Err("more than 65536 outcrop blocks".into());
                    }
                    let key = og_core::hash::hash_words([
                        u64::from(d.seed),
                        cell.x as u64,
                        cell.y as u64,
                        k as u64,
                    ]);
                    let mut rng = Rng::new(og_core::hash::mix64(key) as u32);
                    let wet = d
                        .moisture
                        .as_ref()
                        .is_some_and(|m| m[i] + (m[j] - m[i]) * t > 0.5);
                    let kind = rng.next_u32() % d.variants + u32::from(wet) * d.variants;
                    let angle = atan2(-gradient.x, -gradient.y) + rng.range_f32(-0.31, 0.31);
                    let (s, c) = sin_cos(0.5 * angle);
                    let scale = [
                        d.joint * rng.range_f32(1.08, 1.86),
                        d.bed * rng.range_f32(1.18, 1.83),
                        d.joint * rng.range_f32(0.66, 1.38),
                    ];
                    blocks.push(Placed {
                        at: [point.x.into(), (y - scale[1] * 0.54).into(), point.y.into()],
                        rotation: [0., s, 0., c],
                        scale,
                        kind: kind as u16,
                        tags: k as u32,
                    });
                }
            }
        }
    }
    Ok(pack(&blocks, [0.; 3], 0.))
}
