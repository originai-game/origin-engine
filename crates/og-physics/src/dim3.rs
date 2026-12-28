//! The 3D profile (rapier3d): conversions and shapes. The step and the
//! queries are `rigid/sim.rs`, shared with the 2D profile.

use crate::schema::*;
use crate::{ShapeKey, Shared};
use og_core::glam::{Quat, Vec3};
use og_core::{Error, ErrorKind, Result};
use rapier3d::control::PidController;
use rapier3d::parry;
use rapier3d::parry::partitioning::{Bvh, BvhBuildStrategy};
use rapier3d::parry::query::{Contact, ShapeCastOptions, contact};
use rapier3d::prelude as rp;
use std::collections::BTreeMap;

pub(crate) const PROFILE_NAME: &str = "3D";

fn feature(f: parry::shape::FeatureId) -> (u32, u32) {
    use parry::shape::FeatureId::*;
    match f {
        Unknown => (0, 0),
        Vertex(i) => (1, i),
        Edge(i) => (2, i),
        Face(i) => (3, i),
    }
}

impl crate::PhysicsSystem {
    /// Bound the actual solid pieces separately, so a gap under a branch or
    /// between two instances stays open when building a navigation floor.
    pub fn collider_bounds(&self, c: &Collider, frame: Transform) -> Result<Vec<(Vec3, Vec3)>> {
        if !c.enabled || c.sensor {
            return Ok(Vec::new());
        }
        let shape = sim::shape(c, frame.scale, &mut crate::lock(&self.shared))?;
        // An instance set with no remaining copies of this kind uses an empty polyline.
        if c.instances != 0 && shape.as_compound().is_none() {
            return Ok(Vec::new());
        }
        let at = pose(frame.position, frame.quaternion) * sim::local_pose(c, frame.scale);
        let bounds = |s: &rp::SharedShape, p: rp::Pose| {
            let aabb = s.compute_aabb(&p);
            (unv(aabb.mins), unv(aabb.maxs))
        };
        Ok(if let Some(compound) = shape.as_compound() {
            compound
                .shapes()
                .iter()
                .map(|(p, s)| bounds(s, at * *p))
                .collect()
        } else {
            vec![bounds(&shape, at)]
        })
    }
}

#[path = "water/geometry3.rs"]
pub(crate) mod water_geometry;

/// Drops what the profile does not simulate (nothing, in 3D).
pub(crate) fn flat(x: Vec3) -> Vec3 {
    x
}

pub(crate) fn v(x: Vec3) -> rp::Vector {
    rp::Vector::new(x.x, x.y, x.z)
}

pub(crate) fn unv(x: rp::Vector) -> Vec3 {
    Vec3::new(x.x, x.y, x.z)
}

/// The friction impulse on collider 1 of contact points the solver took
/// together, `_normal` pointing out of it. rapier keeps it for the solver's
/// last iteration only: the step's is as much more as the normal one's.
pub(crate) fn friction<'a>(
    _normal: Vec3,
    points: impl Iterator<Item = &'a rp::ContactData> + Clone,
) -> Vec3 {
    let sum = |of: fn(&rp::ContactData) -> f32| points.clone().map(of).sum::<f32>();
    let (step, last) = (sum(|p| p.impulse), sum(|p| p.warmstart_impulse));
    if last <= 0.0 {
        return Vec3::ZERO;
    }
    // One friction for all the points, which each hold it; a multibody's
    // points have their own.
    let shared = points
        .clone()
        .all(|p| p.tangent_impulse.iter().all(|&t| t == 0.0));
    let held = points.map(|p| unv(p.warmstart_tangent_world));
    let of_last: Vec3 = held.take(if shared { 1 } else { usize::MAX }).sum();
    of_last * (step / last)
}

pub(crate) fn pose(position: Vec3, q: Quat) -> rp::Pose {
    let q = crate::unit(q);
    rp::Pose::from_parts(v(position), rp::Rotation::from_xyzw(q.x, q.y, q.z, q.w))
}

/// The transform a pose writes back.
pub(crate) fn unpose(pose: &rp::Pose, _before: Vec3) -> (Vec3, Quat) {
    let r = pose.rotation;
    (unv(pose.translation), Quat::from_xyzw(r.x, r.y, r.z, r.w))
}

pub(crate) fn angvel(a: Vec3) -> rp::AngVector {
    v(a)
}

pub(crate) fn unangvel(a: rp::AngVector) -> Vec3 {
    unv(a)
}

pub(crate) fn cache(shared: &mut Shared) -> &mut BTreeMap<ShapeKey, rp::SharedShape> {
    &mut shared.shapes3
}

