//! The reactive pass (post/reactive.rs) on a device that draws one colour
//! target at a time, or without independent blending ([`Marking::Pass`]):
//! after the main pass, what it drew without a depth or velocity of its own
//! marked in the reactive target, against its depth, for the temporal
//! resolve that follows. Each module's `*_reactive` entry draws the mark
//! cheaply: the coverage and the unlit colour's light, no lighting, no
//! shadows. Where the main pass carries the target ([`Marking::Attached`])
//! it only clears it in a frame whose main pass marked nothing.
//!
//! [`Marking::Pass`]: crate::post::reactive::Marking::Pass
//! [`Marking::Attached`]: crate::post::reactive::Marking::Attached

use super::*;

impl Renderer {
    /// Whether any sprite run in `runs` writes to the TAA reactive target
    /// (additive sprites/2D particles or non-ordered/emissive 2D strips).
    pub(super) fn has_reactive_sprite_runs(&self, runs: &[sprites::SpriteRun]) -> bool {
        runs.iter().any(|run| match run.source {
            RunSource::Sprite(blend, _) => blend == SpriteBlend::Additive,
            RunSource::Particles(k) => matches!(
                self.particles.sprite_sources[k as usize],
                RunSource::Sprite(SpriteBlend::Additive, _)
            ),
            RunSource::Strip(look, ..) => !look.ordered() || look == ribbons::StripLook::Emissive,
            _ => false,
        })
    }

