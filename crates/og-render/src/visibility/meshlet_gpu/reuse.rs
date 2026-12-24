//! The camera's drawn clusters as an index list, so a vertex the corners
//! of a cluster share is shaded once (`meshlet_index.wgsl`): written after
//! the last cull of the frame, read by the prepass and the lit pass.

use super::*;

/// The bytes a drawn cluster takes in the list.
pub(super) const CLUSTER_BYTES: u64 = (CLUSTER_TRIANGLES * 3 * 4) as u64;
/// A row of the table (`struct Row`) and what stands before the first.
const ROW: u64 = 48;
const HEAD: u64 = 32;
/// The vertices an index has room for beside its corner.
const VERTICES: usize = 1 << 24;

/// `c`'s indices with, above each vertex's 24 bits, the first corner of its
/// cluster at that vertex; `None` when a vertex does not fit.
pub(super) fn corners(c: &MeshClusters, vertices: usize) -> Option<Vec<u32>> {
    if vertices > VERTICES {
        return None;
    }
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
    Some(out)
}

/// The offsets in the table of a row's indexed draw and of the unindexed
/// one of what the list had no room for.
pub(super) fn draws_at(row: u32) -> (u64, u64) {
    let at = HEAD + u64::from(row) * ROW;
    (at, at + 32)
}

/// Temporary (`OG_TMP_REUSE_TEST`): `own`, no corner shared; `turn`, that with
/// each triangle begun at its second corner; `prepass` or
/// `main`, the list read by that pass alone.
pub(super) static TEST: std::sync::LazyLock<String> =
    std::sync::LazyLock::new(|| std::env::var("OG_TMP_REUSE_TEST").unwrap_or_default());

/// 0: shared; 1: each corner its own; 2: so, and each triangle begun at its
/// second corner.
fn test_order() -> u32 {
    match TEST.as_str() {
        "own" => 1,
        "turn" => 2,
        _ => 0,
    }
}

pub(super) struct Reuse {
    layouts: [wgpu::BindGroupLayout; 2],
    pipelines: crate::deferred::Deferred<[wgpu::ComputePipeline; 2]>,
    params: wgpu::Buffer,
    pub table: wgpu::Buffer,
    pub indices: wgpu::Buffer,
    groups: Option<(Vec<wgpu::Buffer>, [wgpu::BindGroup; 2])>,
    written: Option<[u32; 4]>,
    /// Whether this frame's camera draws read the list, and whether some
    /// clusters may be past it.
    pub drawn: Option<bool>,
    waiting: Vec<(wgpu::Buffer, wgpu::Buffer, wgpu::QuerySet)>,
    mapping: Vec<wgpu::Buffer>,
    frames: u32,
}

