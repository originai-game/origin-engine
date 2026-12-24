//! What a model's own table does with a pose: a collarbone that follows its
//! arm up ([`SkeletonAsset::follow`]) and the weights of the shapes sampled
//! over its joints' poses ([`SkeletonAsset::pose_shapes`]).
use crate::{NONE, SkeletonAsset, Trs};
use glam::{Quat, Vec3};
use og_bundle::format::joint_shapes;
use og_core::math::{acos, atan2, quat_from_axis_angle, shared_swing};

/// How far a sampled direction reaches, in radians.
const REACH: f32 = 1.6;
/// The rest pose's own pull where no sample reaches.
const REST_PULL: f32 = 0.01;

/// How far a node has turned from rest, in its parent's frame.
fn turn(rest: Quat, now: Quat) -> Quat {
    (now * rest.conjugate()).normalize()
}

/// The angle of `q` about a unit axis, in -π..π.
fn angle_about(q: Quat, axis: Vec3) -> f32 {
    let q = if q.w < 0.0 { -q } else { q };
    let s = q.xyz().dot(axis);
    if s == 0.0 && q.w == 0.0 {
        0.0
    } else {
        2.0 * atan2(s, q.w)
    }
}

/// A weight for each ascending angle: a smooth curve through 0 at rest and
/// 1 at the angle's own, held past the last.
fn angle_weights(angle: f32, at: &[[f32; 3]], out: &mut [f32]) {
    out.fill(0.0);
    let n = at.len();
    let key = |i: usize| if i == 0 { 0.0 } else { at[i - 1][0] };
    if angle >= key(n) {
        out[n - 1] = 1.0;
        return;
    }
    let mut i = 0;
    while angle >= key(i + 1) {
        i += 1;
    }
    let h = key(i + 1) - key(i);
    let t = ((angle - key(i)) / h).max(0.0);
    let (t2, t3) = (t * t, t * t * t);
    let mut add = |k: usize, w: f32| {
        if k > 0 {
            out[k - 1] += w;
        }
    };
    add(i, 2.0 * t3 - 3.0 * t2 + 1.0);
    add(i + 1, 3.0 * t2 - 2.0 * t3);
    // Each inner key's slope is that of the line between its neighbours.
    for (k, w) in [(i, (t3 - 2.0 * t2 + t) * h), (i + 1, (t3 - t2) * h)] {
        if k > 0 && k < n {
            let slope = w / (key(k + 1) - key(k - 1));
            add(k + 1, slope);
            add(k - 1, -slope);
        }
    }
    for w in out {
        *w = w.clamp(0.0, 1.0);
    }
}

/// A weight for each sampled direction, by the inverse square of the angle
/// to it: never negative, one at its own, and with rest's never over one.
fn direction_weights(to: Vec3, rest: Vec3, at: &[[f32; 3]], out: &mut [f32]) {
    out.fill(0.0);
    let from = |d: Vec3| acos(d.dot(to).clamp(-1.0, 1.0));
    let near = |a: f32| {
        let w = (REACH - a).max(0.0) / (REACH * a);
        w * w
    };
    let a = from(rest);
    if a < 1e-3 {
        return;
    }
    let mut sum = near(a) + REST_PULL;
    for (i, d) in at.iter().enumerate() {
        let a = from(Vec3::from_array(*d));
        if a < 1e-3 {
            out.fill(0.0);
            out[i] = 1.0;
            return;
        }
        out[i] = near(a);
        sum += out[i];
    }
    for w in out {
        *w /= sum;
    }
}

impl SkeletonAsset {
    /// Lifts each following collarbone by what its share of its arm's lift
    /// is short of, the arm keeping its own direction. Run once on a tick's
    /// blended pose, before anything reaches for a target.
    pub fn follow(&self, pose: &mut [Trs]) {
        for f in &self.follows {
            let (n, s) = (f.node as usize, f.source as usize);
            let (rest_n, rest_s) = (self.nodes[n].rest.rotation, self.nodes[s].rest.rotation);
            let (now_n, now_s) = (pose[n].rotation, pose[s].rotation);
            let rest = Vec3::new(f.x, f.y, f.z);
            let up = Vec3::new(f.up_x, f.up_y, f.up_z);
            let to = turn(rest_n * rest_s, now_n * now_s) * rest;
            let (axis, angle) = shared_swing(rest, up, to, f.share);
            let own = angle_about(turn(rest_n, now_n), axis).max(0.0);
            let short = angle - own;
            if short <= 0.0 {
                continue;
            }
            let lifted = (quat_from_axis_angle(axis, short) * now_n).normalize();
            pose[n].rotation = lifted;
            pose[s].rotation = (lifted.conjugate() * now_n * now_s).normalize();
        }
    }