/// A primitive shape, or `None` for the mesh shapes.
pub(crate) fn primitive(c: &Collider, s: Vec3) -> Result<Option<rp::SharedShape>> {
    let r = c.round_radius.max(0.0);
    Ok(Some(match c.shape {
        SHAPE_BOX => {
            let h = c.size * s * 0.5;
            if r > 0.0 {
                rp::SharedShape::round_cuboid(h.x, h.y, h.z, r)
            } else {
                rp::SharedShape::cuboid(h.x, h.y, h.z)
            }
        }
        SHAPE_SPHERE => rp::SharedShape::ball(c.radius * s.max_element()),
        SHAPE_CAPSULE => rp::SharedShape::capsule_y(c.height * 0.5 * s.y, c.radius * s.x.max(s.z)),
        SHAPE_CYLINDER => {
            let (hh, rad) = (c.height * 0.5 * s.y, c.radius * s.x.max(s.z));
            if r > 0.0 {
                rp::SharedShape::round_cylinder(hh, rad, r)
            } else {
                rp::SharedShape::cylinder(hh, rad)
            }
        }
        SHAPE_CONE => {
            let (hh, rad) = (c.height * 0.5 * s.y, c.radius * s.x.max(s.z));
            if r > 0.0 {
                rp::SharedShape::round_cone(hh, rad, r)
            } else {
                rp::SharedShape::cone(hh, rad)
            }
        }
        SHAPE_DIAMOND | SHAPE_HEXAGON => {
            let h = c.size * s * 0.5;
            let points: Vec<rp::Vector> = polygon(c.shape, h.x, h.y)
                .into_iter()
                .flat_map(|[x, y]| [rp::Vector::new(x, y, -h.z), rp::Vector::new(x, y, h.z)])
                .collect();
            let built = if r > 0.0 {
                rp::SharedShape::round_convex_hull(&points, r)
            } else {
                rp::SharedShape::convex_hull(&points)
            };
            built.ok_or_else(|| {
                Error::new(
                    ErrorKind::Invalid,
                    format!(
                        "og.Collider.shape {} needs size.x, size.y and size.z above 0, got {}",
                        c.shape, c.size
                    ),
                )
            })?
        }
        SHAPE_CONVEX | SHAPE_TRIMESH | SHAPE_HEIGHTFIELD | SHAPE_POLYLINE | SHAPE_CAPSULES => {
            return Ok(None);
        }
        SHAPE_VOXELS => return Err(voxels::misplaced()),
        other => {
            return Err(Error::new(
                ErrorKind::Invalid,
                format!(
                    "og.Collider.shape {other} is not a shape (0 box, 1 sphere, 2 capsule, 3 cylinder, 4 convex, 5 trimesh, 6 height field, 7 diamond, 8 hexagon, 9 cone, 10 polyline, 11 capsules, 12 voxels)"
                ),
            ));
        }
    }))
}

/// A height field's shape, scaled: parry's heights by row (z) and column
/// (x), using the same adaptive diagonal as og-render; a hole's cell removed.
pub(crate) fn from_heightfield(f: &crate::HeightfieldDesc, s: Vec3) -> Result<rp::SharedShape> {
    let all = ([0, f.columns - 1], [0, f.rows - 1]);
    Ok(field_rect(f, s, all))
}

/// Chunk `k` of a height field ([`crate::FIELD_CHUNK`]), scaled: the
/// field's heights, diagonals and holes over the chunk's cells, centred on
/// the chunk ([`crate::chunk_offset`] places it).
pub(crate) fn field_chunk(f: &crate::HeightfieldDesc, s: Vec3, k: u32) -> rp::SharedShape {
    field_rect(f, s, crate::chunk_samples(f, k))
}

pub(crate) fn chunk_cache(shared: &mut Shared) -> &mut BTreeMap<ShapeKey, rp::SharedShape> {
    &mut shared.chunks3
}

/// The height field over columns `c0..=c1` and rows `r0..=r1` of `f`.
fn field_rect(
    f: &crate::HeightfieldDesc,
    s: Vec3,
    ([c0, c1], [r0, r1]): ([u32; 2], [u32; 2]),
) -> rp::SharedShape {
    use rapier3d::parry::shape::{HeightField, HeightFieldCellStatus, HeightFieldFlags};
    use rapier3d::parry::utils::Array2;
    let cols = f.columns as usize;
    let (c0, c1, r0, r1) = (c0 as usize, c1 as usize, r0 as usize, r1 as usize);
    let (nr, nc) = (r1 - r0 + 1, c1 - c0 + 1);
    let h = &f.heights;
    // Column-major: element (row, column) at row + column · rows.
    let mut data = vec![0.0; nr * nc];
    for r in 0..nr {
        for c in 0..nc {
            data[r + c * nr] = h[(r0 + r) * cols + c0 + c];
        }
    }
    let extent = if (nc, nr) == (cols, f.rows as usize) {
        f.size
    } else {
        crate::field_cell(f) * og_core::glam::Vec2::new((nc - 1) as f32, (nr - 1) as f32)
    };
    // What slides over it meets no edge its cells share.
    let mut field = HeightField::with_flags(
        Array2::new(nr, nc, data),
        rp::Vector::new(extent.x * s.x, s.y, extent.y * s.z),
        HeightFieldFlags::FIX_INTERNAL_EDGES,
    );
    for r in r0..r1 {
        for c in c0..c1 {
            let hole = f
                .holes
                .as_ref()
                .is_some_and(|holes| holes[r * (cols - 1) + c] != 0);
            let mut status = HeightFieldCellStatus::empty();
            if og_core::math::heightfield_zigzag(
                h[r * cols + c],
                h[r * cols + c + 1],
                h[(r + 1) * cols + c],
                h[(r + 1) * cols + c + 1],
            ) {
                status |= HeightFieldCellStatus::ZIGZAG_SUBDIVISION;
            }
            if hole {
                status |= HeightFieldCellStatus::CELL_REMOVED;
            }
            field.set_cell_status(r - r0, c - c0, status);
        }
    }
    rp::SharedShape::new(field)
}

