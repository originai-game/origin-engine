//! Render graph realization, bindings and post encoding.

use super::*;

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

/// The post passes' bind groups for one realization of the graph, by
/// family: each makes its own groups and encodes its own passes.
struct Bindings {
    /// The view depth's MIP chain's fill (`depth_mips.rs`).
    depth_mips: Option<wgpu::BindGroup>,
    /// Prefiltered previous-frame colour pyramid fill for SSGI (`depth_mips.rs`).
    color_mips: Option<Pair>,
    fx: fx::Fx,
    motion: Option<motion::Motion>,
    contact: Option<contact_shadows::ContactShadows>,
    temporal: temporal::Temporal,
    exposure: exposure::Exposure,
    bloom: bloom::Bloom,
    flare: lens_flare::LensFlare,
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
                    .bind(cx.device, &cx.passes.fx_buffer, cx.ao_depth(), mips)
            }),
            color_mips: cx.graph.color_mips().map(|mips| {
                cx.pair(|slot| cx.passes.color_mips.bind(cx.device, prev_lit(slot), mips))
            }),
            fx: fx::Fx::bind(cx),
            motion: motion::Motion::bind(cx),
            contact: contact_shadows::ContactShadows::bind(cx),
            temporal: temporal::Temporal::bind(cx),
            exposure: exposure::Exposure::bind(cx),
            bloom: bloom::Bloom::bind(cx),
            flare: lens_flare::LensFlare::bind(cx),
            tonemap: tonemap::Tonemap::bind(cx),
            chain: chain::Chain::bind(cx),
        }
    }

    /// Records `pass` with the family it is of; `None` for a pass that is
    /// no post pass.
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

/// Frames an unused pooled transient texture is kept before LRU eviction.
const POOL_KEEP_FRAMES: u64 = 120;

/// The frame's render graph: the compiled plan for the current pass list,
/// the transient textures realized from it (kept in an LRU pool across frames
/// and reused by compatible description) and the bind groups that read them.
#[derive(Default)]
pub(crate) struct FrameGraph {
    passes: Vec<FramePass>,
    cfg: Option<GraphConfig>,
    /// Identifies the grading LUT the bindings were made with.
    lut_key: Option<(u64, usize)>,
    /// Identifies the palette and canvas the stylise bindings were made with.
    stylise_key: u64,
    order: Vec<FramePass>,
    plan: Option<GraphPlan>,
    pool: Vec<(TargetDesc, u64, wgpu::TextureView)>,
    views: HashMap<String, wgpu::TextureView>,
    /// The view depth's MIP chain at the frame's size, while the frame has
    /// its pass.
    depth_mips: Option<depth_mips::DepthMips>,
    /// Prefiltered colour MIP pyramid of the previous frame's lit image for SSGI.
    color_mips: Option<depth_mips::ColorMips>,
    /// Compute LDS SPD bloom pyramids (`bloom_spd.rs`).
    bloom_spd: Option<bloom_spd::BloomSpd>,
    bindings: Option<Bindings>,
    /// The fog of war texture the bindings hold (`SightTexture::generation`).
    sight_key: u64,
    /// Monotonic prepare counter for LRU eviction of idle pooled textures.
    epoch: u64,
    /// Bumped whenever the targets are realized anew (views change).
    pub generation: u64,
}

impl FrameGraph {
    /// GPU bytes of the targets realized for the current plan.
    pub fn target_bytes(&self) -> u64 {
        self.pool
            .iter()
            .map(|(_, _, v)| crate::gpu::texture::view_bytes(v))
            .sum()
    }

    /// Forgets everything size-dependent including pooled textures (on window resize).
    pub fn invalidate(&mut self) {
        let generation = self.generation + 1;
        *self = FrameGraph::default();
        self.generation = generation;
    }

    /// Invalidates the compiled plan and bindings while keeping the LRU
    /// texture pool warm (dynamic resolution switches between rungs with zero
    /// GPU texture reallocations).
    pub fn invalidate_plan(&mut self) {
        self.plan = None;
        self.cfg = None;
        self.bindings = None;
        self.views.clear();
        self.generation += 1;
    }

