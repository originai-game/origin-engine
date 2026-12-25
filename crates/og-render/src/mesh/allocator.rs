//! Slab-based GPU mesh allocator (`MeshAllocator`, `GeometrySlab`, `SlabId`).
//!
//! Packs compatible meshes' 64-byte [`Vertex`], 12-byte position, and 4-byte
//! `u32` index streams into shared growable GPU slabs so:
//! - incremental mesh loads append without copying the entire scene or
//!   re-uploading CPU-rebased index buffers;
//! - bindless `multi_draw_indexed_indirect` draws directly from each slab via
//!   `first_index` and `base_vertex` with zero duplicate index storage;
//! - removed and replaced meshes recycle freed ranges, drop empty slabs, and
//!   compact fragmented slabs (>50% free above threshold);
//! - oversized meshes fall back cleanly to dedicated buffers, and empty /
//!   deferred meshes share immutable zero-initialized placeholders.

use super::gpu::GpuMesh;
use crate::gpu::ranges::{GrowableSlab, Ranges, grown_capacity};
use og_render_data::Vertex;

const VERTEX_STRIDE: u64 = std::mem::size_of::<Vertex>() as u64;
const POS_STRIDE: u64 = std::mem::size_of::<[f32; 3]>() as u64;
const INDEX_STRIDE: u64 = std::mem::size_of::<u32>() as u64;

const _: () = assert!(VERTEX_STRIDE == 64);
const _: () = assert!(POS_STRIDE == 12);
const _: () = assert!(INDEX_STRIDE == 4);

const INITIAL_VERTS: u64 = 4096;
const INITIAL_INDICES: u64 = 16_384;
const MAX_SLAB_BYTES: u64 = 256 * 1024 * 1024;
const MIN_SPLIT_VERTS: u64 = 16;
const MIN_SPLIT_INDICES: u64 = 64;
const COMPACT_ABOVE_VERTS: u64 = 65_536;
const COMPACT_ABOVE_INDICES: u64 = 262_144;

/// Stable handle to a live [`GeometrySlab`] inside [`MeshAllocator`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct SlabId(pub(crate) u32);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct RangeAlloc {
    base: u64,
    len: u64,
    cap: u64,
}

#[derive(Clone, Copy, Debug)]
struct MeshEntry {
    slab: SlabId,
    verts: Option<RangeAlloc>,
    indices: Option<RangeAlloc>,
}

/// One shared GPU slab holding paired `vertices` + `positions` (same vertex
/// indices) and `indices` (`u32`).
pub(crate) struct GeometrySlab {
    pub(crate) vertices: GrowableSlab,
    pub(crate) positions: GrowableSlab,
    pub(crate) indices: GrowableSlab,
    members: Vec<usize>,
}

impl GeometrySlab {
    fn new(
        device: &wgpu::Device,
        supports_storage: bool,
        max_verts: u64,
        max_indices: u64,
    ) -> Self {
        let mut vert_usage = wgpu::BufferUsages::VERTEX;
        if supports_storage {
            vert_usage |= wgpu::BufferUsages::STORAGE;
        }
        Self {
            vertices: GrowableSlab::new(
                device,
                "mesh slab vertices",
                VERTEX_STRIDE,
                INITIAL_VERTS,
                max_verts,
                vert_usage,
            ),
            positions: GrowableSlab::new(
                device,
                "mesh slab positions",
                POS_STRIDE,
                INITIAL_VERTS,
                max_verts,
                wgpu::BufferUsages::VERTEX,
            ),
            indices: GrowableSlab::new(
                device,
                "mesh slab indices",
                INDEX_STRIDE,
                INITIAL_INDICES,
                max_indices,
                wgpu::BufferUsages::INDEX,
            ),
            members: Vec::new(),
        }
    }

    fn bytes(&self) -> u64 {
        self.vertices.bytes() + self.positions.bytes() + self.indices.bytes()
    }

    fn ensure_vertex_capacity(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        needed_verts: u64,
        copy_old_end: u64,
    ) -> bool {
        let grew = self
            .vertices
            .ensure_capacity(device, queue, needed_verts, copy_old_end);
        let pos_grew = self.positions.ensure_capacity(
            device,
            queue,
            self.vertices.capacity_elems,
            copy_old_end,
        );
        grew || pos_grew
    }
}

/// Output of [`MeshAllocator::alloc_full`].
pub(crate) struct FullAlloc {
    pub(crate) slab: Option<SlabId>,
    pub(crate) vertices: wgpu::Buffer,
    pub(crate) positions: wgpu::Buffer,
    pub(crate) indices: wgpu::Buffer,
    pub(crate) pooled: Option<(u64, u64)>,
    pub(crate) pooled_positions: Option<(u64, u64)>,
    pub(crate) pooled_indices: Option<(u64, u64)>,
    pub(crate) full: bool,
    pub(crate) has_positions: bool,
    pub(crate) index_count: u32,
}

