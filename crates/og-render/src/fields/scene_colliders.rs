//! The scene's colliders ([`crate::RenderScene::colliders`]) as a
//! compute kernel reads them: [`ColliderBuffer::write`] writes each
//! collider near one of a set of boxes as a record, with a list per box of
//! the records near it, and `shaders/scene_colliders.wgsl` pushes a point
//! out of a list's colliders. Particles, debris, visual bodies and visual
//! fluids each keep one and meet the world only through it.
//!
//! The format (the GPU visual-body solver's, `gpu/visual-cloth-softbody`,
//! which this module is shared with):
//! word 0: the records' count and the first word after them (u32 bits);
//! then each record, 8 vec4s: kind (u32 bits in x) and its shape; then the
//! lists, each a count and record indices; then the height fields'
//! samples. Kinds: 0 plane (unit normal, offset), 1 sphere (centre,
//! radius), 2 capsule (one end and the radius, the other end), 3 oriented box (centre; three unit axes
//! with their half extents in w), 4 a height field's patch under the
//! boxes (world to local rows, local to world rows, then origin x and z,
//! the cell and the samples per row and rows (u32 bits, 16:16); x of the
//! head's y: its first sample's word; z: the z cell size; w: the first
//! hole-mask word). Kind 5 is a local cylinder (inverse rows, radius and
//! half-height); kind 6 a local convex (inverse rows, tail plane offset
//! and count). The tail's planes are outward (normal, offset). Kind 7 is a
//! local triangle mesh BVH (inverse rows, forward rows, inv_scale/tri_count,
//! BVH node offset and leaf-ordered triangle offset).
//!
//! A triangle mesh is written as the part of its tree about a box
//! ([`Crop`]): a terrain's cliffs and boulders are most of a million
//! faces, of which a body meets a few. The crops stand after everything
//! else, each where it was first written until no body is about it: a frame
//! writes what comes before them and the crops it is the first to meet.
//!
//! A stand (one shape at many places) is written as a record for each place
//! near a box; hulls that share their planes share the words.
//!
//! When a packed collider moves, a table follows the samples, three
//! vec4s a record (a point of the collider, that point's velocity, the
//! spin about it; zeros at rest), and word 0's z is its first vec4 (u32
//! bits; 0 without the table).
//!
//! A buffer made [`ColliderBuffer::in_cells`] ends with a grid over all the
//! boxes, whose lists then hold only the wide ([`wide`]): word 0's w is its
//! first vec4 (u32 bits; 0 without): the least x and z, a cell's side, the
//! cells along x and z (u32 bits, 16:16); then how many the others are and
//! the word their indices begin at; then where each cell's record indices
//! begin and the last's end, as words of the buffer; then those indices, and
//! the others' all. A cell names the others within [`SPARE`] of it.

use crate::particles::{ColliderMotion, SceneCollider, local_box};
use glam::{Mat4, Vec3};
use og_core::bvh::BvhNode;
use std::borrow::Cow;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

/// The box `lo`..`hi` and all that `motion` may have brought past what is in
/// it in `seconds`, as far as anything is carried (`CARRY` in particles/cpu.rs).
pub(crate) fn swept(
    (lo, hi): (Vec3, Vec3),
    motion: &[ColliderMotion],
    seconds: f32,
) -> (Vec3, Vec3) {
    let by = motion.iter().fold(0.0f32, |by, m| {
        let arm = (lo - m.about).abs().max((hi - m.about).abs());
        by.max((m.linear.length() + m.angular.length() * arm.length()) * seconds)
    });
    let by = Vec3::splat(by.min(1.0));
    (lo - by, hi + by)
}

/// The most samples a height field's patch has a side.
const PATCH: u32 = 64;
/// A patch begins and ends at every so many samples where it can, so the bodies
/// about one place share it.
const TILE: f32 = 8.0;
/// The least side of a cell (m), and the most cells a side of the grid has.
const CELL: f32 = 4.0;
const CELLS: u32 = 64;
/// How far past its cell a cell's records reach (m): `CELL_SPARE` in
/// shaders/scene_colliders.wgsl.
const SPARE: f32 = 1.25;
/// A mesh of no more faces than this is written whole.
const WHOLE: usize = 1024;

/// A triangle mesh's tree about a box of its own space: the nodes that
/// meet the box, then the corners of their leaves' faces.
struct Crop {
    /// The mesh's nodes, which tell it from any other while they are held.
    mesh: Arc<[BvhNode]>,
    about: (Vec3, Vec3),
    nodes: u32,
    faces: u32,
    words: Vec<f32>,
    /// The word it stands at in the buffer (none: it is not there yet).
    at: Option<usize>,
}

/// Gives each crop that has no place the first room past word `from` that
/// holds it, among the ones that have; the word the last of them ends at.
fn place(crops: &mut [Crop], from: usize) -> usize {
    let mut taken: Vec<(usize, usize)> = crops
        .iter()
        .filter_map(|c| c.at.map(|at| (at, at + c.words.len())))
        .collect();
    taken.sort_unstable();
    for c in crops.iter_mut().filter(|c| c.at.is_none()) {
        let (mut at, mut i) = (from, 0);
        while let Some(&(start, end)) = taken.get(i)
            && at + c.words.len() > start
        {
            (at, i) = (end, i + 1);
        }
        taken.insert(i, (at, at + c.words.len()));
        c.at = Some(at);
    }
    taken.last().map_or(from, |t| t.1)
}

impl Crop {
    /// The box a crop for the world box `lo`..`hi` is taken about: grown to
    /// a coarse lattice, so a body that drifts keeps its crop.
    fn about(mesh: &[BvhNode], faces: usize, to_local: &Mat4, lo: Vec3, hi: Vec3) -> (Vec3, Vec3) {
        let root = mesh[0];
        if faces <= WHOLE {
            return (root.min, root.max);
        }
        let (centre, half) = local_box(to_local, lo, hi);
        // A step between an eighth and a quarter of the box, and never
        // less than a quarter step to spare.
        let step = (half.max_element().max(1e-3) * 0.25).log2().ceil().exp2();
        let spare = Vec3::splat(step * 0.25);
        let lo = ((centre - half - spare) / step).floor() * step;
        let hi = ((centre + half + spare) / step).ceil() * step;
        (lo.max(root.min), hi.min(root.max))
    }

    fn new(
        mesh: &Arc<[BvhNode]>,
        order: &[u32],
        face: impl Fn(u32) -> [Vec3; 3],
        about: (Vec3, Vec3),
    ) -> Crop {
        let mut kept = Vec::new();
        let mut faces = Vec::new();
        if any_leaf(mesh, 0, about) {
            keep(mesh, order, 0, about, &mut kept, &mut faces);
        }
        let mut words = Vec::with_capacity(kept.len() * 8 + faces.len() * 9);
        for n in &kept {
            words.extend(n.min.to_array());
            words.push(f32::from_bits(n.first));
            words.extend(n.max.to_array());
            words.push(f32::from_bits(n.count));
        }
        for &f in &faces {
            words.extend(face(f).iter().flat_map(|p| p.to_array()));
        }
        Crop {
            mesh: mesh.clone(),
            about,
            nodes: kept.len() as u32,
            faces: faces.len() as u32,
            words,
            at: None,
        }
    }
}

