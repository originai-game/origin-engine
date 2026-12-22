//! Material coordinates belong to the uncut solid, never to a face's bounding box.
use super::{Grain, SurfaceDesc, SurfacePattern};
use og_api::wire::{MaterialCut, MaterialPoint};
use og_core::glam::{DMat3, DVec3, Vec3};
use og_core::math::{sin, smoothstep};
use og_core::noise::{perlin3_periodic, worley3_periodic};
use std::f32::consts::TAU;

/// Lattice cells before an octave repeats: 9 m for the finest, a kilometre
/// for the broadest. Positions are reduced to it in f64, so the f32 step stays
/// under 1/2048 of a cell at any distance from the anchor.
const PERIOD: u32 = 4096;

/// Turns the noise lattice off the solid's axes, where most faces are cut: a
/// face along a lattice plane shows its cells as rows.
const TURN: DMat3 = DMat3::from_cols(
    DVec3::new(2. / 7., 3. / 7., 6. / 7.),
    DVec3::new(3. / 7., -6. / 7., 2. / 7.),
    DVec3::new(6. / 7., 2. / 7., -3. / 7.),
);

pub(super) struct Section {
    start: DVec3,
    du: DVec3,
    dv: DVec3,
    /// A bent face's corners, each with the columns walked to it.
    outline: Vec<(f64, DVec3)>,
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
            || offset.length() + f64::from(d.size.length()) > 1e6
            || !c.quaternion.is_normalized()
            || !c.u.is_normalized()
            || !c.v.is_normalized()
            || c.u.dot(c.v).abs() > 1e-5
        {
            return Err("cut requires a unit quaternion, orthonormal axes and a face within 1000 km of its material anchor".into());
        }
        let r = c.quaternion.as_dquat().normalize().conjugate();
        let intervals = f64::from(d.side - 1);
        let (x, y) = (r * c.u.as_dvec3(), r * c.v.as_dvec3().cross(c.u.as_dvec3()));
        let mut outline: Vec<(f64, DVec3)> = Vec::with_capacity(c.outline.len());
        for q in &c.outline {
            let q = x * f64::from(q.x) + y * f64::from(q.y);
            let walked = outline.last().map_or(0., |&(s, p)| s + p.distance(q));
            if outline.last().is_some_and(|&(s, _)| walked <= s) || !walked.is_finite() {
                return Err("a cut's outline must not repeat a point".into());
            }
            outline.push((walked, q));
        }
        if let Some(&(length, _)) = outline.last() {
            let width = f64::from(d.size.x);
            if (length - width).abs() > 1e-3 * width {
                return Err(format!(
                    "a cut's size.x must be its outline's length, {length:.4} m"
                ));
            }
            for (s, _) in &mut outline {
                *s *= intervals / length;
            }
        }
        Ok(Self {
            outline,
            start: r * offset,
            du: r * c.u.as_dvec3() * f64::from(d.size.x) / intervals,
            dv: r * c.v.as_dvec3() * f64::from(d.size.y) / intervals,
        })
    }

    pub(super) fn point(&self, x: f64, y: f64) -> DVec3 {
        // Beyond either end a bent face runs on straight.
        let along = if self.outline.is_empty() {
            self.du * x
        } else {
            let i = self
                .outline
                .partition_point(|p| p.0 <= x)
                .clamp(1, self.outline.len() - 1);
            let ((s, p), (t, q)) = (self.outline[i - 1], self.outline[i]);
            p.lerp(q, (x - s) / (t - s))
        };
        self.start + along + self.dv * y
    }
}

fn wrap(q: DVec3) -> Vec3 {
    let period = f64::from(PERIOD);
    let q = TURN * q;
    (q - (q / period).floor() * period).as_vec3()
}

