//! The directional light's shadow views (`docs/design.md` 2.6): cascades
//! nested round the camera, or one fixed shadow box.
//!
//! A cascade is a square of the light's space round the *anchor* (the
//! camera's position; an orthographic view's centre) that shades every
//! point within its radius of it, each cascade wider than the one before.
//! Its centre is the anchor snapped to a grid of [`GRID`] cells across the
//! map, so its view stays the same while the anchor stays in one cell: a
//! camera that turns keeps every cascade's view, and one that walks moves
//! a cascade once per cell it crosses (the wide ones seldom). A layer
//! drawn from a view holds what stood still until then
//! (`shadow_cache.rs`), where a cascade fitted to the camera's slice was
//! drawn again on every frame the camera moved. Unreal's virtual shadow
//! maps nest their clipmap levels round the camera this way, and
//! CryEngine's cached cascades recentre in steps.
//!
//! The lit shaders pick a point's cascade by its distance from the anchor
//! (lighting.wgsl `cascade_index`), which is the same in every view of
//! the frame: a probe's face or a reflection is shaded behind the camera
//! as before it.

use crate::frame::{CASCADES, CameraFrame, Frustum, frustum_planes};
use crate::scene::{Camera, Projection};
use glam::{Mat4, Vec3};

/// How far the cascade splits lean towards a logarithmic distribution (0 =
/// uniform, 1 = logarithmic).
const SPLIT_LAMBDA: f32 = 0.8;

/// The cells across a cascade's map that its centre snaps to. Snapping at
/// 1/32 of the map keeps spare margin tight (~3% vs ~6% at 16) while still
/// keeping static cascades valid across small camera steps.
const GRID: u32 = 32;

/// The texels a cascade's map keeps past what it shades on each side, for
/// the receiver's normal offset and the filter's taps.
const EDGE: u32 = 4;

/// The steps per octave the cascades' reach is rounded up to where the
/// scene ends before the shadow distance, so a camera walking through a
/// small scene resizes them seldom.
const REACH_STEPS: f32 = 8.0;

/// One cascade of the directional light.
pub(crate) struct Cascade {
    pub view_proj: Mat4,
    /// What the layer holds: its box. The casters a layer keeps are
    /// culled to it, whatever the camera sees.
    pub frustum: Frustum,
    /// What a frame's own casters are culled to: the box, and the camera's
    /// view of what the cascade shades swept towards the light.
    pub seen: Frustum,
    /// World-unit normal offset and the depth bias in the cascade's normalized depth.
    pub normal_offset: f32,
    pub depth_bias: f32,
    /// How far from the anchor it shades (m).
    pub split_far: f32,
    /// Where it starts to fade into the next cascade (from the anchor;
    /// equal to `split_far` without blending).
    pub blend_start: f32,
    /// The farthest from the camera a point it shades lies (m). Infinite
    /// for an orthographic view and a fixed box.
    pub reach: f32,
    /// A fixed shadow box ([`fit_box`]): three.js's shadow camera, whose
    /// `depth_bias` is the game's (`DirectionalLight::shadow_bias`), not a
    /// texel, so every receiver is compared towards the light by it, as
    /// three.js compares, and none past its own depth (lighting.wgsl
    /// `shadow_closed`, a quarter of a cascade's one-texel bias).
    pub fixed_box: bool,
}

/// The camera's projection with its near and far planes moved to `n` and `f`.
fn slice_projection(cam: &Camera, aspect: f32, n: f32, f: f32) -> Mat4 {
    let n = match cam.projection {
        Projection::Perspective { .. } | Projection::PerspectiveShifted { .. } => n.max(1e-4),
        Projection::Orthographic { .. } => n,
    };
    cam.projection.matrix(aspect, n, f)
}

/// The scene's `origin` in light space past whole `step`s (f64): added to
/// a light-space position before it is snapped to `step` and taken off
/// after, the grid lies where it would at origin zero (`origin.rs`).
fn origin_rest(step: f32, rotation: Mat4, origin: Vec3) -> Vec3 {
    if origin == Vec3::ZERO {
        return Vec3::ZERO;
    }
    let o = rotation.as_dmat4().transform_point3(origin.as_dvec3());
    let t = f64::from(step);
    Vec3::new(
        o.x.rem_euclid(t) as f32,
        o.y.rem_euclid(t) as f32,
        o.z.rem_euclid(t) as f32,
    )
}

/// Snaps a shadow box's centre in light space to the texel grid through
/// the world's zero, so the texels do not swim.
fn snap_texel(c_ls: &mut Vec3, texel: f32, rotation: Mat4, origin: Vec3) {
    let rest = origin_rest(texel, rotation, origin);
    c_ls.x = ((c_ls.x + rest.x) / texel).floor() * texel - rest.x;
    c_ls.y = ((c_ls.y + rest.y) / texel).floor() * texel - rest.y;
}