/// Where a ray (in the height field's frame) first meets the field within
/// `max`: every cell whose rectangle, grown by a hair, the ray passes over
/// is tested, each triangle with a hair of slack at its edges, so a ray
/// through a sample point or along an edge the triangles share hits one
/// of them (parry's walk picks one cell by rounding and tests it exactly).
pub(crate) fn field_ray(
    f: &rp::HeightField,
    ray: &rp::Ray,
    max: f32,
) -> Option<rp::RayIntersection> {
    // A cell's share of slack round its rectangle, and a triangle's round
    // its edges (barycentric).
    const CELL: f32 = 1e-3;
    const EDGE: f32 = 1e-4;
    let (t0, t1) = f.root_aabb().clip_ray_parameters(ray)?;
    let t1 = t1.min(max);
    if t0 > t1 {
        return None;
    }
    let (w, h) = (f.cell_width(), f.cell_height());
    let (x0, z0) = (f.x_at(0), f.z_at(0));
    let grid = |t: f32| {
        let p = ray.point_at(t);
        ((p.x - x0) / w, (p.z - z0) / h)
    };
    let ((ax, az), (bx, bz)) = (grid(t0), grid(t1));
    let cells = |lo: f32, hi: f32, n: usize| {
        let at = |g: f32| (g.floor().max(0.0) as usize).min(n - 1);
        at(lo - CELL)..=at(hi + CELL)
    };
    let mut columns: Vec<usize> = cells(ax.min(bx), ax.max(bx), f.ncols()).collect();
    if bx < ax {
        columns.reverse();
    }
    let mut best: Option<rp::RayIntersection> = None;
    for j in columns {
        // The path's rows over column j, grown by the slack.
        let (lo, hi) = if (bx - ax).abs() <= f32::EPSILON {
            (az.min(bz), az.max(bz))
        } else {
            let s = |x: f32| ((x - ax) / (bx - ax)).clamp(0.0, 1.0);
            let (za, zb) = (
                az + (bz - az) * s(j as f32 - CELL),
                az + (bz - az) * s(j as f32 + 1.0 + CELL),
            );
            (za.min(zb), za.max(zb))
        };
        let mut rows: Vec<usize> = cells(lo, hi, f.nrows()).collect();
        if bz < az {
            rows.reverse();
        }
        for i in rows {
            let (l, r) = f.triangles_at(i, j);
            for tri in [l, r].into_iter().flatten() {
                // Not t1: a level field's box is as thin as its plane, and
                // the triangle's own rounding may lie past it.
                let limit = best.map_or(max, |b| b.time_of_impact);
                if let Some(hit) = triangle_ray(&tri, ray, limit, EDGE) {
                    best = Some(hit);
                }
            }
        }
        // A later column's triangles lie past this one's far edge.
        if let Some(b) = best
            && ray.dir.x != 0.0
        {
            let edge = if bx < ax {
                j as f32 + CELL
            } else {
                j as f32 + 1.0 - CELL
            };
            if b.time_of_impact <= (x0 + edge * w - ray.origin.x) / ray.dir.x {
                break;
            }
        }
    }
    best
}

/// Where `ray` meets `t` within `limit`, its barycentric coordinates let
/// `slack` past the edges; the normal faces the ray.
fn triangle_ray(
    t: &rp::Triangle,
    ray: &rp::Ray,
    limit: f32,
    slack: f32,
) -> Option<rp::RayIntersection> {
    let (e1, e2) = (t.b - t.a, t.c - t.a);
    let p = ray.dir.cross(e2);
    let det = e1.dot(p);
    if det == 0.0 {
        return None;
    }
    let inv = 1.0 / det;
    let s = ray.origin - t.a;
    let u = s.dot(p) * inv;
    let q = s.cross(e1);
    let v = ray.dir.dot(q) * inv;
    if u < -slack || v < -slack || u + v > 1.0 + slack {
        return None;
    }
    let toi = e2.dot(q) * inv;
    if !(0.0..=limit).contains(&toi) {
        return None;
    }
    let n = e1.cross(e2).normalize();
    let n = if n.dot(ray.dir) > 0.0 { -n } else { n };
    Some(rp::RayIntersection::new(toi, n, rp::FeatureId::Face(0)))
}

/// The terrain's cliff stamps (triangles in the field's local space), scaled,
/// as a pure triangle mesh; `None` when the field carries no stamps.
pub(crate) fn field_stamps(f: &crate::HeightfieldDesc, s: Vec3) -> Result<Option<rp::SharedShape>> {
    if f.stamps.is_empty() {
        return Ok(None);
    }
    let mut mesh = crate::MeshDesc {
        positions: Vec::with_capacity(f.stamps.len() * 3),
        indices: Vec::with_capacity(f.stamps.len()),
    };
    for t in f.stamps.iter() {
        let first = mesh.positions.len() as u32;
        mesh.positions.extend_from_slice(t);
        mesh.indices.push([first, first + 1, first + 2]);
    }
    trimesh(&mesh, s).map(Some)
}

/// A shape built from a registered mesh, scaled.
pub(crate) fn from_polyline(line: &crate::PolylineDesc, s: Vec3) -> rp::SharedShape {
    rp::SharedShape::polyline(
        line.positions.iter().map(|p| v(*p * s)).collect(),
        Some(line.segments.clone()),
    )
}

pub(crate) fn from_mesh(
    shape: u32,
    mesh: &crate::MeshDesc,
    s: Vec3,
    round_radius: f32,
) -> Result<rp::SharedShape> {
    let r = round_radius.max(0.0);
    match shape {
        SHAPE_CONVEX => {
            let points: Vec<rp::Vector> = mesh.positions.iter().map(|p| v(*p * s)).collect();
            let built = if r > 0.0 {
                rp::SharedShape::round_convex_hull(&points, r)
            } else {
                rp::SharedShape::convex_hull(&points)
            };
            built.ok_or_else(|| {
                Error::new(
                    ErrorKind::Invalid,
                    "the mesh's convex hull is degenerate (flat or a single point)",
                )
            })
        }
        SHAPE_POLYLINE => {
            if mesh.positions.len() < 2 {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    "a polyline collider needs at least 2 vertices",
                ));
            }
            let points: Vec<rp::Vector> = mesh.positions.iter().map(|p| v(*p * s)).collect();
            let segs = crate::polyline_segments(mesh);
            if segs.as_ref().is_some_and(|s| s.is_empty()) {
                return Err(Error::new(
                    ErrorKind::Invalid,
                    "a polyline collider has no non-degenerate segments",
                ));
            }
            Ok(rp::SharedShape::polyline(points, segs))
        }
        _ => trimesh(mesh, s),
    }
}

pub(crate) fn gyroscopic_builder(b: rp::RigidBodyBuilder, enabled: bool) -> rp::RigidBodyBuilder {
    b.gyroscopic_forces_enabled(enabled)
}

