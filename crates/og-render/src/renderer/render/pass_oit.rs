//! The main camera's order-independent transparency (oit.rs): which of
//! its blended surfaces join the OIT pass, their pipelines, and the pass
//! and resolve around them.

use super::*;
use crate::renderer::batches::{Made, variant_job, variants};
use oit::{Oit, Source};

/// A part of the main camera's transparent surfaces, in the order the
/// main pass draws them with OIT: the transmissive meshes (opaque
/// pipelines over the scene copy, depth written) before the OIT pass (and
/// before the copy their nearest depth, `oit::GlassPart::Mark`), the
/// blended surfaces in it, the billboards it cannot take after its
/// resolve, back to front.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BlendedPart {
    Transmissive,
    Glass,
    Oit(Oit),
    /// `marked`: in the main pass's part with the reactive target
    /// (post/reactive.rs).
    Rest {
        marked: bool,
    },
}

impl Renderer {
    /// An OIT pipeline made by [`Renderer::ensure_oit_pipelines`], with
    /// `features`: the frame's, or a batch's ([`Batch::features`]).
    pub(super) fn oit_pipeline(
        &self,
        source: Source,
        mode: Oit,
        features: crate::pipeline_features::Features,
    ) -> Option<&wgpu::RenderPipeline> {
        self.oit
            .pipelines
            .get(&(source, mode, self.samples))
            .and_then(|p| p.get(features))
    }

    /// The OIT pipeline source of a blended batch, as `lit_pipeline_of`
    /// picks its sorted pipeline.
    pub(in crate::renderer) fn oit_lit_source(b: &Batch, skinned: bool, physical: bool) -> Source {
        use oit::LitModule;
        let module = match (physical, b.shader) {
            (true, None) => LitModule::Physical,
            (true, Some(sh)) => LitModule::PhysicalShader(sh),
            (false, _) if b.array => LitModule::Array,
            (false, Some(sh)) => LitModule::Shader(sh),
            (false, None) => LitModule::Standard,
        };
        Source::Lit(module, b.faces, skinned)
    }

    /// The OIT source of a billboard run (or its drop shadow): tone-mapped
    /// alpha sprites without a normal map, and text. Additive and
    /// untonemapped runs (which write the HDR alpha) and normal-mapped or
    /// array sprites stay sorted, drawn after the resolve.
    pub(super) fn oit_billboard(
        &self,
        run: &sprites::SpriteRun,
        scene: &RenderScene,
    ) -> Option<Source> {
        if !run.tone_mapped {
            return None;
        }
        match run.source {
            RunSource::Sprite(SpriteBlend::Alpha, t) if self.normal_group(scene, t).is_none() => {
                Some(Source::Sprite)
            }
            RunSource::Glyphs(og_draw::glyphs::GlyphTier::Color, _) => Some(Source::Sprite),
            RunSource::Glyphs(..) => Some(Source::Msdf),
            _ => None,
        }
    }

