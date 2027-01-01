use super::*;
use og_env::force::Forces;

// ---------------------------------------------------------------------------
// Particle state and the CPU simulation.
// ---------------------------------------------------------------------------

/// One particle slot (`struct Particle` in particles_sim.wgsl). Dead when
/// `age >= life`.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ParticleState {
    /// xyz: position (simulation space), w: age in seconds.
    pub pos_age: [f32; 4],
    /// xyz: velocity, w: lifetime in seconds.
    pub vel_life: [f32; 4],
    /// x: start size, y: start rotation (radians), z: angular velocity
    /// (radians per second), w: a per-particle random value in 0..1.
    pub misc: [f32; 4],
}

impl ParticleState {
    pub fn alive(&self) -> bool {
        self.pos_age[3] < self.vel_life[3]
    }

    /// The particle as a frame `present` seconds of its system's time from
    /// the tick draws it (0 at the tick, below between ticks): carried back
    /// along its velocity, its age with it. `None` when it is dead at the
    /// tick or not yet born at that instant (`drawn_particle` in
    /// particle_draw_common.wgsl).
    pub fn drawn_at(&self, present: f32) -> Option<ParticleState> {
        if !self.alive() {
            return None;
        }
        if present >= 0.0 {
            return Some(*self);
        }
        let age = self.pos_age[3] + present;
        if age < 0.0 {
            return None;
        }
        let mut p = *self;
        for k in 0..3 {
            p.pos_age[k] += self.vel_life[k] * present;
        }
        p.pos_age[3] = age;
        Some(p)
    }
}

/// Points and normals on a mesh's surface, area weighted, for
/// [`EmitterShape::Mesh`] (the same table on both paths, and what a host
/// passes [`CpuParticles::advance`] as `points`): two entries a point.
pub fn mesh_points(mesh: &MeshData) -> Vec<[f32; 4]> {
    let mut out = vec![[0.0; 4]; MESH_SAMPLE_POINTS * 2];
    MeshSamples::new(mesh).write(&mut out, |k| Vec3::from(mesh.vertices[k].position));
    out
}

/// Bind-pose area samples stay on the same triangles as the mesh animates.
pub struct MeshSamples(Vec<([usize; 3], f32, f32)>);

impl MeshSamples {
    pub fn new(mesh: &MeshData) -> Self {
        let tris: Vec<_> = mesh
            .indices
            .as_chunks::<3>()
            .0
            .iter()
            .map(|t| t.map(|k| k as usize))
            .filter(|t| t.iter().all(|&k| k < mesh.vertices.len()))
            .collect();
        let areas: Vec<f32> = tris
            .iter()
            .map(|t| {
                let [a, b, c] = t.map(|k| Vec3::from(mesh.vertices[k].position));
                (b - a).cross(c - a).length() * 0.5
            })
            .collect();
        let total: f32 = areas.iter().sum();
        let mut out = Vec::with_capacity(MESH_SAMPLE_POINTS);
        if tris.is_empty() || total <= 0.0 {
            return Self(out);
        }
        let mut cdf = Vec::with_capacity(areas.len());
        let mut acc = 0.0;
        for a in &areas {
            acc += a / total;
            cdf.push(acc);
        }
        for i in 0..MESH_SAMPLE_POINTS as u32 {
            let r = |s: u32| rand(0x6d65_7368, i, s);
            let pick = r(0);
            let t = cdf.partition_point(|&c| c < pick).min(tris.len() - 1);
            let (mut u, mut v) = (r(1), r(2));
            if u + v > 1.0 {
                u = 1.0 - u;
                v = 1.0 - v;
            }
            out.push((tris[t], u, v));
        }
        Self(out)
    }

    pub fn write(&self, out: &mut [[f32; 4]], vertex: impl Fn(usize) -> Vec3) -> f32 {
        let mut radius_sq = 0.0_f32;
        for (i, pair) in out.as_chunks_mut::<2>().0.iter_mut().enumerate() {
            let Some(&(indices, u, v)) = self.0.get(i) else {
                pair[0] = [0.0; 4];
                pair[1] = [0.0, 1.0, 0.0, 0.0];
                continue;
            };
            let [a, b, c] = indices.map(&vertex);
            let p = a + (b - a) * u + (c - a) * v;
            let n = (b - a).cross(c - a).normalize_or(Vec3::Y);
            pair[0] = p.extend(1.0).to_array();
            pair[1] = n.extend(0.0).to_array();
            radius_sq = radius_sq.max(p.length_squared());
        }
        radius_sq.sqrt()
    }
}

/// A unit vector within `angle` radians of `axis` (uniform over the cap).
fn cone_dir(axis: Vec3, angle: f32, r0: f32, r1: f32) -> Vec3 {
    let cos_max = math::cos(angle.min(std::f32::consts::PI));
    let cos_t = 1.0 - r0 * (1.0 - cos_max);
    let sin_t = (1.0 - cos_t * cos_t).max(0.0).sqrt();
    let (phi_sin, phi_cos) = math::sin_cos(r1 * std::f32::consts::TAU);
    let helper = if axis.y.abs() < 0.999 {
        Vec3::Y
    } else {
        Vec3::X
    };
    let t = helper.cross(axis).normalize();
    let b = axis.cross(t);
    (t * (phi_cos * sin_t) + b * (phi_sin * sin_t) + axis * cos_t).normalize_or(axis)
}

/// The emitter shape's (position, direction) for random values `r`.
fn shape_sample(shape: &EmitterShape, r: [f32; 4], points: &[[f32; 4]]) -> (Vec3, Vec3) {
    match *shape {
        EmitterShape::Point => (Vec3::ZERO, Vec3::Y),
        EmitterShape::Sphere { radius, surface } => {
            let d = cone_dir(Vec3::Y, std::f32::consts::PI, r[0], r[1]);
            let k = if surface {
                1.0
            } else {
                math::pow(r[2], 1.0 / 3.0)
            };
            (d * radius * k, d)
        }
        EmitterShape::Cone {
            angle_degrees,
            radius,
        } => {
            let d = cone_dir(Vec3::Y, angle_degrees.to_radians(), r[0], r[1]);
            let (sin, cos) = math::sin_cos(r[2] * std::f32::consts::TAU);
            let rr = r[3].sqrt() * radius;
            (Vec3::new(cos * rr, 0.0, sin * rr), d)
        }
        EmitterShape::Ring { inner, radius } => {
            let (sin, cos) = math::sin_cos(r[2] * std::f32::consts::TAU);
            let d = Vec3::new(cos, 0.0, sin);
            let (near, far) = (inner * inner, radius * radius);
            (d * (near + (far - near) * r[3]).sqrt(), d)
        }
        EmitterShape::Line { half } => (Vec3::X * (r[0] * 2.0 - 1.0) * half, Vec3::Y),
        EmitterShape::Box { half_extents } => (
            (Vec3::new(r[0], r[1], r[2]) * 2.0 - Vec3::ONE) * half_extents,
            Vec3::Y,
        ),
        EmitterShape::Mesh { .. } | EmitterShape::Spline { .. } => {
            let count = points.len() / 2;
            if count == 0 {
                return (Vec3::ZERO, Vec3::Y);
            }
            let i = ((r[0] * count as f32) as usize).min(count - 1);
            (
                Vec4::from(points[i * 2]).truncate(),
                Vec4::from(points[i * 2 + 1]).truncate(),
            )
        }
        EmitterShape::Points { .. } => {
            let count = (points.len() / 2).max(1);
            let i = ((r[0] * count as f32) as usize).min(count - 1);
            let next = (i + 1) % count;
            let between = |a: usize, b: usize| {
                Vec4::from(points[a])
                    .lerp(Vec4::from(points[b]), r[1])
                    .truncate()
            };
            (between(i * 2, next * 2), between(i * 2 + 1, next * 2 + 1))
        }
    }
}

/// A newly spawned particle `n` (the `k`-th of `count` this tick).
#[allow(clippy::too_many_arguments)]
fn spawn(
    e: &ParticleEmitter,
    seed: u32,
    n: u32,
    k: u32,
    step: &TickStep,
    dt: f32,
    points: &[[f32; 4]],
) -> ParticleState {
    let r = |s: u32| rand(seed, n, s);
    let lerp = |range: [f32; 2], t: f32| range[0] + (range[1] - range[0]) * t;
    let life = lerp(e.lifetime, r(0)).max(1e-3);
    let speed = lerp(e.speed, r(1));
    let size = lerp(e.size, r(2)) * transform_scale(step.transform);
    let rot = lerp(e.rotation_degrees, r(3)).to_radians();
    let spin = lerp(e.angular_velocity_degrees, r(4)).to_radians();
    let (mut pos, dir) = shape_sample(&e.shape, [r(6), r(7), r(8), r(11)], points);
    let dir = if e.spread_degrees > 0.0 {
        cone_dir(dir, e.spread_degrees.to_radians(), r(9), r(10))
    } else {
        dir
    };
    let timed_end = step.count - step.distance_count;
    let (age, frac) = if k < step.bursts {
        (0.0, 1.0)
    } else if k >= timed_end {
        let [first, stride] = step.distance_phase;
        let frac = (first + (k - timed_end) as f32 * stride).min(1.0);
        ((1.0 - frac) * dt, frac)
    } else {
        let c = (timed_end - step.bursts) as f32;
        let u = ((k - step.bursts) as f32 + 0.5) / c;
        (u * dt, 1.0 - u)
    };
    let mut vel = dir * speed;
    if e.space == SimulationSpace::World {
        if let Some(pm) = step.prev_transform.filter(|_| k >= step.bursts) {
            let p0 = pm.transform_point3(pos);
            let p1 = step.transform.transform_point3(pos);
            let v0 = pm.transform_vector3(vel);
            let v1 = step.transform.transform_vector3(vel);
            pos = p0.lerp(p1, frac);
            vel = v0.lerp(v1, frac) + step.velocity * e.inherit_velocity;
        } else {
            pos = step.transform.transform_point3(pos);
            vel = step.transform.transform_vector3(vel) + step.velocity * e.inherit_velocity;
        }
    }
    pos += vel * age;
    // What the emission leaves out takes its slot unborn (its age its life).
    let emit_chance = e.emission * step.emission.clamp(0.0, 1.0);
    let age = if r(EMISSION_STREAM) < emit_chance {
        age
    } else {
        life
    };
    ParticleState {
        pos_age: pos.extend(age).to_array(),
        vel_life: vel.extend(life).to_array(),
        misc: [size, rot, spin, r(5)],
    }
}

/// The random stream that picks which particles
/// [`ParticleEmitter::emission`] leaves out (particles_sim.wgsl `spawn`).
const EMISSION_STREAM: u32 = 15;

