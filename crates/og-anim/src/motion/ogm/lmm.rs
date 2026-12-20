//! `og-lmm/1`: Learned Motion Matching for any skeleton family, one
//! character a step at 30 Hz, a port of og-motion-train's
//! `ogm/lmm_reference.py` (`LMMReference.step`).
//!
//! Three MLPs over a state `xz` (the matching features `x` and a 32-wide
//! latent `z`, normalised): the decompressor turns it into a pose (local
//! 6D rotations over the rest, the root's height, its velocity and contact
//! logits); the projector maps the live query (the feature feet's local
//! positions and velocities, the root's height and velocity, the desired
//! trajectory and the style) onto the manifold; the stepper advances the
//! blend of the two a frame. The root is integrated in the world from the
//! decoded velocity, and FootLock plants each leg with two-bone IK while
//! its contacts say it is down.
//!
//! The networks run in f32 in one fixed order ([`crate::motion::cpu`]'s
//! `linear` and `layer_norm`, og-core's `exp`, `sin` and `cos`) and
//! FootLock in f64, as the reference does: every host computes the same
//! bits. Against the reference's NumPy the difference is the order of
//! sums, about 1e-5.

use og_core::math::{exp, sin_cos};

use super::Mat3;
use super::file::{Leg, Parts, RigConfig, Skeleton, apply64, mul64};
use crate::motion::bundle::BundleError;
use crate::motion::cpu::{layer_norm, linear};

/// The latent's width after the features in `xz`.
pub const Z_DIM: usize = 32;
const FPS: f32 = super::FPS;

/// A trajectory sample every 0.2 s for 0.6 s: per sample, the character's
/// local `dx_right`, `dz_fwd`, `sin dyaw`, `cos dyaw`.
pub const TRAJECTORY: usize = 12;

/// An MLP of hidden Linear → LayerNorm → SiLU layers and a linear output.
#[derive(Clone, Debug)]
struct Mlp {
    hidden: Vec<[Vec<f32>; 4]>,
    out: [Vec<f32>; 2],
}

impl Mlp {
    fn new(
        parts: &mut Parts,
        prefix: &str,
        hidden: usize,
        input: usize,
    ) -> Result<Mlp, BundleError> {
        let shape = |parts: &Parts, name: &str| -> Result<Vec<usize>, BundleError> {
            parts
                .tensors
                .get(name)
                .map(|t| t.shape.clone())
                .ok_or_else(|| BundleError::Missing(name.into()))
        };
        let mut width = input;
        let mut layers = Vec::with_capacity(hidden);
        for i in 0..hidden {
            let k = 3 * i;
            let w = format!("{prefix}.{k}.weight");
            let out = *shape(parts, &w)?.first().unwrap_or(&0);
            layers.push([
                parts.take(&w, &[out, width])?,
                parts.take(&format!("{prefix}.{k}.bias"), &[out])?,
                parts.take(&format!("{prefix}.{}.weight", k + 1), &[out])?,
                parts.take(&format!("{prefix}.{}.bias", k + 1), &[out])?,
            ]);
            width = out;
        }
        let k = 3 * hidden;
        let w = format!("{prefix}.{k}.weight");
        let out = *shape(parts, &w)?.first().unwrap_or(&0);
        Ok(Mlp {
            hidden: layers,
            out: [
                parts.take(&w, &[out, width])?,
                parts.take(&format!("{prefix}.{k}.bias"), &[out])?,
            ],
        })
    }

    fn outputs(&self) -> usize {
        self.out[1].len()
    }

    /// The MLP over `rows` inputs at once: each row's output is the same
    /// bits as alone (`linear` sums each row in one fixed order).
    fn run(&self, x: &[f32], rows: usize) -> Vec<f32> {
        let mut h = x.to_vec();
        for [w, b, lw, lb] in &self.hidden {
            h = linear(&h, rows, w, b);
            layer_norm(&mut h, lw.len(), lw, lb);
            for v in &mut h {
                *v = silu(*v);
            }
        }
        linear(&h, rows, &self.out[0], &self.out[1])
    }
}

fn silu(x: f32) -> f32 {
    x / (1.0 + exp(-x.clamp(-40.0, 40.0)))
}

fn sigmoid(x: f32) -> f32 {
    1.0 / (1.0 + exp(-x.clamp(-40.0, 40.0)))
}

