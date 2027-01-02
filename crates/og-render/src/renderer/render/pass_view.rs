//! View render pass.
//!
//! Its plan step lists the views' meshes: each view's transparent meshes
//! on its layers back to front from its eye, and its opaque meshes on its
//! layers (under GPU culling a pass of its own, drawn indirect; on the CPU
//! path culled here). Its bind step makes each view's groups over its own
//! camera's uniforms.

use super::*;
use crate::targets::TargetGpu;

pub(super) struct ViewPlan<'f> {
    pub(super) scene: &'f RenderScene,
    pub(super) view_plans: &'f [views::ViewPlan],
    pub(super) lights_2d: u32,
    pub(super) view_groups: &'f [(wgpu::BindGroup, wgpu::BindGroup, Option<wgpu::BindGroup>)],
    pub(super) view_lists: &'f [DrawList],
    pub(super) view_skinned: &'f [Vec<Batch>],
    pub(super) terrain_indices: Option<&'f wgpu::Buffer>,
    pub(super) terrain_draws: &'f [terrain::TerrainDraw],
    pub(super) view_blended: &'f [DrawList],
    pub(super) view_boards: &'f [sprites::Billboards],
    pub(super) view_sprite_fx: &'f [wgpu::BindGroup],
    pub(super) view_particle_groups: &'f [Option<wgpu::BindGroup>],
    pub(super) particle_frame: &'f particles_gpu::ParticleFrame,
    pub(super) view_ribbons: &'f [Vec<ribbons::RibbonRun>],
    pub(super) line_frame: &'f lines::LineFrame,
    pub(super) view_line_groups: &'f [wgpu::BindGroup],
    pub(super) view_sprites: &'f [Vec<sprites::SpriteRun>],
    pub(super) view_fields: &'f [Vec<wgpu::BindGroup>],
    pub(super) view_glow_runs: &'f [Vec<sprites::SpriteRun>],
    pub(super) post_fx: &'f PostEffects,
    /// Each pass's view of the meshlet dispatch (0: none), and the
    /// frame's batches it draws.
    pub(super) meshlet_views: &'f [u32],
    pub(super) batches: &'f [Batch],
}

