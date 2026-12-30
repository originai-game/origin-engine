//! Reflection render pass.
//!
//! Its plan step lists the planar reflections' meshes: each mirror's
//! opaque meshes through each mirror's own cull pass, and its transparent
//! meshes back to front from the mirrored eye. Its bind step makes each
//! mirror's effect groups.
//!
//! A mirror draws what stands in the scene: its meshes, the terrain, what
//! grows on it (the scattered copies with their impostors, the crowds'
//! cards and the grass) and the sky, so a shore's woods and reeds stand
//! in the water as its hills do; then the particles, effect meshes and
//! volumes, against the mirror's own view depth (systems/water/mirror_depth.rs),
//! and the trails, ribbons and beams, but for those that bend the image.
//! Only the tiles the water in view reads are shaded, where nothing else
//! reads the mirror (systems/water/mirror_tiles.rs).
//! Its clouds are marched before it at a quarter of its size each way
//! (pass_clouds.rs), since a march is a sky's whole cost.

use super::*;
use std::ops::Range;

/// The prepass's marks supply a count of zero or all for every draw,
/// including the ground depth. Never wait for a readback or decide from
/// the last frame. Without counted draws leave the depth mask in charge.
pub(super) struct MirrorPass<'a, 'p> {
    pass: wgpu::RenderPass<'p>,
    renderer: &'a Renderer,
    count: Option<&'a wgpu::Buffer>,
    direct: Option<wgpu::Buffer>,
    args: Vec<[u32; 5]>,
}

impl<'a, 'p> MirrorPass<'a, 'p> {
    pub(super) fn new(
        pass: wgpu::RenderPass<'p>,
        renderer: &'a Renderer,
        count: Option<&'a wgpu::Buffer>,
    ) -> Self {
        Self {
            pass,
            renderer,
            count,
            direct: None,
            args: Vec::new(),
        }
    }

    fn flush(&mut self) {
        if let Some(b) = self.direct.take() {
            crate::traffic::write_buffer(
                &self.renderer.queue,
                &b,
                0,
                bytemuck::cast_slice(&self.args),
            );
            self.args.clear();
        }
    }

    // Direct draws (mostly ground strips) share an upload, one row each.
    fn direct(&mut self, row: [u32; 5], indexed: bool, count: &wgpu::Buffer) {
        const ROWS: usize = 512;
        if self.args.len() == ROWS {
            self.flush();
        }
        let b = self.direct.get_or_insert_with(|| {
            crate::traffic::create_buffer(
                &self.renderer.device,
                &wgpu::BufferDescriptor {
                    label: Some("mirror draws"),
                    size: ROWS as u64 * 20,
                    usage: wgpu::BufferUsages::INDIRECT | wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                },
            )
        });
        let offset = self.args.len() as u64 * 20;
        self.args.push(row);
        if indexed {
            self.pass
                .multi_draw_indexed_indirect_count(b, offset, count, 12, 1);
        } else {
            self.pass.multi_draw_indirect_count(b, offset, count, 12, 1);
        }
    }
}

impl Drop for MirrorPass<'_, '_> {
    fn drop(&mut self) {
        self.flush();
    }
}