/// The cell centre nearest `p_ls` on the grid of `cell` through the
/// world's zero, across the light and along it: at most half a cell from
/// `p_ls` on each axis.
fn snap_cell(p_ls: Vec3, cell: f32, rotation: Mat4, origin: Vec3) -> Vec3 {
    let rest = origin_rest(cell, rotation, origin);
    ((p_ls + rest) / cell + 0.5).floor() * cell - rest
}

/// `d` rounded up to one of [`REACH_STEPS`] steps of its octave.
fn round_up(d: f32) -> f32 {
    let step = 2f32.powi(d.log2().floor() as i32) / REACH_STEPS;
    (d / step).ceil() * step
}

#[allow(clippy::too_many_arguments)]
/// One shadow map over a fixed box (DirectionalLight::shadow_box): `half`
/// metres either side across the light, centred at `focus`, its depth from
/// the scene's bounds on the light's side to the box's far side; snapped to
/// whole texels so it does not shimmer as the camera moves. Its slice reaches
/// every view depth: what lies outside the box reads as lit.
pub(crate) fn fit_box(
    to_light: Vec3,
    bounds: (Vec3, f32),
    focus: Vec3,
    half: f32,
    map_size: u32,
    bias: f32,
    normal_bias: f32,
    origin: Vec3,
) -> Vec<Cascade> {
    let up = if to_light.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    let rotation = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, -to_light, up);
    let bounds_ls = rotation.transform_point3(bounds.0);
    let radius = half.max(0.5);
    let texel = 2.0 * radius / map_size as f32;
    let mut c_ls = rotation.transform_point3(focus);
    snap_texel(&mut c_ls, texel, rotation, origin);
    let top = (bounds_ls.z + bounds.1).max(c_ls.z + radius) + texel;
    let bottom = (bounds_ls.z - bounds.1).min(c_ls.z - radius);
    let depth_range = top - bottom;
    let view = Mat4::from_translation(Vec3::new(-c_ls.x, -c_ls.y, -top)) * rotation;
    let proj = glam::camera::rh::proj::directx::orthographic(
        -radius,
        radius,
        -radius,
        radius,
        0.0,
        depth_range,
    );
    let view_proj = proj * view;
    vec![Cascade {
        view_proj,
        frustum: Frustum(frustum_planes(view_proj).to_vec()),
        seen: Frustum(frustum_planes(view_proj).to_vec()),
        normal_offset: texel.max(normal_bias),
        depth_bias: texel.max(bias) / depth_range,
        split_far: 1.0e7,
        blend_start: 1.0e7,
        reach: f32::INFINITY,
        fixed_box: true,
    }]
}

