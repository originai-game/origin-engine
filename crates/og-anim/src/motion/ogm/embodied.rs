//! `og-embodied/2`: a trained physics policy (og-motion-train's embodied
//! training, MuJoCo) run on the CPU in real time: what a character's
//! actuators should aim for next, from what its body feels now.
//!
//! The file is safetensors, F32, with the metadata `format` =
//! `og-embodied/2`, `family` (`soma30`, `feline`, `canine` or `ungulate`)
//! and optionally `control_hz`, how often the policy acts (a whole divisor
//! of the training's 480 Hz physics; 30 without it, while the game's
//! commands stay at 30 Hz) and `body`, the body it was trained on as JSON
//! (og-physics' `ArticulationDesc`, its initial state included, which
//! og.motion.embody simulates), `max_forward_speed` (m/s) and
//! `max_yaw_rate` (rad/s), the commands it was trained on, and these tensors, `A` being the family's actuators in
//! MuJoCo's actuator order (66 for soma30, 12 for a quadruped):
//!
//! | Tensor | Shape | What it is |
//! |---|---|---|
//! | `actor.0.weight`, `actor.0.bias` | `[H, 15+2A]`, `[H]` | the first layer |
//! | `actor.2.weight`, `actor.2.bias` | `[H, H]`, `[H]` | the second |
//! | `actor.4.weight`, `actor.4.bias` | `[A, H]`, `[A]` | the output |
//! | `action_scale`, `action_mean` | `[A]` | the output's scale and offset |
//! | `height` | `[1]` | the nominal height `h`, m |
//! | `frequency` | `[1]` | the gait's frequency, Hz |
//!
//! The network is Linear → ELU → Linear → ELU → Linear (`H` is 128), and
//! its output times `action_scale` plus `action_mean` is each actuator's
//! absolute joint target, rad. Its input ([`Policy::observe`]) is, in
//! order, with `g` = 9.81: the body's up direction in its own frame (3),
//! its linear velocity in its frame / √(g·h) (3), its angular velocity in
//! its frame / √(g/h) (3), the root's height / h (1), the joint angles (A),
//! the joint velocities / √(g/h) (A), the desired forward speed / √(g·h),
//! the desired yaw rate / √(g/h), the jump command (0 or 1), and the gait
//! phase's sine and cosine: 15 + 2A numbers.
//!
//! Every host computes the same bits: the layers run in one fixed order
//! ([`crate::motion::cpu`]'s `linear`) and ELU uses og-core's `exp`.
//!
//! What it does not do: simulate the body. og-physics' articulation does,
//! and og.motion.embody runs the two together in the presentation.

use og_core::math::{exp, sin_cos};

use crate::motion::bundle::{BundleError, Tensor, read_safetensors};
use crate::motion::cpu::linear;

/// The format this module reads.
pub const FORMAT: &str = "og-embodied/2";
/// Standard gravity, as the training normalises by it, m/s².
pub const GRAVITY: f32 = 9.81;
/// The quadrupeds' training physics rate, Hz: `control_hz` divides it.
pub const PHYSICS_HZ: u32 = 480;
/// How often a policy acts without `control_hz`, Hz.
pub const CONTROL_HZ: u32 = 30;

/// Each family's actuators, in MuJoCo's actuator order.
pub fn actuators(family: &str) -> Option<usize> {
    match family {
        "soma30" => Some(66),
        "feline" | "canine" | "ungulate" => Some(12),
        _ => None,
    }
}

/// What a character's body feels, in the policy's units before
/// normalisation: its own frame, metres, seconds and radians.
#[derive(Clone, Copy, Debug)]
pub struct Observation<'a> {
    /// The world's up direction in the body's frame.
    pub up: [f32; 3],
    /// The body's linear velocity in its own frame, m/s.
    pub linear_velocity: [f32; 3],
    /// The body's angular velocity in its own frame, rad/s.
    pub angular_velocity: [f32; 3],
    /// The root's height over the ground, m.
    pub root_height: f32,
    /// Each actuator's joint angle, rad.
    pub joints: &'a [f32],
    /// Each actuator's joint velocity, rad/s.
    pub joint_velocities: &'a [f32],
    /// The forward speed asked for, m/s.
    pub forward_speed: f32,
    /// The yaw rate asked for, rad/s.
    pub yaw_rate: f32,
    /// Jump now.
    pub jump: bool,
    /// The gait's phase, rad ([`Gait`]).
    pub phase: f32,
}

