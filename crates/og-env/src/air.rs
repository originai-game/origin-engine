//! The air of a world: its wind (og.Wind) and the local pushes on it
//! (og.WindMotor), as one function of a point. Everything the tick moves
//! through the air asks [`Air::at`], so ropes, cloths, bodies and fluids
//! cannot disagree about where it blows; the renderer's simulated wind
//! field drives vegetation with the same motors and the same falloff
//! (wind_field.wgsl's `motor_velocity`).
//!
//! Additions, a square root and a division: the same on every host.

use og_core::glam::Vec3;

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
    /// The world's wind (m/s), the same everywhere.
    pub wind: Vec3,
    /// The local pushes, in entity order.
    pub motors: Vec<Motor>,
    /// What a vortex turns about: the world's up (y in 3D, z in 2D).
    pub axis: Vec3,
}

impl Default for Air {
    fn default() -> Self {
        Air {
            wind: Vec3::ZERO,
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

    /// Where the air moves at `p` and how fast (m/s): the wind plus every
    /// motor's push there, in their order.
    pub fn at(&self, p: Vec3) -> Vec3 {
        self.motors
            .iter()
            .fold(self.wind, |u, m| u + m.at(p, self.axis))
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
