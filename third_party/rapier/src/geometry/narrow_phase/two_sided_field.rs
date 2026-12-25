//! og (PATCHED.md): height fields met from either side. parry fixes the inner edges of a height
//! field for one-sided ground alone, and lets through what comes from below; for a mesh it has
//! `FIX_INTERNAL_EDGES_TWO_SIDED`. A shape whose center is above the field still meets its upper
//! side alone, so one that got deep into it is pushed back out, not through.

use crate::alloc_prelude::*;
use crate::geometry::{ContactData, ContactManifoldData, HeightField, Shape};
use crate::math::{Pose, Real, Vector};
use parry::query::details::{
    NormalConstraints, ShapeCastOptions, contact_manifolds_heightfield_composite_shape,
    contact_manifolds_heightfield_shape,
};
use parry::query::{
    ClosestPoints, Contact, ContactManifold, ContactManifoldsWorkspace, NonlinearRigidMotion,
    PersistentQueryDispatcher, QueryDispatcher, ShapeCastHit, ShapeDistance, ShapeIntersection,
    Unsupported,
};
use parry::shape::TrianglePseudoNormals;

type Manifold = ContactManifold<ContactManifoldData, ContactData>;
type Dispatcher<'a> = dyn PersistentQueryDispatcher<ContactManifoldData, ContactData> + 'a;

/// `dispatcher`'s contact manifolds, a height field met from both sides.
pub(super) fn contact_manifolds(
    dispatcher: &Dispatcher<'_>,
    pose: &Pose,
    shape1: &dyn Shape,
    shape2: &dyn Shape,
    prediction: Real,
    manifolds: &mut Vec<Manifold>,
    workspace: &mut Option<ContactManifoldsWorkspace>,
) {
    // parry has no contacts between a mesh and a height field.
    let mesh = |shape: &dyn Shape| shape.as_trimesh().is_some();
    let inverse = pose.inverse();
    let (field, other, pos12, pos21, flipped) =
        match (shape1.as_heightfield(), shape2.as_heightfield()) {
            (Some(field), None) if !mesh(shape2) => (field, shape2, pose, &inverse, false),
            (None, Some(field)) if !mesh(shape1) => (field, shape1, &inverse, pose, true),
            _ => {
                let _ = dispatcher
                    .contact_manifolds(pose, shape1, shape2, prediction, manifolds, workspace);
                return;
            }
        };
    let sides = BothSides {
        dispatcher,
        field,
        flipped,
    };
    let composite = other.as_composite_shape();
    let center = || pos12.transform_point(other.compute_local_aabb().center());
    if composite.is_none() && above_field(field, center()) {
        let _ =
            dispatcher.contact_manifolds(pose, shape1, shape2, prediction, manifolds, workspace);
    } else if let Some(composite) = composite {
        contact_manifolds_heightfield_composite_shape(
            &sides, pos12, pos21, field, composite, prediction, manifolds, workspace, flipped,
        );
    } else {
        contact_manifolds_heightfield_shape(
            &sides, pos12, field, other, prediction, manifolds, workspace, flipped,
        );
    }
}

/// Is `point` above `field`, or above its nearest edge if beside it?
pub(crate) fn above_field(field: &HeightField, point: Vector) -> bool {
    let (i, j) = field.closest_cell_at_point(point);
    let u = ((point.x - field.x_at(j)) / field.cell_width()).clamp(0.0, 1.0);
    let v = ((point.z - field.z_at(i)) / field.cell_height()).clamp(0.0, 1.0);
    let heights = field.heights();
    let row = |i| heights[(i, j)] * (1.0 - u) + heights[(i, j + 1)] * u;
    point.y >= (row(i) * (1.0 - v) + row(i + 1) * v) * field.scale().y
}

/// Meets the triangles of `field`, the second shape if `flipped`, from both sides.
struct BothSides<'a> {
    dispatcher: &'a Dispatcher<'a>,
    field: &'a HeightField,
    flipped: bool,
}

impl PersistentQueryDispatcher<ContactManifoldData, ContactData> for BothSides<'_> {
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
        let triangle = if self.flipped {
            manifold.subshape2
        } else {
            manifold.subshape1
        };
        let normals = self.field.triangle_normal_constraints(triangle);
        let both = normals.map(|normals| TrianglePseudoNormals {
            two_sided: true,
            ..normals
        });
        let both = both.as_ref().map(|both| both as &dyn NormalConstraints);
        let (constraints1, constraints2) = if self.flipped {
            (constraints1, both)
        } else {
            (both, constraints2)
        };
        self.dispatcher.contact_manifold_convex_convex(
            pos12,
            shape1,
            shape2,
            constraints1,
            constraints2,
            prediction,
            manifold,
        )
    }
}

impl QueryDispatcher for BothSides<'_> {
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
