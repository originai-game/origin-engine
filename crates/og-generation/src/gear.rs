use og_api::wire::{self, GearDesc, ShapePoints};
use og_core::glam::Vec2;
use og_core::math::{atan, sin_cos};
use std::f32::consts::TAU;

fn polar(r: f32, angle: f32) -> Vec2 {
    let (s, c) = sin_cos(angle);
    Vec2::new(r * c, r * s)
}

pub fn og_procgen_gear(desc: Option<&[u8]>) -> Result<ShapePoints, String> {
    profile(&wire::decode(desc, "desc")?)
}

/// A gear's outline, one tooth centred on +x, and its bore.
pub(crate) fn profile(d: &GearDesc) -> Result<ShapePoints, String> {
    let pitch = 0.5 * d.module * d.teeth as f32;
    let root = pitch - 1.25 * d.module;
    if !(18..=256).contains(&d.teeth)
        || !(0.0001..=10.).contains(&d.module)
        || !(20. ..=25.).contains(&d.pressure)
        || !(0. ..root).contains(&d.bore)
        || !(2..=32).contains(&d.samples)
    {
        return Err("gear needs 18..256 teeth, module 0.0001..10 m, pressure 20..25 degrees, 2..32 samples and bore below root radius".into());
    }
    let step = TAU / d.teeth as f32;
    let angle = d.pressure.to_radians();
    let (s, c) = sin_cos(angle);
    let base = pitch * c;
    // A taut string unwound by t radians has polar angle t-atan(t).
    // At the pitch circle the flank lies a quarter pitch off the centre.
    let half = step * 0.25 + s / c - angle;
    let unwind = |r: f32| {
        let ratio = r / base;
        (ratio * ratio - 1.).max(0.).sqrt()
    };
    let start = unwind(root);
    let tip = pitch + d.module;
    let end = unwind(tip);
    let mut flank = vec![];
    if root < base {
        flank.push((root, half));
    }
    for i in 0..=d.samples {
        let t = start + (end - start) * i as f32 / d.samples as f32;
        flank.push((base * (1. + t * t).sqrt(), half - (t - atan(t))));
    }
    let mut shape = Vec::new();
    for tooth in 0..d.teeth {
        let a = tooth as f32 * step;
        shape.push(polar(root, a - 0.5 * step));
        shape.extend(flank.iter().map(|&(r, b)| polar(r, a - b)));
        shape.push(polar(tip, a));
        shape.extend(flank.iter().rev().map(|&(r, b)| polar(r, a + b)));
    }
    let mut holes = vec![];
    if d.bore > 0. {
        let n = (d.teeth * 2).max(64);
        holes.push(
            (0..n)
                .map(|i| polar(d.bore, -TAU * i as f32 / n as f32))
                .collect(),
        );
    }
    Ok(ShapePoints { shape, holes })
}