/// An `og-embodied/2` policy.
#[derive(Clone, Debug)]
pub struct Policy {
    pub family: String,
    /// The nominal height `h`, m.
    pub height: f32,
    /// The gait's frequency, Hz.
    pub frequency: f32,
    /// How often it acts, Hz ([`Policy::substeps`]).
    pub control_hz: u32,
    /// The body it was trained on, JSON (metadata `body`), when the file has it.
    pub body: Option<String>,
    /// The fastest forward speed it was trained on, m/s, when the file says.
    pub max_forward_speed: Option<f32>,
    /// The fastest turn it was trained on, rad/s, when the file says.
    pub max_yaw_rate: Option<f32>,
    actions: usize,
    layers: [(Vec<f32>, Vec<f32>); 3],
    scale: Vec<f32>,
    mean: Vec<f32>,
    /// √(g·h) and √(g/h).
    speed: f32,
    rate: f32,
}

fn bad(m: impl Into<String>) -> BundleError {
    BundleError::Header(m.into())
}

impl Policy {
    /// Reads a policy, checked against the contract.
    pub fn parse(bytes: &[u8]) -> Result<Policy, BundleError> {
        let (mut tensors, metadata) = read_safetensors(bytes)?;
        let format = metadata.get("format").map(String::as_str).unwrap_or("");
        if format != FORMAT {
            return Err(bad(format!("metadata format is '{format}', not {FORMAT}")));
        }
        let family = metadata
            .get("family")
            .cloned()
            .ok_or_else(|| bad("no family metadata"))?;
        let control_hz = match metadata.get("control_hz") {
            None => CONTROL_HZ,
            Some(v) => v
                .trim()
                .parse::<u32>()
                .ok()
                .filter(|&hz| hz > 0 && PHYSICS_HZ.is_multiple_of(hz))
                .ok_or_else(|| {
                    bad(format!(
                        "control_hz is '{v}': a whole divisor of {PHYSICS_HZ}, such as 30 or 120"
                    ))
                })?,
        };
        let limit = |key: &str| -> Result<Option<f32>, BundleError> {
            metadata
                .get(key)
                .map(|v| {
                    v.trim()
                        .parse::<f32>()
                        .ok()
                        .filter(|x| x.is_finite() && *x > 0.0)
                        .ok_or_else(|| bad(format!("{key} is '{v}': a positive number")))
                })
                .transpose()
        };
        let max_forward_speed = limit("max_forward_speed")?;
        let max_yaw_rate = limit("max_yaw_rate")?;
        let actions = actuators(&family).ok_or_else(|| {
            bad(format!(
                "family '{family}' is not soma30, feline, canine or ungulate"
            ))
        })?;
        let mut take = |name: &str| -> Result<Tensor, BundleError> {
            tensors
                .remove(name)
                .ok_or_else(|| BundleError::Missing(name.into()))
        };
        let shaped = |name: &str, t: Tensor, shape: &[usize]| -> Result<Vec<f32>, BundleError> {
            if t.shape != shape {
                return Err(BundleError::Shape {
                    name: name.into(),
                    expected: shape.to_vec(),
                    found: t.shape,
                });
            }
            Ok(t.data)
        };
        let inputs = 15 + 2 * actions;
        let first = take("actor.0.weight")?;
        let hidden = first.shape.first().copied().unwrap_or(0);
        if hidden == 0 {
            return Err(bad("actor.0.weight has no rows"));
        }
        let mut layer = |k: usize, out: usize, input: usize, w: Option<Tensor>| {
            let wn = format!("actor.{k}.weight");
            let bn = format!("actor.{k}.bias");
            let w = match w {
                Some(w) => w,
                None => take(&wn)?,
            };
            let b = take(&bn)?;
            Ok::<_, BundleError>((shaped(&wn, w, &[out, input])?, shaped(&bn, b, &[out])?))
        };
        let layers = [
            layer(0, hidden, inputs, Some(first))?,
            layer(2, hidden, hidden, None)?,
            layer(4, actions, hidden, None)?,
        ];
        let scale = shaped("action_scale", take("action_scale")?, &[actions])?;
        let mean = shaped("action_mean", take("action_mean")?, &[actions])?;
        let height = shaped("height", take("height")?, &[1])?[0];
        let frequency = shaped("frequency", take("frequency")?, &[1])?[0];
        if !(height.is_finite() && height > 0.0 && frequency.is_finite() && frequency >= 0.0) {
            return Err(bad(
                "height is a positive number and frequency a non-negative one",
            ));
        }
        let finite = layers
            .iter()
            .flat_map(|(w, b)| w.iter().chain(b))
            .chain(&scale)
            .chain(&mean)
            .all(|v| v.is_finite());
        if !finite {
            return Err(bad("the policy's weights are not finite"));
        }
        Ok(Policy {
            family,
            height,
            frequency,
            control_hz,
            body: metadata.get("body").cloned(),
            max_forward_speed,
            max_yaw_rate,
            actions,
            layers,
            scale,
            mean,
            speed: (GRAVITY * height).sqrt(),
            rate: (GRAVITY / height).sqrt(),
        })
    }