impl Encode for MirrorPass<'_, '_> {
    fn set_pipeline(&mut self, p: &wgpu::RenderPipeline) {
        self.pass.set_pipeline(p);
    }
    fn set_bind_group<'g>(
        &mut self,
        i: u32,
        g: impl Into<Option<&'g wgpu::BindGroup>>,
        offsets: &[u32],
    ) {
        self.pass.set_bind_group(i, g.into(), offsets);
    }
    fn set_vertex_buffer(&mut self, i: u32, s: wgpu::BufferSlice<'_>) {
        self.pass.set_vertex_buffer(i, s);
    }
    fn set_index_buffer(&mut self, s: wgpu::BufferSlice<'_>, f: wgpu::IndexFormat) {
        self.pass.set_index_buffer(s, f);
    }
    fn draw(&mut self, v: Range<u32>, i: Range<u32>) {
        if let Some(c) = self.count {
            self.direct(
                [v.len() as u32, i.len() as u32, v.start, i.start, 0],
                false,
                c,
            );
        } else {
            self.pass.draw(v, i);
        }
    }
    fn draw_indexed(&mut self, v: Range<u32>, base: i32, i: Range<u32>) {
        if let Some(c) = self.count {
            self.direct(
                [
                    v.len() as u32,
                    i.len() as u32,
                    v.start,
                    base as u32,
                    i.start,
                ],
                true,
                c,
            );
        } else {
            self.pass.draw_indexed(v, base, i);
        }
    }
    fn draw_indirect(&mut self, b: &wgpu::Buffer, at: u64) {
        if let Some(c) = self.count {
            self.pass.multi_draw_indirect_count(b, at, c, 12, 1);
        } else {
            self.pass.draw_indirect(b, at);
        }
    }
    fn draw_indexed_indirect(&mut self, b: &wgpu::Buffer, at: u64) {
        self.multi_draw_indexed_indirect(b, at, 1);
    }
    fn multi_draw_indexed_indirect(&mut self, b: &wgpu::Buffer, at: u64, n: u32) {
        if let Some(c) = self.count {
            // water_mirror_tiles.wgsl writes zero or one full batch.
            const BATCH: u32 = 256;
            for first in (0..n).step_by(BATCH as usize) {
                self.pass.multi_draw_indexed_indirect_count(
                    b,
                    at + u64::from(first) * 20,
                    c,
                    12,
                    (n - first).min(BATCH),
                );
            }
        } else {
            Encode::multi_draw_indexed_indirect(&mut self.pass, b, at, n);
        }
    }
}

pub(super) struct ReflectionPlan<'f> {
    pub(super) scene: &'f RenderScene,
    pub(super) reflection_frame_group: &'f [wgpu::BindGroup],
    pub(super) reflection_fx_group: &'f [wgpu::BindGroup],
    /// Each mirror's effect group without the planar reflection
    /// (`fx_lean_group`), which the frame's draws find by its own group.
    pub(super) reflection_fx_lean: &'f [Option<wgpu::BindGroup>],
    pub(super) reflection_list: &'f [DrawList],
    pub(super) skinned_visible: &'f [Batch],
    pub(super) lit_skinned_standard: &'f [Option<&'f wgpu::RenderPipeline>],
    pub(super) terrain_indices: Option<&'f wgpu::Buffer>,
    #[allow(clippy::type_complexity)]
    pub(super) reflections: &'f [(usize, Camera, frame::CameraFrame, Mat4, (u32, u32))],
    pub(super) terrain_draws: &'f [terrain::TerrainDraw],
    pub(super) scatter_batches: &'f scatter::ScatterBatches,
    pub(super) grass_frame: &'f blades::GrassFrame,
    pub(super) reflection_blended: &'f [DrawList],
    /// Each pass's view of the meshlet dispatch (0: none), and the
    /// frame's batches it draws.
    pub(super) meshlet_views: &'f [u32],
    pub(super) batches: &'f [Batch],
    /// The first mirror drawn only where the water in view reads it.
    pub(super) cut_from: usize,
    /// The mirrors' clouds are marched before them.
    pub(super) clouds: bool,
    pub(super) particle_frame: &'f particles_gpu::ParticleFrame,
    /// Each mirror's effects, where it shows any.
    pub(super) effects: &'f [Option<MirrorEffects>],
    /// Each mirror's trails, ribbons and beams.
    pub(super) ribbons: &'f [Vec<ribbons::RibbonRun>],
    /// The layers a mirror sees.
    pub(super) mask: u32,
}

/// The effects a mirror draws: their group, and whether they read its view depth.
pub(super) struct MirrorEffects {
    group: wgpu::BindGroup,
    read: bool,
}

