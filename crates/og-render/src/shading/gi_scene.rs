//! The simplified scene the probe GI traces (`gi_probes.rs`), the software
//! path Lumen takes where there is no hardware ray tracing (WebGPU has
//! none): a two-level bounding volume hierarchy built on the CPU and read
//! by `gi_trace.wgsl` from one storage buffer.
//!
//! - Each mesh and terrain an instance draws is one bottom level, built
//!   once per mesh revision: its triangles in its own space (a mesh past
//!   [`MAX_BLAS_TRIANGLES`], and a crown past [`MAX_LEAVES`], is simplified by
//!   vertex clustering first, onto cells [`CELL`] or more wide in the world, so
//!   what it costs to trace goes by its size and not by how it was cut into
//!   meshes; a terrain's heights at no more than [`TERRAIN_SAMPLES`] a side), under a
//!   binned surface-area-heuristic BVH. A terrain that joins a world being
//!   played brings its levels, made away from the frame ([`TracedGround`]).
//! - The top level is over the instances (each its world-to-local
//!   transform, its level's root, and its material's albedo, leaf
//!   transmission and emission), in two trees: one kept over what stands,
//!   one refitted over what moves (top.rs).
//!
//! The buffer is `[bottom levels and the standing tree][the rest of the top
//! level]`. Each bottom level, and the standing tree, keeps its own slot of
//! the first part ([`Slot`]): a source that
//! comes, goes or is revised packs and uploads its slot alone
//! ([`GiScene::dirty_ranges`]), the others staying where they are, and a
//! freed slot is given to the next level it fits. The slots are laid out
//! again from the start only when more than half of the part is free. The
//! rest of the top level follows the last slot and is written every frame an
//! instance changes. Every link is the absolute vec4 index of what it names, so the
//! shader adds no bases. Layout, in vec4:
//!
//! - a node, two: `(min, link)`, `(max, count)`. With count 0 an interior
//!   node, `link` its left child (the right one follows it); else a leaf of
//!   `count` triangles (or instances at the top), `link` the first.
//! - a triangle, three: its corners (xyz position, w packed pigment).
//! - an instance, [`INSTANCE_STRIDE`]: the three rows of its world-to-local
//!   transform, `(its level's root, the share of the rays that meet it which
//!   it stops, less than 0 where it has one side, one past its colours' first
//!   word in gi_colors.rs's buffer or 0, its level's first triangle)`,
//!   `(albedo, without the map where it has colours, foliage)`,
//!   `(emission, how wide it shows where the probes sample it: top.rs glow)`.
//! - last, the small emitters the probes sample ([`GiScene::glows`]): `(how
//!   many, the light the brightest left out gives, 0, 0)`, then two each:
//!   `(its middle, its record)`, `(its outline in its own space, for the
//!   world's areas)`.

use glam::{IVec3, Mat4, Vec2, Vec3, Vec4};
use rustc_hash::{FxHashMap, FxHashSet};
use std::ops::Range;
use std::sync::Arc;

mod top;

/// The most triangles a bottom level keeps; a larger mesh is simplified.
pub(crate) const MAX_BLAS_TRIANGLES: usize = 8192;
/// The most leaves of a crown kept as they are; of one with more, as few are
/// left as can stop the light it stops, down to so many. A ray through a crown
/// walks most of the leaves on its way.
pub(crate) const MAX_LEAVES: usize = 1024;
/// The least side of the cells a mesh past that is simplified onto, in metres
/// of the world as its largest copy stands there (and under twice that): a
/// quarter of the finest probes' usual spacing.
const CELL: f32 = 0.25;
/// The fewest cells along such a mesh's longest side (a small lamp keeps its
/// shape), and the most.
const CELLS: [f32; 2] = [8.0, 64.0];
/// A rim is kept where it takes no more than one in this many of a mesh's
/// triangles.
const RIM_SHARE: usize = 4;
/// A terrain's samples a side in its bottom level, at most.
pub(crate) const TERRAIN_SAMPLES: u32 = 129;
/// And at least, where the scene would not fit the device's buffer
/// ([`GiScene::fit`]).
const LEAST_TERRAIN_SAMPLES: u32 = 17;
/// The most vec4 the top level takes an instance: its record and two nodes.
const TOP_STRIDE: usize = INSTANCE_STRIDE + 4;
/// The most instances the top level holds (the nearest the camera).
pub(crate) const MAX_INSTANCES: usize = 16384;
/// Deepest TLAS / BLAS tree depths; `gi_trace.wgsl` shares one unified stack
/// (`GI_STACK = 40u`) across both levels under push-far-only traversal, so
/// worst-case occupancy is `TLAS_MAX_DEPTH + BLAS_MAX_DEPTH == 40` (zero overflow).
pub(crate) const TLAS_MAX_DEPTH: usize = 20;
pub(crate) const BLAS_MAX_DEPTH: usize = 20;
const _: () = assert!(TLAS_MAX_DEPTH + BLAS_MAX_DEPTH == 40);
/// The vec4 of an instance record.
pub(crate) const INSTANCE_STRIDE: usize = 6;
const LEAF_TRIANGLES: usize = 4;
const LEAF_INSTANCES: usize = 2;
const BINS: usize = 12;

#[derive(Clone, Copy, Debug, PartialEq)]
struct Aabb {
    min: Vec3,
    max: Vec3,
}

impl Aabb {
    const EMPTY: Aabb = Aabb {
        min: Vec3::splat(f32::INFINITY),
        max: Vec3::splat(f32::NEG_INFINITY),
    };

    fn grow(&mut self, p: Vec3) {
        self.min = self.min.min(p);
        self.max = self.max.max(p);
    }

    fn union(&mut self, b: &Aabb) {
        self.min = self.min.min(b.min);
        self.max = self.max.max(b.max);
    }

    fn area(&self) -> f32 {
        let d = (self.max - self.min).max(Vec3::ZERO);
        d.x * d.y + d.y * d.z + d.z * d.x
    }

    fn centre(&self) -> Vec3 {
        0.5 * (self.min + self.max)
    }
}

/// A node before it is packed: a leaf's `link` is its first item in the
/// tree's order, an interior node's its left child.
#[derive(Clone, Copy, Debug)]
struct Node {
    bounds: Aabb,
    link: u32,
    count: u32,
}

/// A hierarchy over items: its nodes (the root first) and the items in the
/// order its leaves name them.
#[derive(Clone, Debug, Default)]
struct Bvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

/// Refit leaves in tree order, then their parents. Children always follow
/// their parent in the node array, so one backwards pass suffices.
fn refit(nodes: &mut [Node], leaf: impl Fn(&mut Aabb, Range<usize>)) {
    for i in (0..nodes.len()).rev() {
        let Node { link, count, .. } = nodes[i];
        let link = link as usize;
        let mut bounds = Aabb::EMPTY;
        if count > 0 {
            leaf(&mut bounds, link..link + count as usize);
        } else if link > i {
            bounds.union(&nodes[link].bounds);
            bounds.union(&nodes[link + 1].bounds);
        }
        nodes[i].bounds = bounds;
    }
}

/// Builds a hierarchy over items with these bounds, with at most `leaf`
/// items a leaf where the tree is not too deep.
fn build(boxes: &[Aabb], leaf: usize, max_depth: usize) -> Bvh {
    let mut build = Build::new(boxes, leaf, max_depth);
    while build.step(boxes) {}
    build.bvh
}

/// A part of the items, `start..end` of the tree's order, whose node is
/// still to be made.
#[derive(Clone, Copy, Debug)]
struct Part {
    node: usize,
    start: usize,
    end: usize,
    depth: usize,
}

/// A binned-SAH hierarchy (Wald, "On fast construction of SAH-based
/// bounding volume hierarchies", 2007) part way built, a node a step.
#[derive(Clone, Debug)]
struct Build {
    bvh: Bvh,
    centres: Vec<Vec3>,
    leaf: usize,
    max_depth: usize,
    /// The parts left, the next one last: a node's left side whole before
    /// its right.
    left: Vec<Part>,
}

impl Build {
    fn new(boxes: &[Aabb], leaf: usize, max_depth: usize) -> Build {
        let mut nodes = Vec::with_capacity(2 * boxes.len().max(1));
        nodes.push(Node {
            bounds: Aabb::EMPTY,
            link: 0,
            count: 0,
        });
        Build {
            bvh: Bvh {
                nodes,
                order: (0..boxes.len() as u32).collect(),
            },
            centres: boxes.iter().map(Aabb::centre).collect(),
            leaf,
            max_depth,
            left: vec![Part {
                node: 0,
                start: 0,
                end: boxes.len(),
                depth: 0,
            }],
        }
    }

    /// Makes the next node of the hierarchy over `boxes`, those it was begun
    /// with; whether there was one.
    fn step(&mut self, boxes: &[Aabb]) -> bool {
        let Some(part) = self.left.pop() else {
            return false;
        };
        let Part {
            node,
            start,
            end,
            depth,
        } = part;
        if let Some(mid) = split(
            &mut self.bvh,
            boxes,
            &self.centres,
            part,
            self.leaf,
            self.max_depth,
        ) {
            let left = self.bvh.nodes[node].link as usize;
            let depth = depth + 1;
            self.left.push(Part {
                node: left + 1,
                start: mid,
                end,
                depth,
            });
            self.left.push(Part {
                node: left,
                start,
                end: mid,
                depth,
            });
        }
        true
    }
}