    /// Physics steps between two of its actions at `physics_hz` (480 for
    /// the quadrupeds, the human's 960), or `None` when it acts between them.
    pub fn substeps(&self, physics_hz: u32) -> Option<u32> {
        physics_hz
            .is_multiple_of(self.control_hz)
            .then(|| physics_hz / self.control_hz)
    }

    /// Its actuators, `A`.
    pub fn actions(&self) -> usize {
        self.actions
    }

    /// Its input's width, 15 + 2A.
    pub fn inputs(&self) -> usize {
        15 + 2 * self.actions
    }

    /// Appends the network's input for `o`, normalised, to `out`.
    pub fn observe(&self, o: &Observation, out: &mut Vec<f32>) {
        let a = self.actions;
        assert!(
            o.joints.len() == a && o.joint_velocities.len() == a,
            "one joint angle and velocity per actuator"
        );
        let (speed, rate) = (self.speed, self.rate);
        out.extend_from_slice(&o.up);
        out.extend(o.linear_velocity.iter().map(|v| v / speed));
        out.extend(o.angular_velocity.iter().map(|v| v / rate));
        out.push(o.root_height / self.height);
        out.extend_from_slice(o.joints);
        out.extend(o.joint_velocities.iter().map(|v| v / rate));
        out.push(o.forward_speed / speed);
        out.push(o.yaw_rate / rate);
        out.push(if o.jump { 1.0 } else { 0.0 });
        let (s, c) = sin_cos(o.phase);
        out.extend_from_slice(&[s, c]);
    }

    /// The network on `rows` already normalised inputs (`[rows, 15+2A]`):
    /// each actuator's absolute joint target, rad (`[rows, A]`). Each row
    /// is the same bits as alone.
    pub fn run(&self, inputs: &[f32], rows: usize) -> Vec<f32> {
        assert_eq!(inputs.len(), rows * self.inputs(), "15 + 2A inputs a row");
        let [(w0, b0), (w2, b2), (w4, b4)] = &self.layers;
        let mut h = linear(inputs, rows, w0, b0);
        h.iter_mut().for_each(|v| *v = elu(*v));
        let mut h = linear(&h, rows, w2, b2);
        h.iter_mut().for_each(|v| *v = elu(*v));
        let mut y = linear(&h, rows, w4, b4);
        for row in y.chunks_exact_mut(self.actions) {
            for ((v, s), m) in row.iter_mut().zip(&self.scale).zip(&self.mean) {
                *v = *v * s + m;
            }
        }
        y
    }

    /// Each actuator's absolute joint target, rad, for one character.
    ///
    /// The targets are what a MuJoCo position actuator aims each joint at,
    /// held until the next action ([`Policy::substeps`] physics steps).
    pub fn act(&self, o: &Observation) -> Vec<f32> {
        self.act_many(std::slice::from_ref(o))
    }

    /// [`Policy::act`] for many characters at once, `[n, A]`, each the same
    /// bits as alone.
    pub fn act_many(&self, observations: &[Observation]) -> Vec<f32> {
        let mut x = Vec::with_capacity(observations.len() * self.inputs());
        for o in observations {
            self.observe(o, &mut x);
        }
        self.run(&x, observations.len())
    }
}

fn elu(x: f32) -> f32 {
    if x > 0.0 { x } else { exp(x) - 1.0 }
}

/// A character's gait phase, advanced by the policy's frequency.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Gait {
    /// rad, in [0, 2π).
    pub phase: f32,
}

