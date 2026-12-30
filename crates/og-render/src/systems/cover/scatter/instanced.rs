//! Copies from a cooked instance set ([`ScatterInstances`]): its instances
//! of one kind, bucketed once into square chunks of the set's frame, each
//! chunk's transforms built on the CPU when it first comes within the
//! distance. Sparse neighbours can share one GPU cull and indirect list.
//!
//! A kind's chunks are sized by how densely it stands, as a placed
//! scatter's are by its rule's grid (cover/place.rs `CHUNK_CELLS`): the
//! cull runs a workgroup a chunk and the frame plans, lists and draws by
//! chunk, so a wood in chunks of a couple of dozen trees costs the frame
//! its chunks, not its trees (a 2.4 km forest of 120,000 trees in 32 m
//! chunks: 18,000 chunks of its parts, 4,900 draws). A cell of more copies
//! than a workgroup takes is halved between them where they stand, so
//! fallen leaves by the ten thousand are left out of the view by the
//! chunk, not leaf by leaf.

use super::*;
use crate::VegetationBudget;
use og_render_data::instances::InstanceSet;
use std::collections::BTreeMap;

/// A chunk's least side in the set's frame, in metres.
const INSTANCE_CHUNK: f32 = 32.0;
/// A chunk's side at most: its bounds still tell the view, the distance
/// and the cascades apart.
const INSTANCE_CHUNK_MOST: f32 = 128.0;
/// The copies a kind's chunks hold on average at most: half a workgroup's,
/// so few chunks pass it (one that does is halved, [`halve`]).
const INSTANCE_CHUNK_FILL: usize = crate::scatter_cull::MAX_CHUNK_COPIES as usize / 2;

/// The most copies a list packs, and the most whose distance and view are
/// asked one by one on the CPU: one a lane (scatter_cull.wgsl CULL_LANES).
const FEW: usize = 128;

/// The side of the squares of ground the copies of a chunk of more are
/// bounded by, in metres: a lamp's reach. A sparse chunk's own sphere takes
/// in every lamp of a village, few of which have a tree by them.
const CLUMP: f32 = 8.0;

/// A set's instances of one kind by chunk, one workgroup's at most, how many
/// they are, how many stand on a square metre of the cells they stand in, and
/// the range of their scale.
pub(super) struct Buckets {
    count: usize,
    density: f32,
    scale: [f32; 2],
    chunks: Vec<Part>,
}

/// One chunk's instances and the box they stand in, along x and z.
struct Part {
    lo: Vec2,
    hi: Vec2,
    members: Vec<u32>,
    /// On a packed list's first cell, the number of cells it owns.
    list_len: usize,
}

/// Pack consecutive sparse cells within a single draw, never across kinds
/// or entities. Bound the spread as well as the work: a list spanning the
/// whole world would intersect every shadow cascade. Keep the source cells
/// for the distance cut, and the original copy order even inside a list.
fn pack_lists(mut parts: &mut [Part]) {
    while let Some((first, rest)) = parts.split_first_mut() {
        let (mut lo, mut hi, mut copies) = (first.lo, first.hi, first.members.len());
        for p in rest.iter() {
            copies += p.members.len();
            lo = lo.min(p.lo);
            hi = hi.max(p.hi);
            if copies > FEW || (hi - lo).max_element() > 4.0 * INSTANCE_CHUNK_MOST {
                break;
            }
            first.list_len += 1;
        }
        parts = &mut rest[first.list_len - 1..];
    }
}

/// Reach selects whole immutable lists. The GPU checks each copy against
/// the same distance, so crossing a cell never rekeys its neighbours.
fn lists(mut pending: &[Part], eye: Vec2, reach: f32, pack: bool) -> impl Iterator<Item = &[Part]> {
    std::iter::from_fn(move || {
        let first = pending.first()?;
        let (list, rest) = pending.split_at(if pack { first.list_len } else { 1 });
        pending = rest;
        Some(list)
    })
    .filter(move |list| {
        list.iter()
            .any(|p| (eye.clamp(p.lo, p.hi) - eye).length() <= reach)
    })
}

/// Halves `members` across the longer way they spread until each part is
/// one workgroup's at most.
fn halve(set: &InstanceSet, mut members: Vec<u32>, out: &mut Vec<Part>) {
    let at = |k: u32| {
        let [x, _, z] = set.instances[k as usize].position;
        Vec2::new(x, z)
    };
    let (lo, hi) = (members.iter()).fold((Vec2::MAX, Vec2::MIN), |(lo, hi), &k| {
        (lo.min(at(k)), hi.max(at(k)))
    });
    if members.len() <= crate::scatter_cull::MAX_CHUNK_COPIES as usize {
        out.push(Part {
            lo,
            hi,
            members,
            list_len: 1,
        });
        return;
    }
    let axis = usize::from(hi.x - lo.x < hi.y - lo.y);
    let half = members.len() / 2;
    members.select_nth_unstable_by(half, |&a, &b| {
        at(a)[axis].total_cmp(&at(b)[axis]).then(a.cmp(&b))
    });
    let mut rest = members.split_off(half);
    // The set's own order within a part, whatever the selection left.
    members.sort_unstable();
    rest.sort_unstable();
    halve(set, members, out);
    halve(set, rest, out);
}