/// An `og-lmm/1` model: its skeleton family and its three networks.
#[derive(Clone, Debug)]
pub struct Lmm {
    pub family: String,
    pub rig: RigConfig,
    pub skeleton: Skeleton,
    rest_6d: Vec<f32>,
    x_mean: Vec<f32>,
    x_std: Vec<f32>,
    idle: Vec<f32>,
    decompressor: Mlp,
    stepper: Mlp,
    projector: Mlp,
    residual_scale: f32,
    style_hip_y: Vec<f32>,
    style_hip_pin: Vec<bool>,
    style_hip_thr: Vec<f32>,
    /// Each leg's rest foot and toe heights (FootLock's floor).
    leg_foot_y: Vec<f64>,
    leg_toe_y: Vec<f64>,
    /// `config.flat_paw_contacts`: a planted foot's anchor is on its rest
    /// height, never the height it touched down at.
    flat_paw_contacts: bool,
}

/// One character's state between steps.
#[derive(Clone, Debug, PartialEq)]
pub struct State {
    pub xz: Vec<f32>,
    pub root_xz: [f32; 2],
    /// The integrated yaw, rad (f64, as the reference's Python float).
    pub root_yaw: f64,
    prev: Option<Vec<[f32; 3]>>,
    lock_active: Vec<bool>,
    lock_anchor: Vec<[f64; 3]>,
    lock_blend: Vec<f64>,
}

/// One step's pose, in the model's world (its integrated root).
#[derive(Clone, Debug, PartialEq)]
pub struct Step {
    pub world_pos: Vec<[f32; 3]>,
    pub world_rot: Vec<Mat3>,
    /// Parent-local rotations (the root's in the world).
    pub local_rot: Vec<Mat3>,
    pub root_xz: [f32; 2],
    pub root_yaw: f64,
    /// Character-local `[vx_right, vz_fwd, yaw_rate]`, damped while idle.
    pub root_vel: [f32; 3],
    /// Contact probabilities in the rig's contact order.
    pub contacts: Vec<f32>,
}

fn mat_mul(a: &Mat3, b: &Mat3) -> Mat3 {
    [0, 1, 2].map(|i| [0, 1, 2].map(|k| a[i][0] * b[0][k] + a[i][1] * b[1][k] + a[i][2] * b[2][k]))
}

fn mat_vec(a: &Mat3, v: [f32; 3]) -> [f32; 3] {
    [0, 1, 2].map(|i| a[i][0] * v[0] + a[i][1] * v[1] + a[i][2] * v[2])
}

fn transpose<T: Copy>(m: &[[T; 3]; 3]) -> [[T; 3]; 3] {
    [0, 1, 2].map(|i| [0, 1, 2].map(|k| m[k][i]))
}

