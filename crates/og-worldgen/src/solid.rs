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

    /// Whether nothing lies that way.
    pub(crate) fn open(&self, from: Vec3, way: Vec3) -> bool {
        self.hit(from, way, true).is_none()
    }
}