impl Gait {
    /// Advances the phase `dt` s at `frequency` Hz.
    pub fn advance(&mut self, frequency: f32, dt: f32) {
        const TAU: f64 = std::f64::consts::TAU;
        let p = f64::from(self.phase) + TAU * f64::from(frequency) * f64::from(dt);
        self.phase = (p - (p / TAU).floor() * TAU) as f32;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A safetensors file of F32 `tensors` with `metadata`.
    fn write(metadata: &[(&str, &str)], tensors: &[(&str, Vec<usize>, Vec<f32>)]) -> Vec<u8> {
        let mut header = serde_json::Map::new();
        let meta: serde_json::Map<_, _> = metadata
            .iter()
            .map(|(k, v)| (k.to_string(), json!(v)))
            .collect();
        header.insert("__metadata__".into(), meta.into());
        let mut data = Vec::new();
        for (name, shape, values) in tensors {
            let start = data.len();
            values.iter().for_each(|v| data.extend(v.to_le_bytes()));
            header.insert(
                (*name).into(),
                json!({ "dtype": "F32", "shape": shape, "data_offsets": [start, data.len()] }),
            );
        }
        let mut text = serde_json::Value::Object(header).to_string().into_bytes();
        text.resize(text.len().next_multiple_of(8), b' ');
        let mut out = (text.len() as u64).to_le_bytes().to_vec();
        out.extend(text);
        out.extend(data);
        out
    }

    const A: usize = 12;
    const IN: usize = 15 + 2 * A;
    /// Which input each action reads in [`picking`].
    const PICK: [usize; A] = [1, 5, 6, 9, 10, 21, 22, 34, 35, 36, 37, 38];

    /// A canine policy whose action `k` is input `PICK[k]` (kept positive
    /// through both ELUs by a bias of 10), times 2, plus `k`.
    fn picking(height: f32, frequency: f32) -> Vec<(&'static str, Vec<usize>, Vec<f32>)> {
        let eye = |n: usize| {
            (0..n * n)
                .map(|i| if i / n == i % n { 1.0 } else { 0.0 })
                .collect()
        };
        let mut out = vec![0.0; A * IN];
        for (k, &i) in PICK.iter().enumerate() {
            out[k * IN + i] = 1.0;
        }
        vec![
            ("actor.0.weight", vec![IN, IN], eye(IN)),
            ("actor.0.bias", vec![IN], vec![10.0; IN]),
            ("actor.2.weight", vec![IN, IN], eye(IN)),
            ("actor.2.bias", vec![IN], vec![0.0; IN]),
            ("actor.4.weight", vec![A, IN], out),
            ("actor.4.bias", vec![A], vec![-10.0; A]),
            ("action_scale", vec![A], vec![2.0; A]),
            ("action_mean", vec![A], (0..A).map(|k| k as f32).collect()),
            ("height", vec![1], vec![height]),
            ("frequency", vec![1], vec![frequency]),
        ]
    }

    #[test]
    fn the_inputs_are_in_the_contracts_order_and_units_and_the_targets_scaled() {
        let h = 0.5f32;
        let p = Policy::parse(&write(
            &[("format", FORMAT), ("family", "canine")],
            &picking(h, 2.0),
        ))
        .unwrap();
        assert_eq!(
            (p.actions(), p.inputs(), p.height, p.frequency),
            (12, 39, 0.5, 2.0)
        );
        let joints: Vec<f32> = (0..A).map(|j| 0.01 * j as f32).collect();
        let velocities: Vec<f32> = (0..A).map(|j| -0.5 - 0.1 * j as f32).collect();
        let o = Observation {
            up: [0.1, 0.98, 0.0],
            linear_velocity: [0.0, 0.0, 1.5],
            angular_velocity: [0.7, 0.0, 0.0],
            root_height: 0.42,
            joints: &joints,
            joint_velocities: &velocities,
            forward_speed: 1.2,
            yaw_rate: -0.3,
            jump: true,
            phase: 1.0,
        };
        // Worked by hand from the contract: √(9.81·0.5) = 2.21472, √(9.81/0.5) = 4.42945.
        let (v, w) = (2.214_723_5f32, 4.429_447f32);
        let input = [
            0.98,
            1.5 / v,
            0.7 / w,
            0.42 / 0.5,
            0.0,
            0.11,
            -0.5 / w,
            1.2 / v,
            -0.3 / w,
            1.0,
            0.841_471,
            0.540_302_3,
        ];
        let got = p.act(&o);
        for k in 0..A {
            let want = input[k] * 2.0 + k as f32;
            assert!(
                (got[k] - want).abs() < 2e-5,
                "action {k}: {} vs {want}",
                got[k]
            );
        }
        // A negative input goes through each ELU as exp(x) - 1: -12 + 10 is
        // -2, then exp(-2) - 1 = -0.864665, then exp(-0.864665) - 1 =
        // -0.578799, less the output bias 10, times 2.
        let mut lean = o;
        lean.up = [0.0, -12.0, 0.0];
        let y = p.act(&lean)[0];
        assert!((y - (-0.578_799 - 10.0) * 2.0).abs() < 1e-4, "{y}");
    }

    #[test]
    fn many_characters_are_the_same_bits_as_each_alone() {
        let mut seed = 7u32;
        let mut rand = |n: usize| -> Vec<f32> {
            (0..n)
                .map(|_| {
                    seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                    (seed >> 8) as f32 / (1u32 << 24) as f32 - 0.5
                })
                .collect()
        };
        let (h, a) = (128, 66);
        let inputs = 15 + 2 * a;
        let tensors = vec![
            ("actor.0.weight", vec![h, inputs], rand(h * inputs)),
            ("actor.0.bias", vec![h], rand(h)),
            ("actor.2.weight", vec![h, h], rand(h * h)),
            ("actor.2.bias", vec![h], rand(h)),
            ("actor.4.weight", vec![a, h], rand(a * h)),
            ("actor.4.bias", vec![a], rand(a)),
            ("action_scale", vec![a], rand(a)),
            ("action_mean", vec![a], rand(a)),
            ("height", vec![1], vec![1.7]),
            ("frequency", vec![1], vec![1.4]),
        ];
        let p = Policy::parse(&write(
            &[("format", FORMAT), ("family", "soma30")],
            &tensors,
        ))
        .unwrap();
        let joints: Vec<Vec<f32>> = (0..5).map(|_| rand(a)).collect();
        let speeds: Vec<Vec<f32>> = (0..5).map(|_| rand(a)).collect();
        let obs: Vec<Observation> = (0..5)
            .map(|i| Observation {
                up: [0.0, 1.0, 0.0],
                linear_velocity: [0.1 * i as f32, 0.0, 1.0],
                angular_velocity: [0.0, 0.2, 0.0],
                root_height: 0.9,
                joints: &joints[i],
                joint_velocities: &speeds[i],
                forward_speed: 1.0 + i as f32,
                yaw_rate: 0.0,
                jump: i == 3,
                phase: 0.5 * i as f32,
            })
            .collect();
        let together = p.act_many(&obs);
        for (i, o) in obs.iter().enumerate() {
            assert_eq!(p.act(o), together[i * a..(i + 1) * a], "character {i}");
        }
    }

    #[test]
    fn files_outside_the_contract_are_refused() {
        let ok = picking(0.5, 2.0);
        let parse = |meta: &[(&str, &str)], t: &[(&str, Vec<usize>, Vec<f32>)]| {
            Policy::parse(&write(meta, t))
        };
        let canine = [("format", FORMAT), ("family", "canine")];
        assert!(parse(&canine, &ok).is_ok());
        assert!(parse(&[("format", "og-embodied/1"), ("family", "canine")], &ok).is_err());
        // A soma30 policy has 66 actuators, not 12.
        assert!(parse(&[("format", FORMAT), ("family", "soma30")], &ok).is_err());
        assert!(parse(&[("format", FORMAT), ("family", "lizard")], &ok).is_err());
        for hz in ["0", "100", "fast"] {
            let meta = [("format", FORMAT), ("family", "canine"), ("control_hz", hz)];
            assert!(parse(&meta, &ok).is_err(), "control_hz {hz}");
        }
        let mut short = ok.clone();
        short.retain(|t| t.0 != "frequency");
        assert!(parse(&canine, &short).is_err());
        let mut flat = ok.clone();
        flat[8].2 = vec![0.0];
        assert!(parse(&canine, &flat).is_err(), "a height of 0");
    }

    #[test]
    fn the_gait_turns_at_its_frequency_and_wraps() {
        let mut g = Gait::default();
        for _ in 0..30 {
            g.advance(1.5, 1.0 / 60.0);
        }
        // Half a second at 1.5 Hz: three quarters of a turn.
        assert!(
            (g.phase - 1.5 * std::f32::consts::PI).abs() < 1e-5,
            "{}",
            g.phase
        );
        for _ in 0..30 {
            g.advance(1.5, 1.0 / 60.0);
        }
        // One second: a turn and a half, wrapped to half a turn.
        assert!(
            (g.phase - std::f32::consts::PI).abs() < 1e-5,
            "wrapped: {}",
            g.phase
        );
    }
}
