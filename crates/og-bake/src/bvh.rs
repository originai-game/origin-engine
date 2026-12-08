//! The scene's triangles under og-core's bounding volume hierarchy:
//! closest-hit and any-hit queries (Möller–Trumbore), and the nearest
//! point of the surface.

use glam::Vec3;
use og_core::bvh::{BvhNode, build, slab, triangle};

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

/// Small inline traversal stack (zero heap allocation up to depth 64) that
/// spills seamlessly to a `Vec` on deep/skewed trees so subtrees are never dropped.
struct TraversalStack {
    inline: [u32; 64],
    len: usize,
    spill: Vec<u32>,
}

impl TraversalStack {
    #[inline]
    fn with_root(root: u32) -> Self {
        let mut inline = [0u32; 64];
        inline[0] = root;
        Self {
            inline,
            len: 1,
            spill: Vec::new(),
        }
    }

    #[inline]
    fn push(&mut self, v: u32) {
        if self.len < self.inline.len() {
            self.inline[self.len] = v;
            self.len += 1;
        } else {
            self.spill.push(v);
        }
    }

    #[inline]
    fn pop(&mut self) -> Option<u32> {
        if let Some(v) = self.spill.pop() {
            return Some(v);
        }
        if self.len > 0 {
            self.len -= 1;
            Some(self.inline[self.len])
        } else {
            None
        }
    }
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
        if self.nodes.is_empty() {
            return false;
        }
        let inv = dir.recip();
        let mut stack = TraversalStack::with_root(0);
        while let Some(i) = stack.pop() {
            let node = &self.nodes[i as usize];
            if Self::slab(node, origin, inv, t_max).is_none() {
                continue;
            }
            if node.count > 0 {
                for &t in &self.order[node.first as usize..(node.first + node.count) as usize] {
                    if self.triangle(t, origin, dir, t_max).is_some() {
                        return true;
                    }
                }
                continue;
            }
            stack.push(i + 1);
            stack.push(node.first);
        }
        false
    }
}

/// The point of a triangle nearest `p`, with the weights of its second and
/// third corners (Ericson, Real-Time Collision Detection §5.1.5: the
/// Voronoi region of a corner, an edge or the face).
fn closest_on_triangle(c: &[Vec3; 3], p: Vec3) -> (Vec3, f32, f32) {
    let [a, b, cc] = *c;
    let (ab, ac, ap) = (b - a, cc - a, p - a);
    let (d1, d2) = (ab.dot(ap), ac.dot(ap));
    if d1 <= 0.0 && d2 <= 0.0 {
        return (a, 0.0, 0.0);
    }
    let bp = p - b;
    let (d3, d4) = (ab.dot(bp), ac.dot(bp));
    if d3 >= 0.0 && d4 <= d3 {
        return (b, 1.0, 0.0);
    }
    let vc = d1 * d4 - d3 * d2;
    if vc <= 0.0 && d1 >= 0.0 && d3 <= 0.0 {
        let u = d1 / (d1 - d3);
        return (a + ab * u, u, 0.0);
    }
    let cp = p - cc;
    let (d5, d6) = (ab.dot(cp), ac.dot(cp));
    if d6 >= 0.0 && d5 <= d6 {
        return (cc, 0.0, 1.0);
    }
    let vb = d5 * d2 - d1 * d6;
    if vb <= 0.0 && d2 >= 0.0 && d6 <= 0.0 {
        let v = d2 / (d2 - d6);
        return (a + ac * v, 0.0, v);
    }
    let va = d3 * d6 - d5 * d4;
    if va <= 0.0 && d4 - d3 >= 0.0 && d5 - d6 >= 0.0 {
        let v = (d4 - d3) / ((d4 - d3) + (d5 - d6));
        return (b + (cc - b) * v, 1.0 - v, v);
    }
    let sum = va + vb + vc;
    if sum.abs() < 1e-30 {
        // A degenerate triangle: its first corner.
        return (a, 0.0, 0.0);
    }
    let (u, v) = (vb / sum, vc / sum);
    (a + ab * u + ac * v, u, v)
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
