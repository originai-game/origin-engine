//! What the declarations of a frame's graph share: its passes, its config
//! and the facts both lead to.

use super::*;

pub(super) struct PlanCx<'a> {
    pub(super) passes: &'a [FramePass],
    pub(super) cfg: &'a GraphConfig,
    pub(super) msaa: bool,
    /// SMAA T2x: the blend writes its own history, which the resolve reads.
    pub(super) smaa_t2x: bool,
    /// The GI's and the reflections' own copy of the lit image when there
    /// is no TAA history.
    pub(super) gi_copy: bool,
    pub(super) prepass: bool,
    /// Contact shadows write layer one of the screen-effects array.
    pub(super) contact: bool,
    /// The prepass depth with the water's surfaces in front (`front-depth`;
    /// water.rs `draw_ao_depth`), which the prepass pass writes after its
    /// own targets: the AO reads it when the water darkens
    /// (`GraphConfig::water_ao`), the volumetric fog's apply in the main
    /// pass when the fog is over water (`GraphConfig::water_fog`), the
    /// clouds' and the air's (aerial.rs) apply over a frame with water.
    pub(super) front_depth: bool,
    /// The passes after the tonemap ([`chain_passes`]).
    pub(super) chain: Vec<FramePass>,
    pub(super) names: LitNames,
    /// The lit image after TAA, after the depth of field and after every
    /// effect: the history where [`LitNames`] has `None`.
    pub(super) aa: &'static str,
    pub(super) after_dof: &'static str,
    pub(super) lit: &'static str,
    /// Whether the frame meters its exposure, and whether it blooms.
    pub(super) auto: bool,
    pub(super) bloom: bool,
    /// The last level of the meter's reduction.
    pub(super) metered: String,
    /// What the exposure is read from: the adapted exposure when it adapts.
    pub(super) lum: String,
}

impl<'a> PlanCx<'a> {
    pub(super) fn new(passes: &'a [FramePass], cfg: &'a GraphConfig) -> PlanCx<'a> {
        let has = |p| passes.contains(&p);
        let names = lit_names(passes);
        let metered = if has(FramePass::Reduce(0)) {
            luminance_name(meter_levels() - 1)
        } else {
            luminance_name(0)
        };
        let contact = has(FramePass::Contact);
        let prepass = has(FramePass::Prepass);
        PlanCx {
            passes,
            cfg,
            msaa: cfg.samples > 1,
            smaa_t2x: has(FramePass::SmaaResolve),
            gi_copy: (cfg.gi || cfg.ssr) && !cfg.taa,
            prepass,
            contact,
            front_depth: prepass
                && ((cfg.water_ao && has(FramePass::Ao))
                    || cfg.water_fog
                    || (cfg.water && (has(FramePass::Clouds) || has(FramePass::Aerial)))
                    || (cfg.scene_water
                        && (has(FramePass::DepthRange(0))
                            || has(FramePass::DepthBands)
                            || has(FramePass::FogOfWar)
                            || has(FramePass::DofCoc)
                            || has(FramePass::MotionBlur)
                            || has(FramePass::Paint)
                            || has(FramePass::Watercolor)
                            || has(FramePass::Lines)
                            || has(FramePass::Quantize)))),
            chain: chain_passes(passes),
            aa: names.aa.unwrap_or("history-write"),
            after_dof: names.after_dof.unwrap_or("history-write"),
            lit: names.last.unwrap_or("history-write"),
            names,
            auto: has(FramePass::Meter),
            bloom: has(FramePass::BloomPrefilter),
            lum: if has(FramePass::Adapt) {
                "exposure".to_string()
            } else {
                metered.clone()
            },
            metered,
        }
    }

    /// TAAU with the prepass's velocity: TAA marks the scene's tiles near
    /// what moves on its own first (`taa.moving`, taa.wgsl `fs_moving_tiles`).
    pub(super) fn taau_moving(&self) -> bool {
        self.has(FramePass::Taa)
            && self.prepass
            && self.cfg.post != (self.cfg.width, self.cfg.height)
    }

    /// TAA resolves the prepass's view depth beside the colour
    /// (`depth.resolved`, taa.wgsl `fs_resolve_depth`), which the passes
    /// after it read in place of the jittered one.
    pub(super) fn resolved_depth(&self) -> bool {
        self.has(FramePass::Taa) && self.prepass
    }

    pub(super) fn has(&self, pass: FramePass) -> bool {
        self.passes.contains(&pass)
    }

    /// The metaball field targets the frame draws.
    pub(super) fn fields(&self) -> &'static [&'static str] {
        const ALL: &[&str] = &FIELD_NAMES;
        &ALL[..(self.cfg.fluid_fields as usize).clamp(1, ALL.len())]
    }
}