/// Whether a leaf under node `i` meets the box.
fn any_leaf(nodes: &[BvhNode], i: u32, (lo, hi): (Vec3, Vec3)) -> bool {
    let n = nodes[i as usize];
    n.min.cmple(hi).all()
        && n.max.cmpge(lo).all()
        && (n.count > 0 || any_leaf(nodes, i + 1, (lo, hi)) || any_leaf(nodes, n.first, (lo, hi)))
}

/// Writes the tree under node `i`, which has a leaf in the box, less what
/// does not meet the box: depth first as it was, and never deeper.
fn keep(
    nodes: &[BvhNode],
    order: &[u32],
    mut i: u32,
    about: (Vec3, Vec3),
    kept: &mut Vec<BvhNode>,
    faces: &mut Vec<u32>,
) {
    loop {
        let n = nodes[i as usize];
        if n.count > 0 {
            let first = faces.len() as u32;
            faces.extend(&order[n.first as usize..(n.first + n.count) as usize]);
            kept.push(BvhNode { first, ..n });
            return;
        }
        match (
            any_leaf(nodes, i + 1, about),
            any_leaf(nodes, n.first, about),
        ) {
            (true, true) => {
                let at = kept.len();
                kept.push(n);
                keep(nodes, order, i + 1, about, kept, faces);
                kept[at].first = kept.len() as u32;
                i = n.first;
            }
            // A node with one child left is that child.
            (true, false) => i += 1,
            _ => i = n.first,
        }
    }
}

/// The buffer a system's kernels read the scene's colliders from.
pub(crate) struct ColliderBuffer {
    buffer: wgpu::Buffer,
    label: &'static str,
    /// Bumped when `buffer` is made again (its bind groups with it).
    pub generation: u64,
    /// The crops of the last write's bodies (one may be empty, so that it is
    /// not looked for again), and the vec4 their room begins at (0: none
    /// written yet).
    crops: Vec<Crop>,
    crops_at: usize,
    /// Bumped when a crop is written.
    crops_written: u64,
    /// The hash of what comes before the crops, as it was last written.
    front: Option<u64>,
    /// The last write held too many for a buffer, and said so.
    over: bool,
    in_cells: bool,
}

impl ColliderBuffer {
    pub(crate) fn new(device: &wgpu::Device, label: &'static str) -> Self {
        ColliderBuffer {
            buffer: Self::make(device, label, 4096),
            label,
            generation: 1,
            crops: Vec::new(),
            crops_at: 0,
            crops_written: 0,
            front: None,
            over: false,
            in_cells: false,
        }
    }

    /// With a grid, for kernels that ask `colliders_near`.
    pub(crate) fn in_cells(mut self) -> Self {
        self.in_cells = true;
        self
    }

    fn make(device: &wgpu::Device, label: &'static str, size: u64) -> wgpu::Buffer {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some(label),
                size,
                usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            },
        )
    }

    pub(crate) fn buffer(&self) -> &wgpu::Buffer {
        &self.buffer
    }

    /// Writes `colliders` near each of `bounds` (world boxes, min and max)
    /// as the module docs say; each box's list (`u32::MAX` when nothing is
    /// near it) and a hash of all that is in the buffer. More than one of
    /// the device's buffers holds are not written, and nothing is near any. `motion` names the
    /// colliders that move, in their order.
    pub(crate) fn write<'a>(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        colliders: impl IntoIterator<Item = &'a SceneCollider>,
        motion: &[ColliderMotion],
        bounds: &[(Vec3, Vec3)],
    ) -> (Vec<u32>, u64) {
        let Packed {
            words: mut front,
            lists,
            meshes,
        } = pack(&mut self.crops, colliders, motion, bounds, self.in_cells);
        // Room for the front to grow without moving the crops.
        if front.len() > self.crops_at {
            self.crops_at = front.len().next_power_of_two();
            self.crops.iter_mut().for_each(|c| c.at = None);
        }
        let limit = device.limits().max_storage_buffer_binding_size;
        let mut fresh: Vec<bool> = self.crops.iter().map(|c| c.at.is_none()).collect();
        let bytes = |end: usize| (end.next_multiple_of(4) * 4) as u64;
        let mut end = place(&mut self.crops, self.crops_at * 4);
        if bytes(end) > limit {
            // The room between them may hold what does not fit after them.
            self.crops.iter_mut().for_each(|c| c.at = None);
            fresh.fill(true);
            end = place(&mut self.crops, self.crops_at * 4);
        }
        let bytes = if self.crops.iter().all(|c| c.words.is_empty()) {
            front.len() as u64 * 16
        } else {
            bytes(end)
        };
        if bytes > limit {
            self.crops.iter_mut().for_each(|c| c.at = None);
            if !std::mem::replace(&mut self.over, true) {
                log::warn!(
                    "og-render: the {} take {bytes} bytes and one of this device's buffers holds {limit}: nothing meets them until fewer are near",
                    self.label
                );
            }
            return (vec![u32::MAX; bounds.len()], 0);
        }
        self.over = false;
        if bytes > self.buffer.size() {
            self.buffer = Self::make(device, self.label, bytes.next_power_of_two().min(limit));
            self.generation += 1;
            self.front = None;
            fresh.fill(true);
        }
        for (record, crop) in meshes {
            let head = &mut front[1 + record as usize * 8];
            let crop = &self.crops[crop];
            let nodes = crop.at.expect("placed above") as u32;
            head[1] = f32::from_bits(nodes);
            head[2] = f32::from_bits(nodes + crop.nodes * 8);
        }
        let hash = og_core::hash::hash_bytes(bytemuck::cast_slice(&front));
        if self.front.replace(hash) != Some(hash) {
            crate::traffic::write_buffer(queue, &self.buffer, 0, bytemuck::cast_slice(&front));
        }
        for (c, _) in self.crops.iter().zip(fresh).filter(|(_, fresh)| *fresh) {
            if let Some(at) = c.at.filter(|_| !c.words.is_empty()) {
                self.crops_written += 1;
                crate::traffic::write_buffer(
                    queue,
                    &self.buffer,
                    at as u64 * 4,
                    bytemuck::cast_slice(&c.words),
                );
            }
        }
        let stamp = og_core::hash::hash_words([hash, self.crops_written]);
        (lists, stamp)
    }
}

/// What a write lays before the crops.
struct Packed {
    words: Vec<[f32; 4]>,
    lists: Vec<u32>,
    /// The records of triangle meshes, and which crop each reads.
    meshes: Vec<(u32, usize)>,
}

