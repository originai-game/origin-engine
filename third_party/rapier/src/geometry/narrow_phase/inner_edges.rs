//! og (PATCHED.md): what slides over a flat ground meets no edge within it, nor one between two
//! grounds that are joined.
//!
//! A ground's part knows only itself, so the edge it shares with the next one looks like the end of
//! a wall. parry tells a contact which ways such an edge may push for triangle meshes, and for 3D
//! height fields from above; here are the rest: height fields from below, 2D height fields and
//! polylines, height fields that lie beside one another, 2D boxes in a row, and the edges of voxels
//! under a ball.

use crate::alloc_prelude::*;
use crate::dynamics::RigidBodySet;
#[cfg(feature = "dim2")]
use crate::geometry::BoundingVolume;
use crate::geometry::{
    Collider, ColliderHandle, ColliderSet, ContactData, ContactManifoldData, HeightField, Shape,
};
use crate::math::{Pose, Real, Vector};
use parry::query::details::{
    NormalConstraints, ShapeCastOptions, contact_manifolds_heightfield_composite_shape,
    contact_manifolds_heightfield_shape,
};
#[cfg(feature = "dim2")]
use parry::query::details::{
    contact_manifolds_composite_shape_composite_shape, contact_manifolds_composite_shape_shape,
};
use parry::query::{
    ClosestPoints, Contact, ContactManifold, ContactManifoldsWorkspace, NonlinearRigidMotion,
    PersistentQueryDispatcher, QueryDispatcher, ShapeCastHit, ShapeDistance, ShapeIntersection,
    Unsupported,
};
#[cfg(feature = "dim3")]
use parry::shape::{AxisMask, HeightFieldCellStatus, TrianglePseudoNormals, Voxels};
#[cfg(feature = "dim2")]
use parry::shape::{PolygonalFeature, Polyline, PolylineFlags, Segment};

type Manifold = ContactManifold<ContactManifoldData, ContactData>;
type Dispatcher<'a> = dyn PersistentQueryDispatcher<ContactManifoldData, ContactData> + 'a;

/// The grounds each body's collider has a pair with, for those with more than one: the raw index
/// of the collider, ascending, and the ground.
pub(super) type Grounds = Vec<(u32, ColliderHandle)>;

/// Is it one of the grounds whose neighbors matter: a fixed height field in 3D, a fixed box in 2D?
pub(super) fn is_ground(co: &Collider, bodies: &RigidBodySet) -> bool {
    #[cfg(feature = "dim2")]
    let joins = co.shape.as_cuboid().is_some();
    #[cfg(feature = "dim3")]
    let joins = co.shape.as_heightfield().is_some();
    joins
        && co.is_enabled()
        && co.flags.active_hooks.is_empty()
        && co.parent.is_none_or(|p| bodies[p.handle].is_fixed())
}

/// The other grounds that hold what `ground` holds.
#[derive(Clone, Copy)]
pub(super) struct Beside<'a> {
    colliders: &'a ColliderSet,
    grounds: &'a [(u32, ColliderHandle)],
    ground: ColliderHandle,
    /// The ground is the pair's first.
    #[cfg(feature = "dim2")]
    first: bool,
    held: &'a Collider,
    /// A step no higher than this between two grounds is none.
    slack: Real,
}

impl<'a> Beside<'a> {
    /// Beside whichever of the pair is a ground; none beside if neither is.
    pub fn new(
        colliders: &'a ColliderSet,
        all: &'a Grounds,
        [a, b]: [ColliderHandle; 2],
        slack: Real,
    ) -> Option<Self> {
        let of = |held: ColliderHandle, ground: ColliderHandle, _first: bool| {
            let raw = held.into_raw_parts().0;
            let from = all.partition_point(|(of, _)| *of < raw);
            let count = all[from..].partition_point(|(of, _)| *of == raw);
            let grounds = &all[from..from + count];
            let known = grounds.iter().any(|(_, handle)| *handle == ground);
            known.then(|| Self {
                colliders,
                grounds,
                ground,
                #[cfg(feature = "dim2")]
                first: _first,
                held: &colliders[held],
                slack,
            })
        };
        if all.is_empty() {
            return None;
        }
        of(a, b, false).or_else(|| of(b, a, true))
    }

