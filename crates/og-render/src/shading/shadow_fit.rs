//! The directional light's shadow views: cascades
//! nested round the camera, and past them the far static view
//! ([`fit_far`]).
//!
//! A cascade is a square of the light's space round the *anchor* (the
//! camera's position; an orthographic view's centre) that shades every
//! point within its radius of it, each cascade wider than the one before.
//! Its centre is the anchor snapped to a grid of [`GRID`] cells across the
//! map, so its view stays the same while the anchor stays in one cell: a
//! perspective camera that turns keeps every cascade's view (an
//! orthographic view's centre turns with it), and one that walks moves
//! a cascade once per cell it crosses (the wide ones seldom). A layer
//! drawn from a view holds what stood still until then
//! (`shadow_cache.rs`); a cascade fitted to the camera's view slice would
//! be drawn again on every frame the camera turned. Unreal's virtual shadow
//! maps nest their clipmap levels round the camera this way, and
//! CryEngine's cached cascades recentre in steps.
//!
//! The lit shaders pick a point's cascade by its distance from the anchor
//! (shadow_sun.wgsl `cascade_index`), which is the same in every view of
//! the frame: a probe's face or a reflection is shaded behind the camera
//! as before it.

use crate::frame::{CASCADES, CameraFrame, Frustum, frustum_planes};
use crate::scene::{Camera, Projection};
use glam::{Mat4, Vec3};

/// The fraction of each cascade's ring over which it fades into the next
/// (under TAA one cascade a pixel, dithered across it; shadow_sun.wgsl).
const BLEND: f32 = 0.1;

/// How far the cascade splits lean towards a logarithmic distribution (0 =
/// uniform, 1 = logarithmic).
const SPLIT_LAMBDA: f32 = 0.8;

/// The cells across a cascade's map that its centre snaps to. The map is
/// half a cell and [`EDGE`] wider each side than the radius it shades (its
/// texels about 4 % coarser), and its view changes once per sixteenth of
/// that radius the camera travels.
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
    /// A texel in metres (the receivers' normal offset) and in the
    /// cascade's normalized depth (their depth bias).
    pub normal_offset: f32,
    pub depth_bias: f32,
    /// How far from the anchor it shades (m).
    pub split_far: f32,
    /// How far across the light from its box's middle a point it shades lies,
    /// from wherever in its cell the anchor stands (m).
    pub across: f32,
    /// Where it starts to fade into the next cascade (from the anchor;
    /// equal to `split_far` without blending).
    pub blend_start: f32,
    /// The farthest from the camera a point it shades lies (m). Infinite
    /// for an orthographic view.
    pub reach: f32,
}