impl Renderer {
    pub(super) fn encode_reflection(
        &self,
        plan: &ReflectionPlan<'_>,
        k: u8,
        cx: &mut EncodeCx<'_, '_>,
    ) {
        let &ReflectionPlan {
            scene,
            reflection_frame_group,
            reflection_fx_group,
            reflection_fx_lean: _,
            reflection_list,
            skinned_visible,
            lit_skinned_standard,
            terrain_indices,
            reflections,
            terrain_draws,
            scatter_batches,
            grass_frame,
            reflection_blended,
            meshlet_views,
            batches,
            cut_from,
            clouds,
            particle_frame,
            effects,
            ribbons,
            mask,
        } = plan;
        let (ctx, encoder, stats, sky_group) =
            (cx.ctx, &mut *cx.encoder, &mut *cx.stats, cx.sky_group);
        let k = k as usize;
        let effects = effects[k].as_ref();
        let ribbons = &ribbons[k];
        let read = effects.is_some_and(|e| e.read);
        // As the main pass: the background drawn in the sky's place.
        let clear = wgpu::Color::BLACK;
        let target = self.graph.view(GraphTarget::Reflection(k as u8));
        let (view, resolve_target) = if self.samples > 1 {
            (
                self.graph.view(GraphTarget::ReflectionMsaa(k as u8)),
                Some(target),
            )
        } else {
            (target, None)
        };
        let depth = self.graph.view(GraphTarget::ReflectionDepth(k as u8));
        let frustum = Frustum::from_view_proj(reflections[k].3);
        let cut = k >= cut_from;
        let count = if cut {
            let tiles =
                (self.reflections.tiles).get_or_init(|| water::MirrorTiles::new(&self.device));
            let inputs = water::MirrorTilesInputs {
                fx: &self.post.fx_buffer,
                depth: self.graph.view(GraphTarget::LinDepth),
                under: self.graph.view(GraphTarget::UnderDepth),
                gbuffer: self.graph.view(GraphTarget::GBuffer),
            };
            tiles.encode((&self.device, &self.queue), encoder, &inputs, depth)
        } else {
            None
        };
        let load_depth = ctx.terrain_depth(
            encoder,
            depth,
            &reflection_frame_group[k],
            &frustum,
            (cut, count.as_ref()),
            &mut stats.draw_calls,
        ) || cut;
        let clouds = clouds.then(|| {
            let groups = [&reflection_frame_group[k], sky_group];
            self.mirror_clouds(k as u8, cut.then_some(depth), groups, encoder, stats)
        });
        let mut colors = [Some(wgpu::RenderPassColorAttachment {
            view,
            depth_slice: None,
            resolve_target,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(clear),
                store: if resolve_target.is_some() {
                    wgpu::StoreOp::Discard
                } else {
                    wgpu::StoreOp::Store
                },
            },
        })];
        let attachments = |resume: bool| wgpu::RenderPassDepthStencilAttachment {
            view: depth,
            depth_ops: Some(wgpu::Operations {
                load: if load_depth || resume {
                    wgpu::LoadOp::Load
                } else {
                    wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR)
                },
                store: if (self.aerial.mirror_active || read) && !resume {
                    wgpu::StoreOp::Store
                } else {
                    wgpu::StoreOp::Discard
                },
            }),
            stencil_ops: None,
        };
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("planar reflection"),
            color_attachments: &colors,
            depth_stencil_attachment: Some(attachments(false)),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        let mut pass = MirrorPass::new(pass, self, count.as_ref());
        pass.set_bind_group(0, &reflection_frame_group[k], &[]);
        pass.set_bind_group(2, &reflection_fx_group[k], &[]);
        let list = &reflection_list[k];
        ctx.draw_list(
            &mut pass,
            list,
            true,
            &mut None,
            None,
            Some(&reflection_fx_group[k]),
        );
        stats.draw_calls += list.ranges.len() as u32;
        stats.reflection_draws += list.ranges.len() as u32;
        let n = self.draw_meshlets(&mut pass, batches, meshlet_views[k]);
        stats.draw_calls += n;
        stats.reflection_draws += n;
        let n = ctx.draw_skinned(
            &mut pass,
            skinned_visible,
            false,
            1,
            3,
            lit_skinned_standard,
            None,
            list.indirect,
        );
        stats.draw_calls += n;
        stats.reflection_draws += n;
        if let Some(indices) = terrain_indices
            && let Some(t) = self.world.terrain.get()
        {
            pass.set_bind_group(3, self.world.terrain_fx.group(false), &[]);
            let (n, _) = terrain::draw_levels(
                &mut pass,
                terrain_draws,
                t.passes(),
                indices,
                terrain::TerrainPass::Lit,
                &frustum,
            );
            stats.draw_calls += n;
            stats.reflection_draws += n;
        }
        // What grows there: the copies the cull listed for the passes off
        // the camera (scatter_cull.rs), each chunk the mirror sees, with
        // their impostors and the crowds' cards, then the grass.
        if let Some(r) = reflections.get(k) {
            let frustum = Frustum::from_view_proj(r.3);
            let fx = &reflection_fx_group[k];
            let (n, _) = self.world.scatter.get().map_or(Default::default(), |x| {
                x.draw(
                    &mut pass,
                    scatter::ScatterPass::Lit,
                    scatter_batches,
                    |m| ctx.scatter_material(m),
                    |m| ctx.scatter_mesh(m),
                    |c, r| frustum.intersects_sphere(c, r),
                    Some(fx),
                    scatter::ScatterView::Other,
                    false,
                    None,
                    ctx.card_source(list.indirect),
                )
            });
            if n > 0 {
                // The copies' group 2 is theirs: the effects' back for what follows.
                pass.set_bind_group(2, fx, &[]);
            }
            let n = n + self.world.grass.get().map_or(Default::default(), |x| {
                x.draw_alone(&mut pass, grass_frame, Some(fx))
            });
            stats.draw_calls += n;
            stats.reflection_draws += n;
        }
        let sky = match scene.lighting.background() {
            _ if clouds.is_some() => self.sky.clouds_low.sky.get(),
            _ if scene.atmosphere.clouds.is_some() => self.sky.sky_look_pipeline.get(),
            Background::Sky | Background::Color(_) => self.sky.sky_pipeline.get(),
            Background::Procedural => self.sky.sky_look_pipeline.get(),
        };
        if let Some(sky) = sky {
            pass.set_pipeline(sky);
            pass.set_bind_group(1, sky_group, &[]);
            if let Some(clouds) = &clouds {
                pass.set_bind_group(2, clouds, &[]);
            }
            pass.draw(0..3, 0..1);
            stats.draw_calls += 1;
            stats.reflection_draws += 1;
        }
        // The final opaque depth locates the air's end, and the effects'.
        // Blended meshes still march to their own depths over the result,
        // back to front.
        if self.aerial.mirror_active || read {
            drop(pass);
            if self.aerial.mirror_active {
                self.aerial.draw_mirror(
                    &self.device,
                    encoder,
                    &reflection_frame_group[k],
                    view,
                    depth,
                );
                stats.draw_calls += 1;
                stats.reflection_draws += 1;
            }
            if read {
                let to = self.graph.view(GraphTarget::ReflectionViewDepth(k as u8));
                self.mirror_depth()
                    .encode(&self.device, encoder, k, depth, to);
                stats.draw_calls += 1;
                stats.reflection_draws += 1;
            }
            if reflection_blended[k].ranges.is_empty() && effects.is_none() && ribbons.is_empty() {
                return;
            }
            colors[0].as_mut().unwrap().ops.load = wgpu::LoadOp::Load;
            let blended = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("planar reflection blended"),
                color_attachments: &colors,
                depth_stencil_attachment: Some(attachments(true)),
                ..Default::default()
            });
            pass = MirrorPass::new(blended, self, count.as_ref());
        }
        pass.set_bind_group(0, &reflection_frame_group[k], &[]);
        pass.set_bind_group(2, &reflection_fx_group[k], &[]);
        let list = &reflection_blended[k];
        ctx.draw_list(
            &mut pass,
            list,
            true,
            &mut None,
            None,
            Some(&reflection_fx_group[k]),
        );
        stats.draw_calls += list.ranges.len() as u32;
        stats.reflection_draws += list.ranges.len() as u32;
        if let Some(effects) = effects {
            let groups = &self.rw.cache.sprite_groups;
            let white = &self.sprite.white_sprite_group;
            let n = self.particles.gpu.draw(
                &mut pass,
                particle_frame,
                self.samples,
                &effects.group,
                mask,
                false,
                Some(&frustum),
                particles_gpu::ParticlePart::All,
                |_| None,
                |t: Option<TextureHandle>| match t {
                    None => white,
                    Some(t) => groups[t.index()].as_ref().expect("made before the pass"),
                },
                |m: crate::MeshHandle| {
                    (self.rw.cache.meshes.get(m.index()))
                        .filter(|g| g.full)
                        .map(|g| (g.vertex_slice(false), g.index_slice(), g.index_count))
                },
            );
            stats.draw_calls += n;
            stats.reflection_draws += n;
        }
        let n = ctx.draw_strips(&mut pass, ribbons, StripPart::View, false);
        stats.draw_calls += n;
        stats.reflection_draws += n;
    }

    fn mirror_depth(&self) -> &water::MirrorDepth {
        (self.reflections.depth).get_or_init(|| {
            water::MirrorDepth::new(&self.device, self.reflections.reflection_buffer.len())
        })
    }

    /// Whether effects may read the view depth of this frame's mirrors. (A
    /// multisampled mirror's depth is not one a texture read takes.)
    pub(super) fn mirror_view_depth(
        &self,
        mirrors: &[camera::PlanarReflection],
        frame: &particles_gpu::ParticleFrame,
    ) -> bool {
        self.samples == 1
            && !mirrors.is_empty()
            && frame.has_draws()
            && frame.needs_depth
            && self.mirror_depth().ready()
    }

    /// Marches mirror `k`'s clouds, seen by `groups`' frame under their sky,
    /// only where `depth`, the ground and the cut of a mirror that is cut,
    /// leaves them in view; the group its sky reads them by.
    fn mirror_clouds(
        &self,
        k: u8,
        depth: Option<&wgpu::TextureView>,
        [frame, sky]: [&wgpu::BindGroup; 2],
        encoder: &mut crate::Encoder,
        stats: &mut FrameStats,
    ) -> wgpu::BindGroup {
        let low = &self.sky.clouds_low;
        let color = self.graph.view(GraphTarget::ReflectionClouds(k));
        let targets = [
            color,
            self.graph.view(GraphTarget::ReflectionCloudsDepth(k)),
        ];
        let read = depth.map(|depth| {
            let read = self.graph.view(GraphTarget::ReflectionCloudsRead(k));
            (self.reflections.tiles)
                .get_or_init(|| water::MirrorTiles::new(&self.device))
                .cover(&self.device, encoder, depth, read);
            self.device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("mirror clouds"),
                layout: &low.temporal.depth,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::TextureView(read),
                    },
                    wgpu::BindGroupEntry {
                        binding: 2,
                        resource: low.temporal.still.as_entire_binding(),
                    },
                ],
            })
        });
        let (march, step) = match &read {
            Some(read) => (&low.march_depth, read),
            None => (&low.march, &low.temporal.still_group),
        };
        if let Some(march) = march.get() {
            let n = crate::clouds::CloudsDraw::draw(
                &march,
                encoder,
                targets,
                [Some(frame), Some(sky), Some(step)],
                "mirror clouds",
            );
            stats.draw_calls += n;
            stats.reflection_draws += n;
        } else {
            crate::clouds::CloudsDraw::clear(encoder, targets);
        }
        crate::bind_group(
            &self.device,
            "mirror clouds",
            &low.layout,
            &[wgpu::BindingResource::TextureView(color)],
        )
    }
}