/// Makes `part`'s node: a leaf, or one with two children still to be made,
/// whose items part at the answer.
fn split(
    bvh: &mut Bvh,
    boxes: &[Aabb],
    centres: &[Vec3],
    part: Part,
    leaf: usize,
    max_depth: usize,
) -> Option<usize> {
    let Part {
        node,
        start,
        end,
        depth,
    } = part;
    let mut bounds = Aabb::EMPTY;
    let mut spread = Aabb::EMPTY;
    for &i in &bvh.order[start..end] {
        bounds.union(&boxes[i as usize]);
        spread.grow(centres[i as usize]);
    }
    let count = end - start;
    let extent = spread.max - spread.min;
    let make_leaf = |bvh: &mut Bvh| {
        bvh.nodes[node] = Node {
            bounds,
            link: start as u32,
            count: count.max(1) as u32,
        };
    };
    if count <= leaf || depth >= max_depth || extent.max_element() <= 0.0 {
        make_leaf(bvh);
        return None;
    }
    // Guarantee leaves reach `<= leaf` within `max_depth` even on adversarial
    // geometric-outlier distributions by switching to a balanced median split
    // once remaining depth equals the balanced height needed.
    let remaining = max_depth - depth;
    let need = (count.div_ceil(leaf).max(1) - 1)
        .checked_ilog2()
        .map_or(0, |k| k as usize + 1);
    let mid = if need >= remaining {
        let axis = extent.max_position();
        bvh.order[start..end]
            .sort_by(|a, b| centres[*a as usize][axis].total_cmp(&centres[*b as usize][axis]));
        start + count / 2
    } else {
        // The cheapest of BINS - 1 planes on each axis.
        let mut best = (f32::INFINITY, 0usize, 0usize);
        for axis in 0..3 {
            if extent[axis] <= 0.0 {
                continue;
            }
            let scale = BINS as f32 / extent[axis];
            let bin_of = |c: Vec3| (((c[axis] - spread.min[axis]) * scale) as usize).min(BINS - 1);
            let mut bins = [(Aabb::EMPTY, 0usize); BINS];
            for &i in &bvh.order[start..end] {
                let b = &mut bins[bin_of(centres[i as usize])];
                b.0.union(&boxes[i as usize]);
                b.1 += 1;
            }
            let mut right = [(0.0f32, 0usize); BINS];
            let (mut acc, mut n) = (Aabb::EMPTY, 0);
            for k in (1..BINS).rev() {
                acc.union(&bins[k].0);
                n += bins[k].1;
                right[k] = (acc.area(), n);
            }
            let (mut acc, mut n) = (Aabb::EMPTY, 0);
            for k in 0..BINS - 1 {
                acc.union(&bins[k].0);
                n += bins[k].1;
                let (ra, rn) = right[k + 1];
                if n == 0 || rn == 0 {
                    continue;
                }
                let cost = acc.area() * n as f32 + ra * rn as f32;
                if cost < best.0 {
                    best = (cost, axis, k);
                }
            }
        }
        if best.0.is_finite() {
            let (axis, k) = (best.1, best.2);
            let scale = BINS as f32 / extent[axis];
            let order = &mut bvh.order[start..end];
            let mut i = 0;
            for j in 0..order.len() {
                let c = centres[order[j] as usize];
                if ((((c[axis] - spread.min[axis]) * scale) as usize).min(BINS - 1)) <= k {
                    order.swap(i, j);
                    i += 1;
                }
            }
            start + i
        } else {
            // Every centre in one bin on every axis: halves by the median.
            let axis = extent.max_position();
            bvh.order[start..end]
                .sort_by(|a, b| centres[*a as usize][axis].total_cmp(&centres[*b as usize][axis]));
            start + count / 2
        }
    };
    let mid = if mid == start || mid == end {
        start + count / 2
    } else {
        mid
    };
    let left = bvh.nodes.len();
    bvh.nodes.extend(
        [Node {
            bounds: Aabb::EMPTY,
            link: 0,
            count: 0,
        }; 2],
    );
    bvh.nodes[node] = Node {
        bounds,
        link: left as u32,
        count: 0,
    };
    Some(mid)
}

/// Appends `bvh`'s nodes as they stand at vec4 `at` of the buffer, a leaf
/// linking to its first item at `items + stride × index` (the items laid
/// out in the tree's order).
fn pack_nodes(bvh: &Bvh, at: usize, items: usize, stride: usize, out: &mut Vec<[f32; 4]>) {
    for n in &bvh.nodes {
        let link = if n.count == 0 {
            at + 2 * n.link as usize
        } else {
            items + stride * n.link as usize
        };
        out.push(n.bounds.min.extend(f32::from_bits(link as u32)).to_array());
        out.push(n.bounds.max.extend(f32::from_bits(n.count)).to_array());
    }
}

/// A bottom level before it is placed: its tree and its triangles in the
/// tree's order.
#[derive(Clone, Debug)]
pub(crate) struct Level {
    bvh: Bvh,
    triangles: Vec<[Vec4; 3]>,
    /// Each triangle's texture coordinates, in the same order; a terrain has
    /// none.
    uvs: Vec<[Vec2; 3]>,
    /// What it shows from afar ([`outline`]).
    outline: Vec4,
    /// The area of the mesh it was made from over its own: simplified, a
    /// crown of small leaves is fewer and far larger ones.
    share: f32,
}

/// The areas `triangles` show along each axis of their space, and where between
/// an ellipsoid's (0) and a box's (1) what they show aslant lies
/// (gi_trace.wgsl `gi_shown`). All 0 where they enclose nothing: from
/// some side such a sheet shows its back.
fn outline(triangles: &[[Vec4; 3]]) -> Vec4 {
    let (mut sum, mut axes, mut aslant, mut area) = (Vec3::ZERO, Vec3::ZERO, 0.0, 0.0);
    for t in triangles {
        let [a, b, c] = t.map(Vec4::truncate);
        // (Twice its area; a closed shape shows half of its faces'.)
        let n = (b - a).cross(c - a);
        sum += n;
        area += n.length();
        axes += 0.25 * n.abs();
        let corners = [[1., 1., 1.], [-1., 1., 1.], [1., -1., 1.], [1., 1., -1.]];
        aslant += (corners.iter())
            .map(|&w| 0.0625 * n.dot(Vec3::from(w)).abs())
            .sum::<f32>();
    }
    if area <= 0.0 || sum.length() > 1e-3 * area {
        return Vec4::ZERO;
    }
    let (round, square) = (axes.length(), axes.element_sum());
    axes.extend(((aslant - round) / (square - round).max(1e-12)).clamp(0.0, 1.0))
}

/// A [`Level`] part way built.
#[derive(Clone, Debug)]
struct LevelBuild {
    triangles: Vec<[Vec4; 3]>,
    boxes: Vec<Aabb>,
    build: Build,
}

impl LevelBuild {
    fn new(triangles: Vec<[Vec4; 3]>) -> LevelBuild {
        let boxes: Vec<Aabb> = triangles
            .iter()
            .map(|t| {
                let mut b = Aabb::EMPTY;
                t.iter().for_each(|&p| b.grow(p.truncate()));
                b
            })
            .collect();
        let build = Build::new(&boxes, LEAF_TRIANGLES, BLAS_MAX_DEPTH);
        LevelBuild {
            triangles,
            boxes,
            build,
        }
    }

    /// Builds the next part; the level after the last.
    fn step(&mut self) -> Option<Level> {
        if self.build.step(&self.boxes) {
            return None;
        }
        let bvh = std::mem::take(&mut self.build.bvh);
        let triangles: Vec<_> = (bvh.order.iter())
            .map(|&i| self.triangles[i as usize])
            .collect();
        Some(Level {
            bvh,
            outline: outline(&triangles),
            triangles,
            uvs: Vec::new(),
            share: 1.0,
        })
    }
}

impl Level {
    pub fn new(triangles: Vec<[Vec4; 3]>) -> Level {
        let mut build = LevelBuild::new(triangles);
        loop {
            if let Some(level) = build.step() {
                return level;
            }
        }
    }

    /// It over `triangles`, each in the place of the one it was built from in
    /// the same order: the same tree, its boxes drawn round them.
    fn refit(&self, triangles: &[[Vec4; 3]]) -> Level {
        let mut bvh = self.bvh.clone();
        let triangles: Vec<[Vec4; 3]> =
            (bvh.order.iter()).map(|&i| triangles[i as usize]).collect();
        refit(&mut bvh.nodes, |bounds, range| {
            for p in triangles[range].iter().flatten() {
                bounds.grow(p.truncate());
            }
        });
        Level {
            outline: outline(&triangles),
            bvh,
            triangles,
            uvs: Vec::new(),
            share: self.share,
        }
    }

    /// The level of a mesh ([`mesh_triangles`]) with its texture coordinates.
    pub fn textured(
        mesh: &crate::MeshData,
        max: usize,
        cell: Option<f32>,
        coverage: Option<f32>,
    ) -> Level {
        let (triangles, uvs) = mesh_triangles(mesh, max, cell, coverage);
        let own = area(&triangles);
        let whole = mesh_area(mesh);
        let mut level = Level::new(triangles);
        level.share = if own > 0.0 { whole / own } else { 1.0 };
        level.uvs = (level.bvh.order.iter()).map(|&i| uvs[i as usize]).collect();
        level
    }

    pub fn triangles(&self) -> &[[Vec4; 3]] {
        &self.triangles
    }

    pub fn uvs(&self) -> &[[Vec2; 3]] {
        &self.uvs
    }

    fn words(&self) -> usize {
        2 * self.bvh.nodes.len() + 3 * self.triangles.len()
    }

    /// Packs it into `out`, the buffer's words from vec4 `at` (its root
    /// there): [`Self::words`] of them.
    fn pack(&self, at: usize, out: &mut [[f32; 4]]) {
        let mut packed = Vec::with_capacity(self.words());
        let tris = at + 2 * self.bvh.nodes.len();
        pack_nodes(&self.bvh, at, tris, 3, &mut packed);
        for t in &self.triangles {
            for p in t {
                packed.push(p.to_array());
            }
        }
        out.copy_from_slice(&packed);
    }
}

/// Twice the area of `triangles`.
fn area(triangles: &[[Vec4; 3]]) -> f32 {
    (triangles.iter())
        .map(|t| t.map(Vec4::truncate))
        .map(|[a, b, c]| (b - a).cross(c - a).length())
        .sum()
}

/// Twice the area of `mesh`.
fn mesh_area(mesh: &crate::MeshData) -> f32 {
    (mesh.indices.as_chunks::<3>().0.iter())
        .filter(|t| t.iter().all(|&i| (i as usize) < mesh.vertices.len()))
        .map(|t| t.map(|i| Vec3::from(mesh.vertices[i as usize].position)))
        .map(|[a, b, c]| (b - a).cross(c - a).length())
        .sum()
}

