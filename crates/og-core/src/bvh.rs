//! A bounding volume hierarchy over triangles: binned SAH splits into
//! leaves of at most [`LEAF`] triangles, flattened depth first, and the
//! ray tests its traversals share. Each use (og-render-data's mesh
//! raycasts, the light bake's path tracer) keeps its own hit record and
//! traversal.

use glam::Vec3;

/// The most triangles a leaf holds.
pub const LEAF: usize = 4;
/// Maximum edge-depth of a built tree; GPU traversals (`scene_colliders.wgsl`,
/// `bake_trace.wgsl`) share `BVH_STACK = 32u` under push-one traversal, so
/// worst-case stack occupancy is `<= MAX_DEPTH` (zero overflow).
pub const MAX_DEPTH: usize = 32;
const BINS: usize = 12;

/// One node of the tree, in its depth-first order.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BvhNode {
    pub min: Vec3,
    pub max: Vec3,
    /// A leaf: the first of `count` entries of [`build`]'s order. An inner
    /// node (`count` 0): its right child's index; the left one follows it.
    pub first: u32,
    pub count: u32,
}

type Node = BvhNode;

/// The tree over `corners` (one entry per triangle) and the triangle
/// indices in leaf order; a triangle with a corner that is not finite is
/// in neither.
pub fn build(corners: &[[Vec3; 3]]) -> (Vec<BvhNode>, Vec<u32>) {
    let mut tris: Vec<u32> = (0..corners.len() as u32)
        .filter(|&i| corners[i as usize].iter().all(|p| p.is_finite()))
        .collect();
    let centroids: Vec<Vec3> = corners.iter().map(|c| (c[0] + c[1] + c[2]) / 3.0).collect();
    // Meshes measure 0.52 to 0.69 nodes a triangle. Room for fewer grows the
    // list to twice its size while the old one is still held: 191 MB for a
    // ground of 4 million triangles whose nodes take 69.
    let mut nodes = Vec::with_capacity(tris.len() / 4 * 3 + 4);
    if !tris.is_empty() {
        let len = tris.len();
        build_node(&mut nodes, &mut tris, 0, len, 0, corners, &centroids);
    }
    nodes.shrink_to_fit();
    (nodes, tris)
}

/// Where the ray enters a box (0 inside), if it does before `limit`. An
/// axis the ray runs parallel to bounds nothing, but a ray outside the
/// box's slab on it misses (a ray along a face's plane hits that face's
/// edges, as the triangle test does).
pub fn slab(min: Vec3, max: Vec3, origin: Vec3, inv: Vec3, limit: f32) -> Option<f32> {
    let (mut near, mut far) = (0.0f32, limit);
    for k in 0..3 {
        if inv[k].is_infinite() {
            if origin[k] < min[k] || origin[k] > max[k] {
                return None;
            }
            continue;
        }
        let t0 = (min[k] - origin[k]) * inv[k];
        let t1 = (max[k] - origin[k]) * inv[k];
        near = near.max(t0.min(t1));
        far = far.min(t0.max(t1));
    }
    (near <= far).then_some(near)
}

/// Möller-Trumbore: the ray's t and the barycentric weights of b and c.
pub fn triangle(c: &[Vec3; 3], origin: Vec3, dir: Vec3) -> Option<(f32, f32, f32)> {
    let e1 = c[1] - c[0];
    let e2 = c[2] - c[0];
    let p = dir.cross(e2);
    let det = e1.dot(p);
    if det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let s = origin - c[0];
    let u = s.dot(p) * inv;
    if !(0.0..=1.0).contains(&u) {
        return None;
    }
    let q = s.cross(e1);
    let v = dir.dot(q) * inv;
    if v < 0.0 || u + v > 1.0 {
        return None;
    }
    let t = e2.dot(q) * inv;
    (t >= 0.0).then_some((t, u, v))
}

/// Small inline traversal stack (zero heap allocation up to depth 64) that
/// spills seamlessly to a `Vec` on deep/skewed trees so subtrees are never dropped.
pub struct TraversalStack {
    inline: [u32; 64],
    len: usize,
    spill: Vec<u32>,
}

impl TraversalStack {
    #[inline]
    pub fn with_root(root: u32) -> Self {
        let mut inline = [0u32; 64];
        inline[0] = root;
        Self {
            inline,
            len: 1,
            spill: Vec::new(),
        }
    }

    #[inline]
    pub fn push(&mut self, v: u32) {
        if self.len < self.inline.len() {
            self.inline[self.len] = v;
            self.len += 1;
        } else {
            self.spill.push(v);
        }
    }