    fn iter(self) -> impl Iterator<Item = &'a Collider> {
        let Self {
            colliders,
            grounds,
            ground,
            held,
            ..
        } = self;
        let others = grounds.iter().filter(move |(_, handle)| *handle != ground);
        others
            .map(move |(_, handle)| &colliders[*handle])
            .filter(move |co| {
                let (a, b) = (&co.flags, &held.flags);
                a.collision_groups.test(b.collision_groups) && a.solver_groups.test(b.solver_groups)
            })
    }
}

/// A shape whose inner edges are fixed here.
#[derive(Clone, Copy)]
enum Ground<'a> {
    /// A height field, met from above alone or from both sides, and those beside it, seen from it.
    Field {
        field: &'a HeightField,
        above: bool,
        #[cfg(feature = "dim3")]
        beside: Option<(Beside<'a>, &'a Pose)>,
    },
    #[cfg(feature = "dim2")]
    Line(&'a Polyline),
}

/// A polyline to fix the inner edges of: parry fixes an oriented one itself, and what deforms has no
/// lasting edges.
#[cfg(feature = "dim2")]
fn line(shape: &dyn Shape) -> Option<&Polyline> {
    let line = shape.as_polyline()?;
    (line.flags() == PolylineFlags::empty()).then_some(line)
}

/// `dispatcher`'s contact manifolds of two colliders' shapes, found with the first at `pos1`.
#[allow(clippy::too_many_arguments)]
pub(super) fn contact_manifolds(
    dispatcher: &Dispatcher<'_>,
    [pos1, pos2]: [&Pose; 2],
    pose: &Pose,
    [shape1, shape2]: [&dyn Shape; 2],
    beside: Option<Beside<'_>>,
    prediction: Real,
    manifolds: &mut Vec<Manifold>,
    workspace: &mut Option<ContactManifoldsWorkspace>,
) {
    let inverse = pose.inverse();
    // parry has no contacts between a triangle mesh and a height field.
    let mesh = |shape: &dyn Shape| shape.as_trimesh().is_some();
    let fields = match (shape1.as_heightfield(), shape2.as_heightfield()) {
        (Some(field), None) if !mesh(shape2) => Some((field, shape2, pose, &inverse, pos1, false)),
        (None, Some(field)) if !mesh(shape1) => Some((field, shape1, &inverse, pose, pos2, true)),
        _ => None,
    };
    if let Some((field, other, pos12, pos21, _at, flipped)) = fields {
        // A shape whose center is above the field meets its upper side alone, so one that got deep
        // into it is pushed back out, not through.
        let composite = other.as_composite_shape();
        let center = || pos12.transform_point(other.compute_local_aabb().center());
        let above = composite.is_none() && above_field(field, center());
        #[cfg(feature = "dim3")]
        if above && beside.is_none() {
            let _ = dispatcher
                .contact_manifolds(pose, shape1, shape2, prediction, manifolds, workspace);
            return;
        }
        let ground = Some(Ground::Field {
            field,
            above,
            #[cfg(feature = "dim3")]
            beside: beside.map(|beside| (beside, _at)),
        });
        let edges = InnerEdges {
            dispatcher,
            grounds: if flipped {
                [None, ground]
            } else {
                [ground, None]
            },
        };
        if let Some(composite) = composite {
            contact_manifolds_heightfield_composite_shape(
                &edges, pos12, pos21, field, composite, prediction, manifolds, workspace, flipped,
            );
        } else {
            contact_manifolds_heightfield_shape(
                &edges, pos12, field, other, prediction, manifolds, workspace, flipped,
            );
        }
        return;
    }
    #[cfg(feature = "dim2")]
    {
        let lines = [line(shape1), line(shape2)];
        let parts = [shape1.as_composite_shape(), shape2.as_composite_shape()];
        // A mesh or voxels have contacts of their own kind.
        let plain = |shape: &dyn Shape| shape.as_trimesh().is_none() && shape.as_voxels().is_none();
        if lines.iter().any(Option::is_some) && plain(shape1) && plain(shape2) {
            let edges = InnerEdges {
                dispatcher,
                grounds: lines.map(|line| line.map(Ground::Line)),
            };
            match parts {
                [Some(a), Some(b)] => contact_manifolds_composite_shape_composite_shape(
                    &edges, pose, a, b, prediction, manifolds, workspace,
                ),
                [Some(a), None] => contact_manifolds_composite_shape_shape(
                    &edges, pose, a, shape2, prediction, manifolds, workspace, false,
                ),
                [None, Some(b)] => contact_manifolds_composite_shape_shape(
                    &edges, &inverse, b, shape1, prediction, manifolds, workspace, true,
                ),
                [None, None] => unreachable!("a polyline is a composite shape"),
            }
            return;
        }
    }
    let _ = dispatcher.contact_manifolds(pose, shape1, shape2, prediction, manifolds, workspace);
    #[cfg(feature = "dim3")]
    match (shape1.as_voxels(), shape2.as_voxels()) {
        (Some(voxels), None) if shape2.as_ball().is_some() => {
            manifolds.retain(|m| {
                m.points
                    .iter()
                    .all(|c| shows(voxels, c.local_p1, m.local_n1))
            });
        }
        (None, Some(voxels)) if shape1.as_ball().is_some() => {
            manifolds.retain(|m| {
                m.points
                    .iter()
                    .all(|c| shows(voxels, c.local_p2, m.local_n2))
            });
        }
        _ => {}
    }
    #[cfg(feature = "dim2")]
    if let (Some(beside), Some(manifold)) = (beside, manifolds.first_mut()) {
        let at = if beside.first { pos1 } else { pos2 };
        if hidden(manifold, at, beside) {
            manifold.clear();
        }
    }
}

