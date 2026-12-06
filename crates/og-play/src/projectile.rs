//! Deterministic spatial gameplay primitives:
//! - [`ProjectileSweep`]: fixed-tick continuous parabolic/linear swept projectile
//!   against [`Hurt`] volumes and [`Colliders`] with pierce budget.
//! - [`AoeQuery`]: sphere, cylinder, cone, and ring area queries with optional LOS.
//! - [`TargetLock`]: sticky target-lock helper with angular hysteresis & occlusion grace.

use crate::candidates::Candidate;
use crate::contact::touch;
use crate::hits::{Colliders, Hurt, MAX_STEPS};
use crate::shape::{Pose, Shape};
use og_core::glam::{Quat, Vec3};
use og_core::math;
use std::collections::BTreeSet;

/// Parameters and state for one deterministic projectile swept across a tick.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileSweep {
    pub entity: u64,
    pub owner: u64,
    pub team: u32,
    pub position: Vec3,
    pub velocity: Vec3,
    pub gravity: Vec3,
    pub radius: f32,
    /// Maximum targets the projectile can pierce before expiring (`0` = stop on first hit).
    pub max_pierce: u32,
    /// Targets already pierced so far.
    pub pierced: u32,
    /// Collider layers it hits; `0` ignores world colliders.
    pub colliders: u32,
}

/// One deterministic contact recorded along a projectile's swept arc.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectileHit {
    pub projectile: u64,
    pub owner: u64,
    pub target: u64,
    /// Hurt volume entity, or `0` for a world collider.
    pub hurt: u64,
    /// Normalized time along the tick (`0.0..=1.0`).
    pub t: f32,
    pub point: Vec3,
    pub normal: Vec3,
}

/// Result of advancing a [`ProjectileSweep`] by `dt`.
#[derive(Clone, Debug, PartialEq)]
pub struct ProjectileStep {
    pub position: Vec3,
    pub velocity: Vec3,
    pub pierced: u32,
    pub expired: bool,
    pub hits: Vec<ProjectileHit>,
}

impl ProjectileSweep {
    /// Sweeps the projectile deterministically over `dt` seconds along its
    /// parabolic trajectory `p(u) = p0 + v0*(u*dt) + 0.5*g*(u*dt)^2`, testing
    /// against AABB-pruned `hurts` and `colliders`, skipping entities in `already_hit`.
    pub fn step(
        &self,
        dt: f32,
        hurts: &[Hurt],
        colliders: &dyn Colliders,
        already_hit: &BTreeSet<u64>,
    ) -> ProjectileStep {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        let radius = self.radius.max(0.01);
        let p0 = self.position;
        let v0 = self.velocity;
        let g = self.gravity;
        let p_end = p0 + v0 * dt + g * (0.5 * dt * dt);
        let v_end = v0 + g * dt;

        // Number of substeps so the sphere moves at most its radius per step.
        let approx_dist = (p_end - p0).length() + 0.25 * g.length() * dt * dt;
        let n_steps = ((approx_dist / radius).ceil().clamp(1.0, MAX_STEPS as f32)) as u32;

        // Compute arc AABB envelope for quick hurt pruning.
        let p_mid = p0 + v0 * (0.5 * dt) + g * (0.125 * dt * dt);
        let r_pad = Vec3::splat(radius * 1.5);
        let env_min = p0.min(p_mid).min(p_end) - r_pad;
        let env_max = p0.max(p_mid).max(p_end) + r_pad;

        let pruned_hurts: Vec<&Hurt> = hurts
            .iter()
            .filter(|h| {
                if h.team == self.team || h.owner == self.owner || already_hit.contains(&h.owner) {
                    return false;
                }
                let (hmin, hmax) = h.solid.aabb();
                hmin.x <= env_max.x
                    && hmax.x >= env_min.x
                    && hmin.y <= env_max.y
                    && hmax.y >= env_min.y
                    && hmin.z <= env_max.z
                    && hmax.z >= env_min.z
            })
            .collect();

        let shape = Shape::Sphere { radius };
        let mut seen: BTreeSet<u64> = already_hit.clone();
        let mut hits = Vec::new();
        let mut pierced = self.pierced;
        let mut expired = false;
        let mut final_pos = p_end;
        let mut final_vel = v_end;

        for step in 1..=n_steps {
            let u = step as f32 / n_steps as f32;
            let t_sec = u * dt;
            let pos = p0 + v0 * t_sec + g * (0.5 * t_sec * t_sec);
            let pose = Pose::new(pos, Quat::IDENTITY);
            let solid = shape.place(&pose);

            let mut step_hits: Vec<ProjectileHit> = Vec::new();
            for h in &pruned_hurts {
                if seen.contains(&h.owner) {
                    continue;
                }
                if let Some(c) = touch(&solid, &h.solid) {
                    seen.insert(h.owner);
                    step_hits.push(ProjectileHit {
                        projectile: self.entity,
                        owner: self.owner,
                        target: h.owner,
                        hurt: h.entity,
                        t: u,
                        point: c.point,
                        normal: c.normal,
                    });
                }
            }
            if self.colliders != 0 {
                for (e, c) in colliders.overlap(&shape, &pose, self.colliders, self.owner) {
                    if e != self.entity && e != self.owner && !seen.contains(&e) {
                        seen.insert(e);
                        step_hits.push(ProjectileHit {
                            projectile: self.entity,
                            owner: self.owner,
                            target: e,
                            hurt: 0,
                            t: u,
                            point: c.point,
                            normal: c.normal,
                        });
                    }
                }
            }
            step_hits.sort_by_key(|h| (h.hurt == 0, h.target));
            for h in step_hits {
                let is_world_collider = h.hurt == 0;
                hits.push(h);
                if is_world_collider || pierced >= self.max_pierce {
                    expired = true;
                    final_pos = h.point;
                    final_vel = v0 + g * t_sec;
                    break;
                }
                pierced += 1;
            }
            if expired {
                break;
            }
        }

        ProjectileStep {
            position: final_pos,
            velocity: final_vel,
            pierced,
            expired,
            hits,
        }
    }
}