// The fourth lane holds an exact 24-bit integer. Square-root encoding keeps
// dark pigments distinct; gi_trace decodes before linear interpolation.
fn corner(position: Vec3, color: Vec3) -> Vec4 {
    let [r, g, b] = color
        .to_array()
        .map(|v| (v.clamp(0., 1.).sqrt() * 255.).round() as u32);
    position.extend((r | g << 8 | b << 16) as f32)
}

/// The side of a mesh's cells, in its own units, at [`Source::Mesh`]'s
/// detail.
pub(crate) fn mesh_cell(detail: i32) -> f32 {
    CELL * (-detail as f32).exp2()
}

/// The vertices of `mesh` on an edge that one triangle alone has, each with
/// the first vertex at its place: where a surface cut into meshes goes on in
/// the next. None where they are more than `most`: leaves are all rim, and
/// meet nothing.
fn rim(mesh: &crate::MeshData, most: usize) -> FxHashMap<u32, u32> {
    let mut places = FxHashMap::default();
    let first: Vec<u32> = (0..)
        .zip(&mesh.vertices)
        .map(|(i, v)| {
            // Adding 0 makes one of the two zeros.
            *places
                .entry(v.position.map(|x| (x + 0.0).to_bits()))
                .or_insert(i)
        })
        .collect();
    let mut edges: FxHashMap<(u32, u32), u32> = FxHashMap::default();
    for t in mesh.indices.as_chunks::<3>().0 {
        let place = |i: u32| first.get(i as usize).copied();
        let (Some(a), Some(b), Some(c)) = (place(t[0]), place(t[1]), place(t[2])) else {
            continue;
        };
        if a == b || b == c || c == a {
            continue;
        }
        for (a, b) in [(a, b), (b, c), (c, a)] {
            *edges.entry((a.min(b), a.max(b))).or_default() += 1;
        }
    }
    let on: FxHashSet<u32> = (edges.iter().filter(|&(_, &n)| n == 1))
        .flat_map(|(&(a, b), _)| [a, b])
        .collect();
    if on.len() > most {
        return FxHashMap::default();
    }
    (0..)
        .zip(first)
        .filter(|(_, own)| on.contains(own))
        .collect()
}

/// Triangles, and the texture coordinates of each.
type Triangles = (Vec<[Vec4; 3]>, Vec<[Vec2; 3]>);

/// A mesh's triangles; with a `cell`, those left by vertex clustering
/// (Rossignac and Borrel 1993) onto cells so wide, as many as [`CELLS`] allows,
/// or wider ones until at most `max` are left. Degenerate ones are dropped, and
/// of those that fall together all but one. With each its texture coordinates,
/// those of the triangle it was made from. A rim stays where it is ([`rim`]),
/// so that a mesh still meets the one beside it. Of leaves that cover
/// `coverage` of their area the cells widen until [`MAX_LEAVES`] are left, or
/// as many as still have the area the whole crown covers.
pub(crate) fn mesh_triangles(
    mesh: &crate::MeshData,
    max: usize,
    cell: Option<f32>,
    coverage: Option<f32>,
) -> Triangles {
    let vertices = &mesh.vertices;
    let uvs = |t: &[u32; 3]| t.map(|i| Vec2::from(vertices[i as usize].uv));
    let faces = mesh.indices.as_chunks::<3>().0;
    let valid = |t: &&[u32; 3]| t.iter().all(|&i| (i as usize) < vertices.len());
    let Some(cell) = cell else {
        let corners = |t: &[u32; 3]| {
            t.map(|i| {
                let v = &vertices[i as usize];
                corner(v.position.into(), Vec3::from_slice(&v.color))
            })
        };
        return (faces.iter().filter(valid))
            .map(|t| (corners(t), uvs(t)))
            .unzip();
    };
    let mut bounds = Aabb::EMPTY;
    vertices.iter().for_each(|v| bounds.grow(v.position.into()));
    let size = (bounds.max - bounds.min).max(Vec3::splat(1e-6));
    let mut cells = (size.max_element() / cell).clamp(CELLS[0], CELLS[1]);
    let rim = rim(mesh, max / RIM_SHARE);
    let mut keys = Vec::with_capacity(vertices.len());
    // What is left on so many cells; none where that is more than `max`.
    let mut clustered = |cells: f32| -> Option<Triangles> {
        let cell = size.max_element() / cells;
        keys.clear();
        keys.extend(vertices.iter().enumerate().map(|(i, v)| {
            // A cell of its own, outside the grid.
            if let Some(&own) = rim.get(&(i as u32)) {
                return IVec3::new(-1, own as i32, 0);
            }
            ((Vec3::from(v.position) - bounds.min) / cell)
                .floor()
                .as_ivec3()
        }));
        // Reject an overfull grid before hashing vertices or averaging any cells.
        let surviving = faces
            .iter()
            .filter(valid)
            .map(|t| (t.map(|i| keys[i as usize]), t))
            .filter(|([a, b, c], _)| a != b && b != c && a != c);
        let mut seen = FxHashSet::default();
        let mut distinct = surviving.filter(|(t, _)| {
            let mut corners = t.map(|key| key.to_array());
            corners.sort_unstable();
            seen.insert(corners)
        });
        let mut kept: Vec<_> = distinct.by_ref().take(max + 1).collect();
        if cells > 2.0 && kept.len() > max {
            return None;
        }
        kept.extend(distinct);
        let mut sums = FxHashMap::default();
        for (&key, v) in keys.iter().zip(vertices) {
            let (p, color, n) = sums.entry(key).or_insert((Vec3::ZERO, Vec3::ZERO, 0u32));
            *p += Vec3::from(v.position);
            *color += Vec3::from_slice(&v.color);
            *n += 1;
        }
        let corners = |t: [IVec3; 3]| {
            t.map(|key| {
                let (s, color, n) = sums[&key];
                corner(s / n as f32, color / n as f32)
            })
        };
        Some(
            (kept.into_iter())
                .map(|(t, face)| (corners(t), uvs(face)))
                .unzip(),
        )
    };
    let mut left = loop {
        if let Some(left) = clustered(cells) {
            break left;
        }
        cells *= 0.7;
    };
    if let Some(coverage) = coverage {
        let covered = coverage * mesh_area(mesh);
        while left.0.len() > MAX_LEAVES && cells > 2.0 {
            cells *= 0.7;
            match clustered(cells) {
                Some(fewer) if area(&fewer.0) >= covered => left = fewer,
                _ => break,
            }
        }
    }
    left
}

/// A terrain's triangles in its own space: its heights at no more than
/// `samples` a side, holes left out, wound to face up. It lies nowhere over
/// the ground drawn ([`lowered`]). One cut open has sides
/// and a bottom too, facing out: a probe in the rock beside a cave saw the sky
/// where its rays ran out under the ground, and lit the walls with it.
pub(crate) fn terrain_triangles(t: &crate::TerrainData, samples: u32) -> Vec<[Vec4; 3]> {
    let (cols, rows) = (t.columns.max(2), t.rows.max(2));
    let step = ((cols.max(rows) - 1).div_ceil(samples - 1)).max(1);
    let cell = t.size / Vec2::new(cols as f32 - 1.0, rows as f32 - 1.0);
    let half = t.size * 0.5;
    let (heights, across) = lowered(t, step);
    let at = |c: u32, r: u32| {
        let (c, r) = (c.min(cols - 1), r.min(rows - 1));
        let h = heights[(r.div_ceil(step) * across + c.div_ceil(step)) as usize];
        corner(
            Vec3::new(c as f32 * cell.x - half.x, h, r as f32 * cell.y - half.y),
            Vec3::ONE,
        )
    };
    let hole = |c: u32, r: u32| {
        t.holes.as_ref().is_some_and(|h| {
            h.get((r.min(rows - 2) * (cols - 1) + c.min(cols - 2)) as usize)
                .is_some_and(|&b| b != 0)
        })
    };
    let mut out = Vec::new();
    let mut r = 0;
    while r < rows - 1 {
        let r1 = (r + step).min(rows - 1);
        let mut c = 0;
        while c < cols - 1 {
            let c1 = (c + step).min(cols - 1);
            if !hole(c, r) {
                let (p00, p10, p01, p11) = (at(c, r), at(c1, r), at(c, r1), at(c1, r1));
                out.push([p00, p01, p10]);
                out.push([p10, p01, p11]);
            }
            c = c1;
        }
        r = r1;
    }
    if t.holes.as_ref().is_some_and(|h| h.iter().any(|&h| h != 0)) {
        // Deep under what is cut into it.
        let low = t.heights.iter().copied().fold(f32::INFINITY, f32::min);
        let y = low - 0.125 * t.size.max_element();
        let under = |p: Vec4| p.with_y(y);
        let along = |last: u32| (0..last).step_by(step as usize);
        let (right, far) = (cols - 1, rows - 1);
        let rim: Vec<Vec4> = (along(right).map(|c| at(c, 0)))
            .chain(along(far).map(|r| at(right, r)))
            .chain(along(right).map(|c| at(right - c, far)))
            .chain(along(far).map(|r| at(0, far - r)))
            .collect();
        for (k, &a) in rim.iter().enumerate() {
            let b = rim[(k + 1) % rim.len()];
            out.push([a, b, under(a)]);
            out.push([b, under(b), under(a)]);
        }
        let [p00, p10, p01, p11] = [at(0, 0), at(right, 0), at(0, far), at(right, far)].map(under);
        out.push([p00, p10, p01]);
        out.push([p10, p11, p01]);
    }
    out
}