    /// The plan the last [`FrameGraph::prepare`] compiled.
    pub fn plan(&self) -> Option<&GraphPlan> {
        self.plan.as_ref()
    }

    /// The passes in execution order.
    pub fn order(&self) -> &[FramePass] {
        &self.order
    }

    /// Physical transient textures of the current plan.
    pub fn transient_textures(&self) -> usize {
        self.plan.as_ref().map_or(0, |p| p.physical().len())
    }

    pub fn view(&self, name: &str) -> &wgpu::TextureView {
        self.views
            .get(name)
            .unwrap_or_else(|| panic!("render graph target '{name}' is not realized"))
    }

    /// What custom post pass `i` reads and writes (`post_custom.rs`): the
    /// lit image before it (the TAA history of `slot` when TAA wrote it
    /// last) and its own target.
    pub fn custom_post_views<'a>(
        &'a self,
        persistent: &'a Persistent,
        i: u32,
        slot: usize,
    ) -> (&'a wgpu::TextureView, &'a wgpu::TextureView) {
        let read = match i {
            0 => match lit_names(&self.passes).before_custom {
                Some(n) => self.view(n),
                None => &persistent.history.as_ref().expect("TAA history")[slot],
            },
            i => self.view(CUSTOM_POST_NAMES[i as usize - 1]),
        };
        (read, self.view(CUSTOM_POST_NAMES[i as usize]))
    }

    /// What FSR 3.1 reads and writes in the `taa` pass's place (fsr.rs):
    /// the lit image TAA would read, the depth, the prepass's gbuffer and
    /// view depth, the OIT revealage (white without OIT), the history slot
    /// TAA would write and the one it would read, and the sharpening's
    /// target.
    #[allow(clippy::type_complexity)]
    pub fn fsr_views<'a>(
        &'a self,
        no_reactive: &'a wgpu::TextureView,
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
        if !self.passes.contains(&FramePass::Taa) {
            return None;
        }
        let prepass = self.try_view("gbuffer").zip(self.try_view("lindepth"));
        Some((
            self.view(lit_names(&self.passes).main),
            self.view("depth"),
            prepass,
            self.try_view("oit.reveal")
                .or_else(|| self.try_view("fx.reactive"))
                .unwrap_or(no_reactive),
            &history[slot],
            &history[1 - slot],
        ))
    }

    /// The view depth's MIP chain (`depth_mips.rs`) when the frame fills
    /// it: what a pass that declares a read of `depth-mips` samples.
    pub fn depth_mips(&self) -> Option<&depth_mips::DepthMips> {
        self.depth_mips.as_ref()
    }

    /// Prefiltered colour MIP pyramid of the previous frame's lit image for SSGI.
    pub fn color_mips(&self) -> Option<&depth_mips::ColorMips> {
        self.color_mips.as_ref()
    }

    /// Compute LDS SPD bloom pyramids when compute bloom is active.
    pub fn bloom_spd(&self) -> Option<&bloom_spd::BloomSpd> {
        self.bloom_spd.as_ref()
    }

    /// The view depth's MIP chain when it was built from opaque `lindepth`
    /// rather than water `front-depth`.
    pub fn opaque_depth_mips(&self) -> Option<&wgpu::TextureView> {
        let water_ao_depth =
            self.views.contains_key("front-depth") && self.cfg.is_some_and(|c| c.water_ao);
        (!water_ao_depth)
            .then(|| self.depth_mips.as_ref().map(depth_mips::DepthMips::view))
            .flatten()
    }

    /// The view of `name` when the current graph has it.
    pub fn try_view(&self, name: &str) -> Option<&wgpu::TextureView> {
        self.views.get(name)
    }

    /// Compiles the graph for `passes` and realizes its transient targets,
    /// unless the previous frame had the same passes, configuration and LUT.
    #[allow(clippy::too_many_arguments)]
    pub fn prepare(
        &mut self,
        device: &wgpu::Device,
        passes: Vec<FramePass>,
        cfg: &GraphConfig,
        post: &PostPasses,
        persistent: &Persistent,
        probes: &wgpu::Buffer,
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
        if self.plan.is_some()
            && passes == self.passes
            && self.cfg.as_ref() == Some(cfg)
            && self.lut_key == lut.0
            && self.stylise_key == stylise.3
            && self.sight_key == post.sight.generation
        {
            // Touch active pooled entries and evict textures idle for > POOL_KEEP_FRAMES.
            let cutoff = epoch.saturating_sub(POOL_KEEP_FRAMES);
            for (_, last, v) in &mut self.pool {
                if self.views.values().any(|used| used == v) {
                    *last = epoch;
                }
            }
            self.pool.retain(|(_, last, _)| *last >= cutoff);
            return Ok(());
        }
        let plan = build_graph(&passes, cfg).compile_culled(&[
            "output",
            "history-write",
            "history-depth-write",
            "gi-write",
            "smaa-write",
            "exposure",
            "views",
            "cascades",
            "local-shadows",
            "ssr",
        ])?;
        self.order = plan.order().iter().map(|&i| passes[i]).collect();
        // Physical slots to pool textures: prefer exact match, else reuse any
        // compatible pooled texture whose usage bits cover `desc.usage`.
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
        self.pool.retain(|(_, last, _)| *last >= cutoff);
        let size = (cfg.width.max(16), cfg.height.max(16));
        self.depth_mips =
            passes
                .contains(&FramePass::DepthMips)
                .then(|| match self.depth_mips.take() {
                    Some(m) if m.size() == size => m,
                    _ => depth_mips::DepthMips::new(device, (cfg.width, cfg.height)),
                });
        let color_src = persistent
            .history
            .as_ref()
            .filter(|_| passes.contains(&FramePass::Taa))
            .map(|h| {
                let s = h[0].texture().size();
                (s.width.max(16), s.height.max(16))
            })
            .unwrap_or((cfg.width.max(16), cfg.height.max(16)));
        self.color_mips = (cfg.gi && passes.contains(&FramePass::DepthMips)).then(|| {
            match self.color_mips.take() {
                Some(m) if m.source_size() == color_src => m,
                _ => depth_mips::ColorMips::new(device, color_src),
            }
        });
        self.bloom_spd =
            (cfg.compute_bloom && passes.contains(&FramePass::BloomPrefilter)).then(|| match self
                .bloom_spd
                .take()
            {
                Some(b) if b.post_size() == cfg.post => b,
                _ => bloom_spd::BloomSpd::new(device, cfg.post),
            });
        self.views.clear();
        for (name, slot) in plan.transients() {
            let view = &slot_views[slot];
            let layers = plan.physical()[slot].layers;
            if layers > 1 {
                for layer in 0..layers {
                    self.views.insert(
                        format!("{name}.layer.{layer}"),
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
            self.views.insert(name.to_string(), view.clone());
        }
        self.bindings = Some(Bindings::new(&BindCx {
            device,
            graph: self,
            passes: post,
            persistent,
            probes,
            frame: &passes,
            cfg,
            lut: lut.1,
            stylise: (stylise.0, stylise.1, stylise.2),
            names: lit_names(&passes),
        }));
        self.generation += 1;
        self.passes = passes;
        self.cfg = Some(*cfg);
        self.lut_key = lut.0;
        self.stylise_key = stylise.3;
        self.sight_key = post.sight.generation;
        self.plan = Some(plan);
        Ok(())
    }

    /// Records one post or effect pass; returns its draws. Every pass the
    /// frame's plans do not encode (pass.rs) is a post family's.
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

/// The graph target of planar reflection slot `k` (0: `reflection`, 1: `reflection.1`) with `suffix`.
pub(crate) fn reflection_target(k: u8, suffix: &str) -> &'static str {
    match (k, suffix) {
        (0, "") => "reflection",
        (0, "-depth") => "reflection-depth",
        (0, "-msaa") => "reflection-msaa",
        (_, "") => "reflection.1",
        (_, "-depth") => "reflection.1-depth",
        _ => "reflection.1-msaa",
    }
}
