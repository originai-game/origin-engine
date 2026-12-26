//! A body's planar reflection: the scene drawn again from the camera
//! mirrored in its surface ([`mirrored_camera`]), clipped at the surface
//! by an oblique near plane ([`oblique`]), at a fraction of the output's
//! resolution (camera.rs `prepare_frame_reflections`). The bodies that ask
//! for it ([`crate::WaterReflection::Planar`]) take it; where the quality
//! picks by itself (`WaterQuality::planar_auto`) the largest calm body in
//! view does ([`planar_auto`]): a lake, a river or a sea of waves under
//! [`CALM_HS`], whose mirror the screen's reflections would leave holes in.

use super::body::{WaterBody, WaterForm, WaterReflection};
use super::extent::surface;
use glam::{Mat4, Vec3, Vec4};

/// The significant height (m) under which a sea counts as calm.
const CALM_HS: f32 = 0.3;

/// Whether `body` asks for the planar reflection by itself.
pub(crate) fn asks_planar(body: &WaterBody) -> bool {
    body.reflection == WaterReflection::Planar
}

/// The body the quality picks for the planar reflection among `bodies`
/// (each with whether it is in view): the largest calm one in view, by its
/// surface's xz extent (a sea to the horizon the largest of all).
pub(crate) fn planar_auto(bodies: &[WaterBody], visible: &[bool]) -> Option<usize> {
    bodies
        .iter()
        .enumerate()
        .filter(|(i, b)| visible.get(*i).copied().unwrap_or(false) && calm(b))
        .filter(|(_, b)| b.reflection == WaterReflection::Auto)
        .map(|(i, b)| {
            let (_, _, lo, hi) = surface(b);
            let size = (hi - lo).max(glam::Vec2::ZERO);
            (i, size.x * size.y)
        })
        .max_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(i, _)| i)
}

/// Whether any of `bodies` may take the planar reflection from some view;
/// `auto`: the quality picks one by itself.
#[cfg(target_arch = "wasm32")]
pub(crate) fn may_mirror(bodies: &[WaterBody], auto: bool) -> bool {
    bodies
        .iter()
        .any(|b| asks_planar(b) || auto && b.reflection == WaterReflection::Auto && calm(b))
}

/// A calm body: still inland water, a nearly flat river (total drop `<= 0.25 m`,
/// so one reflection plane fits its course), or a sea whose waves stay under
/// [`CALM_HS`].
fn calm(body: &WaterBody) -> bool {
    match &body.form {
        WaterForm::Sea(s) => {
            og_env::ocean::SeaSpectrum::of(&s.state).significant_height() < CALM_HS
        }
        WaterForm::Lake(_) => true,
        WaterForm::River(r) => {
            let pts = r.course.points();
            if pts.is_empty() {
                return true;
            }
            let (min_y, max_y) = pts
                .iter()
                .fold((f32::INFINITY, f32::NEG_INFINITY), |(a, b), p| {
                    (a.min(p.y), b.max(p.y))
                });
            (max_y - min_y) <= 0.25
        }
    }
}

/// The camera mirrored in the plane through `at` with unit normal `n`.
pub(crate) fn mirrored_camera(camera: &crate::Camera, n: Vec3, at: Vec3) -> crate::Camera {
    let point = |p: Vec3| p - n * (2.0 * (p - at).dot(n));
    let dir = |d: Vec3| d - n * (2.0 * d.dot(n));
    crate::Camera {
        position: point(camera.position),
        target: point(camera.target),
        up: dir(camera.up),
        ..*camera
    }
}

/// `proj` with its near plane replaced by the world plane (`n`, `at`)
/// seen through `view` (Lengyel's oblique near-plane clipping, for Reverse-Z
/// depth 1..0): what lies below the plane is clipped and the far plane is
/// tilted to keep the depth range. `lift` raises the plane (m) to hide
/// the seam where geometry meets the water.
pub(crate) fn oblique(proj: Mat4, view: Mat4, n: Vec3, at: Vec3, lift: f32) -> Mat4 {
    let world = n.extend(-(n.dot(at) + lift));
    // Planes transform by the inverse transpose.
    let c = view.inverse().transpose() * world;
    // Far plane in Reverse-Z is z_ndc = 0.0; near plane is z_clip = w_clip.
    let q = proj.inverse() * Vec4::new(c.x.signum(), c.y.signum(), 0.0, 1.0);
    let row2 = proj.row(3) - c * (1.0 / c.dot(q));
    let mut rows = [proj.row(0), proj.row(1), row2, proj.row(3)];
    if !rows[2].is_finite() {
        rows[2] = proj.row(2);
    }
    Mat4::from_cols(rows[0], rows[1], rows[2], rows[3]).transpose()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::systems::water::{RiverForm, extent::bounds};
    use std::sync::Arc;

    fn river_body(points: &[Vec3]) -> WaterBody {
        let course = Arc::new(og_env::river::River::new(points, 10.0, 1.0).unwrap());
        WaterBody {
            form: WaterForm::River(RiverForm {
                course,
                mist: 0.0,
                fluids: Vec::new(),
                air: Vec::new(),
            }),
            ..WaterBody::default()
        }
    }

    #[test]
    fn calm_accepts_flat_river_and_rejects_sloped_river() {
        let flat = river_body(&[Vec3::new(0.0, 2.0, 0.0), Vec3::new(100.0, 2.2, 0.0)]);
        let sloped = river_body(&[Vec3::new(0.0, 10.0, 0.0), Vec3::new(100.0, 2.0, 0.0)]);
        assert!(calm(&flat));
        assert!(!calm(&sloped));
        assert_eq!(planar_auto(&[sloped.clone(), flat], &[true, true]), Some(1));
        assert_eq!(planar_auto(std::slice::from_ref(&sloped), &[true]), None);

        let (lo, hi) = bounds(&sloped);
        assert!(lo.y <= 1.5 && hi.y >= 10.5);
    }
}
