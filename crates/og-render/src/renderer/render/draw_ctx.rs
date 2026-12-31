//! What every pass of a frame draws its meshes, sprites and casters with:
//! the frame's batches, culling and pipeline lists, and the draw helpers
//! over them that the passes share.

use super::*;

type DepthScatter<'a> = (&'a dyn Fn(Vec3, f32) -> bool, scatter::ScatterView);

#[derive(Clone, Copy, PartialEq)]
pub(super) enum DepthLayer {
    Full,
    Static,
    Overlay,
}

/// A frame's shared drawing state, made once the frame's bind groups are
/// made and lent to every pass it encodes.
#[derive(Clone, Copy)]
pub(super) struct DrawCtx<'f> {
    pub r: &'f Renderer,
    pub scene: &'f RenderScene,
    pub batches: &'f [Batch],
    pub culled_gpu: Option<&'f cull_gpu::GpuCulling>,
    pub crowd_cull: Option<&'f crowd_gpu::CrowdCulling>,
    /// Each pass's effect group with its group without the planar
    /// reflection (`fx_lean_of`).
    pub fx_leans: &'f [(&'f wgpu::BindGroup, &'f wgpu::BindGroup)],
    pub palette_group: Option<&'f wgpu::BindGroup>,
    pub skinned_gpu: bool,
    pub sprite_frame: &'f sprites::SpriteFrame,
    pub blended_list: &'f DrawList,
    pub main_list: &'f DrawList,
    pub skinned_visible: &'f [Batch],
    pub lit_skinned: &'f [Option<&'f wgpu::RenderPipeline>],
    /// The effect groups of the standard and the physical pipelines, in
    /// the passes that draw physical materials with theirs.
    pub physical_fx: Option<(&'f wgpu::BindGroup, &'f wgpu::BindGroup)>,
    pub fx_group: &'f wgpu::BindGroup,
    pub sprite_fx_group: &'f wgpu::BindGroup,
    pub glow_fx_group: &'f wgpu::BindGroup,
    pub terrain_indices: Option<&'f wgpu::Buffer>,
    pub terrain_draws: &'f [terrain::TerrainDraw],
    pub scatter_batches: &'f scatter::ScatterBatches,
    pub grass_frame: &'f blades::GrassFrame,
    pub shadow_skinned: &'f [Option<&'f wgpu::RenderPipeline>],
    pub skinned_batches: &'f [Batch],
    pub terrain_casters: bool,
}