/// Area-of-effect shape for [`AoeQuery`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum AoeShape {
    Sphere {
        radius: f32,
    },
    Cylinder {
        radius: f32,
        half_height: f32,
    },
    Cone {
        range: f32,
        half_angle: f32,
        forward: Vec3,
    },
    Ring {
        inner_radius: f32,
        outer_radius: f32,
        half_height: f32,
    },
}

/// Parameters for a deterministic one-shot area query.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AoeQuery {
    pub origin: Vec3,
    pub shape: AoeShape,
    /// Optional cap on returned visible results (`0` = unlimited).
    pub limit: u32,
}

impl AoeQuery {
    /// Evaluates the area query deterministically over `points`, sorted nearest
    /// first (tie-broken by entity id), with optional line-of-sight `sight` filter.
    pub fn query(
        &self,
        points: &[(u64, Vec3)],
        sight: Option<&dyn Fn(u64, Vec3) -> bool>,
    ) -> Vec<Candidate> {
        let mut matched: Vec<(f32, u64, f32, Vec3)> = Vec::new();
        for &(entity, at) in points {
            let d = at - self.origin;
            let dist_sq = d.length_squared();
            if dist_sq.is_nan() {
                continue;
            }
            let (in_shape, angle) = match self.shape {
                AoeShape::Sphere { radius } => (radius > 0.0 && dist_sq <= radius * radius, 0.0),
                AoeShape::Cylinder {
                    radius,
                    half_height,
                } => {
                    let xz_sq = d.x * d.x + d.z * d.z;
                    (
                        radius > 0.0
                            && half_height >= 0.0
                            && xz_sq <= radius * radius
                            && d.y.abs() <= half_height,
                        0.0,
                    )
                }
                AoeShape::Cone {
                    range,
                    half_angle,
                    forward,
                } => {
                    if range <= 0.0 || dist_sq > range * range {
                        (false, 0.0)
                    } else {
                        let dist = dist_sq.sqrt();
                        let fwd = forward.normalize_or(Vec3::Z);
                        let ang = if dist > 1e-6 {
                            math::acos((d.dot(fwd) / dist).clamp(-1.0, 1.0))
                        } else {
                            0.0
                        };
                        (ang <= half_angle, ang)
                    }
                }
                AoeShape::Ring {
                    inner_radius,
                    outer_radius,
                    half_height,
                } => {
                    let xz_sq = d.x * d.x + d.z * d.z;
                    let r_in = inner_radius.max(0.0);
                    (
                        outer_radius > r_in
                            && half_height >= 0.0
                            && xz_sq >= r_in * r_in
                            && xz_sq <= outer_radius * outer_radius
                            && d.y.abs() <= half_height,
                        0.0,
                    )
                }
            };
            if in_shape {
                matched.push((dist_sq, entity, angle, at));
            }
        }
        matched.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        let mut out = Vec::new();
        for (dist_sq, entity, angle, at) in matched {
            let visible = sight.is_none_or(|f| f(entity, at));
            if self.limit > 0 {
                if visible {
                    out.push(Candidate {
                        entity,
                        distance: dist_sq.sqrt(),
                        angle,
                        visible: true,
                    });
                    if out.len() >= self.limit as usize {
                        break;
                    }
                }
            } else {
                out.push(Candidate {
                    entity,
                    distance: dist_sq.sqrt(),
                    angle,
                    visible,
                });
            }
        }
        out
    }
}

