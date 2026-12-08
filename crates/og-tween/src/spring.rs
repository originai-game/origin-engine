//! A damped spring stepped by the tick: the motion tokens' springs
//! (`motion.spring.*`: a damping ratio and a response in milliseconds, as
//! SwiftUI's `.spring(response:dampingFraction:)` and the web runtime's
//! spring) integrated with the exact closed-form analytical damped harmonic
//! oscillator using `og_core::math::double` deterministic transcendentals, so
//! a value driven by it is unconditionally stable at any `dt` and the same
//! bits on every host.
//!
//! The spring pulls `value` towards `target` with angular frequency
//! `ω = 2π / response` and damping ratio `ζ = damping.max(0)`. A spring within
//! `1e-3` of its target and slower than `1e-2` per second snaps to rest there.

use og_core::math::double::{exp, sin_cos};

/// A spring's character: its damping ratio (1 settles without overshoot,
/// below 1 bounces) and its response, the period of the undamped motion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Spring {
    pub damping: f32,
    pub response_ms: f32,
}

impl Default for Spring {
    /// `motion.spring.default` of the design tokens (damping 1, 350 ms).
    fn default() -> Spring {
        Spring {
            damping: 1.0,
            response_ms: 350.0,
        }
    }
}

/// Where a spring is and how fast it moves (units per second).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct SpringState {
    pub value: f32,
    pub velocity: f32,
}

const TAU: f64 = std::f64::consts::TAU;

impl Spring {
    /// One tick of `dt` seconds towards `target` via the exact closed-form
    /// solution of `x'' + 2ζω x' + ω² x = 0`.
    pub fn step(&self, s: SpringState, target: f32, dt: f32) -> SpringState {
        if !dt.is_finite() || dt <= 0.0 {
            return s;
        }
        let response = f64::from((self.response_ms / 1000.0).max(1e-3));
        let omega = TAU / response;
        let zeta = f64::from(if self.damping.is_finite() {
            self.damping.max(0.0)
        } else {
            1.0
        });
        let t = f64::from(dt);
        let x0 = f64::from(s.value) - f64::from(target);
        let v0 = f64::from(s.velocity);

        let (x, v) = if zeta < 1.0 - 1e-6 {
            // Underdamped: decaying oscillation.
            let wd = omega * (1.0 - zeta * zeta).sqrt();
            let decay = exp(-zeta * omega * t);
            let (sn, cs) = sin_cos(wd * t);
            let a = x0;
            let b = (v0 + zeta * omega * x0) / wd;
            let x = decay * (a * cs + b * sn);
            let v = decay * ((b * wd - a * zeta * omega) * cs - (a * wd + b * zeta * omega) * sn);
            (x, v)
        } else if zeta <= 1.0 + 1e-6 {
            // Critically damped: fastest non-oscillatory settling.
            let decay = exp(-omega * t);
            let a = x0;
            let b = v0 + omega * x0;
            let x = decay * (a + b * t);
            let v = decay * (b - omega * (a + b * t));
            (x, v)
        } else {
            // Overdamped: two real negative exponential roots.
            let root = omega * (zeta * zeta - 1.0).sqrt();
            let r1 = -zeta * omega + root;
            let r2 = -zeta * omega - root;
            let c1 = (v0 - r2 * x0) / (r1 - r2);
            let c2 = x0 - c1;
            let e1 = exp(r1 * t);
            let e2 = exp(r2 * t);
            let x = c1 * e1 + c2 * e2;
            let v = c1 * r1 * e1 + c2 * r2 * e2;
            (x, v)
        };

        let xf = (f64::from(target) + x) as f32;
        let vf = v as f32;
        if (xf - target).abs() < 1e-3 && vf.abs() < 1e-2 {
            return SpringState {
                value: target,
                velocity: 0.0,
            };
        }
        SpringState {
            value: xf,
            velocity: vf,
        }
    }

    /// Whether `s` rests at `target`.
    pub fn settled(s: SpringState, target: f32) -> bool {
        s.value == target && s.velocity == 0.0
    }
}