pub(crate) fn set_gyroscopic(rb: &mut rp::RigidBody, enabled: bool) {
    rb.enable_gyroscopic_forces(enabled);
}

pub(crate) fn generic_lock_axes(lock: u32) -> rp::JointAxesMask {
    let mut m = rp::JointAxesMask::empty();
    if lock & LOCK_TRANSLATION_X != 0 {
        m |= rp::JointAxesMask::LIN_X;
    }
    if lock & LOCK_TRANSLATION_Y != 0 {
        m |= rp::JointAxesMask::LIN_Y;
    }
    if lock & LOCK_TRANSLATION_Z != 0 {
        m |= rp::JointAxesMask::LIN_Z;
    }
    if lock & LOCK_ROTATION_X != 0 {
        m |= rp::JointAxesMask::ANG_X;
    }
    if lock & LOCK_ROTATION_Y != 0 {
        m |= rp::JointAxesMask::ANG_Y;
    }
    if lock & LOCK_ROTATION_Z != 0 {
        m |= rp::JointAxesMask::ANG_Z;
    }
    m
}

pub(crate) fn generic_free_axes(lock: u32) -> Vec<rp::JointAxis> {
    let mut axes = Vec::with_capacity(6);
    if lock & LOCK_TRANSLATION_X == 0 {
        axes.push(rp::JointAxis::LinX);
    }
    if lock & LOCK_TRANSLATION_Y == 0 {
        axes.push(rp::JointAxis::LinY);
    }
    if lock & LOCK_TRANSLATION_Z == 0 {
        axes.push(rp::JointAxis::LinZ);
    }
    if lock & LOCK_ROTATION_X == 0 {
        axes.push(rp::JointAxis::AngX);
    }
    if lock & LOCK_ROTATION_Y == 0 {
        axes.push(rp::JointAxis::AngY);
    }
    if lock & LOCK_ROTATION_Z == 0 {
        axes.push(rp::JointAxis::AngZ);
    }
    axes
}

/// Whether `axis` turns, and which of x, y and z it is.
pub(crate) fn axis_of(axis: rp::JointAxis) -> (bool, usize) {
    let i = axis as usize;
    (i >= DIM, i % DIM)
}

pub(crate) fn ball_motor_axes() -> &'static [rp::JointAxis] {
    &[
        rp::JointAxis::AngX,
        rp::JointAxis::AngY,
        rp::JointAxis::AngZ,
    ]
}

pub(crate) fn set_ball_limits(data: &mut rp::GenericJoint, min: f32, max: f32) {
    let swing = max.abs().max(min.abs());
    // joint_frame aligns local +X with j.axis: AngX is twist, AngY/AngZ are swing cone.
    data.set_limits(rp::JointAxis::AngX, [min, max]);
    data.set_limits(rp::JointAxis::AngY, [-swing, swing]);
    data.set_limits(rp::JointAxis::AngZ, [-swing, swing]);
}

pub(crate) fn principal_inertia(rb: &rp::RigidBody) -> Vec3 {
    let inv = rb.mass_properties().local_mprops.inv_principal_inertia;
    let to_i = |x: f32| if x > 1e-20 { 1.0 / x } else { 0.0 };
    Vec3::new(to_i(inv.x), to_i(inv.y), to_i(inv.z))
}

pub(crate) use og_physics_data::trimesh::{trimesh, unbake};

/// Reuse a cooked BVH when its asset hash matches, transforming its bounds
/// and vertices without rerunning construction at a different scale.
pub(crate) fn baked(shared: &Shared, c: &Collider, s: Vec3) -> Option<rp::SharedShape> {
    if c.shape == SHAPE_CAPSULES {
        let asset = shared.baked3.get(&c.mesh)?;
        let chain = asset.capsules()?;
        if s == Vec3::ONE {
            return Some(asset.shape.clone());
        }
        let mut parts = Vec::with_capacity(chain.shapes().len());
        for (_, part) in chain.shapes() {
            let cap = part.as_capsule()?;
            parts.push((
                rp::Pose::IDENTITY,
                rp::SharedShape::capsule(
                    cap.segment.a * v(s),
                    cap.segment.b * v(s),
                    cap.radius * s.abs().max_element(),
                ),
            ));
        }
        return Some(rp::SharedShape::compound(parts));
    }
    if ![SHAPE_TRIMESH, SHAPE_CONVEX].contains(&c.shape) || c.round_radius > 0.0 {
        return None;
    }
    let baked = shared.baked3.get(&c.mesh)?;
    if shared.mesh_hashes.get(&c.mesh) != Some(&baked.hash)
        || baked.convex != (c.shape == SHAPE_CONVEX)
    {
        return None;
    }
    let shape = &baked.shape;
    if s == Vec3::ONE {
        return Some(shape.clone());
    }
    if let Some(tri) = shape.as_trimesh() {
        let mut tri = tri.clone().scaled(v(s));
        if s.x * s.y * s.z < 0.0 {
            tri.reverse();
        }
        Some(rp::SharedShape::new(tri))
    } else {
        shape.scale_dyn(v(s), 0).map(|s| rp::SharedShape(s.into()))
    }
}

/// The profile's dimensions.
pub(crate) const DIM: usize = 3;

/// Whether a point's projection on `c` can only say "inside" when it lies
/// on the surface: a triangle mesh without oriented pseudo-normals (parry's
/// triangle reports inside only for a point it projects onto itself). A
/// point farther than `radius` from such a shape is never pushed, so its
/// projection may stop at `radius` ([`crate::ext`]'s `Near`).
pub(crate) fn surface_only(shape: &dyn rp::Shape, _pose: &rp::Pose) -> bool {
    shape
        .as_trimesh()
        .is_some_and(|m| m.pseudo_normals_if_oriented().is_none())
}

