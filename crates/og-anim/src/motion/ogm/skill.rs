//! `og-motor-skill/1`: a trained skill (a jump, a pounce, a landing) as
//! the joint targets a physics body's position servos aim at, one row an
//! action, played open loop on the body a policy acts on.
//!
//! The file is safetensors, F32, with the metadata `format` =
//! `og-motor-skill/1`, `family` and `control_hz` (as `og-embodied/2`'s),
//! and optionally `entry_phase` (the gait's phase, in cycles, the skill
//! starts at when cut in from a walk), `phase_period` (s) and `feedback`
//! (a named correction added to the targets: `soma-ankle/1`). Tensors:
//!
//! | Tensor | Shape | What it is |
//! |---|---|---|
//! | `targets` | `[T, A]` | each action's absolute joint targets, rad, in MuJoCo's actuator order |
//! | `spawn` | `[7 + A]`, optional | the body's state to start from: root position, rotation `w, x, y, z`, then each hinge |

use crate::motion::bundle::{BundleError, read_safetensors};

use super::embodied::{PHYSICS_HZ, actuators};

/// The format this module reads.
pub const FORMAT: &str = "og-motor-skill/1";

/// The corrections a skill may name.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Feedback {
    /// soma30's ankles keep the centre of mass over the feet:
    /// `xy = 6·(com − feet + 0.35·com velocity)` on the ground, added to
    /// each ankle hinge as `axis · (up × xy)`, each clamped to ±0.5 rad.
    SomaAnkle,
}

/// The ankle hinges [`Feedback::SomaAnkle`] corrects, in actuator order.
pub const SOMA_ANKLES: [usize; 4] = [48, 49, 60, 61];
/// Its gain, its lead on the velocity (s) and its clamp (rad); for the
/// first [`SOMA_ANKLE_CATCH_S`] after a stand takes a braking walk over,
/// the softer [`SOMA_ANKLE_CATCH_GAIN`] (og-motion-train's soma_course.py).
pub const SOMA_ANKLE_GAIN: f32 = 6.0;
pub const SOMA_ANKLE_CATCH_GAIN: f32 = 4.0;
pub const SOMA_ANKLE_CATCH_S: f32 = 2.0;
pub const SOMA_ANKLE_LEAD: f32 = 0.35;
pub const SOMA_ANKLE_CLAMP: f32 = 0.5;

/// An `og-motor-skill/1` skill.
#[derive(Clone, Debug)]
pub struct Skill {
    pub family: String,
    pub control_hz: u32,
    pub entry_phase: Option<f32>,
    pub phase_period: Option<f32>,
    pub feedback: Option<Feedback>,
    /// `[T, A]`, row-major.
    pub targets: Vec<f32>,
    pub spawn: Option<Vec<f32>>,
    actions: usize,
}

impl Skill {
    pub fn parse(bytes: &[u8]) -> Result<Skill, BundleError> {
        let bad = |m: String| BundleError::Header(m);
        let (mut tensors, metadata) = read_safetensors(bytes)?;
        if metadata.get("format").map(String::as_str) != Some(FORMAT) {
            return Err(bad(format!("format is not {FORMAT}")));
        }
        let family = metadata
            .get("family")
            .cloned()
            .ok_or_else(|| bad("no family metadata".into()))?;
        let actions = actuators(&family).ok_or_else(|| {
            bad(format!(
                "family '{family}' is not soma30, feline, canine or ungulate"
            ))
        })?;
        let control_hz = match metadata.get("control_hz") {
            None => super::embodied::CONTROL_HZ,
            Some(v) => v
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|&hz| hz > 0 && PHYSICS_HZ.is_multiple_of(hz))
                .ok_or_else(|| bad(format!("control_hz is '{v}'")))?,
        };
        let number = |k: &str| -> Result<Option<f32>, BundleError> {
            metadata
                .get(k)
                .map(|v| {
                    v.trim()
                        .parse::<f32>()
                        .ok()
                        .filter(|x| x.is_finite())
                        .ok_or_else(|| bad(format!("{k} is '{v}', not a number")))
                })
                .transpose()
        };
        let feedback = match metadata.get("feedback").map(String::as_str) {
            None | Some("") => None,
            Some("soma-ankle/1") if family == "soma30" => Some(Feedback::SomaAnkle),
            Some(other) => {
                return Err(bad(format!(
                    "feedback '{other}' is not one this engine applies to {family}"
                )));
            }
        };
        let targets = tensors
            .remove("targets")
            .ok_or_else(|| BundleError::Missing("targets".into()))?;
        if targets.shape.len() != 2 || targets.shape[1] != actions || targets.shape[0] == 0 {
            return Err(BundleError::Shape {
                name: "targets".into(),
                expected: vec![targets.shape.first().copied().unwrap_or(1).max(1), actions],
                found: targets.shape,
            });
        }
        let spawn = match tensors.remove("spawn") {
            None => None,
            Some(t) if t.shape == [7 + actions] => Some(t.data),
            Some(t) => {
                return Err(BundleError::Shape {
                    name: "spawn".into(),
                    expected: vec![7 + actions],
                    found: t.shape,
                });
            }
        };
        if !targets.data.iter().all(|x| x.is_finite()) {
            return Err(bad("targets are not finite".into()));
        }
        Ok(Skill {
            family,
            control_hz,
            entry_phase: number("entry_phase")?,
            phase_period: number("phase_period")?,
            feedback,
            targets: targets.data,
            spawn,
            actions,
        })
    }

    /// Its actions, `T`.
    pub fn len(&self) -> usize {
        self.targets.len() / self.actions
    }

    pub fn is_empty(&self) -> bool {
        self.targets.is_empty()
    }

    /// Its length, s.
    pub fn duration(&self) -> f32 {
        self.len() as f32 / self.control_hz as f32
    }

    /// Action `k`'s targets (the last after the end).
    pub fn row(&self, k: usize) -> &[f32] {
        let k = k.min(self.len() - 1);
        &self.targets[k * self.actions..(k + 1) * self.actions]
    }
}