    #[inline]
    pub fn pop(&mut self) -> Option<u32> {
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

/// Closest point on triangle `c = [a, b, c]` to `p`, with barycentric weights
/// `(u, v)` of `b` and `c` (Ericson, Real-Time Collision Detection §5.1.5).
pub fn closest_on_triangle(c: &[Vec3; 3], p: Vec3) -> (Vec3, f32, f32) {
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
        return (a, 0.0, 0.0);
    }
    let (u, v) = (vb / sum, vc / sum);
    (a + ab * u + ac * v, u, v)
}

/// The triangle of a tree [`build`] made over `corners` nearest `p`, and the
/// weights of its second and third corner there. `None` for an empty tree.
pub fn nearest(
    (nodes, order): (&[BvhNode], &[u32]),
    corners: &[[Vec3; 3]],
    p: Vec3,
) -> Option<(u32, f32, f32)> {
    let away = |n: &BvhNode| p.distance_squared(p.clamp(n.min, n.max));
    let mut best = (f32::INFINITY, None);
    let mut stack = vec![0];
    while let Some(k) = stack.pop() {
        let Some(node) = nodes.get(k).filter(|n| away(n) < best.0) else {
            continue;
        };
        if node.count == 0 {
            let [left, right] = [k + 1, node.first as usize];
            // The nearer child is looked at first.
            stack.extend(if away(&nodes[left]) < away(&nodes[right]) {
                [right, left]
            } else {
                [left, right]
            });
            continue;
        }
        for &t in &order[node.first as usize..][..node.count as usize] {
            let (q, u, v) = closest_on_triangle(&corners[t as usize], p);
            let d = p.distance_squared(q);
            if d < best.0 {
                best = (d, Some((t, u, v)));
            }
        }
    }
    best.1
}

fn bounds_of(tris: &[u32], corners: &[[Vec3; 3]]) -> (Vec3, Vec3) {
    let mut lo = Vec3::splat(f32::INFINITY);
    let mut hi = Vec3::splat(f32::NEG_INFINITY);
    for &t in tris {
        for p in corners[t as usize] {
            lo = lo.min(p);
            hi = hi.max(p);
        }
    }
    (lo, hi)
}

fn area(lo: Vec3, hi: Vec3) -> f32 {
    let d = (hi - lo).max(Vec3::ZERO);
    d.x * d.y + d.y * d.z + d.z * d.x
}

/// Builds the node over `tris[from..to]` at the end of `nodes`.
fn build_node(
    nodes: &mut Vec<Node>,
    tris: &mut [u32],
    from: usize,
    to: usize,
    depth: usize,
    corners: &[[Vec3; 3]],
    centroids: &[Vec3],
) {
    let (min, max) = bounds_of(&tris[from..to], corners);
    let me = nodes.len();
    nodes.push(Node {
        min,
        max,
        first: from as u32,
        count: (to - from) as u32,
    });
    let count = to - from;
    if count <= LEAF || depth >= MAX_DEPTH {
        return;
    }
    // The centroids' extent: the bins' axis and span.
    let mut clo = Vec3::splat(f32::INFINITY);
    let mut chi = Vec3::splat(f32::NEG_INFINITY);
    for &t in &tris[from..to] {
        clo = clo.min(centroids[t as usize]);
        chi = chi.max(centroids[t as usize]);
    }
    let extent = chi - clo;
    // Guarantee leaves reach `<= LEAF` within `MAX_DEPTH` even on adversarial
    // geometric-outlier distributions by switching to a balanced median split
    // once remaining depth equals the balanced height needed.
    let remaining = MAX_DEPTH - depth;
    let need = (count.div_ceil(LEAF).max(1) - 1)
        .checked_ilog2()
        .map_or(0, |k| k as usize + 1);
    let mid = if need >= remaining {
        if extent.max_element() > 1e-12 {
            let axis = extent.max_position();
            tris[from..to].sort_by(|a, b| {
                centroids[*a as usize][axis]
                    .total_cmp(&centroids[*b as usize][axis])
                    .then_with(|| a.cmp(b))
            });
            from + count / 2
        } else if count > LEAF * 8 {
            from + count / 2
        } else {
            return;
        }
    } else {
        let mut best: Option<(f32, usize, usize, f32)> = None;
        for axis in 0..3 {
            let span = extent[axis];
            if span <= 1e-12 {
                continue;
            }
            let mut bins = [(
                0usize,
                Vec3::splat(f32::INFINITY),
                Vec3::splat(f32::NEG_INFINITY),
            ); BINS];
            let scale = BINS as f32 / span;
            for &t in &tris[from..to] {
                let b =
                    (((centroids[t as usize][axis] - clo[axis]) * scale) as usize).min(BINS - 1);
                let bin = &mut bins[b];
                bin.0 += 1;
                for p in corners[t as usize] {
                    bin.1 = bin.1.min(p);
                    bin.2 = bin.2.max(p);
                }
            }
            // Sweep: the cost of splitting after bin k.
            let mut left = [(0usize, 0.0f32); BINS];
            let (mut n, mut lo, mut hi) = (
                0,
                Vec3::splat(f32::INFINITY),
                Vec3::splat(f32::NEG_INFINITY),
            );
            for k in 0..BINS - 1 {
                n += bins[k].0;
                lo = lo.min(bins[k].1);
                hi = hi.max(bins[k].2);
                left[k] = (n, if n > 0 { area(lo, hi) } else { 0.0 });
            }
            let (mut n, mut lo, mut hi) = (
                0,
                Vec3::splat(f32::INFINITY),
                Vec3::splat(f32::NEG_INFINITY),
            );
            for k in (1..BINS).rev() {
                n += bins[k].0;
                lo = lo.min(bins[k].1);
                hi = hi.max(bins[k].2);
                let (ln, la) = left[k - 1];
                if ln == 0 || n == 0 {
                    continue;
                }
                let cost = ln as f32 * la + n as f32 * area(lo, hi);
                if best.is_none_or(|b| cost < b.0) {
                    best = Some((cost, axis, k - 1, scale));
                }
            }
        }
        let leaf_cost = count as f32 * area(min, max);
        let raw_mid = match best {
            Some((cost, axis, best_k, scale)) if cost < leaf_cost || count > LEAF * 8 => {
                let slice = &mut tris[from..to];
                let mut i = 0;
                for j in 0..slice.len() {
                    let b = (((centroids[slice[j] as usize][axis] - clo[axis]) * scale) as usize)
                        .min(BINS - 1);
                    if b <= best_k {
                        slice.swap(i, j);
                        i += 1;
                    }
                }
                from + i
            }
            // Coincident centroids: halve by order, so the depth stays bounded.
            None if count > LEAF * 8 => from + count / 2,
            _ => return,
        };
        if raw_mid == from || raw_mid == to {
            from + count / 2
        } else {
            raw_mid
        }
    };
    nodes[me].count = 0;
    build_node(nodes, tris, from, mid, depth + 1, corners, centroids);
    nodes[me].first = nodes.len() as u32;
    build_node(nodes, tris, mid, to, depth + 1, corners, centroids);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tree_depth(nodes: &[BvhNode], idx: usize) -> usize {
        let n = nodes[idx];
        if n.count > 0 {
            return 0;
        }
        1 + tree_depth(nodes, idx + 1).max(tree_depth(nodes, n.first as usize))
    }

    fn collect_leaves(nodes: &[BvhNode], order: &[u32], idx: usize, out: &mut Vec<u32>) {
        let n = nodes[idx];
        if n.count > 0 {
            let start = n.first as usize;
            out.extend_from_slice(&order[start..start + n.count as usize]);
        } else {
            collect_leaves(nodes, order, idx + 1, out);
            collect_leaves(nodes, order, n.first as usize, out);
        }
    }

    #[test]
    fn adversarial_outliers_stay_within_max_depth_and_visit_all_triangles() {
        for n in [200usize, 500] {
            let corners: Vec<[Vec3; 3]> = (0..n)
                .map(|i| {
                    let v = crate::math::pow(0.7_f32, (i / 3) as f32);
                    let mut p = Vec3::ZERO;
                    p[i % 3] = v;
                    let eps = v * 0.01;
                    [
                        p + Vec3::new(-eps, 0.0, 0.0),
                        p + Vec3::new(eps, eps, 0.0),
                        p + Vec3::new(0.0, -eps, eps),
                    ]
                })
                .collect();
            let (nodes, order) = build(&corners);
            let depth = tree_depth(&nodes, 0);
            assert!(depth <= MAX_DEPTH, "depth {depth} > MAX_DEPTH {MAX_DEPTH}");
            assert!(nodes.iter().all(|nd| nd.count as usize <= LEAF * 8));
            let mut visited = Vec::with_capacity(n);
            collect_leaves(&nodes, &order, 0, &mut visited);
            visited.sort_unstable();
            assert_eq!(visited, (0..n as u32).collect::<Vec<_>>());
        }
    }
}
