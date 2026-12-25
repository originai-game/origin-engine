//! Prepass render pass.

use super::*;

pub(super) struct PrepassPlan<'f> {
    pub(super) object_space: bool,
    pub(super) frame_bind_group: &'f wgpu::BindGroup,
    pub(super) fx_group: &'f wgpu::BindGroup,
    pub(super) main_list: &'f DrawList,
    pub(super) culled_gpu: Option<&'f cull_gpu::GpuCulling>,
    pub(super) object_motion: bool,
    pub(super) batches: &'f [Batch],
    pub(super) skinned_visible: &'f [Batch],
    pub(super) prepass_skinned: &'f [Option<&'f wgpu::RenderPipeline>],
    pub(super) terrain_indices: Option<&'f wgpu::Buffer>,
    pub(super) terrain_draws: &'f [terrain::TerrainDraw],
    pub(super) view_frustum: &'f Frustum,
    pub(super) scatter_batches: &'f scatter::ScatterBatches,
    /// Where the crowds' cards come from in this pass.
    pub(super) cards: crowd_card::CardSource<'f>,
    pub(super) grass_frame: &'f blades::GrassFrame,
}

/// Binds every instance GPU culling's pass `g` kept, now and (`moved`) as
/// it was last frame.
fn bind_kept(p: &mut impl Encode, gc: &cull_gpu::GpuCulling, g: u32, moved: bool) {
    p.set_vertex_buffer(1, gc.pass_instances_slice(g));
    p.set_vertex_buffer(
        2,
        if moved {
            gc.pass_previous_slice(g)
        } else {
            gc.pass_instances_slice(g)
        },
    );
}