/// The world box of a collider whose shape has one of its own.
fn extent(c: &SceneCollider) -> Option<(Vec3, Vec3)> {
    let placed = |transform: &Mat4, centre: Vec3, half: Vec3| {
        let c = transform.transform_point3(centre);
        let r = (0..3)
            .map(|k| transform.col(k).truncate().abs() * half[k])
            .fold(Vec3::ZERO, |s, v| s + v);
        (c - r, c + r)
    };
    match c {
        SceneCollider::Capsule { a, b, radius } => {
            let r = Vec3::splat(*radius);
            Some((a.min(*b) - r, a.max(*b) + r))
        }
        SceneCollider::Box {
            transform,
            half_extents,
        } => Some(placed(transform, Vec3::ZERO, *half_extents)),
        SceneCollider::Cylinder {
            transform,
            radius,
            half_height,
        } => {
            let half = Vec3::new(*radius, *half_height, *radius);
            Some(placed(transform, Vec3::ZERO, half))
        }
        SceneCollider::TriMesh {
            transform, nodes, ..
        } => nodes.first().map(|root| {
            let (centre, half) = ((root.min + root.max) * 0.5, (root.max - root.min) * 0.5);
            placed(transform, centre, half)
        }),
        _ => None,
    }
}

/// Whether the collider may meet a box. What it takes of the collider alone
/// is worked out once, for a frame asks this of hundreds of pieces.
fn meets(c: &SceneCollider) -> Box<dyn Fn(Vec3, Vec3) -> bool + '_> {
    if let Some((from, to)) = extent(c) {
        return Box::new(move |lo, hi| from.cmple(hi).all() && to.cmpge(lo).all());
    }
    match c {
        SceneCollider::Plane { .. } => Box::new(|_, _| true),
        SceneCollider::Sphere { center, radius } => {
            Box::new(|lo, hi| (center.clamp(lo, hi) - *center).length() <= *radius)
        }
        SceneCollider::Convex { transform, planes } if !planes.is_empty() => {
            let inv = transform.inverse();
            Box::new(move |lo, hi| {
                let (lc, lr) = local_box(&inv, lo, hi);
                planes
                    .iter()
                    .all(|pl| pl.truncate().dot(lc) - pl.truncate().abs().dot(lr) <= pl.w)
            })
        }
        SceneCollider::HeightField { data, transform } => {
            let inv = transform.inverse();
            Box::new(move |lo, hi| window(data, &inv, (lo, hi)).is_some())
        }
        // A stand's places are asked for one by one.
        _ => Box::new(|_, _| false),
    }
}

/// Whether a collider stays in its boxes' lists and out of the cells: a plane
/// is everywhere, and a height field's patch and a mesh's crop are of one
/// box, another's beside them.
fn wide(c: &SceneCollider) -> bool {
    use SceneCollider::{HeightField, Plane, TriMesh};
    matches!(c, Plane { .. } | HeightField { .. } | TriMesh { .. })
}

/// The grid over `bounds`, and the records each cell names.
struct Grid {
    /// The corner of least x and z, and the least and greatest y.
    from: glam::Vec2,
    tall: (f32, f32),
    cell: f32,
    sides: glam::UVec2,
    /// All that the cells name.
    all: Vec<u32>,
    /// Cells and the records they name, a record at a time.
    named: Vec<(u32, u32)>,
}

impl Grid {
    fn over(bounds: &[(Vec3, Vec3)]) -> Option<Grid> {
        use glam::Vec3Swizzles;
        let (lo, hi) = (bounds.iter().copied()).reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))?;
        let mut cell = CELL;
        loop {
            // On a lattice, so it stays as the boxes drift.
            let from = (lo.xz() / cell).floor();
            let sides = (hi.xz() / cell).floor() - from + 1.0;
            if sides.max_element() <= CELLS as f32 {
                return Some(Grid {
                    from: from * cell,
                    tall: (lo.y, hi.y),
                    cell,
                    sides: sides.as_uvec2(),
                    all: Vec::new(),
                    named: Vec::new(),
                });
            }
            if !sides.is_finite() {
                return None;
            }
            cell *= 2.0;
        }
    }

    /// Names `record`, of collider `c`, in each cell it `meets`: in those its
    /// world box does, or a square of cells at a time, then its quarters.
    fn name(&mut self, record: u32, c: &SceneCollider, meets: &dyn Fn(Vec3, Vec3) -> bool) {
        use glam::Vec3Swizzles;
        self.all.push(record);
        if let Some((lo, hi)) = extent(c) {
            let at = |p: glam::Vec2| ((p - self.from) / self.cell).floor();
            let lo = at(lo.xz() - SPARE).max(glam::Vec2::ZERO).as_uvec2();
            let hi = (at(hi.xz() + SPARE) + 1.0).as_uvec2().min(self.sides);
            let cells = (lo.y..hi.y).flat_map(|z| (lo.x..hi.x).map(move |x| (z, x)));
            (self.named).extend(cells.map(|(z, x)| (z * self.sides.x + x, record)));
            return;
        }
        let mut squares = vec![(glam::UVec2::ZERO, CELLS)];
        while let Some((at, side)) = squares.pop() {
            if at.cmpge(self.sides).any() {
                continue;
            }
            let lo = self.from + at.as_vec2() * self.cell - SPARE;
            let hi = lo + side as f32 * self.cell + 2.0 * SPARE;
            if !meets(
                Vec3::new(lo.x, self.tall.0 - SPARE, lo.y),
                Vec3::new(hi.x, self.tall.1 + SPARE, hi.y),
            ) {
                continue;
            }
            if side == 1 {
                self.named.push((at.y * self.sides.x + at.x, record));
                continue;
            }
            let half = side / 2;
            let quarters = [(0, 0), (half, 0), (0, half), (half, half)];
            squares.extend(quarters.map(|q| (at + glam::UVec2::from(q), half)));
        }
    }

    /// As the buffer holds it from word `at`.
    fn words(&self, at: usize) -> Vec<f32> {
        let cells = (self.sides.x * self.sides.y) as usize;
        let mut ends = vec![0u32; cells + 1];
        for &(cell, _) in &self.named {
            ends[cell as usize + 1] += 1;
        }
        let first = (at + 8 + cells + 1) as u32;
        ends[0] = first;
        for c in 0..cells {
            ends[c + 1] += ends[c];
        }
        let mut next = ends.clone();
        let mut names = vec![0u32; self.named.len()];
        for &(cell, record) in &self.named {
            let to = &mut next[cell as usize];
            names[(*to - first) as usize] = record;
            *to += 1;
        }
        let sides = f32::from_bits(self.sides.x | self.sides.y << 16);
        let all = [self.all.len() as u32, first + names.len() as u32, 0, 0];
        let mut out = vec![self.from.x, self.from.y, self.cell, sides];
        let rest = all.into_iter().chain(ends).chain(names);
        out.extend(rest.chain(self.all.iter().copied()).map(f32::from_bits));
        out.resize(out.len().next_multiple_of(4), 0.0);
        out
    }
}

