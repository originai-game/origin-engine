//! Prepass render pass.

use super::*;

pub(super) struct PrepassPlan<'f> {
    pub(super) water_draws: &'f [water::WaterDraw],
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
    pub(super) cards: scatter::CardSource<'f>,
    pub(super) grass_frame: &'f grass::GrassFrame,
}

impl Renderer {
    pub(super) fn encode_prepass(&self, plan: &PrepassPlan<'_>, cx: &mut EncodeCx<'_, '_>) {
        let &PrepassPlan {
            water_draws,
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
        // The water's surfaces for the AO and the volumetric fog (water.rs `draw_ao_depth`), drawn after the
        // prepass against it.
        let front_depth = self
            .graph
            .try_view("front-depth")
            .filter(|_| !water_draws.is_empty());
        // The outline ids and the motion depth are stored only for a pass
        // that reads them this frame (the outlines and stylise lines; TAA,
        // the upscalers and motion blur): a tiled GPU then never writes
        // them out.
        let stored = |name| {
            if self.graph.used_after(FramePass::Prepass, name) {
                wgpu::StoreOp::Store
            } else {
                wgpu::StoreOp::Discard
            }
        };
        let (outline_store, motion_store) = (stored("outline-id"), stored("motion-depth"));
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
        // A serial frame draws each class of draw in a render pass of its
        // own (as the main pass's, pass_main.rs): the record reads the
        // prepass's cost by what it draws.
        let serial = super::settings::gpu_serial(self.frame_index);
        let begin = |encoder: &mut crate::Encoder, first: bool, label: &'static str| {
            let attachment = |view, clear: f64, store| {
                let mut a = attachment(view, clear, store);
                if let (false, Some(a)) = (first, a.as_mut()) {
                    a.ops.load = wgpu::LoadOp::Load;
                }
                a
            };
            encoder
                .begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some(label),
                    color_attachments: &[
                        attachment(self.graph.view("gbuffer"), 0.0, wgpu::StoreOp::Store),
                        attachment(
                            self.graph.view("lindepth"),
                            post::FAR_DEPTH as f64,
                            wgpu::StoreOp::Store,
                        ),
                        attachment(self.graph.view("outline-id"), 0.0, outline_store),
                        attachment(self.graph.view("motion-depth"), 0.0, motion_store),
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
                            store: if serial || object_space || front_depth.is_some() {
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
            if serial { "prepass: opaque" } else { "prepass" },
        );
        p.set_bind_group(0, frame_bind_group, &[]);
        p.set_bind_group(2, fx_group, &[]);
        macro_rules! part {
            ($label:literal) => {
                if serial {
                    drop(p);
                    self.serial_cut(encoder);
                    p = begin(encoder, false, $label);
                    p.set_bind_group(0, frame_bind_group, &[]);
                    p.set_bind_group(2, fx_group, &[]);
                }
            };
        }
        let instances = match (main_list.indirect, culled_gpu) {
            (Some(_), Some(gc)) => &gc.instances,
            _ => &self.instances.instance_buffer,
        };
        // Last frame's transforms laid out as `instances`: GPU culling's
        // own (its camera pass compacts them), or the CPU path's.
        let prev = match (object_motion, main_list.indirect, culled_gpu) {
            (false, ..) => instances,
            (true, Some(_), Some(gc)) => &gc.previous,
            (true, ..) => &self.instances.prev_instance_buffer,
        };
        // Each part plays from its render bundle while its draws repeat
        // (gpu/bundle.rs), as the main pass's do (pass_main.rs).
        let target = Target::of(
            &[
                Some(self.graph.view("gbuffer")),
                Some(self.graph.view("lindepth")),
                Some(self.graph.view("outline-id")),
                Some(self.graph.view("motion-depth")),
            ],
            Some((self.graph.view(post::prepass_depth(self.samples)), false)),
        );
        macro_rules! bundled {
            ($part:literal, |$d:ident| $draw:expr) => {{
                let (out, played) = self.bundles.play(
                    &self.device,
                    &mut p,
                    ($part, 0),
                    &target,
                    self.frame_index,
                    |$d| {
                        $d.set_bind_group(0, frame_bind_group, &[]);
                        $d.set_bind_group(2, fx_group, &[]);
                        $draw
                    },
                );
                played.count(stats);
                out
            }};
        }
        stats.prepass_draws += bundled!("prepass: instances", |p| {
            let mut current = None;
            let pass_wide = match (main_list.indirect, culled_gpu) {
                (Some(g), Some(gc)) if gc.uses_first_instance() => {
                    p.set_vertex_buffer(1, gc.pass_instances_slice(g));
                    p.set_vertex_buffer(
                        2,
                        if object_motion {
                            gc.pass_previous_slice(g)
                        } else {
                            gc.pass_instances_slice(g)
                        },
                    );
                    true
                }
                _ => false,
            };
            let mut bound = Bound::default();
            for &(b, first, count) in &main_list.ranges {
                let batch = &batches[b as usize];
                let key = (
                    batch.faces,
                    batch.shader,
                    batch.lean,
                    batch.dissolve,
                    batch.compact,
                    batch.array,
                    self.cache.meshes[batch.mesh].surface.is_some(),
                );
                if current != Some(key) {
                    let Some(pipe) = self.prepass_pipeline_of(batch, false) else {
                        continue;
                    };
                    p.set_pipeline(pipe);
                    current = Some(key);
                }
                if Bound::set(&mut bound.material, (batch.material, false, batch.array)) {
                    let m = &self.cache.materials[batch.material];
                    p.set_bind_group(1, m.array.as_ref().unwrap_or(&m.bind_group), &[]);
                }
                let mesh = &self.cache.meshes[batch.mesh];
                if Bound::set(&mut bound.vertices, (batch.mesh, batch.compact, false)) {
                    p.set_vertex_buffer(0, mesh.vertex_slice(batch.compact));
                    if let Some(surface) = &mesh.surface {
                        p.set_vertex_buffer(3, surface.previous.slice(..));
                    }
                }
                if !pass_wide {
                    let start = first as u64 * INSTANCE_STRIDE;
                    let end = start + count as u64 * INSTANCE_STRIDE;
                    p.set_vertex_buffer(1, instances.slice(start..end));
                    p.set_vertex_buffer(2, prev.slice(start..end));
                }
                if Bound::set(&mut bound.indices, batch.mesh) {
                    p.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
                }
                match (main_list.indirect, culled_gpu) {
                    (Some(g), Some(gc)) => {
                        let (args, at) = gc.draw_args(g, b);
                        p.draw_indexed_indirect(args, at)
                    }
                    _ => p.draw_indexed(0..mesh.index_count, 0, 0..count),
                }
            }
            main_list.ranges.len() as u32
        });
        part!("prepass: meshlets");
        if let Some(m) = self
            .visibility
            .meshlet
            .as_ref()
            .filter(|m| !m.frame.is_empty())
        {
            stats.prepass_draws += bundled!("prepass: meshlets", |p| {
                let material = |b: &Batch| &self.cache.materials[b.material].bind_group;
                m.draw(p, batches, 0, true, material, |_, _| {})
                    + m.draw_resolve(p, batches, true, material, |_, _| {})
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
            None,
            main_list.indirect,
        ));
        part!("prepass: terrain");
        if let Some(indices) = terrain_indices {
            let (n, _) = bundled!("prepass: terrain", |p| {
                p.set_bind_group(3, self.world.terrain_fx.group(true), &[]);
                let prepass = terrain::TerrainPass::Prepass;
                terrain::draw_levels(p, terrain_draws, indices, prepass, view_frustum, None)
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
                None,
                Some(fx_group),
                true,
                false,
                None,
                cards,
            ));
            stats.prepass_draws += n;
        }
        part!("prepass: grass");
        if let Some(x) = self.world.grass.get() {
            stats.prepass_draws += bundled!("prepass: grass", |p| x.draw(
                p,
                grass::GrassPass::Prepass,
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
                    self.graph.view("object-space"),
                    0.0,
                    wgpu::StoreOp::Store,
                )],
                depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                    view: self.graph.view(post::prepass_depth(self.samples)),
                    depth_ops: Some(wgpu::Operations {
                        load: wgpu::LoadOp::Load,
                        // The water's front-depth pass below tests against it.
                        store: if front_depth.is_some() {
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
                if side != Some(batch.faces) {
                    p.set_pipeline(object.pipeline(batch.faces, false));
                    side = Some(batch.faces);
                }
                if Bound::set(&mut bound.material, (batch.material, false, false)) {
                    p.set_bind_group(1, &self.cache.materials[batch.material].bind_group, &[]);
                }
                let mesh = &self.cache.meshes[batch.mesh];
                if Bound::set(&mut bound.vertices, (batch.mesh, false, false)) {
                    p.set_vertex_buffer(0, mesh.vertex_slice(false));
                }
                if !pass_wide {
                    let start = first as u64 * INSTANCE_STRIDE;
                    let end = start + count as u64 * INSTANCE_STRIDE;
                    p.set_vertex_buffer(1, instances.slice(start..end));
                }
                if Bound::set(&mut bound.indices, batch.mesh) {
                    p.set_index_buffer(mesh.indices.slice(..), wgpu::IndexFormat::Uint32);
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
                .map(|b| Some(object.pipeline(b.faces, true)))
                .collect();
            stats.draw_calls += ctx.draw_skinned(
                &mut p,
                skinned_visible,
                false,
                1,
                3,
                &skinned,
                None,
                None,
                main_list.indirect,
            );
        }
        if let Some(target) = self.graph.try_view("front-depth") {
            // The prepass's depth, then each water surface's own in front of what it covers.
            let size = wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            };
            encoder.copy_texture_to_texture(
                self.graph.view("lindepth").texture().as_image_copy(),
                self.graph.view("front-depth").texture().as_image_copy(),
                size,
            );
            if front_depth.is_some() {
                let mut p = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                    label: Some("water front depth"),
                    color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                        view: target,
                        depth_slice: None,
                        resolve_target: None,
                        ops: wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: wgpu::StoreOp::Store,
                        },
                    })],
                    depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                        view: self.graph.view(post::prepass_depth(self.samples)),
                        depth_ops: Some(wgpu::Operations {
                            load: wgpu::LoadOp::Load,
                            store: kept_depth,
                        }),
                        stencil_ops: None,
                    }),
                    timestamp_writes: None,
                    occlusion_query_set: None,
                    multiview_mask: None,
                });
                p.set_bind_group(0, frame_bind_group, &[]);
                stats.draw_calls += self
                    .world
                    .water
                    .get()
                    .map_or(Default::default(), |x| x.draw_ao_depth(&mut p, water_draws));
            }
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

    fn encode<'f>(
        _: &Self::State,
        plan: &PrepassPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        cx.ctx.r.encode_prepass(plan, cx);
    }
}