/// May the cube at `point` push along `normal`? Not toward a cube beside it: where a ball lies on an
/// edge that runs through many cubes, the next one would push it along the edge from their seam.
#[cfg(feature = "dim3")]
fn shows(voxels: &Voxels, point: Vector, normal: Vector) -> bool {
    // A face pushes from within its own bounds alone.
    if normal.abs().max_element() > 0.999_999 {
        return true;
    }
    let within = point - normal * voxels.voxel_size() * 0.01;
    let Some(cube) = voxels.voxel_state(voxels.voxel_at_point(within)) else {
        return true;
    };
    let sides = [
        (normal.x, AxisMask::X_POS, AxisMask::X_NEG),
        (normal.y, AxisMask::Y_POS, AxisMask::Y_NEG),
        (normal.z, AxisMask::Z_POS, AxisMask::Z_NEG),
    ];
    sides.into_iter().all(|(along, plus, minus)| {
        let side = if along > 0.0 { plus } else { minus };
        // A ball right above the seam leans to neither cube, up to rounding.
        along.abs() < 1.0e-3 || cube.free_faces().contains(side)
    })
}

/// Is `point` above `field`, or above its nearest edge if beside it?
#[cfg(feature = "dim3")]
pub(crate) fn above_field(field: &HeightField, point: Vector) -> bool {
    let (i, j) = field.closest_cell_at_point(point);
    let u = ((point.x - field.x_at(j)) / field.cell_width()).clamp(0.0, 1.0);
    let v = ((point.z - field.z_at(i)) / field.cell_height()).clamp(0.0, 1.0);
    let heights = field.heights();
    let row = |i| heights[(i, j)] * (1.0 - u) + heights[(i, j + 1)] * u;
    point.y >= (row(i) * (1.0 - v) + row(i + 1) * v) * field.scale().y
}

/// Is `point` above `field`, or above its nearest end if beside it?
#[cfg(feature = "dim2")]
fn above_field(field: &HeightField, point: Vector) -> bool {
    let along = (point.x - field.start_x()) / field.cell_width();
    let along = along.clamp(0.0, field.num_cells() as Real);
    let i = (along as usize).min(field.num_cells() - 1);
    let share = along - i as Real;
    let heights = field.heights();
    point.y >= (heights[i] * (1.0 - share) + heights[i + 1] * share) * field.scale().y
}