/// For a height-field shape at `pose` with `p` over it: the point of its
/// surface straight above or below `p` (along the field's up) and the surface's
/// unit normal there, pointing out of the ground. `None` for other shapes
/// and off the field's edges. Parry projects a point onto the nearest
/// triangle and never says it is inside, so a point that fell below the
/// surface would be pushed further down; this tells which side it is on.
pub(crate) fn heightfield_surface(
    shape: &dyn rp::Shape,
    pose: &rp::Pose,
    p: Vec3,
) -> Option<(Vec3, Vec3)> {
    let field = shape.as_heightfield()?;
    let local = pose.inverse_transform_point(v(p));
    let (i, j) = field.cell_at_point(local)?;
    let (first, second) = field.triangles_at(i, j);
    // The triangle under `local` in xz (or the nearer one, at an edge).
    let mut best: Option<(f32, rp::Vector, rp::Vector)> = None;
    for t in [first, second].into_iter().flatten() {
        let n = (t.b - t.a).cross(t.c - t.a);
        if n.y.abs() <= 1e-12 {
            continue;
        }
        let n = if n.y < 0.0 { -n } else { n };
        let (e1x, e1z) = (t.b.x - t.a.x, t.b.z - t.a.z);
        let (e2x, e2z) = (t.c.x - t.a.x, t.c.z - t.a.z);
        let det = e1x * e2z - e2x * e1z;
        if det.abs() <= 1e-12 {
            continue;
        }
        let (px, pz) = (local.x - t.a.x, local.z - t.a.z);
        let u = (px * e2z - e2x * pz) / det;
        let w = (e1x * pz - px * e1z) / det;
        let outside = (-u).max(-w).max(u + w - 1.0).max(0.0);
        if best.is_none_or(|(o, ..)| outside < o) {
            let y = t.a.y - (n.x * px + n.z * pz) / n.y;
            best = Some((
                outside,
                rp::Vector::new(local.x, y, local.z),
                n / n.length(),
            ));
        }
    }
    let (_, q, up) = best?;
    Some((unv(pose.transform_point(q)), unv(pose.rotation * up)))
}

/// The rotation of a joint's frame whose x is `axis` (the hinge or slide axis).
pub(crate) fn joint_frame(axis: Vec3) -> rp::Rotation {
    let q = crate::arc(Vec3::X, axis.normalize_or(Vec3::X));
    rp::Rotation::from_xyzw(q.x, q.y, q.z, q.w)
}

/// A rotation as the profile's: here the quaternion itself, as it is (a
/// capsule's frame from `arc`, already unit: renormalising it would move
/// its last bits, and the E5 ragdolls with them).
pub(crate) fn rot(q: Quat) -> rp::Rotation {
    rp::Rotation::from_xyzw(q.x, q.y, q.z, q.w)
}

/// A ragdoll bone's joint to its parent: a ball joint (contacts off) with
/// `limit` of swing about x and z and half that of twist about y.
pub(crate) fn ragdoll_joint(
    frame1: rp::Pose,
    frame2: rp::Pose,
    bone: &crate::RagdollBone,
    limit: f32,
) -> rp::GenericJoint {
    let axes = if bone.joint_kind == 1 {
        rp::JointAxesMask::LOCKED_REVOLUTE_AXES
    } else {
        rp::JointAxesMask::LOCKED_SPHERICAL_AXES
    };
    let mut j = rp::GenericJointBuilder::new(axes)
        .local_frame1(frame1)
        .local_frame2(frame2)
        .contacts_enabled(false)
        .build();
    let swing = if bone.swing > 0.0 { bone.swing } else { limit };
    if bone.joint_kind == 0 && swing > 0.0 {
        j.coupled_axes = rp::JointAxesMask::ANG_Y | rp::JointAxesMask::ANG_Z;
        j.set_limits(rp::JointAxis::AngY, [0.0, swing]);
    }
    if bone.twist_min != 0.0 || bone.twist_max != 0.0 {
        j.set_limits(rp::JointAxis::AngX, [bone.twist_min, bone.twist_max]);
    } else if limit > 0.0 {
        j.set_limits(rp::JointAxis::AngX, [-limit, limit]);
    }
    j
}

pub(crate) fn ragdoll_shape(kind: u32, length: f32, radius: f32) -> rp::SharedShape {
    match kind {
        1 => rp::SharedShape::cuboid(radius, length * 0.5, radius),
        2 => rp::SharedShape::ball(radius),
        _ => rp::SharedShape::capsule_y((length * 0.5 - radius).max(0.0), radius),
    }
}

pub(crate) fn ragdoll_angvel(rb: &mut rp::RigidBody, angular: Vec3) {
    rb.set_angvel(v(angular), true);
}

pub(crate) fn ragdoll_motor(j: &mut rp::GenericJoint, target: rp::Pose, k: f32, d: f32) {
    let (_, q) = unpose(&target, Vec3::ZERO);
    let q = if q.w < 0.0 { -q } else { q };
    j.motor_axes = rp::JointAxesMask::empty();
    for (axis, component) in [
        (rp::JointAxis::AngX, q.x),
        (rp::JointAxis::AngY, q.y),
        (rp::JointAxis::AngZ, q.z),
    ] {
        if !j.locked_axes.contains(axis.into()) && (k > 0.0 || d > 0.0) {
            // Match Rapier's independent angular-coordinate error, not Euler
            // angles. Force-based PD uses the actual inertia about the joint,
            // including COM offset, rather than the body's bare rotational inertia.
            let component = component.clamp(-1.0, 1.0);
            let angle = 2.0
                * og_core::math::atan2(component, (1.0 - component * component).max(0.0).sqrt());
            j.set_motor_model(axis, rp::MotorModel::ForceBased);
            j.set_motor_position(axis, angle, k.max(0.0), d.max(0.0));
        }
    }
}