/// The samples of a height field a patch under the world box holds, first and
/// last along x and z: from tile to tile, or the box's own where that is more
/// than a patch holds. None when the box is beside the field.
fn window(
    data: &crate::TerrainData,
    to_local: &Mat4,
    (lo, hi): (Vec3, Vec3),
) -> Option<(glam::Vec2, glam::Vec2)> {
    use glam::Vec3Swizzles;
    let (centre, reach) = local_box(to_local, lo, hi);
    let (lo, hi) = ((centre - reach).xz(), (centre + reach).xz());
    let half = data.size * 0.5;
    if lo.cmpge(half).any() || hi.cmple(-half).any() {
        return None;
    }
    let last = glam::Vec2::new((data.columns - 1) as f32, (data.rows - 1) as f32);
    let start = ((lo + half) / data.cell()).floor().max(glam::Vec2::ZERO);
    let end = ((hi + half) / data.cell()).ceil().min(last);
    let (from, to) = (
        (start / TILE).floor() * TILE,
        ((end / TILE).ceil() * TILE).min(last),
    );
    let fits = (to - from).max_element() < PATCH as f32;
    Some(if fits { (from, to) } else { (start, end) })
}

/// `colliders` near each of `bounds`, less where the crops stand. `crops`
/// is the last write's and becomes this one's. `in_cells`: with a grid.
fn pack<'a>(
    crops: &mut Vec<Crop>,
    colliders: impl IntoIterator<Item = &'a SceneCollider>,
    motion: &[ColliderMotion],
    bounds: &[(Vec3, Vec3)],
    in_cells: bool,
) -> Packed {
    let mut grid = in_cells.then(|| Grid::over(bounds)).flatten();
    let mut records: Vec<[[f32; 4]; 8]> = Vec::new();
    // Each record's motion, when its collider has one.
    let mut moving: Vec<Option<&ColliderMotion>> = Vec::new();
    let mut heights: Vec<f32> = Vec::new();
    let mut members: Vec<Vec<u32>> = vec![Vec::new(); bounds.len()];
    let mut met = vec![false; crops.len()];
    let mut meshes: Vec<(u32, usize)> = Vec::new();
    // Where the planes of each hull stand: the copies of a stand share theirs.
    let mut hulls: BTreeMap<*const glam::Vec4, u32> = BTreeMap::new();
    let solids = colliders.into_iter().enumerate().flat_map(|(at, c)| {
        let SceneCollider::Stand { transform, stand } = c else {
            return vec![(at, Cow::Borrowed(c))];
        };
        // A stand is the shapes about the boxes, each a collider of its own.
        let inv = transform.inverse();
        let near: BTreeSet<u32> = bounds
            .iter()
            .flat_map(|&(lo, hi)| stand.near(&inv, lo, hi))
            .collect();
        near.into_iter()
            .map(|k| {
                let c = stand.shape().placed(&(*transform * stand.place(k)));
                (at, Cow::Owned(c))
            })
            .collect()
    });
    for (at, c) in solids {
        let c = &*c;
        let meets = meets(c);
        // For the cells, one box it is near is enough to know of.
        let mut cells = grid.as_mut().filter(|_| !wide(c));
        let near: Vec<usize> = (bounds.iter().enumerate())
            .filter(|(_, b)| meets(b.0, b.1))
            .map(|(i, _)| i)
            .take(if cells.is_some() { 1 } else { usize::MAX })
            .collect();
        if near.is_empty() {
            continue;
        }
        // A terrain patch, as a mesh's crop, is one record for the bodies that
        // share it, never a union across distant ones.
        let groups = match c {
            SceneCollider::HeightField { data, transform } => {
                let inv = transform.inverse();
                let mut groups: BTreeMap<[u32; 4], Vec<usize>> = BTreeMap::new();
                for b in near {
                    if let Some((start, end)) = window(data, &inv, bounds[b]) {
                        let at = [start.x, start.y, end.x, end.y].map(|v| v as u32);
                        groups.entry(at).or_default().push(b);
                    }
                }
                groups.into_values().collect()
            }
            SceneCollider::TriMesh {
                transform,
                nodes,
                order,
                ..
            } => {
                let inv = transform.inverse();
                let mut groups: Vec<((Vec3, Vec3), Vec<usize>)> = Vec::new();
                for b in near {
                    let (lo, hi) = bounds[b];
                    let about = Crop::about(nodes, order.len(), &inv, lo, hi);
                    match groups.iter_mut().find(|(a, _)| *a == about) {
                        Some((_, near)) => near.push(b),
                        None => groups.push((about, vec![b])),
                    }
                }
                groups.into_iter().map(|(_, near)| near).collect()
            }
            _ => vec![near],
        };
        for near in groups {
            let mut r = [[0.0f32; 4]; 8];
            let kind = |k: u32| f32::from_bits(k);
            match c {
                SceneCollider::Plane { normal, offset } => {
                    let n = normal.normalize_or_zero();
                    if n == Vec3::ZERO {
                        continue;
                    }
                    r[0][0] = kind(0);
                    r[1] = n.extend(*offset / normal.length()).to_array();
                }
                SceneCollider::Sphere { center, radius } => {
                    r[0][0] = kind(1);
                    r[1] = center.extend(*radius).to_array();
                }
                SceneCollider::Capsule { a, b, radius } => {
                    r[0][0] = kind(2);
                    r[1] = a.extend(*radius).to_array();
                    r[2] = b.extend(0.0).to_array();
                }
                SceneCollider::Box {
                    transform,
                    half_extents,
                } => {
                    r[0][0] = kind(3);
                    r[1] = transform
                        .transform_point3(Vec3::ZERO)
                        .extend(0.0)
                        .to_array();
                    for k in 0..3 {
                        let axis = transform.col(k).truncate();
                        let len = axis.length();
                        r[2 + k] = (axis / len.max(1e-12))
                            .extend(half_extents[k] * len)
                            .to_array();
                    }
                }
                SceneCollider::HeightField { data, transform } => {
                    let inv = transform.inverse();
                    let Some((start, end)) = window(data, &inv, bounds[near[0]]) else {
                        continue;
                    };
                    let half = data.size * 0.5;
                    let source_cell = data.cell();
                    let extent = (end - start).max(glam::Vec2::ONE);
                    let side = (extent.x as u32 + 1).min(PATCH);
                    let rows = (extent.y as u32 + 1).min(PATCH);
                    let cell = extent * source_cell
                        / glam::Vec2::new((side - 1) as f32, (rows - 1) as f32);
                    let corner = start * source_cell - half;
                    let (x0, z0) = (corner.x, corner.y);
                    r[0] = [
                        kind(4),
                        0.0, // the first height's word, set below
                        cell.y,
                        0.0,
                    ];
                    let first = heights.len() as u32;
                    r[0][1] = f32::from_bits(first);
                    let sampler = crate::TerrainSampler::of(data);
                    for z in 0..rows {
                        for x in 0..side {
                            let at =
                                glam::Vec2::new(x0 + x as f32 * cell.x, z0 + z as f32 * cell.y);
                            heights.push(sampler.height(at.clamp(-half, half)));
                        }
                    }
                    r[0][3] = f32::from_bits(heights.len() as u32);
                    for z in 0..rows {
                        for x in 0..side {
                            let at = glam::Vec2::new(
                                x0 + (x as f32 + 0.5) * cell.x,
                                z0 + (z as f32 + 0.5) * cell.y,
                            );
                            heights.push(if data.hole(at) { 1.0 } else { 0.0 });
                        }
                    }
                    let rows4 = inv.transpose().to_cols_array_2d();
                    let fwd = transform.transpose().to_cols_array_2d();
                    r[1..4].copy_from_slice(&rows4[..3]);
                    r[4..7].copy_from_slice(&fwd[..3]);
                    r[7] = [x0, z0, cell.x, f32::from_bits(side | rows << 16)];
                }
                SceneCollider::Cylinder {
                    transform,
                    radius,
                    half_height,
                } => {
                    r[0][0] = kind(5);
                    let inv = transform.inverse().transpose().to_cols_array_2d();
                    r[1..4].copy_from_slice(&inv[..3]);
                    r[4] = [*radius, *half_height, 0.0, 0.0];
                }
                SceneCollider::Convex { transform, planes } => {
                    if planes.is_empty() {
                        continue;
                    }
                    r[0][0] = kind(6);
                    let first = *hulls.entry(planes.as_ptr()).or_insert_with(|| {
                        let first = heights.len() as u32;
                        heights.extend(planes.iter().flat_map(|p| p.to_array()));
                        first
                    });
                    r[0][1] = f32::from_bits(first);
                    r[0][2] = f32::from_bits(planes.len() as u32);
                    let inv = transform.inverse().transpose().to_cols_array_2d();
                    r[1..4].copy_from_slice(&inv[..3]);
                }
                SceneCollider::Stand { .. } => unreachable!("written as its shapes"),
                SceneCollider::TriMesh {
                    transform,
                    positions,
                    indices,
                    nodes,
                    order,
                } => {
                    if nodes.is_empty() || order.is_empty() {
                        continue;
                    }
                    let inv = transform.inverse();
                    let min_axis = transform
                        .x_axis
                        .truncate()
                        .length()
                        .min(transform.y_axis.truncate().length())
                        .min(transform.z_axis.truncate().length());
                    let inv_scale = 1.0 / min_axis.max(1e-6);
                    let (lo, hi) = bounds[near[0]];
                    let about = Crop::about(nodes, order.len(), &inv, lo, hi);
                    let is = |c: &Crop| Arc::ptr_eq(&c.mesh, nodes) && c.about == about;
                    let crop = crops.iter().position(is).unwrap_or_else(|| {
                        let face = |f: u32| indices[f as usize].map(|i| positions[i as usize]);
                        crops.push(Crop::new(nodes, order, face, about));
                        met.push(true);
                        crops.len() - 1
                    });
                    met[crop] = true;
                    if crops[crop].nodes == 0 {
                        continue;
                    }
                    meshes.push((records.len() as u32, crop));
                    r[0][0] = kind(7);
                    r[0][3] = f32::from_bits(crops[crop].nodes);
                    let inv_rows = inv.transpose().to_cols_array_2d();
                    let fwd_rows = transform.transpose().to_cols_array_2d();
                    r[1..4].copy_from_slice(&inv_rows[..3]);
                    r[4..7].copy_from_slice(&fwd_rows[..3]);
                    r[7] = [inv_scale, 0.0, 0.0, f32::from_bits(crops[crop].faces)];
                }
            }
            let index = records.len() as u32;
            records.push(r);
            moving.push(
                motion
                    .binary_search_by_key(&(at as u32), |m| m.collider)
                    .ok()
                    .map(|m| &motion[m]),
            );
            if let Some(grid) = &mut cells {
                grid.name(index, c, &*meets);
                continue;
            }
            for b in near {
                members[b].push(index);
            }
        }
    }
    let grid = grid.filter(|g| !g.all.is_empty());
    // Words after the records: the lists, then the heights.
    let base = 4 + records.len() * 32;
    let mut tail: Vec<u32> = Vec::new();
    let lists = members
        .iter()
        .map(|m| {
            if m.is_empty() && grid.is_none() {
                return u32::MAX;
            }
            let at = tail.len() as u32;
            tail.push(m.len() as u32);
            tail.extend(m);
            at
        })
        .collect();
    let heights_at = (base + tail.len()) as u32;
    let mut out =
        Vec::with_capacity(1 + records.len() * 8 + (tail.len() + heights.len()).div_ceil(4));
    out.push([
        f32::from_bits(records.len() as u32),
        f32::from_bits(base as u32),
        0.0,
        0.0,
    ]);
    for mut r in records {
        let k = r[0][0].to_bits();
        if matches!(k, 4 | 6) {
            r[0][1] = f32::from_bits(r[0][1].to_bits() + heights_at);
        }
        if k == 4 {
            r[0][3] = f32::from_bits(r[0][3].to_bits() + heights_at);
        }
        out.extend(r);
    }
    let mut words: Vec<f32> = tail.into_iter().map(f32::from_bits).collect();
    words.extend(heights);
    while !words.len().is_multiple_of(4) {
        words.push(0.0);
    }
    out.extend(words.as_chunks::<4>().0.iter().copied());
    if moving.iter().any(Option::is_some) {
        out[0][2] = f32::from_bits(out.len() as u32);
        for m in moving {
            let [about, linear, angular] =
                m.map_or([Vec3::ZERO; 3], |m| [m.about, m.linear, m.angular]);
            out.extend([about, linear, angular].map(|v| v.extend(0.0).to_array()));
        }
    }
    if let Some(grid) = grid {
        out[0][3] = f32::from_bits(out.len() as u32);
        let words = grid.words(out.len() * 4);
        out.extend(words.as_chunks::<4>().0.iter().copied());
    }
    // The crops no body is about go.
    if met.contains(&false) {
        let to: Vec<usize> = met
            .iter()
            .scan(0, |n, &m| {
                *n += usize::from(m);
                Some(*n - usize::from(m))
            })
            .collect();
        for (_, crop) in &mut meshes {
            *crop = to[*crop];
        }
        let mut met = met.into_iter();
        crops.retain(|_| met.next().unwrap());
    }
    Packed {
        words: out,
        lists,
        meshes,
    }
}

