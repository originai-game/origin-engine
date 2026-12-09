//! The scene's triangles under og-core's bounding volume hierarchy:
//! closest-hit and any-hit queries (Möller–Trumbore), and the nearest
//! point of the surface.

use glam::Vec3;
use og_core::bvh::{BvhNode, TraversalStack, build, closest_on_triangle, slab, triangle};

/// A hit: the triangle, its barycentrics (of its second and third corners)
/// and the distance along the ray.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hit {
    pub triangle: u32,
    pub t: f32,
    pub u: f32,
    pub v: f32,
    /// Whether the ray met the triangle's back (against its winding's normal).
    pub back: bool,
}

/// The point of the surface nearest a point ([`Bvh::nearest`]): its
/// triangle, its barycentrics (of its second and third corners) and how
/// far it is.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Nearest {
    pub triangle: u32,
    pub u: f32,
    pub v: f32,
    pub distance: f32,
}

/// Triangles as three corners each, and the tree over them
/// ([`og_core::bvh`], the one the mesh raycasts use).
pub struct Bvh {
    corners: Vec<[Vec3; 3]>,
    nodes: Vec<BvhNode>,
    /// Triangle indices in leaf order.
    order: Vec<u32>,
}

impl Bvh {
    /// The tree over `corners` (one entry per triangle).
    pub fn new(corners: Vec<[Vec3; 3]>) -> Bvh {
        let (nodes, order) = build(&corners);
        Bvh {
            corners,
            nodes,
            order,
        }
    }

    pub fn len(&self) -> usize {
        self.corners.len()
    }

    pub fn is_empty(&self) -> bool {
        self.corners.is_empty()
    }

    #[cfg(feature = "gpu-preview")]
    #[inline]
    pub(crate) fn nodes(&self) -> &[BvhNode] {
        &self.nodes
    }

    #[cfg(feature = "gpu-preview")]
    #[inline]
    pub(crate) fn order(&self) -> &[u32] {
        &self.order
    }

    fn slab(node: &BvhNode, origin: Vec3, inv: Vec3, t_max: f32) -> Option<f32> {
        slab(node.min, node.max, origin, inv, t_max)
    }

    /// The triangle's hit strictly inside `0..t_max`.
    fn triangle(&self, t: u32, origin: Vec3, dir: Vec3, t_max: f32) -> Option<Hit> {
        let c = &self.corners[t as usize];
        let (dist, u, v) = triangle(c, origin, dir)?;
        (dist > 0.0 && dist < t_max).then(|| Hit {
            triangle: t,
            t: dist,
            u,
            v,
            back: (c[1] - c[0]).cross(c[2] - c[0]).dot(dir) > 0.0,
        })
    }

    /// The closest triangle along the ray within `t_max`.
    pub fn closest(&self, origin: Vec3, dir: Vec3, t_max: f32) -> Option<Hit> {
        if self.nodes.is_empty() {
            return None;
        }
        let inv = dir.recip();
        let mut best: Option<Hit> = None;
        let mut limit = t_max;
        let mut stack = TraversalStack::with_root(0);
        while let Some(idx) = stack.pop() {
            let node = &self.nodes[idx as usize];
            if Self::slab(node, origin, inv, limit).is_none() {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    if let Some(h) = self.triangle(t, origin, dir, limit) {
                        limit = h.t;
                        best = Some(h);
                    }
                }
                continue;
            }
            // Nearer child last, so it is visited first.
            let first = idx + 1;
            let second = node.first;
            let d1 = Self::slab(&self.nodes[first as usize], origin, inv, limit);
            let d2 = Self::slab(&self.nodes[second as usize], origin, inv, limit);
            match (d1, d2) {
                (Some(a), Some(b)) => {
                    let (near, far) = if a <= b {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    stack.push(far);
                    stack.push(near);
                }
                (Some(_), None) => stack.push(first),
                (None, Some(_)) => stack.push(second),
                (None, None) => {}
            }
        }
        best
    }

