//! 4×4 matrices, column-major (glTF's order), `+ - * /` only.

use crate::math::DVec3;

use crate::mesh::skin::Mat4;
use og_core::math::double;

/// The point `p` moved by `m`.
pub fn apply(m: &Mat4, p: DVec3) -> DVec3 {
    DVec3::new(
        m[0] * p.x + m[4] * p.y + m[8] * p.z + m[12],
        m[1] * p.x + m[5] * p.y + m[9] * p.z + m[13],
        m[2] * p.x + m[6] * p.y + m[10] * p.z + m[14],
    )
}

/// A turn of `angle` radians about the unit axis `k` through the origin
/// (Rodrigues).
pub fn turn(k: DVec3, angle: f64) -> Mat4 {
    let (sn, cs) = double::sin_cos(angle);
    let r = |v: DVec3| v * cs + k.cross(v) * sn + k * (k.dot(v) * (1.0 - cs));
    let (x, y, z) = (r(DVec3::X), r(DVec3::Y), r(DVec3::Z));
    [
        x.x, x.y, x.z, 0.0, //
        y.x, y.y, y.z, 0.0, //
        z.x, z.y, z.z, 0.0, //
        0.0, 0.0, 0.0, 1.0,
    ]
}