/// The heights of the corners `step` samples apart, row by row, and how many a
/// row has: each let down by the most the triangles that meet in it would
/// stand over the ground between. A probe just over a hollow that such a
/// triangle bridges is buried in what is traced, and draws the hollow black.
/// The ground is read at a quarter of `step`.
fn lowered(t: &crate::TerrainData, step: u32) -> (Vec<f32>, u32) {
    let last = (t.columns.max(2) - 1, t.rows.max(2) - 1);
    let height = |c: u32, r: u32| {
        let h = t.heights.get((r * t.columns + c) as usize);
        h.copied().unwrap_or(0.0)
    };
    let (across, down) = (last.0.div_ceil(step) + 1, last.1.div_ceil(step) + 1);
    let corner = |i: u32, last: u32| (i * step).min(last);
    let mut down_by = vec![0.0f32; (across * down) as usize];
    let read = (step / 4).max(1);
    for j in 0..down - 1 {
        let (r0, r1) = (corner(j, last.1), corner(j + 1, last.1));
        for i in 0..across - 1 {
            let (c0, c1) = (corner(i, last.0), corner(i + 1, last.0));
            let [h00, h10, h01, h11] =
                [(c0, r0), (c1, r0), (c0, r1), (c1, r1)].map(|(c, r)| height(c, r));
            // Over the half with the first corner, and over the other.
            let mut over = [0.0f32; 2];
            for r in (r0..r1).step_by(read as usize).chain([r1]) {
                let v = (r - r0) as f32 / (r1 - r0) as f32;
                for c in (c0..c1).step_by(read as usize).chain([c1]) {
                    let u = (c - c0) as f32 / (c1 - c0) as f32;
                    let h = height(c, r);
                    if u + v <= 1.0 {
                        over[0] = over[0].max(h00 + u * (h10 - h00) + v * (h01 - h00) - h);
                    }
                    if u + v >= 1.0 {
                        let (u, v) = (1.0 - u, 1.0 - v);
                        over[1] = over[1].max(h11 + u * (h01 - h11) + v * (h10 - h11) - h);
                    }
                }
            }
            let k = (j * across + i) as usize;
            let (right, far) = (k + 1, k + across as usize);
            for (k, over) in [
                (k, over[0]),
                (right, over[0].max(over[1])),
                (far, over[0].max(over[1])),
                (far + 1, over[1]),
            ] {
                down_by[k] = down_by[k].max(over);
            }
        }
    }
    for (k, h) in down_by.iter_mut().enumerate() {
        let k = k as u32;
        *h = height(corner(k % across, last.0), corner(k / across, last.1)) - *h;
    }
    (down_by, across)
}

/// The samples a side tried after `samples` where the scene does not fit
/// ([`GiScene::fit`]); none after the least.
fn coarser(samples: u32) -> Option<u32> {
    (samples > LEAST_TERRAIN_SAMPLES).then_some(samples / 2 + 1)
}

/// A field in memory as og.GlobalIllumination traces it, made on any thread
/// ([`TracedGroundBuild`]) and handed to the scene
/// ([`crate::RenderScene::trace_terrain`]): its bottom level at every number
/// of samples the scene may take it at, so none is built in a frame, not
/// even in the one where the device's buffer first holds only coarser ones.
#[derive(Clone, Debug)]
pub struct TracedGround {
    levels: Vec<(u32, Arc<Level>)>,
    /// How much of it each layer covers ([`layer_shares`]), for a streamed
    /// terrain, whose paint the scene does not hold.
    pub(crate) shares: Vec<f64>,
}

/// How much of a field each layer of its control map covers, of any total
/// (empty without one).
pub(crate) fn layer_shares(field: &crate::TerrainData) -> Vec<f64> {
    let Some(control) = &field.control else {
        return Vec::new();
    };
    let texels = control.width as usize * control.height as usize;
    let step = (texels / 4096).max(1);
    let pages = control.rgba.chunks_exact((texels * 4).max(1));
    pages
        .take(control.pages() as usize)
        .flat_map(|page| {
            let mut sums = [0.0; 4];
            for texel in page.as_chunks::<4>().0.iter().step_by(step) {
                for (sum, &v) in sums.iter_mut().zip(texel) {
                    *sum += f64::from(v);
                }
            }
            sums
        })
        .collect()
}

impl TracedGround {
    pub(crate) fn level(&self, samples: u32) -> Option<&Arc<Level>> {
        self.levels.iter().find(|l| l.0 == samples).map(|l| &l.1)
    }

    /// Makes it that of `field`, the one it was made from after an edit in
    /// place: the trees stay and their boxes move with the ground, a small
    /// part of what building them takes. A level whose holes are more or
    /// fewer is built again.
    pub(crate) fn follow(&mut self, field: &crate::TerrainData) {
        for (samples, level) in &mut self.levels {
            let triangles = terrain_triangles(field, *samples);
            *level = Arc::new(if triangles.len() == level.triangles.len() {
                level.refit(&triangles)
            } else {
                Level::new(triangles)
            });
        }
    }
}

/// A [`TracedGround`] part way made.
#[derive(Clone, Debug)]
pub struct TracedGroundBuild {
    field: crate::TerrainData,
    /// The samples of the level being built.
    samples: u32,
    level: Option<LevelBuild>,
    made: Vec<(u32, Arc<Level>)>,
}

impl TracedGroundBuild {
    /// The quads along a field's longer side that are read of it: four to
    /// each of the finest level's ([`lowered`]).
    pub const QUADS: u32 = 4 * (TERRAIN_SAMPLES - 1);

    pub fn new(field: crate::TerrainData) -> TracedGroundBuild {
        TracedGroundBuild {
            field,
            samples: TERRAIN_SAMPLES,
            level: None,
            made: Vec::new(),
        }
    }

    /// Makes the next part; the whole after the last.
    pub fn step(&mut self) -> Option<TracedGround> {
        let Some(build) = &mut self.level else {
            let triangles = terrain_triangles(&self.field, self.samples);
            self.level = Some(LevelBuild::new(triangles));
            return None;
        };
        let level = build.step()?;
        self.level = None;
        self.made.push((self.samples, Arc::new(level)));
        match coarser(self.samples) {
            Some(samples) => self.samples = samples,
            None => {
                return Some(TracedGround {
                    levels: std::mem::take(&mut self.made),
                    shares: layer_shares(&self.field),
                });
            }
        }
        None
    }

    /// Makes all that is left.
    pub fn finish(mut self) -> TracedGround {
        loop {
            if let Some(ground) = self.step() {
                return ground;
            }
        }
    }
}

/// What a bottom level is built from, and the revision it was built at.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) enum Source {
    /// And how finely one that is simplified is ([`mesh_cell`]): the last power
    /// of two up to the largest scale it is drawn at, 0 for any other.
    Mesh(usize, u64, i32),
    /// And its samples a side, at most.
    Terrain(usize, u64, u32),
}

impl Source {
    /// It with a terrain at `samples` a side.
    fn at(self, samples: u32) -> Source {
        match self {
            Source::Terrain(i, revision, _) => Source::Terrain(i, revision, samples),
            mesh => mesh,
        }
    }
}

/// The last power of two up to the most `m` scales a length. One a rounding
/// under a power of two is at it: an object that only turns keeps its scale.
pub(crate) fn scale_of(m: &Mat4) -> i32 {
    let scale = [m.x_axis, m.y_axis, m.z_axis]
        .map(|v| v.truncate().length())
        .into_iter()
        .fold(0.0, f32::max);
    (scale * 1.0001).log2().floor().clamp(-20.0, 20.0) as i32
}

/// Gives each mesh of `placed` that is simplified the detail its largest copy
/// needs: one bottom level serves them all.
pub(crate) fn set_details(placed: &mut [Placed], simplified: impl Fn(usize) -> bool) {
    let mut details: FxHashMap<usize, Option<i32>> = FxHashMap::default();
    for p in placed.iter() {
        if let Source::Mesh(i, ..) = p.source {
            let detail = details
                .entry(i)
                .or_insert_with(|| simplified(i).then_some(i32::MIN));
            if let Some(detail) = detail {
                *detail = (*detail).max(scale_of(&p.transform));
            }
        }
    }
    for p in placed {
        if let Source::Mesh(i, _, detail) = &mut p.source {
            *detail = details[i].unwrap_or(0);
        }
    }
}

/// What `placed` is made of, each once, in order.
fn sources(placed: &[Placed]) -> Vec<Source> {
    let mut sources: Vec<Source> = placed.iter().map(|p| p.source).collect();
    sources.sort();
    sources.dedup();
    sources
}

/// A base colour texture as a surface wears it, and the surface's albedo
/// without it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Map {
    pub texture: crate::TextureHandle,
    pub uv: crate::UvTransform,
    pub albedo: Vec3,
}

/// One instance the top level holds.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Placed {
    pub source: Source,
    pub transform: Mat4,
    /// With the mean of its map.
    pub albedo: Vec3,
    /// Its map, where a hit can read the colour there (gi_colors.rs).
    pub map: Option<Map>,
    pub foliage: f32,
    /// The share of its area a mesh of leaf cards covers; any other has none.
    pub coverage: Option<f32>,
    pub emissive: Vec3,
    pub two_sided: bool,
}

/// A place in a [`Room`]: from `offset`, `len` of it written, `capacity` kept for it (a little
/// more than `len` where the free span it took left too small a rest to
/// give anything else).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Slot {
    pub offset: usize,
    pub len: usize,
    capacity: usize,
}

/// A free span's rest smaller than this stays with the slot that took the
/// span: nothing smaller is a bottom level worth placing (a node and a
/// triangle are five).
const MIN_FREE: usize = 16;

/// The slots of one buffer: a bottom level each here (in vec4), a mesh's
/// colours in gi_colors.rs (in words).
#[derive(Default)]
pub(crate) struct Room {
    /// The free spans among the slots as (offset, length), by offset, no
    /// two touching and none reaching `end`.
    free: Vec<(usize, usize)>,
    /// The end of the last slot.
    pub end: usize,
}

impl Room {
    /// Gives a slot's span back: joined with the free spans it touches, and
    /// taken off the end when it is the last.
    pub fn give_back(&mut self, slot: Slot) {
        let (mut offset, mut len) = (slot.offset, slot.capacity);
        let at = self.free.partition_point(|f| f.0 < offset);
        if self.free.get(at).is_some_and(|next| next.0 == offset + len) {
            len += self.free.remove(at).1;
        }
        if at > 0 && {
            let before = self.free[at - 1];
            before.0 + before.1 == offset
        } {
            let before = self.free.remove(at - 1);
            (offset, len) = (before.0, before.1 + len);
        }
        if offset + len == self.end {
            self.end = offset;
        } else {
            let at = self.free.partition_point(|f| f.0 < offset);
            self.free.insert(at, (offset, len));
        }
    }

