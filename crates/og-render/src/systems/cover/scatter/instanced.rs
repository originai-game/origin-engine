//! Copies from a cooked instance set ([`ScatterInstances`]): its instances
//! of one kind, bucketed once into square chunks of the set's frame, each
//! chunk's transforms built on the CPU when it first comes within the
//! distance and drawn as the placed ones.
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

/// A set's instances of one kind by chunk, one workgroup's at most, and
/// the range of the instances' scale.
pub(super) struct Buckets {
    scale: [f32; 2],
    chunks: Vec<Part>,
}

/// One chunk's instances and the box they stand in, along x and z.
struct Part {
    lo: Vec2,
    hi: Vec2,
    members: Vec<u32>,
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
        out.push(Part { lo, hi, members });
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
    let mut parts = Vec::with_capacity(chunks.len());
    for members in chunks.into_values() {
        halve(set, members, &mut parts);
    }
    Buckets {
        scale,
        chunks: parts,
    }
}

impl ScatterRenderer {
    /// The chunks of `inst`'s copies within `reach` of `camera`, built
    /// where they are not yet: their keys, the rules they are drawn by (the
    /// set's scale range, no density map), where they are drawn about and
    /// the frame they are placed in.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn instance_chunks(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        set: &Arc<InstanceSet>,
        inst: ScatterInstances,
        mut s: TerrainScatter,
        mesh: usize,
        writer: Option<usize>,
        mesh_r: f32,
        camera: Vec3,
        reach: f32,
    ) -> (Vec<ChunkKey>, TerrainScatter, Vec3, Mat4) {
        let origin = Vec3::from_array(set.origin.map(|o| o as f32));
        let model = inst.transform * Mat4::from_translation(origin);
        let at = model.w_axis.truncate();
        let mut turned = model;
        turned.w_axis = glam::Vec4::W;
        let local = model.inverse().transform_point3(camera);
        let eye = Vec2::new(local.x, local.z);
        let reach = reach / horizontal_scale(model).max(1e-6);
        let ptr = Arc::as_ptr(set) as usize;
        let buckets = self
            .instance_buckets
            .entry((ptr, inst.kind))
            .or_insert_with(|| (set.clone(), Arc::new(bucket(set, inst.kind))))
            .1
            .clone();
        s.scale = buckets.scale;
        s.density_map = None;
        let shared = SharedKey::new(ScatterKey {
            data: usize::MAX,
            source: ptr as u64,
            params: vec![u32::from(inst.kind)],
            transform: turned.to_cols_array().map(f32::to_bits),
            layers: Vec::new(),
            mesh,
            writer,
        });
        let grow = mesh_r * s.scale[1] * horizontal_scale(model).max(model.y_axis.length());
        let mut keys = Vec::new();
        for Part { lo, hi, members } in &buckets.chunks {
            if (eye.clamp(*lo, *hi) - eye).length() > reach {
                continue;
            }
            // Its first member names each immutable chunk.
            let key = ChunkKey {
                scatter: shared.clone(),
                chunk: (members[0], 0),
            };
            if let Some(c) = self.chunks.get_mut(&key) {
                c.used = self.frame;
                keys.push(key);
                continue;
            }
            self.built += 1;
            let (mut lo, mut hi) = (Vec3::splat(f32::MAX), Vec3::splat(f32::MIN));
            let mut transforms = Vec::with_capacity(members.len());
            for &k in members {
                let m = turned * set.instances[k as usize].transform();
                let p = m.w_axis.truncate();
                lo = lo.min(p);
                hi = hi.max(p);
                transforms.push(crate::instances::gpu_transform(&m));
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
                    root_radius: (hi.x - lo.x).hypot(hi.z - lo.z) * 0.5,
                    used: self.frame,
                    under: Some(Vec::new()),
                    reads: (Vec2::ZERO, Vec2::ZERO),
                },
            );
            keys.push(key);
        }
        (keys, s, at, model)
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

    /// A kind's chunks are sized by how densely it stands: a wood's hold
    /// hundreds of trees each, not the couple of dozen of the least side; a
    /// kind too dense for the least side is parted where it stands, so a
    /// chunk is no wider than its copies need; and every copy stands in one.
    #[test]
    fn chunks_are_sized_by_density() {
        let mut instances = grid(512.0, 6.5, 0);
        instances.extend(grid(512.0, 1.0, 1));
        instances.extend(grid(64.0, 0.25, 2));
        let set = InstanceSet {
            origin: [0.0; 3],
            instances,
        };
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
