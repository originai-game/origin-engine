//! Deterministic point/solid manifolds and deferred two-way impulses.
use super::super::ShapeCastOptions;
use super::super::mover::{collider_body, collider_entity};
use super::super::sweep::sweeps;
use super::*;
use crate::xpbd::{SolidBody, Surface};
use og_core::glam::Mat3;
use rp::BoundingVolume as _;
use std::sync::Mutex;

pub(crate) struct Reaction {
    pub entity: u64,
    pub body: rp::RigidBodyHandle,
    pub point: Vec3,
    pub impulse: Vec3,
    pub displacement: Vec3,
}
pub(crate) type Reactions = Mutex<Vec<Reaction>>;

/// Flush only after every reader has finished. Sorting the complete records
/// makes the reduction order independent of job and lane scheduling.
/// A sleeping body stays where it is: all of what it is answered with, a
/// displacement as the velocity that makes it in a tick, waits in its
/// velocity for the next step to judge ([`super::super::sim::Loads`]).
pub(crate) fn apply_reactions(reactions: Reactions, bodies: &mut rp::RigidBodySet, dt: f32) {
    let mut records = reactions.into_inner().expect("reaction lock");
    records.sort_by_key(|r| {
        (
            r.entity,
            r.point.to_array().map(f32::to_bits),
            r.impulse.to_array().map(f32::to_bits),
            r.displacement.to_array().map(f32::to_bits),
        )
    });
    for r in records {
        if r.impulse == Vec3::ZERO && r.displacement == Vec3::ZERO {
            continue;
        }
        if let Some(rb) = bodies.get_mut(r.body)
            && rb.is_dynamic()
        {
            let awake = !rb.is_sleeping();
            rb.apply_impulse_at_point(v(r.impulse), v(r.point), awake);
            let mask = rb
                .mass_properties()
                .effective_inv_mass
                .map(|w| if w > 0.0 { 1.0 } else { 0.0 });
            if awake {
                rb.set_translation(rb.translation() + v(r.displacement) * mask, true);
            } else {
                rb.set_linvel(rb.linvel() + v(r.displacement / dt) * mask, false);
            }
        }
    }
}

