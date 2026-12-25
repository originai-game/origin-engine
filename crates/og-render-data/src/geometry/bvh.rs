//! A bounding volume hierarchy over a mesh's triangles, for rays against
//! what is drawn (og.render.raycast): binned SAH splits into leaves of at
//! most [`LEAF`] triangles, flattened depth first, traversed nearest child
//! first. Built once per geometry (by the first ray that needs it) and kept
//! beside it; a ray in the mesh's local space answers every triangle it
//! crosses, or the nearest. It holds no corner of its own: a query takes
//! the mesh it was built over. A cooked model carries its primitives' BVHs
//! in its blob (og-cook), and [`Bvh::from_parts`] puts one back together
//! over the decoded mesh without building anything.

use crate::scene::{MeshData, Vertex};
use glam::Vec3;
pub use og_core::bvh::{BvhNode, LEAF};
use og_core::bvh::{build, slab, triangle};

type Node = BvhNode;

/// A mesh's BVH. Its queries take that mesh.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bvh {
    nodes: Vec<Node>,
    /// Triangle indices in leaf order.
    tris: Vec<u32>,
}

/// One triangle a ray crossed, in the mesh's local space.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TriangleHit {
    /// Along the ray, in units of its direction's length.
    pub t: f32,
    /// The triangle's index (three.js `faceIndex`).
    pub face: u32,
    /// The triangle's geometric normal (counter-clockwise front), unit length.
    pub normal: Vec3,
    /// The hit's barycentric weights of corners b and c.
    pub bary: [f32; 2],
    /// The uv there, interpolated.
    pub uv: [f32; 2],
}

impl Bvh {
    pub fn build(mesh: &MeshData) -> Bvh {
        BUILDS.with(|b| b.set(b.get() + 1));
        let triangles = 0..(mesh.indices.len() / 3) as u32;
        let corners: Vec<_> = triangles
            .map(|t| corners_of(mesh, t).map_or([Vec3::NAN; 3], |c| c.map(position)))
            .collect();
        let (nodes, tris) = build(&corners);
        Bvh { nodes, tris }
    }

    /// A BVH built earlier (by [`Bvh::build`] over the same mesh, then
    /// stored: a cooked model's), put back together over `mesh` without
    /// building anything: the nodes and the triangle order as
    /// [`Bvh::node_list`] and [`Bvh::order`] gave them. Refused when they do
    /// not fit the mesh (an index past its triangles, a child that is not
    /// after its parent), so a ray never leaves them.
    pub fn from_parts(mesh: &MeshData, nodes: Vec<BvhNode>, tris: Vec<u32>) -> Result<Bvh, String> {
        let count = mesh.indices.len() / 3;
        if let Some(t) = tris.iter().find(|&&t| t as usize >= count) {
            return Err(format!(
                "triangle {t} of the BVH is past the mesh's {count}"
            ));
        }
        let n = nodes.len();
        for (i, node) in nodes.iter().enumerate() {
            let ok = if node.count > 0 {
                node.first as usize + node.count as usize <= tris.len()
            } else {
                i + 1 < n && (node.first as usize) > i + 1 && (node.first as usize) < n
            };
            if !ok || !(node.min.is_finite() && node.max.is_finite()) {
                return Err(format!(
                    "BVH node {i} does not fit its {n} nodes and {} triangles",
                    tris.len()
                ));
            }
        }
        if n == 0 && !tris.is_empty() {
            return Err("a BVH of triangles without nodes".into());
        }
        Ok(Bvh { nodes, tris })
    }

    /// Its nodes, depth first (the root first).
    pub fn node_list(&self) -> &[BvhNode] {
        &self.nodes
    }

    /// The triangle indices in leaf order.
    pub fn order(&self) -> &[u32] {
        &self.tris
    }

    /// How many BVHs [`Bvh::build`] has built on this thread: what a load
    /// that should build none is measured by.
    pub fn builds() -> u64 {
        BUILDS.with(|b| b.get())
    }

    /// How many triangles it holds.
    pub fn triangles(&self) -> usize {
        self.tris.len()
    }

    /// How many nodes it has (a measure of its build).
    pub fn nodes(&self) -> usize {
        self.nodes.len()
    }

    /// The bounds of every triangle (`None` when it has none).
    pub fn bounds(&self) -> Option<(Vec3, Vec3)> {
        self.nodes.first().map(|n| (n.min, n.max))
    }

