//! `soma-handoff/1`: when a braking soma30 walk can hand over to its stand
//! (an `og-motor-skill/1` with `soma-ankle/1` feedback): a small network
//! scoring how surely the stand catches the body now, from where the body's
//! centre of mass is going over its feet. og-motion-train's
//! `soma_handoff.py` (`features`) and `eval_soma_handoff.py` (`evaluate`).
//!
//! The file is safetensors, F32, with the metadata `format` =
//! `soma-handoff/1`. Tensors: `mean`, `std` `[17]`, `0.weight` `[24, 17]`,
//! `0.bias` `[24]`, `2.weight` `[1, 24]`, `2.bias` `[1]`: the score is
//! `2.weight · tanh(0.weight · (x − mean) / std + 0.bias) + 2.bias`.
//!
//! The 17 inputs, every vector in the world with +Z up (MuJoCo's) and the
//! horizontal ones turned into the root's frame by the root rotation's
//! upper-left 2×2 `A` (`v · A`): the capture point `c` = the centre of mass
//! less the feet's mean, plus 0.32 s of its velocity (2), `|c|` (1), `|cx|,
//! |cy|` (2), the centre of mass's horizontal velocity (2), the right foot
//! less the left (2), each foot's height (2), the root rotation's
//! `R[2][0], R[2][1]` (2), the root's angular velocity in its own frame
//! (3) and the centre of mass's vertical velocity (1). There is no score
//! while `|c|` is over 0.15 m or a foot over 0.15 m high.
//!
//! A score counts as ready over a margin falling from 3 to 1.5 between
//! 120 and 210 checks (at 120 Hz) after the brake began.

use crate::motion::bundle::{BundleError, read_safetensors};
use og_core::math::exp;

/// The format this module reads.
pub const FORMAT: &str = "soma-handoff/1";
/// Its inputs.
pub const INPUTS: usize = 17;
/// How often the handoff is checked, Hz.
pub const CHECK_HZ: u32 = 120;
const HIDDEN: usize = 24;

/// tanh from og-core's `exp`, the same bits on every host.
fn tanh(x: f32) -> f32 {
    1.0 - 2.0 / (exp(2.0 * x.clamp(-20.0, 20.0)) + 1.0)
}

/// What the body feels, for [`Handoff::features`]; vectors in the world,
/// +Z up.
pub struct Feel {
    pub com: [f32; 3],
    pub com_velocity: [f32; 3],
    /// The right foot's and the left foot's centres, in that order.
    pub feet: [[f32; 3]; 2],
    /// The root's rotation, row major.
    pub root: [[f32; 3]; 3],
    /// The root's angular velocity in its own frame.
    pub spin: [f32; 3],
}

/// A `soma-handoff/1` network.
#[derive(Clone, Debug)]
pub struct Handoff {
    mean: Vec<f32>,
    std: Vec<f32>,
    w0: Vec<f32>,
    b0: Vec<f32>,
    w2: Vec<f32>,
    b2: f32,
}

impl Handoff {
    pub fn parse(bytes: &[u8]) -> Result<Handoff, BundleError> {
        let (mut tensors, metadata) = read_safetensors(bytes)?;
        if metadata.get("format").map(String::as_str) != Some(FORMAT) {
            return Err(BundleError::Header(format!("format is not {FORMAT}")));
        }
        let mut take = |name: &str, shape: &[usize]| -> Result<Vec<f32>, BundleError> {
            let t = tensors
                .remove(name)
                .ok_or_else(|| BundleError::Missing(name.into()))?;
            if t.shape != shape {
                return Err(BundleError::Shape {
                    name: name.into(),
                    expected: shape.to_vec(),
                    found: t.shape,
                });
            }
            if !t.data.iter().all(|x| x.is_finite()) {
                return Err(BundleError::Header(format!("{name} is not finite")));
            }
            Ok(t.data)
        };
        Ok(Handoff {
            mean: take("mean", &[INPUTS])?,
            std: take("std", &[INPUTS])?,
            w0: take("0.weight", &[HIDDEN, INPUTS])?,
            b0: take("0.bias", &[HIDDEN])?,
            w2: take("2.weight", &[1, HIDDEN])?,
            b2: take("2.bias", &[1])?[0],
        })
    }

    /// The inputs, or `None` while the body is too far from caught.
    pub fn features(f: &Feel) -> Option<[f32; INPUTS]> {
        let a = |v: [f32; 2]| {
            [
                v[0] * f.root[0][0] + v[1] * f.root[1][0],
                v[0] * f.root[0][1] + v[1] * f.root[1][1],
            ]
        };
        let mid = [
            (f.feet[0][0] + f.feet[1][0]) * 0.5,
            (f.feet[0][1] + f.feet[1][1]) * 0.5,
        ];
        let offset = a([f.com[0] - mid[0], f.com[1] - mid[1]]);
        let velocity = a([f.com_velocity[0], f.com_velocity[1]]);
        let c = [
            offset[0] + 0.32 * velocity[0],
            offset[1] + 0.32 * velocity[1],
        ];
        let reach = (c[0] * c[0] + c[1] * c[1]).sqrt();
        if reach > 0.15 || f.feet[0][2].max(f.feet[1][2]) > 0.15 {
            return None;
        }
        let split = a([f.feet[0][0] - f.feet[1][0], f.feet[0][1] - f.feet[1][1]]);
        Some([
            c[0],
            c[1],
            reach,
            c[0].abs(),
            c[1].abs(),
            velocity[0],
            velocity[1],
            split[0],
            split[1],
            f.feet[0][2],
            f.feet[1][2],
            f.root[2][0],
            f.root[2][1],
            f.spin[0],
            f.spin[1],
            f.spin[2],
            f.com_velocity[2],
        ])
    }

    /// The network's score for `x`.
    pub fn score(&self, x: &[f32; INPUTS]) -> f32 {
        let z: Vec<f32> = (0..INPUTS)
            .map(|i| (x[i] - self.mean[i]) / self.std[i])
            .collect();
        let mut out = self.b2;
        for h in 0..HIDDEN {
            let row = &self.w0[h * INPUTS..(h + 1) * INPUTS];
            let pre = self.b0[h] + row.iter().zip(&z).map(|(w, z)| w * z).sum::<f32>();
            out += self.w2[h] * tanh(pre);
        }
        out
    }

    /// Whether the stand may take over now, `checks` checks after the brake
    /// began (this one counted).
    pub fn ready(&self, f: &Feel, checks: u32) -> bool {
        let Some(x) = Self::features(f) else {
            return false;
        };
        let margin = 3.0 - 1.5 * ((checks as f32 - 120.0) / 90.0).clamp(0.0, 1.0);
        self.score(&x) > margin
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn feel(com: [f32; 3]) -> Feel {
        Feel {
            com,
            com_velocity: [0.0; 3],
            feet: [[0.0, -0.1, 0.03], [0.0, 0.1, 0.03]],
            root: [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]],
            spin: [0.0; 3],
        }
    }

    // The capture point is taken in the root's frame: a root turned a
    // quarter about +Z sees a forward lean as a sideways one.
    #[test]
    fn features_turn_into_the_root_frame() {
        let mut f = feel([0.05, 0.0, 0.9]);
        assert_eq!(Handoff::features(&f).unwrap()[..2], [0.05, 0.0]);
        f.root = [[0.0, -1.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];
        let x = Handoff::features(&f).unwrap();
        assert!((x[0]).abs() < 1e-6 && (x[1] + 0.05).abs() < 1e-6, "{x:?}");
        assert!(Handoff::features(&feel([0.2, 0.0, 0.9])).is_none());
    }
}
