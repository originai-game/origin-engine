//! The aurora's curtains: each a curve along the auroral oval, folded by
//! travelling waves and curled in a breakup, about the viewer.

use super::*;

/// One curtain's curve: the control points of a uniform quadratic B-spline
/// (a segment between the midpoints of each two neighbours, the shared one
/// its middle control point), as `map.rs` writes them.
pub(super) struct Curtain {
    /// Per point: x and z about the viewer (km), the brightness, the
    /// characteristic energy (keV).
    pub points: Vec<[f32; 4]>,
    /// Per point: the strip's coordinate along (periods), split into its
    /// whole and its fraction so half floats keep it to a few metres.
    pub along: Vec<[f32; 4]>,
}

impl Aurora {
    /// The curtains at `seconds` of the clock, about a viewer at `viewer`
    /// (world x and z, km), `points` control points each.
    pub(super) fn curtains(&self, seconds: f64, viewer: Vec2, points: usize) -> Vec<Curtain> {
        let activity = self.activity.clamp(0.0, 1.0);
        let count = self.curtains.clamp(1, MAX_CURTAINS as u32) as usize;
        let t = seconds * f64::from(self.speed.max(0.0));
        let toward = glam::Quat::from_rotation_y((self.direction - 90.0).to_radians()) * Vec3::X;
        let toward = glam::DVec2::new(f64::from(toward.x), f64::from(toward.z));
        let side = glam::DVec2::new(-toward.y, toward.x);
        let viewer = glam::DVec2::new(f64::from(viewer.x), f64::from(viewer.y));
        let mut rng = SplitMix(u64::from(self.seed).wrapping_mul(0x9e37_79b9) ^ 0x0a17_02a5);
        // The oval's curvature (km) and the folds' wavelengths (km), speeds
        // (km/s), amplitudes (km) and how they grow with activity: a
        // quiet arc bends only on the large scale (a homogeneous arc,
        // Davis 1978); the folds of an active one grow first, and the
        // small scales last (a curtain folding into the 20 to 300 km
        // "folds" and "spirals" of Hallinan & Davis 1970; Partamies et
        // al. 2001), steep enough to fold over in perspective at 0.5.
        let oval = 2600.0;
        let a = f64::from(activity);
        let folds = [
            (1100.0, 0.9, 60.0 * (0.3 + 0.9 * a)),
            (520.0, 1.6, 45.0 * (0.1 + 1.1 * smooth(0.0, 0.6, a))),
            (230.0, 2.4, 30.0 * smooth(0.15, 0.7, a)),
            (110.0, 3.5, 14.0 * smooth(0.3, 0.9, a)),
        ];
        // The breakup's curls: the sheet rolls up on itself (Kelvin-Helmholtz
        // vortices of 50 to 150 km in a substorm's surge: Hallinan 1976),
        // a displacement along the arc as well as across it, so the curve
        // loops where its radius outgrows the curl's (a trochoid).
        let curl = smooth(0.6, 1.0, a);
        // The breakup itself (Akasofu 1964's expansion phase): the
        // brightest, most sky-filling stage of a substorm, its arcs
        // surging bright where they curl and broken between the surges.
        // Fading, scattered fragments are the recovery after it, not
        // more activity: above 0.75 the light only grows.
        let surge = smooth(0.75, 1.0, a);
        let period = f64::from(self.period());
        let span = 2.0 * CURTAIN_REACH + 600.0;
        (0..count)
            .map(|c| {
                let d0 = (f64::from(self.distance.max(0.0))
                    + c as f64 * f64::from(self.spread.max(0.0)))
                    * 0.001;
                let centre = toward * (d0 + oval);
                let phases: Vec<f64> = (0..folds.len())
                    .map(|_| rng.unit() * std::f64::consts::TAU)
                    .collect();
                let direction = if rng.unit() < 0.5 { -1.0 } else { 1.0 };
                let drift = (0.6 + 0.8 * rng.unit()) * (0.2 + a) * 3.0 * direction;
                let offset = rng.unit();
                let energy = f64::from(self.energy.max(0.1)) * (0.8 + 0.5 * rng.unit());
                // The arcs behind dim (farther, lower in the sky); in a
                // breakup the whole oval brightens and they nearly match
                // the first.
                let bright = 1.0 / (1.0 + 0.45 * c as f64 * (1.0 - 0.6 * surge));
                let pulse = (40.0 + 50.0 * rng.unit(), rng.unit() * std::f64::consts::TAU);
                let noise_seed = rng.next();
                let curls = (90.0 + 60.0 * rng.unit(), rng.unit() * std::f64::consts::TAU);
                // The strip's shift along the curve (drift wraps by whole
                // periods).
                let shift = (offset * period - drift * t).rem_euclid(period);
                let mut u = 0.0;
                let mut last: Option<glam::DVec2> = None;
                let mut curtain = Curtain {
                    points: Vec::with_capacity(points),
                    along: Vec::with_capacity(points),
                };
                for j in 0..points {
                    let s = j as f64 / (points - 1) as f64 * 2.0 - 1.0;
                    // Finer near the middle of the arc, where it is nearest.
                    let a = span * 0.5 * (0.35 * s + 0.65 * s * s * s);
                    let phi = a / oval;
                    let normal = -toward * phi.cos() + side * phi.sin();
                    let mut y = 0.0;
                    for (k, &(lambda, speed, height)) in folds.iter().enumerate() {
                        let w = std::f64::consts::TAU / lambda;
                        y += height * (w * a + phases[k] - w * speed * t).sin();
                    }
                    let tangent = toward * phi.sin() + side * phi.cos();
                    let mut along = 0.0;
                    if curl > 0.0 {
                        // A curl's radius 0.25 of its wavelength (just over
                        // the 1 / 2 pi that loops it), where a slow patch
                        // rolls up.
                        let (lambda, phase) = curls;
                        let w = std::f64::consts::TAU / lambda;
                        let roll = curl
                            * 0.25
                            * lambda
                            * smooth(
                                0.35,
                                0.65,
                                value_noise(noise_seed ^ 0xc0, a / 600.0 + t * 0.002),
                            );
                        let turn = w * a + phase - w * 4.0 * t;
                        y += roll * turn.sin();
                        along = roll * turn.cos();
                    }
                    let at = centre + normal * (oval + y) + tangent * along;
                    u += last.map_or(0.0, |l| (at - l).length());
                    last = Some(at);
                    let local = at - viewer;
                    // Brightness along the arc: slow patches, a slow
                    // pulsation, the ends faded.
                    let patch = value_noise(noise_seed, a / 300.0 + t * 0.004)
                        * (0.55 + 0.45 * value_noise(noise_seed ^ 0x5bd1, a / 45.0 - t * 0.02));
                    let breathe = 0.8 + 0.2 * (std::f64::consts::TAU * t / pulse.0 + pulse.1).sin();
                    let ends = 1.0 - smooth(0.85, 1.0, s.abs());
                    // The breakup breaks the arcs into bright surges: the
                    // stretches between them keep at least the light they
                    // had at 0.75 (and a little more), the surges reach
                    // nearly three times it.
                    let pieces = smooth(
                        0.3,
                        0.55,
                        value_noise(noise_seed ^ 0xf7, a / 260.0 - t * 0.01),
                    );
                    let whole = 1.0 + surge * (0.3 + 1.5 * pieces);
                    let w = bright * (0.35 + 0.65 * patch) * breathe * ends * whole;
                    // The electrons harden and soften along the arc over a
                    // few hundred kilometres: its lower border rises and
                    // falls.
                    let e = energy
                        * (0.8 + 0.4 * value_noise(noise_seed ^ 0xe1, a / 180.0 - t * 0.003));
                    // The sheet's flow varies along the arc: its curls and
                    // rays bunch and spread (a slow warp of the strip's
                    // coordinate).
                    let warp = (value_noise(noise_seed ^ 0x77, a / 240.0 + t * 0.003) - 0.5)
                        * 0.7
                        * period;
                    let strip = (u + shift + warp) / period;
                    curtain
                        .points
                        .push([local.x as f32, local.y as f32, w as f32, e as f32]);
                    curtain.along.push([
                        strip.floor() as f32,
                        (strip - strip.floor()) as f32,
                        0.0,
                        0.0,
                    ]);
                }
                curtain
            })
            .collect()
    }
}