/// A stand is to the kernels its shapes about the boxes, each a record of
/// its own, as if each were a collider; their hull's planes stand once.
#[test]
fn a_stand_is_written_as_the_places_near_a_box() {
    let half = Vec3::splat(0.5);
    let planes: Arc<[glam::Vec4]> = Vec3::AXES
        .into_iter()
        .flat_map(|n| [n.extend(0.5), (-n).extend(0.5)])
        .collect();
    let block = SceneCollider::Box {
        transform: Mat4::IDENTITY,
        half_extents: half,
    };
    let hull = SceneCollider::Convex {
        transform: Mat4::IDENTITY,
        planes,
    };
    let places: Vec<Mat4> = (0..2500)
        .map(|k| {
            Mat4::from_scale_rotation_translation(
                Vec3::new(1.0, 1.5, 0.7),
                glam::Quat::from_rotation_y(k as f32),
                Vec3::new((k % 50) as f32, 0.0, (k / 50) as f32) * 4.0,
            )
        })
        .collect();
    let moved = Mat4::from_rotation_translation(
        glam::Quat::from_rotation_z(0.2),
        Vec3::new(3.0, 1.0, -2.0),
    );
    let about = |at: Vec3, r: f32| {
        let c = moved.transform_point3(at);
        (c - r, c + r)
    };
    let bounds = [
        about(Vec3::new(40.0, 0.0, 40.0), 5.0),
        about(Vec3::new(160.0, 0.0, 8.0), 3.0),
        about(Vec3::new(-90.0, 0.0, 0.0), 2.0),
    ];
    let written = |shape: &SceneCollider| {
        let stand = crate::Stand::new(shape.clone(), (-half, half), places.clone()).unwrap();
        let stand = [SceneCollider::Stand {
            transform: moved,
            stand: Arc::new(stand),
        }];
        pack(&mut Vec::new(), &stand, &[], &bounds, false)
    };
    let flat: Vec<_> = places.iter().map(|m| block.placed(&(moved * *m))).collect();
    let (a, b) = (
        written(&block),
        pack(&mut Vec::new(), &flat, &[], &bounds, false),
    );
    let bits = |w: &[[f32; 4]]| -> Vec<u32> { w.iter().flatten().map(|v| v.to_bits()).collect() };
    assert_eq!(bits(&a.words), bits(&b.words));
    assert_eq!((&a.lists, a.lists[2]), (&b.lists, u32::MAX));
    let records = a.words[0][0].to_bits() as usize;
    assert!((8..60).contains(&records), "{records} of 2500");
    // Hulls are their records, the lists and one hull's 24 numbers.
    let c = written(&hull);
    let records = c.words[0][0].to_bits() as usize;
    let most = 1 + records * 8 + (2 * (records + 1) + 24).div_ceil(4);
    assert!(
        records >= 8 && c.words.len() <= most,
        "{records}: {}",
        c.words.len()
    );
}

