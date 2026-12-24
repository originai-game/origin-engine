//! Render graph realization, typed target view lookup, [`TransientLayoutKey`]
//! caching, and post pass encoding.

use super::*;
use crate::graph::{GraphTarget, PassKey, TransientLayoutKey};

mod ao;
mod bloom;
mod chain;
mod contact_shadows;
mod cx;
mod exposure;
mod fx;
mod lens_flare;
mod motion;
mod outline;
mod screen;
mod temporal;
mod tonemap;
use cx::*;

struct Bindings {
    depth_mips: Option<wgpu::BindGroup>,
    color_mips: Option<Pair>,
    fx: fx::Fx,
    motion: Option<motion::Motion>,
    contact: Option<contact_shadows::ContactShadows>,
    probe_light: Option<probe_light::ProbeLightBind>,
    water_light: Option<probe_light::ProbeLightBind>,
    gi_denoise: Option<gi_denoise::GiDenoiseBind>,
    temporal: temporal::Temporal,
    exposure: exposure::Exposure,
    bloom: bloom::Bloom,
    flare: lens_flare::LensFlare,
    lens_rain: Option<Pair>,
    tonemap: tonemap::Tonemap,
    chain: chain::Chain,
}

impl Bindings {
    fn new(cx: &BindCx) -> Bindings {
        let black = &cx.passes.black;
        let prev_lit = |slot: usize| match (cx.history(), &cx.persistent.gi) {
            (Some(h), _) => &h[1 - slot],
            (None, Some((_, g))) => &g[1 - slot],
            (None, None) => black,
        };
        Bindings {
            depth_mips: cx.graph.depth_mips().map(|mips| {
                cx.passes
                    .depth_mips
                    .bind(cx.device, &cx.passes.fx_buffer, cx.depth(), mips)
            }),
            color_mips: cx.graph.color_mips().map(|mips| {
                cx.pair(|slot| cx.passes.color_mips.bind(cx.device, prev_lit(slot), mips))
            }),
            fx: fx::Fx::bind(cx),
            motion: motion::Motion::bind(cx),
            contact: contact_shadows::ContactShadows::bind(cx),
            probe_light: cx.has(FramePass::ProbeLight).then(|| {
                cx.passes.probe_light.bind(
                    cx.device,
                    &probe_light::ProbeLightInputs {
                        fx: &cx.passes.fx_buffer,
                        depth: cx.depth(),
                        surface: cx.gbuffer(),
                        field: cx.field,
                        sampler: &cx.passes.sampler,
                        out: &[2, 3].map(|layer| cx.view(GraphTarget::AoLayer(layer))),
                    },
                )
            }),
            water_light: cx.has(FramePass::WaterLight).then(|| {
                cx.passes.water_light.bind(
                    cx.device,
                    &probe_light::ProbeLightInputs {
                        fx: &cx.passes.fx_buffer,
                        depth: cx.depth(),
                        surface: cx.view(GraphTarget::UnderDepth),
                        field: cx.field,
                        sampler: &cx.passes.sampler,
                        out: &[cx.view(GraphTarget::WaterLight)],
                    },
                )
            }),
            gi_denoise: cx.has(FramePass::GiDenoise).then(|| {
                cx.passes.gi_denoise.bind(
                    cx.device,
                    &cx.passes.fx_buffer,
                    cx.view(GraphTarget::AoRaw),
                    cx.depth(),
                    cx.gbuffer(),
                    cx.graph
                        .try_view(GraphTarget::AoBlur)
                        .unwrap_or_else(|| cx.view(GraphTarget::AoLayer(0))),
                )
            }),
            temporal: temporal::Temporal::bind(cx),
            exposure: exposure::Exposure::bind(cx),
            bloom: bloom::Bloom::bind(cx),
            flare: lens_flare::LensFlare::bind(cx),
            lens_rain: cx.has(FramePass::LensRain).then(|| {
                let rain = &cx.passes.lens_rain;
                cx.pair(|slot| {
                    let lit = tex(cx.stage(cx.targets.after_blur, slot));
                    cx.group("lens rain", &rain.layout, &[lit, cx.sampler()])
                })
            }),
            tonemap: tonemap::Tonemap::bind(cx),
            chain: chain::Chain::bind(cx),
        }
    }

