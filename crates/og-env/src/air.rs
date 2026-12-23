//! The air of a world: its wind (og.Wind), the gusts that roll over it
//! ([`Gusts`]) and the local pushes on it (og.WindMotor), as one function of
//! a point. Everything the tick moves through the air asks [`Air::at`], so
//! ropes, cloths, bodies and fluids cannot disagree about where it blows; the
//! renderer's simulated wind field drives vegetation with the same motors and
//! falloff (wind_field.wgsl's `motor_velocity`) and the same gusts
//! (wind_common.wgsl's `gust_share`), so a gust that lays the grass over
//! fills the flag above it.
//!
//! Plain arithmetic and og-core's sine and hash: the same on every host.

use og_core::glam::{DVec2, Vec2, Vec3};
use og_core::hash::{pcg, unit24};
use og_core::math::sin;

/// The length of the gusts' travelling wave (m; wind_common.wgsl).
pub const WIND_WAVELENGTH: f32 = 10.0;
/// The gust patches' noise repeats after this many cells (wind_common.wgsl).
const PATCH_PERIOD: f64 = 256.0;

/// The gusts of a wind: a wave of two octaves and patches of noise, both
/// carried as far as the wind has blown (og.WindState), so a gust rolls over
/// the world as a band and in patches, and a turn of the wind carries on
/// those there are. None by default.
///
/// Ported from bevy_grass v0.20.3 (third_party/bevy-grass). MIT License,
/// Copyright (c) 2026 Gediminas Mikelenas: the full notice is in
/// third_party/bevy-grass/LICENSE.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gusts {
    /// How much the wind varies in them: 0 steady, 1 from still to twice its
    /// mean.
    pub amount: f32,
    /// The patches' size (m).
    pub size: f32,
    /// Where the wind blows (unit; x and z).
    pub direction: Vec2,
    /// How far they have come: the wave's phases (radians) along x and z, and
    /// the patches' ways in cells, each within its period.
    pub travel: [f32; 4],
    /// What a place is moved by before it is asked about: where the zero of
    /// the air's places has gone since `travel` was taken.
    pub offset: Vec3,
}

impl Gusts {
    /// The gusts, `amount` of them in patches of `size` metres, of a wind
    /// blowing along `direction` that has carried the air `drift` metres (x
    /// and z) past the zero of the places asked about.
    pub fn new(amount: f32, size: f32, direction: Vec2, drift: DVec2) -> Gusts {
        let size = size.max(1.0);
        let wave = |d: f64| {
            let turns = (d / f64::from(WIND_WAVELENGTH)).rem_euclid(1.0);
            (turns * std::f64::consts::TAU) as f32
        };
        let cells = |d: f64| (d / f64::from(size)).rem_euclid(PATCH_PERIOD) as f32;
        Gusts {
            amount: amount.clamp(0.0, 1.0),
            size,
            direction,
            travel: [wave(drift.x), wave(drift.y), cells(drift.x), cells(drift.y)],
            offset: Vec3::ZERO,
        }
    }

    /// How the gusts stand at `at` (x and z), -1 in a lull to 1 at a gust's
    /// height: wind_common.wgsl `gust_share`, line for line.
    pub fn share(&self, at: Vec2) -> f32 {
        let [x, z, u, v] = self.travel;
        let k = std::f32::consts::TAU / WIND_WAVELENGTH;
        // Both axes are carried: a wave along the direction itself would
        // sweep distant places through many crests on a small turn.
        let band = |along: f32, phase: f32| {
            if along == 0.0 {
                return 0.0;
            }
            along * along * ((sin(phase) + 0.5 * sin(2.0 * phase + 1.7)) / 1.5)
        };
        let wave = band(self.direction.x, k * at.x - x) + band(self.direction.y, k * at.y - z);
        let p = at / self.size - Vec2::new(u, v);
        let patches = 0.65 * patch_noise(p) + 0.35 * patch_noise(p * 2.0 + Vec2::new(37.0, 11.0));
        (0.5 * wave + 1.4 * (patches - 0.5)).clamp(-1.0, 1.0)
    }
}