/// Sticky target-lock state with angular hysteresis and occlusion grace ticks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct TargetLockState {
    pub locked: u64,
    pub occluded_ticks: u32,
}

/// Parameters for [`target_lock`].
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TargetLockDesc {
    pub origin: Vec3,
    pub forward: Vec3,
    pub max_range: f32,
    /// Acquire half-angle (radians).
    pub acquire_cone: f32,
    /// Keep-lock half-angle (radians, wider than `acquire_cone` for hysteresis).
    pub keep_cone: f32,
    /// Ticks an occluded locked target is kept before releasing.
    pub occlusion_grace_ticks: u32,
}

/// Updates sticky target lock deterministically over `points` and optional LOS `sight`.
pub fn target_lock(
    state: TargetLockState,
    desc: &TargetLockDesc,
    points: &[(u64, Vec3)],
    sight: Option<&dyn Fn(u64, Vec3) -> bool>,
) -> TargetLockState {
    let fwd = desc.forward.normalize_or(Vec3::Z);
    let max_range_sq = desc.max_range.max(0.0) * desc.max_range.max(0.0);
    if state.locked != 0
        && let Some(&(_, at)) = points.iter().find(|&&(e, _)| e == state.locked)
    {
        let d = at - desc.origin;
        let dist_sq = d.length_squared();
        if dist_sq <= max_range_sq {
            let dist = dist_sq.sqrt();
            let ang = if dist > 1e-6 {
                math::acos((d.dot(fwd) / dist).clamp(-1.0, 1.0))
            } else {
                0.0
            };
            if ang <= desc.keep_cone {
                let visible = sight.is_none_or(|f| f(state.locked, at));
                if visible {
                    return TargetLockState {
                        locked: state.locked,
                        occluded_ticks: 0,
                    };
                }
                if state.occluded_ticks < desc.occlusion_grace_ticks {
                    return TargetLockState {
                        locked: state.locked,
                        occluded_ticks: state.occluded_ticks + 1,
                    };
                }
            }
        }
    }
    // Acquire best visible target inside acquire_cone by smallest angle then distance.
    let mut best: Option<(f32, f32, u64)> = None;
    for &(entity, at) in points {
        let d = at - desc.origin;
        let dist_sq = d.length_squared();
        if dist_sq > max_range_sq || dist_sq.is_nan() {
            continue;
        }
        let dist = dist_sq.sqrt();
        let ang = if dist > 1e-6 {
            math::acos((d.dot(fwd) / dist).clamp(-1.0, 1.0))
        } else {
            0.0
        };
        if ang > desc.acquire_cone {
            continue;
        }
        if sight.is_some_and(|f| !f(entity, at)) {
            continue;
        }
        let better = match best {
            None => true,
            Some((ba, bd, be)) => {
                ang < ba || (ang == ba && (dist_sq < bd || (dist_sq == bd && entity < be)))
            }
        };
        if better {
            best = Some((ang, dist_sq, entity));
        }
    }
    TargetLockState {
        locked: best.map_or(0, |(_, _, e)| e),
        occluded_ticks: 0,
    }
}