impl Renderer {
    pub(super) fn encode_view(&self, plan: &ViewPlan<'_>, i: u32, cx: &mut EncodeCx<'_, '_>) {
        let &ViewPlan {
            scene,
            view_plans,
            lights_2d,
            view_groups,
            view_lists,
            view_skinned,
            terrain_indices,
            terrain_draws,
            view_blended,
            view_boards,
            view_sprite_fx,
            view_particle_groups,
            particle_frame,
            view_ribbons,
            line_frame,
            view_line_groups,
            view_sprites,
            view_fields,
            view_glow_runs,
            post_fx,
            meshlet_views,
            batches,
        } = plan;
        let (ctx, encoder, stats, sky_group) =
            (cx.ctx, &mut *cx.encoder, &mut *cx.stats, cx.sky_group);
        // A secondary camera (views.rs): the main pass's draws
        // on its layers from its eye, then its resolve.
        let (i, clear) = (i as usize, background_clear(&scene.lighting.background()));
        let p = &view_plans[i];
        let frustum = Frustum::from_view_proj(p.frame.view_proj);
        // Its 2D light map, as its camera sees the lights.
        if let (Some(l), Some(slot)) =
            (scene.sprite.lighting_2d, self.views.slots[p.index].as_ref())
            && let Some((size, map)) = slot.light_map.as_ref()
        {
            self.lights_2d
                .encode_view(encoder, map, slot.light_dir.as_ref(), *size, l.ambient, i);
            stats.draw_calls += (lights_2d > 0) as u32;
        }
        // Its 2D fluids' fields, the kernels through its camera.
        if let Some(slot) = self.views.slots[p.index].as_ref()
            && !slot.fields.is_empty()
        {
            let fields: Vec<&wgpu::TextureView> = slot.fields.iter().collect();
            self.world
                .metaballs
                .encode_field(encoder, &fields, &view_groups[i].0);
            stats.draw_calls += fields.len() as u32;
        }
        // Its linear depth, for a target's depth texture (the
        // resolve normalises it) and for its soft particles:
        // the view's opaque meshes through the prepass
        // pipelines (views.rs), before its pass reads it.
        let slot = self.views.slots[p.index]
            .as_ref()
            .expect("made for the plan");
        if let Some(roof) = self.air_roof(scene) {
            roof.encode(encoder, &view_groups[i].0, [(&slot.frame_buffer, 0)]);
        }
        let load_depth = if let Some(pre) = &slot.prepass {
            let share = post::shares_prepass_depth(!terrain_draws.is_empty(), self.samples);
            stats.draw_calls += ctx.depth_prepass(
                encoder,
                "view depth",
                pre,
                share,
                super::draw_ctx::DepthLayer::Full,
                (&view_groups[i].0, &view_groups[i].1),
                &view_lists[i],
                &view_skinned[i],
                &frustum,
                None,
            );
            share.then_some(&pre.depth)
        } else {
            ctx.terrain_depth(
                encoder,
                &slot.depth,
                &view_groups[i].0,
                &frustum,
                (false, None),
                &mut stats.draw_calls,
            )
            .then_some(&slot.depth)
        };
        {
            let mut pass = self.views.begin(encoder, p, clear, load_depth);
            pass.set_bind_group(0, &view_groups[i].0, &[]);
            pass.set_bind_group(2, &view_groups[i].1, &[]);
            ctx.draw_list(
                &mut pass,
                &view_lists[i],
                true,
                &mut None,
                None,
                Some(&view_groups[i].1),
            );
            stats.draw_calls += view_lists[i].ranges.len() as u32;
            stats.draw_calls += self.draw_meshlets(&mut pass, batches, meshlet_views[i]);
            let pipelines: Vec<Option<&wgpu::RenderPipeline>> = view_skinned[i]
                .iter()
                .map(|b| self.lit_pipeline_of(b, true, false, false, false, false))
                .collect();
            stats.draw_calls += ctx.draw_skinned(
                &mut pass,
                &view_skinned[i],
                false,
                1,
                3,
                &pipelines,
                None,
                None,
            );
            if let Some(indices) = terrain_indices
                && let Some(t) = self.world.terrain.get()
            {
                pass.set_bind_group(3, self.world.terrain_fx.group(false), &[]);
                stats.draw_calls += terrain::draw_levels(
                    &mut pass,
                    terrain_draws,
                    t.passes(),
                    indices,
                    terrain::TerrainPass::Lit,
                    &frustum,
                )
                .0;
            }
            let sky = match scene.lighting.background() {
                _ if scene.atmosphere.clouds.is_some() => self.sky.sky_look_pipeline.get(),
                Background::Sky => self.sky.sky_pipeline.get(),
                Background::Procedural => self.sky.sky_look_pipeline.get(),
                Background::Color(_) => None,
            };
            if let (Some(sky), None) = (sky, p.clear) {
                pass.set_pipeline(sky);
                pass.set_bind_group(1, sky_group, &[]);
                pass.draw(0..3, 0..1);
                stats.draw_calls += 1;
            }
            // What the main pass draws over its opaque scene, on
            // the view's layers from the view's eye: the
            // transparent meshes back to front, the particles,
            // the scene lines and points, the world sprites and
            // text.
            pass.set_bind_group(2, &view_groups[i].1, &[]);
            stats.draw_calls += ctx.draw_blended(
                &mut pass,
                &view_blended[i],
                (&view_boards[i].0, &view_boards[i].1),
                (&view_groups[i].1, &view_sprite_fx[i]),
                None,
                true,
                false,
            );
            stats.draw_calls += ctx.draw_skinned(
                &mut pass,
                &view_skinned[i],
                true,
                1,
                3,
                &pipelines,
                None,
                None,
            );
            if let Some(group) = &view_particle_groups[i] {
                let groups = &self.rw.cache.sprite_groups;
                let white = &self.sprite.white_sprite_group;
                stats.draw_calls += self.particles.gpu.draw(
                    &mut pass,
                    particle_frame,
                    self.samples,
                    group,
                    p.layers,
                    false,
                    Some(&frustum),
                    particles_gpu::ParticlePart::All,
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
            // Trails, ribbons and beams facing the view's eye.
            stats.draw_calls +=
                ctx.draw_strips(&mut pass, &view_ribbons[i], StripPart::View, false);
            let n = self.lines.draw_scene_with(
                &mut pass,
                line_frame,
                &view_line_groups[i],
                p.layers,
                &|m| &self.rw.cache.materials[m].bind_group,
                false,
            );
            if n > 0 {
                stats.draw_calls += n;
                pass.set_bind_group(0, &view_groups[i].0, &[]);
            }
            // Lit by the view's 2D light map.
            stats.draw_calls += ctx.draw_sprites(
                &mut pass,
                &view_sprites[i],
                &view_sprite_fx[i],
                &view_fields[i],
                view_particle_groups[i]
                    .as_ref()
                    .map(|g| (g, &particle_frame.effect_meshes)),
                true,
                false,
            );
        }
        // Its glowing sprites into its glow buffer, the chain
        // added onto its image (views.rs).
        if let Some(g) = self.views.slots[p.index]
            .as_ref()
            .and_then(|s| s.glow.as_ref())
        {
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("view glow sprites"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &g.levels[0],
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color::BLACK),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                depth_stencil_attachment: None,
                timestamp_writes: None,
                occlusion_query_set: None,
                multiview_mask: None,
            });
            pass.set_bind_group(0, &view_groups[i].0, &[]);
            stats.draw_calls += ctx.draw_glow(&mut pass, &view_glow_runs[i]);
            drop(pass);
            stats.draw_calls += self.views.add_glow(encoder, p);
        }
        if let views::Dest::Texture {
            color,
            format,
            depth,
        } = p.dest
        {
            let tonemap = (post_fx.tonemap, post_fx.agx);
            let (device, queue) = (&self.device, &self.queue);
            let view = &self.rw.cache.textures[color].view;
            self.views.resolve(
                device,
                queue,
                encoder,
                p,
                tonemap,
                [0.0; 4],
                view,
                format.wgpu(),
                false,
            );
            if let Some(d) = depth {
                let view = &self.rw.cache.textures[d].view;
                let f = wgpu::TextureFormat::Rgba16Float;
                self.views
                    .resolve(device, queue, encoder, p, tonemap, [0.0; 4], view, f, true);
            }
            stats.draw_calls += 1 + depth.is_some() as u32;
        }
    }
}