/// A solid shape of the scene (og-render's `RenderScene::colliders`): what
/// CPU-simulated particles bounce off and visual bodies meet, the scene's
/// ground and solid shapes as the host knows them (og-runtime gives its
/// og.Collider boxes, spheres, capsules and terrains' height fields). A particle
/// bounces when a step carries it from outside a shape to inside: one born
/// inside (sparks from a brazier's box) leaves freely.
#[derive(Clone, Debug, PartialEq)]
pub enum SceneCollider {
    /// Solid below the plane `normal · p = offset` (`normal` need not be
    /// normalized): an endless ground.
    Plane {
        normal: Vec3,
        offset: f32,
    },
    /// A box of `half_extents` placed by `transform` (rotation, translation
    /// and scale).
    Box {
        transform: Mat4,
        half_extents: Vec3,
    },
    Sphere {
        center: Vec3,
        radius: f32,
    },
    /// The points within `radius` of the segment `a`..`b` (og.Collider's
    /// SHAPE_CAPSULE: a character).
    Capsule {
        a: Vec3,
        b: Vec3,
        radius: f32,
    },
    Cylinder {
        transform: Mat4,
        radius: f32,
        half_height: f32,
    },
    /// Local outward planes, `normal · p <= w`, placed by `transform`.
    Convex {
        transform: Mat4,
        planes: std::sync::Arc<[glam::Vec4]>,
    },
    /// A height field placed as og-render's `Terrain::transform` places it
    /// (centred, along its x and z): solid below its surface, within its
    /// rectangle.
    HeightField {
        data: crate::TerrainData,
        transform: Mat4,
    },
    /// A triangle mesh placed by `transform` with a local-space SAH BVH:
    /// solid behind its faces (counter-clockwise from outside), open or
    /// closed.
    TriMesh {
        transform: Mat4,
        positions: std::sync::Arc<[Vec3]>,
        indices: std::sync::Arc<[[u32; 3]]>,
        nodes: std::sync::Arc<[og_core::bvh::BvhNode]>,
        order: std::sync::Arc<[u32]>,
    },
    /// One shape at many places (an instanced og.Collider), all moved by
    /// `transform`, a rigid motion.
    Stand {
        transform: Mat4,
        stand: std::sync::Arc<Stand>,
    },
}

/// The lengths of a transform's axes.
pub(super) fn scaled_by(m: &Mat4) -> Vec3 {
    Vec3::new(
        m.x_axis.truncate().length(),
        m.y_axis.truncate().length(),
        m.z_axis.truncate().length(),
    )
}

/// What a simulated particle's step from one point to another first enters
/// from outside, by the host's own rays: how far along it (0 to 1) and the
/// outward normal there.
pub type SolidRay<'a> = dyn Fn(Vec3, Vec3) -> Option<(f32, Vec3)> + 'a;

/// Where a solid's surface that moved in this tick and passed over a point
/// took it, and the outward normal there.
pub type SolidPass<'a> = dyn Fn(Vec3) -> Option<(Vec3, Vec3)> + 'a;

/// What simulated particles bounce off.
#[derive(Clone, Copy)]
pub enum Solids<'a> {
    /// The shapes a renderer knows, and how those that move do.
    Shapes(&'a [SceneCollider], &'a [ColliderMotion]),
    /// The host's simulation (og-runtime's og.particles casts og.physics' rays).
    Rays {
        enters: &'a SolidRay<'a>,
        passed: &'a SolidPass<'a>,
    },
}

impl<'a> From<&'a [SceneCollider]> for Solids<'a> {
    fn from(shapes: &'a [SceneCollider]) -> Self {
        Solids::Shapes(shapes, &[])
    }
}

impl<'a> From<(&'a [SceneCollider], &'a [ColliderMotion])> for Solids<'a> {
    fn from((shapes, motion): (&'a [SceneCollider], &'a [ColliderMotion])) -> Self {
        Solids::Shapes(shapes, motion)
    }
}

impl<'a, const N: usize> From<&'a [SceneCollider; N]> for Solids<'a> {
    fn from(shapes: &'a [SceneCollider; N]) -> Self {
        Solids::Shapes(shapes, &[])
    }
}

/// How one of the scene's colliders moves as a rigid shape (og-render's
/// `RenderScene::world.collider_motion`): the point `p` of it moves at
/// `linear + angular × (p - about)`. A collider without one is at rest.
/// Particles, debris and GPU fluids meet it as it moves.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ColliderMotion {
    /// Its index in the scene's colliders.
    pub collider: u32,
    /// A point of it, where it is now.
    pub about: Vec3,
    /// That point's velocity (m/s).
    pub linear: Vec3,
    /// Its spin about that point (rad/s).
    pub angular: Vec3,
}

impl ColliderMotion {
    /// Where the point of the collider that was at `p` `seconds` ago is now
    /// (`collider_carried` in scene_colliders.wgsl).
    pub fn carry(&self, p: Vec3, seconds: f32) -> Vec3 {
        let from = p - (self.about - self.linear * seconds);
        let spin = self.angular.length() * seconds;
        let axis = self.angular.normalize_or_zero();
        self.about + og_core::math::quat_from_axis_angle(axis, spin) * from
    }
}

/// How far off a triangle mesh's faces a point is held, and how far behind
/// one it is still inside (m).
const SHELL: f32 = 0.03;

fn point_aabb_dist_sq(p: Vec3, lo: Vec3, hi: Vec3) -> f32 {
    let q = p.clamp(lo, hi);
    (p - q).length_squared()
}

/// The farthest a surface that sweeps over a particle in a step takes it (m):
/// one that goes farther was put elsewhere.
const CARRY: f32 = 1.0;

/// How far off a surface a particle at `at` is held (m): a step
/// that starts there meets the surface again, where one that starts on it may
/// start past it by rounding. A millimetre, and from 2 km out what the few
/// roundings of a step come to there.
fn skin(at: Vec3) -> f32 {
    (at.abs().max_element() * 4.0 * f32::EPSILON).max(1e-3)
}

/// What the way `step` from `from` enters by its end, or would within `skin`
/// past it (then at its end): how far along the way, and the normal there.
fn met(ray: &SolidRay<'_>, from: Vec3, step: Vec3, skin: f32) -> Option<(f32, Vec3)> {
    let length = step.length();
    if length <= f32::EPSILON {
        return None;
    }
    let reach = (length + skin) / length;
    let (t, n) = ray(from, from + step * reach)?;
    Some(((t * reach).min(1.0), n))
}

/// [`Solids`] made ready once per step batch.
enum PreparedSolids<'a> {
    Shapes(Prepared<'a>),
    Rays {
        enters: &'a SolidRay<'a>,
        passed: &'a SolidPass<'a>,
    },
}

/// A [`SceneCollider`] with its inverse transform and unit normal precomputed
/// once per step batch instead of inverting per particle per tick.
enum PreparedCollider<'a> {
    Plane {
        normal: Vec3,
        offset: f32,
    },
    Sphere {
        center: Vec3,
        radius: f32,
        radius_sq: f32,
    },
    Capsule {
        a: Vec3,
        b: Vec3,
        radius: f32,
        radius_sq: f32,
    },
    Box {
        transform: Mat4,
        inv: Mat4,
        inv_t: Mat4,
        half_extents: Vec3,
        /// Its axes' lengths: the world length of a unit of its own space.
        axes: Vec3,
    },
    HeightField {
        data: &'a crate::TerrainData,
        transform: Mat4,
        inv: Mat4,
        inv_t: Mat4,
    },
    Solid {
        shape: &'a SceneCollider,
        transform: Mat4,
        inv: Mat4,
        inv_t: Mat4,
    },
    TriMesh {
        transform: Mat4,
        inv: Mat4,
        inv_t: Mat4,
        positions: &'a [Vec3],
        indices: &'a [[u32; 3]],
        nodes: &'a [og_core::bvh::BvhNode],
        order: &'a [u32],
        inv_scale: f32,
    },
}

impl SceneCollider {
    /// Whether `p` is in the solid, as a particle that starts there is.
    pub fn inside(&self, p: Vec3) -> bool {
        let c = Prepared::of(std::slice::from_ref(self), &[]);
        let near = c.near(p, p);
        (c.each.iter().map(|(c, _)| c).chain(&near)).any(|c| c.hit(p, p).is_some())
    }

    /// Where a particle at `p` is held off the solid; `None` clear of it.
    pub fn push_out(&self, p: Vec3) -> Option<Vec3> {
        let c = Prepared::of(std::slice::from_ref(self), &[]);
        let near = c.near(p, p);
        (c.each.iter().map(|(c, _)| c).chain(&near)).find_map(|c| c.push_out(p))
    }
}

/// The colliders of a step batch, and how each moves.
struct Prepared<'a> {
    each: Vec<(PreparedCollider<'a>, Option<ColliderMotion>)>,
    /// The stands, their inverse transforms beside them.
    stands: Vec<(&'a Stand, Mat4, Mat4, Option<ColliderMotion>)>,
}

impl<'a> Prepared<'a> {
    fn of(colliders: &'a [SceneCollider], motion: &[ColliderMotion]) -> Self {
        let mut out = Prepared {
            each: Vec::with_capacity(colliders.len()),
            stands: Vec::new(),
        };
        for (k, c) in colliders.iter().enumerate() {
            let moves = motion.iter().find(|m| m.collider as usize == k).copied();
            match c {
                SceneCollider::Stand { transform, stand } => {
                    out.stands
                        .push((stand, *transform, transform.inverse(), moves));
                }
                _ => out.each.push((PreparedCollider::of(c, c), moves)),
            }
        }
        out
    }

    fn move_at_all(&self) -> bool {
        self.each.iter().any(|(_, m)| m.is_some()) || self.stands.iter().any(|s| s.3.is_some())
    }

    /// The shapes of the stands about the segment `a`..`b`.
    fn near(&self, a: Vec3, b: Vec3) -> Vec<PreparedCollider<'a>> {
        (self.stands.iter())
            .flat_map(|stand| Self::places(stand, a, b))
            .collect()
    }

    fn places(
        (stand, transform, inv, _): &(&'a Stand, Mat4, Mat4, Option<ColliderMotion>),
        a: Vec3,
        b: Vec3,
    ) -> Vec<PreparedCollider<'a>> {
        (stand.near(inv, a.min(b), a.max(b)).into_iter())
            .map(|k| {
                let at = stand.shape().placed(&(*transform * stand.place(k)));
                PreparedCollider::of(stand.shape(), &at)
            })
            .collect()
    }

    /// Where the surface that swept over a point at `at` in the last `came`
    /// seconds has taken it, and the outward normal there; of several the
    /// farthest ([`SolidPass`]). A point does the same past a collider that
    /// stands where it is now as from where the collider would have carried
    /// it to `at`.
    fn passed(&self, at: Vec3, came: f32) -> Option<(Vec3, Vec3)> {
        let mut most: Option<(f32, Vec3, Vec3)> = None;
        let mut pass = |collider: &PreparedCollider<'_>, from: Vec3| {
            // One inside all along, or behind an open sheet, is let go.
            if collider.hit(from, from).is_some() {
                return;
            }
            if let Some((t, n)) = collider.sweep(from, at) {
                let to = from + (at - from) * t;
                let far = to.distance(at);
                if far <= CARRY && most.is_none_or(|(most, ..)| far > most) {
                    most = Some((far, to, n));
                }
            }
        };
        for (collider, moves) in &self.each {
            if let Some(m) = moves {
                pass(collider, m.carry(at, came));
            }
        }
        for stand in &self.stands {
            if let Some(m) = &stand.3 {
                let from = m.carry(at, came);
                for collider in Self::places(stand, from, at) {
                    pass(&collider, from);
                }
            }
        }
        most.map(|(_, to, n)| (to, n))
    }
}