/// Whatever a particle may reach from where it is, its cell or its list
/// names, and a cell names few of the hundreds there are.
#[test]
fn a_cell_names_all_within_reach_of_it() {
    let mut state = 11u32;
    let mut unit = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1u32 << 24) as f32
    };
    let mut at = |y: f32| Vec3::new(unit() * 150.0 - 90.0, unit() * y, unit() * 110.0 - 30.0);
    // How far each is from a point, by its own shape.
    let (mut solids, mut centres) = (Vec::new(), Vec::new());
    solids.push(SceneCollider::Plane {
        normal: Vec3::Y,
        offset: 0.0,
    });
    for k in 0..600 {
        let center = at(12.0);
        let radius = 0.2 + (k % 7) as f32;
        centres.push((center, radius));
        let transform = Mat4::from_translation(center);
        // A ball, or the upright box or hull of one as wide.
        solids.push(match k % 3 {
            0 => SceneCollider::Sphere { center, radius },
            1 => SceneCollider::Box {
                transform,
                half_extents: Vec3::splat(radius),
            },
            _ => SceneCollider::Convex {
                transform,
                planes: (Vec3::AXES.into_iter())
                    .flat_map(|n| [n.extend(radius), (-n).extend(radius)])
                    .collect(),
            },
        });
    }
    let bounds = [
        (Vec3::new(-88.0, 0.0, -25.0), Vec3::new(20.0, 12.0, 60.0)),
        (Vec3::new(-20.0, 1.0, -3.0), Vec3::new(55.0, 15.0, 75.0)),
    ];
    let packed = pack(&mut Vec::new(), &solids, &[], &bounds, true);
    let words: Vec<u32> = (packed.words.iter().flatten())
        .map(|w| w.to_bits())
        .collect();
    let base = words[1] as usize;
    let header = words[3] as usize * 4;
    let [x, z, cell] = std::array::from_fn(|k| f32::from_bits(words[header + k]));
    let sides = (words[header + 3] & 0xffff, words[header + 3] >> 16);
    let all = words[header + 5] as usize;
    let all = &words[all..all + words[header + 4] as usize];
    // The record of a solid, by the numbers it was written from.
    let record = |c: Vec3, r: f32| {
        (0..words[0] as usize).find(|i| {
            let w = |k: usize| f32::from_bits(words[4 + i * 32 + k]);
            match words[4 + i * 32] {
                1 => [w(4), w(5), w(6), w(7)] == [c.x, c.y, c.z, r],
                3 => [w(4), w(5), w(6)] == c.to_array(),
                6 => [w(7), w(11), w(15)] == [-c.x, -c.y, -c.z],
                _ => false,
            }
        })
    };
    let (mut named, mut asked) = (0, 0);
    for (b, &(lo, hi)) in bounds.iter().enumerate() {
        let list = base + packed.lists[b] as usize;
        assert_eq!(words[list], 1, "the plane is the one wide record");
        assert_eq!(words[4 + words[list + 1] as usize * 32], 0);
        for _ in 0..200 {
            // All within reach of it is near the box too.
            let p = lo + SPARE + (at(900.0) * 0.37).rem_euclid(hi - lo - 2.0 * SPARE);
            let c = [(p.x - x) / cell, (p.z - z) / cell].map(|v| v.floor() as u32);
            assert!(c[0] < sides.0 && c[1] < sides.1);
            let k = header + 8 + (c[1] * sides.0 + c[0]) as usize;
            let cell = &words[words[k] as usize..words[k + 1] as usize];
            for (i, &(centre, radius)) in centres.iter().enumerate() {
                let d = (p - centre).abs();
                let ball = i % 3 == 0;
                let far = match ball {
                    true => d.length() - radius,
                    false => (d - radius).max(Vec3::ZERO).length(),
                };
                if far <= SPARE {
                    let r = record(centre, radius).expect("near a box") as u32;
                    assert!(cell.contains(&r), "{centre} {radius} from {p}");
                    assert!(all.contains(&r));
                }
            }
            named += cell.len();
            asked += all.len();
        }
    }
    assert!(named * 4 < asked, "{named} of {asked}");
}

