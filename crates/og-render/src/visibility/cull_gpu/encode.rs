//! A frame's culling passes.

use super::*;

impl GpuCulling {
    /// The occluders' depth pipeline for `faces`, from the compact vertices
    /// when `compact` (`compact.rs`).
    pub(super) fn depth_pipeline(
        &mut self,
        device: &wgpu::Device,
        faces: Faces,
        compact: bool,
        samples: u32,
    ) {
        let entry = self
            .depth_pipelines
            .entry((faces, compact, samples))
            .or_insert_with(|| {
                let desc = crate::deferred::OwnedRenderPipelineDesc {
                    label: "occluder depth".into(),
                    layout: Some(self.depth_pipeline_layout.clone()),
                    vertex_module: self.depth_module.clone(),
                    vertex_entry: if compact { "vs_compact" } else { "vs" }.into(),
                    vertex_buffers: vec![
                        Some(
                            if compact {
                                crate::compact::POSITION_LAYOUT
                            } else {
                                crate::POSITION_LAYOUT
                            }
                            .into(),
                        ),
                        Some(crate::INSTANCE_LAYOUT.into()),
                    ],
                    vertex_overrides: Vec::new(),
                    primitive: faces.primitive(faces.cull()),
                    depth_stencil: Some(wgpu::DepthStencilState {
                        format: DEPTH_FORMAT,
                        depth_write_enabled: Some(true),
                        depth_compare: Some(wgpu::CompareFunction::Greater),
                        stencil: Default::default(),
                        bias: Default::default(),
                    }),
                    multisample: wgpu::MultisampleState {
                        count: samples,
                        ..Default::default()
                    },
                    fragment: None,
                    multiview_mask: None,
                };
                crate::deferred::Deferred::from_render_desc(device, desc)
            });
        crate::deferred::Start::start(entry);
    }