pub(super) struct ReflectionPass;

/// A frame's planar reflections: each mirror's lists and meshlet view (0:
/// none), and its effect groups.
#[derive(Default)]
pub(super) struct ReflectionFrame {
    pub list: Vec<DrawList>,
    pub meshlets: Vec<u32>,
    pub blended: Vec<DrawList>,
    /// Each mirror's effect group: its decals, no AO.
    pub fx_group: Vec<wgpu::BindGroup>,
    /// Each one without the planar reflection, for its lightmapped draws
    /// (`fx_lean_group`).
    pub fx_lean: Vec<Option<wgpu::BindGroup>>,
    pub effects: Vec<Option<MirrorEffects>>,
    pub mask: u32,
}

/// What the planar reflections' plan reads: the frame's culling, the
/// mirrors and the layers they see.
pub(super) struct ReflectionIn<'a> {
    pub cull: &'a mut FrameCulling,
    pub seen: CullFrame<'a>,
    pub reflections: &'a [camera::PlanarReflection],
    pub mask: u32,
}

/// What the planar reflections' bind reads beyond their frame.
pub(super) struct ReflectionBindIn<'f> {
    pub scene: &'f RenderScene,
    pub reflections: &'f [camera::PlanarReflection],
    pub batches: &'f [Batch],
    pub skinned_visible: &'f [Batch],
    pub lit_skinned_standard: &'f [Option<&'f wgpu::RenderPipeline>],
    pub terrain_draws: &'f [terrain::TerrainDraw],
    pub scatter_batches: &'f scatter::ScatterBatches,
    pub grass_frame: &'f blades::GrassFrame,
    pub particle_frame: &'f particles_gpu::ParticleFrame,
    pub ribbons: &'f [Vec<ribbons::RibbonRun>],
}