    /// Makes the OIT pipelines of `mode` the frame's blended surfaces may
    /// need: its blended batches (and their lightmapped variants), the
    /// blended skinned ones, `billboards`' sources, alpha particles and
    /// strips. Made before culling, so for every blended batch.
    #[allow(clippy::too_many_arguments)]
    pub(in crate::renderer) fn ensure_oit_pipelines(
        &mut self,
        mode: Oit,
        batches: &[Batch],
        skinned: &[Batch],
        billboards: &[Source],
        particles: &[Source],
        strips: &[Source],
        shaders: &[MaterialShader],
    ) {
        let samples = self.samples;
        self.ensure_oit_resolve(mode, &self.frame_samples(), None);
        // The weighted mode's front layer is marked by a pass of its own.
        let modes: &[Oit] = if mode == Oit::Front {
            &[Oit::Front, Oit::Mark]
        } else {
            &[mode]
        };
        let mut wanted: Vec<Source> = Vec::new();
        for b in batches.iter().filter(|b| b.transparent && b.blend) {
            let physical = b.physical && self.lit.physical.is_some();
            wanted.push(Self::oit_lit_source(b, false, physical));
            if let Some(f) = Self::lightmap_family(&self.lights.lightmaps, b, physical) {
                wanted.push(Source::Lightmap(f, b.faces));
            }
        }
        for b in skinned.iter().filter(|b| b.transparent && b.blend) {
            let physical = b.physical && self.lit.physical.is_some();
            wanted.push(Self::oit_lit_source(b, true, physical));
        }
        wanted.extend_from_slice(billboards);
        wanted.extend_from_slice(particles);
        for &src in strips {
            if matches!(src, Source::Strip(_) | Source::StripHook(..))
                && self.strips.gpu_trails.is_none()
            {
                continue;
            }
            wanted.push(src);
        }
        let mut wanted: Vec<(Source, Oit)> = wanted
            .iter()
            .flat_map(|&s| modes.iter().map(move |&m| (s, m)))
            .collect();
        // What refracts the scene marks where it stands.
        if mode.arena() {
            let glass = |b: &&Batch| b.transparent && b.transmissive;
            for b in batches.iter().filter(glass) {
                let physical = b.physical && self.lit.physical.is_some();
                wanted.push((Self::oit_lit_source(b, false, physical), Oit::Mark));
                if let Some(f) = Self::lightmap_family(&self.lights.lightmaps, b, physical) {
                    wanted.push((Source::Lightmap(f, b.faces), Oit::Mark));
                }
            }
            for b in skinned.iter().filter(glass) {
                let physical = b.physical && self.lit.physical.is_some();
                wanted.push((Self::oit_lit_source(b, true, physical), Oit::Mark));
            }
        }
        for (source, mode) in wanted {
            if self.oit.pipelines.contains_key(&(source, mode, samples)) {
                continue;
            }
            let frame = &self.shared.frame_layout;
            let device = self.device.clone();
            // Each made by a job owning what it reads, on the compile
            // workers natively; the built-in lit shader's in the variant for
            // the frame's features and the full one (pipeline_features.rs).
            let filter = crate::pipeline_features::Features::FILTERS;
            let (declared, job) = match source {
                Source::Lit(module, faces, skinned) => {
                    use oit::LitModule;
                    let physical =
                        matches!(module, LitModule::Physical | LitModule::PhysicalShader(_));
                    let (name, groups, shader, declared): (
                        &'static str,
                        [&wgpu::BindGroupLayout; 2],
                        &wgpu::ShaderModule,
                        _,
                    ) = match module {
                        LitModule::Standard => (
                            "pbr (oit)",
                            [&self.shared.material_layout, &self.shared.fx_layout],
                            self.lit.pbr_shader.get(),
                            self.lit.pbr_shader.declared,
                        ),
                        LitModule::Shader(sh) => (
                            "pbr (oit)",
                            [&self.shared.material_layout, &self.shared.fx_layout],
                            &self.rw.cache.shaders[sh],
                            filter,
                        ),
                        LitModule::Array => {
                            let a = self.lit.array_maps.as_ref().expect("an array batch");
                            (
                                "pbr array maps (oit)",
                                [&a.layout, &self.shared.fx_layout],
                                &a.module,
                                filter,
                            )
                        }
                        LitModule::Physical | LitModule::PhysicalShader(_) => {
                            let p = self.lit.physical.as_ref().expect("a physical batch");
                            let (shader, declared) = match module {
                                LitModule::PhysicalShader(sh) => {
                                    (&self.rw.cache.physical_shaders[&sh], filter)
                                }
                                _ => (&p.module, p.declared),
                            };
                            (
                                "physical (oit)",
                                [&p.material_layout, &p.fx_layout],
                                shader,
                                declared,
                            )
                        }
                    };
                    let (name, rest): (&'static str, Vec<&wgpu::BindGroupLayout>) = if skinned {
                        let name = match name {
                            "pbr (oit)" => "pbr skinned (oit)",
                            "pbr array maps (oit)" => "pbr array maps skinned (oit)",
                            _ => "physical skinned (oit)",
                        };
                        (
                            name,
                            vec![groups[0], groups[1], &self.shared.palette_layout],
                        )
                    } else {
                        (name, groups.to_vec())
                    };
                    let layout = self.oit.layout(&device, name, mode, frame, &rest).clone();
                    let shader = shader.clone();
                    const PLAIN: &[Option<wgpu::VertexBufferLayout<'static>>] =
                        &[Some(VERTEX_LAYOUT), Some(INSTANCE_LAYOUT)];
                    const SKIN: &[Option<wgpu::VertexBufferLayout<'static>>] = &[
                        Some(VERTEX_LAYOUT),
                        Some(skin::SKINNED_INSTANCE_LAYOUT),
                        Some(skin::SKIN_VERTEX_LAYOUT),
                    ];
                    let job = variant_job(move |off| {
                        Made::Desc(oit::pipeline_desc(
                            off,
                            faces.front(),
                            HdrPipeline {
                                alpha_to_coverage: false,
                                label: name,
                                layout: &layout,
                                module: &shader,
                                vs: match (physical, skinned) {
                                    (false, false) => "vs",
                                    (false, true) => "vs_skinned",
                                    (true, false) => "vs_physical",
                                    (true, true) => "vs_physical_skinned",
                                },
                                fs: "fs",
                                buffers: if skinned { SKIN } else { PLAIN },
                                cull: faces.cull(),
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::Greater,
                                blend: None,
                                samples,
                            },
                            mode,
                        ))
                    });
                    (declared, job)
                }
                Source::Lightmap(family, faces) => {
                    use lightmap::Family;
                    let lightmap_fx = self
                        .shared
                        .fx_lean_layout
                        .as_ref()
                        .unwrap_or(&self.shared.fx_layout);
                    let (name, groups, shader, declared): (
                        &'static str,
                        [&wgpu::BindGroupLayout; 2],
                        &wgpu::ShaderModule,
                        _,
                    ) = match family {
                        Family::Standard | Family::Compact => (
                            "lightmapped (oit)",
                            [&self.shared.material_layout, lightmap_fx],
                            self.lit.pbr_shader.get(),
                            self.lit.pbr_shader.declared,
                        ),
                        Family::Shader(sh) => (
                            "lightmapped (oit)",
                            [&self.shared.material_layout, lightmap_fx],
                            &self.rw.cache.shaders[sh],
                            filter,
                        ),
                        Family::Array => {
                            let a = self.lit.array_maps.as_ref().expect("an array batch");
                            (
                                "lightmapped array maps (oit)",
                                [&a.layout, lightmap_fx],
                                &a.module,
                                filter,
                            )
                        }
                        Family::Physical | Family::PhysicalShader(_) => {
                            let p = self.lit.physical.as_ref().expect("a physical batch");
                            let (shader, declared) = match family {
                                Family::PhysicalShader(sh) => {
                                    (&self.rw.cache.physical_shaders[&sh], filter)
                                }
                                _ => (&p.module, p.declared),
                            };
                            (
                                "lightmapped physical (oit)",
                                [&p.material_layout, &p.fx_layout],
                                shader,
                                declared,
                            )
                        }
                    };
                    let pages = self.lights.lightmaps.pages_layout();
                    let layout = self
                        .oit
                        .layout(&device, name, mode, frame, &[groups[0], groups[1], pages])
                        .clone();
                    let shader = shader.clone();
                    let job = variant_job(move |off| {
                        Made::Desc(lightmap::Lightmaps::oit_pipeline_desc(
                            family, &layout, &shader, faces, samples, mode, off,
                        ))
                    });
                    (declared, job)
                }
                Source::Sprite | Source::Msdf => {
                    let layout = self
                        .oit
                        .layout(
                            &device,
                            "sprite (oit)",
                            mode,
                            frame,
                            &[&self.sprite.sprite_layout, &self.sprite.sprite_fx_layout],
                        )
                        .clone();
                    let shader = self.sprite.sprite_shader.get().clone();
                    let job = variant_job(move |off| {
                        Made::Desc(oit::pipeline_desc(
                            off,
                            wgpu::FrontFace::Ccw,
                            HdrPipeline {
                                alpha_to_coverage: false,
                                label: "billboard",
                                layout: &layout,
                                module: &shader,
                                vs: "vs",
                                fs: if source == Source::Msdf {
                                    "fs_msdf"
                                } else {
                                    "fs"
                                },
                                buffers: SPRITE_BUFFERS,
                                cull: None,
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::GreaterEqual,
                                blend: None,
                                samples,
                            },
                            mode,
                        ))
                    });
                    (filter, job)
                }
                Source::Ribbon(_)
                | Source::Strip(_)
                | Source::RibbonHook(..)
                | Source::StripHook(..) => {
                    let (strip, look, hook) = match source {
                        Source::Ribbon(l) => (false, l, None),
                        Source::Strip(l) => (true, l, None),
                        Source::RibbonHook(l, h) => (false, l, Some(h)),
                        Source::StripHook(l, h) => (true, l, Some(h)),
                        _ => unreachable!(),
                    };
                    let mut rest = vec![&self.sprite.sprite_layout];
                    if strip {
                        rest.push(
                            &self
                                .strips
                                .gpu_trails
                                .as_ref()
                                .expect("checked above")
                                .draw_layout,
                        );
                    } else {
                        rest.push(&self.particles.gpu.effects.strip_layout);
                    }
                    rest.push(&self.particles.gpu.effects.layout);
                    let name = if strip { "strip (oit)" } else { "ribbon (oit)" };
                    let layout = self.oit.layout(&device, name, mode, frame, &rest).clone();
                    let shader = match hook {
                        None => self.strips.ribbon_shader.get().clone(),
                        Some(h) => self.strips.hook_module(&device, h, shaders),
                    };
                    let job = variant_job(move |off| {
                        Made::Desc(oit::pipeline_desc(
                            off,
                            wgpu::FrontFace::Ccw,
                            HdrPipeline {
                                alpha_to_coverage: false,
                                label: name,
                                layout: &layout,
                                module: &shader,
                                vs: if strip { "vs_strip" } else { "vs" },
                                fs: look.fs(),
                                buffers: if strip { &[] } else { RIBBON_BUFFERS },
                                cull: None,
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::GreaterEqual,
                                blend: None,
                                samples,
                            },
                            mode,
                        ))
                    });
                    (filter, job)
                }
                Source::Particles(kind, double_sided, hook) => {
                    let layout = self
                        .oit
                        .layout(
                            &device,
                            "particles (oit)",
                            mode,
                            frame,
                            &[
                                &self.sprite.sprite_layout,
                                &self.particles.gpu.draw_layout,
                                &self.particles.gpu.effects.layout,
                            ],
                        )
                        .clone();
                    let shader = match hook {
                        Some(h) => self.particles.gpu.hook_module(&device, h, shaders),
                        None => self.particles.gpu.draw_module.get().clone(),
                    };
                    const BILLBOARD: &[Option<wgpu::VertexBufferLayout<'static>>] =
                        &[Some(particles_gpu::PARTICLE_LAYOUT)];
                    const TRAIL: &[Option<wgpu::VertexBufferLayout<'static>>] = &[
                        Some(particles_gpu::PARTICLE_LAYOUT),
                        Some(particles_gpu::TRAIL_LAYOUT),
                    ];
                    const MESH: &[Option<wgpu::VertexBufferLayout<'static>>] = &[
                        Some(particles_gpu::PARTICLE_LAYOUT),
                        Some(particles_gpu::MESH_LAYOUT),
                    ];
                    let (vs, fs, buffers, cull) = match kind {
                        oit::ParticleOit::Billboard => ("vs", "fs", BILLBOARD, None),
                        oit::ParticleOit::Trail => ("vs_trail", "fs", TRAIL, None),
                        oit::ParticleOit::Mesh => (
                            "vs_mesh",
                            "fs_mesh",
                            MESH,
                            (!double_sided).then_some(wgpu::Face::Back),
                        ),
                    };
                    let job = variant_job(move |off| {
                        Made::Desc(oit::pipeline_desc(
                            off,
                            wgpu::FrontFace::Ccw,
                            HdrPipeline {
                                alpha_to_coverage: false,
                                label: "particles",
                                layout: &layout,
                                module: &shader,
                                vs,
                                fs,
                                buffers,
                                cull,
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::GreaterEqual,
                                blend: None,
                                samples,
                            },
                            mode,
                        ))
                    });
                    (filter, job)
                }
                Source::EffectMesh(kind) => {
                    let (label, one) = match kind.posed {
                        false => ("effect meshes (oit)", &self.sprite.sprite_layout),
                        true => (
                            "effect meshes (posed, oit)",
                            &self.particles.gpu.effect_meshes.posed_layout,
                        ),
                    };
                    let layout = self
                        .oit
                        .layout(
                            &device,
                            label,
                            mode,
                            frame,
                            &[
                                one,
                                &self.particles.gpu.draw_layout,
                                &self.particles.gpu.effects.layout,
                            ],
                        )
                        .clone();
                    let shader = self
                        .particles
                        .gpu
                        .effect_meshes
                        .shader_module(&device, kind.hook, shaders);
                    let job = variant_job(move |off| {
                        Made::Desc(oit::pipeline_desc(
                            off,
                            wgpu::FrontFace::Ccw,
                            HdrPipeline {
                                alpha_to_coverage: false,
                                label: "effect meshes (oit)",
                                layout: &layout,
                                module: &shader,
                                vs: kind.vs(),
                                fs: "fs_effect_mesh",
                                buffers: kind.buffers(),
                                cull: kind.cull(),
                                depth_write: false,
                                depth_compare: wgpu::CompareFunction::GreaterEqual,
                                blend: None,
                                samples,
                            },
                            mode,
                        ))
                    });
                    (filter, job)
                }
            };
            let pipeline = variants(
                &self.device,
                declared.lit(),
                Some((self.frame_features, crate::deferred::Priority::Frame)),
                job,
            );
            self.oit.pipelines.insert((source, mode, samples), pipeline);
        }
    }

    /// The billboard runs (drop shadows, then billboards) that join the
    /// OIT pass, with their OIT pipelines; group 2 is left as `sprite_fx`.
    /// Returns the draws.
    pub(super) fn frame_draw_oit_billboards(
        &self,
        pass: &mut wgpu::RenderPass,
        runs: &[sprites::SpriteRun],
        sprite_fx: &wgpu::BindGroup,
        mode: Oit,
        scene: &RenderScene,
    ) -> u32 {
        let mut draws = 0;
        let mut current = None;
        for run in runs {
            let Some(source) = self.oit_billboard(run, scene) else {
                continue;
            };
            if draws == 0 {
                pass.set_bind_group(2, sprite_fx, &[]);
            }
            if current != Some(source) {
                let Some(p) = self.oit_pipeline(source, mode, self.frame_features) else {
                    continue;
                };
                pass.set_pipeline(p);
                current = Some(source);
            }
            let group = match run.source {
                RunSource::Sprite(_, None) => &self.sprite.white_sprite_group,
                RunSource::Sprite(_, Some(t)) => self.rw.cache.sprite_groups[t.index()]
                    .as_ref()
                    .expect("made before the pass"),
                RunSource::Glyphs(tier, page) => match self.paint.glyph_group(tier, page) {
                    Some(g) => g,
                    None => continue,
                },
                _ => unreachable!("oit_billboard takes sprites and text"),
            };
            pass.set_bind_group(1, group, &[]);
            let start = run.first as u64 * SPRITE_STRIDE;
            pass.set_vertex_buffer(
                0,
                self.sprite
                    .sprite_buffer
                    .slice(start..start + run.count as u64 * SPRITE_STRIDE),
            );
            pass.draw(0..6, 0..run.count);
            draws += 1;
        }
        draws
    }

    /// What the resolve over `scene` leaves in the HDR target's alpha.
    pub(super) fn oit_share(&self, scene: &RenderScene) -> Option<oit::Share> {
        if self.has_plate(scene) || self.authored_environment(scene) {
            Some(oit::Share::Tone)
        } else {
            (scene.look.stylise.prints_shadow()).then_some(oit::Share::Clear)
        }
    }

    /// Makes the pipelines of the resolve's second draw (oit.rs `Resolver`).
    pub(super) fn ensure_oit_share(&mut self, mode: Oit, share: oit::Share) {
        self.ensure_oit_resolve(mode, &self.frame_samples(), Some(share));
    }

    /// This frame's samples and, where it has the reactive target
    /// (post/reactive.rs), its twin's.
    fn frame_samples(&self) -> Vec<u32> {
        let marked = (self.marking.attached()).then(|| self.marking.samples(self.samples));
        std::iter::once(self.samples).chain(marked).collect()
    }

    pub(in crate::renderer) fn ensure_oit_resolve(
        &mut self,
        mode: Oit,
        samples: &[u32],
        share: Option<oit::Share>,
    ) {
        let list_limit = (mode == Oit::List)
            .then(|| (self.oit).list_layers(self.width, self.height, self.samples));
        for &samples in samples {
            self.oit
                .resolver
                .ensure(&self.device, samples, list_limit, share);
        }
    }

    /// Draws Weighted/Front OIT resolve directly inside the open Main render
    /// pass (avoiding a separate MSAA HDR load/store spill); `marked`: the
    /// pass carries the reactive target, where it marks its coverage;
    /// `share`: [`Renderer::oit_share`].
    pub(super) fn draw_oit_resolve(
        &self,
        pass: &mut wgpu::RenderPass<'_>,
        mode: Oit,
        marked: bool,
        share: Option<oit::Share>,
    ) -> u32 {
        debug_assert!(
            mode != Oit::List,
            "Oit::List binds depth and uses encode_oit_resolve"
        );
        let samples = if marked {
            self.marking.samples(self.samples)
        } else {
            self.samples
        };
        let Some((layout, pipeline)) = self.oit.resolver.get(samples, None, None) else {
            return 0;
        };
        let accum = self.graph.view(GraphTarget::OitAccum);
        let reveal = self.graph.view(GraphTarget::OitReveal);
        let front = self.graph.view(GraphTarget::OitFront);
        let emit = self.graph.view(GraphTarget::OitEmit);
        let key = (
            layout.clone(),
            [accum.clone(), reveal.clone(), front.clone(), emit.clone()],
            None,
        );
        let mut cache = self.oit.resolve_cache.borrow_mut();
        let group = cache.get_or_insert_with(key, || {
            let resources = [
                wgpu::BindingResource::TextureView(accum),
                wgpu::BindingResource::TextureView(reveal),
                wgpu::BindingResource::TextureView(front),
                wgpu::BindingResource::TextureView(emit),
            ];
            bind_group(&self.device, "oit resolve", layout, &resources)
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        pass.draw(0..3, 0..1);
        if share.is_some()
            && let Some((_, share)) = self.oit.resolver.get(samples, None, share)
        {
            pass.set_pipeline(share);
            pass.draw(0..3, 0..1);
            return 2;
        }
        1
    }

    /// The resolve of the linked-list OIT pass over the HDR target (per sample
    /// under MSAA, into `hdr-msaa`): its own pass, which reads the depth the
    /// linked lists test their nodes against. With `reactive`, the reactive
    /// target (post/reactive.rs) beside it, cleared and marked with the
    /// coverage; `share`: as [`Renderer::draw_oit_resolve`].
    pub(super) fn encode_oit_resolve(
        &self,
        encoder: &mut crate::Encoder,
        mode: Oit,
        reactive: Option<(&wgpu::TextureView, bool)>,
        rect: Option<[u32; 4]>,
        share: Option<oit::Share>,
    ) -> u32 {
        let list = mode == Oit::List;
        let list_limit = list.then(|| {
            self.oit
                .arena
                .as_ref()
                .map_or(oit::DEFAULT_TRANSPARENCY_LAYERS, |a| a.size.nodes_per_pixel)
        });
        let samples = if reactive.is_some() {
            self.marking.samples(self.samples)
        } else {
            self.samples
        };
        let Some((layout, pipeline)) = self.oit.resolver.get(samples, list_limit, None) else {
            return 0;
        };
        let accum = self.graph.view(GraphTarget::OitAccum);
        let reveal = self.graph.view(GraphTarget::OitReveal);
        let front = self.graph.view(GraphTarget::OitFront);
        let emit = self.graph.view(GraphTarget::OitEmit);
        let list_extra = list.then(|| {
            let depth = self.graph.view(GraphTarget::Depth);
            let arena = self.oit.arena.as_ref().expect("a list frame's arena");
            (depth, &arena.buffer)
        });
        let key = (
            layout.clone(),
            [accum.clone(), reveal.clone(), front.clone(), emit.clone()],
            list_extra.map(|(d, b)| (d.clone(), b.clone())),
        );
        let mut cache = self.oit.resolve_cache.borrow_mut();
        let group = cache.get_or_insert_with(key, || {
            let mut resources = vec![
                wgpu::BindingResource::TextureView(accum),
                wgpu::BindingResource::TextureView(reveal),
                wgpu::BindingResource::TextureView(front),
                wgpu::BindingResource::TextureView(emit),
            ];
            if let Some((depth, buffer)) = list_extra {
                resources.push(wgpu::BindingResource::TextureView(depth));
                resources.push(buffer.as_entire_binding());
            }
            bind_group(&self.device, "oit resolve", layout, &resources)
        });
        let view = if self.samples > 1 {
            self.graph.view(GraphTarget::HdrMsaa)
        } else {
            self.graph.view(GraphTarget::Hdr)
        };
        let attachments = [
            Some(wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Load,
                    store: wgpu::StoreOp::Store,
                },
            }),
            reactive.map(|(view, clear)| wgpu::RenderPassColorAttachment {
                view,
                depth_slice: None,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: if clear {
                        wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT)
                    } else {
                        wgpu::LoadOp::Load
                    },
                    store: wgpu::StoreOp::Store,
                },
            }),
        ];
        let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("oit resolve"),
            color_attachments: &attachments[..1 + usize::from(reactive.is_some())],
            depth_stencil_attachment: None,
            timestamp_writes: None,
            occlusion_query_set: None,
            multiview_mask: None,
        });
        pass.set_pipeline(pipeline);
        pass.set_bind_group(0, group, &[]);
        if let Some([x, y, w, h]) = rect {
            pass.set_scissor_rect(x, y, w, h);
        }
        pass.draw(0..3, 0..1);
        if share.is_some()
            && let Some((_, share)) = self.oit.resolver.get(samples, list_limit, share)
        {
            pass.set_pipeline(share);
            pass.draw(0..3, 0..1);
            return 2;
        }
        1
    }
}