/// `members` of `set` by the chunk of `side` metres each stands in.
fn cells(set: &InstanceSet, members: &[u32], side: f32) -> BTreeMap<(i32, i32), Vec<u32>> {
    let mut chunks: BTreeMap<(i32, i32), Vec<u32>> = BTreeMap::new();
    for &k in members {
        let [x, _, z] = set.instances[k as usize].position;
        let cell = ((x / side).floor() as i32, (z / side).floor() as i32);
        chunks.entry(cell).or_default().push(k);
    }
    chunks
}

fn bucket(set: &InstanceSet, kind: u16) -> Buckets {
    let mut members = Vec::new();
    let mut scale = [f32::MAX, 0.0f32];
    for (k, i) in set.instances.iter().enumerate() {
        if i.kind != kind {
            continue;
        }
        members.push(k as u32);
        let s = i.scale().abs().max_element();
        scale = [scale[0].min(s), scale[1].max(s)];
    }
    if members.is_empty() {
        scale = [0.0, 0.0];
    }
    // The widest side whose chunks hold the fill on average: halved from
    // the most while they hold more.
    let mut side = INSTANCE_CHUNK_MOST;
    let chunks = loop {
        let chunks = cells(set, &members, side);
        if side <= INSTANCE_CHUNK || members.len() <= chunks.len() * INSTANCE_CHUNK_FILL {
            break chunks;
        }
        side *= 0.5;
    };
    let density = members.len() as f32 / (chunks.len().max(1) as f32 * side * side);
    let mut parts = Vec::with_capacity(chunks.len());
    for members in chunks.into_values() {
        halve(set, members, &mut parts);
    }
    pack_lists(&mut parts);
    Buckets {
        count: members.len(),
        density,
        scale,
        chunks: parts,
    }
}

/// Spheres about those of `copies`, one for each [`CLUMP`] of ground any
/// stands over.
fn clumps(copies: &[Vec4]) -> Bounds {
    let mut boxes: BTreeMap<(i32, i32), (Vec3, Vec3, f32)> = BTreeMap::new();
    for c in copies {
        let p = c.truncate();
        let cell = [p.x, p.z].map(|v| (v / CLUMP).floor() as i32);
        let (lo, hi, r) = boxes.entry(cell.into()).or_insert((p, p, c.w));
        (*lo, *hi, *r) = (lo.min(p), hi.max(p), r.max(c.w));
    }
    (boxes.into_values())
        .map(|(lo, hi, r)| ((lo + hi) * 0.5).extend((hi - lo).length() * 0.5 + r))
        .collect()
}

impl Buckets {
    /// How far its copies of a mesh of radius `mesh_r` are drawn, in metres:
    /// to where the largest shrinks to the budget's least size on screen,
    /// held under the budget's most copies only where the set has more.
    fn reach(&self, budget: &VegetationBudget, mesh_r: f32, focal: f32) -> f32 {
        let density = if self.count > budget.max_copies as usize {
            self.density
        } else {
            0.0
        };
        budget.reach(mesh_r * self.scale[1], focal, density)
    }
}