impl<'a> PreparedCollider<'a> {
    /// `c` where `at`, it or a placed copy of it, stands.
    fn of(c: &'a SceneCollider, at: &SceneCollider) -> Self {
        match at {
            SceneCollider::Plane { normal, offset } => {
                let len = normal.length();
                if len > 0.0 {
                    PreparedCollider::Plane {
                        normal: *normal / len,
                        offset: *offset / len,
                    }
                } else {
                    PreparedCollider::Plane {
                        normal: Vec3::ZERO,
                        offset: 0.0,
                    }
                }
            }
            SceneCollider::Sphere { center, radius } => PreparedCollider::Sphere {
                center: *center,
                radius: *radius,
                radius_sq: radius * radius,
            },
            SceneCollider::Capsule { a, b, radius } => PreparedCollider::Capsule {
                a: *a,
                b: *b,
                radius: *radius,
                radius_sq: radius * radius,
            },
            SceneCollider::Box {
                transform,
                half_extents,
            } => {
                let inv = transform.inverse();
                PreparedCollider::Box {
                    transform: *transform,
                    inv,
                    inv_t: inv.transpose(),
                    half_extents: *half_extents,
                    axes: Vec3::new(
                        transform.x_axis.truncate().length(),
                        transform.y_axis.truncate().length(),
                        transform.z_axis.truncate().length(),
                    ),
                }
            }
            SceneCollider::HeightField { transform, .. } => {
                let SceneCollider::HeightField { data, .. } = c else {
                    unreachable!("a placed height field is one");
                };
                let inv = transform.inverse();
                PreparedCollider::HeightField {
                    data,
                    transform: *transform,
                    inv,
                    inv_t: inv.transpose(),
                }
            }
            SceneCollider::Cylinder { transform, .. } | SceneCollider::Convex { transform, .. } => {
                let inv = transform.inverse();
                PreparedCollider::Solid {
                    shape: c,
                    transform: *transform,
                    inv,
                    inv_t: inv.transpose(),
                }
            }
            SceneCollider::TriMesh { transform, .. } => {
                let SceneCollider::TriMesh {
                    positions,
                    indices,
                    nodes,
                    order,
                    ..
                } = c
                else {
                    unreachable!("a placed mesh is one");
                };
                let inv = transform.inverse();
                let min_axis = transform
                    .x_axis
                    .truncate()
                    .length()
                    .min(transform.y_axis.truncate().length())
                    .min(transform.z_axis.truncate().length());
                PreparedCollider::TriMesh {
                    transform: *transform,
                    inv,
                    inv_t: inv.transpose(),
                    positions,
                    indices,
                    nodes,
                    order,
                    inv_scale: 1.0 / min_axis.max(1e-6),
                }
            }
            SceneCollider::Stand { .. } => unreachable!("a stand is prepared by its places"),
        }
    }

    /// Whether `p` is inside, and the outward normal there (for a box, of
    /// the face nearest `from`, where the particle came from).
    fn hit(&self, from: Vec3, p: Vec3) -> Option<Vec3> {
        match self {
            PreparedCollider::Plane { normal, offset } => {
                (*normal != Vec3::ZERO && normal.dot(p) < *offset).then_some(*normal)
            }
            PreparedCollider::Sphere {
                center, radius_sq, ..
            } => {
                let d = p - *center;
                (d.length_squared() < *radius_sq).then(|| d.normalize_or(Vec3::Y))
            }
            PreparedCollider::Capsule {
                a, b, radius_sq, ..
            } => {
                let d = p - og_core::math::closest_on_segment(p, *a, *b);
                (d.length_squared() < *radius_sq).then(|| d.normalize_or(Vec3::Y))
            }
            PreparedCollider::Box {
                inv,
                inv_t,
                half_extents,
                axes,
                ..
            } => {
                let l = inv.transform_point3(p);
                if l.abs().cmpge(*half_extents).any() {
                    return None;
                }
                // The face the step came through: the axis it was most
                // outside on, by distance in the world (`box_entry_normal`
                // in particles_sim.wgsl).
                let f = inv.transform_point3(from);
                let out = (f.abs() - *half_extents) * *axes;
                let axis = if out.x >= out.y && out.x >= out.z {
                    Vec3::X * f.x.signum()
                } else if out.y >= out.z {
                    Vec3::Y * f.y.signum()
                } else {
                    Vec3::Z * f.z.signum()
                };
                Some(inv_t.transform_vector3(axis).normalize_or(Vec3::Y))
            }
            PreparedCollider::HeightField {
                data, inv, inv_t, ..
            } => {
                let l = inv.transform_point3(p);
                let half = data.size * 0.5;
                if l.x.abs() > half.x || l.z.abs() > half.y {
                    return None;
                }
                let at = glam::Vec2::new(l.x, l.z);
                (l.y < data.height(at) && !data.hole(at)).then(|| {
                    let n = data.normal(at);
                    inv_t.transform_vector3(n).normalize_or(Vec3::Y)
                })
            }
            PreparedCollider::Solid {
                shape, inv, inv_t, ..
            } => {
                let l = inv.transform_point3(p);
                let n = match shape {
                    SceneCollider::Cylinder {
                        radius,
                        half_height,
                        ..
                    } => {
                        let radial = glam::Vec2::new(l.x, l.z).length();
                        if radial >= *radius || l.y.abs() >= *half_height {
                            return None;
                        }
                        if half_height - l.y.abs() < radius - radial {
                            Vec3::Y * if l.y >= 0.0 { 1.0 } else { -1.0 }
                        } else {
                            Vec3::new(l.x, 0.0, l.z).normalize_or(Vec3::X)
                        }
                    }
                    SceneCollider::Convex { planes, .. } => {
                        if planes.is_empty() {
                            return None;
                        }
                        let mut nearest = (f32::NEG_INFINITY, Vec3::ZERO);
                        for plane in planes.iter() {
                            let distance = plane.truncate().dot(l) - plane.w;
                            if distance >= 0.0 {
                                return None;
                            }
                            if distance > nearest.0 {
                                nearest = (distance, plane.truncate());
                            }
                        }
                        nearest.1
                    }
                    _ => unreachable!(),
                };
                Some(inv_t.transform_vector3(n).normalize_or(Vec3::Y))
            }
            PreparedCollider::TriMesh { inv, inv_t, .. } => {
                let (_, n, behind) = self.surface(inv.transform_point3(p))?;
                // In front of a face, within the shell a particle rests on,
                // is not inside: only a step that ends there meets it.
                (behind || from != p).then(|| inv_t.transform_vector3(n).normalize_or(Vec3::Y))
            }
        }
    }

