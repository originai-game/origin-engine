//! The camera's drawn clusters as an index list, so a vertex the corners
//! of a cluster share is shaded once (`meshlet_index.wgsl`): written after
//! each of its culls, read by the early depth, the prepass and the lit
//! pass. The list grows to what the GPU counted a few frames before; the
//! clusters past it are drawn unindexed, the same picture at the old cost.
//!
//! The shadow passes keep the unindexed draws: their vertices are too
//! cheap to pay for the list (on an RTX 3090 it saved nothing on the stone
//! towers and cost the meshlet forest 1.4 ms).

use super::*;
use crate::gpu::bundle::Encode;
use std::sync::Mutex;

/// The bytes a drawn cluster takes in the list.
const CLUSTER_BYTES: u64 = (CLUSTER_TRIANGLES * 3 * 4) as u64;
/// A row of the table (`struct Row`) and what stands before the first.
const ROW: u64 = 48;
const HEAD: u64 = 32;
/// The least and the most bytes of the list.
const LEAST: u64 = 1 << 20;
const MOST: u64 = 64 << 20;
/// The most vertices of a clustered mesh: an index has 24 bits for one,
/// beside its corner.
pub(super) const VERTICES: usize = 1 << 24;

/// `c`'s indices with, above each vertex's 24 bits, the first corner of its
/// cluster at that vertex.
pub(super) fn corners(c: &MeshClusters) -> Vec<u32> {
    let mut out = c.indices.clone();
    // Open addressing, a slot taken in this cluster when its stamp says so.
    let mut slots = [(u32::MAX, 0u32, 0u32); 512];
    for (stamp, cl) in c.clusters.iter().enumerate() {
        let at = cl.first as usize;
        for (corner, i) in out[at..at + cl.triangles as usize * 3]
            .iter_mut()
            .enumerate()
        {
            let mut s = (i.wrapping_mul(0x9e37_79b1) >> 23) as usize;
            while slots[s].0 == stamp as u32 && slots[s].1 != *i {
                s = (s + 1) & 511;
            }
            if slots[s].0 != stamp as u32 {
                slots[s] = (stamp as u32, *i, corner as u32);
            }
            *i |= slots[s].2 << 24;
        }
    }
    out
}

pub(super) fn bits() -> u32 {
    static N: std::sync::LazyLock<u32> = std::sync::LazyLock::new(|| {
        std::env::var("OG_TMP_REUSE")
            .ok()
            .and_then(|v| v.parse().ok())
            .unwrap_or(3)
    });
    *N
}

/// The clusters a frame drew, on their way back from the GPU.
struct Counted {
    buffer: wgpu::Buffer,
    /// Set by `map_async`'s callback: whether the mapping succeeded.
    mapped: Arc<Mutex<Option<bool>>>,
    /// Copied into by a frame not yet submitted, and being mapped.
    copied: bool,
    mapping: bool,
}

pub(super) struct Reuse {
    layouts: [wgpu::BindGroupLayout; 2],
    pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 2]>,
    params: wgpu::Buffer,
    table: wgpu::Buffer,
    indices: wgpu::Buffer,
    groups: Option<(Vec<wgpu::Buffer>, [wgpu::BindGroup; 2])>,
    written: Option<[u32; 4]>,
    counted: Counted,
    /// The most clusters a frame of this scene was counted to draw.
    most: u32,
    /// Whether this frame's draws read the list, and whether some clusters
    /// may be past it.
    drawn: Option<bool>,
}

/// What a frame's list is written from.
pub(super) struct Lists<'a> {
    pub rows: u32,
    pub items: u32,
    pub draws: &'a wgpu::Buffer,
    pub batches: &'a wgpu::Buffer,
    pub list: &'a wgpu::Buffer,
    pub clusters: &'a wgpu::Buffer,
    pub corners: &'a wgpu::Buffer,
}

