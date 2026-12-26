//! Intersect horizontal beds with the two families of lattice edges. Select
//! one crossing per staggered joint cell, facing down the local gradient.
use crate::place::pack;
use og_api::wire::{self, OutcropBlocks, OutcropDesc};
use og_core::glam::{Vec2, Vec3};
use og_core::math::{atan2, sin_cos};
use og_core::rng::Rng;
use og_worldgen::place::Placed;
use std::collections::BTreeSet;

/// A block's least and most width, height and depth, as shares of the joint,
/// the bed and the joint.
const BLOCK: [[f32; 2]; 3] = [[1.08, 1.86], [1.18, 1.83], [0.66, 1.38]];
/// The steps that spread points evenly over a cube: the powers of the root of
/// x⁴ = x + 1 (Roberts 2018, the R3 sequence).
const SPREAD: [f32; 3] = [0.819_172_5, 0.671_043_6, 0.549_700_5];

/// Whether a block of half extents `half` (across, deep), turned by the sine
/// and cosine `turn` about `at`, reaches into a channel.
fn in_channel(channels: &[[Vec3; 2]], at: Vec2, half: Vec2, [s, c]: [f32; 2]) -> bool {
    let local = |p: Vec3| {
        let p = p.truncate() - at;
        Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c)
    };
    let outside = |p: Vec2| (p.abs() - half).max(Vec2::ZERO).length();
    channels.iter().any(|&[a, b]| {
        let wide = 0.5 * a.z.max(b.z);
        let (a, b) = (local(a), local(b));
        let far = half.length() + wide;
        if a.min(b).cmpgt(Vec2::splat(far)).any() || a.max(b).cmplt(Vec2::splat(-far)).any() {
            return false;
        }
        let along = b - a;
        let to_segment = |p: Vec2| {
            let t = ((p - a).dot(along) / along.length_squared().max(1e-8)).clamp(0., 1.);
            p.distance(a + t * along)
        };
        // Where the course enters and leaves the block, if it crosses it.
        let (mut enter, mut leave) = (0f32, 1f32);
        for k in 0..2 {
            if along[k].abs() < 1e-9 {
                if a[k].abs() > half[k] {
                    leave = -1.;
                }
            } else {
                let (u, v) = ((-half[k] - a[k]) / along[k], (half[k] - a[k]) / along[k]);
                enter = enter.max(u.min(v));
                leave = leave.min(u.max(v));
            }
        }
        enter <= leave
            || outside(a).min(outside(b)) < wide
            || [[1., 1.], [1., -1.], [-1., 1.], [-1., -1.]]
                .iter()
                .any(|&q| to_segment(half * Vec2::from(q)) < wide)
    })
}

/// Raises the samples under such a block to 1, falling to 0 a sample's
/// spacing out from it.
fn cover(covered: &mut [f32], cols: usize, spacing: Vec2, at: Vec2, half: Vec2, [s, c]: [f32; 2]) {
    let far = Vec2::splat(half.length()) + spacing;
    let most = Vec2::new(cols as f32, (covered.len() / cols) as f32) - 1.;
    let low = ((at - far) / spacing).ceil().clamp(Vec2::ZERO, most);
    let high = ((at + far) / spacing).floor().clamp(Vec2::ZERO, most);
    for z in low.y as usize..=high.y as usize {
        for x in low.x as usize..=high.x as usize {
            let p = Vec2::new(x as f32, z as f32) * spacing - at;
            let local = Vec2::new(p.x * c - p.y * s, p.x * s + p.y * c);
            let out = (local.abs() - half).max(Vec2::ZERO).length();
            let under = &mut covered[z * cols + x];
            *under = under.max(1. - out / spacing.max_element());
        }
    }
}

pub fn og_procgen_outcrop(desc: Option<&[u8]>) -> Result<OutcropBlocks, String> {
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
        || [&d.seepage, &d.buried]
            .into_iter()
            .flatten()
            .any(|m| m.len() != h.len() || m.iter().any(|v| !(0. ..=1.).contains(v)))
    {
        return Err("invalid outcrop grid, bedding, slope, variants, seepage or buried".into());
    }
    if !d.rivers.iter().all(crate::riparian::sound) {
        return Err("invalid outcrop river".into());
    }
    // Each stretch of a course: its ends' x, z and width.
    let channels: Vec<[Vec3; 2]> = (d.rivers.iter())
        .flat_map(|r| r.stations.as_chunks::<9>().0.windows(2))
        .map(|w| [w[0], w[1]].map(|p| Vec3::new(p[0], p[2], p[3])))
        .collect();
    let module = [d.joint, d.bed, d.joint];
    let sizes: Vec<[f32; 3]> = (1..=d.variants)
        .map(|i| {
            std::array::from_fn(|k| {
                let [low, high] = BLOCK[k];
                module[k] * (low + (high - low) * (0.5 + i as f32 * SPREAD[k]).fract())
            })
        })
        .collect();
    let (s, c) = sin_cos(d.slope.to_radians());
    let mut cells = BTreeSet::new();
    let mut blocks = Vec::new();
    let mut covered = vec![0f32; h.len()];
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
                    let key = og_core::hash::hash_words([
                        u64::from(d.seed),
                        cell.x as u64,
                        cell.y as u64,
                        k as u64,
                    ]);
                    let hash = og_core::hash::mix64(key);
                    if let Some(m) = &d.buried
                        && og_core::hash::unit24_of64(og_core::hash::mix64(hash))
                            < m[i] + (m[j] - m[i]) * t
                    {
                        continue;
                    }
                    if blocks.len() == 65536 {
                        return Err("more than 65536 outcrop blocks".into());
                    }
                    let mut rng = Rng::new(hash as u32);
                    let wet = d
                        .seepage
                        .as_ref()
                        .is_some_and(|m| m[i] + (m[j] - m[i]) * t > 0.5);
                    // The turn and the size keep their places in the sequence.
                    rng.next_u32();
                    let angle = atan2(-gradient.x, -gradient.y) + rng.range_f32(-0.31, 0.31);
                    let (s, c) = sin_cos(0.5 * angle);
                    let size: [f32; 3] = std::array::from_fn(|k| {
                        module[k] * rng.range_f32(BLOCK[k][0], BLOCK[k][1])
                    });
                    let half = 0.5 * Vec2::new(size[0], size[2]);
                    if in_channel(&channels, point, half, sin_cos(angle).into()) {
                        continue;
                    }
                    cover(
                        &mut covered,
                        cols,
                        d.spacing,
                        point,
                        half,
                        sin_cos(angle).into(),
                    );
                    // The prototype it stretches least: its texture stretches with it.
                    let stretch = |k: usize| {
                        let by = |a: usize| (size[a] / sizes[k][a]).max(sizes[k][a] / size[a]);
                        by(0).max(by(1)).max(by(2))
                    };
                    let variant = (0..sizes.len())
                        .min_by(|&a, &b| stretch(a).total_cmp(&stretch(b)))
                        .unwrap_or(0);
                    let kind = variant as u32 + u32::from(wet) * d.variants;
                    blocks.push(Placed {
                        at: [point.x.into(), (y - size[1] * 0.54).into(), point.y.into()],
                        rotation: [0., s, 0., c],
                        scale: std::array::from_fn(|k| size[k] / sizes[variant][k]),
                        kind: kind as u16,
                        tags: k as u32,
                    });
                }
            }
        }
    }
    Ok(OutcropBlocks {
        placement: pack(&blocks, [0.; 3], 0.),
        sizes: sizes.concat(),
        covered,
    })
}