impl<'f> DrawCtx<'f> {
    /// Lay down the same clipped ground depth as the main prepass when a
    /// camera has none. Return whether the lit pass must load that depth.
    pub(super) fn terrain_depth(
        &self,
        encoder: &mut crate::Encoder,
        depth: &wgpu::TextureView,
        frame: &wgpu::BindGroup,
        frustum: &Frustum,
        (load, count): (bool, Option<&wgpu::Buffer>),
        calls: &mut u32,
    ) -> bool {
        let r = self.r;
        let Some(indices) = self.terrain_indices else {
            return false;
        };
        if terrain::depth_needs(self.terrain_draws) == Caps::NONE {
            return false;
        }
        let colors = r
            .world
            .terrain
            .get()
            .unwrap()
            .depth_colors(&r.device, depth.texture().size());
        let attachments = colors.each_ref().map(|view| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                resolve_target: None,
                depth_slice: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT),
                    store: wgpu::StoreOp::Discard,
                },
            })
        });
        let pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("terrain depth"),
            color_attachments: &attachments,
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: depth,
                stencil_ops: None,
                depth_ops: Some(wgpu::Operations {
                    load: if load {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR)
                    },
                    store: wgpu::StoreOp::Store,
                }),
            }),
            ..Default::default()
        });
        let Some(t) = r.world.terrain.get() else {
            return false;
        };
        let mut pass = pass_reflection::MirrorPass::new(pass, r, count);
        pass.set_bind_group(0, frame, &[]);
        pass.set_bind_group(3, r.world.terrain_fx.group(false), &[]);
        *calls += terrain::draw_levels(
            &mut pass,
            self.terrain_draws,
            t.passes(),
            indices,
            terrain::TerrainPass::Prepass,
            frustum,
        )
        .0;
        true
    }

    /// A scattered copy's material group, by material index.
    pub(super) fn scatter_material(&self, m: usize) -> Option<&'f wgpu::BindGroup> {
        let &DrawCtx { r, .. } = self;
        r.rw.cache.materials.get(m).map(|g| &*g.bind_group)
    }

    /// A scattered copy's mesh buffers and index count, by mesh index.
    pub(super) fn scatter_mesh(&self, m: usize) -> Option<scatter::ScatterMesh<'f>> {
        let &DrawCtx { r, .. } = self;
        r.rw.cache
            .meshes
            .get(m)
            .filter(|g| g.index_count > 0)
            .and_then(|g| {
                let s = g.scattered.as_ref()?;
                Some(scatter::ScatterMesh {
                    vertices: s.vertices.slice(..),
                    indices: g.index_slice(),
                    count: g.index_count,
                    foliage: (s.foliage.as_ref())
                        .map(|(b, seeds, _)| (b.slice(..seeds), b.slice(seeds..))),
                })
            })
    }

    /// A pass's effect group without the planar reflection, for its
    /// lightmapped draws, by the pass's own group.
    pub(super) fn fx_lean_of(&self, fx: &wgpu::BindGroup) -> Option<&'f wgpu::BindGroup> {
        let &DrawCtx { fx_leans, .. } = self;
        fx_leans
            .iter()
            .find(|(f, _)| std::ptr::eq(*f, fx))
            .map(|(_, l)| *l)
    }

    /// Where a pass's crowd cards come from: GPU culling pass `g`'s row
    /// of the crowd cull, or the CPU path's records.
    pub(super) fn card_source(&self, g: Option<u32>) -> crowd_card::CardSource<'f> {
        match self.crowd_cull {
            Some(cc) => g
                .and_then(|g| cc.rows_of.get(g as usize).copied().flatten())
                .map_or(crowd_card::CardSource::None, |r| {
                    crowd_card::CardSource::Gpu(cc, r)
                }),
            None => crowd_card::CardSource::Cpu,
        }
    }

    /// The blended (or, without `blend`, the transmissive) skinned batches'
    /// OIT pipelines (oit.rs), the rest as `lit_skinned` (not drawn with them).
    pub(super) fn oit_skinned(
        &self,
        mode: oit::Oit,
        blend: bool,
    ) -> Vec<Option<&'f wgpu::RenderPipeline>> {
        let &DrawCtx {
            r,
            skinned_visible,
            lit_skinned,
            physical_fx,
            ..
        } = self;
        skinned_visible
            .iter()
            .zip(lit_skinned)
            .map(|(b, &sorted)| {
                let physical = b.physical && physical_fx.is_some();
                b.transparent
                    .then_some(())
                    .filter(|_| b.blend == blend)
                    .map(|_| {
                        r.oit_pipeline(
                            Renderer::oit_lit_source(b, true, physical),
                            mode,
                            b.features(true, r.frame_features),
                        )
                    })
                    .unwrap_or(sorted)
            })
            .collect()
    }

    /// Whether any transmissive lit mesh draws before OIT in this frame.
    pub(super) fn has_oit_transmissive(&self) -> bool {
        self.blended_list
            .ranges
            .iter()
            .any(|r| !self.batches[r.0 as usize].blend)
            || self
                .skinned_visible
                .iter()
                .any(|b| b.transparent && !b.blend)
    }

    /// The pixels (x, y, width, height) the surfaces that refract the scene
    /// can cover, and how near the nearest of them can stand (metres of view
    /// depth): what stands behind them is drawn there alone. None when they
    /// are all out of view.
    pub(super) fn glass_reach(&self) -> Option<([u32; 4], f32)> {
        let rigid = self.blended_list.ranges.iter();
        let rigid = rigid.map(|r| &self.batches[r.0 as usize]);
        let skinned = self.skinned_visible.iter().filter(|b| b.transparent);
        self.r.screen_reach(
            self.scene,
            rigid.filter(|b| !b.blend),
            skinned.filter(|b| !b.blend),
        )
    }

    /// A part of the main camera's transparent surfaces under OIT
    /// (`BlendedPart`): the transmissive meshes, the blended surfaces
    /// into the OIT pass of its mode, or the billboards it cannot take
    /// (back to front). Returns the draws.
    pub(super) fn draw_oit_part(&self, pass: &mut wgpu::RenderPass, part: BlendedPart) -> u32 {
        let &DrawCtx {
            r,
            scene,
            batches,
            culled_gpu,
            palette_group,
            skinned_gpu,
            sprite_frame,
            blended_list,
            main_list,
            skinned_visible,
            lit_skinned,
            physical_fx,
            fx_group,
            sprite_fx_group,
            ..
        } = self;
        let billboard_runs = |oit: bool| -> Vec<sprites::SpriteRun> {
            let keep = |run: &sprites::SpriteRun| r.oit_billboard(run, scene).is_some() == oit;
            let boards: Vec<(f32, sprites::SpriteRun)> = sprite_frame
                .billboards
                .iter()
                .filter(|(_, r)| keep(r))
                .copied()
                .collect();
            sprite_frame
                .billboard_shadows
                .iter()
                .filter(|r| keep(r))
                .copied()
                .chain(sprites::draw_runs_of(&boards))
                .collect()
        };
        let mode = match part {
            BlendedPart::Transmissive => None,
            BlendedPart::Glass => Some(oit::Oit::Mark),
            BlendedPart::Oit(m) => Some(m),
            BlendedPart::Rest { marked } => {
                let runs = billboard_runs(false);
                if runs.is_empty() {
                    return 0;
                }
                let n = r.frame_draw_sprites(
                    pass,
                    &runs,
                    sprite_fx_group,
                    &[],
                    None,
                    false,
                    scene,
                    marked,
                );
                pass.set_bind_group(2, fx_group, &[]);
                return n;
            }
        };
        let blend = matches!(part, BlendedPart::Oit(_));
        let part_list = DrawList {
            ranges: blended_list
                .ranges
                .iter()
                .filter(|r| batches[r.0 as usize].blend == blend)
                .copied()
                .collect(),
            indirect: blended_list.indirect,
            ..DrawList::default()
        };
        r.frame_draw_list(DrawListInputs {
            pass,
            list: &part_list,
            lit: true,
            over_prepass: false,
            camera: false,
            current: &mut None,
            physical_fx,
            fx: Some(fx_group),
            batches,
            culled_gpu,
            fx_lean_of: &|fx: &wgpu::BindGroup| self.fx_lean_of(fx),
            oit: mode,
            diffused: false,
        });
        let mut draws = part_list.ranges.len() as u32;
        draws += r.frame_draw_skinned(DrawSkinnedInputs {
            pass,
            list: skinned_visible,
            transparent: true,
            blended: Some(blend),
            material_group: 1,
            palette_at: 3,
            pipelines: &match mode {
                Some(m) => self.oit_skinned(m, blend),
                None => lit_skinned.to_vec(),
            },
            physical_fx,
            palette_group,
            indirect: main_list
                .indirect
                .filter(|_| skinned_gpu)
                .zip(culled_gpu)
                .map(|(g, gc)| (gc, g)),
            // Crowds take this path only when every part is opaque.
            crowds: None,
        });
        if let (true, Some(mode)) = (blend, mode) {
            draws += r.frame_draw_oit_billboards(
                pass,
                &billboard_runs(true),
                sprite_fx_group,
                mode,
                scene,
            );
            pass.set_bind_group(2, fx_group, &[]);
        }
        draws
    }

    /// Draws a list's ranges. Lit passes switch the pipeline when the
    /// batch's (side, blending, effects, shader, physical, lean) changes and
    /// bind each batch's material (and, between standard and physical,
    /// the effect group: `physical_fx`); shadow passes switch on the
    /// side and dissolve (with the material).
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_list(
        &self,
        pass: &mut impl Encode,
        list: &DrawList,
        lit: bool,
        current: &mut Option<LitDrawKey>,
        physical_fx: Option<(&wgpu::BindGroup, &wgpu::BindGroup)>,
        fx: Option<&wgpu::BindGroup>,
    ) -> u32 {
        let &DrawCtx {
            r,
            batches,
            culled_gpu,
            ..
        } = self;
        r.frame_draw_list(DrawListInputs {
            pass,
            list,
            lit,
            over_prepass: false,
            camera: false,
            current,
            physical_fx,
            fx,
            batches,
            culled_gpu,
            fx_lean_of: &|fx: &wgpu::BindGroup| self.fx_lean_of(fx),
            oit: None,
            diffused: false,
        })
    }

    /// The main pass's opaque list, lit as `draw_list`'s. `over_prepass`:
    /// the pass goes on in the depth of the prepass that drew this list
    /// (`post::shares_prepass_depth`), which its cut-outs test and leave
    /// ([`Renderer::over_prepass`]). `diffused`: they leave their light to be
    /// spread (`Renderer::diffuses`).
    pub(super) fn draw_opaque(
        &self,
        pass: &mut impl Encode,
        list: &DrawList,
        over_prepass: bool,
        diffused: bool,
        physical_fx: Option<(&wgpu::BindGroup, &wgpu::BindGroup)>,
        fx: &wgpu::BindGroup,
    ) -> u32 {
        let &DrawCtx {
            r,
            batches,
            culled_gpu,
            ..
        } = self;
        r.frame_draw_list(DrawListInputs {
            pass,
            list,
            lit: true,
            over_prepass,
            camera: true,
            current: &mut None,
            physical_fx,
            fx: Some(fx),
            batches,
            culled_gpu,
            fx_lean_of: &|fx: &wgpu::BindGroup| self.fx_lean_of(fx),
            oit: None,
            diffused,
        })
    }

    /// The skinned batches (`transparent`: which of them) with the
    /// pipelines `pipeline` picks; materials at group `material_group`.
    /// `physical_fx` as in draw_list: the main pass's physical batches
    /// bind their physical groups (their pipelines are in `pipelines`).
    /// `cull_pass`: GPU culling's pass whose kept instances `list` (every
    /// skinned batch) draws; `None`: `list`'s own ranges.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_skinned(
        &self,
        pass: &mut impl Encode,
        list: &[Batch],
        transparent: bool,
        material_group: u32,
        palette_at: u32,
        pipelines: &[Option<&wgpu::RenderPipeline>],
        physical_fx: Option<(&wgpu::BindGroup, &wgpu::BindGroup)>,
        cull_pass: Option<u32>,
    ) -> u32 {
        let &DrawCtx {
            r,
            culled_gpu,
            crowd_cull,
            palette_group,
            skinned_gpu,
            ..
        } = self;
        r.frame_draw_skinned(DrawSkinnedInputs {
            pass,
            list,
            transparent,
            material_group,
            palette_at,
            blended: None,
            pipelines,
            physical_fx,
            palette_group,
            indirect: cull_pass
                .filter(|_| skinned_gpu)
                .zip(culled_gpu)
                .map(|(g, gc)| (gc, g)),
            crowds: cull_pass.zip(crowd_cull).and_then(|(g, cc)| {
                cc.rows_of
                    .get(g as usize)
                    .copied()
                    .flatten()
                    .map(|r| (cc, r))
            }),
        })
    }

    /// Glowing sprites into a glow buffer (group 0 set: the camera's).
    pub(super) fn draw_glow(
        &self,
        pass: &mut wgpu::RenderPass,
        runs: &[sprites::SpriteRun],
    ) -> u32 {
        let &DrawCtx {
            r, glow_fx_group, ..
        } = self;
        r.frame_draw_glow(pass, runs, glow_fx_group)
    }

    /// Trails, ribbons and beams drawn with the 3D scene (layered 2D
    /// trails go with the sprites): the main camera's runs (`StripPart::All`)
    /// or a view's or a mirror's (`StripPart::View`);
    /// `marked` as [`Renderer::frame_draw_sprites`].
    pub(super) fn draw_strips(
        &self,
        pass: &mut impl Encode,
        runs: &[ribbons::RibbonRun],
        part: StripPart,
        marked: bool,
    ) -> u32 {
        let &DrawCtx { r, scene, .. } = self;
        r.frame_draw_strips(
            pass,
            runs,
            scene.frame.debug != DebugView::None,
            part,
            marked,
        )
    }

    /// Sprites and text over a camera's scene, in sorted order: the main
    /// camera's runs with its effect group and metaball fields, or a
    /// view's (`view`: every run tone mapped, no HDR alpha cover), its
    /// layered effect meshes with `effects` ([`Renderer::frame_draw_sprites`]).
    /// Answers the draws made.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_sprites(
        &self,
        pass: &mut wgpu::RenderPass,
        runs: &[sprites::SpriteRun],
        fx: &wgpu::BindGroup,
        fields: &[wgpu::BindGroup],
        effects: Option<(
            &wgpu::BindGroup,
            &crate::particles::effect_mesh::EffectMeshFrame,
        )>,
        view: bool,
        marked: bool,
    ) -> u32 {
        self.r
            .frame_draw_sprites(pass, runs, fx, fields, effects, view, self.scene, marked)
    }

    /// The transparent meshes of `list` and the billboards sorted among
    /// them (`sprites::SpriteFrame::billboards`): the billboards' drop
    /// shadows first, then each billboard before the first run nearer
    /// than it (`DrawList::before`), the rest after the last. `fx`: the
    /// pass's effects group and its sprites' (each pass's group 2).
    /// Returns the draw calls.
    #[allow(clippy::type_complexity, clippy::too_many_arguments)]
    pub(super) fn draw_blended(
        &self,
        pass: &mut wgpu::RenderPass,
        list: &DrawList,
        (boards, shadows): (&[(f32, sprites::SpriteRun)], &[sprites::SpriteRun]),
        (fx, sprite_fx): (&wgpu::BindGroup, &wgpu::BindGroup),
        physical_fx: Option<(&wgpu::BindGroup, &wgpu::BindGroup)>,
        view: bool,
        marked: bool,
    ) -> u32 {
        if boards.is_empty() && shadows.is_empty() {
            self.draw_list(pass, list, true, &mut None, physical_fx, Some(fx));
            return list.ranges.len() as u32;
        }
        let billboards = |pass: &mut wgpu::RenderPass, runs: &[sprites::SpriteRun]| {
            let n = self.draw_sprites(pass, runs, sprite_fx, &[], None, view, marked);
            pass.set_bind_group(2, fx, &[]);
            n
        };
        let meshes = |pass: &mut wgpu::RenderPass, range: std::ops::Range<usize>| {
            let part = DrawList {
                ranges: list.ranges[range.clone()].to_vec(),
                ..DrawList::default()
            };
            self.draw_list(pass, &part, true, &mut None, physical_fx, Some(fx));
            range.len() as u32
        };
        let mut draws = billboards(pass, shadows);
        let (mut drawn, mut start) = (0usize, 0usize);
        for r in 0..=list.ranges.len() {
            let before = list.before.get(r).map_or(boards.len(), |&b| b as usize);
            if before > drawn {
                draws += meshes(pass, start..r);
                draws += billboards(pass, &sprites::draw_runs_of(&boards[drawn..before]));
                (drawn, start) = (before, r);
            }
        }
        draws + meshes(pass, start..list.ranges.len())
    }

    /// The depth prepass of a camera other than the main one (a view's,
    /// a probe face's: views.rs, probes.rs): its opaque `list`, its
    /// opaque skinned batches, the terrain in `frustum` and the
    /// scattered copies `scatter` keeps, through the main prepass's
    /// pipelines (group 0 and 2: `groups`) into `pre`. Returns the draws.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn depth_prepass(
        &self,
        encoder: &mut crate::Encoder,
        label: &str,
        pre: &views::DepthPrepass,
        keep_depth: bool,
        layer: DepthLayer,
        groups: (&wgpu::BindGroup, &wgpu::BindGroup),
        list: &DrawList,
        skinned: &[Batch],
        frustum: &Frustum,
        scatter: Option<DepthScatter<'_>>,
    ) -> u32 {
        let &DrawCtx {
            r,
            batches,
            culled_gpu,
            terrain_indices,
            terrain_draws,
            scatter_batches,
            ..
        } = self;
        let attachment = |view, clear: f64, store| {
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if layer == DepthLayer::Overlay && store == wgpu::StoreOp::Store {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(wgpu::Color {
                            r: clear,
                            g: 0.0,
                            b: 0.0,
                            a: 0.0,
                        })
                    },
                    store,
                },
            })
        };
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some(label),
            color_attachments: &[
                attachment(&pre.gbuffer, 0.0, wgpu::StoreOp::Discard),
                attachment(&pre.lindepth, post::FAR_DEPTH as f64, wgpu::StoreOp::Store),
                attachment(&pre.outline, 0.0, wgpu::StoreOp::Discard),
                attachment(&pre.motion_depth, 0.0, wgpu::StoreOp::Discard),
            ],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &pre.depth,
                depth_ops: Some(wgpu::Operations {
                    load: if layer == DepthLayer::Overlay {
                        wgpu::LoadOp::Load
                    } else {
                        wgpu::LoadOp::Clear(frame::projection::DEPTH_CLEAR)
                    },
                    store: if keep_depth {
                        wgpu::StoreOp::Store
                    } else {
                        wgpu::StoreOp::Discard
                    },
                }),
                stencil_ops: None,
            }),
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_bind_group(0, groups.0, &[]);
        pass.set_bind_group(2, groups.1, &[]);
        let mut draws = 0;
        let indirect = list.indirect.zip(culled_gpu);
        let pass_wide = match indirect {
            Some((g, gc)) if gc.uses_first_instance() => {
                let s = gc.pass_instances_slice(g);
                pass.set_vertex_buffer(1, s);
                pass.set_vertex_buffer(2, s);
                true
            }
            _ => false,
        };
        for &(b, first, count) in &list.ranges {
            let batch = &batches[b as usize];
            let Some(pipeline) = r.prepass_pipeline_of(batch, false) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            let m = &r.rw.cache.materials[batch.material];
            pass.set_bind_group(1, m.array.as_ref().unwrap_or(&m.bind_group), &[]);
            let mesh = &r.rw.cache.meshes[batch.mesh];
            pass.set_vertex_buffer(0, mesh.vertex_slice(batch.compact));
            if !pass_wide {
                let start = first as u64 * INSTANCE_STRIDE;
                let range = start..start + count as u64 * INSTANCE_STRIDE;
                let instances =
                    indirect.map_or(&r.rw.instances.instance_buffer, |(_, gc)| &gc.instances);
                pass.set_vertex_buffer(1, instances.slice(range.clone()));
                pass.set_vertex_buffer(2, instances.slice(range));
            }
            if let Some(previous) = r.rw.cache.previous_vertices(batch.mesh) {
                pass.set_vertex_buffer(3, previous.slice(..));
            }
            pass.set_index_buffer(mesh.index_slice(), wgpu::IndexFormat::Uint32);
            match indirect {
                Some((g, gc)) => {
                    let (args, at) = gc.draw_args(g, b);
                    pass.draw_indexed_indirect(args, at)
                }
                None => pass.draw_indexed(0..mesh.index_count, 0, 0..count),
            }
            draws += 1;
        }
        if layer == DepthLayer::Static {
            return draws;
        }
        let opaque: Vec<Batch> = skinned
            .iter()
            .filter(|b| !b.transparent && r.prepass_pipeline_of(b, true).is_some())
            .map(|b| Batch { ..*b })
            .collect();
        let pipelines: Vec<Option<&wgpu::RenderPipeline>> = opaque
            .iter()
            .map(|b| r.prepass_pipeline_of(b, true))
            .collect();
        draws += self.draw_skinned(&mut pass, &opaque, false, 1, 3, &pipelines, None, None);
        if let Some(indices) = terrain_indices
            && let Some(t) = r.world.terrain.get()
        {
            pass.set_bind_group(3, r.world.terrain_fx.group(false), &[]);
            draws += terrain::draw_levels(
                &mut pass,
                terrain_draws,
                t.passes(),
                indices,
                terrain::TerrainPass::Prepass,
                frustum,
            )
            .0;
        }
        if let Some((keep, view)) = scatter {
            draws += r
                .world
                .scatter
                .get()
                .map_or(Default::default(), |x| {
                    x.draw(
                        &mut pass,
                        scatter::ScatterPass::Prepass,
                        scatter_batches,
                        |m| self.scatter_material(m),
                        |m| self.scatter_mesh(m),
                        keep,
                        Some(groups.1),
                        view,
                        false,
                        None,
                        self.card_source(None),
                    )
                })
                .0;
        }
        draws
    }
}

