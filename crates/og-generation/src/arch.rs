//! Two stone profiles, with the ring cut on radial planes and a joint
//! taken out on either side. Keep stable block tags for detached bodies.
use crate::place::pack;
use og_api::wire::{self, ArchDesc, ArchResult, ShapePoints};
use og_core::glam::Vec2;
use og_core::math::sin_cos;
use og_core::rng::Rng;
use og_worldgen::place::Placed;
use std::f32::consts::PI;

pub fn og_procgen_arch(desc: Option<&[u8]>) -> Result<ArchResult, String> {
    let d: ArchDesc = wire::decode(desc, "desc")?;
    if ![d.span, d.rise, d.thickness, d.depth]
        .iter()
        .all(|v| (0.01..=1000.).contains(v))
        || !(1..=128).contains(&d.courses)
        || !(3..=255).contains(&d.wedges)
        || d.wedges.is_multiple_of(2)
        || !(0. ..=1.).contains(&d.ruin)
    {
        return Err(
            "arch needs dimensions 0.01..1000, 1..128 courses, 3..255 odd wedges and ruin in 0..1"
                .into(),
        );
    }
    let r = d.span * 0.5;
    let pitch = PI / d.wedges as f32;
    let course = d.rise / d.courses as f32;
    if !(0. ..0.5 * (r * pitch).min(course).min(d.thickness)).contains(&d.joint) {
        return Err(
            "arch joint must be nonnegative and less than half the smallest block dimension".into(),
        );
    }
    let (s, c) = sin_cos(0.5 * (pitch - d.joint / r));
    let mid = r + d.thickness * 0.5;
    let profile = |bottom: f32, top: f32, lo: f32, hi: f32| ShapePoints {
        shape: vec![
            Vec2::new(-bottom, lo),
            Vec2::new(bottom, lo),
            Vec2::new(top, hi),
            Vec2::new(-top, hi),
        ],
        holes: Vec::new(),
    };
    let half = d.thickness * 0.5;
    let h = (course - d.joint) * 0.5;
    let profiles = vec![
        profile(half, half, -h, h),
        profile(r * s / c, (r + d.thickness) * s / c, -half, half),
    ];
    let mut rng = Rng::new(d.seed);
    let bias = rng.range_f32(-0.42, 0.42);
    let mut standing = Vec::new();
    let mut detached = Vec::new();
    let mut add = |x: f32, y: f32, angle: f32, kind: u16, rank: f32| {
        let (s, c) = sin_cos(angle * 0.5);
        let scale = rng.range_f32(0.96, 1.04);
        let block = Placed {
            at: [x.into(), y.into(), f64::from(-d.depth * scale * 0.5)],
            rotation: [0., 0., s, c],
            scale: [1., 1., scale],
            kind,
            tags: (standing.len() + detached.len()) as u32,
        };
        if rank <= d.ruin {
            detached.push(block);
        } else {
            standing.push(block);
        }
    };
    let half_ring = d.wedges / 2;
    let count = (d.courses + half_ring) as f32;
    add(0., d.rise + mid, 0., 1, 0.5 / (2. * count + 1.));
    for side in [-1., 1.] {
        for i in 0..(half_ring + d.courses) {
            let t = (i as f32 + 1.) / (count + 0.5);
            let rank = t + side * bias * t * (1. - t);
            if i < half_ring {
                let angle = side * (i + 1) as f32 * pitch;
                let (s, c) = sin_cos(angle);
                add(-mid * s, d.rise + mid * c, angle, 1, rank);
            } else {
                add(
                    -side * mid,
                    d.rise - (i - half_ring) as f32 * course - course * 0.5,
                    0.,
                    0,
                    rank,
                );
            }
        }
    }
    Ok(ArchResult {
        profiles,
        depth: d.depth,
        standing: pack(&standing, [0.; 3], 0.),
        detached: pack(&detached, [0.; 3], 0.),
    })
}