/// Slab-based GPU allocator for mesh vertex, position, and index streams.
pub(crate) struct MeshAllocator {
    supports_storage: bool,
    align_verts: u64,
    max_slab_verts: u64,
    max_slab_indices: u64,
    empty_vertices: wgpu::Buffer,
    empty_positions: wgpu::Buffer,
    empty_indices: wgpu::Buffer,
    slabs: Vec<Option<GeometrySlab>>,
    entries: Vec<Option<MeshEntry>>,
    positions_scratch: Vec<[f32; 3]>,
    revision: u64,
}

impl MeshAllocator {
    pub(crate) fn new(device: &wgpu::Device) -> Self {
        let limits = device.limits();
        let supports_storage = limits.max_storage_buffers_per_shader_stage > 0;
        let align_verts = (u64::from(limits.min_storage_buffer_offset_alignment)
            .max(VERTEX_STRIDE)
            / VERTEX_STRIDE)
            .max(1);
        let max_vert_bytes = if supports_storage {
            limits
                .max_storage_buffer_binding_size
                .min(limits.max_buffer_size)
        } else {
            limits.max_buffer_size
        }
        .min(MAX_SLAB_BYTES);
        let max_slab_verts =
            ((max_vert_bytes / VERTEX_STRIDE) / align_verts * align_verts).min(i32::MAX as u64);
        let max_slab_indices =
            (limits.max_buffer_size.min(MAX_SLAB_BYTES) / INDEX_STRIDE).min(u64::from(u32::MAX));

        let mut vert_usage = wgpu::BufferUsages::VERTEX
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC;
        if supports_storage {
            vert_usage |= wgpu::BufferUsages::STORAGE;
        }
        let empty_vertices = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("empty vertices"),
                size: VERTEX_STRIDE,
                usage: vert_usage,
                mapped_at_creation: false,
            },
        );
        let empty_positions = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("empty positions"),
                size: 16,
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        );
        let empty_indices = crate::traffic::create_buffer(
            device,
            &wgpu::BufferDescriptor {
                label: Some("empty indices"),
                size: 16,
                usage: wgpu::BufferUsages::INDEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
                mapped_at_creation: false,
            },
        );

        Self {
            supports_storage,
            align_verts,
            max_slab_verts,
            max_slab_indices,
            empty_vertices,
            empty_positions,
            empty_indices,
            slabs: Vec::new(),
            entries: Vec::new(),
            positions_scratch: Vec::new(),
            revision: 0,
        }
    }

    pub(crate) fn revision(&self) -> u64 {
        self.revision
    }

    /// Returns a placeholder [`GpuMesh`] backed by shared zero buffers (0 allocations).
    pub(crate) fn empty_mesh(&self, revision: u64) -> GpuMesh {
        GpuMesh {
            vertices: self.empty_vertices.clone(),
            positions: self.empty_positions.clone(),
            pooled_positions: None,
            pooled: None,
            pooled_indices: None,
            slab: None,
            full: false,
            has_positions: false,
            compact: None,
            indices: self.empty_indices.clone(),
            index_count: 0,
            revision,
            bounds: None,
            foliage: None,
            simulated: false,
        }
    }

    pub(crate) fn empty_vertices(&self) -> wgpu::Buffer {
        self.empty_vertices.clone()
    }

    pub(crate) fn empty_positions(&self) -> wgpu::Buffer {
        self.empty_positions.clone()
    }

    pub(crate) fn slab(&self, id: SlabId) -> &GeometrySlab {
        self.slabs[id.0 as usize].as_ref().expect("live slab")
    }

    pub(crate) fn has_slabs(&self) -> bool {
        self.slabs.iter().any(Option::is_some)
    }

    /// Total GPU bytes held by the allocator (placeholders + all live slabs).
    pub(crate) fn bytes(&self) -> u64 {
        self.empty_vertices.size()
            + self.empty_positions.size()
            + self.empty_indices.size()
            + self
                .slabs
                .iter()
                .flatten()
                .map(GeometrySlab::bytes)
                .sum::<u64>()
    }

    fn ensure_entry_slot(&mut self, mesh_idx: usize) {
        if self.entries.len() <= mesh_idx {
            self.entries.resize(mesh_idx + 1, None);
        }
    }

    fn refresh_slab_members(
        slab: &GeometrySlab,
        entries: &[Option<MeshEntry>],
        meshes: &mut [GpuMesh],
        skip: Option<usize>,
    ) {
        for &m in &slab.members {
            if skip == Some(m) || m >= meshes.len() {
                continue;
            }
            let Some(entry) = entries.get(m).and_then(|e| *e) else {
                continue;
            };
            let gpu = &mut meshes[m];
            if entry.verts.is_some() {
                gpu.vertices = slab.vertices.buffer.clone();
                gpu.positions = slab.positions.buffer.clone();
            }
            if entry.indices.is_some() {
                gpu.indices = slab.indices.buffer.clone();
            }
        }
    }

    fn find_or_create_slab(&mut self, device: &wgpu::Device) -> SlabId {
        if let Some(slot) = self.slabs.iter().position(Option::is_none) {
            self.slabs[slot] = Some(GeometrySlab::new(
                device,
                self.supports_storage,
                self.max_slab_verts,
                self.max_slab_indices,
            ));
            SlabId(slot as u32)
        } else {
            let id = SlabId(self.slabs.len() as u32);
            self.slabs.push(Some(GeometrySlab::new(
                device,
                self.supports_storage,
                self.max_slab_verts,
                self.max_slab_indices,
            )));
            id
        }
    }

    fn fill_positions_scratch(&mut self, verts: &[Vertex]) {
        self.positions_scratch.clear();
        self.positions_scratch
            .extend(verts.iter().map(|v| v.position));
    }

    fn upload_dedicated_vertices(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        verts: &[Vertex],
    ) -> wgpu::Buffer {
        let mut usage = wgpu::BufferUsages::VERTEX
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC;
        if self.supports_storage {
            usage |= wgpu::BufferUsages::STORAGE;
        }
        crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("vertices"),
                contents: if verts.is_empty() {
                    &[0u8; 16]
                } else {
                    bytemuck::cast_slice(verts)
                },
                usage,
            },
        )
    }

    fn upload_dedicated_positions(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        verts: &[Vertex],
    ) -> wgpu::Buffer {
        self.fill_positions_scratch(verts);
        crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("positions"),
                contents: if self.positions_scratch.is_empty() {
                    &[0u8; 16]
                } else {
                    bytemuck::cast_slice(&self.positions_scratch)
                },
                usage: wgpu::BufferUsages::VERTEX
                    | wgpu::BufferUsages::COPY_DST
                    | wgpu::BufferUsages::COPY_SRC,
            },
        )
    }

    fn upload_dedicated_indices(
        &self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        indices: &[u32],
    ) -> wgpu::Buffer {
        crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("indices"),
                contents: if indices.is_empty() {
                    &[0u8; 16]
                } else {
                    bytemuck::cast_slice(indices)
                },
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            },
        )
    }

    /// Pre-grows an existing slab (or creates one if none exists) so a batch of
    /// incoming meshes triggers at most one geometric copy.
    pub(crate) fn reserve(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        meshes: &mut [GpuMesh],
        extra_verts: u64,
        extra_indices: u64,
    ) {
        if extra_verts == 0 && extra_indices == 0 {
            return;
        }
        // Account for per-mesh alignment slack conservatively only if within slab cap.
        if extra_verts > self.max_slab_verts || extra_indices > self.max_slab_indices {
            return;
        }
        let target_idx = self.slabs.iter().position(|s| {
            s.as_ref().is_some_and(|slab| {
                slab.vertices.ranges.end.saturating_add(extra_verts) <= self.max_slab_verts
                    && slab.indices.ranges.end.saturating_add(extra_indices)
                        <= self.max_slab_indices
            })
        });
        let slot = match target_idx {
            Some(slot) => slot,
            None if !self.has_slabs() => self.find_or_create_slab(device).0 as usize,
            // The batch can split across existing slabs or reuse their holes.
            None => return,
        };
        let slab = self.slabs[slot].as_mut().expect("selected slab");
        let old_v = slab.vertices.ranges.end;
        let old_i = slab.indices.ranges.end;
        let mut grew = false;
        if extra_verts > 0 {
            grew |= slab.ensure_vertex_capacity(device, queue, old_v + extra_verts, old_v);
        }
        if extra_indices > 0 {
            grew |= slab
                .indices
                .ensure_capacity(device, queue, old_i + extra_indices, old_i);
        }
        if grew {
            Self::refresh_slab_members(slab, &self.entries, meshes, None);
        }
    }

    /// Allocates vertices, positions, and indices for a full standard mesh.
    pub(crate) fn alloc_full(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        meshes: &mut [GpuMesh],
        mesh_idx: usize,
        verts: &[Vertex],
        indices: &[u32],
    ) -> FullAlloc {
        if verts.is_empty() {
            return FullAlloc {
                slab: None,
                vertices: self.empty_vertices.clone(),
                positions: self.empty_positions.clone(),
                indices: self.empty_indices.clone(),
                pooled: None,
                pooled_positions: None,
                pooled_indices: None,
                full: false,
                has_positions: false,
                index_count: 0,
            };
        }
        if indices.is_empty() {
            // Vertices exist but nothing is indexed (index_count = 0): keep dedicated
            // vertices so any vertex-reading path still has valid data if ever queried.
            let vertices = self.upload_dedicated_vertices(device, queue, verts);
            let positions = self.upload_dedicated_positions(device, queue, verts);
            return FullAlloc {
                slab: None,
                vertices,
                positions,
                indices: self.empty_indices.clone(),
                pooled: None,
                pooled_positions: None,
                pooled_indices: None,
                full: true,
                has_positions: true,
                index_count: 0,
            };
        }
        let v_len = verts.len() as u64;
        let i_len = indices.len() as u64;
        if v_len > self.max_slab_verts || i_len > self.max_slab_indices {
            let vertices = self.upload_dedicated_vertices(device, queue, verts);
            let positions = self.upload_dedicated_positions(device, queue, verts);
            let index_buf = self.upload_dedicated_indices(device, queue, indices);
            return FullAlloc {
                slab: None,
                vertices,
                positions,
                indices: index_buf,
                pooled: None,
                pooled_positions: None,
                pooled_indices: None,
                full: true,
                has_positions: true,
                index_count: indices.len() as u32,
            };
        }

        let mut chosen = None;
        for (slot, slab_opt) in self.slabs.iter_mut().enumerate() {
            let Some(slab) = slab_opt else { continue };
            let old_v_end = slab.vertices.ranges.end;
            let old_i_end = slab.indices.ranges.end;
            let Some((v_base, v_cap)) = slab.vertices.ranges.try_alloc_aligned(
                v_len,
                self.align_verts,
                MIN_SPLIT_VERTS,
                self.max_slab_verts,
            ) else {
                continue;
            };
            if let Some((i_base, i_cap)) = slab.indices.ranges.try_alloc_aligned(
                i_len,
                1,
                MIN_SPLIT_INDICES,
                self.max_slab_indices,
            ) {
                chosen = Some((
                    SlabId(slot as u32),
                    v_base,
                    v_cap,
                    i_base,
                    i_cap,
                    old_v_end,
                    old_i_end,
                ));
                break;
            }
            slab.vertices.ranges.release(v_base, v_cap);
        }

        let (slab_id, v_base, v_cap, i_base, i_cap, old_v_end, old_i_end) = match chosen {
            Some(c) => c,
            None => {
                let id = self.find_or_create_slab(device);
                let slab = self.slabs[id.0 as usize].as_mut().expect("just created");
                let old_v_end = slab.vertices.ranges.end;
                let old_i_end = slab.indices.ranges.end;
                let (v_base, v_cap) = slab
                    .vertices
                    .ranges
                    .try_alloc_aligned(
                        v_len,
                        self.align_verts,
                        MIN_SPLIT_VERTS,
                        self.max_slab_verts,
                    )
                    .expect("fits fresh slab");
                let (i_base, i_cap) = slab
                    .indices
                    .ranges
                    .try_alloc_aligned(i_len, 1, MIN_SPLIT_INDICES, self.max_slab_indices)
                    .expect("fits fresh slab");
                (id, v_base, v_cap, i_base, i_cap, old_v_end, old_i_end)
            }
        };

        self.ensure_entry_slot(mesh_idx);
        self.fill_positions_scratch(verts);
        let slab = self.slabs[slab_id.0 as usize].as_mut().expect("live slab");
        let v_need = slab.vertices.ranges.end;
        let i_need = slab.indices.ranges.end;
        let mut grew = slab.ensure_vertex_capacity(device, queue, v_need, old_v_end);
        grew |= slab
            .indices
            .ensure_capacity(device, queue, i_need, old_i_end);
        if grew {
            Self::refresh_slab_members(slab, &self.entries, meshes, Some(mesh_idx));
        }

        slab.vertices
            .write_bytes(queue, v_base, bytemuck::cast_slice(verts));
        slab.positions
            .write_bytes(queue, v_base, bytemuck::cast_slice(&self.positions_scratch));
        slab.indices
            .write_bytes(queue, i_base, bytemuck::cast_slice(indices));

        let vertices = slab.vertices.buffer.clone();
        let positions = slab.positions.buffer.clone();
        let index_buf = slab.indices.buffer.clone();
        slab.members.push(mesh_idx);
        self.revision = self.revision.wrapping_add(1);
        self.entries[mesh_idx] = Some(MeshEntry {
            slab: slab_id,
            verts: Some(RangeAlloc {
                base: v_base,
                len: v_len,
                cap: v_cap,
            }),
            indices: Some(RangeAlloc {
                base: i_base,
                len: i_len,
                cap: i_cap,
            }),
        });
        self.revision = self.revision.wrapping_add(1);

        FullAlloc {
            slab: Some(slab_id),
            vertices,
            positions,
            indices: index_buf,
            pooled: Some((v_base * VERTEX_STRIDE, v_len * VERTEX_STRIDE)),
            pooled_positions: Some((v_base * POS_STRIDE, v_len * POS_STRIDE)),
            pooled_indices: Some((i_base * INDEX_STRIDE, i_len * INDEX_STRIDE)),
            full: true,
            has_positions: true,
            index_count: indices.len() as u32,
        }
    }

    /// Allocates indices only (for compact or meshlet-pooled meshes).
    pub(crate) fn alloc_indices_only(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        meshes: &mut [GpuMesh],
        mesh_idx: usize,
        indices: &[u32],
    ) -> (wgpu::Buffer, Option<(u64, u64)>) {
        if indices.is_empty() {
            return (self.empty_indices.clone(), None);
        }
        let i_len = indices.len() as u64;
        if i_len > self.max_slab_indices {
            return (self.upload_dedicated_indices(device, queue, indices), None);
        }
        let mut chosen = None;
        for (slot, slab_opt) in self.slabs.iter_mut().enumerate() {
            let Some(slab) = slab_opt else { continue };
            let old_i_end = slab.indices.ranges.end;
            if let Some((i_base, i_cap)) = slab.indices.ranges.try_alloc_aligned(
                i_len,
                1,
                MIN_SPLIT_INDICES,
                self.max_slab_indices,
            ) {
                chosen = Some((SlabId(slot as u32), i_base, i_cap, old_i_end));
                break;
            }
        }
        let (slab_id, i_base, i_cap, old_i_end) = match chosen {
            Some(c) => c,
            None => {
                let id = self.find_or_create_slab(device);
                let slab = self.slabs[id.0 as usize].as_mut().expect("just created");
                let old_i_end = slab.indices.ranges.end;
                let (i_base, i_cap) = slab
                    .indices
                    .ranges
                    .try_alloc_aligned(i_len, 1, MIN_SPLIT_INDICES, self.max_slab_indices)
                    .expect("fits fresh slab");
                (id, i_base, i_cap, old_i_end)
            }
        };

        self.ensure_entry_slot(mesh_idx);
        let slab = self.slabs[slab_id.0 as usize].as_mut().expect("live slab");
        let i_need = slab.indices.ranges.end;
        if slab
            .indices
            .ensure_capacity(device, queue, i_need, old_i_end)
        {
            Self::refresh_slab_members(slab, &self.entries, meshes, Some(mesh_idx));
        }
        slab.indices
            .write_bytes(queue, i_base, bytemuck::cast_slice(indices));
        let index_buf = slab.indices.buffer.clone();
        slab.members.push(mesh_idx);
        self.revision = self.revision.wrapping_add(1);
        self.entries[mesh_idx] = Some(MeshEntry {
            slab: slab_id,
            verts: None,
            indices: Some(RangeAlloc {
                base: i_base,
                len: i_len,
                cap: i_cap,
            }),
        });
        (
            index_buf,
            Some((i_base * INDEX_STRIDE, i_len * INDEX_STRIDE)),
        )
    }

    /// Uploads full vertices and positions for an existing mesh (e.g., compact
    /// promotion in `ensure_full` or restoring vertices after leaving meshlets).
    /// Tries to co-locate vertices into the slab that already holds its indices.
    pub(crate) fn alloc_vertices_for_existing(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        meshes: &mut [GpuMesh],
        mesh_idx: usize,
        verts: &[Vertex],
    ) {
        if mesh_idx >= meshes.len() {
            return;
        }
        if verts.is_empty() {
            let gpu = &mut meshes[mesh_idx];
            gpu.vertices = self.empty_vertices.clone();
            gpu.positions = self.empty_positions.clone();
            gpu.pooled = None;
            gpu.pooled_positions = None;
            gpu.slab = None;
            gpu.full = false;
            gpu.has_positions = false;
            return;
        }
        let v_len = verts.len() as u64;
        self.ensure_entry_slot(mesh_idx);
        if v_len <= self.max_slab_verts
            && let Some(entry) = self.entries[mesh_idx]
            && entry.verts.is_none()
        {
            let slab_id = entry.slab;
            if let Some(slab) = self.slabs[slab_id.0 as usize].as_mut() {
                let old_v_end = slab.vertices.ranges.end;
                if let Some((v_base, v_cap)) = slab.vertices.ranges.try_alloc_aligned(
                    v_len,
                    self.align_verts,
                    MIN_SPLIT_VERTS,
                    self.max_slab_verts,
                ) {
                    self.fill_positions_scratch(verts);
                    let slab = self.slabs[slab_id.0 as usize].as_mut().expect("live slab");
                    let v_need = slab.vertices.ranges.end;
                    if slab.ensure_vertex_capacity(device, queue, v_need, old_v_end) {
                        Self::refresh_slab_members(slab, &self.entries, meshes, Some(mesh_idx));
                    }
                    slab.vertices
                        .write_bytes(queue, v_base, bytemuck::cast_slice(verts));
                    slab.positions.write_bytes(
                        queue,
                        v_base,
                        bytemuck::cast_slice(&self.positions_scratch),
                    );
                    let vertices = slab.vertices.buffer.clone();
                    let positions = slab.positions.buffer.clone();
                    self.entries[mesh_idx].as_mut().expect("present").verts = Some(RangeAlloc {
                        base: v_base,
                        len: v_len,
                        cap: v_cap,
                    });
                    let gpu = &mut meshes[mesh_idx];
                    gpu.vertices = vertices;
                    gpu.positions = positions;
                    gpu.pooled = Some((v_base * VERTEX_STRIDE, v_len * VERTEX_STRIDE));
                    gpu.pooled_positions = Some((v_base * POS_STRIDE, v_len * POS_STRIDE));
                    gpu.slab = entry.indices.map(|_| slab_id);
                    gpu.full = true;
                    gpu.has_positions = true;
                    self.revision = self.revision.wrapping_add(1);
                    return;
                }
            }
        }
        // Fallback: dedicated vertex + position buffers (keeps existing index allocation).
        let vertices = self.upload_dedicated_vertices(device, queue, verts);
        let positions = self.upload_dedicated_positions(device, queue, verts);
        let gpu = &mut meshes[mesh_idx];
        gpu.vertices = vertices;
        gpu.positions = positions;
        gpu.pooled = None;
        gpu.pooled_positions = None;
        gpu.slab = None;
        gpu.full = true;
        gpu.has_positions = true;
    }

    /// Attempts an in-place update inside the mesh's existing slab allocation.
    /// Rejects updates that exceed capacity or shrink below half capacity (so
    /// replacing a large mesh with a tiny proxy frees the large range).
    pub(crate) fn try_update_in_place(
        &mut self,
        queue: &wgpu::Queue,
        mesh_idx: usize,
        gpu: &mut GpuMesh,
        verts: &[Vertex],
        indices: &[u32],
    ) -> bool {
        if verts.is_empty() || indices.is_empty() {
            return false;
        }
        let Some(entry) = self.entries.get(mesh_idx).and_then(|e| *e) else {
            return false;
        };
        let (Some(va), Some(ia)) = (entry.verts, entry.indices) else {
            return false;
        };
        let v_len = verts.len() as u64;
        let i_len = indices.len() as u64;
        if !fits_in_place(v_len, va.cap) || !fits_in_place(i_len, ia.cap) {
            return false;
        }
        self.fill_positions_scratch(verts);
        let slab = self.slabs[entry.slab.0 as usize]
            .as_ref()
            .expect("live slab");
        slab.vertices
            .write_bytes(queue, va.base, bytemuck::cast_slice(verts));
        slab.positions.write_bytes(
            queue,
            va.base,
            bytemuck::cast_slice(&self.positions_scratch),
        );
        slab.indices
            .write_bytes(queue, ia.base, bytemuck::cast_slice(indices));

        let slot = self.entries[mesh_idx].as_mut().expect("checked");
        slot.verts = Some(RangeAlloc { len: v_len, ..va });
        slot.indices = Some(RangeAlloc { len: i_len, ..ia });
        gpu.pooled = Some((va.base * VERTEX_STRIDE, v_len * VERTEX_STRIDE));
        gpu.pooled_positions = Some((va.base * POS_STRIDE, v_len * POS_STRIDE));
        gpu.pooled_indices = Some((ia.base * INDEX_STRIDE, i_len * INDEX_STRIDE));
        gpu.index_count = indices.len() as u32;
        true
    }

    /// Releases all slab ranges owned by `mesh_idx`, dropping the slab if empty.
    /// Returns `true` if any slab range was freed.
    pub(crate) fn free(&mut self, mesh_idx: usize) -> bool {
        let Some(entry) = self.entries.get_mut(mesh_idx).and_then(Option::take) else {
            return false;
        };
        let slot = entry.slab.0 as usize;
        let Some(slab) = self.slabs[slot].as_mut() else {
            return false;
        };
        if let Some(va) = entry.verts {
            slab.vertices.ranges.release(va.base, va.cap);
        }
        if let Some(ia) = entry.indices {
            slab.indices.ranges.release(ia.base, ia.cap);
        }
        if let Some(pos) = slab.members.iter().position(|&m| m == mesh_idx) {
            slab.members.swap_remove(pos);
        }
        if slab.members.is_empty() {
            self.slabs[slot] = None;
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Releases only the vertex/position slab range of `mesh_idx` (e.g., when
    /// meshlet pooling takes ownership of its vertices), keeping its index range.
    pub(crate) fn free_vertices(&mut self, mesh_idx: usize) -> bool {
        let Some(entry) = self.entries.get_mut(mesh_idx).and_then(Option::as_mut) else {
            return false;
        };
        let Some(va) = entry.verts.take() else {
            return false;
        };
        let slab_id = entry.slab;
        let drop_entry = entry.indices.is_none();
        if drop_entry {
            self.entries[mesh_idx] = None;
        }
        let slot = slab_id.0 as usize;
        if let Some(slab) = self.slabs[slot].as_mut() {
            slab.vertices.ranges.release(va.base, va.cap);
            if drop_entry {
                if let Some(pos) = slab.members.iter().position(|&m| m == mesh_idx) {
                    slab.members.swap_remove(pos);
                }
                if slab.members.is_empty() {
                    self.slabs[slot] = None;
                }
            }
        }
        self.revision = self.revision.wrapping_add(1);
        true
    }

    /// Compacts any live slab whose free gap exceeds 50% of its high-water mark
    /// above the compaction threshold. Returns the relocated mesh indices.
    pub(crate) fn compact_if_fragmented(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        meshes: &mut [GpuMesh],
    ) -> Vec<usize> {
        let mut relocated = Vec::new();
        for slot in 0..self.slabs.len() {
            let Some(slab) = self.slabs[slot].as_mut() else {
                continue;
            };
            let frag_v = should_compact(
                slab.vertices.ranges.end,
                slab.vertices.ranges.free_total(),
                COMPACT_ABOVE_VERTS,
            );
            let frag_i = should_compact(
                slab.indices.ranges.end,
                slab.indices.ranges.free_total(),
                COMPACT_ABOVE_INDICES,
            );
            if !frag_v && !frag_i {
                continue;
            }
            let mut new_v_ranges = Ranges::default();
            let mut new_i_ranges = Ranges::default();
            let mut v_moves: Vec<(usize, u64, u64, u64)> = Vec::new();
            let mut i_moves: Vec<(usize, u64, u64, u64)> = Vec::new();
            for &m in &slab.members {
                let Some(entry) = self.entries[m] else {
                    continue;
                };
                if frag_v && let Some(va) = entry.verts {
                    let (new_base, new_cap) = new_v_ranges
                        .try_alloc_aligned(
                            va.len,
                            self.align_verts,
                            MIN_SPLIT_VERTS,
                            self.max_slab_verts,
                        )
                        .expect("compacted vertices fit");
                    v_moves.push((m, va.base, new_base, va.len));
                    self.entries[m].as_mut().unwrap().verts = Some(RangeAlloc {
                        base: new_base,
                        len: va.len,
                        cap: new_cap,
                    });
                }
                if frag_i && let Some(ia) = entry.indices {
                    let (new_base, new_cap) = new_i_ranges
                        .try_alloc_aligned(ia.len, 1, MIN_SPLIT_INDICES, self.max_slab_indices)
                        .expect("compacted indices fit");
                    i_moves.push((m, ia.base, new_base, ia.len));
                    self.entries[m].as_mut().unwrap().indices = Some(RangeAlloc {
                        base: new_base,
                        len: ia.len,
                        cap: new_cap,
                    });
                }
            }
            let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mesh slab compact"),
            });
            let mut outgrown = Vec::new();
            if frag_v {
                let new_cap = if new_v_ranges.is_empty() {
                    0
                } else {
                    grown_capacity(new_v_ranges.end, 0, INITIAL_VERTS, self.max_slab_verts)
                };
                let new_vb = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some(slab.vertices.label),
                        size: (new_cap * VERTEX_STRIDE).max(16),
                        usage: slab.vertices.usage,
                        mapped_at_creation: false,
                    },
                );
                let new_pb = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some(slab.positions.label),
                        size: (new_cap * POS_STRIDE).max(16),
                        usage: slab.positions.usage,
                        mapped_at_creation: false,
                    },
                );
                for &(m, old_base, new_base, len) in &v_moves {
                    encoder.copy_buffer_to_buffer(
                        &slab.vertices.buffer,
                        old_base * VERTEX_STRIDE,
                        &new_vb,
                        new_base * VERTEX_STRIDE,
                        len * VERTEX_STRIDE,
                    );
                    encoder.copy_buffer_to_buffer(
                        &slab.positions.buffer,
                        old_base * POS_STRIDE,
                        &new_pb,
                        new_base * POS_STRIDE,
                        len * POS_STRIDE,
                    );
                    if m < meshes.len() {
                        meshes[m].vertices = new_vb.clone();
                        meshes[m].positions = new_pb.clone();
                        meshes[m].pooled = Some((new_base * VERTEX_STRIDE, len * VERTEX_STRIDE));
                        meshes[m].pooled_positions =
                            Some((new_base * POS_STRIDE, len * POS_STRIDE));
                    }
                    relocated.push(m);
                }
                slab.vertices.ranges = new_v_ranges;
                outgrown.push(slab.vertices.replace_buffer(new_vb, new_cap));
                outgrown.push(slab.positions.replace_buffer(new_pb, new_cap));
            }
            if frag_i {
                let new_cap = if new_i_ranges.is_empty() {
                    0
                } else {
                    grown_capacity(new_i_ranges.end, 0, INITIAL_INDICES, self.max_slab_indices)
                };
                let new_ib = crate::traffic::create_buffer(
                    device,
                    &wgpu::BufferDescriptor {
                        label: Some(slab.indices.label),
                        size: (new_cap * INDEX_STRIDE).max(16),
                        usage: slab.indices.usage,
                        mapped_at_creation: false,
                    },
                );
                for &(m, old_base, new_base, len) in &i_moves {
                    encoder.copy_buffer_to_buffer(
                        &slab.indices.buffer,
                        old_base * INDEX_STRIDE,
                        &new_ib,
                        new_base * INDEX_STRIDE,
                        len * INDEX_STRIDE,
                    );
                    if m < meshes.len() {
                        meshes[m].indices = new_ib.clone();
                        meshes[m].pooled_indices =
                            Some((new_base * INDEX_STRIDE, len * INDEX_STRIDE));
                    }
                    relocated.push(m);
                }
                slab.indices.ranges = new_i_ranges;
                outgrown.push(slab.indices.replace_buffer(new_ib, new_cap));
            }
            queue.submit([encoder.finish()]);
            for buffer in outgrown {
                buffer.destroy();
            }
        }
        relocated.sort_unstable();
        relocated.dedup();
        if !relocated.is_empty() {
            self.revision = self.revision.wrapping_add(1);
        }
        relocated
    }
}