    /// A slot for `len` vec4: the first free span that holds it, else the
    /// end.
    pub fn take(&mut self, len: usize) -> Slot {
        if let Some(at) = self.free.iter().position(|f| f.1 >= len) {
            let (offset, free) = self.free[at];
            let capacity = if free - len < MIN_FREE { free } else { len };
            if capacity == free {
                self.free.remove(at);
            } else {
                self.free[at] = (offset + len, free - len);
            }
            return Slot {
                offset,
                len,
                capacity,
            };
        }
        let offset = self.end;
        self.end += len;
        Slot {
            offset,
            len,
            capacity: len,
        }
    }
}

/// Below this many vec4 of bottom levels the slots are never laid out
/// again: a small buffer's holes cost nothing.
const COMPACT_ABOVE: usize = 4096;

/// The traced scene's CPU side: the bottom levels built so far, each in its
/// slot, and the buffer's words.
#[derive(Default)]
pub(crate) struct GiScene {
    pub levels: FxHashMap<Source, Arc<Level>>,
    /// Where the colours of each instance to be placed start, plus one
    /// (gi_colors.rs; 0, or past the end: it has none).
    pub colors: Vec<u32>,
    last_colors: Vec<u32>,
    /// The vec4 each source [`Self::fit`] weighed takes.
    sizes: FxHashMap<Source, usize>,
    /// The most vec4 the buffer holds, once [`Self::fit`] was told.
    limit: Option<usize>,
    /// Where each bottom level is.
    slots: FxHashMap<Source, Slot>,
    /// The slots' room; its end is where the top level starts.
    room: Room,
    /// The buffer's words: the bottom levels in `[0, static_len)`, then the
    /// top level.
    pub words: Vec<[f32; 4]>,
    /// The room's end, for the upload.
    pub static_len: usize,
    /// The spans of the bottom levels written since the buffer was: sorted,
    /// apart, inside `[0, static_len)`.
    pub dirty_ranges: Vec<Range<usize>>,
    /// The bottom levels were laid out again since the buffer was written:
    /// all of it is to be written.
    pub static_dirty: bool,
    /// The top level changed since the buffer was written.
    pub tlas_dirty: bool,
    /// The top level's root (its vec4 index), and the instances placed.
    pub root: usize,
    pub instances: usize,
    /// Where the list of the emitters the probes sample starts.
    pub glows: usize,
    /// The instances traced: the objects, then what stands.
    pub last_placed: Vec<Placed>,
    /// How many of the instances to be placed, the last, stand whatever the
    /// objects do.
    pub standing: usize,
    top: top::Top,
    /// The mean base colour of each texture (by index and revision).
    texture_means: FxHashMap<(usize, u64), Vec3>,
    /// How each material's map was first laid: none once it has moved.
    laid: FxHashMap<crate::MaterialHandle, Option<crate::UvTransform>>,
}

impl GiScene {
    /// Lays every bottom level out again from the start, in the sources'
    /// order: no span is free after it, and all of the buffer is to be
    /// written.
    fn compact(&mut self) {
        let mut sources: Vec<Source> = self.slots.keys().copied().collect();
        sources.sort();
        self.room.free.clear();
        self.room.end = 0;
        self.words.clear();
        for s in sources {
            let level = &self.levels[&s];
            let len = level.words();
            let offset = self.room.end;
            self.room.end += len;
            self.words.resize(self.room.end, [0.0; 4]);
            level.pack(offset, &mut self.words[offset..]);
            self.slots.insert(
                s,
                Slot {
                    offset,
                    len,
                    capacity: len,
                },
            );
        }
        self.compact_standing();
        self.dirty_ranges.clear();
        self.static_dirty = true;
    }

    /// The vec4 `sources` take, the levels of those never weighed asked for
    /// all at once: a village's take a second one by one.
    fn size<M: Fn() -> Arc<Level> + Sync>(
        &mut self,
        sources: impl Iterator<Item = Source> + Clone,
        level: &impl Fn(Source) -> M,
    ) -> usize {
        let known = &self.sizes;
        let new: Vec<Source> = (sources.clone())
            .filter(|s| !known.contains_key(s))
            .collect();
        let makers: Vec<M> = new.iter().map(|&s| level(s)).collect();
        let made = og_lanes::map(og_lanes::Site::Mesh, &makers, 1, |make| make());
        for (s, level) in new.into_iter().zip(made) {
            self.sizes.insert(s, level.words());
            self.levels.entry(s).or_insert(level);
        }
        sources.map(|s| self.sizes[&s]).sum()
    }

    /// Makes `placed` (its terrains at [`TERRAIN_SAMPLES`]) fit a buffer of
    /// `limit` vec4: every terrain at half the samples, and half again, until
    /// it does; past [`LEAST_TERRAIN_SAMPLES`], what is nearest `eye`. Whether
    /// any was left out. A function of its arguments alone, so a replay
    /// traces the same scene. `level` answers what makes a source's level, on
    /// any thread.
    pub fn fit<M: Fn() -> Arc<Level> + Sync>(
        &mut self,
        placed: &mut Vec<Placed>,
        limit: usize,
        eye: Vec3,
        level: &impl Fn(Source) -> M,
    ) -> bool {
        self.limit = Some(limit);
        let all = sources(placed);
        self.sizes
            .retain(|s, _| all.binary_search(&s.at(TERRAIN_SAMPLES)).is_ok());
        let terrain = all.iter().any(|s| matches!(s, Source::Terrain(..)));
        let mut samples = TERRAIN_SAMPLES;
        let fits = loop {
            let levels = self.size(all.iter().map(|s| s.at(samples)), level);
            if levels + TOP_STRIDE * placed.len().max(1) <= limit {
                break true;
            }
            match coarser(samples).filter(|_| terrain) {
                Some(next) => samples = next,
                None => break false,
            }
        };
        if fits && samples == TERRAIN_SAMPLES {
            return false;
        }
        for p in placed.iter_mut() {
            p.source = p.source.at(samples);
        }
        if !fits {
            let mut order: Vec<(f32, usize)> = (placed.iter().enumerate())
                .map(|(i, p)| (p.transform.w_axis.truncate().distance_squared(eye), i))
                .collect();
            order.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            let mut room = limit;
            let mut held = rustc_hash::FxHashSet::default();
            let mut kept = vec![false; placed.len()];
            for (_, i) in order {
                let source = placed[i].source;
                let level = if held.contains(&source) {
                    0
                } else {
                    self.sizes[&source]
                };
                if level + TOP_STRIDE <= room {
                    room -= level + TOP_STRIDE;
                    held.insert(source);
                    kept[i] = true;
                }
            }
            let objects = placed.len() - self.standing.min(placed.len());
            self.standing = kept[objects..].iter().filter(|&&k| k).count();
            let mut kept = kept.into_iter();
            placed.retain(|_| kept.next() == Some(true));
        }
        // Those weighed and not taken.
        let taken = sources(placed);
        let slots = &self.slots;
        self.levels
            .retain(|s, _| slots.contains_key(s) || taken.binary_search(s).is_ok());
        !fits
    }

    /// Puts what `placed` needs that is not here yet (`level` answers a
    /// source's bottom level) into a slot of its own, frees the slots of the
    /// sources no instance draws any more (a mesh revised is another
    /// source: its old level's slot is freed first, so a level of the same
    /// size takes it back), and brings the top level to `placed`.
    pub fn update(&mut self, placed: &[Placed], level: impl Fn(Source) -> Arc<Level>) {
        let same = self.last_placed == placed && self.last_colors == self.colors;
        if !self.words.is_empty() && same && !self.making() {
            return;
        }
        let sources = sources(placed);
        // What follows the slots goes: it is packed again below.
        self.words.truncate(self.room.end);
        let mut gone: Vec<Source> = self
            .slots
            .keys()
            .filter(|s| sources.binary_search(s).is_err())
            .copied()
            .collect();
        gone.sort();
        for s in gone {
            self.levels.remove(&s);
            let slot = self.slots.remove(&s).expect("listed from the slots");
            self.room.give_back(slot);
        }
        for s in &sources {
            if self.slots.contains_key(s) {
                continue;
            }
            let level = self.levels.remove(s).unwrap_or_else(|| level(*s));
            let slot = self.room.take(level.words());
            let span = slot.offset..slot.offset + slot.len;
            if self.words.len() < span.end {
                self.words.resize(span.end, [0.0; 4]);
            }
            level.pack(slot.offset, &mut self.words[span.clone()]);
            self.dirty_ranges.push(span);
            self.levels.insert(*s, level);
            self.slots.insert(*s, slot);
        }
        self.last_placed.clear();
        self.last_placed.extend_from_slice(placed);
        self.last_colors.clone_from(&self.colors);
        self.lay_top();
    }

    /// Whether the map of `material`, laid by `uv`, has always been laid so.
    pub fn stands(&mut self, material: crate::MaterialHandle, uv: crate::UvTransform) -> bool {
        let laid = self.laid.entry(material).or_insert(Some(uv));
        if *laid != Some(uv) {
            *laid = None;
        }
        laid.is_some()
    }

    /// The mean colour of an sRGB texture's texels (linear), cached by its
    /// index and revision; white for one with no texels on the CPU.
    pub fn texture_mean<'a>(
        &mut self,
        index: usize,
        revision: u64,
        data: impl FnOnce() -> Option<&'a crate::TextureData>,
    ) -> Vec3 {
        *self
            .texture_means
            .entry((index, revision))
            .or_insert_with(|| {
                let Some(t) = data().filter(|t| !t.rgba.is_empty()) else {
                    return Vec3::ONE;
                };
                let srgb = t.color_space == crate::ColorSpace::Srgb;
                let decode = |b: u8| {
                    if srgb {
                        og_core::color::srgb8_to_linear(b)
                    } else {
                        b as f32 / 255.0
                    }
                };
                // At most 4096 texels, evenly through the image.
                let texels = t.rgba.len() / 4;
                let step = (texels / 4096).max(1);
                let (mut sum, mut n) = (Vec3::ZERO, 0.0);
                for i in (0..texels).step_by(step) {
                    let p = &t.rgba[4 * i..4 * i + 4];
                    sum += Vec3::new(decode(p[0]), decode(p[1]), decode(p[2]));
                    n += 1.0;
                }
                sum / n
            })
    }
}