    /// The triangles of `mesh` (the one it was built over) the ray
    /// `origin + t·dir` crosses for t in `0..=max_t`, nearest first; only
    /// the nearest with `first`. Both faces of a triangle are hit.
    pub fn raycast(
        &self,
        mesh: &MeshData,
        origin: Vec3,
        dir: Vec3,
        max_t: f32,
        first: bool,
    ) -> Vec<TriangleHit> {
        let mut hits = Vec::new();
        if self.nodes.is_empty() || !dir.is_finite() || dir == Vec3::ZERO {
            return hits;
        }
        let inv = dir.recip();
        let mut limit = max_t;
        // Each with where the ray enters it.
        let mut stack: Vec<_> = self
            .entry(0, origin, inv, limit)
            .map(|d| (0u32, d))
            .into_iter()
            .collect();
        while let Some((i, enters)) = stack.pop() {
            // Pushed before a nearer hit shortened the ray.
            if enters > limit {
                continue;
            }
            let node = &self.nodes[i as usize];
            if node.count > 0 {
                for &tri in &self.tris[node.first as usize..(node.first + node.count) as usize] {
                    let Some(corners) = corners_of(mesh, tri) else {
                        continue;
                    };
                    let at = corners.map(position);
                    if let Some((t, b1, b2)) = triangle(&at, origin, dir)
                        && t <= limit
                    {
                        let [a, b, c] = at;
                        let [ua, ub, uc] = corners.map(|v| v.uv);
                        let w0 = 1.0 - b1 - b2;
                        hits.push(TriangleHit {
                            t,
                            face: tri,
                            normal: (b - a).cross(c - a).normalize_or(Vec3::Y),
                            bary: [b1, b2],
                            uv: [
                                ua[0] * w0 + ub[0] * b1 + uc[0] * b2,
                                ua[1] * w0 + ub[1] * b1 + uc[1] * b2,
                            ],
                        });
                        if first {
                            limit = t;
                        }
                    }
                }
                continue;
            }
            // Children: the nearer one is visited first (pushed last).
            let (l, r) = (i + 1, node.first);
            let dl = self.entry(l, origin, inv, limit);
            let dr = self.entry(r, origin, inv, limit);
            match (dl, dr) {
                (Some(a), Some(b)) if a <= b => stack.extend([(r, b), (l, a)]),
                (Some(a), Some(b)) => stack.extend([(l, a), (r, b)]),
                (Some(a), None) => stack.push((l, a)),
                (None, Some(b)) => stack.push((r, b)),
                (None, None) => {}
            }
        }
        og_core::sort::sort_by(&mut hits, |a, b| {
            a.t.total_cmp(&b.t).then(a.face.cmp(&b.face))
        });
        if first {
            hits.truncate(1);
        }
        hits
    }

    fn entry(&self, i: u32, origin: Vec3, inv: Vec3, limit: f32) -> Option<f32> {
        let n = &self.nodes[i as usize];
        slab(n.min, n.max, origin, inv, limit)
    }

    /// How far `p` stands from `mesh`'s nearest triangle (its surface, not its
    /// corners): what a coarser mesh's corner is off the full one by
    /// (og-cook measures a glTF's own `MSFT_lod` levels so). `None` when
    /// it holds no triangle. Boxes farther than the best triangle found
    /// are not opened, the nearer child first.
    pub fn distance(&self, mesh: &MeshData, p: Vec3) -> Option<f32> {
        self.distance_above(mesh, p, f32::NEG_INFINITY)
    }

    /// [`Bvh::distance`] when it is more than `floor`; otherwise a distance
    /// of some triangle within `floor`, the search stopping at the first
    /// one found. The early break of an exact Hausdorff distance (Taha and
    /// Hanbury 2015): a point nearer than the largest distance so far
    /// cannot raise it, so it need not find its nearest triangle.
    pub fn distance_above(&self, mesh: &MeshData, p: Vec3, floor: f32) -> Option<f32> {
        if self.nodes.is_empty() || !p.is_finite() {
            return None;
        }
        let mut best = f32::INFINITY;
        let mut stack = vec![0u32];
        while let Some(i) = stack.pop() {
            let node = &self.nodes[i as usize];
            if box_distance(node.min, node.max, p) >= best {
                continue;
            }
            if node.count > 0 {
                for &tri in &self.tris[node.first as usize..(node.first + node.count) as usize] {
                    if let Some(c) = corners_of(mesh, tri) {
                        let on = og_core::bvh::closest_on_triangle(&c.map(position), p).0;
                        best = best.min((on - p).length());
                    }
                }
                if best <= floor {
                    break;
                }
                continue;
            }
            let (l, r) = (i + 1, node.first);
            let dl = box_distance(self.nodes[l as usize].min, self.nodes[l as usize].max, p);
            let dr = box_distance(self.nodes[r as usize].min, self.nodes[r as usize].max, p);
            if dl <= dr {
                stack.extend([r, l]);
            } else {
                stack.extend([l, r]);
            }
        }
        Some(best)
    }
}

/// How far `p` is from the box (0 inside).
fn box_distance(min: Vec3, max: Vec3, p: Vec3) -> f32 {
    (min - p).max(p - max).max(Vec3::ZERO).length()
}

thread_local! {
    static BUILDS: std::cell::Cell<u64> = const { std::cell::Cell::new(0) };
}

/// The corners of `mesh`'s triangle `t`; `None` for one it does not have,
/// or that indexes past the vertices.
fn corners_of(mesh: &MeshData, t: u32) -> Option<[&Vertex; 3]> {
    let from = t as usize * 3;
    let &[a, b, c] = mesh.indices.get(from..from + 3)?.as_array::<3>()?;
    let at = |i: u32| mesh.vertices.get(i as usize);
    Some([at(a)?, at(b)?, at(c)?])
}

fn position(v: &Vertex) -> Vec3 {
    Vec3::from(v.position)
}