/// Fits `count` (1 to [`CASCADES`]) cascades round the camera, out to the
/// shadow distance `max_distance` or the far side of `bounds` (center,
/// radius) if that is nearer: the anchor they are nested round, then the
/// cascades. Their radii depend only on the camera's intrinsics, the
/// shadow distance and `bounds`; their centres are the anchor snapped to
/// each one's grid ([`GRID`]), in whole texels, so the texels do not swim
/// and a view holds while the anchor stays in its cell. The depth range
/// reaches towards the light far enough to keep every caster inside
/// `bounds`, in whole cells. With `blend` (a fraction of each cascade's
/// ring, 0 none) the lit shaders fade from a cascade into the next, which
/// holds all of it, over that much of its outer edge.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fit_cascades(
    cam: &Camera,
    frame: &CameraFrame,
    aspect: f32,
    to_light: Vec3,
    bounds: (Vec3, f32),
    max_distance: f32,
    map_size: u32,
    count: usize,
    blend: f32,
    origin: Vec3,
) -> (Vec3, Vec<Cascade>) {
    let count = count.clamp(1, CASCADES);
    let forward = frame.forward;
    let near_depth = cam.near.max(0.0);
    // The anchor, the nearest and farthest distance shaded from it, and
    // how the splits between them are spread.
    let (anchor, near, far, lambda, persp_k2) = match cam.projection {
        Projection::Perspective { fov_y_degrees }
        | Projection::PerspectiveShifted { fov_y_degrees, .. } => {
            // A far corner's transverse slope squared (tan_x^2 + tan_y^2).
            let t = (fov_y_degrees.to_radians() * 0.5).tan();
            let k2 = match cam.projection {
                Projection::PerspectiveShifted { shift, .. } => {
                    let shift = shift.abs() * 2.0;
                    let x = t * aspect * (1.0 + shift.x);
                    let y = t * (1.0 + shift.y);
                    x * x + y * y
                }
                _ => t * t * (1.0 + aspect * aspect),
            };
            let corner = (1.0 + k2).sqrt();
            // Fixed solely by camera frustum and max_distance (never `bounds.0`
            // distance) so walking does not resize cascades or jump texels.
            let far = (cam.far * corner).min(max_distance);
            (cam.position, near_depth, far, SPLIT_LAMBDA, Some(k2))
        }
        Projection::Orthographic { height } => {
            // The view's box up to the far side of the scene: its centre,
            // and the sphere round it.
            let far_depth = ((bounds.0 - cam.position).dot(forward) + bounds.1)
                .min(cam.far)
                .min(max_distance);
            let hd = (far_depth - near_depth) * 0.5;
            let hh = height.abs() * 0.5;
            let hw = hh * aspect;
            let radius = (hh * hh + hw * hw + hd * hd).sqrt();
            let anchor = cam.position + forward * (near_depth + hd);
            (
                anchor,
                0.0,
                if hd > 5e-5 { round_up(radius) } else { 0.0 },
                0.0,
                None,
            )
        }
    };
    if far <= near + 1e-4 {
        return (anchor, Vec::new());
    }
    let log_near = near.max(far * 1e-4);
    let mut splits = [near; CASCADES + 1];
    for (i, split) in splits.iter_mut().enumerate().take(count + 1).skip(1) {
        let t = i as f32 / count as f32;
        let log = log_near * (far / log_near).powf(t);
        let uniform = near + (far - near) * t;
        *split = lambda * log + (1.0 - lambda) * uniform;
    }
    splits[count] = far;

    let up = if to_light.y.abs() > 0.99 {
        Vec3::Z
    } else {
        Vec3::Y
    };
    // World to light space: the light looks along -to_light.
    let rotation = glam::camera::rh::view::look_at_mat4(Vec3::ZERO, -to_light, up);
    let bounds_top = rotation.transform_point3(bounds.0).z + bounds.1;
    let anchor_ls = rotation.transform_point3(anchor);
    let anchor_depth = (anchor - cam.position).dot(forward);
    let blend = blend.clamp(0.0, 1.0);
    let cell_texels = (map_size / GRID).max(1);
    let mut cascades = Vec::with_capacity(count);
    for i in 0..count {
        let shaded = splits[i + 1];
        // Fit each perspective cascade to the tight bounding sphere of its
        // frustum slice `[z_start, z_end]` (including the previous cascade's
        // blend band so transitions never clip), yielding ~1.7x higher linear
        // shadow texel density (~3x texels/m^2) than camera-centered spheres.
        let (slice_center_ls, fit_radius) = if let Some(k2) = persp_k2
            && count > 1
        {
            let z0 = if i == 0 {
                near
            } else {
                splits[i] - (splits[i] - splits[i - 1]) * blend
            };
            let z1 = shaded;
            let d = (0.5 * (z0 + z1) * (1.0 + k2)).min(z1);
            let r0 = ((d - z0) * (d - z0) + z0 * z0 * k2).sqrt();
            let r1 = ((z1 - d) * (z1 - d) + z1 * z1 * k2).sqrt();
            let center = anchor + forward * d;
            (rotation.transform_point3(center), r0.max(r1).min(shaded))
        } else {
            (anchor_ls, shaded)
        };
        // Half a cell wider than what it shades (the snapped centre is at most
        // half a cell from the slice centre), plus the filter edge margin.
        let spare = (cell_texels + 2 * EDGE).min(map_size / 2);
        let radius = fit_radius / (1.0 - spare as f32 / map_size as f32);
        let texel = 2.0 * radius / map_size as f32;
        let cell = cell_texels as f32 * texel;
        let c_ls = snap_cell(slice_center_ls, cell, rotation, origin);
        let above = (bounds_top - c_ls.z).max(radius);
        let top = c_ls.z + (above / cell).ceil() * cell + texel;
        let bottom = c_ls.z - radius;
        let depth_range = top - bottom;
        let view = Mat4::from_translation(Vec3::new(-c_ls.x, -c_ls.y, -top)) * rotation;
        let proj = glam::camera::rh::proj::directx::orthographic(
            -radius,
            radius,
            -radius,
            radius,
            0.0,
            depth_range,
        );
        let view_proj = proj * view;
        let planes = frustum_planes(view_proj).to_vec();
        // A frame's own casters: inside the box, and inside what the
        // camera sees of the cascade swept towards the light. A point p is
        // in the sweep when p - t * to_light lies in the view for some
        // t >= 0; every plane of the view whose inward normal faces the
        // light must hold at p itself (t only makes it harder), the others
        // can be met by moving far enough. Keeping just those planes is a
        // conservative sweep.
        let slice = slice_projection(
            cam,
            aspect,
            (anchor_depth - shaded).max(near_depth),
            (anchor_depth + shaded).min(cam.far),
        ) * frame.view;
        let mut seen = planes.clone();
        seen.extend(
            frustum_planes(slice)
                .into_iter()
                .filter(|p| p.truncate().dot(to_light) >= 0.0),
        );
        cascades.push(Cascade {
            view_proj,
            frustum: Frustum(planes),
            seen: Frustum(seen),
            normal_offset: texel,
            depth_bias: texel / depth_range,
            split_far: shaded,
            blend_start: shaded - (shaded - splits[i]) * blend,
            reach: if frame.orthographic {
                f32::INFINITY
            } else {
                shaded
            },
            fixed_box: false,
        });
    }
    (anchor, cascades)
}
