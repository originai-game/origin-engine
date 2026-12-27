//! What a caller hands physics: the shapes it registers and the scene
//! queries' requests and answers.

use super::*;

/// A height field for [`SHAPE_HEIGHTFIELD`] colliders, registered under the
/// handle the colliders name ([`Collider::mesh`]): `columns` × `rows`
/// heights over a `size` rectangle centred on the collider, row-major from
/// -z to +z and -x to +x (og-render's `TerrainData`). Each cell is split
/// along the diagonal with the smaller corner height difference; ties keep
/// (-x, -z) to (+x, +z), as the renderer draws it.
#[derive(Clone, Debug, PartialEq)]
pub struct HeightfieldDesc {
    pub columns: u32,
    pub rows: u32,
    pub size: Vec2,
    pub heights: Arc<[f32]>,
    /// The cells cut out (a terrain's holes): `(columns - 1)` ×
    /// `(rows - 1)` bytes, row-major like the heights, non-zero removed;
    /// nothing collides with a removed cell. `None`: none.
    pub holes: Option<Arc<[u8]>>,
    /// The terrain's stamps (its cliff faces) as triangles in the field's
    /// own space (metres, centred on it, heights as `heights` are): they
    /// collide as part of the field, each in the chunk its centre lies
    /// over, where the field alone cannot hold a wall or a ledge.
    pub stamps: Arc<[[Vec3; 3]]>,
}

/// The shape of a shape cast or an overlap test: the shape fields of a
/// [`Collider`]. `Default` is a 1 m box.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeDesc {
    /// One of the `SHAPE_*` codes ([`SHAPE_BOX`], [`SHAPE_SPHERE`], ...).
    pub shape: u32,
    pub size: Vec3,
    pub radius: f32,
    pub height: f32,
    pub mesh: u64,
}

impl Default for ShapeDesc {
    fn default() -> Self {
        let c = Collider::default();
        ShapeDesc {
            shape: c.shape,
            size: c.size,
            radius: c.radius,
            height: c.height,
            mesh: c.mesh,
        }
    }
}

impl ShapeDesc {
    pub(crate) fn collider(&self) -> Collider {
        Collider {
            shape: self.shape,
            size: self.size,
            radius: self.radius,
            height: self.height,
            mesh: self.mesh,
            ..Collider::default()
        }
    }
}

/// `QueryFilter.kind_flags`: include dynamic bodies.
pub const QUERY_DYNAMIC: u32 = 1;
/// `QueryFilter.kind_flags`: include static/fixed bodies and static colliders.
pub const QUERY_FIXED: u32 = 2;
/// `QueryFilter.kind_flags`: include kinematic bodies and character controllers.
pub const QUERY_KINEMATIC: u32 = 4;

/// Which colliders a query considers. The zero value considers every solid
/// collider on every layer.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct QueryFilter {
    /// Layers to consider (a collider counts when its `layers` meet this); 0 means every layer.
    pub mask: u32,
    /// Also report sensors.
    pub include_sensors: bool,
    /// An entity to ignore (the caster itself, say).
    pub exclude: Option<Entity>,
    /// Body kinds to consider (`QUERY_DYNAMIC | QUERY_FIXED | QUERY_KINEMATIC`); 0 means all.
    pub kind_flags: u32,
}

/// A ray. `max_distance` 0 means unbounded.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastDesc {
    pub origin: Vec3,
    /// Need not be normalised; must not be zero.
    pub direction: Vec3,
    pub max_distance: f32,
    /// Whether a ray starting inside a solid collider hits immediately at distance 0 (true) or exits its surface (false).
    pub solid: bool,
    pub filter: QueryFilter,
}

impl Default for RaycastDesc {
    fn default() -> Self {
        RaycastDesc {
            origin: Vec3::ZERO,
            direction: Vec3::ZERO,
            max_distance: 0.0,
            solid: true,
            filter: QueryFilter::default(),
        }
    }
}

/// The nearest collider a ray meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct RaycastHit {
    /// Kind (unknown, vertex, edge, face) and shape-local index.
    pub feature: (u32, u32),
    pub entity: Entity,
    /// The body the collider belongs to: the entity itself, or for a
    /// compound child collider the ancestor body it is part of.
    pub body: Entity,
    /// Distance from the origin along the normalised direction.
    pub distance: f32,
    pub point: Vec3,
    /// The surface normal at `point` (z = 0 in 2D).
    pub normal: Vec3,
    /// Surface material tag of the hit collider.
    pub surface_tag: u32,
}

/// Every collider along a ray ([`PhysicsQuery::raycast_all`]): the ray, and
/// at most `max_hits` hits (0: [`MAX_RAYCAST_HITS`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RaycastAllDesc {
    pub ray: RaycastDesc,
    pub max_hits: u32,
}

/// The most hits [`PhysicsQuery::raycast_all`] returns.
pub const MAX_RAYCAST_HITS: u32 = 256;

