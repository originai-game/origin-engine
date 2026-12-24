//! A kept copy's shape: its sink into the ground, its turn and lean and
//! its scale (smaller towards its edge). The host stands it on the ground
//! it draws: the rules' bilinear height is not the drawn triangles'. Its draws are integers from the copy's own hash (the same
//! bits everywhere); turning them into a rotation and scales is float
//! arithmetic (`wgsl/copy.wgsl` `cover_shape` agrees to the last few
//! bits, which never decide whether a copy grows).

use crate::fixed::{ONE, disc, draw16, skewed};
use crate::grid::Copy;
use crate::raster::Rasters;
use crate::rules::{Ground, Rule};

/// A copy stood on the ground.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Shaped {
    /// Metres above the drawn ground under it: less than 0, its sink.
    pub y: f32,
    /// A unit quaternion (x, y, z, w): a turn about y, up along the
    /// ground's normal by the rule's align, then its lean.
    pub rotation: [f32; 4],
    /// Along its own x, y and z.
    pub scale: [f32; 3],
}

/// Where along its scale range a copy stands (Q16): its skewed draw (or a
/// quarter of it and three quarters the grading raster).
pub fn share(rule: &Rule, r: &Rasters, c: &Copy) -> u32 {
    let mut s = skewed(draw16(c.draw, 20), rule.shape.skew);
    if rule.shape.grade != crate::fixed::NONE {
        let g = r.share(rule.shape.grade, c.x, c.z, 0);
        s = (3 * g + s) >> 2;
    }
    s.min(ONE)
}

/// The share of its scale a copy keeps at edge `edge` (Q16): the rule's
/// edge scale at 0, all of it at 1.
pub fn edge_scale(rule: &Rule, edge: u32) -> f32 {
    let e = rule.shape.edge_scale.clamp(0.0, 1.0);
    e + (1.0 - e) * (edge.min(ONE) as f32 / ONE as f32)
}

/// `c` (a copy of `rule`) stood on `ground`.
pub fn shape(rule: &Rule, ground: &Ground, r: &Rasters, c: &Copy) -> Shaped {
    let s = &rule.shape;
    let g = ground.height.map_or([0; 2], |id| r.gradient(id, c.x, c.z));
    let (gx, gz) = (g[0] as f32 / 4096.0, g[1] as f32 / 4096.0);
    let t = share(rule, r, c) as f32 / ONE as f32;
    let uniform = (s.scale[0] + (s.scale[1] - s.scale[0]) * t) * edge_scale(rule, c.edge);
    let jitter = s.jitter as f32 / ONE as f32;
    let scale =
        [21, 22, 23].map(|k| uniform * (1.0 + jitter * (draw16(c.draw, k) as f32 / 32767.5 - 1.0)));
    // Up: the ground's normal (-gx, 1, -gz) leant towards by `align`.
    let n_len = (gx * gx + 1.0 + gz * gz).sqrt();
    let a = s.align.clamp(0.0, 1.0);
    let (ux, uy, uz) = (
        -gx / n_len * a,
        1.0 + (1.0 / n_len - 1.0) * a,
        -gz / n_len * a,
    );
    let u_len = (ux * ux + uy * uy + uz * uz).sqrt();
    let (ux, uy, uz) = (ux / u_len, uy / u_len, uz / u_len);
    // From +y to up: (cross(y, up), 1 + dot(y, up)), normalised.
    let (qx, qz, qw) = (uz, -ux, 1.0 + uy);
    let q_len = (qx * qx + qz * qz + qw * qw).sqrt();
    let (qx, qz, qw) = (qx / q_len, qz / q_len, qw / q_len);
    // A uniform turn: its half angle's (sin, cos) a point of the disc.
    let [ta, tb] = disc(c.draw, 30).map(|v| v as f32);
    let t_len = (ta * ta + tb * tb).sqrt();
    let (ts, tc) = (ta / t_len, tb / t_len);
    let mut q = [qx * tc - qz * ts, qw * ts, qz * tc + qx * ts, qw * tc];
    if s.tilt > 0.0 {
        let [ba, bb] = disc(c.draw, 50).map(|v| v as f32);
        let b_len = (ba * ba + bb * bb).sqrt();
        let half = 0.5 * s.tilt * (draw16(c.draw, 60) as f32 / ONE as f32);
        let (sh, ch) = sin_cos(half);
        let l = [ba / b_len * sh, 0.0, bb / b_len * sh, ch];
        // l · q.
        let p = [
            l[3] * q[0] + l[0] * q[3] + l[1] * q[2] - l[2] * q[1],
            l[3] * q[1] - l[0] * q[2] + l[1] * q[3] + l[2] * q[0],
            l[3] * q[2] + l[0] * q[1] - l[1] * q[0] + l[2] * q[3],
            l[3] * q[3] - l[0] * q[0] - l[1] * q[1] - l[2] * q[2],
        ];
        let len = (p[0] * p[0] + p[1] * p[1] + p[2] * p[2] + p[3] * p[3]).sqrt();
        q = p.map(|v| v / len);
    }
    let grade = (gx * gx + gz * gz).sqrt();
    let mut y = -s.sink * scale[1] * (1.0 + grade);
    if s.girth > 0.0 {
        // Its foot is a disc square to the copy's own up, `v`; the ground's
        // plane falls away from it at most by the part of (-gx, 1, -gz)
        // across `v`.
        let v = [
            2.0 * (q[0] * q[1] - q[3] * q[2]),
            1.0 - 2.0 * (q[0] * q[0] + q[2] * q[2]),
            2.0 * (q[1] * q[2] + q[3] * q[0]),
        ];
        let d = v[1] - gx * v[0] - gz * v[2];
        let a = [-gx - d * v[0], 1.0 - d * v[1], -gz - d * v[2]];
        let fall = (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt();
        y -= s.girth * scale[0].max(scale[2]) * fall;
    }
    Shaped {
        y,
        rotation: q,
        scale,
    }
}

/// sin and cos of `x` (within ±0.8) by their Taylor series to x⁹ (within
/// 1e-7 there): the same few operations as `wgsl/copy.wgsl`'s.
fn sin_cos(x: f32) -> (f32, f32) {
    let x2 = x * x;
    let s = x * (1.0 - x2 / 6.0 * (1.0 - x2 / 20.0 * (1.0 - x2 / 42.0 * (1.0 - x2 / 72.0))));
    let c = 1.0 - x2 / 2.0 * (1.0 - x2 / 12.0 * (1.0 - x2 / 30.0 * (1.0 - x2 / 56.0)));
    (s, c)
}