impl Cascade {
    /// The camera's swept planes after the light box's planes. Pad the
    /// clip on redraw so a small camera movement need not redraw it.
    /// A guard covers today's receivers if each of its planes is no more
    /// restrictive than a current plane everywhere on the receiver sphere.
    /// Moving from such a receiver towards the same sun only increases
    /// the guard-plane distance (the sweep below selects those normals).
    pub(crate) fn guard_overlay(&mut self, anchor: Vec3, previous: &[glam::Vec4]) -> bool {
        let clip = &mut self.seen.0[self.frustum.0.len()..];
        let covers = previous.iter().all(|old| {
            clip.iter().any(|new| {
                let delta = *old - *new;
                delta.dot(anchor.extend(1.0)) >= delta.truncate().length() * self.split_far
            })
        });
        for p in clip {
            p.w += self.split_far / GRID as f32;
        }
        covers
    }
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

/// The cell centre nearest `p_ls` on the grid of `cell` through the
/// world's zero, across the light and along it: at most half a cell from
/// `p_ls` on each axis.
pub(crate) fn snap_cell(p_ls: Vec3, cell: f32, rotation: Mat4, origin: Vec3) -> Vec3 {
    let rest = origin_rest(cell, rotation, origin);
    ((p_ls + rest) / cell + 0.5).floor() * cell - rest
}

/// The grid of one sun map. A sliced cascade follows its own last draw.
#[derive(Clone, Copy, Default)]
pub(crate) struct SunGrid {
    direction: Vec3,
    offset: glam::DVec2,
}

impl SunGrid {
    fn fit(
        &mut self,
        light: Vec3,
        anchor: Vec3,
        origin: Vec3,
        cell: f32,
        reach: f32,
    ) -> (Mat4, Vec3) {
        let turn = |light: Vec3| {
            let up = if light.y.abs() > 0.99 {
                Vec3::Z
            } else {
                Vec3::Y
            };
            glam::camera::rh::view::look_at_mat4(Vec3::ZERO, -light, up)
        };
        let rotation = turn(light);
        if self.direction != Vec3::ZERO && self.direction != light {
            // Hold the grid still at the sunward pole of the shaded sphere.
            // Holding it at the receiver instead lets a long shadow's caster
            // cross texels while its tip stands still, then jumps. Project the
            // same absolute pivot both ways, even on an origin shift.
            let p = anchor.as_dvec3() + origin.as_dvec3() + (light * reach).as_dvec3();
            let project = |r: Mat4| r.as_dmat4().transform_point3(p).truncate();
            self.offset += project(rotation) - project(turn(self.direction));
            self.offset %= f64::from(cell);
        }
        self.direction = light;
        let offset = self.offset.as_vec2().extend(0.0);
        let centre = snap_cell(
            rotation.transform_point3(anchor) - offset,
            cell,
            rotation,
            origin,
        );
        (rotation, centre + offset)
    }
}

/// `d` rounded up to one of [`REACH_STEPS`] steps of its octave.
fn round_up(d: f32) -> f32 {
    let step = 2f32.powi(d.log2().floor() as i32) / REACH_STEPS;
    (d / step).ceil() * step
}

/// Fits `count` (1 to [`CASCADES`]) cascades round the camera, out to the
/// shadow distance `max_distance` or the far side of `bounds` (center,
/// radius) if that is nearer: the anchor they are nested round, then the
/// cascades. Their radii depend only on the camera's intrinsics, the
/// shadow distance and `bounds`; their centres are the anchor snapped to
/// each one's grid ([`GRID`]), in whole texels, so the texels do not swim
/// and a view holds while the anchor stays in its cell. The depth range
/// reaches towards the light far enough to keep every caster inside
/// `bounds`, in whole cells. The lit shaders fade from a cascade into the
/// next, which holds all of it, over [`BLEND`] of its ring's outer edge.
#[allow(clippy::too_many_arguments)]
pub(crate) fn fit_cascades(
    cam: &Camera,
    frame: &CameraFrame,
    aspect: f32,
    grids: &mut [SunGrid],
    light: Vec3,
    sliced_refresh: Option<usize>,
    bounds: (Vec3, f32),
    max_distance: f32,
    map_size: u32,
    origin: Vec3,
) -> (Vec3, Vec<Cascade>) {
    let count = grids.len();
    let forward = frame.forward;
    let near_depth = cam.near.max(0.0);
    // The anchor, the nearest and farthest distance shaded from it, and
    // how the splits between them are spread.
    let (anchor, near, far, lambda) = match cam.projection {
        Projection::Perspective { fov_y_degrees }
        | Projection::PerspectiveShifted { fov_y_degrees, .. } => {
            // A far corner's distance from the camera over its view depth.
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
            (cam.position, near_depth, far, SPLIT_LAMBDA)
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

    let anchor_depth = (anchor - cam.position).dot(forward);
    let cell_texels = (map_size / GRID).max(1);
    let mut cascades = Vec::with_capacity(count);
    for (i, grid) in grids.iter_mut().enumerate() {
        // A sliced cascade can wait for its turn unless the light cuts.
        let to_light = if sliced_refresh.is_some_and(|slot| slot != i)
            && grid.direction.dot(light) >= 0.5_f32.to_radians().cos()
        {
            grid.direction
        } else {
            light
        };
        let shaded = splits[i + 1];
        // Half a cell wider than what it shades (the anchor is that far
        // from the snapped centre at most), and the edge.
        let spare = (cell_texels + 2 * EDGE).min(map_size / 2);
        let radius = shaded / (1.0 - spare as f32 / map_size as f32);
        let texel = 2.0 * radius / map_size as f32;
        let cell = cell_texels as f32 * texel;
        let (rotation, c_ls) = grid.fit(to_light, anchor, origin, cell, shaded);
        let bounds_top = rotation.transform_point3(bounds.0).z + bounds.1;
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
            across: shaded + cell * std::f32::consts::FRAC_1_SQRT_2,
            blend_start: shaded - (shaded - splits[i]) * BLEND,
            reach: if frame.orthographic {
                f32::INFINITY
            } else {
                shaded
            },
        });
    }
    (anchor, cascades)
}

/// How far from the anchor the far static view shades (m): the square it
/// covers is twice that across.
pub(crate) const FAR_REACH: f32 = 1024.0;

/// The sun's far static view: past the cascades, its static casters drawn
/// into a square of the shadow atlas (shadow_atlas.rs `far_rect`), read
/// where the cascades end (shadow_sun.wgsl `far_shadow`).
pub(crate) struct FarView {
    pub view_proj: Mat4,
    pub frustum: Frustum,
    /// A texel in metres (the receivers' normal offset) and in the view's
    /// normalized depth (their depth bias).
    pub normal_offset: f32,
    pub depth_bias: f32,
}

/// Fits the far static view round `anchor` (the cascades', shadow_fit.rs
/// `fit_cascades`) on a map of `side` texels: a square of the light's
/// space [`FAR_REACH`] each way, snapped as a cascade is to a grid of
/// [`GRID`] cells across, so it is drawn again only when the anchor
/// crosses a cell (about 70 m), its depth reaching towards the light over
/// `bounds` (center, radius) in whole cells. None where the cascades
/// (shading out to `near`) already reach the far side of `bounds`, or past
/// [`FAR_REACH`].
pub(crate) fn fit_far(
    grid: &mut SunGrid,
    anchor: Vec3,
    to_light: Vec3,
    bounds: (Vec3, f32),
    side: u32,
    near: f32,
    origin: Vec3,
) -> Option<FarView> {
    if near >= FAR_REACH || (bounds.0 - anchor).length() + bounds.1 <= near {
        return None;
    }
    let cell_texels = (side / GRID).max(1);
    let spare = (cell_texels + 2 * EDGE).min(side / 2);
    let radius = FAR_REACH / (1.0 - spare as f32 / side as f32);
    let texel = 2.0 * radius / side as f32;
    let cell = cell_texels as f32 * texel;
    let (rotation, c_ls) = grid.fit(to_light, anchor, origin, cell, FAR_REACH);
    let bounds_top = rotation.transform_point3(bounds.0).z + bounds.1;
    let above = (bounds_top - c_ls.z).max(radius);
    let top = c_ls.z + (above / cell).ceil() * cell + texel;
    let depth_range = top - (c_ls.z - radius);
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
    Some(FarView {
        view_proj,
        frustum: Frustum(frustum_planes(view_proj).to_vec()),
        normal_offset: texel,
        depth_bias: texel / depth_range,
    })
}

#[test]
fn turning_sun_keeps_the_distant_pivot_in_its_cell_across_an_origin_shift() {
    let mut grid = SunGrid::default();
    let anchor = Vec3::new(2027.5, 3.5, -1440.25);
    let cell = 0.93;
    let sun = crate::sun_at_hour(7.4, 25.0, 90.0);
    let reach = 14.35;
    let turned = crate::sun_at_hour(7.401, 25.0, 90.0);
    let pivot = anchor + turned * reach;
    let (view, centre) = grid.fit(sun, anchor, Vec3::ZERO, cell, reach);
    let projected = view.transform_point3(anchor);
    assert_eq!(centre, snap_cell(projected, cell, view, Vec3::ZERO));
    let phase = (view.transform_point3(pivot) - centre).truncate();
    let origin = Vec3::new(2048.0, 0.0, -1024.0);
    let local = anchor - origin;
    let (view, centre) = grid.fit(turned, local, origin, cell, reach);
    let now = (view.transform_point3(pivot - origin) - centre).truncate();
    assert!(now.distance(phase) < 0.0005);
}