impl ScatterRenderer {
    /// The chunks of `inst`'s copies within their reach of `camera`, built
    /// where they are not yet: their keys, the rules they are drawn by (the
    /// set's scale range, no density map), where they are drawn about, the
    /// frame they are placed in and the reach, in metres.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn instance_chunks(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        si: usize,
        set: &Arc<InstanceSet>,
        inst: ScatterInstances,
        mut s: TerrainScatter,
        mesh: usize,
        writer: Option<usize>,
        mesh_r: f32,
        (low, high): (Vec3, Vec3),
        camera: Vec3,
        budget: &VegetationBudget,
        focal: f32,
    ) -> (Vec<ChunkKey>, TerrainScatter, Vec3, Mat4, f32) {
        let origin = Vec3::from_array(set.origin.map(|o| o as f32));
        let model = inst.transform * Mat4::from_translation(origin);
        let at = model.w_axis.truncate();
        let mut turned = model;
        turned.w_axis = glam::Vec4::W;
        let local = model.inverse().transform_point3(camera);
        let eye = Vec2::new(local.x, local.z);
        let ptr = Arc::as_ptr(set) as usize;
        let buckets = self
            .instance_buckets
            .entry((ptr, inst.kind))
            .or_insert_with(|| (set.clone(), Arc::new(bucket(set, inst.kind))))
            .1
            .clone();
        let reach_m = buckets.reach(budget, mesh_r, focal);
        let reach = reach_m / horizontal_scale(model).max(1e-6);
        s.scale = buckets.scale;
        s.density_map = None;
        let (shared, _) = SharedKey::reuse(
            &mut self.shared[si],
            ScatterKey {
                data: usize::MAX,
                source: ptr as u64,
                params: vec![u32::from(inst.kind)],
                transform: turned.to_cols_array().map(f32::to_bits),
                layers: Vec::new(),
                mesh,
                writer,
            },
        );
        let stretch = horizontal_scale(model).max(model.y_axis.length());
        let grow = mesh_r * s.scale[1] * stretch;
        let (middle, half) = ((low + high) * 0.5, (high - low).length() * 0.5);
        let mut keys = Vec::new();
        // Cards carry per-slot history. Keep their slots stable when the
        // camera crosses the reach of another cell, as on the CPU fallback.
        for list in lists(
            &buckets.chunks,
            eye,
            reach,
            self.cull.is_some() && writer.is_none(),
        ) {
            // First member and length name a contiguous run of immutable cells.
            let key = ChunkKey {
                scatter: shared.clone(),
                chunk: (list[0].members[0], list.len() as u32),
            };
            if let Some(c) = self.chunks.get_mut(&key) {
                c.used = self.frame;
                keys.push(key);
                continue;
            }
            self.built += 1;
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let count = list.iter().map(|p| p.members.len()).sum();
            let mut transforms = Vec::with_capacity(count);
            let mut copies = Vec::with_capacity(count);
            let mut roots = Vec::with_capacity(if count <= FEW { count } else { 0 });
            for &k in list.iter().flat_map(|p| &p.members) {
                let i = &set.instances[k as usize];
                let m = turned * i.transform();
                let p = m.w_axis.truncate();
                lo = lo.min(p);
                hi = hi.max(p);
                let r = half * i.scale().abs().max_element() * stretch;
                copies.push(m.transform_point3(middle).extend(r));
                transforms.push(crate::instances::gpu_transform(&m));
                if count <= FEW {
                    roots.push(p);
                }
            }
            let contents: &[u8] = bytemuck::cast_slice(&transforms);
            let (buffer, slot) = match &mut self.cull {
                Some(cull) => {
                    let slot = cull.alloc_instances(device, transforms.len() as u32);
                    let buffer = cull.chunks(slot).clone();
                    crate::traffic::write_buffer(queue, &buffer, slot.offset(), contents);
                    (Some(buffer), Some(slot))
                }
                None => {
                    let desc = wgpu::util::BufferInitDescriptor {
                        label: Some("scatter instance chunk"),
                        contents,
                        usage: wgpu::BufferUsages::VERTEX,
                    };
                    (Some(crate::buffer_init(device, queue, &desc)), None)
                }
            };
            self.chunks.insert(
                key.clone(),
                Chunk {
                    buffer,
                    offset: slot.map_or(0, |s| s.offset()),
                    slot,
                    count: transforms.len() as u32,
                    placed: None,
                    center: (lo + hi) * 0.5,
                    radius: (hi - lo).length() * 0.5 + grow,
                    bounds: if count <= FEW {
                        copies.into()
                    } else {
                        clumps(&copies)
                    },
                    root_radius: (hi.x - lo.x).hypot(hi.z - lo.z) * 0.5,
                    roots,
                    used: self.frame,
                    under: Some(Vec::new()),
                    reads: (Vec2::ZERO, Vec2::ZERO),
                    shade: 0,
                    shade_read: 0,
                },
            );
            keys.push(key);
        }
        (keys, s, at, model, reach_m)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use glam::Quat;
    use og_render_data::instances::Instance;

    /// A square of `side` metres with a copy of `kind` every `step`.
    fn grid(side: f32, step: f32, kind: u16) -> Vec<Instance> {
        let n = (side / step) as u32;
        (0..n * n)
            .map(|k| {
                let at = Vec3::new((k % n) as f32 * step, 0.0, (k / n) as f32 * step);
                Instance::new(at, Quat::IDENTITY, Vec3::ONE, kind, 0)
            })
            .collect()
    }

    #[test]
    fn sparse_lists_preserve_the_distance_cut_and_copy_order() {
        let set = InstanceSet::new([0.; 3], grid(1024., 128., 0));
        let cells = bucket(&set, 0).chunks;
        let eye = Vec2::new(256., 128.);
        for reach in [127., 128., 383., 710.] {
            let expected: Vec<_> = cells
                .iter()
                .filter(|p| eye.distance(p.lo) <= reach)
                .flat_map(|p| &p.members)
                .collect();
            for pack in [false, true] {
                let runs: Vec<_> = lists(&cells, eye, reach, pack).collect();
                if pack && reach >= 128. {
                    assert!(runs.len() < expected.len());
                }
                let actual: Vec<_> = runs
                    .into_iter()
                    .flatten()
                    .filter(|p| !pack || eye.distance(p.lo) <= reach)
                    .flat_map(|p| &p.members)
                    .collect();
                assert_eq!(actual, expected);
            }
        }
    }

    #[test]
    fn crossing_a_cells_reach_keeps_its_neighbours_list() {
        let set = InstanceSet::new([0.; 3], grid(1024., 128., 0));
        let cells = bucket(&set, 0).chunks;
        let members = |z, pack| {
            lists(&cells, Vec2::new(0., z), 128., pack)
                .find(|list| list.iter().any(|p| p.lo == Vec2::new(0., 128.)))
                .unwrap()
                .iter()
                .flat_map(|p| &p.members)
                .collect::<Vec<_>>()
        };
        assert_eq!(members(127., false).len(), 1);
        assert!(members(127., true).len() > 1);
        assert_eq!(members(127., true), members(129., true));
    }

    /// A lone tree is drawn while it is large enough to see, whatever the
    /// budget's most copies would allow a cover of its component's density;
    /// a set of more than those copies is held to them.
    #[test]
    fn a_sets_reach_follows_its_own_copies() {
        let budget = VegetationBudget::of(crate::QualityPreset::High);
        let (radius, focal) = (7.0, 1400.0);
        let reach = |instances| {
            let origin = [0.0; 3];
            bucket(&InstanceSet::new(origin, instances), 0).reach(&budget, radius, focal)
        };
        let lone = reach(grid(10.0, 10.0, 0));
        assert!((lone * budget.min_pixels / (2.0 * radius * focal) - 1.0).abs() < 1e-3);
        // Four copies a square metre, 262144 of them.
        let dense = reach(grid(256.0, 0.5, 0));
        let held = std::f32::consts::PI * dense * dense * 4.0;
        assert!(
            (held / budget.max_copies as f32 - 1.0).abs() < 1e-3,
            "{dense}"
        );
    }

    /// Two trees at either end of a sparse chunk: a view of either finds its
    /// clump, one of the open ground between them none.
    #[test]
    fn a_sparse_chunk_is_out_of_a_view_between_its_copies() {
        let trees = [3.0, 120.0].map(|z| Vec4::new(3.0, 5.0, z, 6.0));
        let found = clumps(&trees);
        let lit = |at: Vec3, reach: f32| {
            super::super::in_bounds(&found, Vec3::X * 40.0, 2.0, |c, r| {
                c.distance(at) <= r + reach
            })
        };
        assert!(lit(Vec3::new(43.0, 5.0, 18.0), 7.1));
        assert!(!lit(Vec3::new(43.0, 5.0, 18.0), 6.9));
        assert!(lit(Vec3::new(43.0, 5.0, 105.0), 7.1));
        assert!(!lit(Vec3::new(43.0, 5.0, 60.0), 7.0));
    }

    /// A kind's chunks are sized by how densely it stands: a wood's hold
    /// hundreds of trees each, not the couple of dozen of the least side; a
    /// kind too dense for the least side is parted where it stands, so a
    /// chunk is no wider than its copies need; and every copy stands in one.
    #[test]
    fn chunks_are_sized_by_density() {
        let mut instances = grid(512.0, 6.5, 0);
        instances.extend(grid(512.0, 1.0, 1));
        instances.extend(grid(64.0, 0.25, 2));
        let set = InstanceSet::new([0.0; 3], instances);
        for (kind, copies, least, widest) in [
            (0, 78 * 78, 300, 128.0),
            (1, 512 * 512, 500, 32.0),
            (2, 256 * 256, 500, 8.0),
        ] {
            let parts = bucket(&set, kind).chunks;
            let mut seen: Vec<u32> = parts.iter().flat_map(|c| c.members.clone()).collect();
            assert!(copies / parts.len() > least, "{kind}: {}", parts.len());
            for p in &parts {
                assert!(p.members.len() <= crate::scatter_cull::MAX_CHUNK_COPIES as usize);
                assert!(
                    (p.hi - p.lo).max_element() <= widest,
                    "{kind}: {}",
                    p.hi - p.lo
                );
            }
            seen.sort_unstable();
            seen.dedup();
            assert_eq!(seen.len(), copies);
            assert!(seen.iter().all(|&k| set.instances[k as usize].kind == kind));
        }
    }
}