    /// The triangle mesh near `l` (its own space): the nearest point within
    /// [`SHELL`], the outward normal there and whether `l` is behind the
    /// face. A mesh is solid behind its faces, as physics' oriented meshes
    /// are, but no deeper than the shell: an open sheet has no inside to
    /// tell a far point by (`mesh_surface` in scene_colliders.wgsl).
    fn surface(&self, l: Vec3) -> Option<(Vec3, Vec3, bool)> {
        let PreparedCollider::TriMesh {
            positions,
            indices,
            nodes,
            order,
            inv_scale,
            ..
        } = self
        else {
            return None;
        };
        if nodes.is_empty() {
            return None;
        }
        // Faces meeting at the nearest edge or corner are as near as one
        // another: the one seen most squarely tells the side.
        const TIE: f32 = 1e-5;
        let reach = SHELL * *inv_scale;
        let mut best_d2 = reach * reach;
        let mut best: Option<(Vec3, Vec3, f32)> = None;
        let mut stack = og_core::bvh::TraversalStack::with_root(0);
        while let Some(idx) = stack.pop() {
            let node = nodes[idx as usize];
            if point_aabb_dist_sq(l, node.min, node.max) > best_d2 * (1.0 + TIE) {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first);
                stack.push(idx + 1);
                continue;
            }
            let start = node.first as usize;
            for &tri in &order[start..start + node.count as usize] {
                let c = indices[tri as usize].map(|i| positions[i as usize]);
                let q = og_core::bvh::closest_on_triangle(&c, l).0;
                let d = l - q;
                let d2 = d.length_squared();
                if d2 > best_d2 * (1.0 + TIE) || (best.is_none() && d2 >= best_d2) {
                    continue;
                }
                let face = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Y);
                let facing = if d2 > 1e-12 {
                    d.dot(face) / d2.sqrt()
                } else {
                    1.0
                };
                if d2 < best_d2 * (1.0 - TIE) || best.is_none_or(|(_, _, f)| facing.abs() > f.abs())
                {
                    let n = if d2 > 1e-12 { d / d2.sqrt() } else { face };
                    best = Some((q, n, facing));
                }
                best_d2 = best_d2.min(d2);
            }
        }
        let (q, n, facing) = best?;
        // Past the rim of an open sheet a point sees its face edge on.
        let behind = facing < -0.5;
        Some((q, if behind { -n } else { n }, behind))
    }

    /// Analytic segment sweep from `from` to `to`, returning earliest `(t, normal)` in `[0, 1]`.
    fn sweep(&self, from: Vec3, to: Vec3) -> Option<(f32, Vec3)> {
        let d = to - from;
        if d.length_squared() < 1e-12 {
            return None;
        }
        match self {
            PreparedCollider::Plane { normal, offset } => {
                if *normal == Vec3::ZERO {
                    return None;
                }
                let d0 = normal.dot(from) - *offset;
                let d1 = normal.dot(to) - *offset;
                if d0 >= 0.0 && d1 < 0.0 {
                    let t = (d0 / (d0 - d1).max(1e-12)).clamp(0.0, 1.0);
                    Some((t, *normal))
                } else {
                    None
                }
            }
            PreparedCollider::Sphere {
                center, radius_sq, ..
            } => {
                let oc = from - *center;
                let a = d.length_squared();
                let b = oc.dot(d);
                let c = oc.length_squared() - *radius_sq;
                if c <= 0.0 {
                    return None;
                }
                let disc = b * b - a * c;
                if disc < 0.0 {
                    return None;
                }
                let t = (-b - disc.sqrt()) / a;
                if (0.0..=1.0).contains(&t) {
                    let hp = from + d * t;
                    Some((t, (hp - *center).normalize_or(Vec3::Y)))
                } else {
                    None
                }
            }
            PreparedCollider::Box {
                inv,
                inv_t,
                half_extents,
                ..
            } => {
                let ro = inv.transform_point3(from);
                let rd = inv.transform_vector3(d);
                let mut tmin = 0.0f32;
                let mut tmax = 1.0f32;
                let mut hit_n = Vec3::Y;
                for k in 0..3 {
                    if rd[k].abs() < 1e-12 {
                        if ro[k].abs() > half_extents[k] {
                            return None;
                        }
                    } else {
                        let inv_d = 1.0 / rd[k];
                        let mut t0 = (-half_extents[k] - ro[k]) * inv_d;
                        let mut t1 = (half_extents[k] - ro[k]) * inv_d;
                        let mut n = Vec3::ZERO;
                        n[k] = if t0 <= t1 { -1.0 } else { 1.0 };
                        if t0 > t1 {
                            std::mem::swap(&mut t0, &mut t1);
                        }
                        if t0 > tmin {
                            tmin = t0;
                            hit_n = n;
                        }
                        tmax = tmax.min(t1);
                        if tmin > tmax {
                            return None;
                        }
                    }
                }
                Some((tmin, inv_t.transform_vector3(hit_n).normalize_or(Vec3::Y)))
            }
            PreparedCollider::Solid {
                shape: SceneCollider::Convex { planes, .. },
                inv,
                inv_t,
                ..
            } => {
                if planes.is_empty() {
                    return None;
                }
                let ro = inv.transform_point3(from);
                let rd = inv.transform_vector3(d);
                let mut tmin = 0.0f32;
                let mut tmax = 1.0f32;
                let mut hit_n = Vec3::Y;
                for plane in planes.iter() {
                    let pn = plane.truncate();
                    let denom = pn.dot(rd);
                    let dist = pn.dot(ro) - plane.w;
                    if denom.abs() < 1e-12 {
                        if dist > 0.0 {
                            return None;
                        }
                    } else {
                        let t = -dist / denom;
                        if denom < 0.0 {
                            if t > tmin {
                                tmin = t;
                                hit_n = pn;
                            }
                        } else {
                            tmax = tmax.min(t);
                        }
                        if tmin > tmax {
                            return None;
                        }
                    }
                }
                Some((tmin, inv_t.transform_vector3(hit_n).normalize_or(Vec3::Y)))
            }
            PreparedCollider::TriMesh {
                inv,
                inv_t,
                positions,
                indices,
                nodes,
                order,
                ..
            } => {
                if nodes.is_empty() {
                    return None;
                }
                let ro = inv.transform_point3(from);
                let rd = inv.transform_vector3(d);
                let inv_rd = Vec3::new(
                    if rd.x.abs() > 1e-12 {
                        1.0 / rd.x
                    } else {
                        f32::INFINITY
                    },
                    if rd.y.abs() > 1e-12 {
                        1.0 / rd.y
                    } else {
                        f32::INFINITY
                    },
                    if rd.z.abs() > 1e-12 {
                        1.0 / rd.z
                    } else {
                        f32::INFINITY
                    },
                );
                let mut best_t = 1.0f32;
                let mut best_n = None;
                let mut stack = og_core::bvh::TraversalStack::with_root(0);
                while let Some(idx) = stack.pop() {
                    let idx = idx as usize;
                    let node = nodes[idx];
                    if og_core::bvh::slab(node.min, node.max, ro, inv_rd, best_t).is_none() {
                        continue;
                    }
                    if node.count > 0 {
                        let start = node.first as usize;
                        let end = start + node.count as usize;
                        for &tri_idx in &order[start..end] {
                            let [ia, ib, ic] = indices[tri_idx as usize];
                            let c = [
                                positions[ia as usize],
                                positions[ib as usize],
                                positions[ic as usize],
                            ];
                            // From behind, the step leaves the solid.
                            let n = (c[1] - c[0]).cross(c[2] - c[0]).normalize_or(Vec3::Y);
                            if n.dot(rd) >= 0.0 {
                                continue;
                            }
                            if let Some((t, _, _)) = og_core::bvh::triangle(&c, ro, rd)
                                && t <= best_t
                            {
                                best_t = t;
                                best_n = Some(n);
                            }
                        }
                    } else {
                        stack.push(node.first);
                        stack.push((idx + 1) as u32);
                    }
                }
                best_n.map(|n| (best_t, inv_t.transform_vector3(n).normalize_or(Vec3::Y)))
            }
            _ => {
                // Capsule, Cylinder, HeightField: 4-step segment probe + endpoint fallback.
                let mut prev_t = 0.0f32;
                for s in 1..=4 {
                    let t = s as f32 * 0.25;
                    let p = from + d * t;
                    if let Some(n) = self.hit(from + d * prev_t, p) {
                        let mut lo = prev_t;
                        let mut hi = t;
                        let mut out_n = n;
                        for _ in 0..4 {
                            let mid = 0.5 * (lo + hi);
                            if let Some(mn) = self.hit(from + d * lo, from + d * mid) {
                                hi = mid;
                                out_n = mn;
                            } else {
                                lo = mid;
                            }
                        }
                        return Some((hi, out_n));
                    }
                    prev_t = t;
                }
                None
            }
        }
    }

    /// Moves `p` onto the surface if it lies inside this collider (matching
    /// `scene_colliders.wgsl` `push_out` with radius 0).
    fn push_out(&self, p: Vec3) -> Option<Vec3> {
        match self {
            PreparedCollider::Plane { normal, offset } => {
                if *normal == Vec3::ZERO {
                    return None;
                }
                let depth = normal.dot(p) - *offset;
                (depth < 0.0).then(|| p - *normal * depth)
            }
            PreparedCollider::Sphere {
                center,
                radius,
                radius_sq,
            } => {
                let d = p - *center;
                (d.length_squared() < *radius_sq)
                    .then(|| *center + d.normalize_or(Vec3::Y) * *radius)
            }
            PreparedCollider::Capsule {
                a,
                b,
                radius,
                radius_sq,
            } => {
                let near = og_core::math::closest_on_segment(p, *a, *b);
                let d = p - near;
                (d.length_squared() < *radius_sq).then(|| near + d.normalize_or(Vec3::Y) * *radius)
            }
            PreparedCollider::Box {
                transform,
                inv,
                half_extents,
                ..
            } => {
                let mut l = inv.transform_point3(p);
                let out = l.abs() - *half_extents;
                if out.cmpge(Vec3::ZERO).any() {
                    return None;
                }
                if out.x >= out.y && out.x >= out.z {
                    l.x = half_extents.x * if l.x >= 0.0 { 1.0 } else { -1.0 };
                } else if out.y >= out.z {
                    l.y = half_extents.y * if l.y >= 0.0 { 1.0 } else { -1.0 };
                } else {
                    l.z = half_extents.z * if l.z >= 0.0 { 1.0 } else { -1.0 };
                }
                Some(transform.transform_point3(l))
            }
            PreparedCollider::HeightField {
                data,
                transform,
                inv,
                inv_t,
            } => {
                let l = inv.transform_point3(p);
                let half = data.size * 0.5;
                if l.x.abs() > half.x || l.z.abs() > half.y {
                    return None;
                }
                let at = glam::Vec2::new(l.x, l.z);
                let h = data.height(at);
                if l.y >= h || data.hole(at) {
                    return None;
                }
                let wp = transform.transform_point3(Vec3::new(l.x, h, l.z));
                let n = inv_t
                    .transform_vector3(data.normal(at))
                    .normalize_or(Vec3::Y);
                let depth = (p - wp).dot(n);
                (depth < 0.0).then(|| p - n * depth)
            }
            PreparedCollider::Solid {
                shape,
                transform,
                inv,
                ..
            } => {
                let mut l = inv.transform_point3(p);
                match shape {
                    SceneCollider::Cylinder {
                        radius,
                        half_height,
                        ..
                    } => {
                        let radial = glam::Vec2::new(l.x, l.z).length();
                        if radial >= *radius || l.y.abs() >= *half_height {
                            return None;
                        }
                        if half_height - l.y.abs() < radius - radial {
                            l.y = *half_height * if l.y >= 0.0 { 1.0 } else { -1.0 };
                        } else {
                            let dir = Vec3::new(l.x, 0.0, l.z).normalize_or(Vec3::X);
                            l.x = dir.x * *radius;
                            l.z = dir.z * *radius;
                        }
                        Some(transform.transform_point3(l))
                    }
                    SceneCollider::Convex { planes, .. } => {
                        if planes.is_empty() {
                            return None;
                        }
                        let mut nearest = (f32::NEG_INFINITY, Vec3::ZERO);
                        for plane in planes.iter() {
                            let distance = plane.truncate().dot(l) - plane.w;
                            if distance >= 0.0 {
                                return None;
                            }
                            if distance > nearest.0 {
                                nearest = (distance, plane.truncate());
                            }
                        }
                        let len_sq = nearest.1.length_squared().max(1e-12);
                        l -= nearest.1 * (nearest.0 / len_sq);
                        Some(transform.transform_point3(l))
                    }
                    _ => unreachable!(),
                }
            }
            PreparedCollider::TriMesh {
                transform,
                inv,
                inv_scale,
                ..
            } => {
                let (q, n, _) = self.surface(inv.transform_point3(p))?;
                Some(transform.transform_point3(q + n * (SHELL * *inv_scale)))
            }
        }
    }
}

/// The collision response of a step from `before` to `pos` (the contract
/// `bounce_off_colliders` in particles_sim.wgsl follows): the earliest
/// collider the segment from `before` to `pos` enters from outside bounces
/// it (one it started inside lets it leave, the others still meet it), then
/// it is held out of every collider.
fn collide(
    solids: &PreparedSolids<'_>,
    c: ParticleCollision,
    before: Vec3,
    pos: &mut Vec3,
    vel: &mut Vec3,
    dt: f32,
) -> (Option<Vec3>, bool) {
    let first = match solids {
        PreparedSolids::Shapes(colliders) => {
            first_entered(colliders, before, *pos, *vel, skin(before))
        }
        PreparedSolids::Rays { enters, .. } => {
            met(enters, before, *pos - before, skin(before)).filter(|(_, n)| vel.dot(*n) < 0.0)
        }
    };
    let Some((t, n)) = first else {
        return (None, false);
    };
    let vn = vel.dot(n);
    let normal_part = n * vn;
    *vel = (*vel - normal_part) * (1.0 - c.friction) - normal_part * c.bounce;
    let way = (*pos - before) * t;
    let rest = *vel * (dt * (1.0 - t));
    match solids {
        PreparedSolids::Shapes(colliders) => {
            let skin = skin(before);
            let mut at = before + way + n * skin + rest;
            let near = colliders.near(at, at);
            for other in colliders.each.iter().map(|(c, _)| c).chain(&near) {
                if let Some(out) = other.push_out(at) {
                    at = out + (out - at).normalize_or_zero() * skin;
                }
            }
            *pos = at;
        }
        PreparedSolids::Rays { enters, .. } => {
            // Small steps are summed before a far position rounds them.
            let skin = skin(before);
            let from = before + (way + n * skin);
            *pos = from
                + match met(enters, from, rest, skin) {
                    Some((t, n)) => rest * t + n * skin,
                    None => rest,
                };
        }
    }
    (Some(n), -vn > IMPACT_SPEED)
}

/// Puts a live particle a surface passed over on that surface; `local`: where
/// a local-space particle's space sits in the world.
fn carry(passed: &SolidPass<'_>, p: &mut ParticleState, local: Option<Mat4>) {
    if !p.alive() || local.is_some_and(|m| m.determinant() == 0.0) {
        return;
    }
    let at = Vec3::from_slice(&p.pos_age[..3]);
    let at = local.map_or(at, |m| m.transform_point3(at));
    if let Some((to, n)) = passed(at) {
        let to = to + n * skin(to);
        let to = local.map_or(to, |m| m.inverse().transform_point3(to));
        p.pos_age = to.extend(p.pos_age[3]).to_array();
    }
}

