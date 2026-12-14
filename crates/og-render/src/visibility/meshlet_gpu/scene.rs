//! Unclustered static geometry. Keep original triangle order and the hardware
//! vertex cache: the shared index buffer addresses the full f32 vertex pool.
use super::*;
use crate::GpuMesh;

pub(crate) struct ScenePool {
    pub vertices: wgpu::Buffer,
    pub positions: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    first: Vec<Option<u32>>,
}

impl ScenePool {
    pub fn first_index(&self, mesh: usize, gpu: &GpuMesh) -> Option<u32> {
        // Replacing a mesh, even in place, invalidates its rebased indices.
        if gpu.revision != 0 || gpu.vertices != self.vertices {
            return None;
        }
        self.first[mesh]
    }

    pub fn sync(
        pool: &mut Option<Self>,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        meshes: &mut [GpuMesh],
        batches: &[Batch],
        materials: &[crate::GpuMaterial],
    ) {
        // Don't repack when a camera turns or a material changes. Extend
        // only when the scene adds geometry, retaining previous ranges.
        const MIN_BATCHES: usize = 8;
        if batches.len() < MIN_BATCHES
            || pool.as_ref().is_some_and(|p| p.first.len() == meshes.len())
        {
            return;
        }
        let mut selected = vec![false; meshes.len()];
        let mut eligible = 0;
        for b in batches {
            let m = &meshes[b.mesh];
            if materials[b.material].bindless_ok
                && !b.compact
                && !b.simulated
                && !b.foliage
                && !b.reveal
                && m.revision == 0
                && m.full
                && m.has_positions
                && m.index_count != 0
                && m.surface.is_none()
                && scene.mesh_clusters_all()[b.mesh].is_none()
            {
                selected[b.mesh] = true;
                eligible += 1;
            }
        }
        if eligible < MIN_BATCHES {
            return;
        }
        if let Some(old) = pool {
            if !selected[old.first.len()..].contains(&true) {
                old.first.resize(meshes.len(), None);
                return;
            }
            for (take, m) in selected.iter_mut().zip(meshes.iter()) {
                *take |= m.vertices == old.vertices;
            }
        }
        let limits = device.limits();
        let align = u64::from(limits.min_storage_buffer_offset_alignment).max(64);
        let mut bytes = 0u64;
        let mut copies = Vec::new();
        let mut first = vec![None; meshes.len()];
        let mut count = 0u64;
        for (i, take) in selected.into_iter().enumerate() {
            if !take {
                continue;
            }
            let m = &meshes[i];
            let (from, size) = m.pooled.unwrap_or((0, m.vertices.size()));
            let base = bytes.next_multiple_of(align);
            first[i] = Some(count as u32);
            count += u64::from(m.index_count);
            if base + size
                > limits
                    .max_storage_buffer_binding_size
                    .min(limits.max_buffer_size)
                || count * 4 > limits.max_buffer_size
                || count > u64::from(u32::MAX)
            {
                return;
            }
            copies.push((i, from, base, size));
            bytes = base + size;
        }
        if copies.len() < 2 {
            return;
        }
        let mut indices = Vec::with_capacity(count as usize);
        let vertices = buffer(
            device,
            "scene vertices",
            bytes,
            storage_usage() | wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_SRC,
        );
        // Keep the same vertex numbers for the lean shadow pipeline without
        // fetching the lit vertex's other 52 bytes or duplicating positions.
        let positions = buffer(
            device,
            "scene positions",
            bytes / 64 * 12,
            wgpu::BufferUsages::VERTEX
                | wgpu::BufferUsages::COPY_DST
                | wgpu::BufferUsages::COPY_SRC,
        );
        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("scene vertices"),
        });
        for (i, from, to, size) in copies {
            let m = &mut meshes[i];
            indices.extend(
                scene.meshes()[i]
                    .indices
                    .iter()
                    .map(|x| x + (to / 64) as u32),
            );
            encoder.copy_buffer_to_buffer(&m.vertices, from, &vertices, to, size);
            let pos = to / 64 * 12;
            let len = size / 64 * 12;
            let pos_from = m.pooled_positions.map_or(0, |(at, _)| at);
            encoder.copy_buffer_to_buffer(&m.positions, pos_from, &positions, pos, len);
            m.positions = positions.clone();
            m.pooled_positions = Some((pos, len));
            m.vertices = vertices.clone();
            m.pooled = Some((to, size));
        }
        queue.submit([encoder.finish()]);
        let indices = crate::buffer_init(
            device,
            queue,
            &wgpu::util::BufferInitDescriptor {
                label: Some("scene indices"),
                contents: bytemuck::cast_slice(&indices),
                usage: wgpu::BufferUsages::INDEX | wgpu::BufferUsages::COPY_DST,
            },
        );
        *pool = Some(Self {
            vertices,
            positions,
            indices,
            first,
        });
    }
}