    /// Draws the reactive target when the frame has one (under TAA): the
    /// OIT pass's coverage from its revealage, the half-resolution effects
    /// from their target (`half_ready`: they drew), then every particle
    /// system, effect mesh, strip and billboard that neither marks for
    /// itself, and the added sprites and 2D trails, drawn again through
    /// their reactive pipelines.
    pub(super) fn encode_reactive(
        &self,
        plan: &MainPlan<'_>,
        encoder: &mut crate::Encoder,
        stats: &mut FrameStats,
        half_ready: bool,
        // The main pass wrote the target already.
        written: bool,
    ) {
        use crate::post::reactive::Marking;
        let Some(target) = self.graph.try_view(GraphTarget::Reactive) else {
            return;
        };
        let clear = |encoder: &mut crate::Encoder| {
            let _clear = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("reactive (clear)"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: target,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
        };
        match plan.reactive {
            Marking::None => return,
            Marking::Attached if written => return,
            Marking::Attached => return clear(encoder),
            Marking::Pass => {}
        }
        let &MainPlan {
            scene,
            frame_bind_group,
            view_frustum,
            particle_group,
            particle_frame,
            ribbon_frame,
            sprite_frame,
            sprite_fx_group,
            oit,
            ..
        } = plan;
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("reactive"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: target,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Store,
                },
            })],
            // Tested, never written.
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: self.graph.view(GraphTarget::Depth),
                depth_ops: None,
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        if oit.is_some()
            && let (Some(reveal), Some(emit)) = (
                self.graph.try_view(GraphTarget::OitReveal),
                self.graph.try_view(GraphTarget::OitEmit),
            )
        {
            stats.draw_calls += self
                .post
                .oit_reactive
                .draw(&self.device, &mut pass, reveal, emit);
        }
        if half_ready
            && let (Some(full_depth), Some(half_view), Some(half_depth)) = (
                self.graph.try_view(GraphTarget::LinDepth),
                self.graph.try_view(GraphTarget::FxHalf),
                self.graph.try_view(GraphTarget::FxHalfDepth),
            )
        {
            stats.draw_calls += self.particles.gpu.half_res.draw_reactive(
                &self.device,
                &mut pass,
                full_depth,
                half_view,
                half_depth,
            );
        }
        pass.set_bind_group(0, frame_bind_group, &[]);
        if let Some(group) = particle_group {
            let groups = &self.rw.cache.sprite_groups;
            let white = &self.sprite.white_sprite_group;
            stats.draw_calls += self.particles.gpu.draw(
                &mut pass,
                particle_frame,
                self.samples,
                group,
                scene.frame.camera_layers,
                true,
                Some(view_frustum),
                particles_gpu::ParticlePart::Reactive {
                    oit: oit.is_some(),
                    skip_half: half_ready,
                },
                |_| None,
                |t: Option<TextureHandle>| match t {
                    None => white,
                    Some(t) => groups[t.index()].as_ref().expect("made before the pass"),
                },
                |m: crate::MeshHandle| {
                    self.rw
                        .cache
                        .meshes
                        .get(m.index())
                        .filter(|g| g.full)
                        .map(|g| (g.vertex_slice(false), g.index_slice(), g.index_count))
                },
            );
        }
        stats.draw_calls += self.frame_draw_strips(
            &mut pass,
            &ribbon_frame.runs,
            scene.frame.debug != DebugView::None,
            StripPart::Reactive { oit: oit.is_some() },
            false,
        );
        // The billboards the OIT pass does not take, and the added sprites
        // and 2D trails among the sprites drawn over the scene.
        let billboards = sprite_frame
            .billboards
            .iter()
            .map(|(_, run)| run)
            .filter(|run| oit.is_none() || self.oit_billboard(run, scene).is_none());
        let added = sprite_frame.runs.iter().filter(|run| match run.source {
            RunSource::Sprite(blend, _) => blend == SpriteBlend::Additive,
            RunSource::Particles(k) => matches!(
                self.particles.sprite_sources[k as usize],
                RunSource::Sprite(SpriteBlend::Additive, _)
            ),
            RunSource::Strip(look, ..) => !look.ordered() || look == ribbons::StripLook::Emissive,
            _ => false,
        });
        stats.draw_calls +=
            self.draw_sprites_reactive(&mut pass, billboards.chain(added), sprite_fx_group);
    }

    /// Marks `runs` (plain sprites, 2D particles and 2D trails) in the open
    /// reactive pass, whose group 0 is the frame's.
    fn draw_sprites_reactive<'r>(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        runs: impl Iterator<Item = &'r sprites::SpriteRun>,
        sprite_fx: &wgpu::BindGroup,
    ) -> u32 {
        let mut draws = 0;
        for run in runs {
            let (source, instances) = match run.source {
                RunSource::Particles(k) => (
                    self.particles.sprite_sources[k as usize],
                    &self.particles.sprite_buffer,
                ),
                source => (source, &self.sprite.sprite_buffer),
            };
            match source {
                RunSource::Strip(look, texture, points, effect, hook) => {
                    let Some(pipeline) = self.strip_reactive(look, points, hook) else {
                        continue;
                    };
                    self.draw_strip_run(
                        pass,
                        Some(&pipeline),
                        look,
                        texture,
                        points,
                        run.first,
                        run.count,
                        effect,
                        hook,
                        false,
                        false,
                    );
                }
                RunSource::Sprite(blend, texture) => {
                    let Some(pipeline) = self.sprite_reactive(blend) else {
                        continue;
                    };
                    pass.set_pipeline(&pipeline);
                    pass.set_bind_group(
                        1,
                        match texture {
                            None => &self.sprite.white_sprite_group,
                            Some(t) => self.rw.cache.sprite_groups[t.index()]
                                .as_ref()
                                .expect("made before the pass"),
                        },
                        &[],
                    );
                    pass.set_bind_group(2, sprite_fx, &[]);
                    let start = run.first as u64 * SPRITE_STRIDE;
                    pass.set_vertex_buffer(
                        0,
                        instances.slice(start..start + run.count as u64 * SPRITE_STRIDE),
                    );
                    pass.draw(0..6, 0..run.count);
                }
                _ => continue,
            }
            draws += 1;
        }
        draws
    }

    /// The reactive pipeline of the plain sprites drawn with `blend`
    /// (post/reactive.rs; sprite.wgsl `fs_reactive`, `fs_additive_reactive`),
    /// made on first use.
    fn sprite_reactive(&self, blend: SpriteBlend) -> Option<wgpu::RenderPipeline> {
        let layouts = [
            self.shared.frame_layout.clone(),
            self.sprite.sprite_layout.clone(),
            self.sprite.sprite_fx_layout.clone(),
        ];
        let module = self.sprite.sprite_shader.get().clone();
        self.sprite
            .reactive
            .get(&self.device, blend, move |device| {
                let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
                    label: Some("sprite (reactive)"),
                    bind_group_layouts: &layouts.each_ref().map(Some),
                    immediate_size: 0,
                });
                crate::post::reactive::pipeline(
                    device,
                    &[],
                    HdrPipeline {
                        alpha_to_coverage: false,
                        label: "sprite",
                        layout: &layout,
                        module: &module,
                        vs: "vs",
                        fs: match blend {
                            SpriteBlend::Alpha => "fs",
                            SpriteBlend::Additive => "fs_additive",
                        },
                        buffers: SPRITE_BUFFERS,
                        cull: None,
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::GreaterEqual,
                        blend: None,
                        samples: 1,
                    },
                )
            })
    }
}