pub(crate) struct PointWorld<'a> {
    pub world: &'a rp::PhysicsWorld,
    pub hooks: Option<&'a IdMap<u64, ContactHook>>,
    pub handles: Option<&'a Handles<'a>>,
    pub forces: &'a og_env::force::Forces,
    pub air: &'a og_env::air::Air,
    pub surfaces: &'a [(Entity, Vec3, WaterSurface)],
    pub lines: &'a [(Entity, Vec3, WaterLine)],
    pub waters: &'a [crate::WaterBody],
    pub seconds: f64,
    pub reactions: &'a Reactions,
}
pub(crate) struct Near<'a> {
    world: &'a PointWorld<'a>,
    owner: u64,
    /// The dynamic bodies a rope is tied inside: they do not stop it. It has
    /// to leave through them, and pushing it out as its tie pulled it back in
    /// shook a light one without end.
    inside: [Option<rp::RigidBodyHandle>; 2],
}
#[derive(Default)]
pub(crate) struct PointScratch {
    near: Vec<rp::ColliderHandle>,
    contacts: Vec<PointContact>,
    reactions: Vec<Reaction>,
}
#[derive(Clone, Copy)]
pub(crate) struct PointContact {
    pub normal: Vec3,
    pub depth: f32,
    pub point: Vec3,
    pub velocity: Vec3,
    pub body: Option<rp::RigidBodyHandle>,
    pub entity: u64,
}
impl<'a> Near<'a> {
    pub fn new(world: &'a PointWorld<'a>, owner: u64) -> Self {
        let inside = [None; 2];
        Self {
            world,
            inside,
            owner,
        }
    }
    /// For a rope tied to each of these entities at the point with it.
    pub fn tied(world: &'a PointWorld<'a>, start: (u64, Vec3), end: Option<(u64, Vec3)>) -> Self {
        let colliders = &world.world.colliders;
        let near = Self::new(world, start.0);
        let inside = [Some(start), end].map(|end| {
            let (entity, at) = end?;
            let (handle, body) = near.dynamic_body(entity)?;
            let holds = |c: &rp::Collider| {
                !c.is_sensor() && c.shape().contains_point(c.position(), v(flat(at)))
            };
            let mut own = body.colliders().iter();
            own.any(|&c| holds(&colliders[c])).then_some(handle)
        });
        Self { inside, ..near }
    }
    fn hook(&self, c: &rp::Collider) -> Option<&ContactHook> {
        let hooks = self.world.hooks?;
        hooks
            .get(&collider_entity(c))
            .or_else(|| hooks.get(&collider_body(c)))
    }
    /// Whether a point can meet this collider at all.
    fn solid(&self, c: &rp::Collider) -> bool {
        let point = rp::InteractionGroups::default();
        if !point.test(c.collision_groups())
            || !point.test(c.solver_groups())
            || (c.parent().is_some() && self.inside.contains(&c.parent()))
        {
            return false;
        }
        let Some(hooks) = self.world.hooks else {
            return true;
        };
        !self
            .hook(c)
            .is_some_and(|h| h.ignore.as_slice().contains(&self.owner))
            && !hooks.get(&self.owner).is_some_and(|h| {
                h.ignore
                    .as_slice()
                    .iter()
                    .any(|&e| e != 0 && (e == collider_entity(c) || e == collider_body(c)))
            })
    }
    #[inline]
    fn query_pipeline(&self) -> rp::QueryPipeline<'a> {
        let w = self.world.world;
        w.broad_phase.as_query_pipeline(
            w.narrow_phase.query_dispatcher(),
            &w.bodies,
            &w.colliders,
            rp::QueryFilter::default().exclude_sensors(),
        )
    }
    /// Whether a particle `radius` round at `p` stands clear of every
    /// solid: in none and touching none.
    pub fn clear(&self, p: Vec3, radius: f32) -> bool {
        let pipeline = self.query_pipeline();
        let mut scratch = PointScratch::default();
        self.manifold_into(&pipeline, p, p, radius, &mut scratch);
        scratch.contacts.iter().all(|c| c.depth <= 0.0)
    }

    #[cfg(test)]
    #[allow(dead_code)]
    pub fn manifold(&self, p: Vec3, radius: f32) -> Vec<PointContact> {
        let pipeline = self.query_pipeline();
        let mut scratch = PointScratch::default();
        self.manifold_into(&pipeline, p, p, radius, &mut scratch);
        scratch.contacts
    }

    fn manifold_into(
        &self,
        pipeline: &rp::QueryPipeline<'_>,
        from: Vec3,
        p: Vec3,
        radius: f32,
        scratch: &mut PointScratch,
    ) {
        let w = self.world.world;
        // Query the predicted point, not a tick-old particle bound. There
        // is deliberately no speed cap that could make old bounds safe.
        let bounds = rp::Aabb::new(
            v(flat(p) - Vec3::splat(radius + 1e-6)),
            v(flat(p) + Vec3::splat(radius + 1e-6)),
        );
        scratch.near.clear();
        scratch.contacts.clear();
        for (h, c) in pipeline.intersect_aabb_conservative(bounds) {
            if self.solid(c) {
                scratch.near.push(h);
            }
        }
        if scratch.near.is_empty() {
            return;
        }
        if scratch.near.len() > 1 {
            scratch.near.sort_by_key(|&h| {
                let c = &w.colliders[h];
                let index = c
                    .parent()
                    .and_then(|b| w.bodies[b].colliders().iter().position(|&x| x == h))
                    .unwrap_or(0);
                let pos = unv(c.position().translation).to_array().map(f32::to_bits);
                (
                    c.user_data as u64,
                    index,
                    c.shape().shape_type() as u32,
                    pos,
                )
            });
        }
        for i in 0..scratch.near.len() {
            let h = scratch.near[i];
            let c = &w.colliders[h];
            let first = scratch.contacts.len();
            // The predicted point can already be nearer the back of a thin
            // plate. Pick the face from the side the point came from.
            let hook = self.hook(c);
            let side = hook.map_or(Vec3::ZERO, |h| flat(h.one_way).normalize_or_zero());
            let (sample, reach) = if side == Vec3::ZERO {
                (p, radius)
            } else {
                if flat(p - from).dot(side) > 0.0 {
                    continue;
                }
                (from, radius + flat(p - from).length())
            };
            self.project_shape(
                c.shape(),
                c.position(),
                sample,
                reach,
                &bounds,
                c.parent(),
                collider_body(c),
                &mut scratch.contacts,
            );
            if let Some(hook) = hook {
                let belt = flat(hook.surface_velocity);
                let mut keep = first;
                for j in first..scratch.contacts.len() {
                    let mut hit = scratch.contacts[j];
                    // A point inside the platform entered through its open face.
                    if side != Vec3::ZERO {
                        if hit.depth > reach
                            || hit.normal.dot(side) < std::f32::consts::FRAC_1_SQRT_2
                        {
                            continue;
                        }
                        hit.depth = radius - flat(p - hit.point).dot(hit.normal);
                        if hit.depth < -1e-6 {
                            continue;
                        }
                    }
                    if belt.is_finite() && belt != Vec3::ZERO {
                        hit.velocity += belt - hit.normal * belt.dot(hit.normal);
                    }
                    scratch.contacts[keep] = hit;
                    keep += 1;
                }
                scratch.contacts.truncate(keep);
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn collide_point(
        &self,
        pipeline: &rp::QueryPipeline<'_>,
        p: &mut Vec3,
        velocity: &mut Vec3,
        radius: f32,
        friction: f32,
        mass: f32,
        scratch: &mut PointScratch,
    ) {
        if radius <= 0.0 {
            return;
        }
        // Re-query after each projection to retain every wall in a corner.
        for _ in 0..4 {
            self.manifold_into(pipeline, *p, *p, radius, scratch);
            if scratch.contacts.is_empty() {
                break;
            }
            let mut projected = false;
            for i in 0..scratch.contacts.len() {
                let c = scratch.contacts[i];
                if c.depth > 0.0 {
                    *p += c.normal * c.depth;
                    projected = true;
                }
                let relative = *velocity - c.velocity;
                let along = relative.dot(c.normal);
                let next = c.velocity
                    + c.normal * along.max(0.0)
                    + (relative - c.normal * along) * (1.0 - friction);
                if mass > 0.0
                    && let Some(body) = c.body
                    && self.world.world.bodies[body].is_dynamic()
                {
                    scratch.reactions.push(Reaction {
                        entity: c.entity,
                        body,
                        point: c.point,
                        impulse: (*velocity - next) * mass,
                        displacement: Vec3::ZERO,
                    });
                }
                *velocity = next;
            }
            if !projected {
                break;
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn project_shape(
        &self,
        shape: &dyn rp::Shape,
        pose: &rp::Pose,
        p: Vec3,
        radius: f32,
        bounds: &rp::Aabb,
        body: Option<rp::RigidBodyHandle>,
        entity: u64,
        contacts: &mut Vec<PointContact>,
    ) {
        if let Some(compound) = shape.as_compound() {
            for (sub_pose, sub_shape) in compound.shapes() {
                let world_pose = *pose * *sub_pose;
                if sub_shape.as_heightfield().is_none()
                    && !sub_shape.compute_aabb(&world_pose).intersects(bounds)
                {
                    continue;
                }
                self.project_shape(
                    sub_shape.as_ref(),
                    &world_pose,
                    p,
                    radius,
                    bounds,
                    body,
                    entity,
                    contacts,
                );
            }
            return;
        }
        if let Some(voxels) = shape.as_voxels() {
            let local = pose.inverse_transform_point(v(p));
            let face = super::super::voxels::nearest_face(voxels, local, radius);
            let Some((on, normal, inside)) = face else {
                return;
            };
            let q = unv(pose.transform_point(on));
            let delta = flat(p) - q;
            let len = delta.length();
            let depth = if inside { radius + len } else { radius - len };
            if depth < -1e-6 {
                return;
            }
            let normal = if len > 1e-6 {
                delta * (if inside { -1.0 / len } else { 1.0 / len })
            } else {
                unv(pose.rotation * normal)
            };
            contacts.push(PointContact {
                normal,
                depth,
                point: q,
                velocity: Vec3::ZERO,
                body: None,
                entity,
            });
            return;
        }
        let projection = shape.project_point(pose, v(p), false);
        let q = unv(projection.point);
        let delta = flat(p) - q;
        let len = delta.length();
        let hf = heightfield_surface(shape, pose, p);
        let inside = (projection.is_inside && !surface_only(shape, pose))
            || hf.is_some_and(|(hq, n)| (p - hq).dot(n) < 0.0)
            || (DIM == 2 && polyline_inside(shape, pose, p));
        let normal = if len > 1e-6 {
            delta * (if inside { -1.0 / len } else { 1.0 / len })
        } else if let Some((_, n)) = hf {
            n
        } else {
            // At the surface, ask the shape's feature normal instead of
            // skipping contact (a resting particle has zero separation).
            let local = pose.inverse_transform_point(v(p));
            let (projection, feature) = shape.project_local_point_and_get_feature(local);
            shape
                .feature_normal_at_point(projection.subshape, feature, local)
                .map(|n| unv(pose.rotation * n))
                .unwrap_or(Vec3::Y)
        };
        let depth = if inside { radius + len } else { radius - len };
        if depth < -1e-6 {
            return;
        }
        let velocity = body.map_or(Vec3::ZERO, |h| {
            unv(self.world.world.bodies[h].velocity_at_point(v(q)))
        });
        contacts.push(PointContact {
            normal,
            depth,
            point: q,
            velocity,
            body,
            entity,
        });
    }

    fn dynamic_body(&self, entity: u64) -> Option<(rp::RigidBodyHandle, &rp::RigidBody)> {
        if let Some(handles) = self.world.handles {
            let &h = handles.get(&entity)?;
            let rb = self.world.world.bodies.get(h)?;
            return rb.is_dynamic().then_some((h, rb));
        }
        self.world
            .world
            .bodies
            .iter()
            .find(|(_, rb)| rb.user_data as u64 == entity && rb.is_dynamic())
    }
}

/// How far before a surface it would cross a swept point stops.
const SWEEP_SKIN: f32 = 1e-4;
/// The radius of the ball a point is swept as: how near a surface or a
/// curve its path must pass to meet it.
const SWEEP_REACH: f32 = 1e-3;

/// Whether `p` is inside a solid known only by its surface (a mesh, the
/// ground under a height field, a closed outline): a cast from in there meets
/// that surface from behind, where one from inside a box meets nothing.
fn surface_around(shape: &dyn rp::Shape, pose: &rp::Pose, p: Vec3) -> bool {
    if let Some(compound) = shape.as_compound() {
        return compound
            .shapes()
            .iter()
            .any(|(part, shape)| surface_around(shape.as_ref(), &(*pose * *part), p));
    }
    if let Some((q, n)) = heightfield_surface(shape, pose, p) {
        return (p - q).dot(n) < 0.0;
    }
    (DIM == 2 && polyline_inside(shape, pose, p))
        || (shape.as_trimesh().is_some()
            && !surface_only(shape, pose)
            && shape.contains_point(pose, v(p)))
}

/// Winding of a closed 2D polyline in its own plane, independent of edge
/// insertion order; open polylines remain two-sided surfaces.
fn polyline_inside(shape: &dyn rp::Shape, pose: &rp::Pose, p: Vec3) -> bool {
    let Some(line) = shape.as_polyline() else {
        return false;
    };
    let p = pose.inverse_transform_point(v(p));
    let n = line.vertices().len();
    let mut stack_deg = [0usize; 64];
    let mut heap_deg = Vec::new();
    let degree: &mut [usize] = if n <= stack_deg.len() {
        &mut stack_deg[..n]
    } else {
        heap_deg.resize(n, 0);
        &mut heap_deg
    };
    let mut winding = 0i32;
    for &[a, b] in line.indices() {
        degree[a as usize] += 1;
        degree[b as usize] += 1;
        let a = line.vertices()[a as usize];
        let b = line.vertices()[b as usize];
        let side = (b.x - a.x) * (p.y - a.y) - (p.x - a.x) * (b.y - a.y);
        if a.y <= p.y && b.y > p.y && side > 0.0 {
            winding += 1;
        }
        if a.y > p.y && b.y <= p.y && side < 0.0 {
            winding -= 1;
        }
    }
    degree.iter().all(|&n| n == 2) && winding != 0
}
impl Solids for Near<'_> {
    fn acceleration(&self, p: Vec3) -> Vec3 {
        flat(self.world.forces.at(p))
    }
    fn air(&self, p: Vec3) -> Vec3 {
        flat(self.world.air.at(p))
    }
    fn water(&self, p: Vec3) -> Option<(f32, Vec3, Vec3)> {
        if self.world.surfaces.is_empty()
            && self.world.lines.is_empty()
            && self.world.waters.is_empty()
        {
            return None;
        }
        let vol = crate::water::level(
            self.world.surfaces,
            self.world.lines,
            self.world.waters,
            p,
            0.0,
            self.world.seconds,
        )?;
        let depth = vol.surface.height - p.y;
        (depth > 0.0 && p.y >= vol.bottom).then_some((
            depth,
            flat(vol.surface.velocity),
            flat(vol.surface.acceleration),
        ))
    }
    fn inverse_mass(&self, entity: u64) -> f32 {
        self.dynamic_body(entity).map_or(0.0, |(_, rb)| {
            let mass = rb.mass();
            if mass > 0.0 { 1.0 / mass } else { 0.0 }
        })
    }
    fn surfaces(
        &self,
        points: &mut dyn Iterator<Item = (Vec3, Vec3)>,
        reach: f32,
        each: &mut dyn FnMut(usize, Surface),
    ) {
        let pipeline = self.query_pipeline();
        let bodies = &self.world.world.bodies;
        let mut scratch = PointScratch::default();
        for (k, (from, p)) in points.enumerate() {
            self.manifold_into(&pipeline, from, p, reach, &mut scratch);
            for c in &scratch.contacts {
                let surface = Surface {
                    normal: c.normal,
                    point: c.point,
                    velocity: c.velocity,
                    body: c.body.filter(|&b| bodies[b].is_dynamic()).map(|_| c.entity),
                };
                each(k, surface);
            }
        }
    }
    fn body(&self, entity: u64) -> Option<SolidBody> {
        let (_, rb) = self.dynamic_body(entity)?;
        let m = rb.mass_properties();
        let turn = |axis: Vec3| unangvel(m.effective_world_inv_inertia * angvel(axis));
        Some(SolidBody {
            com: unv(rb.center_of_mass()),
            inverse_mass: unv(m.effective_inv_mass),
            inverse_inertia: Mat3::from_cols(turn(Vec3::X), turn(Vec3::Y), turn(Vec3::Z)),
        })
    }
    fn reaction(&self, entity: u64, point: Vec3, impulse: Vec3, displacement: Vec3) {
        if let Some((h, _)) = self.dynamic_body(entity) {
            self.world
                .reactions
                .lock()
                .expect("reaction lock")
                .push(Reaction {
                    entity,
                    body: h,
                    point,
                    impulse,
                    displacement,
                });
        }
    }
    fn collide_points_batch(
        &self,
        positions: &mut [Vec3],
        velocities: &mut [Vec3],
        radii: &[f32],
        masses: &[f32],
        friction: f32,
    ) {
        let pipeline = self.query_pipeline();
        let mut scratch = PointScratch::default();
        for i in 0..positions.len() {
            self.collide_point(
                &pipeline,
                &mut positions[i],
                &mut velocities[i],
                radii[i],
                friction,
                masses[i],
                &mut scratch,
            );
        }
        if !scratch.reactions.is_empty() {
            self.world
                .reactions
                .lock()
                .expect("reaction lock")
                .extend(scratch.reactions);
        }
    }
    fn sweep_points(&self, from: &[Vec3], to: &mut [Vec3], leaving: bool) {
        let w = self.world.world;
        // A ball a hair round, not a ray: a ray meets a 3D polyline (a curve,
        // no surface) only by chance, so in the 3D profile every point that
        // crossed one went on, and its push-out sent it further through.
        // The ball meets a curve, a surface from either side and a vertex
        // two segments share alike. Penetration it moves out of is no hit.
        let ball = rp::Ball::new(SWEEP_REACH);
        let options = ShapeCastOptions {
            max_time_of_impact: 1.0,
            target_distance: 0.0,
            stop_at_penetration: false,
            compute_impact_geometry_on_penetration: false,
        };
        for (a, b) in from.iter().zip(to.iter_mut()) {
            let (a, d) = (flat(*a), flat(*b) - flat(*a));
            let len = d.length();
            if len <= 1e-6 || !len.is_finite() {
                continue;
            }
            let meets = |_: rp::ColliderHandle, c: &rp::Collider| {
                if !self.solid(c) || (leaving && surface_around(c.shape(), c.position(), a)) {
                    return false;
                }
                let Some(hook) = self.hook(c) else {
                    return true;
                };
                let side = flat(hook.one_way).normalize_or_zero();
                side == Vec3::ZERO
                    || (d.dot(side) < 0.0
                        && c.shape()
                            .cast_ray_and_get_normal(
                                c.position(),
                                &rp::Ray::new(v(a), v(d)),
                                1.0,
                                false,
                            )
                            .is_some_and(|hit| {
                                unv(hit.normal).dot(side) >= std::f32::consts::FRAC_1_SQRT_2
                            }))
            };
            let filter = rp::QueryFilter::default().exclude_sensors();
            let hit = sweeps(w, filter.predicate(&meets)).cast_shape(
                &pose(a, Quat::IDENTITY),
                v(d),
                &ball,
                options,
            );
            let until = hit.map_or(1.0, |(_, hit)| hit.time_of_impact);
            // parry's cast of so small a ball now and then misses a face it
            // starts beside, so a ray looks as well, past what the point is
            // inside of and on its way out.
            let ahead = |h: rp::ColliderHandle, c: &rp::Collider| {
                meets(h, c) && !c.shape().contains_point(c.position(), v(a))
            };
            let crossed = sweeps(w, filter.predicate(&ahead))
                .cast_ray(&rp::Ray::new(v(a), v(d)), until, false)
                .map(|(_, at)| at);
            if let Some(at) = crossed.or(hit.map(|_| until)) {
                *b = a + d * ((at * len - SWEEP_SKIN).max(0.0) / len);
            }
        }
    }
    fn push_out(&self, p: Vec3, radius: f32) -> Option<(Vec3, Vec3)> {
        let pipeline = self.query_pipeline();
        let mut at = p;
        let mut normal = Vec3::ZERO;
        let mut scratch = PointScratch::default();
        for _ in 0..4 {
            self.manifold_into(&pipeline, at, at, radius, &mut scratch);
            let mut moved = false;
            for &c in &scratch.contacts {
                if c.depth > 0.0 {
                    at += c.normal * c.depth;
                    normal += c.normal;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        (normal.length_squared() > 0.0).then_some((at, normal.normalize_or_zero()))
    }
}
