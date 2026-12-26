//! Rays against a mesh, for what has to know what stands in the way.

use og_core::bvh::{self, BvhNode, TraversalStack};
use og_core::glam::Vec3;

/// Triangles that stop a ray.
pub(crate) struct Solid {
    corners: Vec<[Vec3; 3]>,
    nodes: Vec<BvhNode>,
    order: Vec<u32>,
}

impl Solid {
    pub(crate) fn new(corners: Vec<[Vec3; 3]>) -> Solid {
        let (nodes, order) = bvh::build(&corners);
        Solid {
            corners,
            nodes,
            order,
        }
    }

    /// The nearest triangle along the ray and how far it is, or any at all.
    pub(crate) fn hit(&self, from: Vec3, way: Vec3, any: bool) -> Option<(f32, u32, [f32; 2])> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = way.recip();
        let mut best: Option<(f32, u32, [f32; 2])> = None;
        let mut stack = TraversalStack::with_root(0);
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at as usize];
            let limit = best.map_or(f32::MAX, |b| b.0);
            if bvh::slab(node.min, node.max, from, inv, limit).is_none() {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first);
                stack.push(at + 1);
                continue;
            }
            for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                let Some((far, u, v)) = bvh::triangle(&self.corners[t as usize], from, way) else {
                    continue;
                };
                if best.is_none_or(|b| far < b.0 || (far == b.0 && t < b.1)) {
                    best = Some((far, t, [u, v]));
                    if any {
                        return best;
                    }
                }
            }
        }
        best
    }

    /// The way out of a triangle, not of unit length.
    pub(crate) fn normal(&self, t: u32) -> Vec3 {
        let [a, b, c] = self.corners[t as usize];
        (b - a).cross(c - a)
    }

    /// Whether nothing lies that way.
    pub(crate) fn open(&self, from: Vec3, way: Vec3) -> bool {
        self.hit(from, way, true).is_none()
    }

    /// The nearest place on it to `p` within so far, its triangle and the
    /// weights of that one's second and third corner.
    pub(crate) fn nearest(&self, p: Vec3, within: f32) -> Option<(Vec3, u32, [f32; 2])> {
        if self.nodes.is_empty() {
            return None;
        }
        let mut best: Option<(Vec3, u32, [f32; 2])> = None;
        let mut limit = within * within;
        let mut stack = TraversalStack::with_root(0);
        while let Some(at) = stack.pop() {
            let node = &self.nodes[at as usize];
            if p.clamp(node.min, node.max).distance_squared(p) > limit {
                continue;
            }
            if node.count == 0 {
                stack.push(node.first);
                stack.push(at + 1);
                continue;
            }
            for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                let (q, u, v) = bvh::closest_on_triangle(&self.corners[t as usize], p);
                let far = q.distance_squared(p);
                if far < limit || (far == limit && best.is_none_or(|b| t < b.1)) {
                    (limit, best) = (far, Some((q, t, [u, v])));
                }
            }
        }
        best
    }

    /// Whether it parts `from` from the open side of its place `at`.
    pub(crate) fn crosses(&self, from: Vec3, at: Vec3, normal: Vec3) -> bool {
        let far = at + normal * (0.2 * from.distance(at));
        let way = far - from;
        self.hit(from, way, false).is_some_and(|h| h.0 < 0.999)
    }
}