pub(super) fn sample(d: &SurfaceDesc, p: DVec3) -> Grain {
    let noise = |key, q: DVec3| {
        let q = wrap(q);
        perlin3_periodic(d.seed ^ key, q.x, q.y, q.z, PERIOD, PERIOD, PERIOD)
    };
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
            let axis = DVec3::Y * p.y;
            let x = p.x + 0.011 * f64::from(noise(14, axis * 1.9));
            let z = p.z + 0.009 * f64::from(noise(15, axis * 2.4));
            // A leaning trunk lays wider rings on one side of the pith.
            let radius = (x * x + z * z).sqrt()
                + 0.23 * x
                + 0.09 * z
                + 0.004 * f64::from(noise(21, DVec3::new(p.x, p.y * 0.3, p.z) * 11.))
                + 0.0005 * f64::from(grain);
            // Good and lean years belong to the tree, not to the face. The
            // two terms never outrun the mean, so no ring turns back.
            let year = radius * 124.;
            let phase = year
                + 2.1 * f64::from(noise(22, DVec3::X * year * 0.21))
                + 0.45 * f64::from(noise(23, DVec3::X * year * 0.59));
            let season = (phase - phase.floor()) as f32;
            // Summer wood darkens gradually and stops at the winter.
            let late = smoothstep(0.28, 0.86, season) * (1. - smoothstep(0.88, 1., season));
            let lean = 0.5 + 0.5 * noise(24, DVec3::X * phase.floor() * 0.37);
            let late = late * (0.45 + 0.8 * lean);
            let fibre = noise(16, DVec3::new(x * 388., p.y * 6., z * 388.));
            let split = age * smoothstep(0.33, 0.61, fibre + 0.2 * grain);
            let value = 0.98 - 0.4 * late + 0.3 * fibre + 0.2 * drift - 0.5 * split;
            // Light and rain bleach the pigment towards a straw grey as bright.
            let base = [d.color.r, d.color.g, d.color.b];
            let grey = 0.3 * base[0] + 0.55 * base[1] + 0.15 * base[2];
            let straw = [0.92, 0.98, 0.66];
            let bleach = age * (0.62 + 0.3 * drift - 0.24 * late);
            matte(
                0.47 + 0.09 * late + 0.18 * fibre + 0.05 * fine - 0.31 * split,
                std::array::from_fn(|i| {
                    value * (1. + bleach * (straw[i] * grey / base[i].max(1e-4) - 1.))
                }),
                0.49 + 0.08 * fine + 0.21 * age - 0.07 * late,
            )
        }
        SurfacePattern::Brick => {
            let row = (p.y + f64::from(0.002 * grain + 0.0008 * fine)) / 0.075;
            let shift = 0.5 * row.floor().rem_euclid(2.);
            let col = p.x / 0.225 + shift + f64::from(0.007 * grain);
            let depth = p.z / 0.1125 + f64::from(0.009 * fine);
            let edge = |v: f64| (v - v.round()).abs() as f32;
            let distance = (edge(col) * 0.225)
                .min(edge(depth) * 0.1125)
                .min(edge(row) * 0.075);
            let face = smoothstep(0.0025, 0.0075, distance - age * 0.003 * fine.abs());
            let cell = noise(17, DVec3::new(col, row, depth).floor() * 0.713 + 0.37);
            let sand = noise(25, p * 463.);
            let clay = 0.9 + 0.6 * cell + 0.12 * drift + 0.09 * grain + 0.13 * fine + 0.15 * sand;
            // Lime mortar has its own colour, whatever clay it lies between.
            let lime = 0.86 + 0.1 * grain + 0.12 * fine + 0.16 * sand - 0.24 * age;
            let mortar = [
                0.36 / d.color.r.max(1e-3),
                0.335 / d.color.g.max(1e-3),
                0.29 / d.color.b.max(1e-3),
            ];
            matte(
                0.42 + face * (0.17 + 0.04 * cell) + 0.004 * fine + 0.009 * sand,
                mortar.map(|t| t * lime * (1. - face) + clay * face),
                0.92 - 0.1 * face + 0.06 * fine,
            )
        }
        SurfacePattern::Metal => {
            let brush = noise(18, p * DVec3::new(5., 467., 89.));
            let ridge = d
                .cut
                .as_ref()
                .and_then(|c| c.stock)
                .map_or(f32::INFINITY, |stock| {
                    // Distance to the nearest pair of perpendicular stock faces.
                    let mut gap = (stock.as_dvec3() - p.abs()).abs().to_array();
                    gap.sort_unstable_by(f64::total_cmp);
                    (gap[0] * gap[0] + gap[1] * gap[1]).sqrt() as f32
                });
            // Handling keeps stretches of the ridge bright. Water held just inside it, and
            // in each pit, starts a scab that spreads and darkens with age.
            let worn = smoothstep(0.02, 0.4, noise(35, p * 9.));
            let edge = worn * (1. - smoothstep(0.0003, 0.0015 + 0.007 * grain.abs(), ridge));
            let margin = 1. - smoothstep(0., (0.045 + 0.075 * drift).max(0.004), ridge);
            let bend = DVec3::new(
                noise(32, p * 61.).into(),
                noise(33, p * 61.).into(),
                noise(34, p * 61.).into(),
            );
            let q = wrap(p * 29. + 0.42 * bend + 0.12 * f64::from(fine));
            let pits = worley3_periodic(d.seed ^ 26, q.x, q.y, q.z, PERIOD, PERIOD, PERIOD);
            let depth = (pits.cell >> 16) as f32 / 65535.;
            let pit = smoothstep(0.42, 0.95, depth) * (1. - smoothstep(0.03, 0.17, pits.f1));
            let reach = 0.2 + 0.55 * depth;
            let scab = (depth - 0.2).max(0.)
                * (1. - smoothstep(0.25 * reach, reach, pits.f1))
                * smoothstep(0., 0.2, pits.edge());
            let bloom = drift + 0.5 * noise(27, p * 13.);
            let spread = age * (0.5 + 0.62 * margin + 0.85 * scab + 0.6 * bloom)
                + age * (0.16 * grain + 0.2 * fine);
            let oxide = (1. - edge) * smoothstep(0.42, 0.6, spread);
            let mature = smoothstep(0.55, 0.98, spread + 0.12 * grain);
            let pit = pit * age * (1. - edge);
            let polish = 0.98 + 0.22 * brush - 0.3 * pit;
            // A thin young stain is orange, the thick scale behind it brown.
            let young = [0.235, 0.112, 0.055];
            let scale = [0.085, 0.046, 0.032];
            // The stain colours the metal before it hides it. Turning both at
            // once would ring each patch with a pale, bright dielectric.
            let stain = smoothstep(0., 0.5, oxide);
            let cover = smoothstep(0.45, 1., oxide);
            let dust = 1. + 0.4 * fine + 0.25 * grain;
            Grain {
                height: 0.5 + 0.044 * brush + oxide * (0.07 + 0.12 * mature + 0.11 * fine)
                    - 0.36 * pit,
                tint: std::array::from_fn(|i| {
                    let rust = young[i] + mature * (scale[i] - young[i]);
                    polish * (1. - stain) + rust * dust * stain
                }),
                roughness: 0.26 + 0.2 * brush + (0.42 + 0.16 * mature) * oxide - 0.12 * edge * age,
                metal: 1. - cover,
            }
        }
        _ => {
            let bend = f64::from(0.033 * drift + 0.004 * grain);
            // Thick and thin beds, some of them too faint to see.
            let bed = (p.y + 0.23 * p.x - 0.14 * p.z + bend) * 27.;
            let bed = bed + 2.2 * f64::from(noise(36, DVec3::X * bed * 0.19));
            let lamina = sin(TAU * (bed - bed.floor()) as f32 + 0.6 * grain)
                * smoothstep(-0.15, 0.5, noise(37, p * 3.1));
            // Aperture varies along a fracture and closes between its lenses.
            let aperture = smoothstep(-0.12, 0.62, noise(28, p * 6.7) + 0.3 * noise(29, p * 23.));
            let seam = (noise(19, p * 5.9) + 0.37 * drift + 0.06 * grain + 0.02 * fine).abs();
            let hair = (noise(30, p * 17.) + 0.09 * grain).abs();
            // A wide lens would show as a blob where it meets the face at a low angle.
            let width = 0.004 + 0.022 * aperture * aperture;
            let vein = smoothstep(0., 0.16, aperture)
                * (1. - smoothstep(0.35 * width, width, seam))
                + 0.35 * smoothstep(0.1, 0.45, drift) * (1. - smoothstep(0.004, 0.022, hair));
            let vein = vein.min(1.);
            let grit = 0.55 * fine + 0.6 * noise(31, p * 131.);
            let pit = smoothstep(0.3, 0.66, grain - 0.5 * grit);
            let value = 0.94 + 0.26 * drift + 0.14 * lamina + 0.3 * grain + 0.32 * grit - 0.3 * pit;
            matte(
                0.51 + 0.11 * drift + 0.04 * lamina + 0.07 * grain + 0.06 * grit + 0.065 * vein
                    - (0.08 + 0.12 * age) * pit,
                [
                    value + 0.46 * vein,
                    value + 0.53 * vein,
                    value + 0.61 * vein,
                ],
                0.76 + 0.11 * grit - 0.23 * vein + 0.13 * pit,
            )
        }
    }
}