impl Renderer {
    pub(super) fn encode_prepass(&self, plan: &PrepassPlan<'_>, cx: &mut EncodeCx<'_, '_>) {
        let &PrepassPlan {
            object_space,
            frame_bind_group,
            fx_group,
            main_list,
            culled_gpu,
            object_motion,
            batches,
            skinned_visible,
            prepass_skinned,
            terrain_indices,
            terrain_draws,
            view_frustum,
            scatter_batches,
            cards,
            grass_frame,
        } = plan;
        let (ctx, encoder, stats) = (cx.ctx, &mut *cx.encoder, &mut *cx.stats);
        // The main pass goes on in a single-sampled prepass's depth
        // (post::shares_prepass_depth): every pass over it keeps it.
        let kept_depth = if self.samples == 1 {
            wgpu::StoreOp::Store
        } else {
            wgpu::StoreOp::Discard
        };
        // The water's prepass draws its bodies over this depth next
        // (pass_water.rs).
        let water_after = self.graph.order().contains(&FramePass::WaterPrepass);
        // The outline ids and the motion depth are stored only for a pass
        // that reads them this frame (the outlines and stylise lines; TAA,
        // the upscalers and motion blur): a tiled GPU then never writes
        // them out.
        // A serial frame draws each class of draw in a render pass of its
        // own (as the main pass's, pass_main.rs): the record reads the
        // prepass's cost by what it draws. Subsequent serial sub-passes reopen
        // with LoadOp::Load, so attachments must be stored while serial is on.
        let serial = super::settings::gpu_serial(self.temporal.frame_index);
        // When `WaterPrepass` follows, it only preserves `OutlineId`/`MotionDepth`
        // if a pass *after* `WaterPrepass` reads them; checking `Prepass` directly
        // would treat `WaterPrepass`'s own read as a consumer and force Store.
        let check_after = if water_after {
            FramePass::WaterPrepass
        } else {
            FramePass::Prepass
        };
        let outline_used = self.graph.used_after(check_after, GraphTarget::OutlineId);
        let motion_used = self.graph.used_after(check_after, GraphTarget::MotionDepth);
        let attachment = |view, clear: f64, store| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: clear,
                        g: 0.0,
                        b: 0.0,
                        a: 0.0,
                    }),
                    store,
                },
            })
        };
        let begin =
            |encoder: &mut crate::Encoder, first: bool, keep_aux: bool, label: &'static str| {
                let attachment = |view, clear: f64, store| {
                    let mut a = attachment(view, clear, store);
                    if let (false, Some(a)) = (first, a.as_mut()) {
                        a.ops.load = wgpu::LoadOp::Load;
                    }
                    a
                };
                let aux_store = |used: bool| {
                    if serial || keep_aux || used {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    }
                };
                encoder
                    .begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some(label),
                        color_attachments: &[
                            attachment(
                                self.graph.view(GraphTarget::GBuffer),
                                0.0,
                                wgpu::StoreOp::Store,
                            ),
                            attachment(
                                self.graph.view(GraphTarget::LinDepth),
                                post::FAR_DEPTH as f64,
                                wgpu::StoreOp::Store,
                            ),
                            attachment(
                                self.graph.view(GraphTarget::OutlineId),
                                0.0,
                                aux_store(outline_used),
                            ),
                            attachment(
                                self.graph.view(GraphTarget::MotionDepth),
                                0.0,
                                aux_store(motion_used),
                            ),
                        ],
                        depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                            view: self.graph.view(post::prepass_depth(self.samples)),
                            depth_ops: Some(wgpu::Operations {
                                load: if first {
                                    wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR)
                                } else {
                                    wgpu::LoadOp::Load
                                },
                                // Stylise's object pass tests against it, and the main
                                // pass goes on in it (post::shares_prepass_depth).
                                store: if serial || object_space || water_after {
                                    wgpu::StoreOp::Store
                                } else {
                                    kept_depth
                                },
                            }),
                            stencil_ops: None,
                        }),
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    })
                    .forget_lifetime()
            };
        let mut p = begin(
            encoder,
            true,
            scatter_batches.split_depth,
            if serial { "prepass: opaque" } else { "prepass" },
        );
        p.set_bind_group(0, frame_bind_group, &[]);
        p.set_bind_group(2, fx_group, &[]);
        macro_rules! part {
            ($label:literal) => {
                if serial {
                    drop(p);
                    self.serial_cut(encoder);
                    p = begin(encoder, false, true, $label);
                    p.set_bind_group(0, frame_bind_group, &[]);
                    p.set_bind_group(2, fx_group, &[]);
                }
            };
        }
        let instances = match (main_list.indirect, culled_gpu) {
            (Some(_), Some(gc)) => &gc.instances,
            _ => &self.rw.instances.instance_buffer,
        };
        // Last frame's transforms laid out as `instances`: GPU culling's
        // own (its camera pass compacts them), or the CPU path's.
        let prev = match (object_motion, main_list.indirect, culled_gpu) {
            (false, ..) => instances,
            (true, Some(_), Some(gc)) => &gc.previous,
            (true, ..) => &self.rw.instances.prev_instance_buffer,
        };
        // Each part plays from its render bundle while its draws repeat
        // (gpu/bundle.rs), as the main pass's do (pass_main.rs).
        let target = Target::of(
            &[
                Some(self.graph.view(GraphTarget::GBuffer)),
                Some(self.graph.view(GraphTarget::LinDepth)),
                Some(self.graph.view(GraphTarget::OutlineId)),
                Some(self.graph.view(GraphTarget::MotionDepth)),
            ],
            Some((self.graph.view(post::prepass_depth(self.samples)), false)),
        );
        macro_rules! bundled {
            ($part:literal, |$d:ident| $draw:expr) => {{
                if !self.rw.bundles.supported() {
                    let $d = &mut p;
                    $d.set_bind_group(0, frame_bind_group, &[]);
                    $d.set_bind_group(2, fx_group, &[]);
                    let out = $draw;
                    crate::gpu::bundle::Played::Direct.count(stats);
                    out
                } else {
                    let (out, played) = self.rw.bundles.play(
                        &self.device,
                        &mut p,
                        ($part, 0),
                        &target,
                        self.temporal.frame_index,
                        |$d| {
                            $d.set_bind_group(0, frame_bind_group, &[]);
                            $d.set_bind_group(2, fx_group, &[]);
                            $draw
                        },
                    );
                    played.count(stats);
                    out
                }
            }};
        }
        stats.prepass_draws += bundled!("prepass: instances", |p| {
            let mut current = None;
            let pass_wide = match (main_list.indirect, culled_gpu) {
                (Some(g), Some(gc)) if gc.uses_first_instance() => {
                    bind_kept(p, gc, g, object_motion);
                    true
                }
                _ => false,
            };
            let mut bound = Bound::default();
            let mut submissions = 0;
            let mut idx = 0;
            while idx < main_list.ranges.len() {
                let ranges = &main_list.ranges[idx..];
                let (b, first, count) = ranges[0];
                let batch = &batches[b as usize];
                if pass_wide
                    && let (Some(g), Some(gc)) = (main_list.indirect, culled_gpu)
                    && let Some(at) = gc.scene_offset(g, b)
                    && let Some(bt) = &self.lit.bindless
                    && let Some(pipe) = bt.prepass(batch.faces, self.frame_features)
                {
                    p.set_pipeline(pipe);
                    current = None;
                    if Bound::set(&mut bound.material, (usize::MAX, false, false)) {
                        p.set_bind_group(1, bt.bind_group().expect("planned scene draw"), &[]);
                    }
                    let slab_id = self.rw.cache.meshes[batch.mesh]
                        .slab
                        .expect("planned scene draw");
                    let slab = self
                        .rw
                        .cache
                        .mesh_allocator
                        .as_ref()
                        .expect("planned scene draw")
                        .slab(slab_id);
                    if Bound::set(&mut bound.vertices, BoundVertex::Slab(slab_id, false)) {
                        p.set_vertex_buffer(0, slab.vertices.buffer.slice(..));
                    }
                    if Bound::set(&mut bound.indices, BoundIndex::Slab(slab_id)) {
                        p.set_index_buffer(
                            slab.indices.buffer.slice(..),
                            wgpu::IndexFormat::Uint32,
                        );
                    }
                    let run = Bound::scene_run(
                        ranges,
                        batches,
                        &self.rw.cache.meshes,
                        at,
                        |id| gc.scene_offset(g, id),
                        false,
                    );
                    p.multi_draw_indexed_indirect(&gc.args, at, run);
                    submissions += 1;
                    idx += run as usize;
                    continue;
                }
                idx += 1;
                let key = (
                    batch.faces,
                    batch.shader,
                    batch.lean,
                    batch.dissolve,
                    batch.compact,
                    batch.array,
                    self.rw.cache.meshes[batch.mesh].simulated,
                );
                if current != Some(key) {
                    let Some(pipe) = self.prepass_pipeline_of(batch, false) else {
                        continue;
                    };
                    p.set_pipeline(pipe);
                    current = Some(key);
                }
                submissions += 1;
                if Bound::set(&mut bound.material, (batch.material, false, batch.array)) {
                    let m = &self.rw.cache.materials[batch.material];
                    p.set_bind_group(1, m.array.as_ref().unwrap_or(&m.bind_group), &[]);
                }
                let mesh = &self.rw.cache.meshes[batch.mesh];
                if Bound::set(
                    &mut bound.vertices,
                    BoundVertex::Mesh(batch.mesh, batch.compact, false),
                ) {
                    p.set_vertex_buffer(0, mesh.vertex_slice(batch.compact));
                    if let Some(previous) = self.rw.cache.previous_vertices(batch.mesh) {
                        p.set_vertex_buffer(3, previous.slice(..));
                    }
                }
                if !pass_wide {
                    let start = first as u64 * INSTANCE_STRIDE;
                    let end = start + count as u64 * INSTANCE_STRIDE;
                    p.set_vertex_buffer(1, instances.slice(start..end));
                    p.set_vertex_buffer(
                        2,
                        match (object_motion, main_list.indirect, culled_gpu) {
                            (true, Some(g), Some(gc)) => {
                                gc.pass_previous_range(g, batch.first, count)
                            }
                            _ => prev.slice(start..end),
                        },
                    );
                }
                if Bound::set(&mut bound.indices, BoundIndex::Mesh(batch.mesh)) {
                    p.set_index_buffer(mesh.index_slice(), wgpu::IndexFormat::Uint32);
                }
                if let Some(blocks) = main_list.blocks_of(b) {
                    if let (Some(g), Some(gc)) = (main_list.indirect, culled_gpu) {
                        let current = gc.sorted_instances_range(batch.first, batch.count);
                        let before = if object_motion {
                            gc.sorted_previous_range(batch.first, batch.count)
                        } else {
                            current
                        };
                        p.set_vertex_buffer(1, current);
                        p.set_vertex_buffer(2, before);
                        draw_list::draw_blocks(p, blocks, batch.count);
                        if pass_wide {
                            bind_kept(p, gc, g, object_motion);
                        }
                    } else {
                        draw_list::draw_blocks(p, blocks, count);
                    }
                    continue;
                }
                match (main_list.indirect, culled_gpu) {
                    (Some(g), Some(gc)) => {
                        let (args, at) = gc.draw_args(g, b);
                        p.draw_indexed_indirect(args, at)
                    }
                    _ => p.draw_indexed(0..mesh.index_count, 0, 0..count),
                }
            }
            submissions
        });
        part!("prepass: meshlets");
        if let Some(m) = self
            .rw
            .visibility
            .meshlet
            .as_ref()
            .filter(|m| !m.frame.is_empty())
        {
            stats.prepass_draws += bundled!("prepass: meshlets", |p| {
                let material = |b: &Batch| &self.rw.cache.materials[b.material].bind_group;
                m.draw(p, batches, 0, None, self.frame_features, material)
                    + m.draw_resolve(p, batches, true, self.frame_features, material)
            });
        }
        part!("prepass: skinned");
        stats.prepass_draws += bundled!("prepass: skinned", |p| ctx.draw_skinned(
            p,
            skinned_visible,
            false,
            1,
            3,
            prepass_skinned,
            None,
            main_list.indirect,
        ));
        if self.world.mesh_snow.active() {
            part!("prepass: mesh snow");
            bundled!("prepass: mesh snow", |d| self
                .world
                .mesh_snow
                .draw(d, mesh_snow::Draw::Depth));
            stats.prepass_draws += 1;
        }
        part!("prepass: terrain");
        if let Some(indices) = terrain_indices
            && let Some(t) = self.world.terrain.get()
        {
            let (n, _) = bundled!("prepass: terrain", |p| {
                p.set_bind_group(3, self.world.terrain_fx.group(true), &[]);
                let prepass = terrain::TerrainPass::Prepass;
                terrain::draw_levels(p, terrain_draws, t.passes(), indices, prepass, view_frustum)
            });
            stats.prepass_draws += n;
        }
        part!("prepass: scatter");
        if let Some(x) = self.world.scatter.get() {
            let (n, _) = bundled!("prepass: scatter", |p| x.draw(
                p,
                scatter::ScatterPass::Prepass,
                scatter_batches,
                |m| ctx.scatter_material(m),
                |m| ctx.scatter_mesh(m),
                |c, r| view_frustum.intersects_sphere(c, r),
                Some(fx_group),
                if scatter_batches.split_depth {
                    scatter::ScatterView::Foreground
                } else {
                    scatter::ScatterView::Camera
                },
                false,
                None,
                cards,
            ));
            stats.prepass_draws += n;
            if scatter_batches.split_depth {
                drop(p);
                let snapshot = x.cull.as_ref().unwrap().foreground(
                    &self.device,
                    encoder,
                    self.graph.view(GraphTarget::LinDepth),
                );
                let depth = x.card_depth_group(&self.device, snapshot);
                p = begin(
                    encoder,
                    false,
                    false,
                    if serial {
                        "prepass: background"
                    } else {
                        "prepass"
                    },
                );
                let (n, _) = bundled!("prepass: background", |p| x.draw(
                    p,
                    scatter::ScatterPass::Prepass,
                    scatter_batches,
                    |m| ctx.scatter_material(m),
                    |m| ctx.scatter_mesh(m),
                    |c, r| view_frustum.intersects_sphere(c, r),
                    Some(fx_group),
                    scatter::ScatterView::Background,
                    true,
                    depth.as_ref(),
                    cards,
                ));
                stats.prepass_draws += n;
            }
        }
        part!("prepass: grass");
        if let Some(x) = self.world.grass.get() {
            stats.prepass_draws += bundled!("prepass: grass", |p| x.draw(
                p,
                blades::GrassPass::Prepass,
                grass_frame,
                Some(fx_group),
                f32::INFINITY,
            ));
        }
        stats.draw_calls += stats.prepass_draws;
        drop(p);
        if let Some(object) = self
            .prepass
            .stylise_object
            .as_ref()
            .filter(|_| object_space)
        {
            // Stylise's object pass (stylise_object.rs): the
            // prepass's instances again, against its depth.
            let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("stylise object"),
                color_attachments: &[attachment(
                    self.graph.view(GraphTarget::ObjectSpace),
                    0.0,
                    wgpu::StoreOp::Store,
                )],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.graph.view(post::prepass_depth(self.samples)),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        // The water's prepass tests against it.
                        store: if water_after {
                            wgpu::StoreOp::Store
                        } else {
                            kept_depth
                        },
                    }),
                    stencil_ops: None,
                }),
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            p.set_bind_group(0, frame_bind_group, &[]);
            p.set_bind_group(2, fx_group, &[]);
            let mut side = None;
            let pass_wide = match (main_list.indirect, culled_gpu) {
                (Some(g), Some(gc)) if gc.uses_first_instance() => {
                    p.set_vertex_buffer(1, gc.pass_instances_slice(g));
                    true
                }
                _ => false,
            };
            let mut bound = Bound::default();
            for &(b, first, count) in &main_list.ranges {
                let batch = &batches[b as usize];
                let Some(pipeline) = object.pipeline(batch.faces, false) else {
                    continue;
                };
                if side != Some(batch.faces) {
                    p.set_pipeline(pipeline);
                    side = Some(batch.faces);
                }
                if Bound::set(&mut bound.material, (batch.material, false, false)) {
                    p.set_bind_group(1, &self.rw.cache.materials[batch.material].bind_group, &[]);
                }
                let mesh = &self.rw.cache.meshes[batch.mesh];
                if Bound::set(
                    &mut bound.vertices,
                    BoundVertex::Mesh(batch.mesh, false, false),
                ) {
                    p.set_vertex_buffer(0, mesh.vertex_slice(false));
                }
                if !pass_wide {
                    let start = first as u64 * INSTANCE_STRIDE;
                    let end = start + count as u64 * INSTANCE_STRIDE;
                    p.set_vertex_buffer(1, instances.slice(start..end));
                }
                if Bound::set(&mut bound.indices, BoundIndex::Mesh(batch.mesh)) {
                    p.set_index_buffer(mesh.index_slice(), wgpu::IndexFormat::Uint32);
                }
                match (main_list.indirect, culled_gpu) {
                    (Some(g), Some(gc)) => {
                        let (args, at) = gc.draw_args(g, b);
                        p.draw_indexed_indirect(args, at)
                    }
                    _ => p.draw_indexed(0..mesh.index_count, 0, 0..count),
                }
                stats.draw_calls += 1;
            }
            let skinned: Vec<Option<&wgpu::RenderPipeline>> = skinned_visible
                .iter()
                .map(|b| object.pipeline(b.faces, true))
                .collect();
            stats.draw_calls += ctx.draw_skinned(
                &mut p,
                skinned_visible,
                false,
                1,
                3,
                &skinned,
                None,
                main_list.indirect,
            );
        }
    }
}

pub(super) struct PrepassPass;

impl Pass for PrepassPass {
    /// Three colour targets: normals and velocity, linear depth, outline ids.
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Prepass,
        name: "prepass",
        needs: Caps::MRT,
    };
    type State = PrepassState;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    /// What the frame's shared stages made for it, in a frame that draws
    /// a prepass (effects.rs).
    type BindIn<'f> = Option<PrepassPlan<'f>>;
    type Plan<'f> = PrepassPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.prepass
    }

    fn bind<'f>(
        _: &'f Renderer,
        _: &'f mut (),
        plan: Option<PrepassPlan<'f>>,
    ) -> Option<PrepassPlan<'f>> {
        plan
    }

    fn needs(plan: &PrepassPlan<'_>) -> Caps {
        if plan.scatter_batches.split_depth {
            Caps::COMPUTE
        } else {
            Caps::NONE
        }
    }

    fn encode<'f>(
        _: &Self::State,
        plan: &PrepassPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        cx.ctx.r.encode_prepass(plan, cx);
    }
}