/// The normals of triangle `id` of `field`, at `at`; an edge on the field's border takes the
/// triangle across it from the field beside it.
#[cfg(feature = "dim3")]
fn triangle_normals(
    field: &HeightField,
    id: u32,
    beside: Option<(Beside<'_>, &Pose)>,
) -> Option<TrianglePseudoNormals> {
    let mut normals = field.triangle_normal_constraints(id)?;
    let Some((beside, at)) = beside else {
        return Some(normals);
    };
    let (rows, columns) = field.num_cells_ij();
    let left = (id as usize) < rows * columns;
    let cell = id as usize % (rows * columns);
    let (i, j) = (cell % rows, cell / rows);
    let zigzag = field
        .cell_status(i, j)
        .contains(HeightFieldCellStatus::ZIGZAG_SUBDIVISION);
    let corner = |i: usize, j: usize| {
        let height = field.heights()[(i, j)] * field.scale().y;
        Vector::new(field.x_at(j), height, field.z_at(i))
    };
    // The order parry gives them in: along x, the diagonal between, along z.
    let border = |edge: usize, ends: [Vector; 2], out: Vector| {
        let normal = beside.iter().find_map(|co| {
            let to = co.position().inv_mul(at);
            let normal = triangle_across(co.shape.as_heightfield()?, &to, ends, out, beside.slack)?;
            Some(to.rotation.inverse() * normal)
        });
        normal.map(|normal| (edge, (normals.face + normal).normalize()))
    };
    let (width, depth) = (
        Vector::X * field.cell_width(),
        Vector::Z * field.cell_height(),
    );
    let along_x = if left && i == 0 {
        border(0, [corner(0, j), corner(0, j + 1)], -depth)
    } else if !left && i + 1 == rows {
        border(1, [corner(rows, j), corner(rows, j + 1)], depth)
    } else {
        None
    };
    let low = left != zigzag;
    let along_z = if low && j == 0 {
        border(2, [corner(i, 0), corner(i + 1, 0)], -width)
    } else if !low && j + 1 == columns {
        border(2, [corner(i, columns), corner(i + 1, columns)], width)
    } else {
        None
    };
    for (edge, normal) in [along_x, along_z].into_iter().flatten() {
        normals.edges[edge] = normal;
    }
    Some(normals)
}

/// The normal of the triangle of `field` that has the edge between `ends`, on the side `out` (a
/// cell long) points to; all of them seen from `field` through `to`.
#[cfg(feature = "dim3")]
fn triangle_across(
    field: &HeightField,
    to: &Pose,
    ends: [Vector; 2],
    out: Vector,
    slack: Real,
) -> Option<Vector> {
    let slack = slack.max(out.length() * 5.0e-3);
    let ends = ends.map(|end| to.transform_point(end));
    let within = (ends[0] + ends[1]) * 0.5 + to.rotation * out * 0.25;
    let (i, j) = field.cell_at_point(within)?;
    let (a, b) = field.triangles_at(i, j);
    let has = |triangle: &parry::shape::Triangle| {
        let corners = [triangle.a, triangle.b, triangle.c];
        ends.iter()
            .all(|end| corners.iter().any(|corner| corner.distance(*end) < slack))
    };
    [a, b].into_iter().flatten().find(has)?.normal()
}

/// The ways a segment may push: along its normal, and at an end as far round as the first segment
/// met there on that side, if the two stand out.
#[cfg(feature = "dim2")]
struct SegmentNormals {
    face: Vector,
    /// From the first end to the second.
    along: Vector,
    /// The last way at either end, on the side of `face` and on the other.
    ends: [[Vector; 2]; 2],
    /// Whether the center of what it meets is on the side of `face`.
    above: bool,
    /// Only the side of `face` pushes.
    one_sided: bool,
}

#[cfg(feature = "dim2")]
impl SegmentNormals {
    /// `next`: the far ends of the segments joined at either end. An end alone pushes all around it.
    fn new<I: Iterator<Item = Vector>>(
        segment: Segment,
        next: [I; 2],
        above: bool,
        one_sided: bool,
    ) -> Option<Self> {
        let along = (segment.b - segment.a).try_normalize()?;
        let face = Vector::new(-along.y, along.x);
        let end = |from: Vector, out: Vector, next: I, turn: Real| {
            // How far each turns away from `face`: rises with the angle, from -2 to 2.
            let turned = next.filter_map(|next| {
                let on = (next - from).try_normalize()?;
                let normal = Vector::new(-on.y, on.x) * turn;
                let flat = 1.0 - normal.dot(face);
                let bend = if normal.dot(out) < 0.0 { -flat } else { flat };
                Some((bend, normal))
            });
            let mut first: Option<[(Real, Vector); 2]> = None;
            for by in turned {
                let [front, back] = first.get_or_insert([by; 2]);
                if by.0 < front.0 {
                    *front = by;
                }
                if by.0 > back.0 {
                    *back = by;
                }
            }
            first.map_or([out; 2], |[front, back]| {
                [
                    if front.0 > 0.0 { front.1 } else { face },
                    if back.0 < 0.0 { -back.1 } else { -face },
                ]
            })
        };
        let [before, after] = next;
        Some(Self {
            face,
            along,
            ends: [
                end(segment.a, -along, before, -1.0),
                end(segment.b, along, after, 1.0),
            ],
            above,
            one_sided,
        })
    }
}

#[cfg(feature = "dim2")]
impl SegmentNormals {
    /// The normal on the side of the center of what it meets.
    fn toward(&self) -> Vector {
        if self.above { self.face } else { -self.face }
    }
}

/// The contacts of a segment and a face that lies along it within `prediction`, pushed along
/// `normal1`. parry's search takes the two for apart at times when they just touch, a millionth of
/// a meter into one another: what slides there would drop for a tick.
#[cfg(feature = "dim2")]
fn lay_flat(
    pos12: &Pose,
    shapes: [&dyn Shape; 2],
    normal1: Vector,
    prediction: Real,
    manifold: &mut Manifold,
) {
    let normal2 = pos12.rotation.inverse() * -normal1;
    let face = |shape: &dyn Shape, toward: Vector| {
        let (map, border) = shape.as_polygonal_feature_map()?;
        let mut face = PolygonalFeature::default();
        map.local_support_feature(toward, &mut face);
        (face.num_vertices == 2).then_some((face, border))
    };
    let faces = (face(shapes[0], normal1), face(shapes[1], normal2));
    let (Some((face1, border1)), Some((face2, border2))) = faces else {
        return;
    };
    PolygonalFeature::face_face_contacts(pos12, &face1, normal1, &face2, manifold, false);
    for contact in &mut manifold.points {
        contact.local_p1 += normal1 * border1;
        contact.local_p2 += normal2 * border2;
        contact.dist -= border1 + border2;
    }
    let nearest = manifold
        .points
        .iter()
        .map(|c| c.dist)
        .fold(Real::MAX, Real::min);
    if nearest.abs() <= prediction {
        manifold.local_n1 = normal1;
        manifold.local_n2 = normal2;
    } else {
        manifold.points.clear();
    }
}

#[cfg(feature = "dim2")]
impl NormalConstraints for SegmentNormals {
    fn project_local_normal_mut(&self, dir: &mut Vector) -> bool {
        let ends = self.ends[usize::from(dir.dot(self.along) >= 0.0)];
        let faces = [self.face, -self.face];
        let holds = |side: usize| dir.dot(faces[side]) >= ends[side].dot(faces[side]);
        // Past an end the way is along the segment, and tells little of the side.
        let front = match dir.dot(self.face) {
            _ if self.one_sided => true,
            rise if rise.abs() > 0.1 => rise > 0.0,
            _ if holds(0) != holds(1) => holds(0),
            _ => self.above,
        };
        if self.one_sided && dir.dot(self.face) < 0.0 {
            return false;
        }
        let side = usize::from(!front);
        if !holds(side) {
            *dir = ends[side];
        }
        true
    }
}

/// The far ends of the other segments of `line` that have the end `at` (0 or 1) of segment `id`.
#[cfg(feature = "dim2")]
fn next_along(line: &Polyline, id: u32, at: usize) -> impl Iterator<Item = Vector> {
    let (vertices, indices) = (line.vertices(), line.indices());
    let point = vertices[indices[id as usize][at] as usize];
    let here = crate::geometry::Aabb::new(point, point);
    let others = line.bvh().leaves(move |node| node.aabb().intersects(&here));
    let others = others.filter(move |other| *other != id);
    others.filter_map(move |other| {
        let ends = indices[other as usize].map(|v| vertices[v as usize]);
        match ends.map(|end| end == point) {
            [true, false] => Some(ends[1]),
            [false, true] => Some(ends[0]),
            _ => None,
        }
    })
}

/// Is the box's side that `manifold` pushes from covered by the boxes beside it? A corner two boxes
/// share pushes no farther round than from the one's face to the other's. The box is at `at`.
#[cfg(feature = "dim2")]
fn hidden(manifold: &Manifold, at: &Pose, beside: Beside<'_>) -> bool {
    let Beside { slack, first, .. } = beside;
    let normal = if first {
        manifold.local_n1
    } else {
        manifold.local_n2
    };
    let half = beside.colliders[beside.ground].shape.as_cuboid();
    let half = half.map_or(Vector::ZERO, |c| c.half_extents);
    let over = |point: Vector, side: Vector| {
        let point = at.transform_point(point + side * slack * 2.0);
        beside.iter().find(|co| {
            let half = co
                .shape
                .as_cuboid()
                .map_or(Vector::ZERO, |c| c.half_extents);
            let local = co.position().inverse_transform_point(point).abs();
            local.x <= half.x + slack && local.y <= half.y + slack
        })
    };
    // A side that stands out right beside the point is a wall, though the point is at its foot.
    let covering = |point: Vector, side: Vector| {
        let near = Vector::new(side.y, side.x) * slack * 3.0;
        let [one, other] = [near, -near].map(|by| over((point + by).clamp(-half, half), side));
        one.and(other)
    };
    let hides = |point: Vector| {
        let sides = [
            Vector::new(normal.x, 0.0).normalize_or_zero(),
            Vector::new(0.0, normal.y).normalize_or_zero(),
        ];
        let cover = sides.map(|side| (side != Vector::ZERO).then(|| covering(point, side)));
        let (side, open, by) = match cover {
            // Only the sides it pushes from count, and one of them open is enough to look at.
            [None | Some(None), None | Some(None)] => return false,
            [Some(Some(_)), Some(Some(_))] | [Some(Some(_)), None] | [None, Some(Some(_))] => {
                return true;
            }
            [Some(Some(by)), Some(None)] => (sides[0], sides[1], by),
            [Some(None), Some(Some(by))] => (sides[1], sides[0], by),
        };
        // The face of the box beside that goes on from the open one.
        let turn = at.rotation.inverse() * by.position().rotation;
        let faces = [Vector::X, Vector::Y, -Vector::X, -Vector::Y].map(|face| turn * face);
        let on = faces.into_iter().fold(faces[0], |best, face| {
            if face.dot(open) > best.dot(open) {
                face
            } else {
                best
            }
        });
        let last = if on.dot(side) > 0.0 {
            on.dot(open)
        } else {
            1.0
        };
        normal.dot(open) < last
    };
    let nearest = manifold
        .points
        .iter()
        .map(|c| c.dist)
        .fold(Real::MAX, Real::min);
    // What is farther than the nearest contact says nothing of what is met.
    let mut met = manifold.points.iter().filter(|c| c.dist <= nearest + slack);
    !manifold.points.is_empty() && met.all(|c| hides(if first { c.local_p1 } else { c.local_p2 }))
}

/// Tells `dispatcher`'s contacts which ways the parts of the pair's grounds may push.
struct InnerEdges<'a> {
    dispatcher: &'a Dispatcher<'a>,
    grounds: [Option<Ground<'a>>; 2],
}

impl PersistentQueryDispatcher<ContactManifoldData, ContactData> for InnerEdges<'_> {
    fn contact_manifolds(
        &self,
        pos12: &Pose,
        shape1: &dyn Shape,
        shape2: &dyn Shape,
        prediction: Real,
        manifolds: &mut Vec<Manifold>,
        workspace: &mut Option<ContactManifoldsWorkspace>,
    ) -> Result<(), Unsupported> {
        self.dispatcher
            .contact_manifolds(pos12, shape1, shape2, prediction, manifolds, workspace)
    }

    fn contact_manifold_convex_convex(
        &self,
        pos12: &Pose,
        shape1: &dyn Shape,
        shape2: &dyn Shape,
        constraints1: Option<&dyn NormalConstraints>,
        constraints2: Option<&dyn NormalConstraints>,
        prediction: Real,
        manifold: &mut Manifold,
    ) -> Result<(), Unsupported> {
        #[cfg(feature = "dim3")]
        let normals = |ground: Option<Ground<'_>>, part: u32, _: Vector| {
            let Ground::Field {
                field,
                above,
                beside,
            } = ground?;
            let normals = triangle_normals(field, part, beside)?;
            Some(TrianglePseudoNormals {
                two_sided: !above,
                ..normals
            })
        };
        #[cfg(feature = "dim2")]
        let normals = |ground: Option<Ground<'_>>, part: u32, center: Vector| match ground? {
            Ground::Field { field, above } => {
                let i = part as usize;
                let before = i.checked_sub(1).and_then(|i| field.segment_at(i));
                let after = field.segment_at(i + 1);
                let next = [before.map(|s| s.a), after.map(|s| s.b)].map(Option::into_iter);
                SegmentNormals::new(field.segment_at(i)?, next, above, above)
            }
            Ground::Line(line) => {
                let next = [0, 1].map(|at| next_along(line, part, at));
                let segment = line.segment(part);
                let above = (segment.b - segment.a).perp_dot(center - segment.a) >= 0.0;
                SegmentNormals::new(segment, next, above, false)
            }
        };
        let center = |shape: &dyn Shape| shape.compute_local_aabb().center();
        let (center1, center2) = (center(shape1), center(shape2));
        let own1 = normals(
            self.grounds[0],
            manifold.subshape1,
            pos12.transform_point(center2),
        );
        let center1 = pos12.inverse_transform_point(center1);
        let own2 = normals(self.grounds[1], manifold.subshape2, center1);
        let constraints1 = own1
            .as_ref()
            .map(|own| own as &dyn NormalConstraints)
            .or(constraints1);
        let constraints2 = own2
            .as_ref()
            .map(|own| own as &dyn NormalConstraints)
            .or(constraints2);
        // parry gives a 2D height field's segments as capsules of no radius, and two capsules'
        // contacts heed no constraints.
        #[cfg(feature = "dim2")]
        let segment = |ground: Option<Ground<'_>>, shape: &dyn Shape| match ground {
            Some(Ground::Field { .. }) => shape.as_capsule().map(|capsule| capsule.segment),
            _ => None,
        };
        #[cfg(feature = "dim2")]
        let segments = [
            segment(self.grounds[0], shape1),
            segment(self.grounds[1], shape2),
        ];
        #[cfg(feature = "dim2")]
        let shape1 = segments[0].as_ref().map_or(shape1, |s| s as &dyn Shape);
        #[cfg(feature = "dim2")]
        let shape2 = segments[1].as_ref().map_or(shape2, |s| s as &dyn Shape);
        #[cfg(feature = "dim2")]
        let old = manifold.points.clone();
        self.dispatcher.contact_manifold_convex_convex(
            pos12,
            shape1,
            shape2,
            constraints1,
            constraints2,
            prediction,
            manifold,
        )?;
        #[cfg(feature = "dim2")]
        if manifold.points.is_empty() {
            if let Some(own) = &own1 {
                lay_flat(pos12, [shape1, shape2], own.toward(), prediction, manifold);
            } else if let Some(own) = &own2 {
                let normal1 = pos12.rotation * -own.toward();
                lay_flat(pos12, [shape1, shape2], normal1, prediction, manifold);
            }
            manifold.match_contacts(&old);
        }
        Ok(())
    }
}