impl Renderer {
    /// The pixels (x, y, width, height) these batches can cover, and how near
    /// the nearest of them can stand (metres of view depth). None when they
    /// are all out of view.
    pub(super) fn screen_reach<'b>(
        &self,
        scene: &RenderScene,
        rigid: impl Iterator<Item = &'b Batch>,
        skinned: impl Iterator<Item = &'b Batch>,
    ) -> Option<([u32; 4], f32)> {
        let (width, height) = (self.width as f32, self.height as f32);
        let whole = (glam::Vec2::ZERO, glam::vec2(width, height), 0.0);
        let camera = shaken_camera(&scene.frame.camera, scene.frame.shake);
        let view = crate::frame::camera_frame(&camera, width / height, glam::Vec2::ZERO).view_proj;
        let mut rect: Option<(glam::Vec2, glam::Vec2, f32)> = None;
        let mut take = |view: glam::Mat4, bounds: Option<(glam::Vec3, glam::Vec3)>| {
            let (lo, hi, near) = bounds
                .and_then(|(lo, hi)| screen_box(view, lo, hi, width, height))
                .unwrap_or(whole);
            if hi.cmpgt(whole.0).all() && lo.cmplt(whole.1).all() {
                rect = Some(rect.map_or((lo, hi, near), |(a, b, n)| {
                    (a.min(lo), b.max(hi), n.min(near))
                }));
            }
        };
        for b in rigid {
            // Each pane by its own turned box: the batch's reach is of its
            // instances' spheres, which stand metres before a wide pane and
            // left everything there to end fragment by fragment.
            let local = self.rw.cache.meshes[b.mesh].bounds;
            match (b.reach, local) {
                (Some(_), Some((centre, half))) => {
                    for m in self.rw.instances.sorted.transforms_of(b.first, b.count) {
                        take(view * *m, Some((centre - half, centre + half)));
                    }
                }
                _ => take(view, None),
            }
        }
        for b in skinned {
            take(view, b.reach);
        }
        // (The jitter moves an edge by half a pixel; the resolve of a sample
        // reads its own pixel.)
        let (lo, hi, near) = rect?;
        let lo = (lo - 1.0).floor().clamp(whole.0, whole.1);
        let hi = (hi + 1.0).ceil().clamp(whole.0, whole.1);
        let size = hi - lo;
        (size.x > 0.0 && size.y > 0.0).then_some((
            [lo.x as u32, lo.y as u32, size.x as u32, size.y as u32],
            near,
        ))
    }
}