    /// Grows a buffer to at least `size` bytes (dropping its bind groups).
    /// Whether it was replaced (a new buffer starts zeroed).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn grow(
        device: &wgpu::Device,
        buf: &mut wgpu::Buffer,
        groups: &mut Option<[wgpu::BindGroup; 2]>,
        label: &str,
        size: u64,
        cap: u64,
        usage: wgpu::BufferUsages,
    ) -> bool {
        let grown = size > buf.size();
        if grown {
            // Bound whole: never past the binding limit.
            *buf = buffer(
                device,
                label,
                size.next_power_of_two().min(cap).max(size),
                usage,
            );
            *groups = None;
        }
        grown
    }

    /// The frame's culling: uploads the sorted `transforms` and the batch
    /// table, and encodes both stages, the occluders' depth and the
    /// pyramid. Without an `Occluders` pass (see [`Self::primed`]) the
    /// occluders' depth and the pyramid are skipped and the camera pass is
    /// tested against its frustum alone. With `copy_counts` the counts
    /// are copied to a free readback (`stats_given`: those the frame's
    /// stats carry in their place). With `previous` (the sorted
    /// instances' previous transforms, TAA's object motion) the camera
    /// pass compacts them into [`Self::previous`] beside its own. Foliage
    /// batches copy them in every pass, carrying their current sway too.
    /// With `clusters_occlude` and no `Occluders` pass the pyramid is made
    /// for the meshlet path alone ([`Self::cluster_occlusion`]).
    /// With `eager_copies` every pass's per-draw args are copied here
    /// rather than those drawn after ([`Self::draw_copies`]). Returns
    /// the commands to submit before the frame's own and the occluder
    /// depth pass's draws.
    #[allow(clippy::too_many_arguments)]
    pub fn encode(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        transforms: &[crate::instances::GpuTransform],
        previous: Previous<'_>,
        batches: &[Batch],
        skinned: Option<&SkinnedCull<'_>>,
        meshes: &[GpuMesh],
        materials: &[GpuMaterial],
        passes: &[CullPass],
        scene_draws: &[(u32, u32, u32, i32)],
        view_proj: Mat4,
        (width, height): (u32, u32),
        frame: u64,
        stats_given: GpuCounts,
        copy_counts: bool,
        content: u64,
        update_serial: u64,
        changed: Option<&[u32]>,
        batch_key: (u64, u64, u64, u64),
        clusters_occlude: bool,
        eager_copies: bool,
    ) -> (wgpu::CommandBuffer, u32) {
        // The skinned instances' boxes after the sorted instances, their
        // batches after the instances' (each `first` moved past them).
        let base = transforms.len() as u32;
        let ns = skinned.map_or(0, |s| s.len());
        let static_batch_count = batches.len();
        self.skinned_boxes.clear();
        let mut all_batches = std::mem::take(&mut self.all_batches_scratch);
        let batches = match skinned.filter(|_| ns > 0) {
            Some(s) => {
                self.skinned_boxes.extend(
                    s.boxes[..ns as usize]
                        .iter()
                        .map(|&(lo, hi)| box_transform(lo, hi)),
                );
                all_batches.clear();
                all_batches.reserve(batches.len() + s.batches.len());
                all_batches.extend(batches.iter().map(|x| Batch { ..*x }));
                all_batches.extend(s.batches.iter().map(|x| Batch {
                    first: x.first + base,
                    ..*x
                }));
                &all_batches[..]
            }
            None => batches,
        };
        let skinned_from = base as usize;
        let skinned_batch = |i: usize| ns > 0 && batches[i].first >= base;
        let n = base + ns;
        let b = batches.len() as u32;
        let p = passes.len();
        self.n = n;
        self.b = b;
        self.skinned_n = ns;
        self.skinned_base = base;
        self.skinned_base_batch = batches.iter().take_while(|x| x.first < base).count() as u32;
        self.volumes = passes
            .iter()
            .map(|x| (tested(&x.planes).to_vec(), x.layers))
            .collect();
        self.eager_copies = eager_copies;
        if let Some(own) = &mut self.per_draw {
            own.begin(device, p * b as usize);
        }
        let occlusion = passes.iter().any(|x| x.kind == PassKind::Occluders);
        // Occluders draw single-sampled whatever the frame's MSAA.
        let occluder_samples = 1u32;
        if occlusion {
            self.ensure_pyramid(device, width, height, occluder_samples);
            let occluder_kinds: Vec<(Faces, bool)> = {
                let mut s: Vec<(Faces, bool)> = batches
                    .iter()
                    .filter(|x| x.first < base && materials[x.material].occluder && !x.reveal)
                    .map(|x| (x.faces, x.compact))
                    .collect();
                og_core::sort::sort(&mut s);
                s.dedup();
                s
            };
            for (faces, compact) in occluder_kinds {
                self.depth_pipeline(device, faces, compact, occluder_samples);
            }
        }

        // Buffers (grown as needed; new ones start zeroed: nothing was
        // visible last frame).
        let blocks = n.div_ceil(self.workgroup);
        let args_words = CountLayout::words(p, b);
        // Leave the original rows untouched for occluders, meshlet
        // culling and readback. Scatter fills both counts from the same scan.
        self.scene_args.clear();
        let lookup = p * b as usize;
        let tail = lookup as u64 + 5 * scene_draws.len() as u64;
        if scene_draws.len() > 1 && (args_words + tail) * 4 <= self.max_binding {
            self.scene_args.resize(lookup, 0);
            for &(g, id, first_index, base_vertex) in scene_draws {
                let batch = &batches[id as usize];
                let count_word = args_words as u32 + self.scene_args.len() as u32 + 1;
                self.scene_args[(g * b + id) as usize] = count_word;
                self.scene_args.extend([
                    meshes[batch.mesh].index_count,
                    0,
                    first_index,
                    base_vertex as u32,
                    batch.first,
                ]);
            }
        }
        let instances_replaced = Self::grow(
            device,
            &mut self.instances,
            &mut self.groups,
            "culled instances",
            (p as u64 + 1) * n as u64 * INSTANCE_STRIDE,
            self.max_binding,
            Self::instance_usage(),
        );
        if ns > 0 {
            if Self::grow(
                device,
                &mut self.skinned,
                &mut self.groups,
                "culled skinned instances",
                (p as u64 + 1) * ns as u64 * crate::skin::SKINNED_INSTANCE_STRIDE,
                self.max_binding,
                Self::instance_usage(),
            ) {
                self.skinned_upload.invalidate();
            }
            let records = &skinned.expect("ns > 0").records[..ns as usize];
            let bytes: &[u8] = bytemuck::cast_slice(records);
            self.skinned_upload.write(
                queue,
                &self.skinned,
                bytes,
                std::slice::from_ref(&(0..bytes.len())),
            );
            // The passes' kept records are written from here on.
            self.skinned_upload.invalidate_from(bytes.len());
        }
        debug_assert!(
            passes
                .iter()
                .enumerate()
                .all(|(g, p)| p.kind != PassKind::Main || g == 0),
            "PassKind::Main must be registered at most once at pass index 0"
        );
        let previous_uploaded = match previous {
            Previous::Same => {
                let replaced = Self::grow(
                    device,
                    &mut self.previous,
                    &mut self.groups,
                    "culled previous instances",
                    Self::previous_bytes(base as usize),
                    self.max_binding,
                    Self::instance_usage(),
                );
                debug_assert!(
                    !replaced,
                    "Previous::Same passed when previous buffer needed growth"
                );
                if replaced {
                    self.previous_upload.invalidate();
                    self.previous_matches_content = None;
                }
                0
            }
            Previous::Data {
                transforms: prev,
                steady,
            } => {
                debug_assert_eq!(prev.len(), base as usize);
                if Self::grow(
                    device,
                    &mut self.previous,
                    &mut self.groups,
                    "culled previous instances",
                    Self::previous_bytes(base as usize),
                    self.max_binding,
                    Self::instance_usage(),
                ) {
                    self.previous_upload.invalidate();
                    self.previous_matches_content = None;
                }
                let bytes: &[u8] = bytemuck::cast_slice(prev);
                let written = self.previous_upload.write(
                    queue,
                    &self.previous,
                    bytes,
                    std::slice::from_ref(&(0..bytes.len())),
                );
                self.previous_matches_content = steady.then_some(content);
                written
            }
            Previous::Patch { pairs, steady } => {
                let written = self.previous_upload.patch_pairs(
                    queue,
                    &self.previous,
                    pairs,
                    &mut self.patch_scratch,
                );
                self.previous_matches_content = steady.then_some(content);
                written
            }
            Previous::Absent => {
                // Not written this frame: what it holds is not known next time.
                self.previous_upload.invalidate();
                self.previous_matches_content = None;
                0
            }
        };
        // The camera pass's kept ones are written from here on.
        let base_bytes = u64::from(base) * INSTANCE_STRIDE;
        self.previous_upload.invalidate_from(base_bytes as usize);
        if Self::grow(
            device,
            &mut self.batches,
            &mut self.groups,
            "cull batches",
            b as u64 * std::mem::size_of::<BatchGpu>() as u64,
            self.max_binding,
            Self::storage_usage(),
        ) {
            self.held.batches.invalidate();
            self.batches_uploaded_clean = false;
        }
        let scan_bytes = self.scan_words(n, p) * 4;
        let scan_replaced = Self::grow(
            device,
            &mut self.scan,
            &mut self.groups,
            "cull scan",
            scan_bytes,
            self.max_binding,
            Self::storage_usage(),
        );
        if scan_replaced {
            self.primed = false;
        }
        let args_replaced = Self::grow(
            device,
            &mut self.args,
            &mut self.groups,
            "cull draws",
            (args_words + self.scene_args.len() as u64) * 4,
            self.max_binding,
            Self::args_usage(),
        );
        if args_replaced || self.scene_args.is_empty() {
            self.uploaded_scene_args = None;
        }
        if !self.scene_args.is_empty() {
            let offset_words = args_words as usize;
            let same_args = self
                .uploaded_scene_args
                .as_ref()
                .is_some_and(|(w, buf)| *w == offset_words && buf.as_slice() == self.scene_args);
            if !same_args {
                crate::traffic::write_buffer(
                    queue,
                    &self.args,
                    args_words * 4,
                    bytemuck::cast_slice(&self.scene_args),
                );
                match &mut self.uploaded_scene_args {
                    Some((w, buf)) => {
                        *w = offset_words;
                        buf.clone_from(&self.scene_args);
                    }
                    None => {
                        self.uploaded_scene_args = Some((offset_words, self.scene_args.clone()));
                    }
                }
            }
        }
        // The camera pass's words follow the counts: the cull record's
        // (cull_record.rs), which a publish build does not keep.
        let seen = if cfg!(feature = "publish") { 0 } else { n };
        let count_bytes = (args_words + seen as u64) * 4;
        let readback_size = count_bytes.next_power_of_two().max(256);
        // A readback too small for this frame's counts is replaced once it
        // is free; one in flight keeps its frame's counts (its layout says
        // how many words it holds) until they are read.
        self.readbacks
            .retain(|r| r.layout.is_some() || r.buffer.size() >= count_bytes);
        while self.readbacks.len() < READBACKS {
            self.readbacks.push(Readback {
                buffer: buffer(
                    device,
                    "cull counts",
                    readback_size,
                    wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
                ),
                mapped: Arc::new(Mutex::new(None)),
                layout: None,
                unmapped: false,
                applied: GpuCounts::default(),
            });
        }

        // Uploads: of the transforms, only the blocks that changed (the
        // compute writes its outputs after them, never over them).
        if instances_replaced {
            self.upload.invalidate();
            self.uploaded_content = None;
            self.uploaded_serial = None;
        }
        // The static prefix is tracked independently from the skinned tail so
        // dynamic skinned characters never invalidate or copy static instances.
        let held = self.uploaded_content == Some(content);
        let static_bytes: &[u8] = bytemuck::cast_slice(transforms);
        let mut uploaded = previous_uploaded
            + if held
                || (!instances_replaced
                    && self.uploaded_serial == Some(update_serial)
                    && self.upload.is_known(static_bytes.len()))
            {
                0
            } else if !instances_replaced
                && self.uploaded_serial == Some(update_serial.wrapping_sub(1))
                && let Some(slots) = changed
            {
                self.upload.write_slots(
                    queue,
                    &self.instances,
                    static_bytes,
                    INSTANCE_STRIDE as usize,
                    slots,
                )
            } else {
                self.upload.write(
                    queue,
                    &self.instances,
                    static_bytes,
                    std::slice::from_ref(&(0..static_bytes.len())),
                )
            };
        self.uploaded_content = Some(content);
        self.uploaded_serial = Some(update_serial);
        if ns > 0 {
            let skinned_bytes: &[u8] = bytemuck::cast_slice(&self.skinned_boxes);
            crate::traffic::write_buffer(queue, &self.instances, base_bytes, skinned_bytes);
            uploaded += skinned_bytes.len() as u64;
        }
        // The skinned boxes and every pass's kept copies are written from here
        // on: a longer frame after this one uploads what they covered.
        self.upload.invalidate_from(base_bytes as usize);
        self.uploaded = uploaded;
        let sb_key = (
            batch_key.0,
            batch_key.1,
            batch_key.2,
            batch_key.3,
            static_batch_count,
        );
        let static_changed = self.static_batches_key != Some(sb_key);
        if static_changed {
            self.static_batch_table.clear();
            self.static_batch_table.reserve(static_batch_count);
            for x in &batches[..static_batch_count] {
                let m = &materials[x.material];
                let (c, e) = meshes[x.mesh].bounds.unwrap_or_default();
                let (c, e, r) = match &meshes[x.mesh].compact {
                    Some((_, dq)) if x.compact => dq.unit_bounds(c, e),
                    _ => (c, e, e.length()),
                };
                self.static_batch_table.push(BatchGpu {
                    first: x.first,
                    count: x.count,
                    index_count: meshes[x.mesh].index_count,
                    flags: (x.transparent as u32 * TRANSPARENT)
                        | ((m.occluder && !x.reveal) as u32 * OCCLUDER)
                        | (x.shader.is_none() as u32 * OCCLUDABLE)
                        | (x.foliage as u32 * FOLIAGE)
                        | (!x.cast as u32 * NO_CAST),
                    bounds: [c.x, c.y, c.z, r],
                    extent: [e.x, e.y, e.z],
                    layers: x.layers,
                });
            }
            self.static_batches_key = Some(sb_key);
            self.batches_uploaded_clean = false;
        }
        if batches.len() == static_batch_count {
            if !self.batches_uploaded_clean {
                self.held.batches.write_all(
                    queue,
                    &self.batches,
                    bytemuck::cast_slice(&self.static_batch_table),
                );
                self.batches_uploaded_clean = true;
            }
        } else {
            self.batch_table_scratch.clear();
            self.batch_table_scratch
                .extend_from_slice(&self.static_batch_table);
            for x in &batches[static_batch_count..] {
                self.batch_table_scratch.push(BatchGpu {
                    first: x.first,
                    count: x.count,
                    index_count: meshes[x.mesh].index_count,
                    flags: SKINNED
                        | (x.shader.is_none() as u32 * OCCLUDABLE)
                        | (!x.cast as u32 * NO_CAST),
                    bounds: [0.0, 0.0, 0.0, 3f32.sqrt()],
                    extent: [1.0; 3],
                    layers: x.layers,
                });
            }
            self.held.batches.write_all(
                queue,
                &self.batches,
                bytemuck::cast_slice(&self.batch_table_scratch),
            );
            self.batches_uploaded_clean = false;
        }
        self.held.view.write_all(
            queue,
            &self.view,
            bytemuck::cast_slice(&view_proj.to_cols_array()),
        );
        self.occlusion = occlusion;
        self.clusters_occlude = clusters_occlude && !occlusion;
        if self.clusters_occlude {
            self.ensure_pyramid(device, width, height, occluder_samples);
        }
        let pyramid = self.pyramid.as_ref().filter(|_| occlusion);
        // Pyramid levels 0: the camera pass tests no occlusion.
        let levels = pyramid.map_or(0, |x| x.levels);
        let main: Vec<usize> = (0..p)
            .filter(|&g| passes[g].kind == PassKind::Main)
            .collect();
        let others: Vec<usize> = (0..p)
            .filter(|&g| passes[g].kind != PassKind::Main)
            .collect();
        // The pass table: the other passes' stage first, the camera's
        // after; each stage reads its own from `motion.y`.
        let table: Vec<PassGpu> = others
            .iter()
            .chain(&main)
            .map(|&g| {
                let pass = &passes[g];
                let planes = tested(&pass.planes);
                let mut gpu: PassGpu = bytemuck::Zeroable::zeroed();
                for (i, plane) in planes.iter().enumerate() {
                    gpu.planes[i] = plane.to_array();
                }
                gpu.info = [pass.kind.code(), planes.len() as u32, g as u32, pass.layers];
                gpu
            })
            .collect();
        if Self::grow(
            device,
            &mut self.passes,
            &mut self.groups,
            "cull passes",
            std::mem::size_of_val(table.as_slice()) as u64,
            self.max_binding,
            Self::storage_usage(),
        ) {
            self.held.passes.invalidate();
        }
        self.held
            .passes
            .write_all(queue, &self.passes, bytemuck::cast_slice(&table));
        for (stage, ((buffer, held), (which, base))) in self
            .params
            .iter()
            .zip(&mut self.held.params)
            .zip([(&others, 0), (&main, others.len())])
            .enumerate()
        {
            if !which.is_empty() {
                let scatter_previous = stage == 1 && !matches!(previous, Previous::Absent);
                let params = Params {
                    counts: [
                        n,
                        b,
                        if self.scene_args.is_empty() {
                            0
                        } else {
                            args_words as u32
                        },
                        p as u32,
                    ],
                    sizes: [blocks, levels, width, height],
                    motion: [
                        (scatter_previous as u32) | ((self.first_instance as u32) << 1),
                        base as u32,
                        skinned_from as u32,
                        ns,
                    ],
                    view_proj: view_proj.to_cols_array_2d(),
                };
                held.write_all(queue, buffer, bytemuck::bytes_of(&params));
            }
        }
        if self.groups.is_none() {
            let group = |params: &wgpu::Buffer| {
                device.create_bind_group(&wgpu::BindGroupDescriptor {
                    label: Some("cull"),
                    layout: &self.layout,
                    entries: &[
                        wgpu::BindGroupEntry {
                            binding: 0,
                            resource: params.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 1,
                            resource: self.instances.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 2,
                            resource: self.batches.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 3,
                            resource: self.scan.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 4,
                            resource: self.args.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 5,
                            resource: wgpu::BindingResource::TextureView(
                                self.pyramid.as_ref().map_or(&self.no_pyramid, |x| &x.full),
                            ),
                        },
                        wgpu::BindGroupEntry {
                            binding: 6,
                            resource: self.previous.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 7,
                            resource: self.passes.as_entire_binding(),
                        },
                        wgpu::BindGroupEntry {
                            binding: 8,
                            resource: self.skinned.as_entire_binding(),
                        },
                    ],
                })
            };
            self.groups = Some([group(&self.params[0]), group(&self.params[1])]);
        }
        let groups = self.groups.as_ref().expect("made above");

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("cull"),
        });
        // The inside and hidden counters and the crowds' start at zero.
        encoder.clear_buffer(
            &self.args,
            p as u64 * b as u64 * 20,
            Some((p as u64 + b as u64 + CROWD_COUNT_WORDS) * 4),
        );
        let run = |pass: &mut wgpu::ComputePass, group: &wgpu::BindGroup, stage_passes: u32| {
            // Crowds use the counters above even with no mesh batches. A zero-work
            // dispatch would still validate the empty array as a full BatchGpu.
            if b == 0 {
                return;
            }
            pass.set_bind_group(0, group, &[]);
            self.stages.wait().run(pass, blocks, stage_passes);
        };
        let mut occluder_draws = 0;
        if let Some(pyramid) = pyramid {
            if !others.is_empty() {
                let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                    label: Some("cull: shadows, reflection, occluders"),
                    timestamp_writes: None,
                });
                run(&mut pass, &groups[0], others.len() as u32);
            }
            let occluders = passes.iter().position(|x| x.kind == PassKind::Occluders);
            // The occluders' draws: their args copied for them first
            // ([`Self::per_draw`]), the draws after in this command buffer.
            let occluder_batches: Vec<usize> = occluders.map_or_else(Vec::new, |g| {
                let seen = tested(&passes[g].planes);
                (0..batches.len())
                    .filter(|&i| {
                        let x = &batches[i];
                        !skinned_batch(i)
                            && !x.simulated
                            && !meshes[x.mesh].simulated
                            && materials[x.material].occluder
                            && !x.reveal
                            && x.reaches(seen)
                    })
                    .collect()
            });
            if let (Some(g), Some(own)) = (occluders, &self.per_draw) {
                for &i in &occluder_batches {
                    let d = (g as u32 * b + i as u32) as u64;
                    own.copy_now(&mut encoder, &self.args, d * 20, d as usize);
                }
            }
            {
                let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("occluder depth"),
                    color_attachments: &[],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: &pyramid.depth,
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Clear(crate::frame::projection::DEPTH_CLEAR),
                            store: wgpu::StoreOp::Store,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                if let Some(g) = occluders {
                    pass.set_bind_group(0, &self.view_group, &[]);
                    let mut kind = None;
                    let mut mesh_bound: Option<(usize, bool)> = None;
                    let mdi = self.first_instance
                        && device
                            .features()
                            .contains(wgpu::Features::MULTI_DRAW_INDIRECT_COUNT);
                    if self.first_instance {
                        pass.set_vertex_buffer(1, self.pass_instances_slice(g as u32));
                    }
                    let waits = crate::deferred::waits();
                    let mut k = 0;
                    while k < occluder_batches.len() {
                        let i = occluder_batches[k];
                        let x = &batches[i];
                        if kind != Some((x.faces, x.compact)) {
                            let p = &self.depth_pipelines[&(x.faces, x.compact, occluder_samples)];
                            let Some(pipe) = (if waits { Some(p.wait()) } else { p.poll() }) else {
                                k += 1;
                                continue;
                            };
                            pass.set_pipeline(pipe);
                            kind = Some((x.faces, x.compact));
                        }
                        let mesh = &meshes[x.mesh];
                        if mesh_bound != Some((x.mesh, x.compact)) {
                            pass.set_vertex_buffer(0, mesh.position_slice(x.compact));
                            pass.set_index_buffer(mesh.index_slice(), wgpu::IndexFormat::Uint32);
                            mesh_bound = Some((x.mesh, x.compact));
                        }
                        if !self.first_instance {
                            let start = self.region(g as u32, x.first) as u64 * INSTANCE_STRIDE;
                            pass.set_vertex_buffer(
                                1,
                                self.instances
                                    .slice(start..start + x.count as u64 * INSTANCE_STRIDE),
                            );
                        }
                        // A run of neighbouring batches of the same kind
                        // and mesh: one multi-draw.
                        let mut run_len = 1u32;
                        if mdi {
                            while let Some(&next_idx) = occluder_batches.get(k + run_len as usize) {
                                let nx = &batches[next_idx];
                                if next_idx == i + run_len as usize
                                    && nx.faces == x.faces
                                    && nx.compact == x.compact
                                    && nx.mesh == x.mesh
                                {
                                    run_len += 1;
                                } else {
                                    break;
                                }
                            }
                        }
                        let (args, at) = match &self.per_draw {
                            Some(own) => (own.copied((g as u32 * b + i as u32) as usize), 0),
                            None => (&self.args, self.draw_offset(g as u32, i as u32)),
                        };
                        if run_len > 1 {
                            pass.multi_draw_indexed_indirect(args, at, run_len);
                        } else {
                            pass.draw_indexed_indirect(args, at);
                        }
                        occluder_draws += 1;
                        k += run_len as usize;
                    }
                }
            }
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cull: depth pyramid, camera"),
                timestamp_writes: None,
            });
            self.build_pyramid(&mut pass, pyramid);
            if !main.is_empty() {
                run(&mut pass, &groups[1], main.len() as u32);
            }
        } else {
            // No occluders: both stages in one pass, the camera's against
            // its frustum alone.
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("cull: every pass, frustum only"),
                timestamp_writes: None,
            });
            if !others.is_empty() {
                run(&mut pass, &groups[0], others.len() as u32);
            }
            if !main.is_empty() {
                run(&mut pass, &groups[1], main.len() as u32);
            }
        }
        if let (true, Some(own)) = (eager_copies, &self.per_draw) {
            for g in (0..p).filter(|&g| passes[g].kind != PassKind::Occluders) {
                for d in g as u32 * b..(g as u32 + 1) * b {
                    own.copy_now(&mut encoder, &self.args, d as u64 * 20, d as usize);
                }
            }
        }
        self.primed |= !main.is_empty();
        // The counts, when asked for and a readback is free.
        let layout = CountLayout {
            frame,
            batches: b,
            kinds: passes.iter().map(|x| x.kind).collect(),
            // A pass that counts some batches counts the skinned ones it
            // draws too (all of them: they are never in a static cache).
            counted: passes
                .iter()
                .map(|x| {
                    x.counted.clone().map(|mut c| {
                        c.extend(self.skinned_base_batch..b);
                        c
                    })
                })
                .collect(),
            triangles: batches
                .iter()
                .map(|x| (meshes[x.mesh].index_count / 3) as u64)
                .collect(),
            // The camera pass's opaque instances on its layers, and every
            // skinned one (the CPU path culls them all).
            opaque: {
                let main_layers = passes
                    .iter()
                    .find(|p| p.kind == PassKind::Main)
                    .map(|p| p.layers);
                batches
                    .iter()
                    .enumerate()
                    .filter(|&(i, x)| {
                        (!x.transparent || skinned_batch(i))
                            && main_layers.is_some_and(|layers| x.layers & layers != 0)
                    })
                    .map(|(_, x)| x.count)
                    .sum()
            },
            seen: if main.is_empty() { 0 } else { seen },
        };
        self.copy = copy_counts;
        self.last = Some((layout, stats_given));
        self.all_batches_scratch = all_batches;
        (encoder.finish(), occluder_draws)
    }
}