/// The earliest of `colliders` a step from `before` to `pos` enters from
/// outside against its velocity `vel`, or would within `skin` of its end: how
/// far along it, and its normal.
fn first_entered(
    colliders: &Prepared<'_>,
    before: Vec3,
    pos: Vec3,
    vel: Vec3,
    skin: f32,
) -> Option<(f32, Vec3)> {
    let length = before.distance(pos);
    if length <= f32::EPSILON {
        return None;
    }
    let reach = (length + skin) / length;
    let end = before + (pos - before) * reach;
    let mut best: Option<(f32, Vec3)> = None;
    let near = colliders.near(before, end);
    for collider in colliders.each.iter().map(|(c, _)| c).chain(&near) {
        if collider.hit(before, before).is_some() {
            continue;
        }
        let hit = collider
            .sweep(before, end)
            .or_else(|| collider.hit(before, end).map(|n| (1.0, n)));
        let Some((t, n)) = hit else {
            continue;
        };
        let t = (t * reach).min(1.0);
        if vel.dot(n) < 0.0 && best.is_none_or(|(bt, _)| t < bt) {
            best = Some((t, n));
        }
    }
    best
}

/// The turbulence's lattice at the render origin `origin` for noise of
/// `frequency` (cells per metre): its whole cells and the rest, in f64, so
/// a world-space system samples the field it would at the world's zero
/// (`origin.rs`). Zero at a zero origin.
pub fn noise_origin(origin: Vec3, frequency: f32) -> ([i32; 3], Vec3) {
    let at = |o: f32| {
        let x = f64::from(o) * f64::from(frequency);
        let w = x.floor();
        (w as i32, (x - w) as f32)
    };
    let (x, y, z) = (at(origin.x), at(origin.y), at(origin.z));
    ([x.0, y.0, z.0], Vec3::new(x.1, y.1, z.1))
}

/// The pull and tangential swirl of the attractors (`attractors`: in the
/// simulation space, `axis`: unit up axis for swirl) at `p`.
fn attract(attractors: &[Attractor], axis: Vec3, p: Vec3) -> Vec3 {
    let mut a = Vec3::ZERO;
    for at in attractors.iter().take(MAX_ATTRACTORS) {
        let d = at.position - p;
        let dist = d.length();
        if dist < 1e-4 {
            continue;
        }
        let falloff = if at.radius > 0.0 {
            (1.0 - dist / at.radius).max(0.0)
        } else {
            1.0 / (1.0 + dist * dist)
        };
        if at.strength != 0.0 {
            a += d * (at.strength * falloff / dist);
        }
        if at.swirl != 0.0 {
            let tangent = axis.cross(d);
            let tlen = tangent.length();
            if tlen > 1e-4 {
                a += tangent * (at.swirl * falloff / tlen);
            }
        }
    }
    a
}

/// Curl noise at lattice point `q` (`whole` cells added): the curl of
/// three value noise fields by central differences, about -1 to 1 on each
/// axis. `curl_noise` in particles_sim.wgsl.
pub fn curl_noise(q: Vec3, whole: [i32; 3], seed: u32) -> Vec3 {
    const H: f32 = 0.05;
    let psi = |q: Vec3, k: u32| value_noise3_at(q, whole, seed ^ (0x4444 + k * 0x1111));
    let d = |k: u32, axis: Vec3| (psi(q + axis * H, k) - psi(q - axis * H, k)) / (2.0 * H);
    Vec3::new(
        d(2, Vec3::Y) - d(1, Vec3::Z),
        d(0, Vec3::Z) - d(2, Vec3::X),
        d(1, Vec3::X) - d(0, Vec3::Y),
    ) * 0.25
}

/// A grid field's vector at `g` (in cells, tiling), trilinear.
pub fn grid_sample(cells: u32, vectors: &[Vec3], g: Vec3) -> Vec3 {
    let n = cells.max(1) as i32;
    let fl = g.floor();
    let f = g - fl;
    let at = |dx: i32, dy: i32, dz: i32| {
        let w = |c: f32, d: i32| (c as i32 + d).rem_euclid(n) as usize;
        let (x, y, z) = (w(fl.x, dx), w(fl.y, dy), w(fl.z, dz));
        vectors
            .get((z * n as usize + y) * n as usize + x)
            .copied()
            .unwrap_or(Vec3::ZERO)
    };
    let x00 = at(0, 0, 0).lerp(at(1, 0, 0), f.x);
    let x10 = at(0, 1, 0).lerp(at(1, 1, 0), f.x);
    let x01 = at(0, 0, 1).lerp(at(1, 0, 1), f.x);
    let x11 = at(0, 1, 1).lerp(at(1, 1, 1), f.x);
    x00.lerp(x10, f.y).lerp(x01.lerp(x11, f.y), f.z)
}

/// Where a field's lattice stands at the render origin `origin`: a curl
/// field's whole cells and the rest (as [`noise_origin`]), a grid's
/// offset in cells within one tile.
pub fn field_origin(field: &VectorField, origin: Vec3) -> ([i32; 3], Vec3) {
    match field {
        VectorField::Curl { frequency, .. } => noise_origin(origin, *frequency),
        VectorField::Grid { size, cells, .. } => {
            let at = |o: f32| {
                let x = f64::from(o) / f64::from(*size);
                ((x - x.floor()) * f64::from(*cells)) as f32
            };
            ([0; 3], Vec3::new(at(origin.x), at(origin.y), at(origin.z)))
        }
    }
}

/// How much a system's transform scales its effect: the largest axis
/// scale (an effect spawned at scale 2, or under a scaled parent). Every
/// length of the emitter scales by it, so a scaled effect is the same
/// effect larger: its particles' size where they are born, and in world
/// space (where the transform is applied at birth, not at draw) its
/// accelerations too: gravity, noise, fields and attractors. Velocities already
/// scale through the transform; drag is a rate and does not.
pub fn transform_scale(transform: Mat4) -> f32 {
    let s = transform
        .to_scale_rotation_translation()
        .0
        .abs()
        .max_element();
    if s.is_finite() && s > 0.0 { s } else { 1.0 }
}

/// The scale a world-space system's accelerations take (1 for a local
/// one, whose whole simulation the draw's transform scales).
pub fn force_scale(e: &ParticleEmitter, transform: Mat4) -> f32 {
    match e.space {
        SimulationSpace::World => transform_scale(transform),
        SimulationSpace::Local => 1.0,
    }
}

/// The unit up axis about which [`Attractor::swirl`] rotates particles in
/// `e`'s simulation space.
pub fn attractor_axis(e: &ParticleEmitter, transform: Mat4) -> Vec3 {
    match e.space {
        SimulationSpace::World => transform.transform_vector3(Vec3::Y).normalize_or(Vec3::Y),
        SimulationSpace::Local => Vec3::Y,
    }
}

/// Where a system's seeking particles go and from which share of their life
/// ([`ParticleEmitter::seek`]), in the simulation space (`local`) at a tick
/// placed by `transform`.
pub fn sought(
    e: &ParticleEmitter,
    transform: Mat4,
    target: Vec3,
    local: bool,
) -> Option<(Vec3, f32)> {
    let at = if local {
        target
    } else {
        transform.transform_point3(target)
    };
    Some((at, e.seek?))
}

/// The velocity that takes a particle at `pos` to `goal` ([`sought`]) by the end
/// of its life, and how far it has turned to it (0 to 1): slowly away, fastest
/// as it arrives. `seek` in particles_sim.wgsl.
fn seek((at, from): (Vec3, f32), pos: Vec3, age: f32, life: f32, dt: f32) -> (Vec3, f32) {
    let share = |a: f32| ((a / life.max(1e-6) - from) / (1.0 - from)).clamp(0.0, 1.0);
    let (before, after) = (share(age), share(age + dt));
    if after <= 0.0 || dt <= 0.0 {
        return (Vec3::ZERO, 0.0);
    }
    // What is left of the way falls as 1 - t².
    let left = (1.0 - after * after) / (1.0 - before * before).max(1e-6);
    let turned = (after / 0.4).min(1.0);
    (
        (at - pos) * ((1.0 - left) / dt),
        turned * turned * (3.0 - 2.0 * turned),
    )
}

/// Stack-allocated slice of at most [`MAX_ATTRACTORS`] attractors transformed
/// into simulation space (avoids per-step `Vec` allocations).
#[derive(Clone, Copy, Debug)]
pub struct PlacedAttractors {
    items: [Attractor; MAX_ATTRACTORS],
    len: usize,
}

impl std::ops::Deref for PlacedAttractors {
    type Target = [Attractor];
    fn deref(&self) -> &[Attractor] {
        &self.items[..self.len]
    }
}

/// An emitter's attractors in its simulation space at a tick placed by
/// `transform`: carried into the world for a world-space system, their
/// pull, radius and swirl scaled with it.
pub fn placed_attractors(e: &ParticleEmitter, transform: Mat4) -> PlacedAttractors {
    let s = force_scale(e, transform);
    let mut items = [Attractor::default(); MAX_ATTRACTORS];
    let mut len = 0;
    for a in e.attractors.iter().take(MAX_ATTRACTORS) {
        items[len] = match e.space {
            SimulationSpace::World => Attractor {
                position: transform.transform_point3(a.position),
                strength: a.strength * s,
                radius: a.radius * s,
                swirl: a.swirl * s,
            },
            SimulationSpace::Local => *a,
        };
        len += 1;
    }
    PlacedAttractors { items, len }
}

/// Scales a sub-emitter's world-space attractors by the parent transform scale `s`.
pub fn scaled_attractors(attractors: &[Attractor], s: f32) -> PlacedAttractors {
    let mut items = [Attractor::default(); MAX_ATTRACTORS];
    let mut len = 0;
    for a in attractors.iter().take(MAX_ATTRACTORS) {
        items[len] = Attractor {
            position: a.position,
            strength: a.strength * s,
            radius: a.radius * s,
            swirl: a.swirl * s,
        };
        len += 1;
    }
    PlacedAttractors { items, len }
}

/// The acceleration of `pulls` (attractors in the simulation space) and
/// the field at `p` at `time` seconds, scaled by `scale`.
#[allow(clippy::too_many_arguments)]
fn forces(
    e: &ParticleEmitter,
    pulls: &[Attractor],
    axis: Vec3,
    p: Vec3,
    time: f32,
    seed: u32,
    origin: Vec3,
    scale: f32,
) -> Vec3 {
    let mut a = attract(pulls, axis, p);
    match &e.field {
        Some(
            f @ VectorField::Curl {
                strength,
                frequency,
                scroll,
            },
        ) => {
            let (whole, rest) = field_origin(f, origin);
            let q = p * *frequency + rest + Vec3::splat(time * scroll);
            a += curl_noise(q, whole, seed) * (*strength * scale);
        }
        Some(
            f @ VectorField::Grid {
                strength,
                size,
                cells,
                vectors,
            },
        ) => {
            let (_, rest) = field_origin(f, origin);
            let g = p / *size * *cells as f32 + rest;
            a += grid_sample(*cells, vectors, g) * (*strength * scale);
        }
        None => {}
    }
    a
}