/// The pixels the box `lo`..`hi` covers in `view` of `width` by `height` and
/// the view depth of its nearest corner: none where it reaches behind the
/// eye, no pixels where it lies there whole.
fn screen_box(
    view: glam::Mat4,
    lo: glam::Vec3,
    hi: glam::Vec3,
    width: f32,
    height: f32,
) -> Option<(glam::Vec2, glam::Vec2, f32)> {
    let (mut a, mut b) = (glam::Vec2::INFINITY, glam::Vec2::NEG_INFINITY);
    let mut near = f32::INFINITY;
    let mut behind = 0;
    for k in 0..8 {
        let pick = |bit: u32, lo: f32, hi: f32| if k & bit == 0 { lo } else { hi };
        let corner = glam::vec3(
            pick(1, lo.x, hi.x),
            pick(2, lo.y, hi.y),
            pick(4, lo.z, hi.z),
        );
        let c = view * corner.extend(1.0);
        if c.w <= 1e-4 {
            behind += 1;
            continue;
        }
        let at = glam::vec2(
            (c.x / c.w * 0.5 + 0.5) * width,
            (0.5 - c.y / c.w * 0.5) * height,
        );
        (a, b, near) = (a.min(at), b.max(at), near.min(c.w));
    }
    (behind == 0 || behind == 8).then_some((a, b, near))
}