/// `_rot6d_to_mat`: Gram–Schmidt of the first two columns.
fn rot6d(d: &[f32]) -> Mat3 {
    let norm = |v: [f32; 3]| (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    let cross = |a: [f32; 3], b: [f32; 3]| {
        [
            a[1] * b[2] - a[2] * b[1],
            a[2] * b[0] - a[0] * b[2],
            a[0] * b[1] - a[1] * b[0],
        ]
    };
    let x = [d[0], d[1], d[2]];
    let n = norm(x);
    let x = x.map(|v| v / n);
    let z = cross(x, [d[3], d[4], d[5]]);
    let n = norm(z);
    let z = z.map(|v| v / n);
    let y = cross(z, x);
    [[x[0], y[0], z[0]], [x[1], y[1], z[1]], [x[2], y[2], z[2]]]
}

impl Lmm {
    pub(crate) fn new(config: &serde_json::Value, mut parts: Parts) -> Result<Lmm, BundleError> {
        let bad = |m: String| BundleError::Header(m);
        let j = parts.skeleton.len();
        let feet = parts.rig.feature_feet.len();
        let s = parts.rig.styles.len();
        let c = parts.rig.contact_joints.len();
        let x_dim = 6 * feet + 16 + s;
        let xz = x_dim + Z_DIM;
        let layers = |name: &str, default: usize| {
            config
                .get(name)
                .and_then(|n| n.get("layers"))
                .and_then(|l| l.as_u64())
                .map_or(default, |l| l as usize)
        };
        let decompressor = Mlp::new(&mut parts, "decompressor", layers("decompressor", 3), xz)?;
        let stepper = Mlp::new(&mut parts, "stepper", layers("stepper", 2), xz)?;
        let projector = Mlp::new(&mut parts, "projector", layers("projector", 3), x_dim)?;
        let pose = 6 * j + 4 + c;
        if decompressor.outputs() != pose || stepper.outputs() != xz || projector.outputs() != xz {
            return Err(bad(format!(
                "the networks answer {}, {} and {} values: the decompressor {pose}, the stepper and the projector {xz}",
                decompressor.outputs(),
                stepper.outputs(),
                projector.outputs()
            )));
        }
        let residual_scale = config
            .get("stepper")
            .and_then(|s| s.get("residual_scale"))
            .and_then(|v| v.as_f64())
            .unwrap_or(0.25) as f32;
        let floats = |name: &str| -> Option<Vec<f32>> {
            config
                .get(name)?
                .as_array()?
                .iter()
                .map(|v| v.as_f64().map(|v| v as f32))
                .collect()
        };
        let style_hip_y =
            floats("style_hip_y").ok_or_else(|| bad("config.style_hip_y is missing".into()))?;
        let style_hip_pin: Vec<bool> = config
            .get("style_hip_pin")
            .and_then(|v| v.as_array())
            .and_then(|a| a.iter().map(|v| v.as_bool()).collect())
            .ok_or_else(|| bad("config.style_hip_pin is missing".into()))?;
        let style_hip_thr = floats("style_hip_thr").unwrap_or_else(|| vec![0.5; s]);
        if style_hip_y.len() != s || style_hip_pin.len() != s || style_hip_thr.len() != s {
            return Err(bad(format!(
                "config's style_hip_* do not have the rig's {s} styles"
            )));
        }
        let rest_6d = if parts.tensors.contains_key("skeleton.rest_6d") {
            parts.take("skeleton.rest_6d", &[6 * j])?
        } else {
            vec![0.0; 6 * j]
        };
        let x_mean = parts.take("x.mean", &[x_dim])?;
        let x_std = parts.take("x.std", &[x_dim])?;
        let idle = parts.take("idle.xz", &[xz])?;
        let (wp, _) = parts.skeleton.rest_world();
        let legs = &parts.rig.legs;
        let mut leg_foot_y: Vec<f64> = legs.iter().map(|l| wp[l.foot][1]).collect();
        let mut leg_toe_y: Vec<f64> = legs
            .iter()
            .map(|l| {
                if l.toe >= 0 {
                    wp[l.toe as usize][1]
                } else {
                    0.0
                }
            })
            .collect();
        if parts.rig.name == "soma30" {
            // Both humanoid feet share one floor height (symmetric rest).
            let low = |v: &[f64]| v.iter().copied().fold(f64::INFINITY, f64::min);
            let (fy, ty) = (low(&leg_foot_y), low(&leg_toe_y));
            leg_foot_y.fill(fy);
            leg_toe_y.fill(ty);
        }
        let flat_paw_contacts = config
            .get("flat_paw_contacts")
            .and_then(|v| v.as_bool())
            .unwrap_or(false);
        Ok(Lmm {
            flat_paw_contacts,
            family: parts.family,
            rig: parts.rig,
            skeleton: parts.skeleton,
            rest_6d,
            x_mean,
            x_std,
            idle,
            decompressor,
            stepper,
            projector,
            residual_scale,
            style_hip_y,
            style_hip_pin,
            style_hip_thr,
            leg_foot_y,
            leg_toe_y,
        })
    }

    /// The style channels' count.
    pub fn styles(&self) -> usize {
        self.rig.styles.len()
    }

    fn x_dim(&self) -> usize {
        6 * self.rig.feature_feet.len() + 16 + self.styles()
    }

    /// A character standing at `(x, z)` facing `yaw` (`reset`): the
    /// model's idle seed, never a T-pose.
    pub fn start(&self, x: f32, z: f32, yaw: f64) -> State {
        let n = self.rig.legs.len();
        State {
            xz: self.idle.clone(),
            root_xz: [x, z],
            root_yaw: yaw,
            prev: None,
            lock_active: vec![false; n],
            lock_anchor: vec![[0.0; 3]; n],
            lock_blend: vec![0.0; n],
        }
    }

    /// Forward kinematics with the root at `(0, hip_y, 0)`: positions, the
    /// rotations in the character's frame, and the local rotations.
    fn fk_local(&self, hip_y: f32, local_6d: &[f32]) -> (Vec<[f32; 3]>, Vec<Mat3>, Vec<Mat3>) {
        let n = self.skeleton.len();
        let local: Vec<Mat3> = (0..n).map(|j| rot6d(&local_6d[6 * j..6 * j + 6])).collect();
        let mut pos = vec![[0.0f32; 3]; n];
        let mut rot = vec![[[0.0f32; 3]; 3]; n];
        pos[0] = [0.0, hip_y, 0.0];
        rot[0] = local[0];
        for j in 1..n {
            let p = self.skeleton.parents[j] as usize;
            rot[j] = mat_mul(&rot[p], &local[j]);
            let d = mat_vec(&rot[p], self.skeleton.offsets[j]);
            pos[j] = [pos[p][0] + d[0], pos[p][1] + d[1], pos[p][2] + d[2]];
        }
        (pos, rot, local)
    }

    /// Advances `state` one frame (1/30 s) towards `trajectory` (see
    /// [`TRAJECTORY`]) in `style` (one weight per style channel, channel 0
    /// idle), with FootLock when `foot_lock`.
    pub fn step(
        &self,
        state: &mut State,
        trajectory: &[f32; TRAJECTORY],
        style: &[f32],
        foot_lock: bool,
    ) -> Step {
        self.step_many(&mut [state], &[*trajectory], &[style], foot_lock)
            .pop()
            .expect("one step for one state")
    }

    /// [`Lmm::step`] for many characters at once, each its own state,
    /// trajectory and style: each network runs once over all of them, and
    /// each character's step is the same bits as stepped alone.
    pub fn step_many(
        &self,
        states: &mut [&mut State],
        trajectories: &[[f32; TRAJECTORY]],
        styles: &[&[f32]],
        foot_lock: bool,
    ) -> Vec<Step> {
        let rows = states.len();
        assert!(
            trajectories.len() == rows && styles.len() == rows,
            "one trajectory and one style per state"
        );
        if rows == 0 {
            return Vec::new();
        }
        for style in styles {
            assert_eq!(style.len(), self.styles(), "one weight per style channel");
        }
        let n = self.skeleton.len();
        let n6 = 6 * n;
        let c = self.rig.contact_joints.len();
        let x_dim = self.x_dim();
        let width = states[0].xz.len();
        // 1. Decompress every current state.
        let xz: Vec<f32> = states.iter().flat_map(|s| s.xz.iter().copied()).collect();
        let outs = self.decompressor.run(&xz, rows);
        let out_w = self.decompressor.outputs();
        struct Decoded {
            pos_loc: Vec<[f32; 3]>,
            rot_char: Vec<Mat3>,
            local_rot: Vec<Mat3>,
            root_vel: [f32; 3],
            contacts: Vec<f32>,
        }
        let mut decoded = Vec::with_capacity(rows);
        let mut queries = Vec::with_capacity(rows * x_dim);
        for (i, state) in states.iter_mut().enumerate() {
            let out = &outs[i * out_w..(i + 1) * out_w];
            let local_6d: Vec<f32> = self
                .rest_6d
                .iter()
                .zip(&out[..n6])
                .map(|(r, o)| r + o)
                .collect();
            let hip_y = out[n6];
            let root_vel = [out[n6 + 1], out[n6 + 2], out[n6 + 3]];
            let contacts: Vec<f32> = out[n6 + 4..n6 + 4 + c]
                .iter()
                .map(|&v| sigmoid(v))
                .collect();
            let (pos_loc, rot_char, local_rot) = self.fk_local(hip_y, &local_6d);
            let vel_loc: Vec<[f32; 3]> = match &state.prev {
                None => vec![[0.0; 3]; n],
                Some(prev) => pos_loc
                    .iter()
                    .zip(prev)
                    .map(|(p, q)| [0, 1, 2].map(|k| (p[k] - q[k]) * FPS))
                    .collect(),
            };
            state.prev = Some(pos_loc.clone());

            // 2. The live query. A dominant pinned style (crouch, idle)
            // queries its own root height.
            let style = styles[i];
            let mut q_hip_y = hip_y;
            let mut k = 0;
            for (i, &w) in style.iter().enumerate() {
                if w > style[k] {
                    k = i;
                }
            }
            if self.style_hip_pin[k] && style[k] > self.style_hip_thr[k] {
                q_hip_y = self.style_hip_y[k];
            }
            let at = queries.len();
            for &f in &self.rig.feature_feet {
                queries.extend_from_slice(&pos_loc[f]);
            }
            for &f in &self.rig.feature_feet {
                queries.extend_from_slice(&vel_loc[f]);
            }
            queries.push(q_hip_y);
            queries.extend_from_slice(&root_vel);
            queries.extend_from_slice(&trajectories[i]);
            queries.extend_from_slice(style);
            for (i, v) in queries[at..].iter_mut().enumerate() {
                *v = (*v - self.x_mean[i]) / self.x_std[i];
            }
            decoded.push(Decoded {
                pos_loc,
                rot_char,
                local_rot,
                root_vel,
                contacts,
            });
        }
        // Project every query onto the manifold, then advance a frame.
        let proj = self.projector.run(&queries, rows);
        let cond = 6 * self.rig.feature_feet.len() + 4..x_dim;
        let mut blended = Vec::with_capacity(rows * width);
        for (i, state) in states.iter().enumerate() {
            let q = &queries[i * x_dim..(i + 1) * x_dim];
            let mut err = 0.0f32;
            for k in cond.clone() {
                err += (state.xz[k] - q[k]).abs();
            }
            let err = err / cond.len() as f32;
            let alpha = (0.14 + 0.28 * err).min(0.55);
            blended.extend(
                state
                    .xz
                    .iter()
                    .zip(&proj[i * width..(i + 1) * width])
                    .map(|(x, p)| (1.0 - alpha) * x + alpha * p),
            );
        }
        let delta = self.stepper.run(&blended, rows);
        let mut steps = Vec::with_capacity(rows);
        for (i, (state, d)) in states.iter_mut().zip(decoded).enumerate() {
            let Decoded {
                pos_loc,
                rot_char,
                mut local_rot,
                root_vel,
                contacts,
            } = d;
            let row = i * width..(i + 1) * width;
            state.xz = blended[row.clone()]
                .iter()
                .zip(&delta[row])
                .map(|(x, d)| x + self.residual_scale * d)
                .collect();

            // 3. Integrate the world root, damping residual drift during a requested idle.
            let (trajectory, style) = (&trajectories[i], styles[i]);
            let mut rv = root_vel;
            let ask = (trajectory[0] * trajectory[0] + trajectory[1] * trajectory[1]).sqrt();
            if style[0] > 0.8 && ask < 0.03 {
                rv = rv.map(|v| v * 0.1);
            }
            let (sy, cy) = sin_cos(og_core::math::wrap_angle_f64(state.root_yaw) as f32);
            state.root_xz[0] += (cy * rv[0] + sy * rv[1]) / FPS;
            state.root_xz[1] += (-sy * rv[0] + cy * rv[1]) / FPS;
            state.root_yaw += f64::from(rv[2]) / f64::from(FPS);

            // 4. To the world, then FootLock.
            let (s, c) = sin_cos(og_core::math::wrap_angle_f64(state.root_yaw) as f32);
            let r_root: Mat3 = [[c, 0.0, s], [0.0, 1.0, 0.0], [-s, 0.0, c]];
            let mut world_pos: Vec<[f32; 3]> = pos_loc
                .iter()
                .map(|p| {
                    let v = mat_vec(&r_root, *p);
                    [v[0] + state.root_xz[0], v[1], v[2] + state.root_xz[1]]
                })
                .collect();
            let mut world_rot: Vec<Mat3> = rot_char.iter().map(|r| mat_mul(&r_root, r)).collect();
            if foot_lock {
                self.foot_lock(state, &mut world_pos, &mut world_rot, &contacts);
                local_rot[0] = world_rot[0];
                for j in 1..n {
                    let p = self.skeleton.parents[j] as usize;
                    local_rot[j] = mat_mul(&transpose(&world_rot[p]), &world_rot[j]);
                }
            } else {
                local_rot[0] = world_rot[0];
            }
            steps.push(Step {
                world_pos,
                world_rot,
                local_rot,
                root_xz: state.root_xz,
                root_yaw: state.root_yaw,
                root_vel: rv,
                contacts,
            });
        }
        steps
    }

    /// `_apply_foot_lock`: per leg, two-bone IK to an anchor while its
    /// contacts say it is down (blended in and out), then the toe kept
    /// above its rest height.
    fn foot_lock(
        &self,
        state: &mut State,
        world_pos: &mut [[f32; 3]],
        world_rot: &mut [Mat3],
        contacts: &[f32],
    ) {
        let mut wp: Vec<[f64; 3]> = world_pos.iter().map(|p| p.map(f64::from)).collect();
        let mut wr: Vec<[[f64; 3]; 3]> = world_rot
            .iter()
            .map(|r| r.map(|row| row.map(f64::from)))
            .collect();
        let offset = |j: usize| self.skeleton.offsets[j].map(f64::from);
        let release = f64::from(self.rig.footlock_release_m);
        for (side, leg) in self.rig.legs.iter().enumerate() {
            let Leg {
                upper,
                lower,
                foot,
                toe,
                ..
            } = *leg;
            let (foot_y, toe_y) = (self.leg_foot_y[side], self.leg_toe_y[side]);
            let planted = leg.contacts.iter().any(|&c| contacts[c] > 0.55);
            let ankle = wp[foot];
            if planted {
                if !state.lock_active[side] {
                    state.lock_active[side] = true;
                    state.lock_anchor[side] =
                        [ankle[0], foot_y.max(ankle[1].min(foot_y + 0.015)), ankle[2]];
                } else {
                    let a = state.lock_anchor[side];
                    let (dx, dz) = (ankle[0] - a[0], ankle[2] - a[2]);
                    let d = (dx * dx + dz * dz).sqrt();
                    if d > release {
                        // Let go once the body has stretched too far (no floating pull).
                        state.lock_anchor[side] = [ankle[0], foot_y.max(ankle[1]), ankle[2]];
                    }
                }
                if self.flat_paw_contacts {
                    state.lock_anchor[side][1] = foot_y;
                }
                state.lock_blend[side] = (state.lock_blend[side] + 0.45).min(1.0);
            } else {
                state.lock_active[side] = false;
                state.lock_blend[side] = (state.lock_blend[side] - 0.35).max(0.0);
            }

            let b = state.lock_blend[side];
            if b > 0.01 || ankle[1] < foot_y {
                let a = state.lock_anchor[side];
                let mut target = [0, 1, 2].map(|k| (1.0 - b) * ankle[k] + b * a[k]);
                target[1] = target[1].max(foot_y);
                let (rl, rs) =
                    two_bone_ik(wp[upper], wp[lower], ankle, target, &wr[upper], &wr[lower]);
                wr[upper] = rl;
                wr[lower] = rs;
                wp[lower] = add(wp[upper], apply64(&rl, offset(lower)));
                wp[foot] = add(wp[lower], apply64(&rs, offset(foot)));
                if toe < 0 {
                    // A virtual paw or hoof tip follows its lower leg.
                    wr[foot] = rs;
                } else {
                    let t = toe as usize;
                    wp[t] = add(wp[foot], apply64(&wr[foot], offset(t)));
                }
            }

            if toe >= 0 && wp[toe as usize][1] < toe_y {
                let t = toe as usize;
                let o = offset(t);
                let bone = norm(o);
                let v = sub(wp[t], wp[foot]);
                let horizontal = [v[0], 0.0, v[2]];
                let h = norm(horizontal);
                let dy = (bone * 0.98).min(toe_y - wp[foot][1]);
                let reach = (bone * bone - dy * dy).max(0.0).sqrt();
                let vt = if h > 1e-5 {
                    [horizontal[0] / h * reach, dy, horizontal[2] / h * reach]
                } else {
                    [0.0, dy, reach]
                };
                let d = rot_between(v, vt);
                wr[foot] = mul64(&d, &wr[foot]);
                wr[t] = mul64(&d, &wr[t]);
                wp[t] = add(wp[foot], apply64(&wr[foot], o));
            }
        }
        for (out, p) in world_pos.iter_mut().zip(&wp) {
            *out = p.map(|v| v as f32);
        }
        for (out, r) in world_rot.iter_mut().zip(&wr) {
            *out = r.map(|row| row.map(|v| v as f32));
        }
    }
}

type V64 = [f64; 3];
type M64 = [[f64; 3]; 3];

fn add(a: V64, b: V64) -> V64 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn sub(a: V64, b: V64) -> V64 {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}
fn scale(a: V64, s: f64) -> V64 {
    [a[0] * s, a[1] * s, a[2] * s]
}
fn dot(a: V64, b: V64) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}
fn norm(a: V64) -> f64 {
    dot(a, a).sqrt()
}
fn cross(a: V64, b: V64) -> V64 {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}
const EYE: M64 = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];

