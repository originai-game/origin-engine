//! One solid shape standing at many places: what an instanced og.Collider
//! is to whatever meets [`SceneCollider`]s. Made once for a set of places
//! and moved as a whole, it is asked for the few places near a box through
//! a tree, so a wood costs what the trunks about a body cost.

use super::{SceneCollider, scaled_by};
use glam::{Mat4, Vec3};
use og_core::bvh::{self, BvhNode, TraversalStack};

/// A shape and its places, in the stand's own space.
#[derive(Clone, Debug, PartialEq)]
pub struct Stand {
    shape: SceneCollider,
    at: Vec<Mat4>,
    /// Over the box of each place's shape.
    nodes: Vec<BvhNode>,
    order: Vec<u32>,
}

/// The box (centre, half extents) about a world box in the space
/// `to_local` leads to.
pub fn local_box(to_local: &Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
    let half = (hi - lo) * 0.5;
    let reach = (0..3)
        .map(|k| to_local.col(k).truncate().abs() * half[k])
        .fold(Vec3::ZERO, |s, v| s + v);
    (to_local.transform_point3((lo + hi) * 0.5), reach)
}

impl Stand {
    /// `shape`, within the box `bounds` of its own space, at each of `at`;
    /// `None` without a place.
    pub fn new(shape: SceneCollider, bounds: (Vec3, Vec3), at: Vec<Mat4>) -> Option<Stand> {
        // The tree is over triangles: one spans its place's box.
        let boxes: Vec<[Vec3; 3]> = at
            .iter()
            .map(|m| {
                let (c, r) = match shape.placed(m) {
                    // What stays round is not within the box moved.
                    SceneCollider::Sphere { center, radius } => (center, Vec3::splat(radius)),
                    SceneCollider::Capsule { a, b, radius } => {
                        ((a + b) * 0.5, (b - a).abs() * 0.5 + radius)
                    }
                    SceneCollider::Cylinder {
                        transform,
                        radius,
                        half_height,
                    } => {
                        let half = Vec3::new(radius, half_height, radius);
                        local_box(&transform, -half, half)
                    }
                    _ => local_box(m, bounds.0, bounds.1),
                };
                [c - r, c, c + r]
            })
            .collect();
        let (nodes, order) = bvh::build(&boxes);
        (!order.is_empty()).then_some(Stand {
            shape,
            at,
            nodes,
            order,
        })
    }

    /// The shape, which every place shares.
    pub fn shape(&self) -> &SceneCollider {
        &self.shape
    }

    /// The transform of place `k`.
    pub fn place(&self, k: u32) -> Mat4 {
        self.at[k as usize]
    }

    /// The places whose shape may meet the box `lo`..`hi` of the world the
    /// stand is in, `to_local` leading from there to its space: in order.
    pub fn near(&self, to_local: &Mat4, lo: Vec3, hi: Vec3) -> Vec<u32> {
        let (c, r) = local_box(to_local, lo, hi);
        let (lo, hi) = (c - r, c + r);
        let mut out = Vec::new();
        let mut stack = TraversalStack::with_root(0);
        while let Some(i) = stack.pop() {
            let n = self.nodes[i as usize];
            if n.min.cmpgt(hi).any() || n.max.cmplt(lo).any() {
                continue;
            }
            if n.count == 0 {
                stack.push(n.first);
                stack.push(i + 1);
                continue;
            }
            let first = n.first as usize;
            out.extend_from_slice(&self.order[first..first + n.count as usize]);
        }
        out.sort_unstable();
        out
    }
}

impl SceneCollider {
    /// It, moved by `m`. A round shape stays round, as physics keeps it: a
    /// sphere grows by the largest scale, a capsule's or a cylinder's
    /// radius by the larger across it.
    pub fn placed(&self, m: &Mat4) -> SceneCollider {
        let mut c = self.clone();
        match &mut c {
            SceneCollider::Plane { normal, offset } => {
                let on = m.transform_point3(*normal * (*offset / normal.length_squared()));
                *normal = m.inverse().transpose().transform_vector3(*normal);
                *offset = normal.dot(on);
            }
            SceneCollider::Sphere { center, radius } => {
                *center = m.transform_point3(*center);
                *radius *= scaled_by(m).max_element();
            }
            SceneCollider::Capsule { a, b, radius } => {
                (*a, *b) = (m.transform_point3(*a), m.transform_point3(*b));
                let s = scaled_by(m);
                *radius *= s.x.max(s.z);
            }
            SceneCollider::Cylinder { transform, .. } => {
                let m = *m * *transform;
                let s = scaled_by(&m);
                let across = |c: glam::Vec4| c.truncate().normalize_or_zero() * s.x.max(s.z);
                *transform = Mat4::from_cols(
                    across(m.x_axis).extend(0.0),
                    m.y_axis,
                    across(m.z_axis).extend(0.0),
                    m.w_axis,
                );
            }
            SceneCollider::Box { transform, .. }
            | SceneCollider::Convex { transform, .. }
            | SceneCollider::HeightField { transform, .. }
            | SceneCollider::TriMesh { transform, .. }
            | SceneCollider::Stand { transform, .. } => *transform = *m * *transform,
        }
        c
    }
}