/// The axes a ball joint locks.
/// The impulse a joint's solver put on its body (rapier's body 2) in its
/// last solver substep, as a linear and an angular impulse magnitude at the
/// joint anchor: its locked axes, limits and motors summed per axis.
pub(crate) fn joint_load(j: &rp::ImpulseJoint, bodies: &rp::RigidBodySet) -> (f32, f32) {
    let axis = |i: usize| j.impulses[i] + j.data.limits[i].impulse + j.data.motors[i].impulse;
    let linear = if j.data.coupled_axes.contains(rp::JointAxesMask::LIN_AXES) {
        // Springs and ropes couple linear axes into LinX along the anchor-to-anchor line.
        axis(0).abs()
    } else {
        Vec3::new(axis(0), axis(1), axis(2)).length()
    };
    let angular = Vec3::new(axis(3), axis(4), axis(5)).length();
    let _ = bodies;
    (linear, angular)
}

pub(crate) fn ball_axes() -> rp::JointAxesMask {
    rp::JointAxesMask::LOCKED_SPHERICAL_AXES
}

/// A hinge's angle: the rotation of frame `f2` about frame `f1`'s x.
pub(crate) fn hinge_angle(f1: &rp::Pose, f2: &rp::Pose) -> f32 {
    let r = f1.rotation.inverse() * f2.rotation;
    let (x, w) = if r.w < 0.0 { (-r.x, -r.w) } else { (r.x, r.w) };
    2.0 * og_core::math::atan2(x, w)
}

/// How far frame `f2` is turned about each of `f1`'s axes, as the solver's
/// limits measure it.
pub(crate) fn joint_angles(f1: &rp::Pose, f2: &rp::Pose) -> Vec3 {
    let r = f1.rotation.inverse() * f2.rotation;
    let r = if r.w < 0.0 { -r } else { r };
    Vec3::new(r.x, r.y, r.z).map(|x| 2.0 * og_core::math::atan2(x, r.w))
}

/// The 2D platformer controller is 2D only.
#[allow(clippy::too_many_arguments)]
pub(crate) fn platformers(
    scene: &crate::gather::Scene,
    _settings: &Physics,
    _dt: f32,
    _shared: &crate::Shared,
    _sim: &mut Sim,
    _handles: &sim::Handles<'_>,
    _loads: &mut sim::Loads,
    _out: &mut crate::StepOut,
) -> Result<()> {
    if scene
        .bodies
        .iter()
        .any(|b| matches!(b.control, Some(crate::gather::Control::Platformer(_))))
    {
        return Err(Error::new(
            ErrorKind::Invalid,
            "og.PlatformerController requires the 2D physics profile",
        ));
    }
    Ok(())
}

pub(crate) fn ragdolls(
    scene: &crate::gather::Scene,
    dt: f32,
    sim: &mut Sim,
    handles: &sim::Handles<'_>,
    shared: &Shared,
    out: &mut crate::StepOut,
) -> Result<()> {
    ragdoll::ragdolls(
        scene,
        dt,
        sim,
        handles,
        &shared.rigs,
        &shared.ragdoll_targets,
        out,
    )
}

#[allow(clippy::duplicate_mod)]
#[path = "rigid/sim.rs"]
mod sim;

/// Where `c` stands its shape at each instance of its kind in `set`: its
/// position and rotation in the entity's frame (turned and moved by the
/// entity, whose scale is `scale`), and the scale the shape takes along its
/// own axes. For a host that meets the shapes outside the simulation.
pub fn instance_stands(
    c: &Collider,
    set: &[crate::InstancePose],
    scale: Vec3,
) -> Vec<(Vec3, Quat, Vec3)> {
    sim::stands(c, set, scale)
        .map(|(at, size)| {
            let (position, turn) = unpose(&at, Vec3::ZERO);
            (position, turn, size)
        })
        .collect()
}

/// Geometric description of a 3D Rapier collider shape for Seam X-12 `ColliderFact`.
pub(crate) fn shape_fact(shape: &dyn rp::Shape) -> crate::ColliderShapeFact {
    use crate::ColliderShapeFact;
    if let Some(c) = shape.as_cuboid() {
        return ColliderShapeFact::Box {
            half_extents: [c.half_extents.x, c.half_extents.y, c.half_extents.z],
        };
    }
    if let Some(rc) = shape.as_round_cuboid() {
        let r = rc.border_radius;
        return ColliderShapeFact::Box {
            half_extents: [
                rc.inner_shape.half_extents.x + r,
                rc.inner_shape.half_extents.y + r,
                rc.inner_shape.half_extents.z + r,
            ],
        };
    }
    if let Some(b) = shape.as_ball() {
        return ColliderShapeFact::Sphere { radius: b.radius };
    }
    if let Some(c) = shape.as_capsule() {
        return ColliderShapeFact::Capsule {
            half_height: c.half_height(),
            radius: c.radius,
        };
    }
    if let Some(c) = shape.as_cylinder() {
        return ColliderShapeFact::Cylinder {
            half_height: c.half_height,
            radius: c.radius,
        };
    }
    if let Some(rc) = shape.as_round_cylinder() {
        return ColliderShapeFact::Cylinder {
            half_height: rc.inner_shape.half_height + rc.border_radius,
            radius: rc.inner_shape.radius + rc.border_radius,
        };
    }
    if let Some(c) = shape.as_cone() {
        return ColliderShapeFact::Cone {
            half_height: c.half_height,
            radius: c.radius,
        };
    }
    if let Some(rc) = shape.as_round_cone() {
        return ColliderShapeFact::Cone {
            half_height: rc.inner_shape.half_height + rc.border_radius,
            radius: rc.inner_shape.radius + rc.border_radius,
        };
    }
    if let Some(p) = shape.as_convex_polyhedron() {
        return ColliderShapeFact::Hull {
            vertices: p.points().len() as u32,
        };
    }
    if let Some(p) = shape.as_round_convex_polyhedron() {
        return ColliderShapeFact::Hull {
            vertices: p.inner_shape.points().len() as u32,
        };
    }
    if let Some(m) = shape.as_trimesh() {
        return ColliderShapeFact::TriMesh {
            triangles: m.num_triangles() as u32,
        };
    }
    if let Some(l) = shape.as_polyline() {
        return ColliderShapeFact::Polyline {
            segments: l.indices().len() as u32,
        };
    }
    if let Some(hf) = shape.as_heightfield() {
        return ColliderShapeFact::Heightfield {
            rows: hf.nrows() as u32,
            cols: hf.ncols() as u32,
        };
    }
    if let Some(v) = shape.as_voxels() {
        return ColliderShapeFact::Voxels {
            cells: v.voxels().count() as u32,
        };
    }
    if let Some(c) = shape.as_compound() {
        return ColliderShapeFact::Compound {
            parts: c.shapes().len() as u32,
        };
    }
    ColliderShapeFact::Unknown {
        name: format!("{:?}", shape.shape_type()),
    }
}