/// The nearest point on a collider to a point ([`PhysicsQuery::project_point`]).
/// `max_distance` 0 means unbounded; `solid`: a point inside a collider is
/// its own projection (else it projects onto the surface).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ProjectPointDesc {
    pub point: Vec3,
    pub max_distance: f32,
    pub solid: bool,
    pub filter: QueryFilter,
}

impl Default for ProjectPointDesc {
    fn default() -> Self {
        ProjectPointDesc {
            point: Vec3::ZERO,
            max_distance: 0.0,
            solid: true,
            filter: QueryFilter::default(),
        }
    }
}

/// Where a point projects onto the nearest collider.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PointProjection {
    pub entity: Entity,
    pub body: Entity,
    /// The projected point, in world space.
    pub point: Vec3,
    /// Outward surface normal at `point` (always pointing out of the collider,
    /// whether the queried point is outside or inside); zero when the point is
    /// on the surface or a solid projection of a point inside.
    pub normal: Vec3,
    /// From the queried point to the projection.
    pub distance: f32,
    /// Whether the point is inside the collider.
    pub inside: bool,
    /// Surface material tag of the nearest collider.
    pub surface_tag: u32,
}

/// A rigid motion over the unit interval, about a local pivot.
#[derive(Clone, Copy, Debug, Default)]
pub struct MotionCastDesc {
    pub shape: ShapeDesc,
    pub position: Vec3,
    pub rotation: Quat,
    pub pivot: Vec3,
    pub linear: Vec3,
    pub angular: Vec3,
    pub filter: QueryFilter,
}

#[derive(Clone, Copy, Debug)]
pub struct MotionCastHit {
    pub entity: Entity,
    pub body: Entity,
    pub fraction: f32,
    pub point: Vec3,
    pub normal: Vec3,
    pub surface_tag: u32,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct PidDesc {
    pub position: Vec3,
    pub rotation: Quat,
    pub linear: Vec3,
    pub angular: Vec3,
    pub dt: f32,
    pub kp: f32,
    pub ki: f32,
    pub kd: f32,
    pub linear_integral: Vec3,
    pub angular_integral: Vec3,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PidCorrection {
    pub linear: Vec3,
    pub angular: Vec3,
    pub linear_integral: Vec3,
    pub angular_integral: Vec3,
}

/// A shape swept along a direction. `max_distance` 0 means unbounded.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeCastDesc {
    pub shape: ShapeDesc,
    pub position: Vec3,
    /// Zero is treated as no rotation.
    pub rotation: Quat,
    /// Need not be normalised; must not be zero.
    pub direction: Vec3,
    pub max_distance: f32,
    pub filter: QueryFilter,
}

/// Every collider a swept shape meets ([`PhysicsQuery::shape_cast_all`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ShapeCastAllDesc {
    pub cast: ShapeCastDesc,
    pub max_hits: u32,
}

/// A collider a swept shape meets.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ShapeCastHit {
    pub entity: Entity,
    /// The body the collider belongs to: its own entity, or for a compound
    /// child collider the ancestor body it is part of.
    pub body: Entity,
    /// How far the shape travelled before touching.
    pub distance: f32,
    /// The contact point on the hit collider, in world space.
    pub point: Vec3,
    /// The hit collider's surface normal there, in world space.
    pub normal: Vec3,
    /// Surface material tag of the hit collider.
    pub surface_tag: u32,
}

/// A shape placed in the world, for an overlap test.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OverlapDesc {
    pub shape: ShapeDesc,
    pub position: Vec3,
    /// Zero is treated as no rotation.
    pub rotation: Quat,
    pub filter: QueryFilter,
}

/// A point in the world, for a point-containment test ([`PhysicsQuery::overlap_point`]).
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct PointOverlapDesc {
    pub point: Vec3,
    pub filter: QueryFilter,
}

/// A solid collider an entity touches, as the last step left it
/// ([`crate::PhysicsSystem::contacts`]).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Touch {
    /// The entity's collider in the contact: itself, or a compound child's.
    pub collider: Entity,
    /// The collider it touches.
    pub other: Entity,
    /// The body of `other`, else `other`.
    pub other_body: Entity,
    /// The middle of the contact points, each weighed by how hard it presses.
    pub point: Vec3,
    /// Out of `other`, towards the entity.
    pub normal: Vec3,
    /// How hard `other` pushes the entity along `normal`, over the last
    /// substep (N).
    pub force: f32,
    /// How hard `other` drags the entity along the surface, over the last
    /// substep (N).
    pub friction: Vec3,
    /// The entity's velocity along the surface at `point`, relative to `other`.
    pub slip: Vec3,
    pub surface_tag: u32,
    pub other_surface_tag: u32,
}

/// A body's simulated mass properties as computed by the solver.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MassProperties {
    /// Total mass in kilograms (0 for static/kinematic bodies).
    pub mass: f32,
    /// World-space centre of mass.
    pub center_of_mass: Vec3,
    /// Local principal angular inertia (in 2D only z is non-zero).
    pub inertia: Vec3,
}