/// A spline shape's table, as [`mesh_points`]'s: points evenly along the
/// Catmull-Rom curve through `points[..count]` with its tangent, two
/// entries a point.
pub fn spline_points(points: &[Vec3], closed: bool) -> Vec<[f32; 4]> {
    let n = points.len();
    let mut out = Vec::with_capacity(MESH_SAMPLE_POINTS * 2);
    if n < 2 {
        for _ in 0..MESH_SAMPLE_POINTS {
            out.push([0.0; 4]);
            out.push([0.0, 1.0, 0.0, 0.0]);
        }
        return out;
    }
    let segments = if closed { n } else { n - 1 };
    let p = |i: isize| {
        if closed {
            points[i.rem_euclid(n as isize) as usize]
        } else {
            points[i.clamp(0, n as isize - 1) as usize]
        }
    };
    let at = |u: f32| {
        let s = ((u * segments as f32) as usize).min(segments - 1);
        let t = u * segments as f32 - s as f32;
        let i = s as isize;
        og_core::math::catmull_rom([p(i - 1), p(i), p(i + 1), p(i + 2)], t)
    };
    // Even by length: a dense polyline, then its length's equal steps.
    const DENSE: usize = 4096;
    let dense: Vec<Vec3> = (0..=DENSE).map(|i| at(i as f32 / DENSE as f32)).collect();
    let mut length = vec![0.0f32; DENSE + 1];
    for i in 1..=DENSE {
        length[i] = length[i - 1] + (dense[i] - dense[i - 1]).length();
    }
    let total = length[DENSE].max(1e-6);
    for k in 0..MESH_SAMPLE_POINTS {
        let want = (k as f32 + 0.5) / MESH_SAMPLE_POINTS as f32 * total;
        let i = length.partition_point(|&l| l < want).clamp(1, DENSE);
        let f = (want - length[i - 1]) / (length[i] - length[i - 1]).max(1e-9);
        let pos = dense[i - 1].lerp(dense[i], f);
        let dir = (dense[i] - dense[i - 1]).normalize_or(Vec3::Y);
        out.push(pos.extend(1.0).to_array());
        out.push(dir.extend(0.0).to_array());
    }
    out
}

/// The surface table of an emitter shape that has one (a mesh, its mesh's
/// `MeshData`; a spline): two entries a point, a placeholder point for
/// the others.
pub fn shape_points(shape: &EmitterShape, mesh: Option<&MeshData>) -> Vec<[f32; 4]> {
    match (shape, mesh) {
        (EmitterShape::Mesh { .. }, Some(m)) => mesh_points(m),
        (
            EmitterShape::Spline {
                points,
                count,
                closed,
            },
            _,
        ) => spline_points(&points[..(*count as usize).min(MAX_SPLINE_POINTS)], *closed),
        _ => vec![[0.0; 4], [0.0, 1.0, 0.0, 0.0]],
    }
}

impl ParticleEmitter {
    /// The fraction of world air velocity this emitter's drag closes on.
    pub fn wind_share(&self) -> f32 {
        if self.drag > 0.0 {
            self.wind.clamp(0.0, 1.0)
        } else {
            0.0
        }
    }

    /// A sprite's vortex turns in the XY plane even in a mixed scene.
    pub fn wind_axis(&self, air: &Air) -> Vec3 {
        match self.render {
            ParticleRender::Sprite { .. } => Vec3::Z,
            _ => air.axis,
        }
    }
}

/// Prepare the change of space once per step, not once per particle.
struct Carry<'a> {
    air: &'a Air,
    axis: Vec3,
    share: f32,
    inverse: Option<Mat4>,
}

impl<'a> Carry<'a> {
    fn new(e: &ParticleEmitter, air: &'a Air, local: Option<Mat4>) -> Self {
        let share = e.wind_share();
        let inverse = local
            .filter(|m| share > 0.0 && !air.is_still() && m.determinant() != 0.0)
            .map(|m| m.inverse());
        Self {
            air,
            axis: e.wind_axis(air),
            share,
            inverse,
        }
    }

    fn at(&self, pos: Vec3, local: Option<Mat4>) -> Vec3 {
        if self.share == 0.0 || self.air.is_still() {
            return Vec3::ZERO;
        }
        let mut velocity = self.air.wind;
        if self.air.gusts.amount > 0.0 || !self.air.motors.is_empty() {
            let world = local.map_or(pos, |m| m.transform_point3(pos));
            velocity = self.air.wind_at(world, self.axis);
            for motor in &self.air.motors {
                velocity += motor.at(world, self.axis);
            }
        }
        let target = velocity * self.share;
        self.inverse.map_or(target, |m| m.transform_vector3(target))
    }
}

/// One fixed step of a live particle at `time` seconds; `origin`: the
/// render origin its space's noise is sampled relative to; `air`: what its
/// drag closes on ([`Carry`]); `foot`: the height its emitter stands at;
/// `local`: where a local-space particle's space sits in the world this step
/// (`None`: it lives in the world, where the force fields push it). It meets
/// the colliders where it is drawn, in the world. Returns whether it had an
/// impact exceeding [`IMPACT_SPEED`].
#[allow(clippy::too_many_arguments)]
fn integrate(
    e: &ParticleEmitter,
    pulls: &[Attractor],
    axis: Vec3,
    goal: Option<(Vec3, f32)>,
    p: &mut ParticleState,
    dt: f32,
    time: f32,
    seed: u32,
    solids: &PreparedSolids<'_>,
    origin: Vec3,
    air: &Carry<'_>,
    fields: &Forces,
    scale: f32,
    foot: f32,
    local: Option<Mat4>,
) -> bool {
    let mut pos = Vec3::from_slice(&p.pos_age[..3]);
    let mut vel = Vec3::from_slice(&p.vel_life[..3]);
    if e.blade == 0.0 {
        vel += e.gravity * (scale * dt);
    }
    if e.force_fields != 0.0 && local.is_none() && !fields.is_empty() {
        vel += fields.at(pos) * (e.force_fields * dt);
    }
    if e.noise.strength != 0.0 {
        let (whole, rest) = noise_origin(origin, e.noise.frequency);
        let q = pos * e.noise.frequency + rest + Vec3::splat(time * e.noise.scroll);
        let n = Vec3::new(
            value_noise3_at(q, whole, seed ^ 0x1111),
            value_noise3_at(q, whole, seed ^ 0x2222),
            value_noise3_at(q, whole, seed ^ 0x3333),
        ) * 2.0
            - Vec3::ONE;
        vel += n * (e.noise.strength * scale * dt);
    }
    vel += forces(e, pulls, axis, pos, time, seed, origin, scale) * dt;
    // Drag closes on the air's velocity: on rest in still air, bit for bit
    // as before.
    let keep = 1.0 / (1.0 + e.drag.max(0.0) * dt);
    let air = air.at(pos, local);
    if e.blade > 0.0 {
        let up = pos.y - foot;
        let (way, mut vel) = blade::fall(
            (e.blade, e.blade_weight),
            p,
            up,
            (vel, air),
            -e.gravity.y,
            dt,
        );
        let mut at = pos + way;
        let (normal, impact) = meet(e, solids, pos, &mut at, &mut vel, dt, local);
        // One that lies does not creep down a slope.
        if let (Some(n), true) = (normal, p.misc[2] == 0.0) {
            at = pos + n * (at - pos).dot(n);
        }
        p.pos_age = at.extend(p.pos_age[3] + dt).to_array();
        p.vel_life = vel.extend(p.vel_life[3]).to_array();
        blade::land(p, at.y - foot, normal);
        return impact;
    }
    vel = if air == Vec3::ZERO {
        vel * keep
    } else {
        air + (vel - air) * keep
    };
    let before = pos;
    let t = (p.pos_age[3] / p.vel_life[3].max(1e-6)).clamp(0.0, 1.0);
    let mut speed = e.speed_over_life.as_ref().map_or(1.0, |c| c.eval(t));
    if let Some(goal) = goal {
        let (way, turned) = seek(goal, pos, p.pos_age[3], p.vel_life[3], dt);
        vel = vel.lerp(way, turned);
        speed += (1.0 - speed) * turned;
    }
    pos += vel * (dt * speed);
    let (touched, impact) = meet(e, solids, before, &mut pos, &mut vel, dt, local);
    // One that dies on a hit dies on ANY inward contact (matching GPU `hit`),
    // even below IMPACT_SPEED; only impacts fire collision events/sub-emitters.
    let age = if touched.is_some() && e.collision.is_some_and(|c| c.die) {
        p.vel_life[3]
    } else {
        p.pos_age[3] + dt
    };
    p.pos_age = pos.extend(age).to_array();
    p.vel_life = vel.extend(p.vel_life[3]).to_array();
    impact
}

/// [`collide`] for a particle of `e`, `local` its space's placement in the
/// world.
fn meet(
    e: &ParticleEmitter,
    solids: &PreparedSolids<'_>,
    before: Vec3,
    pos: &mut Vec3,
    vel: &mut Vec3,
    dt: f32,
    local: Option<Mat4>,
) -> (Option<Vec3>, bool) {
    match (e.collision, local) {
        (None, _) => (None, false),
        (Some(c), None) => collide(solids, c, before, pos, vel, dt),
        (Some(c), Some(world)) if world.determinant() != 0.0 => {
            let mut at = world.transform_point3(*pos);
            let mut v = world.transform_vector3(*vel);
            let from = world.transform_point3(before);
            let met = collide(solids, c, from, &mut at, &mut v, dt);
            if met.0.is_some() {
                let back = world.inverse();
                (*pos, *vel) = (back.transform_point3(at), back.transform_vector3(v));
            }
            met
        }
        // A space folded flat is drawn nowhere: nothing to meet.
        (Some(_), Some(_)) => (None, false),
    }
}

/// What a particle met on the way it has come since it was born within the
/// step, `came` seconds of the solids' own moves. Returns as [`integrate`].
fn arrive(
    e: &ParticleEmitter,
    p: &mut ParticleState,
    solids: &PreparedSolids<'_>,
    came: f32,
    local: Option<Mat4>,
) -> bool {
    let mut vel = Vec3::from_slice(&p.vel_life[..3]);
    let age = p.pos_age[3];
    let way = vel * age;
    let born = Vec3::from_slice(&p.pos_age[..3]) - way;
    p.pos_age = born.extend(age).to_array();
    if let PreparedSolids::Shapes(shapes) = solids
        && e.collision.is_some()
        && came > 0.0
    {
        carry(&|at| shapes.passed(at, came), p, local);
    }
    let from = Vec3::from_slice(&p.pos_age[..3]);
    let mut pos = from + way;
    let (touched, impact) = meet(e, solids, from, &mut pos, &mut vel, age, local);
    let dies = touched.is_some() && e.collision.is_some_and(|c| c.die);
    p.pos_age = pos
        .extend(if dies { p.vel_life[3] } else { age })
        .to_array();
    p.vel_life = vel.extend(p.vel_life[3]).to_array();
    impact
}