impl Pass for ReflectionPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Reflection(0),
        name: "planar-reflection",
        needs: Caps::NONE,
    };
    type State = Vec<wgpu::Buffer>;
    type Frame = ReflectionFrame;
    type PlanIn<'a> = ReflectionIn<'a>;
    type UploadIn<'a> = ListsMoved;
    type BindIn<'f> = ReflectionBindIn<'f>;
    type Plan<'f> = ReflectionPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.reflections.reflection_buffer
    }

    /// Culls and sorts each planar reflection's meshes.
    fn plan(
        r: &mut Renderer,
        ReflectionIn {
            cull,
            seen,
            reflections,
            mask,
        }: ReflectionIn<'_>,
    ) -> ReflectionFrame {
        let r = &*r;
        let batches = seen.batches;
        let meshlet_gpu = r.rw.visibility.meshlet.as_ref();
        let mut list = Vec::new();
        let mut meshlets: Vec<u32> = Vec::new();
        for m in reflections {
            let frustum = Frustum::from_view_proj(m.3);
            let view = cull.vis.meshlet_view(
                meshlet_gpu,
                batches,
                meshlet_gpu::MeshletView::seen(
                    frustum.planes(),
                    (seen.on_layers)(mask),
                    m.1.position,
                    m.3,
                    m.4.1,
                ),
            );
            meshlets.push(view);
            let include = |b: &Batch| {
                !b.transparent && b.layers & mask != 0 && !(view > 0 && (seen.in_meshlet)(b))
            };
            list.push(if seen.gpu_cull {
                let g = cull
                    .vis
                    .gpu_pass(cull_gpu::PassKind::Reflection, &frustum, None, None);
                indirect_list(batches, seen.cull_n, g, &frustum, include)
            } else {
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
            });
        }
        // The transparent meshes in each mirror (three.js's Reflector renders the whole scene: the sky dome's clouds,
        // the falls' curtains), back to front from the mirrored eye.
        let mut blended = Vec::new();
        for m in reflections {
            let frustum = Frustum::from_view_proj(m.3);
            blended.push(
                r.sort_transparent(
                    batches,
                    seen.spheres,
                    seen.submission,
                    &mut cull.transforms,
                    &mut cull.origins,
                    &frustum,
                    m.1.position,
                    m.2.forward,
                    mask,
                    &[],
                    |_, _| {},
                )
                .0,
            );
        }
        ReflectionFrame {
            list,
            meshlets,
            blended,
            mask,
            ..Default::default()
        }
    }

    /// The CPU-culled lists after the uploaded records' move.
    fn upload(_: &mut Renderer, frame: &mut ReflectionFrame, moved: ListsMoved) {
        moved.apply(&mut frame.blended);
    }

    /// Each mirror's effect groups, then its plan.
    fn bind<'f>(
        r: &'f Renderer,
        frame: &'f mut ReflectionFrame,
        ReflectionBindIn {
            scene,
            reflections,
            batches,
            skinned_visible,
            lit_skinned_standard,
            terrain_draws,
            scatter_batches,
            grass_frame,
            particle_frame,
            ribbons,
        }: ReflectionBindIn<'f>,
    ) -> Option<ReflectionPlan<'f>> {
        let cut_from = match r.info.caps.contains(Caps::COMPUTE)
            && r.graph.order().contains(&FramePass::WaterPrepass)
        {
            // A material shader may read the first of two anywhere.
            true => usize::from(r.planar_slot()),
            false => usize::MAX,
        };
        // The planar reflection's effect group: its decals, no AO, cached per mirror slot.
        let atlas_view = r.decal_atlas_view();
        let decal_gen = r.lights.decal_buffers.generation;
        frame.fx_group = (0..reflections.len())
            .map(|k| {
                let mask = if k >= cut_from {
                    let tiles = r
                        .reflections
                        .tiles
                        .get_or_init(|| water::MirrorTiles::new(&r.device));
                    tiles.mask(
                        &r.device,
                        &r.queue,
                        r.graph.view(GraphTarget::ReflectionDepth(k as u8)),
                    )
                } else {
                    None
                };
                let mask = mask.as_ref().unwrap_or(&r.post.white_ao);
                r.reflections.reflection_fx_caches[k]
                    .borrow_mut()
                    .get_or_insert_with((atlas_view.clone(), decal_gen, mask.clone()), || {
                        fx::fx_group(
                            &r.device,
                            "fx (planar reflection)",
                            &r.shared.fx_layout,
                            &[
                                r.reflections.reflection_fx_buffer[k].as_entire_binding(),
                                wgpu::BindingResource::TextureView(mask),
                                wgpu::BindingResource::TextureView(atlas_view),
                                wgpu::BindingResource::Sampler(&r.shared.trilinear_sampler),
                                // Not the reflection itself: this pass draws it.
                                wgpu::BindingResource::TextureView(&r.post.white),
                            ][..if r.planar_slot() { 5 } else { 4 }],
                            &r.lights.decal_buffers,
                        )
                    })
                    .clone()
            })
            .collect();
        // Each pass's effect group without the planar reflection, for its
        // lightmapped draws (`fx_lean_group`), cached per mirror slot.
        frame.fx_lean = (0..reflections.len())
            .map(|k| {
                r.shared.fx_lean_layout.as_ref().map(|_| {
                    r.reflections.reflection_fx_lean_caches[k]
                        .borrow_mut()
                        .get_or_insert_with((atlas_view.clone(), decal_gen), || {
                            r.fx_lean_group(
                                &r.reflections.reflection_fx_buffer[k],
                                &r.post.white_ao,
                                atlas_view,
                            )
                            .expect("fx_lean_layout checked")
                        })
                        .clone()
                })
            })
            .collect();
        let mask = frame.mask;
        frame.effects = (reflections.iter().enumerate())
            .map(|(k, (_, eye, f, view_proj, size))| {
                particle_frame
                    .mirrored(mask, &Frustum::from_view_proj(*view_proj))
                    .then(|| {
                        let view =
                            views::camera_gpu(f, eye.position, *size, scene.frame.css_height).0;
                        let view = r.mirror_depth().write(&r.queue, k, view, *view_proj);
                        let depth = r.graph.try_view(GraphTarget::ReflectionViewDepth(k as u8));
                        MirrorEffects {
                            group: r.particles.gpu.draw_group_of(
                                &r.device,
                                view,
                                depth.unwrap_or(&r.post.far_depth),
                                &r.post.white,
                            ),
                            read: depth.is_some(),
                        }
                    })
            })
            .collect();
        let frame = &*frame;
        let (_, _, _, reflection_frame_group) = r
            .lights
            .environment
            .as_ref()
            .expect("environment generated above");
        (!reflections.is_empty()).then(|| ReflectionPlan {
            cut_from,
            // A multisampled mirror marches at its own pixels: its depth is not one a texture read takes.
            clouds: r.samples == 1 && r.graph.order().contains(&FramePass::Clouds),
            meshlet_views: &frame.meshlets,
            batches,
            scene,
            reflection_frame_group,
            reflection_fx_group: &frame.fx_group,
            reflection_fx_lean: &frame.fx_lean,
            reflection_list: &frame.list,
            skinned_visible,
            lit_skinned_standard,
            terrain_indices: r.world.terrain.get().and_then(|x| x.index_buffer()),
            reflections,
            terrain_draws,
            scatter_batches,
            grass_frame,
            reflection_blended: &frame.blended,
            particle_frame,
            effects: &frame.effects,
            ribbons,
            mask,
        })
    }

    fn needs(plan: &ReflectionPlan<'_>) -> Caps {
        let terrain = terrain::depth_needs(plan.terrain_draws);
        if plan.cut_from < plan.reflections.len() {
            terrain | Caps::COMPUTE
        } else {
            terrain
        }
    }

    fn encode<'f>(
        _: &Self::State,
        plan: &ReflectionPlan<'f>,
        pass: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let FramePass::Reflection(k) = pass else {
            unreachable!("a planar-reflection pass")
        };
        cx.ctx.r.encode_reflection(plan, k, cx);
    }
}