/// A crop stays where it is while others come and go, one that comes takes
/// the room of one that went, and no two share a word.
#[test]
fn a_crop_stays_where_it_is_while_others_come_and_go() {
    let crop = |words: usize| Crop {
        mesh: Arc::new([]),
        about: Default::default(),
        nodes: 1,
        faces: 0,
        words: vec![0.0; words],
        at: None,
    };
    let at = |crops: &[Crop]| -> Vec<usize> { crops.iter().map(|c| c.at.unwrap()).collect() };
    let mut crops: Vec<_> = [10, 6, 8].map(crop).into();
    assert_eq!(place(&mut crops, 100), 124);
    assert_eq!(at(&crops), [100, 110, 116]);
    crops.remove(1);
    crops.extend([7, 0, 4, 2, 1].map(crop));
    assert_eq!(place(&mut crops, 100), 132);
    assert_eq!(at(&crops), [100, 116, 124, 100, 110, 114, 131]);
}

/// Pieces that lie about one place read one patch of the ground, with the
/// field's own samples; one far off has its own.
#[test]
fn pieces_about_one_place_share_a_patch_of_the_ground() {
    let height = |c: u32, r: u32| (c * 3 + r * 7) as f32 * 0.01;
    let ground = SceneCollider::HeightField {
        data: crate::TerrainData {
            heights: (0..129 * 97).map(|k| height(k % 129, k / 129)).collect(),
            ..crate::TerrainData::flat(glam::Vec2::new(128.0, 96.0), 129, 97)
        },
        transform: Mat4::from_translation(Vec3::new(5.0, 0.0, -3.0)),
    };
    // Field samples (17.5, 9.5) and about it, (100.5, 80.5), and off the field.
    let about = |c: f32, r: f32| {
        let at = Vec3::new(c - 64.0 + 5.0, 0.0, r - 48.0 - 3.0);
        (at - 0.2, at + 0.2)
    };
    let mut bounds: Vec<_> = (0..50)
        .map(|k| about(17.5 + (k % 7) as f32 * 0.9, 9.5 + (k % 5) as f32))
        .collect();
    bounds.extend([about(100.5, 80.5), about(300.0, 9.0)]);
    let Packed { words, lists, .. } = pack(&mut Vec::new(), [&ground], &[], &bounds, false);
    assert_eq!(words[0][0].to_bits(), 2, "two patches for 51 pieces");
    let flat = words.as_flattened();
    let base = flat[1].to_bits();
    for (b, (c, r)) in [(0usize, (17u32, 9u32)), (50, (100, 80))] {
        let record = flat[(base + lists[b] + 1) as usize].to_bits() as usize;
        let head = 4 + record * 32;
        let (first, x0, z0) = (flat[head + 1].to_bits(), flat[head + 28], flat[head + 29]);
        let side = flat[head + 31].to_bits() & 0xffff;
        let (dx, dz) = (c - (x0 + 64.0) as u32, r - (z0 + 48.0) as u32);
        let read = flat[(first + dz * side + dx) as usize];
        assert!((read - height(c, r)).abs() < 1e-4, "{read} at {c}, {r}");
    }
    assert_eq!(lists[0..50].iter().filter(|&&l| l == u32::MAX).count(), 0);
    assert_eq!(lists[51], u32::MAX);
}

