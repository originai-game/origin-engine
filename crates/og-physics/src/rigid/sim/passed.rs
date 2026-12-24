//! What the surfaces that moved in the last step passed over: a point that
//! was clear of a collider and that its surface then went past, as ground
//! that rises goes past what lies on it. Where a point is now cannot tell: a
//! drop under a ceiling of one face is as near behind it as a spark a floor
//! rose over. Made and read within a tick, so never saved.

use super::super::{Bvh, BvhBuildStrategy, field_ray};
use super::*;
use rp::BoundingVolume as _;
use std::sync::OnceLock;

/// The furthest a surface carries a point in a step (m): one that goes
/// further was put elsewhere, not moved.
const REACH: f32 = 1.0;

/// A collider, or a height field's, and where it was before the step.
pub(crate) enum Mover {
    /// Moved as it is.
    Rigid(rp::ColliderHandle, rp::Pose),
    /// The height field of a static entity, which may have been reshaped:
    /// its chunks as they were.
    Field(u64, Vec<(rp::SharedShape, rp::Pose)>),
}

/// The colliders a step may have moved.
#[derive(Default)]
pub(crate) struct Movers {
    all: Vec<Mover>,
    /// Those that did move, and a tree of the bounds each went through, its
    /// leaves in their order; made by the first who asks.
    swept: OnceLock<(Vec<usize>, Bvh)>,
}

impl Movers {
    pub(crate) fn new(all: Vec<Mover>) -> Movers {
        Movers {
            all,
            swept: OnceLock::new(),
        }
    }
}

/// Every collider on a body, where it is.
pub(super) fn on_bodies(w: &rp::PhysicsWorld) -> Vec<Mover> {
    let mut all = Vec::with_capacity(w.colliders.len());
    for (_, rb) in w.bodies.iter() {
        for &h in rb.colliders() {
            all.push(Mover::Rigid(h, standing(w, &w.colliders[h])));
        }
    }
    all
}

/// Where `c` is: on its body, as that is now.
fn standing(w: &rp::PhysicsWorld, c: &rp::Collider) -> rp::Pose {
    let body = c.parent().and_then(|h| w.bodies.get(h));
    match (body, c.position_wrt_parent()) {
        (Some(rb), Some(local)) => *rb.position() * *local,
        _ => *c.position(),
    }
}

/// How far over `p`, along the field's own up, its surface is, and the
/// normal out of it; `None` over it or beside it.
fn over(shape: &rp::SharedShape, at: &rp::Pose, p: rp::Vector) -> Option<(rp::Vector, rp::Vector)> {
    let field = shape.as_heightfield()?;
    let up = rp::Ray::new(at.inverse_transform_point(p), rp::Vector::Y);
    let hit = field_ray(field, &up, f32::MAX)?;
    let to = at.transform_point(up.point_at(hit.time_of_impact));
    // The ray meets it from beneath.
    Some((to, at.rotation * -hit.normal))
}

impl Sim {
    /// A tick that steps nothing moves nothing.
    pub(crate) fn hold(&mut self) {
        self.movers = Movers::default();
    }

    /// The chunks of the height field of static `key`, as they are.
    fn field(&self, key: u64) -> impl Iterator<Item = &rp::Collider> {
        let one = self
            .statics
            .get(&key)
            .map(|t| std::slice::from_ref(&t.handle));
        let handles = self.ext.fields.get(&key).map(Vec::as_slice).or(one);
        let handles = handles.unwrap_or_default().iter();
        handles
            .filter_map(|&h| self.world.colliders.get(h))
            .filter(|c| c.shape().as_heightfield().is_some())
    }

    fn swept(&self) -> &(Vec<usize>, Bvh) {
        self.movers.swept.get_or_init(|| {
            let bounds = |m: &Mover| match m {
                Mover::Rigid(h, was) => {
                    let c = self.world.colliders.get(*h)?;
                    let now = standing(&self.world, c);
                    (now != *was).then(|| {
                        c.shape()
                            .compute_aabb(was)
                            .merged(&c.shape().compute_aabb(&now))
                    })
                }
                Mover::Field(key, was) => {
                    let was = was.iter().map(|(s, at)| s.compute_aabb(at));
                    let now = self.field(*key).map(rp::Collider::compute_aabb);
                    was.chain(now).reduce(|a, b| a.merged(&b))
                }
            };
            let all = self.movers.all.iter().enumerate();
            let (moved, leaves): (Vec<_>, Vec<_>) =
                all.filter_map(|(i, m)| Some((i, bounds(m)?))).unzip();
            (moved, Bvh::from_leaves(BvhBuildStrategy::Binned, &leaves))
        })
    }

    /// Where the surface that passed over `at` in the last step took it, and
    /// the normal out of that surface; of several the furthest. A point that
    /// was in the collider, or behind its faces, was passed by none.
    pub(crate) fn passed(&self, at: Vec3, f: &QueryFilter) -> Option<(Vec3, Vec3)> {
        if self.movers.all.is_empty() || !at.is_finite() {
            return None;
        }
        let p = v(at);
        let mut furthest: Option<(f32, Vec3, Vec3)> = None;
        let (moved, tree) = self.swept();
        for i in tree.leaves(|n| n.aabb().contains_local_point(p)) {
            let found = match &self.movers.all[moved[i as usize]] {
                Mover::Rigid(h, was) => self.world.colliders.get(*h).and_then(|c| {
                    let now = standing(&self.world, c);
                    let (from, to) = (
                        was.inverse_transform_point(p),
                        now.inverse_transform_point(p),
                    );
                    let (way, shape) = (to - from, c.shape());
                    let length = way.length();
                    if !self.meets(c, f) || length <= 0.0 || shape.contains_local_point(from) {
                        return None;
                    }
                    let ray = rp::Ray::new(from, way / length);
                    let hit = shape.cast_local_ray_and_get_normal(&ray, length, true)?;
                    let on = now.transform_point(ray.point_at(hit.time_of_impact));
                    Some((on, now.rotation * hit.normal))
                }),
                Mover::Field(key, was) => {
                    let clear = was.iter().all(|(s, at)| over(s, at, p).is_none());
                    let mut now = self.field(*key).filter(|c| clear && self.meets(c, f));
                    now.find_map(|c| over(c.shared_shape(), c.position(), p))
                }
            };
            let Some((to, normal)) = found else { continue };
            let went = (to - p).length();
            if went <= REACH && furthest.is_none_or(|(d, ..)| went > d) {
                furthest = Some((went, at + unv(to - p), unv(normal)));
            }
        }
        furthest.map(|(_, to, normal)| (to, normal))
    }

    /// Whether a query with `f` meets `c`.
    fn meets(&self, c: &rp::Collider, f: &QueryFilter) -> bool {
        (f.include_sensors || !c.is_sensor())
            && keep(c, f, &self.world.bodies, &self.ext.last_hooks)
    }
}