/// For a slot, the particle index spawned into it by `step` (the newest of
/// the step's spawns that maps to this slot), if any.
#[inline]
pub fn slot_spawn(slot: u32, max: u32, first: u64, count: u32) -> Option<(u32, u32)> {
    let first_mod = (first % max as u64) as u32;
    let off = (slot + max - first_mod) % max;
    if off >= count {
        return None;
    }
    let k = off + ((count - 1 - off) / max) * max;
    Some(((first as u32).wrapping_add(k), k))
}

/// The particles one [`SubEmitter`] fired, simulated with its emitter in
/// the world (its spawn order's own ring of the child's `max_particles`).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ChildParticles {
    pub slots: Vec<ParticleState>,
    /// The particles born into it so far: the next one's index.
    pub born: u64,
}

/// The CPU path of one system: its slots and where its clock stood.
#[derive(Clone, Debug, Default)]
pub struct CpuParticles {
    pub slots: Vec<ParticleState>,
    pub last_tick: Option<u64>,
    pub prev_transform: Option<Mat4>,
    pub clock: ParticleClock,
    /// The render origin the world's particles (a world-space system's
    /// slots, every sub-emitter's) are relative to (`origin.rs`): their
    /// turbulence samples the field there.
    pub origin: Vec3,
    /// Per [`ParticleEmitter::sub_emitters`] entry, the particles it fired.
    pub children: Vec<ChildParticles>,
    /// With [`ParticleEmitter::trail`], each slot's path: its
    /// [`TRAIL_POINTS`] samples in a ring (slot `i`'s at `i * TRAIL_POINTS`;
    /// xyz in the simulation space), the newest at [`trail_newest`].
    pub trail: Vec<[f32; 4]>,
    /// The system's time at its last step (seconds since it started).
    pub time: f32,
    /// The ticks of the last [`Self::advance`], kept for the next one's
    /// plan: a system stepped every tick allocates nothing.
    pub steps: Vec<TickStep>,
}

/// The ring indices crossed by a tick ending at `time` after `dt` seconds of
/// particle time (`interval`: [`ParticleTrail::interval`]): `(first_index, count)`
/// in chronological order (`0..=TRAIL_POINTS`). Handles `dt > interval` (e.g.
/// `time_scale > 1.0`) without skipping ring slots.
pub fn trail_samples(time: f32, dt: f32, interval: f32) -> (usize, usize) {
    let n1 = (time / interval).floor() as i64;
    let n0 = ((time - dt) / interval).floor() as i64;
    let count = (n1 - n0).clamp(0, TRAIL_POINTS as i64) as usize;
    if count == 0 {
        return (0, 0);
    }
    let first = (n1 - count as i64 + 1).rem_euclid(TRAIL_POINTS as i64) as usize;
    (first, count)
}

/// The newest ring index a trail's sample goes to in a tick that ends at `time`
/// after `dt` seconds of particle time, when the tick crosses a sample.
pub fn trail_sample(time: f32, dt: f32, interval: f32) -> Option<usize> {
    let (first, count) = trail_samples(time, dt, interval);
    (count > 0).then(|| (first + count - 1) % TRAIL_POINTS)
}

/// A trail's newest sample at `time`: its ring index and its age in
/// seconds (the age of the sample before it is `interval` more).
pub fn trail_newest(time: f32, interval: f32) -> (usize, f32) {
    let n = (time / interval).floor();
    (
        (n as i64).rem_euclid(TRAIL_POINTS as i64) as usize,
        (time - n * interval).max(0.0),
    )
}

/// The index of the particle in `slot` while `step` integrates it: the
/// slot's latest spawn before the step (particles fill the ring in order).
fn index_of(step: &TickStep, slot: u32, max: u32) -> u32 {
    let (last, max, slot) = (step.first.saturating_sub(1), max as u64, slot as u64);
    let back = (last % max + max - slot) % max;
    last.saturating_sub(back) as u32
}

/// The seed of a system's `k`-th sub-emitter's particles.
pub fn child_seed(seed: u32, k: usize) -> u32 {
    pcg(seed ^ pcg(0x5ab_e317 ^ k as u32))
}

/// A sub-emitter's particle `n`, born at `at` (world) with `inherited`
/// velocity added to its own start velocity, scaled by the parent's `scale`
/// and thinned by `emission_scale`. A mesh/spline shape is a point here.
fn spawn_child(
    e: &ParticleEmitter,
    seed: u32,
    n: u32,
    at: Vec3,
    inherited: Vec3,
    scale: f32,
    emission_scale: f32,
) -> ParticleState {
    let r = |s: u32| rand(seed, n, s);
    let lerp = |range: [f32; 2], t: f32| range[0] + (range[1] - range[0]) * t;
    let life = lerp(e.lifetime, r(0)).max(1e-3);
    let speed = lerp(e.speed, r(1)) * scale;
    let size = lerp(e.size, r(2)) * scale;
    let rot = lerp(e.rotation_degrees, r(3)).to_radians();
    let spin = lerp(e.angular_velocity_degrees, r(4)).to_radians();
    let shape = match e.shape {
        EmitterShape::Mesh { .. } | EmitterShape::Spline { .. } | EmitterShape::Points { .. } => {
            EmitterShape::Point
        }
        s => s,
    };
    let (offset, dir) = shape_sample(&shape, [r(6), r(7), r(8), r(11)], &[]);
    let dir = if e.spread_degrees > 0.0 {
        cone_dir(dir, e.spread_degrees.to_radians(), r(9), r(10))
    } else {
        dir
    };
    let age = if r(EMISSION_STREAM) < e.emission * emission_scale.clamp(0.0, 1.0) {
        0.0
    } else {
        life
    };
    ParticleState {
        pos_age: (at + offset * scale).extend(age).to_array(),
        vel_life: (dir * speed + inherited).extend(life).to_array(),
        misc: [size, rot, spin, r(5)],
    }
}

/// A living parent particle for [`SubTrigger::Life`]: the ages the step
/// lived through (from `before` to `after`, up to its lifetime: one that
/// dies on a hit lives to the hit), its position and velocity in the world.
fn placed(
    p: &ParticleState,
    (before, after): (f32, f32),
    local: bool,
    m: Mat4,
) -> (f32, f32, Vec3, Vec3) {
    let (mut at, mut vel) = (
        Vec3::from_slice(&p.pos_age[..3]),
        Vec3::from_slice(&p.vel_life[..3]),
    );
    if local {
        at = m.transform_point3(at);
        vel = m.transform_vector3(vel);
    }
    let age = after.min(p.vel_life[3]);
    (before.min(age), age, at, vel)
}