pub(super) struct ViewPass;

/// A frame's views: each view's lists and meshlet view (0: none), and its
/// groups over its own camera's uniforms.
#[derive(Default)]
pub(super) struct ViewFrame {
    pub blended: Vec<DrawList>,
    pub views: Vec<u32>,
    pub lists: Vec<DrawList>,
    /// Its frame group, its effect group and that without the planar
    /// reflection (views.rs `view_groups`).
    pub groups: Vec<(wgpu::BindGroup, wgpu::BindGroup, Option<wgpu::BindGroup>)>,
    /// Its metaball field groups (its own fields' textures).
    pub fields: Vec<Vec<wgpu::BindGroup>>,
    /// Its sprite effect group: its 2D light map and its image's size.
    pub sprite_fx: Vec<wgpu::BindGroup>,
    pub particle_groups: Vec<Option<wgpu::BindGroup>>,
    pub line_groups: Vec<wgpu::BindGroup>,
}

/// What the views' plan reads: the frame's culling, the views, their
/// billboards and the particles (a view with soft particles draws a depth
/// prepass).
pub(super) struct ViewIn<'a> {
    pub cull: &'a mut FrameCulling,
    pub seen: CullFrame<'a>,
    pub view_plans: &'a [views::ViewPlan],
    pub view_boards: &'a [sprites::Billboards],
    pub particle_frame: &'a particles_gpu::ParticleFrame,
}

/// What the views' bind reads beyond their frame.
pub(super) struct ViewBindIn<'f> {
    pub scene: &'f RenderScene,
    pub batches: &'f [Batch],
    pub view_plans: &'f [views::ViewPlan],
    /// The 2D lights the frame draws (pass_light_2d.rs).
    pub lights_2d: u32,
    pub view_skinned: &'f [Vec<Batch>],
    pub terrain_draws: &'f [terrain::TerrainDraw],
    pub view_boards: &'f [sprites::Billboards],
    pub particle_frame: &'f particles_gpu::ParticleFrame,
    pub view_ribbons: &'f [Vec<ribbons::RibbonRun>],
    pub line_frame: &'f lines::LineFrame,
    pub view_sprites: &'f [Vec<sprites::SpriteRun>],
    pub view_glow_runs: &'f [Vec<sprites::SpriteRun>],
    pub post_fx: &'f PostEffects,
}