impl QueryDispatcher for InnerEdges<'_> {
    fn intersection_test(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeIntersection, Unsupported> {
        self.dispatcher.intersection_test(pos12, g1, g2)
    }

    fn distance(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
    ) -> Result<ShapeDistance, Unsupported> {
        self.dispatcher.distance(pos12, g1, g2)
    }

    fn contact(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        prediction: Real,
    ) -> Result<Option<Contact>, Unsupported> {
        self.dispatcher.contact(pos12, g1, g2, prediction)
    }

    fn closest_points(
        &self,
        pos12: &Pose,
        g1: &dyn Shape,
        g2: &dyn Shape,
        max_dist: Real,
    ) -> Result<ClosestPoints, Unsupported> {
        self.dispatcher.closest_points(pos12, g1, g2, max_dist)
    }

    fn cast_shapes(
        &self,
        pos12: &Pose,
        local_vel12: Vector,
        g1: &dyn Shape,
        g2: &dyn Shape,
        options: ShapeCastOptions,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        self.dispatcher
            .cast_shapes(pos12, local_vel12, g1, g2, options)
    }

    fn cast_shapes_nonlinear(
        &self,
        motion1: &NonlinearRigidMotion,
        g1: &dyn Shape,
        motion2: &NonlinearRigidMotion,
        g2: &dyn Shape,
        start_time: Real,
        end_time: Real,
        stop_at_penetration: bool,
    ) -> Result<Option<ShapeCastHit>, Unsupported> {
        self.dispatcher.cast_shapes_nonlinear(
            motion1,
            g1,
            motion2,
            g2,
            start_time,
            end_time,
            stop_at_penetration,
        )
    }
}