#[allow(clippy::duplicate_mod)]
#[path = "rigid/debug_lines.rs"]
pub(crate) mod debug_lines;
pub(crate) use sim::{Sim, load, query_shape, save, step};

#[allow(clippy::duplicate_mod)]
#[path = "ext.rs"]
mod ext;

#[allow(clippy::duplicate_mod)]
#[path = "rigid/sweep.rs"]
mod sweep;

#[allow(clippy::duplicate_mod)]
#[path = "rigid/voxels.rs"]
mod voxels;

#[allow(clippy::duplicate_mod)]
#[path = "character/mover.rs"]
mod mover;

#[path = "rigid/soft_ground.rs"]
mod soft_ground;
pub(crate) use soft_ground::Feet;

#[path = "vehicle/vehicle3.rs"]
mod vehicle;
pub(crate) use vehicle::{
    VehicleState, axles, grounds as vehicle_grounds, readback as vehicle_readback, vehicles, wheels,
};

#[allow(clippy::duplicate_mod)]
#[path = "character/ragdoll.rs"]
mod ragdoll;
pub(crate) use ragdoll::{
    RagdollState, impulse as ragdoll_impulse, pose_of as ragdoll_pose, readout as ragdoll_readout,
};

#[cfg(test)]
mod tests {
    use super::*;
    use og_core::glam::Vec2;
    use std::sync::{Arc, Mutex};