    fn encode(&self, encoder: &mut crate::Encoder, cx: &PostCx, pass: FramePass) -> Option<u32> {
        if pass == FramePass::DepthMips {
            let group = self.depth_mips.as_ref().expect("depth mips bound");
            let mips = cx.graph.depth_mips().expect("depth mips realized");
            cx.passes.depth_mips.encode(encoder, group, mips.size());
            let mut dispatches = 1;
            if let (Some(groups), Some(cm)) = (&self.color_mips, cx.graph.color_mips()) {
                cx.passes
                    .color_mips
                    .encode(encoder, &groups[cx.slot], cm.source_size());
                dispatches += 1;
            }
            return Some(dispatches);
        }
        if pass == FramePass::Contact {
            let contact = self.contact.as_ref().expect("contact bound");
            return Some(contact.encode(encoder, cx));
        }
        if pass == FramePass::ProbeLight {
            let bind = self.probe_light.as_ref().expect("probe light bound");
            return Some(cx.passes.probe_light.encode(encoder, bind));
        }
        if pass == FramePass::WaterLight {
            let bind = self.water_light.as_ref().expect("water light bound");
            return Some(cx.passes.water_light.encode(encoder, bind));
        }
        if pass == FramePass::GiDenoise {
            let bind = self.gi_denoise.as_ref().expect("gi denoise bound");
            return Some(cx.passes.gi_denoise.encode(encoder, bind, cx.slot));
        }
        if pass == FramePass::LensRain {
            let groups = self.lens_rain.as_ref().expect("lens rain bound");
            let target = cx.graph.view(GraphTarget::HdrLensRain);
            return Some(cx.passes.lens_rain.draw(encoder, target, &groups[cx.slot]));
        }
        if pass == FramePass::MotionBlur {
            return Some(
                self.motion
                    .as_ref()
                    .expect("motion bound")
                    .encode(encoder, cx),
            );
        }
        self.fx
            .encode(encoder, cx, pass)
            .or_else(|| self.temporal.encode(encoder, cx, pass))
            .or_else(|| self.exposure.encode(encoder, cx, pass))
            .or_else(|| self.bloom.encode(encoder, cx, pass))
            .or_else(|| self.flare.encode(encoder, cx, pass))
            .or_else(|| self.tonemap.encode(encoder, cx, pass))
            .or_else(|| self.chain.encode(encoder, cx, pass))
    }
}

const POOL_KEEP_FRAMES: u64 = 120;

type CachedPlan = (
    Vec<FramePass>,
    GraphConfig,
    std::sync::Arc<GraphPlan>,
    Vec<FramePass>,
);

/// The frame's realized render graph with [`TransientLayoutKey`] caching:
/// adding/removing non-transient passes (dynamic `LocalFace`, `Cascade`,
/// `Probes`, or pre-graph compute passes) preserves realized textures and
/// post `Bindings` without rebuilding them.
#[derive(Default)]
pub(crate) struct FrameGraph {
    passes: Vec<FramePass>,
    cfg: Option<GraphConfig>,
    layout_key: Option<TransientLayoutKey>,
    order: Vec<FramePass>,
    plan: Option<std::sync::Arc<GraphPlan>>,
    /// Bounded 8-entry LRU cache of compiled `(passes, cfg) -> (plan, order)`
    /// so toggling time-sliced passes avoids recompiling the render graph DAG.
    plan_cache: Vec<CachedPlan>,
    pool: Vec<(TargetDesc, u64, wgpu::TextureView)>,
    active_pool_slots: Vec<usize>,
    views: HashMap<GraphTarget, wgpu::TextureView>,
    realized: Vec<(GraphTarget, wgpu::TextureView)>,
    depth_mips: Option<depth_mips::DepthMips>,
    color_mips: Option<depth_mips::ColorMips>,
    bloom_spd: Option<bloom_spd::BloomSpd>,
    bindings: Option<Bindings>,
    epoch: u64,
    pub generation: u64,
}

impl FrameGraph {
    pub fn target_bytes(&self) -> u64 {
        self.pool
            .iter()
            .map(|(_, _, v)| crate::gpu::texture::view_bytes(v))
            .sum()
    }