#[test]
fn a_pane_takes_its_own_pixels_and_one_round_the_eye_the_whole_view() {
    let camera = crate::Camera {
        position: glam::Vec3::ZERO,
        target: -glam::Vec3::Z,
        projection: crate::Projection::Perspective {
            fov_y_degrees: 90.0,
        },
        ..Default::default()
    };
    let view = crate::frame::camera_frame(&camera, 2.0, glam::Vec2::ZERO).view_proj;
    let at = |lo, hi| screen_box(view, lo, hi, 200.0, 100.0);
    // Ten metres off the view is 40 m by 20: the upper right quarter.
    let (lo, hi, near) = at(glam::vec3(0.0, 0.0, -12.0), glam::vec3(20.0, 10.0, -10.0)).unwrap();
    assert!((near - 10.0).abs() < 1e-3);
    assert!(
        lo.distance(glam::vec2(100.0, 0.0)) < 0.01 && hi.distance(glam::vec2(200.0, 50.0)) < 0.01
    );
    assert!(at(glam::vec3(-1.0, -1.0, -2.0), glam::vec3(1.0, 1.0, 1.0)).is_none());
    let (lo, hi, _) = at(glam::vec3(-1.0, -1.0, 1.0), glam::vec3(1.0, 1.0, 2.0)).unwrap();
    assert!(lo.cmpgt(hi).all());
}