/// `rot_between`: the least rotation taking direction `a` to `b`.
fn rot_between(a: V64, b: V64) -> M64 {
    let (na, nb) = (norm(a), norm(b));
    if na < 1e-8 || nb < 1e-8 {
        return EYE;
    }
    let (a, b) = (scale(a, 1.0 / na), scale(b, 1.0 / nb));
    let c = dot(a, b).clamp(-1.0, 1.0);
    if c > 1.0 - 1e-8 {
        return EYE;
    }
    if c < -1.0 + 1e-8 {
        let other = if a[0].abs() < 0.9 {
            [1.0, 0.0, 0.0]
        } else {
            [0.0, 1.0, 0.0]
        };
        let axis = cross(a, other);
        let axis = scale(axis, 1.0 / norm(axis));
        return [0, 1, 2].map(|i| [0, 1, 2].map(|k| 2.0 * axis[i] * axis[k] - EYE[i][k]));
    }
    let v = cross(a, b);
    let k: M64 = [[0.0, -v[2], v[1]], [v[2], 0.0, -v[0]], [-v[1], v[0], 0.0]];
    let kk = mul64(&k, &k);
    [0, 1, 2].map(|i| [0, 1, 2].map(|j| EYE[i][j] + k[i][j] + kk[i][j] / (1.0 + c)))
}