/// Pure threshold helper: whether an updated mesh fits its existing slot
/// without over-pinning more than 2x the needed capacity.
fn fits_in_place(new_len: u64, cap: u64) -> bool {
    new_len > 0 && new_len <= cap && new_len.saturating_mul(2) >= cap
}

/// Pure fragmentation heuristic: compact when free gaps exceed half of `end`
/// above `threshold`.
fn should_compact(end: u64, free_total: u64, threshold: u64) -> bool {
    end > threshold && free_total.saturating_mul(2) > end
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Pure-Rust mirror of `MeshAllocator`'s multi-slab placement, freeing,
    /// empty-slab drop, and compaction rules (exercisable without a GPU).
    struct LayoutSim {
        align_verts: u64,
        max_verts: u64,
        max_indices: u64,
        slabs: Vec<Option<(Ranges, Ranges, Vec<usize>)>>,
        entries: Vec<Option<MeshEntry>>,
    }

    impl LayoutSim {
        fn new(align_verts: u64, max_verts: u64, max_indices: u64) -> Self {
            Self {
                align_verts,
                max_verts,
                max_indices,
                slabs: Vec::new(),
                entries: Vec::new(),
            }
        }

        fn alloc(&mut self, mesh: usize, verts: u64, indices: u64) -> Option<SlabId> {
            if verts > self.max_verts || indices > self.max_indices {
                return None; // dedicated fallback
            }
            if self.entries.len() <= mesh {
                self.entries.resize(mesh + 1, None);
            }
            for (slot, s) in self.slabs.iter_mut().enumerate() {
                let Some((vr, ir, members)) = s else { continue };
                let Some((vb, vc)) =
                    vr.try_alloc_aligned(verts, self.align_verts, MIN_SPLIT_VERTS, self.max_verts)
                else {
                    continue;
                };
                if let Some((ib, ic)) =
                    ir.try_alloc_aligned(indices, 1, MIN_SPLIT_INDICES, self.max_indices)
                {
                    members.push(mesh);
                    let id = SlabId(slot as u32);
                    self.entries[mesh] = Some(MeshEntry {
                        slab: id,
                        verts: Some(RangeAlloc {
                            base: vb,
                            len: verts,
                            cap: vc,
                        }),
                        indices: Some(RangeAlloc {
                            base: ib,
                            len: indices,
                            cap: ic,
                        }),
                    });
                    return Some(id);
                }
                vr.release(vb, vc);
            }
            let slot = self
                .slabs
                .iter()
                .position(Option::is_none)
                .unwrap_or_else(|| {
                    self.slabs.push(None);
                    self.slabs.len() - 1
                });
            let mut vr = Ranges::default();
            let mut ir = Ranges::default();
            let (vb, vc) = vr
                .try_alloc_aligned(verts, self.align_verts, MIN_SPLIT_VERTS, self.max_verts)
                .unwrap();
            let (ib, ic) = ir
                .try_alloc_aligned(indices, 1, MIN_SPLIT_INDICES, self.max_indices)
                .unwrap();
            let id = SlabId(slot as u32);
            self.slabs[slot] = Some((vr, ir, vec![mesh]));
            self.entries[mesh] = Some(MeshEntry {
                slab: id,
                verts: Some(RangeAlloc {
                    base: vb,
                    len: verts,
                    cap: vc,
                }),
                indices: Some(RangeAlloc {
                    base: ib,
                    len: indices,
                    cap: ic,
                }),
            });
            Some(id)
        }

        fn free(&mut self, mesh: usize) {
            let Some(e) = self.entries.get_mut(mesh).and_then(Option::take) else {
                return;
            };
            let slot = e.slab.0 as usize;
            if let Some((vr, ir, members)) = self.slabs[slot].as_mut() {
                if let Some(va) = e.verts {
                    vr.release(va.base, va.cap);
                }
                if let Some(ia) = e.indices {
                    ir.release(ia.base, ia.cap);
                }
                if let Some(pos) = members.iter().position(|&m| m == mesh) {
                    members.swap_remove(pos);
                }
                if members.is_empty() {
                    self.slabs[slot] = None;
                }
            }
        }
    }

    #[test]
    fn multi_slab_overflow_dedicated_fallback_and_empty_slab_drop() {
        let mut sim = LayoutSim::new(4, 100, 300);
        // Oversized mesh falls back to dedicated (`None`).
        assert_eq!(sim.alloc(0, 101, 10), None);
        assert_eq!(sim.alloc(1, 10, 301), None);

        // Two meshes fill slab 0, third spills cleanly to slab 1.
        assert_eq!(sim.alloc(2, 60, 120), Some(SlabId(0)));
        assert_eq!(sim.alloc(3, 36, 120), Some(SlabId(0)));
        // Alignment of 4 keeps base aligned.
        assert_eq!(sim.entries[3].unwrap().verts.unwrap().base % 4, 0);
        assert_eq!(sim.alloc(4, 50, 100), Some(SlabId(1)));

        // Freeing all meshes in slab 0 drops slab 0 and lets a new slab reuse SlabId(0).
        sim.free(2);
        sim.free(3);
        assert!(sim.slabs[0].is_none());
        assert_eq!(sim.alloc(5, 60, 120), Some(SlabId(0)));
    }

    #[test]
    fn in_place_shrink_and_compaction_thresholds() {
        assert!(fits_in_place(100, 100));
        assert!(fits_in_place(50, 100));
        assert!(!fits_in_place(49, 100));
        assert!(!fits_in_place(101, 100));
        assert!(!fits_in_place(0, 100));

        assert!(!should_compact(
            COMPACT_ABOVE_VERTS,
            COMPACT_ABOVE_VERTS,
            COMPACT_ABOVE_VERTS
        ));
        assert!(!should_compact(100_000, 50_000, COMPACT_ABOVE_VERTS));
        assert!(should_compact(100_000, 50_001, COMPACT_ABOVE_VERTS));
    }
}