/// Value noise in [0, 1], smooth, repeating every [`PATCH_PERIOD`] cells
/// (wind_common.wgsl `wind_noise`).
fn patch_noise(p: Vec2) -> f32 {
    let lattice = |x: i32, y: i32| {
        let m = PATCH_PERIOD as i32 - 1;
        let (a, b) = ((x & m) as u32, (y & m) as u32 ^ 0x9e37_79b9);
        unit24(pcg(a ^ pcg(b)))
    };
    let i = p.floor();
    let f = p - i;
    let u = f * f * (Vec2::splat(3.0) - 2.0 * f);
    let (x, y) = (i.x as i32, i.y as i32);
    let mix = |a: f32, b: f32, t: f32| a + (b - a) * t;
    let near = mix(lattice(x, y), lattice(x + 1, y), u.x);
    let far = mix(lattice(x, y + 1), lattice(x + 1, y + 1), u.x);
    mix(near, far, u.y)
}

/// How a motor pushes the air.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum MotorKind {
    /// Outward from its centre.
    #[default]
    Omni,
    /// Along its direction.
    Directional,
    /// Around its centre, counter-clockwise seen down the air's axis.
    Vortex,
}

/// A local push on the air (og.WindMotor), in world space.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motor {
    pub position: Vec3,
    /// A directional motor's direction (unit).
    pub direction: Vec3,
    /// How far it reaches (m); its push fades to nothing at its edge.
    pub radius: f32,
    /// Signed peak push (m/s).
    pub strength: f32,
    /// Thickness of the driven shell (m), zero for a filled ball.
    pub band_width: f32,
    pub kind: MotorKind,
}

impl Motor {
    /// Its push at `p` (m/s), a vortex turning about `axis`: within its
    /// radius. Keep the falloff in sync with wind_motor.wgsl.
    pub fn at(&self, p: Vec3, axis: Vec3) -> Vec3 {
        let r = self.radius;
        let d = p - self.position;
        let dist = d.length();
        if dist >= r || !self.strength.is_finite() {
            return Vec3::ZERO;
        }
        let fall = if self.band_width > 0.0 {
            let t = ((r - dist) / self.band_width.min(r)).min(1.0);
            4.0 * t * (1.0 - t)
        } else {
            (1.0 - dist / r) * (1.0 - dist / r)
        };
        let out = if dist > 1e-4 { d / dist } else { Vec3::ZERO };
        let dir = match self.kind {
            MotorKind::Omni => out,
            MotorKind::Directional => self.direction,
            MotorKind::Vortex => axis.cross(out),
        };
        dir * (self.strength * fall)
    }
}

#[test]
fn signed_shell_tracks_its_radius_in_three_dimensions() {
    let mut motor = Motor {
        kind: MotorKind::Vortex,
        radius: 6.0,
        band_width: 2.0,
        strength: -10.0,
        ..Motor::default()
    };
    let p = Vec3::new(3.0, 4.0, 0.0);
    assert_eq!(motor.at(p, Vec3::Y), Vec3::Z * 6.0);
    assert_eq!(motor.at(Vec3::X * 5.0, Vec3::Z), -Vec3::Y * 10.0);
    motor.radius = 7.0;
    assert_eq!(motor.at(p, Vec3::Y), Vec3::ZERO);
    assert_eq!(motor.at(Vec3::X * 7.0, Vec3::Y), Vec3::ZERO);
    motor.band_width = 0.0;
    motor.kind = MotorKind::Omni;
    assert_eq!(motor.at(Vec3::X * 3.5, Vec3::Y), -Vec3::X * 2.5);
    motor.radius = 0.0;
    motor.kind = MotorKind::Directional;
    motor.direction = Vec3::X;
    assert_eq!(motor.at(Vec3::ZERO, Vec3::Y), Vec3::ZERO);
}

/// The air of a world this tick. Still by default.
#[derive(Clone, Debug, PartialEq)]
pub struct Air {
    /// The world's mean wind (m/s), the same everywhere.
    pub wind: Vec3,
    /// How it varies from place to place.
    pub gusts: Gusts,
    /// The local pushes, in entity order.
    pub motors: Vec<Motor>,
    /// What a vortex turns about: the world's up (y in 3D, z in 2D).
    pub axis: Vec3,
}

impl Default for Air {
    fn default() -> Self {
        Air {
            wind: Vec3::ZERO,
            gusts: Gusts::default(),
            motors: Vec::new(),
            axis: Vec3::Y,
        }
    }
}

