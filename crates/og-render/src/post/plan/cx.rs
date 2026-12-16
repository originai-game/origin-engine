//! What the declarations of a frame's graph share: its passes, its config
//! and the typed [`GraphTarget`] handles both lead to.

use super::*;
use crate::graph::GraphTarget;

pub(super) struct PlanCx<'a> {
    pub(super) passes: &'a [FramePass],
    pub(super) cfg: &'a GraphConfig,
    pub(super) msaa: bool,
    pub(super) smaa_t2x: bool,
    pub(super) gi_copy: bool,
    pub(super) prepass: bool,
    pub(super) contact: bool,
    pub(super) chain: Vec<FramePass>,
    pub(super) targets: LitTargets,
    pub(super) aa: GraphTarget,
    pub(super) after_dof: GraphTarget,
    pub(super) lit: GraphTarget,
    pub(super) auto: bool,
    pub(super) bloom: bool,
    pub(super) metered: GraphTarget,
    pub(super) lum: GraphTarget,
}

impl<'a> PlanCx<'a> {
    pub(super) fn new(passes: &'a [FramePass], cfg: &'a GraphConfig) -> PlanCx<'a> {
        let has = |p| passes.contains(&p);
        let targets = lit_targets(passes);
        let metered = if has(FramePass::Reduce(0)) {
            GraphTarget::Luminance((meter_levels() - 1) as u8)
        } else {
            GraphTarget::Luminance(0)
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
            chain: chain_passes(passes),
            aa: targets.aa.unwrap_or(GraphTarget::HistoryWrite),
            after_dof: targets.after_dof.unwrap_or(GraphTarget::HistoryWrite),
            lit: targets.last.unwrap_or(GraphTarget::HistoryWrite),
            targets,
            auto: has(FramePass::Meter),
            bloom: has(FramePass::BloomPrefilter),
            lum: if has(FramePass::Adapt) {
                GraphTarget::Exposure
            } else {
                metered
            },
            metered,
        }
    }

    pub(super) fn taau_moving(&self) -> bool {
        self.has(FramePass::Taa)
            && !self.cfg.fsr
            && self.prepass
            && self.cfg.post != (self.cfg.width, self.cfg.height)
    }

    pub(super) fn resolved_depth(&self) -> bool {
        self.has(FramePass::Taa) && needs_resolved_depth(self.passes, self.prepass)
    }

    pub(super) fn has(&self, pass: FramePass) -> bool {
        self.passes.contains(&pass)
    }

    /// The metaball field targets the frame draws.
    pub(super) fn fields(&self) -> &'static [GraphTarget] {
        const ALL: [GraphTarget; crate::FIELDS] = [
            GraphTarget::Metaballs(0),
            GraphTarget::Metaballs(1),
            GraphTarget::Metaballs(2),
            GraphTarget::Metaballs(3),
        ];
        &ALL[..(self.cfg.fluid_fields as usize).clamp(1, ALL.len())]
    }
}

/// Whether any post-TAA pass in `passes` consumes `GraphTarget::DepthResolved`.
pub(crate) fn needs_resolved_depth(passes: &[FramePass], prepass: bool) -> bool {
    prepass
        && passes.iter().any(|p| {
            matches!(
                p,
                FramePass::DofCoc
                    | FramePass::DofBlur
                    | FramePass::DofFill
                    | FramePass::DofComposite
                    | FramePass::MotionBlur
                    | FramePass::ScreenBlur
                    | FramePass::Paint
                    | FramePass::Watercolor
                    | FramePass::Lines
                    | FramePass::Quantize
            )
        })
}