impl Reuse {
    pub fn probe_set(&mut self, device: &wgpu::Device) -> Option<wgpu::QuerySet> {
        static ON: std::sync::LazyLock<bool> =
            std::sync::LazyLock::new(|| std::env::var_os("OG_TMP_LOG").is_some());
        self.drawn?;
        self.frames += 1;
        (*ON && self.frames % 10 == 0
            && device.features().contains(wgpu::Features::TIMESTAMP_QUERY))
        .then(|| {
            device.create_query_set(&wgpu::QuerySetDescriptor {
                label: None,
                ty: wgpu::QueryType::Timestamp,
                count: 2,
            })
        })
    }
    pub fn probe_poll(&mut self, device: &wgpu::Device) {
        for b in self.mapping.drain(..) {
            let c = b.clone();
            b.slice(..).map_async(wgpu::MapMode::Read, move |r| {
                r.unwrap();
                let v = c.slice(..).get_mapped_range().unwrap();
                let w: Vec<u32> = v
                    .chunks_exact(4)
                    .map(|b| u32::from_le_bytes(b.try_into().unwrap()))
                    .collect();
                let t = |k: usize| u64::from(w[k]) | u64::from(w[k + 1]) << 32;
                eprintln!(
                    "TMPLIST listed={} past={} mib={:.1} ms={:.3}",
                    w[8],
                    w[9],
                    f64::from(w[8]) * 768.0 / 1048576.0,
                    t(2).wrapping_sub(t(0)) as f64 * f64::from(w[12]) / 1e9
                );
            });
        }
        let _ = device.poll(wgpu::PollType::Poll);
    }
    pub fn probe_read(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        encoder: &mut wgpu::CommandEncoder,
        set: Option<wgpu::QuerySet>,
    ) {
        let make = |size, usage| {
            device.create_buffer(&wgpu::BufferDescriptor {
                label: None,
                size,
                usage,
                mapped_at_creation: false,
            })
        };
        // Metal's samples are whole once their command buffer has run: an
        // earlier frame's are resolved here, five frames on.
        if self.frames % 10 == 5 {
            for (read, resolve, set) in self.waiting.drain(..) {
                encoder.resolve_query_set(&set, 0..2, &resolve, 0);
                encoder.copy_buffer_to_buffer(&resolve, 0, &read, 0, 16);
                self.mapping.push(read);
            }
        }
        let Some(set) = set else { return };
        let resolve = make(
            256,
            wgpu::BufferUsages::QUERY_RESOLVE | wgpu::BufferUsages::COPY_SRC,
        );
        let period = make(
            16,
            wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::COPY_SRC,
        );
        queue.write_buffer(
            &period,
            0,
            &((queue.get_timestamp_period() * 1000.0) as u32).to_le_bytes(),
        );
        let read = make(
            64,
            wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
        );
        encoder.copy_buffer_to_buffer(&self.table, 0, &read, 16, 32);
        encoder.copy_buffer_to_buffer(&period, 0, &read, 48, 4);
        self.waiting.push((read, resolve, set));
    }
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
            drawn: None,
            waiting: Vec::new(),
            mapping: Vec::new(),
            frames: 0,
        }
    }

    fn table_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_SRC
    }

    fn list_usage() -> wgpu::BufferUsages {
        wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::INDEX
    }

    /// Makes the frame's list hold `lists`' clusters, `most` bytes of them.
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        lists: Lists<'_>,
        most: u64,
        max_binding: u64,
    ) {
        self.drawn = None;
        if lists.rows == 0 || most < CLUSTER_BYTES || self.pipelines.ready().is_none() {
            return;
        }
        let most = most.min(max_binding);
        let all = u64::from(lists.items) * CLUSTER_BYTES;
        if all.min(most) > self.indices.size() {
            let size = all.next_power_of_two().min(most) & !3;
            self.indices = buffer(device, "meshlet index list", size, Self::list_usage());
        }
        grow(
            device,
            &mut self.table,
            "meshlet index rows",
            HEAD + u64::from(lists.rows) * ROW,
            Self::table_usage(),
        );
        let cap = (self.indices.size().min(most) / CLUSTER_BYTES) as u32;
        let params = [lists.rows, cap, test_order(), 0];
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
        self.drawn = Some(all > u64::from(cap) * CLUSTER_BYTES);
    }

    /// Writes the list, when this frame has one.
    pub fn encode(&self, encoder: &mut wgpu::CommandEncoder, probe: Option<&wgpu::QuerySet>) {
        if self.drawn.is_none() {
            return;
        }
        let [rows, write] = self.pipelines.wait();
        let [first, second] = &self.groups.as_ref().expect("prepared").1;
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("meshlet index list"),
            timestamp_writes: probe.map(|q| wgpu::ComputePassTimestampWrites {
                query_set: q,
                beginning_of_pass_write_index: None,
                end_of_pass_write_index: Some(1),
            }),
        });
        pass.set_pipeline(rows);
        pass.set_bind_group(0, first, &[]);
        pass.dispatch_workgroups(1, 1, 1);
        pass.set_pipeline(write);
        pass.set_bind_group(0, None, &[]);
        pass.set_bind_group(1, second, &[]);
        pass.dispatch_workgroups_indirect(&self.table, 0);
    }
}