impl Air {
    /// Whether nothing moves anywhere.
    pub fn is_still(&self) -> bool {
        self.wind == Vec3::ZERO && self.motors.is_empty()
    }

    /// The wind at `p` in its gusts (m/s), without the motors' pushes. They
    /// cross the plane `axis` stands on: x and z, or a 2D world's x and y.
    pub fn wind_at(&self, p: Vec3, axis: Vec3) -> Vec3 {
        let g = &self.gusts;
        if g.amount == 0.0 {
            return self.wind;
        }
        let p = p + g.offset;
        let at = Vec2::new(p.x, if axis.z > 0.5 { p.y } else { p.z });
        self.wind * (1.0 + g.amount * g.share(at))
    }

    /// Where the air moves at `p` and how fast (m/s): the wind in its gusts
    /// plus every motor's push there, in their order.
    pub fn at(&self, p: Vec3) -> Vec3 {
        self.motors
            .iter()
            .fold(self.wind_at(p, self.axis), |u, m| u + m.at(p, self.axis))
    }

    /// Moves the zero of its places: what was at `p` is at `p + delta` now.
    pub fn shift(&mut self, delta: Vec3) {
        self.gusts.offset -= delta;
        for m in &mut self.motors {
            m.position += delta;
        }
    }

    /// What a thing moving at `velocity` through the air at `p` gains in
    /// `dt` seconds with `drag` per second: it is carried towards the
    /// air's velocity, never past it (the implicit step, stable for any
    /// drag).
    pub fn carry(&self, p: Vec3, velocity: Vec3, drag: f32, dt: f32) -> Vec3 {
        let k = drag.max(0.0) * dt;
        (self.at(p) - velocity) * (k / (1.0 + k))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn gusty(drift: DVec2) -> Air {
        let direction = Vec2::new(0.6, 0.8);
        Air {
            wind: 9.0 * Vec3::new(direction.x, 0.0, direction.y),
            gusts: Gusts::new(0.8, 14.0, direction, drift),
            ..Default::default()
        }
    }

    fn places() -> impl Iterator<Item = Vec3> {
        (0..400).map(|k| {
            Vec3::new(
                1.37 * k as f32 - 200.0,
                0.4 * k as f32,
                90.0 - 0.83 * k as f32,
            )
        })
    }

    #[test]
    fn a_wind_without_gusts_is_the_same_everywhere_to_the_bit() {
        let mut air = gusty(DVec2::new(12.5, -3.0));
        air.gusts.amount = 0.0;
        for p in places() {
            assert_eq!(
                air.at(p).to_array().map(f32::to_bits),
                air.wind.to_array().map(f32::to_bits)
            );
        }
    }

    #[test]
    fn gusts_travel_with_the_wind_and_stay_in_place_when_the_zero_moves() {
        let start = gusty(DVec2::new(100.0, 40.0));
        let way = DVec2::new(5.25, 7.0);
        let later = gusty(DVec2::new(100.0, 40.0) + way);
        let delta = Vec3::new(-2048.0, 0.0, 4096.0);
        let mut moved = start.clone();
        moved.shift(delta);
        let (mut least, mut most, mut sum) = (f32::MAX, 0.0f32, 0.0);
        for p in places() {
            let here = start.at(p);
            let carried = p + Vec3::new(way.x as f32, 0.0, way.y as f32);
            assert!(later.at(carried).distance(here) < 2e-3);
            assert!(moved.at(p + delta).distance(here) < 2e-2);
            let speed = here.length() / start.wind.length();
            (least, most, sum) = (least.min(speed), most.max(speed), sum + speed);
        }
        assert!(least < 0.5 && most > 1.5, "{least} to {most}");
        assert!((sum / 400.0 - 1.0).abs() < 0.1, "the mean stays the wind's");
    }

    /// Every host blows cloth, ropes and bodies by the same bits: replays and
    /// lockstep sessions between them depend on it.
    #[test]
    fn gusts_are_the_same_bits_on_every_host() {
        let air = gusty(DVec2::new(123_456.789, -98_765.432));
        let bits = places()
            .flat_map(|p| air.at(p).to_array())
            .fold(0u32, |h, v| pcg(h ^ v.to_bits()));
        assert_eq!(bits, 0xb29d_2534, "{bits:#x}");
    }
}
