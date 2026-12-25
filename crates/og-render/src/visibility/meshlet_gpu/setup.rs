//! The meshlet path's buffers and layouts, kept in step with the scene's clustered meshes.

use super::*;

impl MeshletGpu {
    pub fn new(
        device: &wgpu::Device,
        max_binding: u64,
        wind_field: wgpu::TextureView,
    ) -> MeshletGpu {
        let c = wgpu::ShaderStages::COMPUTE;
        let dyn_params = wgpu::BindGroupLayoutEntry {
            binding: 0,
            visibility: c,
            ty: wgpu::BindingType::Buffer {
                ty: wgpu::BufferBindingType::Uniform,
                has_dynamic_offset: true,
                min_binding_size: None,
            },
            count: None,
        };
        let pyramid_entry = wgpu::BindGroupLayoutEntry {
            binding: 8,
            visibility: c,
            ty: wgpu::BindingType::Texture {
                sample_type: wgpu::TextureSampleType::Float { filterable: false },
                view_dimension: wgpu::TextureViewDimension::D2,
                multisampled: false,
            },
            count: None,
        };
        let inst_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meshlet cull instances"),
            entries: &[
                dyn_params,
                storage(1, true, c),
                storage(2, true, c),
                storage(3, true, c),
                storage(4, true, c),
                storage(7, false, c),
                pyramid_entry,
                storage(10, false, c),
                storage(11, false, c),
            ],
        });
        let cluster_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meshlet cull clusters"),
            entries: &[
                dyn_params,
                storage(1, true, c),
                storage(2, true, c),
                storage(5, true, c),
                storage(6, false, c),
                storage(7, false, c),
                pyramid_entry,
                storage(9, false, c),
                storage(10, false, c),
            ],
        });
        let v = wgpu::ShaderStages::VERTEX;
        let draw_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meshlet draw"),
            entries: &[
                uniform(8, v),
                storage(9, true, v),
                wgpu::BindGroupLayoutEntry {
                    binding: 10,
                    visibility: v,
                    ty: wgpu::BindingType::Buffer {
                        ty: wgpu::BufferBindingType::Storage { read_only: true },
                        has_dynamic_offset: true,
                        min_binding_size: None,
                    },
                    count: None,
                },
                storage(11, true, v),
                storage(12, true, v),
                storage(13, true, v),
                storage(14, true, v),
                // The vertex pool's foliage regions (meshlet_sway.wgsl).
                storage(17, true, v),
                // The wind field's lean (wind_field.rs; meshlet_sway.wgsl).
                wgpu::BindGroupLayoutEntry {
                    binding: 18,
                    visibility: v,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: false },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
            ],
        });
        let module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("meshlet cull"),
                source: wgpu::ShaderSource::Wgsl(cull_source().into()),
            },
        );
        let inst_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("meshlet cull instances"),
            bind_group_layouts: &[Some(&inst_layout)],
            immediate_size: 0,
        });
        let cluster_pl = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: Some("meshlet cull clusters"),
            bind_group_layouts: &[Some(&cluster_layout)],
            immediate_size: 0,
        });
        let (d, m) = (device.clone(), module.clone());
        let cull = crate::deferred::Deferred::anywhere(move || {
            let make = |label: &str, pl: &wgpu::PipelineLayout, entry: &str| {
                crate::traffic::create_compute_pipeline(
                    &d,
                    &wgpu::ComputePipelineDescriptor {
                        label: Some(label),
                        layout: Some(pl),
                        module: &m,
                        entry_point: Some(entry),
                        compilation_options: Default::default(),
                        cache: crate::pipeline_cache::of(&d).as_ref(),
                    },
                )
            };
            [
                make("meshlet cull instances", &inst_pl, "cull_instances"),
                make("meshlet finalize chunks", &inst_pl, "finalize_chunks"),
                make("meshlet cull clusters", &cluster_pl, "cull_clusters"),
            ]
        });
        crate::deferred::Start::start(&cull);
        let no_pyramid = device
            .create_texture(&wgpu::TextureDescriptor {
                label: Some("meshlet: no depth pyramid"),
                size: wgpu::Extent3d {
                    width: 1,
                    height: 1,
                    depth_or_array_layers: 1,
                },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format: wgpu::TextureFormat::R32Float,
                usage: wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
                texture_binding_view_dimension: None,
            })
            .create_view(&Default::default());
        let params = buffer(
            device,
            "meshlet params",
            PARAMS_SLOT * 2,
            wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
        );
        let depth_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: Some("meshlet early depth"),
            entries: &[uniform(0, v)],
        });
        let depth_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: Some("meshlet early depth"),
            layout: &depth_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: wgpu::BindingResource::Buffer(wgpu::BufferBinding {
                    buffer: &params,
                    offset: 0,
                    size: wgpu::BufferSize::new(64),
                }),
            }],
        });
        let depth_pipeline_layout =
            device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                label: Some("meshlet early depth"),
                bind_group_layouts: &[Some(&depth_layout), Some(&draw_layout)],
                immediate_size: 0,
            });
        let depth_module = crate::gpu::shader_module(
            device,
            wgpu::ShaderModuleDescriptor {
                label: Some("meshlet early depth"),
                source: wgpu::ShaderSource::Wgsl(depth_source().into()),
            },
        );
        let compact = compact::Compact::new(device);
        MeshletGpu {
            inst_layout,
            cluster_layout,
            cull,
            compact,
            reuse: reuse::Reuse::new(device),
            draw_layout,
            lit: HashMap::new(),
            prepass: HashMap::new(),
            lit_module: None,
            shadow: HashMap::new(),
            shadow_module: None,
            pools: None,
            params,
            vis: buffer(device, "meshlet visibility", 0, storage_usage()),
            vis_half: 0,
            vis_parity: false,
            vis_clear: true,
            levels: buffer(device, "meshlet drawn levels", 0, storage_usage()),
            levels_n: 0,
            levels_serial: None,
            depth_module,
            depth_pipeline_layout,
            depth_group,
            depth_pipelines: HashMap::new(),
            draw_params: buffer(
                device,
                "meshlet draw params",
                std::mem::size_of::<DrawParams>() as u64,
                wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            ),
            views: buffer(device, "meshlet views", 0, storage_usage()),
            batches: buffer(device, "meshlet batches", 0, storage_usage()),
            held: Default::default(),
            items: buffer(device, "meshlet items", 0, storage_usage()),
            draws: buffer(device, "meshlet draws", 0, Self::draws_usage()),
            dispatch: buffer(
                device,
                "meshlet dispatch",
                12,
                wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::INDIRECT,
            ),
            chunks: buffer(device, "meshlet cull chunks", 0, storage_usage()),
            no_pyramid,
            cull_groups: None,
            mesh_groups: HashMap::new(),
            window: 0,
            frame: Vec::new(),
            max_binding,
            vis_buffer: vis::VisBuffer::new(device, wind_field.clone()),
            wind_field,
        }
    }

    pub(super) fn draws_usage() -> wgpu::BufferUsages {
        // COPY_SRC: the soft list's count, into the rasteriser's params.
        wgpu::BufferUsages::STORAGE
            | wgpu::BufferUsages::INDIRECT
            | wgpu::BufferUsages::COPY_DST
            | wgpu::BufferUsages::COPY_SRC
    }

    /// Incrementally keeps the clustered meshlet pools in step with the scene's
    /// clustered meshes without rebuilding unchanged entries. Returns newly
    /// uploaded CPU-to-GPU bytes.
    pub fn sync(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        scene: &RenderScene,
        meshes: &mut [crate::GpuMesh],
        allocator: &mut crate::MeshAllocator,
    ) -> u64 {
        let clusters_all = scene.mesh_clusters_all();
        let foliage_all = scene.mesh_foliage_all();
        let scene_meshes = scene.meshes();

        let is_eligible = |meshes: &[crate::GpuMesh], i: usize, c: &MeshClusters| -> bool {
            c.levels.len() <= MAX_LEVELS
                && !c.clusters.is_empty()
                && scene_meshes.get(i).is_some_and(|s| {
                    static MOST: std::sync::LazyLock<usize> = std::sync::LazyLock::new(|| {
                        std::env::var("OG_TMP_VERTS")
                            .ok()
                            .and_then(|v| v.parse().ok())
                            .unwrap_or(reuse::VERTICES)
                    });
                    let ok = (1..=*MOST).contains(&s.vertices.len());
                    if !ok && std::env::var_os("OG_TMP_LOG").is_some() {
                        eprintln!("TMPPAST mesh={i} vertices={}", s.vertices.len());
                    }
                    ok
                })
                && meshes
                    .get(i)
                    .is_some_and(|g| g.revision != crate::DEFERRED_REVISION)
        };

        let eligible_count = clusters_all
            .iter()
            .enumerate()
            .filter(|&(i, c)| c.as_deref().is_some_and(|c| is_eligible(meshes, i, c)))
            .count();

        let entry_valid = |p: &Pools, meshes: &[crate::GpuMesh], i: usize, e: &PoolEntry| -> bool {
            let Some(c) = clusters_all.get(i).and_then(Option::as_ref) else {
                return false;
            };
            if !is_eligible(meshes, i, c) || !Arc::ptr_eq(&e.clusters, c) {
                return false;
            }
            let f = foliage_all.get(i).and_then(Option::as_ref);
            let foliage_same = match (&e.foliage, f) {
                (Some(a), Some(b)) => Arc::ptr_eq(a, b),
                (None, None) => true,
                _ => false,
            };
            if !foliage_same {
                return false;
            }
            let gpu = &meshes[i];
            if gpu.revision != e.revision {
                return false;
            }
            gpu.simulated
                || (gpu.vertices == p.vertices.buffer
                    && gpu.pooled == Some((e.vertex_range.0 * 64, e.vertex_bytes)))
        };

        if let Some(p) = &self.pools
            && eligible_count == p.entries.len()
            && p.entries.iter().all(|(&i, e)| entry_valid(p, meshes, i, e))
        {
            return 0;
        }
        if eligible_count == 0 && self.pools.is_none() {
            return 0;
        }

        let max_binding = self.max_binding;
        let pools = self.pools.get_or_insert_with(|| Pools {
            entries: HashMap::new(),
            slots: HashMap::new(),
            meshes: crate::gpu::ranges::GrowableSlab::new(
                device,
                "meshlet meshes",
                (MESH_ROWS * 16) as u64,
                16,
                max_binding / (MESH_ROWS * 16) as u64,
                storage_usage(),
            ),
            clusters: crate::gpu::ranges::GrowableSlab::new(
                device,
                "meshlet clusters",
                (CLUSTER_ROWS * 16) as u64,
                256,
                max_binding / (CLUSTER_ROWS * 16) as u64,
                storage_usage(),
            ),
            indices: crate::gpu::ranges::GrowableSlab::new(
                device,
                "meshlet indices",
                4,
                4096,
                max_binding / 4,
                storage_usage(),
            ),
            vertices: crate::gpu::ranges::GrowableSlab::new(
                device,
                "meshlet vertex pool",
                64,
                4096,
                max_binding / 64,
                storage_usage() | wgpu::BufferUsages::VERTEX,
            ),
            foliage: Vec::new(),
        });

        // 1. Remove pass: release stale/removed/replaced clustered meshes.
        let stale: Vec<usize> = pools
            .entries
            .iter()
            .filter_map(|(&i, e)| (!entry_valid(pools, meshes, i, e)).then_some(i))
            .collect();
        let mut foliage_changed = false;
        for i in stale {
            let e = pools.entries.remove(&i).expect("listed from entries");
            pools.slots.remove(&i);
            self.mesh_groups.remove(&i);
            pools.meshes.ranges.release(e.mesh_slot, 1);
            pools
                .clusters
                .ranges
                .release(e.cluster_range.0, e.cluster_range.1);
            pools
                .indices
                .ranges
                .release(e.index_range.0, e.index_range.1);
            pools
                .vertices
                .ranges
                .release(e.vertex_range.0, e.vertex_range.1);
            if let Some((fb, fc)) = e.foliage_range {
                pools.vertices.ranges.release(fb, fc);
            }
            foliage_changed |= e.foliage.is_some();
            // If clusters were removed from a still-live mesh whose vertices
            // lived in our vertex pool, restore its vertices into MeshAllocator.
            if let Some(gpu) = meshes.get(i)
                && !gpu.simulated
                && gpu.vertices == pools.vertices.buffer
                && gpu.revision != crate::DEFERRED_REVISION
                && scene_meshes.get(i).is_some_and(|s| !s.vertices.is_empty())
                && clusters_all.get(i).and_then(Option::as_ref).is_none()
            {
                let verts = crate::vertices_with_tangents(&scene_meshes[i]);
                allocator.alloc_vertices_for_existing(device, queue, meshes, i, &verts);
            }
        }

        // 2. Insert pass: incrementally allocate and upload only newly eligible meshes.
        let align_verts =
            (u64::from(device.limits().min_storage_buffer_offset_alignment) / 64).max(1);
        let vertex_bytes = std::mem::size_of::<crate::Vertex>() as u64;
        let mut copy_encoder: Option<wgpu::CommandEncoder> = None;
        let mut freed_from_allocator: Vec<usize> = Vec::new();
        let mut any_grew = false;
        let mut uploaded: u64 = 0;

        for (i, c_opt) in clusters_all.iter().enumerate() {
            let Some(c) = c_opt.as_ref() else { continue };
            if pools.entries.contains_key(&i) || !is_eligible(meshes, i, c) {
                continue;
            }
            let source = &scene_meshes[i];
            let f = foliage_all.get(i).cloned().flatten();
            let f_rows = f.as_ref().map(|f| f.pool_rows());
            let f_slots = f_rows
                .as_ref()
                .map_or(0u64, |rows| rows.len().div_ceil(4) as u64);

            let old_m_end = pools.meshes.ranges.end;
            let old_c_end = pools.clusters.ranges.end;
            let old_i_end = pools.indices.ranges.end;
            let old_v_end = pools.vertices.ranges.end;

            let Some((m_base, m_cap)) =
                pools
                    .meshes
                    .ranges
                    .try_alloc_aligned(1, 1, 1, pools.meshes.max_elems)
            else {
                continue;
            };
            let Some((c_base, c_cap)) = pools.clusters.ranges.try_alloc_aligned(
                c.clusters.len() as u64,
                1,
                1,
                pools.clusters.max_elems,
            ) else {
                pools.meshes.ranges.release(m_base, m_cap);
                continue;
            };
            let Some((i_base, i_cap)) = pools.indices.ranges.try_alloc_aligned(
                c.indices.len() as u64,
                1,
                1,
                pools.indices.max_elems,
            ) else {
                pools.meshes.ranges.release(m_base, m_cap);
                pools.clusters.ranges.release(c_base, c_cap);
                continue;
            };
            let Some((v_base, v_cap)) = pools.vertices.ranges.try_alloc_aligned(
                source.vertices.len() as u64,
                align_verts,
                1,
                pools.vertices.max_elems,
            ) else {
                pools.meshes.ranges.release(m_base, m_cap);
                pools.clusters.ranges.release(c_base, c_cap);
                pools.indices.ranges.release(i_base, i_cap);
                continue;
            };
            let foliage_range = if f_slots > 0 {
                let Some(fr) = pools.vertices.ranges.try_alloc_aligned(
                    f_slots,
                    1,
                    1,
                    pools.vertices.max_elems,
                ) else {
                    pools.meshes.ranges.release(m_base, m_cap);
                    pools.clusters.ranges.release(c_base, c_cap);
                    pools.indices.ranges.release(i_base, i_cap);
                    pools.vertices.ranges.release(v_base, v_cap);
                    continue;
                };
                Some(fr)
            } else {
                None
            };
            let Some((mesh_rows, mut cluster_rows)) =
                pool_rows(c, i_base as u32, c_base as u32, v_base as u32)
            else {
                pools.meshes.ranges.release(m_base, m_cap);
                pools.clusters.ranges.release(c_base, c_cap);
                pools.indices.ranges.release(i_base, i_cap);
                pools.vertices.ranges.release(v_base, v_cap);
                if let Some((fb, fc)) = foliage_range {
                    pools.vertices.ranges.release(fb, fc);
                }
                continue;
            };
            if let Some((f_base, _)) = foliage_range {
                pool_foliage(&mut cluster_rows, (f_base * 4) as u32);
            }

            // Flush any pending vertex copies before growing `pools.vertices` so
            // they land in the old buffer prior to the grow-copy.
            if pools.vertices.ranges.end > pools.vertices.capacity_elems {
                if let Some(enc) = copy_encoder.take() {
                    queue.submit([enc.finish()]);
                }
                for freed in freed_from_allocator.drain(..) {
                    allocator.free_vertices(freed);
                }
            }

            let m_need = pools.meshes.ranges.end;
            let c_need = pools.clusters.ranges.end;
            let i_need = pools.indices.ranges.end;
            let v_need = pools.vertices.ranges.end;
            any_grew |= pools
                .meshes
                .ensure_capacity(device, queue, m_need, old_m_end);
            any_grew |= pools
                .clusters
                .ensure_capacity(device, queue, c_need, old_c_end);
            any_grew |= pools
                .indices
                .ensure_capacity(device, queue, i_need, old_i_end);
            let verts_grew = pools
                .vertices
                .ensure_capacity(device, queue, v_need, old_v_end);
            any_grew |= verts_grew;
            if verts_grew {
                for &existing in pools.entries.keys() {
                    if let Some(g) = meshes.get_mut(existing)
                        && !g.simulated
                    {
                        g.vertices = pools.vertices.buffer.clone();
                    }
                }
            }

            let mesh_bytes = bytemuck::cast_slice(&mesh_rows);
            let cluster_bytes = bytemuck::cast_slice(&cluster_rows);
            let t = std::time::Instant::now();
            let corners = reuse::corners(c);
            if std::env::var_os("OG_TMP_LOG").is_some() {
                eprintln!(
                    "TMPCORNERS mesh={i} indices={} ms={:.2}",
                    corners.len(),
                    t.elapsed().as_secs_f64() * 1e3
                );
            }
            let index_bytes = bytemuck::cast_slice(&corners);
            pools.meshes.write_bytes(queue, m_base, mesh_bytes);
            pools.clusters.write_bytes(queue, c_base, cluster_bytes);
            pools.indices.write_bytes(queue, i_base, index_bytes);
            uploaded += (mesh_bytes.len() + cluster_bytes.len() + index_bytes.len()) as u64;

            if let (Some((f_base, _)), Some(f_rows)) = (foliage_range, &f_rows) {
                let fb: &[u8] = bytemuck::cast_slice(f_rows);
                pools.vertices.write_bytes(queue, f_base, fb);
                uploaded += fb.len() as u64;
            }

            let v_bytes = source.vertices.len() as u64 * vertex_bytes;
            let can_copy = meshes[i].full && meshes[i].vertices != pools.vertices.buffer;
            if can_copy {
                let from = meshes[i].pooled.map_or(0, |(at, _)| at);
                let enc = copy_encoder.get_or_insert_with(|| {
                    device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
                        label: Some("meshlet vertex pool"),
                    })
                });
                enc.copy_buffer_to_buffer(
                    &meshes[i].vertices,
                    from,
                    &pools.vertices.buffer,
                    v_base * vertex_bytes,
                    v_bytes,
                );
                if !meshes[i].simulated && meshes[i].slab.is_some() {
                    freed_from_allocator.push(i);
                }
            } else {
                let verts = crate::vertices_with_tangents(source);
                let vb: &[u8] = bytemuck::cast_slice(&verts);
                pools.vertices.write_bytes(queue, v_base, vb);
                uploaded += vb.len() as u64;
            }

            let gpu = &mut meshes[i];
            if !gpu.simulated {
                gpu.vertices = pools.vertices.buffer.clone();
                gpu.pooled = Some((v_base * vertex_bytes, v_bytes));
                gpu.full = true;
                gpu.slab = None;
            }
            let most = c
                .levels
                .iter()
                .map(|l| l.clusters.end - l.clusters.start)
                .max()
                .unwrap_or(0);
            let foliage_bounds = f.as_ref().map(|f| {
                let positions = source.vertices.iter().map(|v| Vec3::from(v.position));
                f.bounds(positions)
            });
            foliage_changed |= foliage_bounds.is_some();
            let revision = gpu.revision;
            pools.slots.insert(i, (m_base as u32, most));
            pools.entries.insert(
                i,
                PoolEntry {
                    clusters: c.clone(),
                    foliage: f,
                    revision,
                    mesh_slot: m_base,
                    cluster_range: (c_base, c_cap),
                    index_range: (i_base, i_cap),
                    vertex_range: (v_base, v_cap),
                    foliage_range,
                    vertex_bytes: v_bytes,
                    foliage_bounds,
                },
            );
        }

        if let Some(enc) = copy_encoder {
            queue.submit([enc.finish()]);
        }
        for freed in freed_from_allocator {
            allocator.free_vertices(freed);
        }
        if foliage_changed {
            pools.foliage = pools
                .entries
                .values()
                .filter_map(|e| e.foliage_bounds.map(|b| (e.mesh_slot as u32, b, 0.0)))
                .collect();
        }
        if any_grew {
            self.cull_groups = None;
            self.mesh_groups.clear();
        }
        uploaded
    }

    /// Whether `mesh` is in the pools (clustered, and within their limits).
    pub fn clustered(&self, mesh: usize) -> bool {
        self.pools
            .as_ref()
            .is_some_and(|p| p.slots.contains_key(&mesh))
    }
}
