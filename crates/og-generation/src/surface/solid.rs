//! Material coordinates belong to the uncut solid, never to a face's bounding box.
use super::{Grain, SurfaceDesc, SurfacePattern};
use og_api::wire::{MaterialCut, MaterialPoint};
use og_core::glam::{DVec3, Vec3};
use og_core::math::{sin, smoothstep};
use og_core::noise::perlin3;
use std::f32::consts::TAU;

pub(super) struct Section {
    start: DVec3,
    du: DVec3,
    dv: DVec3,
}

impl Section {
    pub(super) fn new(c: &MaterialCut, d: &SurfaceDesc) -> Result<Self, String> {
        if !matches!(
            d.pattern,
            SurfacePattern::Stone
                | SurfacePattern::Wood
                | SurfacePattern::Metal
                | SurfacePattern::Brick
        ) || d.bands != 0
        {
            return Err(
                "a solid cut requires stone, wood, metal or brick and continuous pigment".into(),
            );
        }
        let position = |p: &MaterialPoint| DVec3::new(p.x, p.y, p.z);
        let offset = position(&c.corner) - position(&c.anchor);
        if c.stock.is_some_and(|s| {
            d.pattern != SurfacePattern::Metal || !s.is_finite() || s.min_element() <= 0.
        }) {
            return Err("stock requires positive half dimensions and a metal cut".into());
        }
        if !offset.is_finite()
            || offset.length() + f64::from(d.size.length()) > 8192.
            || !c.rotation.is_normalized()
            || !c.u.is_normalized()
            || !c.v.is_normalized()
            || c.u.dot(c.v).abs() > 1e-5
        {
            return Err("cut requires a unit rotation, orthonormal axes and a face within 8192 m of its material anchor".into());
        }
        let r = c.rotation.as_dquat().normalize().conjugate();
        let intervals = f64::from(d.side - 1);
        Ok(Self {
            start: r * offset,
            du: r * c.u.as_dvec3() * f64::from(d.size.x) / intervals,
            dv: r * c.v.as_dvec3() * f64::from(d.size.y) / intervals,
        })
    }

    pub(super) fn point(&self, x: f64, y: f64) -> Vec3 {
        (self.start + self.du * x + self.dv * y).as_vec3()
    }
}

pub(super) fn sample(d: &SurfaceDesc, p: Vec3) -> Grain {
    let noise = |key, q: Vec3| perlin3(d.seed ^ key, q.x, q.y, q.z);
    let drift = noise(11, p * 4.3);
    let grain = noise(12, p * 47.1);
    let fine = noise(13, p * 253.7);
    let age = d.weathering;
    let matte = |height, tint, roughness| Grain {
        height,
        tint,
        roughness,
        metal: 0.,
    };
    match d.pattern {
        SurfacePattern::Wood => {
            // Growth rings curve around a wandering pith. Fine fibres run parallel to it.
            let axis = Vec3::Y * p.y;
            let x = p.x + 0.011 * noise(14, axis * 1.9);
            let z = p.z + 0.009 * noise(15, axis * 2.4);
            let radius = (x * x + z * z).sqrt() + 0.005 * drift + 0.0008 * grain;
            let late = smoothstep(
                0.1,
                0.98,
                sin(TAU * (radius * 94. + 0.23 * sin(radius * 96.))),
            );
            let fibre = noise(16, Vec3::new(x * 388., p.y * 6., z * 388.));
            let split = age * smoothstep(0.33, 0.61, fibre + 0.2 * grain);
            let value = 1.16 - 0.43 * late + 0.42 * fibre + 0.16 * drift - 0.5 * split;
            matte(
                0.47 + 0.09 * late + 0.18 * fibre + 0.05 * fine - 0.31 * split,
                [value, value * (1. - 0.19 * late), value * (0.8 + 0.3 * age)],
                0.49 + 0.08 * fine + 0.21 * age - 0.07 * late,
            )
        }
        SurfacePattern::Brick => {
            let row = (p.y + 0.002 * grain + 0.0008 * fine) / 0.075;
            let shift = 0.5 * row.floor().rem_euclid(2.);
            let col = p.x / 0.225 + shift + 0.007 * grain;
            let depth = p.z / 0.1125 + 0.009 * fine;
            let edge = |v: f32| (v - v.round()).abs();
            let distance = (edge(col) * 0.225)
                .min(edge(depth) * 0.1125)
                .min(edge(row) * 0.075);
            let face = smoothstep(0.003, 0.007, distance - age * 0.004 * fine.abs());
            let cell = noise(17, Vec3::new(col, row, depth).floor() * 0.713 + 0.37);
            let clay = 0.91 + 0.58 * cell + 0.23 * grain + 0.32 * fine;
            matte(
                0.18 + face * (0.57 + 0.15 * cell) + 0.038 * fine,
                [1., 1.85, 2.6].map(|t| t * (0.66 + 0.24 * fine) * (1. - face) + clay * face),
                0.92 - 0.19 * face + 0.12 * fine,
            )
        }
        SurfacePattern::Metal => {
            let brush = noise(18, p * Vec3::new(5., 467., 89.));
            let pit = smoothstep(0.21, 0.57, grain + 0.45 * fine);
            let edge = d.cut.as_ref().and_then(|c| c.stock).map_or(0., |stock| {
                // Distance to the nearest pair of perpendicular stock faces.
                let mut gap = (stock - p.abs()).abs().to_array();
                gap.sort_unstable_by(f32::total_cmp);
                1. - smoothstep(
                    0.001,
                    0.014 + 0.006 * grain,
                    (gap[0] * gap[0] + gap[1] * gap[1]).sqrt(),
                )
            });
            let oxide = (1. - edge)
                * smoothstep(0.43, 0.8, age * (0.82 + drift + 0.38 * pit + 0.26 * fine));
            let pit = pit * (1. - edge);
            let polish = 0.98 + 0.22 * brush - 0.24 * age * pit;
            Grain {
                height: 0.52 + 0.044 * brush + oxide * (0.11 + 0.16 * fine) - 0.39 * age * pit,
                tint: [0.46, 0.135, 0.034].map(|c| polish * (1. - oxide) + c * oxide),
                roughness: 0.26 + 0.2 * brush + 0.55 * oxide - 0.12 * edge * age,
                metal: 1. - oxide,
            }
        }
        _ => {
            let bed = p.y + 0.23 * p.x - 0.14 * p.z + 0.033 * drift + 0.004 * grain;
            let lamina = sin(TAU * bed * 27. + 0.6 * grain);
            let vein = 1.
                - smoothstep(
                    0.01,
                    0.069,
                    (noise(19, p * 7.3) + 0.37 * drift + 0.07 * grain).abs(),
                );
            let pit = smoothstep(0.28, 0.61, grain - 0.47 * fine);
            let value =
                0.94 + 0.26 * drift + 0.14 * lamina + 0.37 * grain + 0.28 * fine - 0.35 * pit;
            matte(
                0.51 + 0.11 * drift + 0.04 * lamina + 0.14 * grain + 0.1 * fine + 0.065 * vein
                    - (0.15 + 0.19 * age) * pit,
                [
                    value + 0.46 * vein,
                    value + 0.53 * vein,
                    value + 0.61 * vein,
                ],
                0.76 + 0.11 * fine - 0.23 * vein + 0.13 * pit,
            )
        }
    }
}