    /// A triangle's corners.
    pub fn corners(&self, triangle: u32) -> &[Vec3; 3] {
        &self.corners[triangle as usize]
    }

    /// The point of the surface nearest `p` within `limit` of it. Boxes
    /// farther than the best triangle found are not opened, the nearer
    /// child first; of two triangles equally near, the lower index.
    pub fn nearest(&self, p: Vec3, limit: f32) -> Option<Nearest> {
        if self.nodes.is_empty() || !p.is_finite() {
            return None;
        }
        let box_distance =
            |n: &BvhNode| (n.min - p).max(p - n.max).max(Vec3::ZERO).length_squared();
        let mut best: Option<Nearest> = None;
        let mut limit_sq = limit * limit;
        let mut stack = TraversalStack::with_root(0);
        while let Some(i) = stack.pop() {
            let node = &self.nodes[i as usize];
            if box_distance(node) > limit_sq {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    let (q, u, v) = closest_on_triangle(&self.corners[t as usize], p);
                    let d = (q - p).length_squared();
                    let nearer = match &best {
                        Some(b) => d < limit_sq || (d == limit_sq && t < b.triangle),
                        None => d <= limit_sq,
                    };
                    if nearer {
                        limit_sq = d;
                        best = Some(Nearest {
                            triangle: t,
                            u,
                            v,
                            distance: d.sqrt(),
                        });
                    }
                }
                continue;
            }
            let (l, r) = (i + 1, node.first);
            if box_distance(&self.nodes[l as usize]) <= box_distance(&self.nodes[r as usize]) {
                stack.push(r);
                stack.push(l);
            } else {
                stack.push(l);
                stack.push(r);
            }
        }
        best
    }

    /// Whether any triangle lies along the ray within `t_max`.
    pub fn occluded(&self, origin: Vec3, dir: Vec3, t_max: f32) -> bool {
        self.occluded_by(origin, dir, t_max, |_| true)
    }

    /// Whether any triangle accepted by `accept` lies along the ray within
    /// `t_max`. Prunes children by slab distance and visits the nearer child
    /// first so opaque blockers exit immediately even when alpha-cutout
    /// materials exist in the scene.
    pub fn occluded_by(
        &self,
        origin: Vec3,
        dir: Vec3,
        t_max: f32,
        mut accept: impl FnMut(&Hit) -> bool,
    ) -> bool {
        if self.nodes.is_empty() {
            return false;
        }
        let inv = dir.recip();
        if Self::slab(&self.nodes[0], origin, inv, t_max).is_none() {
            return false;
        }
        let mut stack = TraversalStack::with_root(0);
        while let Some(i) = stack.pop() {
            let node = &self.nodes[i as usize];
            if node.count > 0 {
                for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    if let Some(h) = self.triangle(t, origin, dir, t_max)
                        && accept(&h)
                    {
                        return true;
                    }
                }
                continue;
            }
            let first = i + 1;
            let second = node.first;
            let d1 = Self::slab(&self.nodes[first as usize], origin, inv, t_max);
            let d2 = Self::slab(&self.nodes[second as usize], origin, inv, t_max);
            match (d1, d2) {
                (Some(a), Some(b)) => {
                    let (near, far) = if a <= b {
                        (first, second)
                    } else {
                        (second, first)
                    };
                    stack.push(far);
                    stack.push(near);
                }
                (Some(_), None) => stack.push(first),
                (None, Some(_)) => stack.push(second),
                (None, None) => {}
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traversal_stack_spills_past_64_without_dropping() {
        let mut s = TraversalStack::with_root(0);
        for i in 1..200u32 {
            s.push(i);
        }
        let mut popped = Vec::new();
        while let Some(v) = s.pop() {
            popped.push(v);
        }
        assert_eq!(popped.len(), 200);
        assert_eq!(popped[0], 199);
        assert_eq!(popped[199], 0);
    }
}
