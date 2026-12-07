//! The tick's camera, as the UI projects anchored elements and casts
//! pointer rays with it.

use og_core::glam::{Mat4, Vec2, Vec3, Vec4};

/// Projected 3D diegetic world panel transform on a CSS px surface:
/// - `homography`: `[a, b, c, d, e, f, g, h]` normalized with `m[2,2] = 1` at local `(0, 0)`
///   mapping centered local CSS px `[-bw/2..+bw/2, -bh/2..+bh/2]` onto surface CSS px.
/// - `inv_z`: `[gx, gy, g0]` exact screen-space affine reciprocal linear view depth
///   `1 / z_view(sx, sy) = gx * sx + gy * sy + g0` for per-pixel GPU depth occlusion.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldPlane {
    pub homography: [f32; 8],
    pub inv_z: [f32; 3],
}

/// The camera anchored elements project with and panel rays start from:
/// the tick's camera, handed in by the host before og-ui's `Ui::end`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WorldView {
    /// Projection times view (right handed, depth 0..1 as og-render's).
    pub view_proj: Mat4,
    pub eye: Vec3,
    /// Unit vector the camera looks along.
    pub forward: Vec3,
    pub orthographic: bool,
}

impl WorldView {
    /// A perspective camera at `eye` looking at `target` (`fov_y` degrees,
    /// `aspect` width over height), built with og-core's math.
    pub fn look_at(
        eye: Vec3,
        target: Vec3,
        up: Vec3,
        fov_y: f32,
        aspect: f32,
        near: f32,
        far: f32,
    ) -> WorldView {
        // look_at_rh by hand (products only).
        let f = (target - eye).normalize_or(Vec3::NEG_Z);
        let side = f.cross(up).normalize_or(Vec3::X);
        let u = side.cross(f);
        let view = Mat4::from_cols(
            Vec4::new(side.x, u.x, -f.x, 0.0),
            Vec4::new(side.y, u.y, -f.y, 0.0),
            Vec4::new(side.z, u.z, -f.z, 0.0),
            Vec4::new(-side.dot(eye), -u.dot(eye), f.dot(eye), 1.0),
        );
        let (s, c) = og_core::math::sin_cos(fov_y.to_radians() / 2.0);
        let f = c / s;
        let r = far / (near - far);
        let proj = Mat4::from_cols(
            Vec4::new(f / aspect.max(1e-6), 0.0, 0.0, 0.0),
            Vec4::new(0.0, f, 0.0, 0.0),
            Vec4::new(0.0, 0.0, r, -1.0),
            Vec4::new(0.0, 0.0, r * near, 0.0),
        );
        WorldView {
            view_proj: proj * view,
            eye,
            forward: (target - eye).normalize_or(Vec3::NEG_Z),
            orthographic: false,
        }
    }

    /// `p` on a `w`×`h` CSS px surface: (x, y, depth along the view axis);
    /// `None` behind the eye (its mirrored direction is in
    /// [`WorldView::direction`]).
    pub fn project(&self, p: Vec3, w: f32, h: f32) -> Option<(f32, f32, f32)> {
        let c = self.view_proj * p.extend(1.0);
        let depth = (p - self.eye).dot(self.forward);
        if c.w <= 1e-5 || depth <= 0.0 {
            return None;
        }
        let n = c.truncate() / c.w;
        Some(((n.x + 1.0) * 0.5 * w, (1.0 - n.y) * 0.5 * h, depth))
    }

    /// The screen direction from the centre toward `p`, unit, y down; a
    /// point behind the eye points the way it would turn to. Clip space's
    /// x and y before the divide are the view's sideways and up offsets
    /// scaled by the projection, so their signs hold behind the eye too
    /// (dividing by a negative w would mirror them).
    pub fn direction(&self, p: Vec3, w: f32, h: f32) -> Vec2 {
        let c = self.view_proj * p.extend(1.0);
        // Clip space to CSS px proportions, y down.
        Vec2::new(c.x * w, -c.y * h).normalize_or(Vec2::Y)
    }