/// [`Feedback::SomaAnkle`]'s correction to the targets, from the body's
/// whole centre of mass and its velocity, the feet's centre (the mean of
/// the two foot boxes) and each ankle hinge's world axis, all in the
/// world, `up` against gravity.
pub fn soma_ankle(
    targets: &mut [f32],
    (com, com_velocity, feet): ([f32; 3], [f32; 3], [f32; 3]),
    up: [f32; 3],
    axes: &[[f32; 3]; 4],
    gain: f32,
) {
    let level = |v: [f32; 3]| {
        let d = v[0] * up[0] + v[1] * up[1] + v[2] * up[2];
        [v[0] - d * up[0], v[1] - d * up[1], v[2] - d * up[2]]
    };
    let e: [f32; 3] =
        core::array::from_fn(|i| gain * (com[i] - feet[i] + SOMA_ANKLE_LEAD * com_velocity[i]));
    let e = level(e);
    // up × e: for up +Z, (−e.y, e.x, 0).
    let turn = [
        up[1] * e[2] - up[2] * e[1],
        up[2] * e[0] - up[0] * e[2],
        up[0] * e[1] - up[1] * e[0],
    ];
    for (k, &a) in SOMA_ANKLES.iter().enumerate() {
        let ax = axes[k];
        let c = ax[0] * turn[0] + ax[1] * turn[1] + ax[2] * turn[2];
        targets[a] += c.clamp(-SOMA_ANKLE_CLAMP, SOMA_ANKLE_CLAMP);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ankle_feedback_turns_about_up_cross_error() {
        // Z up, centre of mass 0.1 m ahead in +X of the feet: up × e is +Y,
        // so an ankle about +Y moves by 0.6, clamped to 0.5; one about +X
        // does not move; the vertical part of the error is ignored.
        let mut t = vec![0.0; 66];
        let axes = [
            [0.0, 1.0, 0.0],
            [1.0, 0.0, 0.0],
            [0.0, -1.0, 0.0],
            [0.0, 0.0, 1.0],
        ];
        soma_ankle(
            &mut t,
            ([0.1, 0.0, 0.9], [0.0; 3], [0.0, 0.0, 0.05]),
            [0.0, 0.0, 1.0],
            &axes,
            SOMA_ANKLE_GAIN,
        );
        assert_eq!([t[48], t[49], t[60], t[61]], [0.5, 0.0, -0.5, 0.0]);
        // Small errors pass unclamped, the velocity leading by 0.35 s.
        let mut t = vec![0.0; 66];
        soma_ankle(
            &mut t,
            ([0.0; 3], [0.0, 0.1, 0.0], [0.0; 3]),
            [0.0, 0.0, 1.0],
            &axes,
            SOMA_ANKLE_GAIN,
        );
        assert!((t[49] - -0.21).abs() < 1e-6, "{}", t[49]);
    }
}