/// Points about a closed mesh and an open sheet, told apart by the CPU's
/// particles over the whole mesh and by the kernels over crops of it. The
/// expected sides are the shapes' own.
#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "requires GPU"]
fn the_cpu_and_the_kernels_agree_on_what_is_inside_a_mesh() {
    // A grid of `n` cells a side over the unit square of `u` and `v`.
    fn sheet(n: u32, at: impl Fn(f32, f32) -> Vec3) -> Vec<[Vec3; 3]> {
        let p = |i: u32, j: u32| at(i as f32 / n as f32, j as f32 / n as f32);
        let cells = (0..n * n).map(|k| (k % n, k / n));
        cells
            .flat_map(|(i, j)| {
                let (a, b) = (p(i, j), p(i + 1, j));
                let (c, d) = (p(i + 1, j + 1), p(i, j + 1));
                [[a, b, c], [a, c, d]]
            })
            .collect()
    }
    fn mesh(faces: &[[Vec3; 3]], transform: Mat4) -> SceneCollider {
        let (nodes, order) = og_core::bvh::build(faces);
        SceneCollider::TriMesh {
            transform,
            positions: faces.iter().flatten().copied().collect(),
            indices: (0..faces.len() as u32)
                .map(|f| [f * 3, f * 3 + 1, f * 3 + 2])
                .collect(),
            nodes: nodes.into(),
            order: order.into(),
        }
    }
    // A box 4 by 2 by 2 m and a roof 8 m square falling 1 in 2 along x,
    // both of far more faces than are written whole.
    let half = Vec3::new(2.0, 1.0, 1.0);
    let block: Vec<_> = (0..6)
        .flat_map(|side| {
            let (k, out) = (side / 2, if side % 2 == 0 { 1.0 } else { -1.0 });
            sheet(24, move |u, v| {
                let mut p = Vec3::ZERO;
                p[k] = out;
                p[(k + 1) % 3] = (2.0 * u - 1.0) * out;
                p[(k + 2) % 3] = 2.0 * v - 1.0;
                p * half
            })
        })
        .collect();
    let roof = |u: f32, v: f32| Vec3::new(8.0 * v - 4.0, 2.0 - 4.0 * v, 8.0 * u - 4.0);
    let up = Vec3::new(1.0, 2.0, 0.0).normalize();
    let placed = [
        Mat4::from_scale_rotation_translation(
            Vec3::new(1.5, 1.0, 1.0),
            glam::Quat::from_euler(glam::EulerRot::YXZ, 0.7, 0.3, -0.2),
            Vec3::new(20.0, 3.0, -5.0),
        ),
        // Turned inside out by a mirror, it is as solid as it was.
        Mat4::from_scale_rotation_translation(
            Vec3::new(-1.0, 1.0, 1.0),
            glam::Quat::from_rotation_y(0.4),
            Vec3::new(-20.0, 1.0, 4.0),
        ),
    ];
    let solids = [mesh(&block, placed[0]), mesh(&sheet(40, roof), placed[1])];
    // Every point with whether it is inside and whether it is held off,
    // where the shape alone tells.
    type Sides = Option<(bool, bool)>;
    let mut points: Vec<(usize, Vec3, Sides)> = Vec::new();
    for k in 0..3 {
        for s in [1.0, -1.0] {
            let mut face = Vec3::new(0.3, 0.21, -0.37);
            face[k] = s * half[k];
            let n = Vec3::AXES[k] * s;
            for (off, want) in [
                (-0.01, (true, true)),
                (0.01, (false, true)),
                (0.1, (false, false)),
            ] {
                points.push((0, face + n * off, Some(want)));
            }
        }
    }
    // Past the box's edges and corners, nearer one of the faces that meet.
    points.push((0, half + Vec3::new(0.012, 0.004, -0.4), Some((false, true))));
    points.push((
        0,
        half + Vec3::new(0.012, -0.004, -0.4),
        Some((false, true)),
    ));
    points.push((
        0,
        half + Vec3::new(-0.004, -0.009, -0.4),
        Some((true, true)),
    ));
    points.push((0, half + Vec3::new(0.01, 0.003, 0.006), Some((false, true))));
    let on = roof(0.43, 0.61);
    for (off, want) in [
        (-0.01, (true, true)),
        (0.01, (false, true)),
        // Far behind an open sheet is the open, not rock.
        (-0.2, (false, false)),
        (-3.0, (false, false)),
        (0.2, (false, false)),
    ] {
        points.push((1, on + up * off, Some(want)));
    }
    // Beyond its rim, level with it.
    let rim = roof(1.0, 0.61);
    points.push((1, rim + Vec3::Z * 0.01, Some((false, true))));
    points.push((1, rim + Vec3::Z * 0.1, Some((false, false))));
    // And many the CPU alone answers for.
    let mut state = 7u32;
    let mut unit = || {
        state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (state >> 8) as f32 / (1u32 << 24) as f32
    };
    for _ in 0..4000 {
        let k = (unit() * 3.0) as usize % 3;
        let mut p = Vec3::from_array(std::array::from_fn(|_| 2.0 * unit() - 1.0)) * half;
        p[k] = half[k] * p[k].signum() + 0.1 * (unit() - 0.5);
        points.push((0, p, None));
        let q = roof(unit(), unit()) + up * (0.1 * (unit() - 0.5));
        points.push((1, q, None));
    }
    let points: Vec<_> = points
        .into_iter()
        .map(|(m, p, want)| (m, placed[m].transform_point3(p), want))
        .collect();
    // Small boxes along the shapes, so each mesh is met through many crops.
    let mut boxes: Vec<(Vec3, Vec3)> = Vec::new();
    let mut entries: Vec<[f32; 4]> = Vec::new();
    for &(_, p, _) in &points {
        let corner = p.floor();
        let b = (corner, corner + 1.0);
        let i = boxes.iter().position(|x| *x == b).unwrap_or_else(|| {
            boxes.push(b);
            boxes.len() - 1
        });
        entries.push(p.extend(f32::from_bits(i as u32)).to_array());
    }
    // One in the hollow of the box meets no face of it.
    let hollow = placed[0].transform_point3(Vec3::ZERO);
    boxes.push((hollow - 0.05, hollow + 0.05));

    let renderer = crate::Renderer::new_blocking(&Default::default()).unwrap();
    let (device, queue) = (renderer.device(), renderer.queue());
    let mut packed = ColliderBuffer::new(device, "collider test");
    // Crops come and go before: each is read where it was left.
    for some in [&boxes[boxes.len() / 2..], &boxes[..boxes.len() / 3]] {
        packed.write(device, queue, &solids, &[], some);
    }
    let (lists, first) = packed.write(device, queue, &solids, &[], &boxes);
    let (again, second) = packed.write(device, queue, &solids, &[], &boxes);
    assert_eq!((&lists, first), (&again, second), "nothing moved");
    assert_eq!(lists.last(), Some(&u32::MAX));
    let faces: u32 = packed.crops.iter().map(|c| c.faces).max().unwrap();
    assert!(faces < 2000, "crops of {faces} faces are the whole mesh");
    for e in &mut entries {
        e[3] = f32::from_bits(lists[e[3].to_bits() as usize]);
    }
    let source = format!(
        "@group(0) @binding(0) var<storage, read> colliders: array<vec4<f32>>;
@group(0) @binding(1) var<storage, read> points: array<vec4<f32>>;
@group(0) @binding(2) var<storage, read_write> pushed: array<vec4<f32>>;
{}
@compute @workgroup_size(64)
fn main(@builtin(global_invocation_id) id: vec3<u32>) {{
  if (id.x >= arrayLength(&points)) {{ return; }}
  let p = points[id.x];
  let list = collider_list(bitcast<u32>(p.w));
  var out = vec4<f32>(p.xyz, 0.0);
  for (var k = 0u; k < list.x; k++) {{
    let h = push_collider(bitcast<u32>(collider_word(list.y + k)), p.xyz, 0.0);
    if (h.hit) {{ out = vec4<f32>(h.p, select(1.0, 2.0, h.inside)); }}
  }}
  pushed[id.x] = out;
}}",
        wgsl!("scene_colliders.wgsl")
    );
    use wgpu::BufferUsages as U;
    let bytes = entries.len() as u64 * 16;
    let buffer = |usage| {
        crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("collider test"),
                size: bytes,
                usage,
                mapped_at_creation: false,
            },
        )
    };
    let asked = buffer(U::STORAGE | U::COPY_DST);
    crate::traffic::write_buffer(queue, &asked, 0, bytemuck::cast_slice(&entries));
    let pushed = buffer(U::STORAGE | U::COPY_SRC);
    let read = buffer(U::MAP_READ | U::COPY_DST);
    let pipeline = crate::traffic::create_compute_pipeline(
        device,
        &wgpu::ComputePipelineDescriptor {
            label: None,
            layout: None,
            module: &device.create_shader_module(wgpu::ShaderModuleDescriptor {
                label: None,
                source: wgpu::ShaderSource::Wgsl(source.into()),
            }),
            entry_point: Some("main"),
            compilation_options: Default::default(),
            cache: None,
        },
    );
    let group = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[packed.buffer(), &asked, &pushed]
            .iter()
            .enumerate()
            .map(|(i, b)| wgpu::BindGroupEntry {
                binding: i as u32,
                resource: b.as_entire_binding(),
            })
            .collect::<Vec<_>>(),
    });
    let mut enc = device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&Default::default());
        pass.set_pipeline(&pipeline);
        pass.set_bind_group(0, &group, &[]);
        pass.dispatch_workgroups(entries.len().div_ceil(64) as u32, 1, 1);
    }
    enc.copy_buffer_to_buffer(&pushed, 0, &read, 0, bytes);
    queue.submit([enc.finish()]);
    let slice = read.slice(..);
    crate::traffic::map_async(&slice, wgpu::MapMode::Read, |result| result.unwrap());
    renderer.wait_idle().unwrap();
    let told = slice.get_mapped_range().unwrap();
    let told: &[[f32; 4]] = bytemuck::cast_slice(&told);
    for (&(m, p, want), t) in points.iter().zip(told) {
        let solid = &solids[m];
        let cpu = (solid.inside(p), solid.push_out(p));
        let gpu = (
            t[3] == 2.0,
            (t[3] > 0.0).then(|| Vec3::new(t[0], t[1], t[2])),
        );
        if let Some((inside, held)) = want {
            assert_eq!(
                (cpu.0, cpu.1.is_some()),
                (inside, held),
                "CPU, mesh {m} at {p}"
            );
        }
        assert_eq!(cpu.0, gpu.0, "inside mesh {m} at {p}");
        match (cpu.1, gpu.1) {
            (Some(a), Some(b)) => assert!((a - b).length() < 1e-3, "{p} to {a} or {b}"),
            (a, b) => assert_eq!(a, b, "held off mesh {m} at {p}"),
        }
    }
}