fn box_corners(b: &Aabb) -> impl Iterator<Item = Vec3> {
    (0..8).map(move |k| {
        Vec3::new(
            if k & 1 == 0 { b.min.x } else { b.max.x },
            if k & 2 == 0 { b.min.y } else { b.max.y },
            if k & 4 == 0 { b.min.z } else { b.max.z },
        )
    })
}

/// The world bounds of local bounds `b` under `m`.
fn transformed(b: &Aabb, m: &Mat4) -> Aabb {
    let mut out = Aabb::EMPTY;
    for p in box_corners(b) {
        out.grow(m.transform_point3(p));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clustering_averages_linear_pigment_only_within_a_cell() {
        let mesh = crate::MeshData {
            vertices: [
                (Vec3::ZERO, Vec3::X),
                (Vec3::X, Vec3::Y),
                (Vec3::Y, Vec3::Z),
                (Vec3::ZERO, Vec3::Z),
            ]
            .map(|(position, color)| crate::Vertex {
                position: position.to_array(),
                color: color.extend(1.).to_array(),
                ..Default::default()
            })
            .to_vec(),
            indices: vec![0, 1, 2, 0, 3, 2],
        };
        assert_eq!(
            mesh_triangles(&mesh, 2, None, None).0[0].map(|p| p.w as u32),
            [255, 65280, 16711680]
        );
        let (coarse, _) = mesh_triangles(&mesh, 1, Some(1.0), None);
        assert_eq!(coarse.len(), 1);
        assert_eq!(coarse[0].map(|p| p.w as u32), [0xb400b4, 65280, 16711680]);
    }

    /// What a large mesh costs to trace goes by its size in the world: not by
    /// how it is cut up, nor by the units it is modelled in.
    #[test]
    fn a_large_mesh_is_simplified_to_its_size_in_the_world() {
        // A level sheet `size` across, of `n` by `n` quads.
        let sheet = |size: Vec2, n: u32| crate::MeshData {
            vertices: (0..=n)
                .flat_map(|r| (0..=n).map(move |c| Vec2::new(c as f32, r as f32) / n as f32))
                .map(|p| crate::Vertex {
                    position: [p.x * size.x, 0.0, p.y * size.y],
                    ..Default::default()
                })
                .collect(),
            indices: (0..n * n)
                .flat_map(|q| {
                    let a = q / n * (n + 1) + q % n;
                    [a, a + n + 1, a + 1, a + 1, a + n + 1, a + n + 2]
                })
                .collect(),
        };
        // Less those along its rim, which stays whole: one an edge.
        let left = |size: f32, n: u32, scale: f32| {
            let mut placed = [Placed {
                transform: Mat4::from_scale(Vec3::splat(scale)),
                ..place(Source::Mesh(0, 0, 0))
            }];
            set_details(&mut placed, |_| true);
            let Source::Mesh(_, _, detail) = placed[0].source else {
                unreachable!()
            };
            let mesh = sheet(Vec2::splat(size), n);
            let kept = mesh_triangles(&mesh, MAX_BLAS_TRIANGLES, Some(mesh_cell(detail)), None).0;
            kept.len() - 4 * n as usize
        };
        let whole = left(8.0, 200, 1.0);
        let quarter = left(4.0, 100, 1.0);
        assert!((1500..2600).contains(&whole), "{whole}");
        assert!(
            (4 * quarter).abs_diff(whole) < whole / 5,
            "{quarter}, {whole}"
        );
        assert_eq!(left(1.0, 200, 8.0), whole);
        // One smaller than a cell keeps its shape.
        assert!(left(0.2, 100, 1.0) >= 100);
    }

    /// Whatever leaves are simplified to stops as much light as they cover.
    #[test]
    fn a_crown_stops_no_more_light_than_its_leaves_cover() {
        // `n` leaves `size` across, strewn over four metres.
        let crown = |n: u32, size: f32| crate::MeshData {
            vertices: (0..3 * n)
                .map(|i| {
                    let at = Vec3::new(0.755, 0.57, 0.438) * (i / 3) as f32;
                    let corner = [Vec3::ZERO, Vec3::X, Vec3::Y][i as usize % 3];
                    crate::Vertex {
                        position: (at.fract() * 4.0 + corner * size).to_array(),
                        ..Default::default()
                    }
                })
                .collect(),
            indices: (0..3 * n).collect(),
        };
        let stopped = |mesh: &crate::MeshData, coverage, two_sided| {
            let mut scene = GiScene::default();
            let placed = Placed {
                coverage,
                two_sided,
                ..place(Source::Mesh(0, 0, 0))
            };
            let cell = (mesh.indices.len() / 3 > MAX_LEAVES).then_some(CELL);
            let level = Arc::new(Level::textured(mesh, MAX_BLAS_TRIANGLES, cell, coverage));
            scene.update(&[placed], |_| level.clone());
            let area: f32 = (level.triangles().iter())
                .map(|t| t.map(Vec4::truncate))
                .map(|[a, b, c]| 0.5 * (b - a).cross(c - a).length())
                .sum();
            let record = scene.words[scene.root][3].to_bits() as usize;
            (scene.words[record + 3][1], area)
        };
        let few = crown(100, 0.1);
        assert_eq!(stopped(&few, Some(0.25), true).0, 0.25);
        assert_eq!(stopped(&few, Some(0.25), false).0, -0.25);
        assert_eq!(stopped(&few, None, true).0, 1.0);
        let (n, size) = (9_000, 0.3f32);
        let (share, area) = stopped(&crown(n, size), Some(0.05), true);
        let covered = 0.05 * n as f32 * 0.5 * size * size;
        assert!((share * area - covered).abs() < 0.01 * covered, "{share}");
        // A thin crown is traced with few leaves; a dense one keeps as many as
        // it takes to stop its light.
        let left = |coverage| {
            let mesh = crown(n, size);
            let level = Level::textured(&mesh, MAX_BLAS_TRIANGLES, Some(CELL), Some(coverage));
            (level.triangles().len(), coverage * level.share)
        };
        let (thin, dense) = (left(0.05), left(0.11));
        assert!(
            thin.0 <= MAX_LEAVES && dense.0 > MAX_LEAVES,
            "{thin:?} {dense:?}"
        );
        assert!(dense.1 <= 1.0, "{dense:?}");
    }

    #[test]
    fn an_object_that_only_turns_keeps_its_detail() {
        for scale in [0.5, 1.0, 4.0] {
            for i in 0..2000 {
                let turn = glam::Quat::from_euler(
                    glam::EulerRot::YXZ,
                    i as f32 * 0.37,
                    i as f32 * 0.11,
                    i as f32 * 0.05,
                );
                let m = Mat4::from_scale_rotation_translation(Vec3::splat(scale), turn, Vec3::ONE);
                assert_eq!(scale_of(&m), scale.log2() as i32, "turn {i}");
            }
        }
        assert_eq!(scale_of(&Mat4::from_scale(Vec3::splat(1.9))), 0);
    }

    /// `n` triangles side by side, `rev` telling one revision's from another's.
    fn strip(n: usize, rev: u64) -> Vec<[Vec4; 3]> {
        (0..n)
            .map(|i| {
                let x = i as f32;
                let y = rev as f32;
                [
                    Vec3::new(x, y, 0.0),
                    Vec3::new(x + 1.0, y, 0.0),
                    Vec3::new(x, y, 1.0),
                ]
                .map(|p| corner(p, Vec3::ONE))
            })
            .collect()
    }

    fn place(source: Source) -> Placed {
        Placed {
            source,
            transform: Mat4::IDENTITY,
            albedo: Vec3::ONE,
            map: None,
            foliage: 0.0,
            coverage: None,
            emissive: Vec3::ZERO,
            two_sided: false,
        }
    }

    /// Levels by mesh index: mesh `i` has `8 × (i + 1)` triangles.
    fn triangles(s: Source) -> Arc<Level> {
        let Source::Mesh(i, rev, _) = s else {
            unreachable!()
        };
        Level::new(strip(8 * (i + 1), rev)).into()
    }

    /// The buffer as the renderer leaves it once written.
    fn written(scene: &mut GiScene) {
        scene.dirty_ranges.clear();
        scene.static_dirty = false;
        scene.tlas_dirty = false;
    }

    fn span(scene: &GiScene, s: Source) -> Range<usize> {
        let slot = scene.slots[&s];
        slot.offset..slot.offset + slot.len
    }

    #[test]
    fn a_scene_too_large_for_the_buffer_takes_coarser_terrain_then_the_nearest() {
        let ground = |s: Source| {
            let Source::Terrain(_, _, samples) = s else {
                return triangles(s);
            };
            let data = crate::TerrainData::flat(Vec2::splat(128.0), 129, 129);
            Arc::new(Level::new(terrain_triangles(&data, samples)))
        };
        let world = |n: usize| -> Vec<Placed> {
            (0..n)
                .map(|i| Placed {
                    transform: Mat4::from_translation(Vec3::X * 128.0 * i as f32),
                    ..place(Source::Terrain(i, 0, TERRAIN_SAMPLES))
                })
                .collect()
        };
        let traced = |scene: &mut GiScene, n: usize, limit: usize, eye: Vec3| {
            let mut placed = world(n);
            let left_out = scene.fit(&mut placed, limit, eye, &|s| move || ground(s));
            scene.update(&placed, ground);
            assert!(scene.words.len() <= limit, "{}", scene.words.len());
            (placed, left_out)
        };
        let mut scene = GiScene::default();
        let (all, left_out) = traced(&mut scene, 4, usize::MAX, Vec3::ZERO);
        assert_eq!((&all, left_out), (&world(4), false));
        let whole = scene.words.len();

        // Room for half of it: every terrain stays, coarser.
        let (coarse, left_out) = traced(&mut scene, 4, whole / 2, Vec3::ZERO);
        assert!(!left_out && coarse.len() == 4);
        assert!(
            coarse
                .iter()
                .all(|p| matches!(p.source, Source::Terrain(_, _, 65)))
        );

        // Room for less than all at the coarsest: those nearest the eye.
        let least = ground(Source::Terrain(0, 0, LEAST_TERRAIN_SAMPLES)).words();
        let eye = Vec3::X * 128.0 * 3.0;
        let (near, left_out) = traced(&mut scene, 4, 2 * (least + TOP_STRIDE), eye);
        assert!(left_out);
        let kept: Vec<f32> = near.iter().map(|p| p.transform.w_axis.x).collect();
        assert_eq!(kept, [256.0, 384.0]);

        // And whole again where there is room.
        assert_eq!(traced(&mut scene, 4, usize::MAX, eye), (world(4), false));
    }

    /// The whole buffer over terrains as `level` answers them, at each
    /// buffer size that takes them coarser.
    fn buffers(
        fields: &[crate::TerrainData],
        level: impl Fn(Source) -> Arc<Level> + Sync,
    ) -> Vec<Vec<[u32; 4]>> {
        let world: Vec<Placed> = (0..fields.len())
            .map(|i| Placed {
                transform: Mat4::from_translation(Vec3::X * 128.0 * i as f32),
                ..place(Source::Terrain(i, 0, TERRAIN_SAMPLES))
            })
            .collect();
        let mut scene = GiScene::default();
        let mut limit = usize::MAX;
        let mut out = Vec::new();
        for _ in 0..4 {
            let mut placed = world.clone();
            assert!(!scene.fit(&mut placed, limit, Vec3::ZERO, &|s| {
                let level = &level;
                move || level(s)
            }));
            scene.update(&placed, &level);
            out.push(scene.words.iter().map(|w| w.map(f32::to_bits)).collect());
            limit = scene.words.len() / 2;
        }
        out
    }

    #[test]
    fn ground_made_beside_the_frame_fills_the_buffer_as_the_frame_would() {
        let fields: Vec<crate::TerrainData> = (0..3)
            .map(|k| {
                // The last has fewer samples one way, and holes.
                let (cols, rows) = if k == 2 { (200, 150) } else { (257, 257) };
                let mut d = crate::TerrainData::flat(Vec2::splat(128.0), cols, rows);
                for (i, h) in Arc::make_mut(&mut d.heights).iter_mut().enumerate() {
                    let (x, z) = ((i as u32 % cols) as f32, (i as u32 / cols) as f32);
                    *h = 9.0 * og_core::math::sin(x * 0.07 + k as f32)
                        + 5.0 * og_core::math::cos(z * 0.11 * (1.0 + 0.01 * x));
                }
                if k == 2 {
                    let quads = (cols - 1) * (rows - 1);
                    d.holes = Some((0..quads).map(|i| u8::from(i % 97 < 9)).collect());
                }
                d
            })
            .collect();
        let made: Vec<TracedGround> = (fields.iter())
            .map(|f| TracedGroundBuild::new(f.clone()).finish())
            .collect();
        let at = |s| match s {
            Source::Terrain(i, _, samples) => (i, samples),
            Source::Mesh(..) => unreachable!(),
        };
        let beside = buffers(&fields, |s| {
            let (i, samples) = at(s);
            made[i].level(samples).expect("every level").clone()
        });
        let in_frame = buffers(&fields, |s| {
            let (i, samples) = at(s);
            Level::new(terrain_triangles(&fields[i], samples)).into()
        });
        assert!(beside == in_frame);
        // Each smaller buffer took them coarser.
        assert!(beside.windows(2).all(|w| w[1].len() < w[0].len()));
    }

    /// How far a ray goes in `level` as gi_trace.wgsl walks it (`None`: past
    /// it).
    fn trace(level: &Level, o: Vec3, d: Vec3) -> Option<f32> {
        let enters = |n: usize, best: f32| {
            let b = level.bvh.nodes[n].bounds;
            let (a, b) = ((b.min - o) / d, (b.max - o) / d);
            let from = a.min(b).max_element().max(0.0);
            (from <= a.max(b).min_element().min(best)).then_some(from)
        };
        let mut best = f32::INFINITY;
        let mut left: Vec<(usize, f32)> = enters(0, best).map(|t| (0, t)).into_iter().collect();
        while let Some((n, from)) = left.pop() {
            if from > best {
                continue;
            }
            let Node { link, count, .. } = level.bvh.nodes[n];
            let (link, count) = (link as usize, count as usize);
            if count == 0 {
                let mut on: Vec<(usize, f32)> = [link, link + 1]
                    .into_iter()
                    .filter_map(|n| Some((n, enters(n, best)?)))
                    .collect();
                // The nearer is walked next.
                on.sort_by(|a, b| b.1.total_cmp(&a.1));
                left.extend(on);
                continue;
            }
            for t in &level.triangles[link..link + count] {
                let [v0, v1, v2] = t.map(|p| p.truncate());
                let (e1, e2, s) = (v1 - v0, v2 - v0, o - v0);
                let p = d.cross(e2);
                let inv = 1.0 / e1.dot(p);
                let q = s.cross(e1);
                let (u, v, far) = (s.dot(p) * inv, d.dot(q) * inv, e2.dot(q) * inv);
                if u >= 0.0 && v >= 0.0 && u + v <= 1.0 && far > 0.0 {
                    best = best.min(far);
                }
            }
        }
        best.is_finite().then_some(best)
    }

    /// Each of two meshes is simplified alone, onto cells of its own, and the
    /// ground they are cut from must stay whole: a ray that slips between
    /// them brings the sky into a cave.
    #[test]
    fn meshes_that_meet_still_meet_once_simplified() {
        const N: u32 = 100;
        let height = |x: f32, z: f32| 0.4 * (1.7 * x).sin() * (1.3 * z).cos();
        // 10 m square, cut along a line that wanders.
        let piece = |left: bool| {
            let at = |i: u32, j: u32| {
                let (x, z) = (i as f32 * 0.1, j as f32 * 0.1);
                crate::Vertex {
                    position: [x, height(x, z), z],
                    ..Default::default()
                }
            };
            let vertices = (0..=N).flat_map(|j| (0..=N).map(move |i| at(i, j)));
            let cells = (0..N).flat_map(|j| (0..N).map(move |i| (i, j)));
            let indices = cells
                .filter(|&(i, j)| (i < 47 + (j * j / 7) % 5) == left)
                .flat_map(|(i, j)| {
                    let a = j * (N + 1) + i;
                    [a, a + N + 1, a + 1, a + 1, a + N + 1, a + N + 2]
                })
                .collect();
            crate::MeshData {
                vertices: vertices.collect(),
                indices,
            }
        };
        let halves = [true, false].map(|left| {
            let mesh = piece(left);
            let level = Level::textured(&mesh, 2000, Some(mesh_cell(0)), None);
            assert!(level.triangles.len() <= 2000 && mesh.indices.len() / 3 > 8000);
            level
        });
        // Down onto the strip the cut runs through.
        let missed = (0..200 * 90)
            .map(|k| ((k % 200) as f32, (k / 200) as f32))
            .map(|(x, z)| Vec3::new(4.0 + x * 0.0101, 5.0, 0.5 + z * 0.1003))
            .filter(|&o| {
                let down = Vec3::new(1e-4, -1.0, 2e-4);
                halves.iter().all(|h| trace(h, o, down).is_none())
            })
            .count();
        assert_eq!(missed, 0);
    }

    /// Rays from over and under `field`, in every direction.
    fn rays(field: &crate::TerrainData) -> impl Iterator<Item = (Vec3, Vec3)> {
        let size = field.size;
        (0..20_000u32).map(move |i| {
            let along = |k: f32| (i as f32 * k + 0.37).fract();
            let turn = along(0.754_877_7) * std::f32::consts::TAU;
            let up = 2.0 * along(0.569_840_3) - 1.0;
            let flat = (1.0 - up * up).sqrt();
            let d = Vec3::new(
                flat * og_core::math::cos(turn),
                up,
                flat * og_core::math::sin(turn),
            );
            let o = Vec3::new(
                size.x * (along(0.819_172_5) - 0.5),
                60.0 * along(0.671_043_6) - 30.0,
                size.y * (along(0.549_700_5) - 0.5),
            );
            (o, d)
        })
    }

    /// 256 m of hills, 1 m samples.
    fn hills() -> crate::TerrainData {
        let mut d = crate::TerrainData::flat(Vec2::splat(256.0), 257, 257);
        for (i, h) in Arc::make_mut(&mut d.heights).iter_mut().enumerate() {
            let (x, z) = ((i % 257) as f32, (i / 257) as f32);
            *h = 9.0 * og_core::math::sin(x * 0.05) + 5.0 * og_core::math::cos(z * 0.08);
        }
        d
    }

    /// Raises `d` by `by` at sample `at`, less and less out to `radius`.
    fn heap(d: &mut crate::TerrainData, at: Vec2, radius: f32, by: f32) {
        let cols = d.columns;
        for (i, h) in Arc::make_mut(&mut d.heights).iter_mut().enumerate() {
            let p = Vec2::new((i as u32 % cols) as f32, (i as u32 / cols) as f32);
            let q = p.distance(at) / radius;
            if q < 1.0 {
                *h += by * (1.0 - q * q);
            }
        }
    }

    #[test]
    fn ground_that_followed_edits_is_hit_where_ground_made_anew_is() {
        let mut field = hills();
        let mut followed = TracedGroundBuild::new(field.clone()).finish();
        let hits = |ground: &TracedGround, field: &crate::TerrainData| -> Vec<Option<f32>> {
            (ground.levels.iter())
                .flat_map(|(_, level)| rays(field).map(|(o, d)| trace(level, o, d)))
                .collect()
        };
        let before = hits(&followed, &field);
        // Dug, heaped, cut open and closed again: each after the last.
        for step in 0..4 {
            match step {
                0 => heap(&mut field, Vec2::new(100.0, 90.0), 30.0, -20.0),
                1 => heap(&mut field, Vec2::new(170.0, 200.0), 12.0, 15.0),
                2 => {
                    let holes = (0..256 * 256)
                        .map(|i| u8::from((90..110).contains(&(i % 256)) && i / 256 < 95));
                    field.holes = Some(holes.collect());
                }
                _ => field.holes = Some(vec![0; 256 * 256].into()),
            }
            followed.follow(&field);
            let anew = hits(&TracedGroundBuild::new(field.clone()).finish(), &field);
            assert!(hits(&followed, &field) == anew, "after edit {step}");
            assert!(before != anew);
        }
    }

    /// A point just over the ground, on a crest or in a hollow narrower than
    /// what is traced is fine, is over what is traced too.
    #[test]
    fn traced_ground_lies_nowhere_over_the_ground() {
        for (columns, rows) in [(1025, 1025), (641, 897), (300, 211)] {
            let mut field = crate::TerrainData::flat(Vec2::new(512.0, 448.0), columns, rows);
            let cell = field.size / Vec2::new(columns as f32 - 1.0, rows as f32 - 1.0);
            // Gullies 11 m apart and a road's bank across them.
            let height = |x: f32, z: f32| {
                3.0 * og_core::math::sin(x * 0.57 + z * 0.13) + if z > 190.0 { 4.0 } else { 0.0 }
            };
            field.heights = (0..columns * rows)
                .map(|k| height((k % columns) as f32 * cell.x, (k / columns) as f32 * cell.y))
                .collect();
            let ground = TracedGroundBuild::new(field.clone()).finish();
            for (samples, level) in &ground.levels {
                let step = (columns.max(rows) - 1).div_ceil(samples - 1);
                let read = (step / 4).max(1);
                let along = |n: u32| {
                    (step + 1..n - 1)
                        .step_by(17)
                        .map(move |k| k - k % step % read)
                };
                let mut deepest = 0.0f32;
                for (c, r) in along(columns).flat_map(|c| along(rows).map(move |r| (c, r))) {
                    let h = field.heights[(r * columns + c) as usize];
                    let (x, z) = (c as f32 * cell.x, r as f32 * cell.y);
                    let over = Vec3::new(x - field.size.x / 2.0, h + 0.01, z - field.size.y / 2.0);
                    let down = trace(level, over, Vec3::NEG_Y);
                    let down = down.unwrap_or_else(|| panic!("{samples}: buried at {x} {z}"));
                    deepest = deepest.max(down);
                }
                // Let down by no more than the ground's own relief.
                assert!(deepest < 21.0, "{samples}: {deepest}");
            }
        }
    }

    /// What lies under ground is seen where it is cut open, and is earth, not
    /// sky, below that and to every side.
    #[test]
    fn a_ray_from_under_ground_that_is_cut_open_meets_its_back() {
        let mut field = hills();
        let down = |field: &crate::TerrainData| {
            let level = Level::new(terrain_triangles(field, TERRAIN_SAMPLES));
            trace(&level, Vec3::new(3.0, -20.0, 5.0), Vec3::NEG_Y)
        };
        assert_eq!(down(&field), None);
        field.holes = Some((0..256 * 256).map(|i| u8::from(i == 900)).collect());
        // The hills go down to -14, an eighth of 256 m over the bottom.
        let deep = down(&field).expect("a bottom");
        assert!((25.0..26.5).contains(&deep), "{deep}");
        let level = terrain_triangles(&field, TERRAIN_SAMPLES);
        // Its sides and bottom face out, and leave no way past them.
        let from = Vec3::new(3.0, -20.0, 5.0);
        let ground = 2 * (128 * 128 - 1);
        for t in &level[ground..] {
            let [a, b, c] = t.map(|v| v.truncate());
            assert!((b - a).cross(c - a).dot(a - from) > 0.0, "{a} {b} {c}");
        }
        let level = Level::new(level);
        for k in 0..400 {
            let y = 1.0 - (2.0 * k as f32 + 1.0) / 400.0;
            let (sin, cos) = (
                og_core::math::sin(k as f32 * 2.4),
                og_core::math::cos(k as f32 * 2.4),
            );
            let r = (1.0 - y * y).sqrt();
            let d = Vec3::new(cos * r, y, sin * r);
            assert!(trace(&level, from, d).is_some(), "the sky at {d}");
        }
    }

    #[test]
    fn a_revised_source_writes_its_slot_alone_and_moves_no_other() {
        let (a, b, c) = (
            Source::Mesh(0, 1, 0),
            Source::Mesh(1, 1, 0),
            Source::Mesh(2, 1, 0),
        );
        let mut scene = GiScene::default();
        scene.update(&[place(a), place(b), place(c)], triangles);
        // Each level stands where the next starts, the top level after them.
        assert_eq!(span(&scene, a).end, span(&scene, b).start);
        assert_eq!(span(&scene, c).end, scene.static_len);
        assert_eq!(scene.root, scene.static_len);
        assert_eq!(scene.dirty_ranges, vec![0..scene.static_len]);
        written(&mut scene);
        let before = scene.words.clone();
        let (at_a, at_b, at_c) = (span(&scene, a), span(&scene, b), span(&scene, c));

        // The middle mesh revised: as many triangles, elsewhere.
        let b2 = Source::Mesh(1, 2, 0);
        scene.update(&[place(a), place(b2), place(c)], triangles);
        assert_eq!(span(&scene, a), at_a);
        assert_eq!(span(&scene, c), at_c);
        assert_eq!(span(&scene, b2), at_b);
        assert_eq!(scene.dirty_ranges, vec![at_b.clone()]);
        assert!(!scene.static_dirty && scene.tlas_dirty);
        assert_eq!(scene.words[at_a.clone()], before[at_a]);
        assert_eq!(scene.words[at_c.clone()], before[at_c]);
        assert_ne!(scene.words[at_b.clone()], before[at_b]);
        // The same instances again write nothing.
        written(&mut scene);
        scene.update(&[place(a), place(b2), place(c)], triangles);
        assert!(scene.dirty_ranges.is_empty() && !scene.tlas_dirty);
    }

    #[test]
    fn sources_that_come_and_go_take_the_freed_slots_and_the_buffer_does_not_grow() {
        let (a, c) = (Source::Mesh(0, 1, 0), Source::Mesh(2, 1, 0));
        let mut scene = GiScene::default();
        scene.update(
            &[place(a), place(Source::Mesh(1, 0, 0)), place(c)],
            triangles,
        );
        let (end, at_c) = (scene.static_len, span(&scene, c));
        for rev in 1..200 {
            // The middle mesh gone for a frame, then back revised.
            scene.update(&[place(a), place(c)], triangles);
            assert_eq!(scene.static_len, end);
            scene.update(
                &[place(a), place(Source::Mesh(1, rev, 0)), place(c)],
                triangles,
            );
            assert_eq!(scene.static_len, end);
            assert_eq!(span(&scene, c), at_c);
            assert!(scene.room.free.is_empty());
        }
        assert!(!scene.static_dirty);
        // A smaller level takes the start of the freed span and leaves the
        // rest free; the last level gone gives the end of the buffer back.
        scene.update(&[place(a), place(c)], triangles);
        scene.update(
            &[place(a), place(Source::Mesh(0, 9, 0)), place(c)],
            triangles,
        );
        let small = span(&scene, Source::Mesh(0, 9, 0));
        assert_eq!(small.start, span(&scene, a).end);
        assert_eq!(scene.room.free, vec![(small.end, at_c.start - small.end)]);
        scene.update(&[place(a)], triangles);
        assert_eq!(scene.static_len, span(&scene, a).end);
        assert!(scene.room.free.is_empty());
    }

    #[test]
    fn a_buffer_more_than_half_free_is_laid_out_again_whole() {
        // Twenty meshes of 8 to 160 triangles: over COMPACT_ABOVE vec4.
        let all: Vec<Placed> = (0..20).map(|i| place(Source::Mesh(i, 1, 0))).collect();
        let mut scene = GiScene::default();
        scene.update(&all, triangles);
        assert!(scene.static_len > COMPACT_ABOVE);
        written(&mut scene);
        // Every mesh but the first and the last gone: most of it is free.
        let kept = [all[0], all[19]];
        scene.update(&kept, triangles);
        assert!(scene.static_dirty);
        assert!(scene.room.free.is_empty() && scene.dirty_ranges.is_empty());
        let (first, last) = (span(&scene, kept[0].source), span(&scene, kept[1].source));
        assert_eq!((first.start, first.end), (0, last.start));
        assert_eq!(last.end, scene.static_len);
        // The top level's instances name the levels where they are now.
        let records = scene.root + 2;
        let roots: Vec<u32> = (0..2)
            .map(|k| scene.words[records + k * INSTANCE_STRIDE + 3][0].to_bits())
            .collect();
        assert!(roots.contains(&(first.start as u32)) && roots.contains(&(last.start as u32)));
    }

    #[test]
    fn adversarial_outliers_stay_within_gi_stack_budget_and_leaf_limit() {
        fn tree_depth(bvh: &Bvh, idx: usize) -> usize {
            let n = bvh.nodes[idx];
            if n.count > 0 {
                return 0;
            }
            let l = n.link as usize;
            1 + tree_depth(bvh, l).max(tree_depth(bvh, l + 1))
        }
        let make_outliers = |n: usize| -> Vec<Aabb> {
            (0..n)
                .map(|i| {
                    let v = 0.7_f32.powi((i / 3) as i32);
                    let mut p = Vec3::ZERO;
                    p[i % 3] = v;
                    let eps = Vec3::splat(v * 0.01);
                    Aabb {
                        min: p - eps,
                        max: p + eps,
                    }
                })
                .collect()
        };
        let tlas = build(&make_outliers(100), LEAF_INSTANCES, TLAS_MAX_DEPTH);
        let blas = build(&make_outliers(200), LEAF_TRIANGLES, BLAS_MAX_DEPTH);
        let dt = tree_depth(&tlas, 0);
        let db = tree_depth(&blas, 0);
        assert!(dt <= TLAS_MAX_DEPTH, "tlas depth {dt} > {TLAS_MAX_DEPTH}");
        assert!(db <= BLAS_MAX_DEPTH, "blas depth {db} > {BLAS_MAX_DEPTH}");
        assert!(dt + db <= 40, "combined depth {} > GI_STACK 40", dt + db);
        assert!(
            tlas.nodes
                .iter()
                .all(|n| n.count as usize <= LEAF_INSTANCES)
        );
        assert!(
            blas.nodes
                .iter()
                .all(|n| n.count as usize <= LEAF_TRIANGLES)
        );
    }
}