impl Pass for ViewPass {
    /// Its own depth prepass, as the probes' faces.
    const DESC: PassDesc = PassDesc {
        pass: FramePass::View(0),
        name: "view",
        needs: Caps::MRT,
    };
    type State = views::Views;
    type Frame = ViewFrame;
    type PlanIn<'a> = ViewIn<'a>;
    type UploadIn<'a> = ListsMoved;
    type BindIn<'f> = ViewBindIn<'f>;
    type Plan<'f> = ViewPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.views
    }

    /// Sorts and culls each view's meshes.
    fn plan(
        r: &mut Renderer,
        ViewIn {
            cull,
            seen,
            view_plans,
            view_boards,
            particle_frame,
        }: ViewIn<'_>,
    ) -> ViewFrame {
        let r = &*r;
        let batches = seen.batches;
        let meshlet_gpu = r.rw.visibility.meshlet.as_ref();
        // Each view's transparent meshes on its layers, back to front from
        // its eye.
        let blended: Vec<DrawList> = view_plans
            .iter()
            .zip(view_boards)
            .map(|(p, boards)| {
                r.sort_transparent(
                    batches,
                    seen.spheres,
                    seen.submission,
                    &mut cull.transforms,
                    &mut cull.origins,
                    &Frustum::from_view_proj(p.frame.view_proj),
                    p.position,
                    p.frame.forward,
                    p.layers,
                    &sprites::depths(&boards.0),
                    |_, _| {},
                )
                .0
            })
            .collect();
        // Each view's opaque meshes on its layers: under GPU culling a pass
        // of its own (its planes and layers, as the planar reflection's),
        // drawn indirect; on the CPU path culled here.
        let mut views: Vec<u32> = Vec::new();
        let lists: Vec<DrawList> = view_plans
            .iter()
            .map(|p| {
                // A view with a depth prepass (a depth texture, soft
                // particles: views.rs `write`) keeps its list.
                let depth = particle_frame.soft
                    || matches!(p.dest, views::Dest::Texture { depth: Some(_), .. });
                let view = if depth {
                    0
                } else {
                    cull.vis.meshlet_view(
                        meshlet_gpu,
                        batches,
                        meshlet_gpu::MeshletView::seen(
                            Frustum::from_view_proj(p.frame.view_proj).planes(),
                            (seen.on_layers)(p.layers),
                            p.position,
                            p.frame.view_proj,
                            p.size.1,
                        ),
                    )
                };
                views.push(view);
                let frustum = Frustum::from_view_proj(p.frame.view_proj);
                let include = |b: &Batch| {
                    !b.transparent
                        && b.layers & p.layers != 0
                        && !(view > 0 && (seen.in_meshlet)(b))
                };
                if seen.gpu_cull {
                    let g = cull.vis.gpu_pass(
                        cull_gpu::PassKind::Reflection,
                        &frustum,
                        None,
                        Some(p.layers),
                    );
                    return indirect_list(batches, seen.cull_n, g, &frustum, include);
                }
                r.cull(
                    batches,
                    seen.spheres,
                    &mut cull.transforms,
                    &mut cull.origins,
                    &mut cull.cull_inside,
                    &frustum,
                    true,
                    include,
                )
                .0
            })
            .collect();
        ViewFrame {
            blended,
            views,
            lists,
            ..Default::default()
        }
    }

    /// The CPU-culled lists after the uploaded records' move.
    fn upload(_: &mut Renderer, frame: &mut ViewFrame, moved: ListsMoved) {
        moved.apply(
            frame
                .lists
                .iter_mut()
                .filter(|l| l.indirect.is_none())
                .chain(frame.blended.iter_mut()),
        );
    }

    /// Each view's groups over its own camera's uniforms, then the views'
    /// plan when there are any.
    fn bind<'f>(
        r: &'f Renderer,
        frame: &'f mut ViewFrame,
        ViewBindIn {
            scene,
            batches,
            view_plans,
            lights_2d,
            view_skinned,
            terrain_draws,
            view_boards,
            particle_frame,
            view_ribbons,
            line_frame,
            view_sprites,
            view_glow_runs,
            post_fx,
        }: ViewBindIn<'f>,
    ) -> Option<ViewPlan<'f>> {
        frame.groups = r.view_groups(view_plans);
        // Each view's metaball field groups (its own fields' textures).
        frame.fields = view_plans
            .iter()
            .map(|p| {
                let slot = r.views.slots[p.index].as_ref().expect("written");
                slot.fields
                    .iter()
                    .map(|v| r.world.metaballs.group(&r.device, v))
                    .collect()
            })
            .collect();
        // Each view's sprite effect group: its 2D light map (white
        // without 2D lighting) and its image's size, cached per view.
        let mut view_fx_cache = r.sprite.view_fx_cache.borrow_mut();
        view_fx_cache.begin_frame();
        frame.sprite_fx = view_plans
            .iter()
            .map(|p| {
                let slot = r.views.slots[p.index].as_ref().expect("written");
                let light_map = slot
                    .light_map
                    .as_ref()
                    .map_or(&r.shared.default_white, |(_, v)| v);
                let light_dir = slot.light_dir.as_ref().unwrap_or(&r.post.black);
                let key = (
                    light_map.clone(),
                    slot.sprite_fx_buffer.clone(),
                    light_dir.clone(),
                );
                view_fx_cache
                    .get_or_insert_with(key, || {
                        bind_group(
                            &r.device,
                            "sprite fx (view)",
                            &r.sprite.sprite_fx_layout,
                            &[
                                wgpu::BindingResource::TextureView(light_map),
                                wgpu::BindingResource::Sampler(&r.sprite.sprite_sampler),
                                slot.sprite_fx_buffer.as_entire_binding(),
                                wgpu::BindingResource::TextureView(light_dir),
                            ],
                        )
                    })
                    .clone()
            })
            .collect();
        drop(view_fx_cache);
        // Each view's particle and line groups over its own camera's
        // uniforms (views.rs).
        frame.particle_groups = view_plans
            .iter()
            .map(|p| {
                let slot = r.views.slots[p.index].as_ref().expect("written");
                // Soft particles fade against the view's own depth.
                let depth = slot
                    .prepass
                    .as_ref()
                    .map_or(&r.post.far_depth, |pre| &pre.lindepth);
                particle_frame.has_draws().then(|| {
                    r.particles.gpu.draw_group_of(
                        &r.device,
                        &slot.particle_buffer,
                        depth,
                        &r.post.white,
                    )
                })
            })
            .collect();
        frame.line_groups = view_plans
            .iter()
            .map(|p| {
                let slot = r.views.slots[p.index].as_ref().expect("written");
                slot.line_group
                    .borrow_mut()
                    .get_or_insert_with(|| r.lines.view_group(&r.device, &slot.line_buffer))
                    .clone()
            })
            .collect();
        let frame = &*frame;
        (!view_plans.is_empty()).then(|| ViewPlan {
            meshlet_views: &frame.views,
            batches,
            scene,
            view_plans,
            lights_2d,
            view_groups: &frame.groups,
            view_lists: &frame.lists,
            view_skinned,
            terrain_indices: r.world.terrain.get().and_then(|x| x.index_buffer()),
            terrain_draws,
            view_blended: &frame.blended,
            view_boards,
            view_sprite_fx: &frame.sprite_fx,
            view_particle_groups: &frame.particle_groups,
            particle_frame,
            view_ribbons,
            line_frame,
            view_line_groups: &frame.line_groups,
            view_sprites,
            view_fields: &frame.fields,
            view_glow_runs,
            post_fx,
        })
    }

    fn encode<'f>(
        _: &Self::State,
        plan: &ViewPlan<'f>,
        pass: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let FramePass::View(i) = pass else {
            unreachable!("a view pass")
        };
        cx.ctx.r.encode_view(plan, i, cx);
    }
}