/// `solve_two_bone_leg_ik`: the leg's two rotations that put the ankle on
/// `target`, keeping both bone lengths and the knee's plane.
fn two_bone_ik(
    hip: V64,
    knee: V64,
    ankle: V64,
    target: V64,
    r_leg: &M64,
    r_shin: &M64,
) -> (M64, M64) {
    let l1 = norm(sub(knee, hip));
    let l2 = norm(sub(ankle, knee));
    let mut target = target;
    let mut to = sub(target, hip);
    let mut d = norm(to);
    let (max_d, min_d) = ((l1 + l2) * 0.996, (l1 - l2).abs() + 0.05);
    if d > max_d {
        target = add(hip, scale(to, max_d / d));
        to = sub(target, hip);
        d = max_d;
    } else if d < min_d {
        target = add(hip, scale(to, min_d / d.max(1e-6)));
        to = sub(target, hip);
        d = min_d;
    }
    let ha = sub(ankle, hip);
    let ha_u = scale(ha, 1.0 / norm(ha).max(1e-8));
    let kh = sub(knee, hip);
    let mut pole = sub(kh, scale(ha_u, dot(kh, ha_u)));
    if norm(pole) < 1e-4 {
        pole = cross(ha_u, [1.0, 0.0, 0.0]);
    }
    pole = scale(pole, 1.0 / norm(pole).max(1e-8));
    let dir = scale(to, 1.0 / d.max(1e-8));
    let mut pole_t = sub(pole, scale(dir, dot(pole, dir)));
    if norm(pole_t) < 1e-4 {
        pole_t = cross(dir, [1.0, 0.0, 0.0]);
    }
    pole_t = scale(pole_t, 1.0 / norm(pole_t).max(1e-8));
    let cos_a = ((l1 * l1 + d * d - l2 * l2) / (2.0 * l1 * d)).clamp(-1.0, 1.0);
    let sin_a = (1.0 - cos_a * cos_a).max(0.0).sqrt();
    let new_knee = add(hip, scale(add(scale(dir, cos_a), scale(pole_t, sin_a)), l1));
    let d_leg = rot_between(kh, sub(new_knee, hip));
    let new_leg = mul64(&d_leg, r_leg);
    let d_shin = rot_between(apply64(&d_leg, sub(ankle, knee)), sub(target, new_knee));
    let new_shin = mul64(&mul64(&d_shin, &d_leg), r_shin);
    (new_leg, new_shin)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A tripod model of seeded numbers: three joints, one leg, two styles.
    fn model() -> Lmm {
        let mut seed = 0x2545_f491u32;
        let mut numbers = |n: usize, scale: f32| -> Vec<f32> {
            (0..n)
                .map(|_| {
                    seed ^= seed << 13;
                    seed ^= seed >> 17;
                    seed ^= seed << 5;
                    (seed as f32 / u32::MAX as f32 - 0.5) * scale
                })
                .collect()
        };
        let rig = RigConfig {
            name: "tri3".into(),
            joints: vec!["root".into(), "leg".into(), "foot".into()],
            n_joints: 3,
            feature_feet: vec![2],
            contact_joints: vec![2],
            legs: vec![Leg {
                upper: 0,
                lower: 1,
                foot: 2,
                toe: -1,
                contacts: vec![0],
            }],
            styles: vec!["idle".into(), "loco".into()],
            footlock_release_m: 0.22,
        };
        let id = [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]];
        let skeleton = Skeleton {
            names: rig.joints.clone(),
            parents: vec![-1, 0, 1],
            offsets: vec![[0.0, 0.5, 0.0], [0.0, -0.25, 0.02], [0.0, -0.25, 0.0]],
            rest: vec![id; 3],
        };
        let x_dim = 6 + 16 + 2;
        let xz = x_dim + Z_DIM;
        let mut mlp = |input: usize, hidden: usize, out: usize| Mlp {
            hidden: (0..hidden)
                .map(|i| {
                    let k = if i == 0 { input } else { 24 };
                    [
                        numbers(24 * k, 0.4),
                        numbers(24, 0.1),
                        vec![1.0; 24],
                        vec![0.0; 24],
                    ]
                })
                .collect(),
            out: [numbers(out * 24, 0.3), numbers(out, 0.05)],
        };
        let decompressor = mlp(xz, 3, 6 * 3 + 4 + 1);
        let stepper = mlp(xz, 2, xz);
        let projector = mlp(x_dim, 3, xz);
        Lmm {
            family: "tripod".into(),
            rig,
            skeleton,
            rest_6d: [1.0, 0.0, 0.0, 0.0, 1.0, 0.0].repeat(3),
            x_mean: vec![0.0; x_dim],
            x_std: vec![1.0; x_dim],
            idle: numbers(xz, 0.2),
            decompressor,
            stepper,
            projector,
            residual_scale: 0.25,
            style_hip_y: vec![0.5, 0.48],
            style_hip_pin: vec![true, false],
            style_hip_thr: vec![0.5, 0.5],
            leg_foot_y: vec![0.0],
            leg_toe_y: vec![0.0],
            flat_paw_contacts: false,
        }
    }

    #[test]
    fn many_characters_stepped_together_are_the_same_bits_as_each_alone() {
        let m = model();
        let starts = [(0.0, 0.0, 0.0), (2.0, -1.0, 1.2), (-3.0, 4.0, -2.5)];
        let mut alone: Vec<State> = starts.iter().map(|&(x, z, y)| m.start(x, z, y)).collect();
        let mut together = alone.clone();
        for t in 0..40 {
            let trajectories: Vec<[f32; TRAJECTORY]> = (0..3)
                .map(|i| {
                    let v = 0.1 * (t as f32 + i as f32);
                    [
                        0.0,
                        v,
                        0.0,
                        1.0,
                        0.0,
                        2.0 * v,
                        0.1,
                        0.99,
                        0.0,
                        3.0 * v,
                        0.2,
                        0.98,
                    ]
                })
                .collect();
            let styles: Vec<Vec<f32>> = (0..3)
                .map(|i| {
                    if (t + i) % 3 == 0 {
                        vec![1.0, 0.0]
                    } else {
                        vec![0.2, 0.8]
                    }
                })
                .collect();
            let one: Vec<Step> = (0..3)
                .map(|i| m.step(&mut alone[i], &trajectories[i], &styles[i], true))
                .collect();
            let style_refs: Vec<&[f32]> = styles.iter().map(Vec::as_slice).collect();
            let mut refs: Vec<&mut State> = together.iter_mut().collect();
            let many = m.step_many(&mut refs, &trajectories, &style_refs, true);
            assert_eq!(one, many, "step {t}");
            assert_eq!(alone, together, "state after step {t}");
        }
    }
}