    pub fn invalidate(&mut self) {
        let generation = self.generation + 1;
        *self = FrameGraph::default();
        self.generation = generation;
    }

    pub fn invalidate_plan(&mut self) {
        self.plan = None;
        self.plan_cache.clear();
        self.cfg = None;
        self.layout_key = None;
        self.bindings = None;
        self.views.clear();
        self.realized.clear();
        self.active_pool_slots.clear();
        self.generation += 1;
    }

    pub fn plan(&self) -> Option<&GraphPlan> {
        self.plan.as_deref()
    }

    pub fn barriers_for(&self, pass: FramePass) -> Option<&crate::graph::PassBarriers> {
        self.plan
            .as_ref()?
            .barriers_for(crate::graph::PassKey::Frame(pass))
    }

    pub fn order(&self) -> &[FramePass] {
        &self.order
    }

    pub fn transient_textures(&self) -> usize {
        self.plan.as_ref().map_or(0, |p| p.physical().len())
    }

    pub fn view(&self, target: GraphTarget) -> &wgpu::TextureView {
        self.views
            .get(&target)
            .unwrap_or_else(|| panic!("render graph target '{}' is not realized", target.label()))
    }

    pub fn try_view(&self, target: GraphTarget) -> Option<&wgpu::TextureView> {
        self.views.get(&target)
    }