    fn point_world<'a>(
        world: &'a rp::PhysicsWorld,
        forces: &'a og_env::force::Forces,
        air: &'a og_env::air::Air,
        reactions: &'a ext::Reactions,
    ) -> ext::PointWorld<'a> {
        ext::PointWorld {
            world,
            hooks: None,
            handles: None,
            forces,
            air,
            surfaces: &[],
            lines: &[],
            waters: &[],
            seconds: 0.0,
            reactions,
        }
    }

    /// A solid's part near a sweep has cut faces of its own. A shape that
    /// starts inside the solid leaves by a true one, as out of the whole.
    #[test]
    fn a_sweep_from_deep_inside_a_solid_leaves_by_a_true_face() {
        use parry::query::DefaultQueryDispatcher;
        let rock = rp::SharedShape::cuboid(20.0, 20.0, 20.0);
        let movers = [
            rp::SharedShape::ball(0.4),
            rp::SharedShape::capsule_y(0.6, 0.3),
        ];
        for from in [
            Vec3::ZERO,
            Vec3::new(0.0, 8.0, 0.0),
            Vec3::new(3.0, 8.0, -5.0),
            Vec3::new(-8.0, 1.0, 2.0),
            Vec3::new(2.0, 1.0, 17.7),
            Vec3::new(2.0, 19.0, 3.0),
        ] {
            for mover in &movers {
                // None runs along a face: rounding decides whether that hits.
                for dir in [
                    Vec3::new(0.36, -0.8, 0.48),
                    Vec3::new(-0.6, 0.64, 0.48),
                    Vec3::new(0.48, 0.6, -0.64),
                ] {
                    for stop_at_penetration in [false, true] {
                        let cast = |by: &dyn parry::query::QueryDispatcher| {
                            by.cast_shapes(
                                &pose(from, Quat::IDENTITY),
                                v(dir),
                                rock.as_ref(),
                                mover.as_ref(),
                                ShapeCastOptions {
                                    max_time_of_impact: 5.0,
                                    target_distance: 0.0,
                                    stop_at_penetration,
                                    compute_impact_geometry_on_penetration: true,
                                },
                            )
                            .unwrap()
                            .map(|hit| (hit.time_of_impact, unv(hit.normal1)))
                        };
                        let (part, whole) = (cast(&sweep::Sweeps), cast(&DefaultQueryDispatcher));
                        let same = match (part, whole) {
                            (Some((t, n)), Some((time, normal))) => {
                                t == time && (n - normal).length() < 1e-3
                            }
                            (None, None) => true,
                            _ => false,
                        };
                        assert!(same, "from {from} along {dir}: {part:?}, whole {whole:?}");
                    }
                }
            }
        }
    }

    #[test]
    fn near_manifold_projects_compound_subshapes_with_deterministic_normals() {
        let mut w = rp::PhysicsWorld::new();
        let tilt = og_core::math::quat_from_axis_angle(Vec3::Z, 0.5);
        let compound = rp::SharedShape::compound(vec![
            (
                pose(Vec3::ZERO, tilt),
                rp::SharedShape::cuboid(2.0, 0.5, 2.0),
            ),
            (
                pose(Vec3::new(0.0, -1.0, 0.0), Quat::IDENTITY),
                rp::SharedShape::cuboid(2.0, 0.5, 2.0),
            ),
        ]);
        w.colliders
            .insert(rp::ColliderBuilder::new(compound).user_data(42).build());
        w.detect_collisions(&(), &());

        let forces = og_env::force::Forces::default();
        let air = og_env::air::Air::default();
        let reactions = Mutex::new(Vec::new());
        let pw = point_world(&w, &forces, &air, &reactions);
        let near = ext::Near::new(&pw, 0);

        // Resting right on top of the tilted subshape (len == 0): must return
        // the tilted face normal, not the fallback Vec3::Y.
        let want_normal = (tilt * Vec3::Y).normalize();
        let resting = want_normal * 0.5;
        let contacts = near.manifold(resting, 0.2);
        assert_eq!(contacts.len(), 1);
        assert!(
            (contacts[0].normal - want_normal).length() < 1e-4,
            "expected tilted normal {want_normal}, got {}",
            contacts[0].normal
        );
        assert!((contacts[0].depth - 0.2).abs() < 1e-4);

        // Querying between both subshapes yields contacts in deterministic subshape index order.
        let mid = Vec3::new(0.0, -0.5, 0.0);
        let both = near.manifold(mid, 0.2);
        assert_eq!(both.len(), 2);
        assert!(
            (both[0].normal - (-want_normal)).length() < 1e-2,
            "first subshape contact should come first, got {}",
            both[0].normal
        );
        assert!(
            (both[1].normal - Vec3::Y).length() < 1e-4,
            "second subshape contact should come second, got {}",
            both[1].normal
        );
    }

    #[test]
    fn near_manifold_sloped_heightfield_and_cliff_stamp_normals() {
        // Sloped terrain y = 0.5 * x across x in [-5, 5], z in [-5, 5], with
        // a horizontal cliff overhang stamp at y = 2.0 over x in [-1, 1], z in [-1, 1].
        let cols = 3u32;
        let rows = 3u32;
        let mut heights = Vec::with_capacity((cols * rows) as usize);
        for _r in 0..rows {
            for c in 0..cols {
                let x = -5.0 + c as f32 * 5.0;
                heights.push(0.5 * x);
            }
        }
        let stamps: Arc<[[Vec3; 3]]> = Arc::from([
            // Top face of cliff overhang at y = 2.0 (normal +Y).
            [
                Vec3::new(-1.0, 2.0, -1.0),
                Vec3::new(-1.0, 2.0, 1.0),
                Vec3::new(1.0, 2.0, 1.0),
            ],
            [
                Vec3::new(-1.0, 2.0, -1.0),
                Vec3::new(1.0, 2.0, 1.0),
                Vec3::new(1.0, 2.0, -1.0),
            ],
            // Underside ceiling of cliff overhang at y = 1.4 (normal -Y).
            [
                Vec3::new(-1.0, 1.4, -1.0),
                Vec3::new(1.0, 1.4, 1.0),
                Vec3::new(-1.0, 1.4, 1.0),
            ],
            [
                Vec3::new(-1.0, 1.4, -1.0),
                Vec3::new(1.0, 1.4, -1.0),
                Vec3::new(1.0, 1.4, 1.0),
            ],
        ]);
        let desc = crate::HeightfieldDesc {
            columns: cols,
            rows,
            size: Vec2::new(10.0, 10.0),
            heights: heights.into(),
            holes: None,
            stamps,
        };
        let hf_shape = from_heightfield(&desc, Vec3::ONE).unwrap();
        let stamp_shape = field_stamps(&desc, Vec3::ONE).unwrap().unwrap();
        assert!(hf_shape.as_heightfield().is_some());
        assert!(stamp_shape.as_trimesh().is_some());

        let mut w = rp::PhysicsWorld::new();
        w.colliders
            .insert(rp::ColliderBuilder::new(hf_shape).user_data(7).build());
        w.colliders
            .insert(rp::ColliderBuilder::new(stamp_shape).user_data(7).build());
        w.detect_collisions(&(), &());

        let forces = og_env::force::Forces::default();
        let air = og_env::air::Air::default();
        let reactions = Mutex::new(Vec::new());
        let pw = point_world(&w, &forces, &air, &reactions);
        let near = ext::Near::new(&pw, 0);

        // Resting directly on the sloped heightfield at (2.0, 1.0, 0.0): len == 0
        // must prefer heightfield_surface normal (-0.5, 1, 0).normalize().
        let want_slope = Vec3::new(-0.5, 1.0, 0.0).normalize();
        let on_slope = near.manifold(Vec3::new(2.0, 1.0, 0.0), 0.15);
        assert_eq!(on_slope.len(), 1);
        assert!(
            (on_slope[0].normal - want_slope).length() < 1e-4,
            "expected slope normal {want_slope}, got {}",
            on_slope[0].normal
        );

        // Resting on top of the cliff stamp overhang: pushed upward.
        let on_top = near.manifold(Vec3::new(0.0, 2.0, 0.0), 0.2);
        assert_eq!(on_top.len(), 1);
        assert!(on_top[0].normal.y > 0.99, "got {}", on_top[0].normal);
        assert!((on_top[0].depth - 0.2).abs() < 1e-4);

        // Penetrated slightly inside the oriented +Y top face: pushed back out upward.
        let inside_top = near.manifold(Vec3::new(0.0, 1.95, 0.0), 0.2);
        assert_eq!(inside_top.len(), 1);
        assert!(
            inside_top[0].normal.y > 0.99,
            "got {}",
            inside_top[0].normal
        );
        assert!((inside_top[0].depth - 0.25).abs() < 1e-4);

        // Below the cliff stamp underside ceiling: pushed downward away from it.
        let below = near.manifold(Vec3::new(0.0, 1.35, 0.0), 0.2);
        assert_eq!(below.len(), 1);
        assert!(below[0].normal.y < -0.99, "got {}", below[0].normal);
        assert!((below[0].depth - 0.15).abs() < 1e-4);
    }
}