impl CpuParticles {
    /// Steps the system to `sys.tick`; returns the ticks simulated.
    /// `solids`: what its particles bounce off. `subs`:
    /// the emitters of `e.sub_emitters`, in order (`None`: not fired).
    /// `events`: where to report every birth, death and collision of the
    /// system's own particles (not its sub-emitters'), in slot order per
    /// tick, in the ticks it lives (not in a prewarm, nor in a restart's
    /// replay of the ticks before `sys.tick`). `fields`: the og.ForceFields, placed in the particles' world
    /// space (relative to [`Self::origin`]).
    #[allow(clippy::too_many_arguments)]
    pub fn advance<'s>(
        &mut self,
        e: &ParticleEmitter,
        sys: &ParticleSystem,
        tick_rate: f32,
        points: &[[f32; 4]],
        solids: impl Into<Solids<'s>>,
        subs: &[Option<&ParticleEmitter>],
        events: Option<&mut Vec<ParticleEvent>>,
        history: Option<&ParticleHistory>,
        fields: &Forces,
    ) -> u32 {
        self.advance_scaled(
            e, sys, tick_rate, points, solids, subs, events, history, fields, 1.0,
        )
    }

    /// Like [`Self::advance`], with an additional renderer quality emission
    /// thinning factor (`quality_thinning`, 0..1) applied without cloning `e`.
    #[allow(clippy::too_many_arguments)]
    pub fn advance_scaled<'s>(
        &mut self,
        e: &ParticleEmitter,
        sys: &ParticleSystem,
        tick_rate: f32,
        points: &[[f32; 4]],
        solids: impl Into<Solids<'s>>,
        subs: &[Option<&ParticleEmitter>],
        mut events: Option<&mut Vec<ParticleEvent>>,
        history: Option<&ParticleHistory>,
        fields: &Forces,
        quality_thinning: f32,
    ) -> u32 {
        let quality_thinning = quality_thinning.clamp(0.0, 1.0);
        let max = e.max_particles;
        if self.slots.len() != max as usize {
            self.slots = vec![ParticleState::default(); max as usize];
            self.last_tick = None;
        }
        let ring = if e.trail.is_some() {
            max as usize * TRAIL_POINTS
        } else {
            0
        };
        if self.trail.len() != ring {
            // A ring new to these particles (a trail added, a restored
            // snapshot, which keeps none): each path starts where it is.
            self.trail = self
                .slots
                .iter()
                .flat_map(|p| [[p.pos_age[0], p.pos_age[1], p.pos_age[2], 0.0]; TRAIL_POINTS])
                .take(ring)
                .collect();
        }
        let interval = e.trail.map(|t| t.interval(tick_rate));
        let firing: Vec<(usize, &SubEmitter, &ParticleEmitter)> = e
            .sub_emitters
            .iter()
            .enumerate()
            .filter_map(|(k, s)| Some((k, s, (*subs.get(k)?)?)))
            .collect();
        self.children
            .resize_with(e.sub_emitters.len(), Default::default);
        for &(k, _, ce) in &firing {
            let c = &mut self.children[k];
            if c.slots.len() != ce.max_particles as usize {
                c.slots = vec![ParticleState::default(); ce.max_particles as usize];
                c.born = 0;
            }
        }
        let mut steps = std::mem::take(&mut self.steps);
        let reset = plan_ticks(
            e,
            subs,
            sys,
            self.last_tick,
            self.prev_transform,
            tick_rate,
            &mut self.clock,
            history,
            &mut steps,
        );
        if reset {
            self.slots.fill(ParticleState::default());
            for c in &mut self.children {
                c.slots.fill(ParticleState::default());
                c.born = 0;
            }
        }
        let seed = hash_seed(sys.seed);
        let want = |kind| {
            events.is_some()
                || firing
                    .iter()
                    .any(|f| f.1.trigger == SubTrigger::Event(kind))
        };
        // Parents that run a child's emission while they live: each one's
        // age before and after the step, where it is and how fast it goes.
        let lives = firing.iter().any(|f| f.1.trigger == SubTrigger::Life);
        let mut living: Vec<(f32, f32, Vec3, Vec3)> = Vec::new();
        let (births, deaths, hits) = (
            want(ParticleEventKind::Birth),
            want(ParticleEventKind::Death),
            want(ParticleEventKind::Collision),
        );
        let local = e.space == SimulationSpace::Local;
        let own_origin = if local { Vec3::ZERO } else { self.origin };
        let needs_colliders =
            e.collision.is_some() || firing.iter().any(|&(_, _, ce)| ce.collision.is_some());
        let solids = match solids.into() {
            Solids::Shapes(shapes, motion) if needs_colliders => {
                PreparedSolids::Shapes(Prepared::of(shapes, motion))
            }
            Solids::Shapes(..) => PreparedSolids::Shapes(Prepared::of(&[], &[])),
            Solids::Rays { enters, passed } => PreparedSolids::Rays { enters, passed },
        };
        // What a moving surface passed over goes with it, before the tick's
        // step and whatever time that takes: a held system stays on its lift.
        // Shapes stand where they are now in every tick caught up on, so all
        // their way since the last is behind them by the first.
        let ticks = self.last_tick.filter(|_| !reset);
        let ticks = ticks.map_or(0, |last| sys.tick.saturating_sub(last));
        let came = ticks as f32 / tick_rate;
        let by_shapes = |at: Vec3| match &solids {
            PreparedSolids::Shapes(shapes) => shapes.passed(at, came),
            PreparedSolids::Rays { .. } => None,
        };
        let passed: Option<&SolidPass<'_>> = match &solids {
            PreparedSolids::Shapes(shapes) if ticks > 0 && shapes.move_at_all() => Some(&by_shapes),
            PreparedSolids::Rays { passed, .. } if ticks == 1 => Some(passed),
            _ => None,
        };
        if let Some(passed) = passed {
            if e.collision.is_some() {
                let place = local.then_some(sys.transform);
                self.slots.iter_mut().for_each(|p| carry(passed, p, place));
            }
            for &(k, _, ce) in &firing {
                if ce.collision.is_some() {
                    let slots = &mut self.children[k].slots;
                    slots.iter_mut().for_each(|p| carry(passed, p, None));
                }
            }
        }
        let mut fired: Vec<ParticleEvent> = Vec::new();
        for step in steps.iter() {
            let dt = step.dt;
            let step_emission = step.emission.clamp(0.0, 1.0) * quality_thinning;
            let spawn_step = TickStep {
                emission: step_emission,
                ..step.clone()
            };
            let pulls = placed_attractors(e, step.transform);
            let axis = attractor_axis(e, step.transform);
            let goal = sought(e, step.transform, step.target, local);
            let air = Carry::new(e, &step.air, local.then_some(step.transform));
            let fscale = force_scale(e, step.transform);
            let pscale = transform_scale(step.transform);
            let placement = local.then_some(step.transform);
            fired.clear();
            let mut report = |kind, n: u32, p: &ParticleState| {
                let (mut at, mut vel) = (
                    Vec3::from_slice(&p.pos_age[..3]),
                    Vec3::from_slice(&p.vel_life[..3]),
                );
                if local {
                    at = step.transform.transform_point3(at);
                    vel = step.transform.transform_vector3(vel);
                }
                fired.push(ParticleEvent {
                    kind,
                    tick: step.tick,
                    index: n,
                    position: at,
                    velocity: vel,
                });
            };
            living.clear();
            let samples = interval.map_or((0, 0), |iv| trail_samples(step.time, dt, iv));
            for (slot, p) in self.slots.iter_mut().enumerate() {
                let before = p.pos_age[3];
                let before_pos = Vec3::from_slice(&p.pos_age[..3]);
                let path = (!self.trail.is_empty())
                    .then(|| &mut self.trail[slot * TRAIL_POINTS..(slot + 1) * TRAIL_POINTS]);
                match slot_spawn(slot as u32, max, step.first, step.count) {
                    Some((n, k)) => {
                        *p = spawn(e, seed, n, k, &spawn_step, dt, points);
                        if !p.alive() {
                            continue;
                        }
                        let age = p.pos_age[3];
                        let hit = age > 0.0 && {
                            let came = if k == 0 { came * (age / dt) } else { 0.0 };
                            arrive(e, p, &solids, came, placement)
                        };
                        // Its path starts where it is born.
                        if let Some(path) = path {
                            path.fill([p.pos_age[0], p.pos_age[1], p.pos_age[2], 0.0]);
                        }
                        if births {
                            report(ParticleEventKind::Birth, n, p);
                        }
                        if hit && hits {
                            report(ParticleEventKind::Collision, n, p);
                        }
                        if !p.alive() && deaths {
                            report(ParticleEventKind::Death, n, p);
                        }
                        if lives {
                            living.push(placed(p, (0.0, age), local, step.transform));
                        }
                    }
                    None if p.alive() => {
                        let hit = integrate(
                            e,
                            &pulls,
                            axis,
                            goal,
                            p,
                            dt,
                            step.time,
                            seed,
                            &solids,
                            own_origin,
                            &air,
                            fields,
                            fscale,
                            step.transform.w_axis.y,
                            placement,
                        );
                        if let Some(path) = path
                            && samples.1 > 0
                            && p.alive()
                        {
                            let after_pos = Vec3::from_slice(&p.pos_age[..3]);
                            let (first_idx, count) = samples;
                            for s in 0..count {
                                let frac = (s + 1) as f32 / count as f32;
                                let pt = before_pos.lerp(after_pos, frac);
                                path[(first_idx + s) % TRAIL_POINTS] = [pt.x, pt.y, pt.z, 0.0];
                            }
                        }
                        if hit && hits {
                            report(
                                ParticleEventKind::Collision,
                                index_of(step, slot as u32, max),
                                p,
                            );
                        }
                        if !p.alive() && deaths {
                            report(
                                ParticleEventKind::Death,
                                index_of(step, slot as u32, max),
                                p,
                            );
                        }
                        // Its last step too: up to the end of its life.
                        if lives {
                            living.push(placed(p, (before, before + dt), local, step.transform));
                        }
                    }
                    None => {}
                }
            }
            // The sub-emitters: their particles step, then each event's are born.
            for &(k, sub, ce) in &firing {
                let cseed = child_seed(seed, k);
                let c = &mut self.children[k];
                let cmax = ce.max_particles.max(1) as u64;
                let c_pulls = scaled_attractors(&ce.attractors, pscale);
                let c_air = Carry::new(ce, &step.air, None);
                let c_goal = sought(ce, step.transform, step.target, false);
                for q in c.slots.iter_mut().filter(|q| q.alive()) {
                    integrate(
                        ce,
                        &c_pulls,
                        Vec3::Y,
                        c_goal,
                        q,
                        dt,
                        step.time,
                        cseed,
                        &solids,
                        self.origin,
                        &c_air,
                        fields,
                        pscale,
                        0.0,
                        None,
                    );
                }
                if sub.trigger == SubTrigger::Life {
                    // Each parent's share of the child's own schedule over
                    // the ages this step covered.
                    for &(a0, a1, at, vel) in &living {
                        let spawned = |age: f32| {
                            let (c, b) = spawned_before(ce, f64::from(age), f64::INFINITY);
                            c + b
                        };
                        for _ in spawned(a0)..spawned(a1) {
                            let n = c.born;
                            c.born += 1;
                            c.slots[(n % cmax) as usize] = spawn_child(
                                ce,
                                cseed,
                                n as u32,
                                at,
                                vel * sub.inherit_velocity,
                                pscale,
                                step_emission,
                            );
                        }
                    }
                    continue;
                }
                for ev in fired
                    .iter()
                    .filter(|ev| SubTrigger::Event(ev.kind) == sub.trigger)
                {
                    for _ in 0..sub.count {
                        let n = c.born;
                        c.born += 1;
                        c.slots[(n % cmax) as usize] = spawn_child(
                            ce,
                            cseed,
                            n as u32,
                            ev.position,
                            ev.velocity * sub.inherit_velocity,
                            pscale,
                            step_emission,
                        );
                    }
                }
            }
            // A replayed past fires its sub-emitters but reports nothing.
            if let Some(out) = events.as_deref_mut()
                && !step.replay
            {
                out.extend_from_slice(&fired);
            }
            self.time = step.time;
        }
        self.last_tick = Some(sys.tick);
        self.prev_transform = Some(sys.transform);
        let stepped = steps.len() as u32;
        self.steps = steps;
        stepped
    }

    pub fn alive(&self) -> usize {
        self.slots.iter().filter(|p| p.alive()).count()
    }
}

/// What a particle looks like at its age: (width and height, colour,
/// rotation, frame of `frames`: the sheet's, or an array emitter's layers).
pub fn appearance(
    e: &ParticleEmitter,
    p: &ParticleState,
    frames: u32,
) -> ([f32; 2], [f32; 4], f32, u32) {
    let frames = frames.max(1);
    let t = (p.pos_age[3] / p.vel_life[3].max(1e-6)).clamp(0.0, 1.0);
    let width = p.misc[0] * e.size_over_life.eval(t);
    let size = [
        width,
        e.height_over_life
            .as_ref()
            .map_or(width, |h| p.misc[0] * h.eval(t)),
    ];
    let mut c = e.color_over_life.eval(t);
    if let Some(other) = &e.random_color_over_life {
        let o = other.eval(t);
        let u = color_share(p.misc[3]);
        c = std::array::from_fn(|i| c[i] + (o[i] - c[i]) * u);
    }
    let color = [
        c[0] * e.color[0],
        c[1] * e.color[1],
        c[2] * e.color[2],
        c[3] * e.color[3],
    ];
    let rotation = particle_rotation(e, p, t);
    let frame = match e.sheet.mode {
        SheetMode::Off => 0,
        SheetMode::OverLife { cycles } => {
            let total = (cycles.max(0.0) * frames as f32).max(1.0);
            let played = (t * cycles.max(0.0) * frames as f32).clamp(0.0, (total - 1e-4).max(0.0));
            (played as u32) % frames
        }
        SheetMode::Fps(fps) => (p.pos_age[3] * fps.max(0.0)) as u32 % frames,
        SheetMode::Random => ((p.misc[3] * frames as f32) as u32).min(frames - 1),
    };
    (size, color, rotation, frame)
}

/// Where a particle's colour sits between its emitter's two colour curves,
/// 0 to 1, from its random value `r` (`color_share` in
/// particle_common.wgsl): another draw of it than its frame's and its
/// tumble's.
fn color_share(r: f32) -> f32 {
    (r * 61.0).fract()
}

/// A particle's rotation at life `t`: its start plus its angular velocity
/// times its age, or with [`ParticleEmitter::spin_over_life`] times the
/// curve's integral over its life (`particle_rotation` in
/// particle_common.wgsl).
pub fn particle_rotation(e: &ParticleEmitter, p: &ParticleState, t: f32) -> f32 {
    match &e.spin_over_life {
        None => p.misc[1] + p.misc[2] * p.pos_age[3],
        Some(c) => p.misc[1] + p.misc[2] * p.vel_life[3] * c.integral(t),
    }
}

/// The frames an array emitter's particles go through: `sheet.frames` of
/// the array's `layers` (0: every layer).
pub fn array_frames(sheet: &SpriteSheet, layers: u32) -> u32 {
    match sheet.frames {
        0 => layers,
        n => n.min(layers),
    }
    .max(1)
}

pub fn sheet_frames(sheet: &SpriteSheet) -> u32 {
    let all = sheet.columns.max(1) * sheet.rows.max(1);
    if sheet.frames == 0 {
        all
    } else {
        sheet.frames.min(all)
    }
}