    /// Hands every pose shape's mesh, target and weight in `pose` to `each`.
    pub fn pose_shapes(&self, pose: &[Trs], mut each: impl FnMut(u32, u32, f32)) {
        let mut weights = [0.0; joint_shapes::MOST];
        for r in &self.joint_shapes {
            let at = &self.shape_samples[r.sample_first as usize..][..r.sample_count as usize];
            let out = &mut weights[..at.len()];
            let n = r.node as usize;
            let turned = turn(self.nodes[n].rest.rotation, pose[n].rotation);
            let way = Vec3::new(r.x, r.y, r.z);
            if r.kind == joint_shapes::ANGLES {
                angle_weights(angle_about(turned, way), at, out);
            } else {
                direction_weights(turned * way, way, at, out);
            }
            for (i, w) in out.iter().enumerate() {
                each(r.mesh, r.target_first + i as u32, *w);
            }
        }
    }

    /// Whether the table's rows fit the skeleton and each other.
    pub(crate) fn check_pose_shapes(&self) -> Result<(), String> {
        let unit = |v: Vec3| v.is_normalized();
        for f in &self.follows {
            let n = self.nodes.len();
            if f.source as usize >= n
                || self.nodes[f.source as usize].parent != f.node
                || !(0.0..1.0).contains(&f.share)
                || !unit(Vec3::new(f.x, f.y, f.z))
                || !unit(Vec3::new(f.up_x, f.up_y, f.up_z))
            {
                return Err(format!("invalid follow {f:?}"));
            }
        }
        for r in &self.joint_shapes {
            let first = r.sample_first as usize;
            let at = first
                .checked_add(r.sample_count as usize)
                .and_then(|end| self.shape_samples.get(first..end));
            let fits = at.is_some_and(|at| {
                !at.is_empty()
                    && at.len() <= joint_shapes::MOST
                    && match r.kind {
                        joint_shapes::ANGLES => {
                            at[0][0] > 0.0
                                && at.windows(2).all(|w| w[0][0] < w[1][0])
                                && at[at.len() - 1][0] <= std::f32::consts::PI
                        }
                        joint_shapes::DIRECTIONS => at.iter().all(|d| unit(Vec3::from_array(*d))),
                        _ => false,
                    }
            });
            if !fits
                || r.node == NONE
                || r.node as usize >= self.nodes.len()
                || r.target_first as usize + r.sample_count as usize > crate::schema::BLENDSHAPES
                || !unit(Vec3::new(r.x, r.y, r.z))
            {
                return Err(format!("invalid joint shapes {r:?}"));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Directions all over the sphere, evenly.
    fn everywhere(n: usize) -> impl Iterator<Item = Vec3> {
        (0..n).map(move |i| {
            let y = 1.0 - 2.0 * (i as f32 + 0.5) / n as f32;
            let r = (1.0 - y * y).sqrt();
            let (s, c) = og_core::math::sin_cos(i as f32 * 2.399_963_1);
            Vec3::new(r * c, y, r * s)
        })
    }

    #[test]
    fn direction_weights_are_bounded_and_continuous_everywhere() {
        let at: Vec<[f32; 3]> = [
            Vec3::NEG_Y,
            Vec3::Z,
            Vec3::new(0.3, 1.0, 0.0),
            Vec3::new(0.5, -0.8, -0.6),
        ]
        .map(|d| d.normalize().to_array())
        .to_vec();
        let (mut a, mut b) = ([0.0; 4], [0.0; 4]);
        for d in everywhere(20_000) {
            direction_weights(d, Vec3::X, &at, &mut a);
            assert!(a.iter().all(|w| *w >= 0.0), "{d}: {a:?}");
            assert!(a.iter().sum::<f32>() <= 1.0 + 1e-5, "{d}: {a:?}");
            let beside = (d + d.any_orthonormal_vector() * 1e-3).normalize();
            direction_weights(beside, Vec3::X, &at, &mut b);
            for (x, y) in a.iter().zip(&b) {
                assert!((x - y).abs() < 0.03, "{d}: {a:?} to {b:?}");
            }
        }
        for (i, d) in at.iter().enumerate() {
            direction_weights(Vec3::from_array(*d), Vec3::X, &at, &mut a);
            assert_eq!(a[i], 1.0);
        }
        direction_weights(Vec3::X, Vec3::X, &at, &mut a);
        assert_eq!(a, [0.0; 4]);
    }

    #[test]
    fn angle_weights_pass_through_their_samples_without_a_jump() {
        let at = [0.8f32, 1.5, 2.0, 2.4].map(|a| [a, 0.0, 0.0]);
        let (mut a, mut b) = ([0.0; 4], [0.0; 4]);
        for i in -400..3200 {
            let x = i as f32 * 1e-3;
            angle_weights(x, &at, &mut a);
            angle_weights(x + 1e-3, &at, &mut b);
            assert!(a.iter().all(|w| (0.0..=1.0).contains(w)), "{x}: {a:?}");
            assert!(a.iter().zip(&b).all(|(p, q)| (p - q).abs() < 5e-3), "{x}");
        }
        for (i, k) in at.iter().enumerate() {
            angle_weights(k[0], &at, &mut a);
            assert!((a[i] - 1.0).abs() < 1e-5, "{a:?}");
        }
        angle_weights(-1.0, &at, &mut a);
        assert_eq!(a, [0.0; 4]);
    }
}