    /// The ray through CSS px (`x`, `y`) of a `w`×`h` surface.
    pub fn ray(&self, x: f32, y: f32, w: f32, h: f32) -> (Vec3, Vec3) {
        let inv = self.view_proj.inverse();
        let nx = x / w.max(1e-6) * 2.0 - 1.0;
        let ny = 1.0 - y / h.max(1e-6) * 2.0;
        let near = inv.project_point3(Vec3::new(nx, ny, 0.0));
        let far = inv.project_point3(Vec3::new(nx, ny, 1.0));
        (near, (far - near).normalize_or(self.forward))
    }

    /// Projects a 3D diegetic panel centered at `center` with optional world
    /// surface `normal` (`None`: billboards toward the camera), physical extent
    /// `world_size` `[w_m, h_m]`, CSS layout box `box_size` `[bw, bh]`, onto a
    /// `viewport` `[vw, vh]` CSS px surface. Returns `None` if behind the
    /// camera or entirely outside the viewport.
    pub fn project_plane(
        &self,
        center: Vec3,
        normal: Option<Vec3>,
        world_size: [f32; 2],
        box_size: [f32; 2],
        viewport: [f32; 2],
    ) -> Option<WorldPlane> {
        let [wm, hm] = world_size;
        let [bw, bh] = box_size;
        let [vw, vh] = viewport;
        if !(wm > 0.0 && hm > 0.0 && bw > 0.0 && bh > 0.0 && vw > 0.0 && vh > 0.0) {
            return None;
        }
        let c0 = self.view_proj * center.extend(1.0);
        let z0 = (center - self.eye).dot(self.forward);
        if c0.w <= 1e-4 || z0 <= 1e-4 {
            return None;
        }
        let n = normal
            .and_then(|v| (v.length_squared() > 1e-8).then(|| v.normalize()))
            .unwrap_or_else(|| (self.eye - center).normalize_or(-self.forward));
        let up = if n.y.abs() > 0.99 { Vec3::Z } else { Vec3::Y };
        let right_dir = up.cross(n).normalize_or(Vec3::X);
        let down_dir = right_dir.cross(n).normalize_or(Vec3::NEG_Y);
        let du = right_dir * (wm / bw);
        let dv = down_dir * (hm / bh);
        let cu = self.view_proj * du.extend(0.0);
        let cv = self.view_proj * dv.extend(0.0);
        let (hw, hh) = (0.5 * bw, 0.5 * bh);
        let any_front = [(-hw, -hh), (hw, -hh), (hw, hh), (-hw, hh)]
            .iter()
            .any(|&(x, y)| c0.w + x * cu.w + y * cv.w > 1e-4);
        if !any_front {
            return None;
        }
        let inv_w0 = 1.0 / c0.w;
        let homography = [
            0.5 * vw * (cu.x + cu.w) * inv_w0,
            0.5 * vh * (cu.w - cu.y) * inv_w0,
            0.5 * vw * (cv.x + cv.w) * inv_w0,
            0.5 * vh * (cv.w - cv.y) * inv_w0,
            0.5 * vw * (c0.x + c0.w) * inv_w0,
            0.5 * vh * (c0.w - c0.y) * inv_w0,
            cu.w * inv_w0,
            cv.w * inv_w0,
        ];
        if !homography.iter().all(|v| v.is_finite()) {
            return None;
        }
        let bound = og_draw::paint::transform_bounds(&homography, [-hw, -hh, hw, hh])?;
        if bound[2] <= 0.0 || bound[0] >= vw || bound[3] <= 0.0 || bound[1] >= vh {
            return None;
        }
        let sample = |lx: f32, ly: f32| -> Option<(f32, f32, f32)> {
            let p = center + du * lx + dv * ly;
            let z = (p - self.eye).dot(self.forward);
            let [sx, sy] = og_draw::paint::transform_point(&homography, lx, ly)?;
            (z > 1e-4).then_some((sx, sy, 1.0 / z))
        };
        let inv_z = if let (Some((x0, y0, v0)), Some((x1, y1, v1)), Some((x2, y2, v2))) = (
            sample(0.0, 0.0),
            sample(hw, 0.0).or_else(|| sample(0.25 * bw, 0.0)),
            sample(0.0, hh).or_else(|| sample(0.0, 0.25 * bh)),
        ) {
            let (dx1, dy1, dv1) = (x1 - x0, y1 - y0, v1 - v0);
            let (dx2, dy2, dv2) = (x2 - x0, y2 - y0, v2 - v0);
            let det = dx1 * dy2 - dy1 * dx2;
            if det.abs() > 1e-6 {
                let gx = (dv1 * dy2 - dy1 * dv2) / det;
                let gy = (dx1 * dv2 - dv1 * dx2) / det;
                let g0 = v0 - gx * x0 - gy * y0;
                if gx.is_finite() && gy.is_finite() && g0.is_finite() {
                    [gx, gy, g0]
                } else {
                    [0.0, 0.0, 1.0 / z0]
                }
            } else {
                [0.0, 0.0, 1.0 / z0]
            }
        } else {
            [0.0, 0.0, 1.0 / z0]
        };
        Some(WorldPlane { homography, inv_z })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn project_plane_homography_depth_and_inverse_hit() {
        let view = WorldView::look_at(
            Vec3::new(0.0, 0.0, 5.0),
            Vec3::ZERO,
            Vec3::Y,
            60.0,
            16.0 / 9.0,
            0.1,
            100.0,
        );
        let center = Vec3::new(0.5, 0.2, 0.0);
        let normal = Vec3::new(0.5, 0.0, 0.866_025_4).normalize();
        let vp = [1280.0, 720.0];
        let box_sz = [200.0, 100.0];
        let world_sz = [2.0, 1.0];
        let plane = view
            .project_plane(center, Some(normal), world_sz, box_sz, vp)
            .expect("visible tilted panel");

        // Center (0, 0) matches WorldView::project(center) exactly.
        let (px, py, pz) = view.project(center, vp[0], vp[1]).unwrap();
        let [sx, sy] = og_draw::paint::transform_point(&plane.homography, 0.0, 0.0).unwrap();
        assert!((sx - px).abs() < 1e-3 && (sy - py).abs() < 1e-3);

        // Tilted normal produces a true projective homography (`g != 0`).
        assert!(og_draw::paint::is_projective(&plane.homography));

        // Exact affine inv_z recovers linear view depth at center and corners.
        let rec_z0 = 1.0 / (plane.inv_z[0] * sx + plane.inv_z[1] * sy + plane.inv_z[2]);
        assert!((rec_z0 - pz).abs() < 1e-3);

        let right_dir = Vec3::Y.cross(normal).normalize();
        let down_dir = right_dir.cross(normal).normalize();
        let corner_world = center + right_dir * 1.0 + down_dir * 0.5;
        let (cx, cy, cz) = view.project(corner_world, vp[0], vp[1]).unwrap();
        let [hx, hy] = og_draw::paint::transform_point(&plane.homography, 100.0, 50.0).unwrap();
        assert!((hx - cx).abs() < 1e-2 && (hy - cy).abs() < 1e-2);
        let rec_zc = 1.0 / (plane.inv_z[0] * hx + plane.inv_z[1] * hy + plane.inv_z[2]);
        assert!((rec_zc - cz).abs() < 1e-2);

        // Inverse homography maps a screen click back to exact local panel coordinates.
        let (inv, _) = og_draw::paint::transform_inverse(&plane.homography).unwrap();
        let [lx, ly] = og_draw::paint::transform_point(&inv, hx, hy).unwrap();
        assert!((lx - 100.0).abs() < 1e-2 && (ly - 50.0).abs() < 1e-2);
    }
}