impl Reuse {
    pub fn new(device: &wgpu::Device) -> Reuse {
        let c = wgpu::ShaderStages::COMPUTE;
        let layout = |entries: &[wgpu::BindGroupLayoutEntry]| {
            device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
                label: Some("meshlet index list"),
                entries,
            })
        };
        let rows = layout(&[uniform(0, c), storage(1, true, c), storage(2, false, c)]);
        let write = layout(&[
            uniform(0, c),
            storage(1, true, c),
            storage(2, true, c),
            storage(3, true, c),
            storage(4, true, c),
            storage(5, true, c),
            storage(6, false, c),
        ]);
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("meshlet index list"),
                source: wgpu::ShaderSource::Wgsl(MESHLET_INDEX_WGSL.into()),
            },
        );
        let d = device.clone();
        let (r, w) = (rows.clone(), write.clone());
        let pipelines = crate::deferred::Deferred::anywhere(move || {
            let make = |groups: &[Option<&wgpu::BindGroupLayout>], name: &str| {
                let layout = d.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("meshlet index list"),
                    bind_group_layouts: groups,
                    immediate_size: 0,
                });
                crate::traffic::create_compute_pipeline(
                    &d,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some(name),
                        layout: Some(&layout),
                        module: &module,
                        entry_point: Some(name),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&d).as_ref(),
                    },
                )
            };
            [make(&[Some(&r)], "rows"), make(&[None, Some(&w)], "write")]
        });
        crate::deferred::Start::start(&pipelines);
        Reuse {
            layouts: [rows, write],
            pipelines,
            params: buffer(
                device,
                "meshlet index list params",
                16,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            table: buffer(device, "meshlet index rows", 0, Self::table_usage()),
            indices: buffer(device, "meshlet index list", 0, Self::list_usage()),
            groups: None,
            written: None,
            counted: Counted {
                buffer: buffer(
                    device,
                    "meshlet index list count",
                    16,
                    wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                ),
                mapped: Default::default(),
                copied: false,
                mapping: false,
            },
            most: 0,
            drawn: None,
        }
    }

    fn table_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_SRC
    }

    fn list_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDEX
    }

    /// Forgets what the scene drew.
    pub fn reset_scene(&mut self) {
        self.most = 0;
    }

    /// Takes the count that landed, if one did.
    fn land(&mut self) {
        // A frame dropped unsubmitted never made its copy.
        self.counted.copied = false;
        let landed = (self.counted.mapped.lock())
            .unwrap_or_else(|e| e.into_inner())
            .take();
        let Some(ok) = landed else { return };
        self.counted.mapping = false;
        if ok {
            if let Ok(data) = self.counted.buffer.slice(..).get_mapped_range() {
                let words: &[u32] = bytemuck::cast_slice(&data);
                if std::env::var_os("OG_TMP_LOG").is_some() {
                    eprintln!(
                        "TMPLIST listed={} past={} mib={:.2} size={:.0}MiB",
                        words[0],
                        words[1],
                        f64::from(words[0]) * 768.0 / 1048576.0,
                        self.indices.size() as f64 / 1048576.0
                    );
                }
                self.most = self.most.max(words[0].saturating_add(words[1]));
            }
            self.counted.buffer.unmap();
        }
    }

    /// After the frame's submit: maps the count it copied.
    pub fn after_submit(&mut self) {
        if std::mem::take(&mut self.counted.copied) {
            self.counted.mapping = true;
            let mapped = self.counted.mapped.clone();
            crate::traffic::map_async(
                &self.counted.buffer.slice(..),
                wgpu::MapMode::Read,
                move |r| *mapped.lock().unwrap_or_else(|e| e.into_inner()) = Some(r.is_ok()),
            );
        }
    }

    /// Makes the frame's list ready for `lists`' clusters.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        lists: Lists<'_>,
        max_binding: u64,
    ) {
        self.land();
        self.drawn = None;
        if bits() == 0 || lists.rows == 0 || self.pipelines.ready().is_none() {
            return;
        }
        let size = (u64::from(self.most) * CLUSTER_BYTES)
            .next_power_of_two()
            .clamp(LEAST, MOST)
            .min(max_binding & !15);
        if size != self.indices.size() {
            self.indices = buffer(device, "meshlet index list", size, Self::list_usage());
        }
        grow(
            device,
            &mut self.table,
            "meshlet index rows",
            HEAD + u64::from(lists.rows) * ROW,
            Self::table_usage(),
        );
        let cap = (size / CLUSTER_BYTES) as u32;
        let params = [lists.rows, cap, 0, 0];
        if self.written != Some(params) {
            crate::traffic::write_buffer(queue, &self.params, 0, bytemuck::bytes_of(&params));
            self.written = Some(params);
        }
        let bound: Vec<wgpu::Buffer> = [
            lists.draws,
            &self.table,
            lists.batches,
            lists.list,
            lists.clusters,
            lists.corners,
            &self.indices,
        ]
        .map(Clone::clone)
        .into();
        if self.groups.as_ref().is_none_or(|(b, _)| *b != bound) {
            // A buffer grown to a power of two may pass the binding limit.
            let part = |binding: u32, b: &'_ wgpu::Buffer| -> (u32, wgpu::Buffer, u64) {
                (binding, b.clone(), b.size().min(max_binding) & !15)
            };
            let group = |layout: &wgpu::BindGroupLayout, parts: &[(u32, wgpu::Buffer, u64)]| {
                let mut entries = vec![entry(0, &self.params)];
                entries.extend(parts.iter().map(|(binding, b, size)| wgpu::BindGroupEntry {
                    binding: *binding,
                    resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                        buffer: b,
                        offset: 0,
                        size: wgpu::BufferSize::new(*size),
                    }),
                }));
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("meshlet index list"),
                    layout,
                    entries: &entries,
                })
            };
            let groups = [
                group(&self.layouts[0], &[part(1, &bound[0]), part(2, &bound[1])]),
                group(
                    &self.layouts[1],
                    &(1..7)
                        .map(|k| part(k, &bound[k as usize]))
                        .collect::<Vec<_>>(),
                ),
            ];
            self.groups = Some((bound, groups));
        }
        self.drawn = Some(lists.items > cap);
    }

    /// Writes the list, when this frame has one, of the clusters kept so
    /// far: `early`, before the cull that ends the frame's.
    pub fn encode(&mut self, encoder: &mut wgpu::CommandEncoder, early: bool) {
        if self.drawn.is_none() {
            return;
        }
        let [rows, write] = self.pipelines.wait();
        let [first, second] = &self.groups.as_ref().expect("prepared").1;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("meshlet index list"),
            timestamp_writes: None,
        });
        pass.set_pipeline(rows);
        pass.set_bind_group(0, first, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        pass.set_pipeline(write);
        pass.set_bind_group(0, None, &[]);
        pass.set_bind_group(1, second, &[]);
        pass.dispatch_workgroups_indirect(&self.table, 0);
        drop(pass);
        if !early && !self.counted.mapping {
            encoder.copy_buffer_to_buffer(&self.table, 16, &self.counted.buffer, 0, 16);
            self.counted.copied = true;
        }
    }

    /// Draws the clusters of the camera's row `row`, its pipeline and groups bound: from the
    /// list, or from the cull's `draws` in a frame without one.
    pub fn draw(&self, pass: &mut impl Encode, row: u32, draws: &wgpu::Buffer) {
        let Some(past) = self.drawn else {
            pass.draw_indirect(draws, u64::from(row) * 16);
            return;
        };
        let at = HEAD + u64::from(row) * ROW;
        pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
        pass.draw_indexed_indirect(&self.table, at);
        if past {
            pass.draw_indirect(&self.table, at + 32);
        }
    }
}