    pub fn custom_post_views<'a>(
        &'a self,
        persistent: &'a Persistent,
        i: u32,
        slot: usize,
    ) -> (&'a wgpu::TextureView, &'a wgpu::TextureView) {
        let read = match i {
            0 => match lit_targets(&self.order).before_custom {
                Some(t) => self.view(t),
                None => &persistent.history.as_ref().expect("TAA history")[slot],
            },
            i => self.view(GraphTarget::CustomPost((i - 1) as u8)),
        };
        (read, self.view(GraphTarget::CustomPost(i as u8)))
    }

    #[allow(clippy::type_complexity)]
    pub fn fsr_views<'a>(
        &'a self,
        none: &'a wgpu::TextureView,
        persistent: &'a Persistent,
        slot: usize,
    ) -> Option<(
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
        Option<(&'a wgpu::TextureView, &'a wgpu::TextureView)>,
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
        &'a wgpu::TextureView,
    )> {
        let history = persistent.history.as_ref()?;
        if !self.order.contains(&FramePass::Taa) {
            return None;
        }
        let prepass = self
            .try_view(GraphTarget::GBuffer)
            .zip(self.try_view(GraphTarget::LinDepth));
        Some((
            self.view(lit_targets(&self.order).main),
            self.view(GraphTarget::Depth),
            prepass,
            self.try_view(GraphTarget::Reactive).unwrap_or(none),
            &history[slot],
            &history[1 - slot],
        ))
    }

    pub fn depth_mips(&self) -> Option<&depth_mips::DepthMips> {
        self.depth_mips.as_ref()
    }

    pub fn color_mips(&self) -> Option<&depth_mips::ColorMips> {
        self.color_mips.as_ref()
    }

    pub fn bloom_spd(&self) -> Option<&bloom_spd::BloomSpd> {
        self.bloom_spd.as_ref()
    }

    pub fn depth_mips_view(&self) -> Option<&wgpu::TextureView> {
        self.depth_mips.as_ref().map(depth_mips::DepthMips::view)
    }

    pub fn used_after(&self, pass: FramePass, target: GraphTarget) -> bool {
        let Some(plan) = &self.plan else {
            return true;
        };
        let Some(at) = plan.position_of(PassKey::Frame(pass)) else {
            return true;
        };
        plan.lifetime(target).is_none_or(|(_, last)| last > at)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        passes: Vec<FramePass>,
        cfg: &GraphConfig,
        post: &PostPasses,
        persistent: &Persistent,
        field: (&wgpu::Buffer, &wgpu::TextureView),
        lut: (Option<(u64, usize)>, &wgpu::TextureView),
        stylise: (
            &wgpu::TextureView,
            &wgpu::TextureView,
            &wgpu::TextureView,
            u64,
        ),
    ) -> Result<(), GraphError> {
        self.epoch = self.epoch.wrapping_add(1);
        let epoch = self.epoch;
        let same_cfg = self.cfg.as_ref() == Some(cfg);
        let same_inputs = same_cfg
            && self.layout_key.as_ref().is_some_and(|k| {
                k.lut_key == lut.0
                    && k.stylise_key == stylise.3
                    && k.sight_key == post.sight.generation
            });
        if self.plan.is_some() && same_inputs && passes == self.passes {
            let cutoff = epoch.saturating_sub(POOL_KEEP_FRAMES);
            for &slot in &self.active_pool_slots {
                self.pool[slot].1 = epoch;
            }
            if self.pool.iter().any(|(_, last, _)| *last < cutoff) {
                let mut active = vec![false; self.pool.len()];
                for &slot in &self.active_pool_slots {
                    active[slot] = true;
                }
                let mut new_active = Vec::with_capacity(self.active_pool_slots.len());
                let mut write = 0usize;
                for read in 0..self.pool.len() {
                    if self.pool[read].1 >= cutoff {
                        if active[read] {
                            new_active.push(write);
                        }
                        if write != read {
                            self.pool.swap(write, read);
                        }
                        write += 1;
                    }
                }
                self.pool.truncate(write);
                self.active_pool_slots = new_active;
            }
            return Ok(());
        }
        let (plan, order) = if let Some(pos) = self
            .plan_cache
            .iter()
            .position(|(p, c, _, _)| p == &passes && c == cfg)
        {
            let entry = self.plan_cache.remove(pos);
            let out = (entry.2.clone(), entry.3.clone());
            self.plan_cache.push(entry);
            out
        } else {
            let plan = std::sync::Arc::new(build_graph(&passes, cfg).compile_culled(&[
                GraphTarget::Output,
                GraphTarget::HistoryWrite,
                GraphTarget::HistoryDepthWrite,
                GraphTarget::GiWrite,
                GraphTarget::SmaaWrite,
                GraphTarget::Exposure,
                GraphTarget::Views,
                GraphTarget::Cascades,
                GraphTarget::LocalShadows,
                GraphTarget::Ssr,
            ])?);
            let order: Vec<FramePass> = plan.order().iter().map(|&i| passes[i]).collect();
            if self.plan_cache.len() >= 8 {
                self.plan_cache.remove(0);
            }
            self.plan_cache
                .push((passes.clone(), *cfg, plan.clone(), order.clone()));
            (plan, order)
        };
        self.order = order;

        let layout_key =
            TransientLayoutKey::from_plan(&passes, &plan, lut.0, stylise.3, post.sight.generation);

        let mut taken = vec![false; self.pool.len()];
        let mut slot_views = Vec::with_capacity(plan.physical().len());
        for desc in plan.physical() {
            let found = (0..self.pool.len())
                .find(|&i| !taken[i] && self.pool[i].0 == *desc)
                .or_else(|| {
                    (0..self.pool.len()).find(|&i| {
                        !taken[i]
                            && self.pool[i].0.compatible_with(*desc)
                            && self.pool[i].0.usage.contains(desc.usage)
                    })
                });
            let index = match found {
                Some(i) => i,
                None => {
                    let texture = device.create_texture(&wgpu::TextureDescriptor {
                        label: Some("graph transient"),
                        size: wgpu::Extent3d {
                            width: desc.width,
                            height: desc.height,
                            depth_or_array_layers: desc.layers,
                        },
                        mip_level_count: 1,
                        sample_count: desc.samples,
                        dimension: wgpu::TextureDimension::D2,
                        format: desc.format,
                        usage: desc.usage,
                        view_formats: &[],
                        texture_binding_view_dimension: (desc.layers > 1)
                            .then_some(wgpu::TextureViewDimension::D2Array),
                    });
                    self.pool
                        .push((*desc, epoch, texture.create_view(&Default::default())));
                    taken.push(false);
                    self.pool.len() - 1
                }
            };
            taken[index] = true;
            self.pool[index].1 = epoch;
            slot_views.push(self.pool[index].2.clone());
        }
        let cutoff = epoch.saturating_sub(POOL_KEEP_FRAMES);
        let mut active_pool_slots = Vec::with_capacity(slot_views.len());
        let mut write = 0usize;
        for read in 0..self.pool.len() {
            let last = self.pool[read].1;
            if last == epoch || last >= cutoff {
                if taken[read] {
                    active_pool_slots.push(write);
                }
                if write != read {
                    self.pool.swap(write, read);
                }
                write += 1;
            }
        }
        self.pool.truncate(write);
        self.active_pool_slots = active_pool_slots;
        let mut realized: Vec<(GraphTarget, wgpu::TextureView)> = plan
            .transients()
            .map(|(target, slot)| (target, slot_views[slot].clone()))
            .collect();
        realized.sort_by_key(|(t, _)| *t);

        if self.bindings.is_some()
            && same_cfg
            && self.layout_key.as_ref() == Some(&layout_key)
            && realized == self.realized
        {
            self.passes = passes;
            self.plan = Some(plan);
            return Ok(());
        }

        let size = (cfg.width.max(16), cfg.height.max(16));
        self.depth_mips =
            self.order
                .contains(&FramePass::DepthMips)
                .then(|| match self.depth_mips.take() {
                    Some(m) if m.size() == size => m,
                    _ => depth_mips::DepthMips::new(device, (cfg.width, cfg.height)),
                });
        let color_src = persistent
            .history
            .as_ref()
            .filter(|_| self.order.contains(&FramePass::Taa))
            .map(|h| {
                let s = h[0].texture().size();
                (s.width.max(16), s.height.max(16))
            })
            .unwrap_or((cfg.width.max(16), cfg.height.max(16)));
        self.color_mips =
            (cfg.gi && self.order.contains(&FramePass::DepthMips)).then(|| {
                match self.color_mips.take() {
                    Some(m) if m.source_size() == color_src => m,
                    _ => depth_mips::ColorMips::new(device, color_src),
                }
            });
        self.bloom_spd = (cfg.compute_bloom && self.order.contains(&FramePass::BloomPrefilter))
            .then(|| match self.bloom_spd.take() {
                Some(b) if b.post_size() == cfg.post => b,
                _ => bloom_spd::BloomSpd::new(device, cfg.post),
            });
        self.views.clear();
        for (target, slot) in plan.transients() {
            let view = &slot_views[slot];
            let layers = plan.physical()[slot].layers;
            if layers > 1 && target == GraphTarget::Ao {
                for layer in 0..layers {
                    self.views.insert(
                        GraphTarget::AoLayer(layer as u8),
                        view.texture().create_view(&wgpu::TextureViewDescriptor {
                            dimension: Some(wgpu::TextureViewDimension::D2),
                            base_array_layer: layer,
                            array_layer_count: Some(1),
                            usage: Some(
                                view.texture().usage() & !wgpu::TextureUsages::TEXTURE_BINDING,
                            ),
                            ..Default::default()
                        }),
                    );
                }
            }
            self.views.insert(target, view.clone());
        }
        self.bindings = Some(Bindings::new(&BindCx {
            device,
            graph: self,
            passes: post,
            persistent,
            field,
            frame: &self.order,
            cfg,
            lut: lut.1,
            stylise: (stylise.0, stylise.1, stylise.2),
            targets: lit_targets(&self.order),
        }));
        self.generation += 1;
        self.realized = realized;
        self.passes = passes;
        self.cfg = Some(*cfg);
        self.layout_key = Some(layout_key);
        self.plan = Some(plan);
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    pub fn encode_post(
        &self,
        encoder: &mut crate::Encoder,
        passes: &PostPasses,
        persistent: &Persistent,
        pass: FramePass,
        slot: usize,
        output: &wgpu::TextureView,
        gtao: bool,
        taa_blend: bool,
    ) -> u32 {
        let cx = PostCx {
            graph: self,
            passes,
            persistent,
            slot,
            output,
            gtao,
            taa_blend,
        };
        let draws = self
            .bindings
            .as_ref()
            .expect("prepared")
            .encode(encoder, &cx, pass);
        debug_assert!(draws.is_some(), "no post family encodes {pass:?}");
        draws.unwrap_or(0)
    }
}
