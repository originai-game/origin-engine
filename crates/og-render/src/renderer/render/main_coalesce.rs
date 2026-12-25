//! TBDR `MainPass` attachment coalescing (`MainTargetConfig`).
//!
//! Coalesces continuous post-copy and reactive sections under
//! [`MainTargetConfig::HdrWithReactive`] (where non-reactive pipelines bind
//! slot 1 with `ColorWrites::EMPTY`), eliminating unnecessary HDR+Depth
//! render pass splits and TBDR Store/Load round-trips across water, 3D fluids,
//! aerial perspective, low-res clouds, volumetric fog, water overlays,
//! particles, strips, lines, sprites, and video plates.

/// Attachment configuration for a single HDR+Depth segment inside `MainPass`.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum MainTargetConfig {
    /// Pass 1 (and any non-OIT lit blended fallback): HDR color + Depth only.
    /// Supports MSAA & RenderBundle.
    HdrOnly { samples: u32 },
    /// Coalesced reactive pass: HDR color + Reactive (`Rg16Float`) + Depth
    /// continuously open across water, 3D fluids, aerial, clouds-over-opaque,
    /// volumetric fog, water overlays, particles, strips, lines, sprites &
    /// plates. Pipelines that do not write reactive use `ColorWrites::EMPTY`
    /// on slot 1 without flushing the tile.
    HdrWithReactive { samples: u32 },
}

impl MainTargetConfig {
    /// Whether this attachment configuration carries the reactive target at
    /// color slot 1.
    #[inline]
    pub const fn is_reactive(self) -> bool {
        matches!(self, Self::HdrWithReactive { .. })
    }

    /// Sample count of this segment.
    #[inline]
    pub const fn samples(self) -> u32 {
        match self {
            Self::HdrOnly { samples } | Self::HdrWithReactive { samples } => samples,
        }
    }
}

/// Pure scene/feature inputs that determine the coalesced `MainPass` split
/// schedule. Used both by `pass_main.rs` and by unit contract tests.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MainSplitInputs {
    pub samples: u32,
    /// Light spreads under a surface in view (shading/diffusion.rs).
    pub has_diffusion: bool,
    /// Whether a copy split occurs after opaque+sky (water, 3D fluid, or
    /// transmission that waits for nothing).
    pub post_opaque_copy: bool,
    pub has_water: bool,
    pub has_fluid: bool,
    pub has_water_overlays: bool,
    pub has_volumetric_fog: bool,
    /// The air or the volumetric fog needs the depth drawn so far: over a 3D
    /// fluid, or without a prepass.
    pub fog_needs_depth_resolve: bool,
    pub has_oit: bool,
    /// Non-OIT transparent lit meshes (blended_list or transparent skinned).
    pub has_lit_blended: bool,
    /// Under OIT, whether transmissive lit meshes draw before the OIT pass.
    pub has_oit_transmissive: bool,
    /// A surface that refracts the scene stands in one with water, a fluid or
    /// the volumetric fog, and its copy of it waits for them.
    pub has_waiting_glass: bool,
    /// Whether the reactive target is attached beside HDR (`Marking::Attached`).
    pub reactive_attached: bool,
    /// Whether post-opaque effects (OIT/half-res/particles/strips/sprites/billboards)
    /// require the reactive attachment.
    pub effects_need_reactive: bool,
    pub has_distortion: bool,
}

/// Planned sequence of HDR+Depth segments opened by `MainPass`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MainSplitPlan {
    pub segments: Vec<MainTargetConfig>,
}

impl MainSplitPlan {
    /// Computes the exact coalesced HDR+Depth RenderPass segments for `inp`.
    pub fn plan(inp: MainSplitInputs) -> Self {
        let samples = inp.samples.max(1);
        let mut segments = Vec::with_capacity(4);
        let mut current = MainTargetConfig::HdrOnly { samples };
        segments.push(current);

        let switch_to = |segments: &mut Vec<MainTargetConfig>,
                         current: &mut MainTargetConfig,
                         next: MainTargetConfig| {
            *current = next;
            segments.push(next);
        };

        // 0. The surfaces light spreads under, drawn onto targets of their own
        //    after the other opaque ones: the pass goes on with their light.
        if inp.has_diffusion {
            let next = current;
            switch_to(&mut segments, &mut current, next);
        }

        // 1. Copy split after opaque+sky (water / fluid3d / transmission):
        //    reopen directly in `HdrWithReactive` when reactive is attached
        //    and any post-copy stage uses it, coalescing water + fluid3d +
        //    aerial + clouds_over_opaque + volumetric_fog + water_overlays +
        //    (when no lit blended/transmissive) all post effects into ONE pass.
        if inp.post_opaque_copy {
            let want_reactive = inp.reactive_attached
                && (inp.has_water || inp.has_water_overlays || inp.effects_need_reactive);
            let next = if want_reactive {
                MainTargetConfig::HdrWithReactive { samples: 1 }
            } else {
                MainTargetConfig::HdrOnly { samples }
            };
            switch_to(&mut segments, &mut current, next);
            // A fluid over water refracts the scene with the water in it,
            // copied again between the two.
            if inp.has_water && inp.has_fluid {
                switch_to(&mut segments, &mut current, next);
            }
        }

        // 2. The depth resolved for the air and the volumetric fog, where the
        //    prepass's holds no fluid or there is none.
        if inp.fog_needs_depth_resolve && (inp.has_volumetric_fog || inp.has_fluid) {
            let next = current;
            switch_to(&mut segments, &mut current, next);
        }

        // 3. Water overlays: already inside `HdrWithReactive` whenever water ran
        //    with reactive attached, so zero split here in normal scenes.
        if inp.has_water_overlays && inp.reactive_attached && !current.is_reactive() {
            switch_to(
                &mut segments,
                &mut current,
                MainTargetConfig::HdrWithReactive { samples: 1 },
            );
        }

        // The scene with its water and fog, copied for what refracts it.
        if inp.has_waiting_glass {
            switch_to(
                &mut segments,
                &mut current,
                MainTargetConfig::HdrOnly { samples },
            );
        }

        // 4. Transparent meshes / OIT / effects:
        if inp.has_oit {
            if inp.has_oit_transmissive && current.is_reactive() {
                switch_to(
                    &mut segments,
                    &mut current,
                    MainTargetConfig::HdrOnly { samples },
                );
            }
            // OIT runs in its own 4-MRT color targets, then reopens HDR+Depth:
            let after_oit = if inp.effects_need_reactive {
                MainTargetConfig::HdrWithReactive { samples: 1 }
            } else {
                MainTargetConfig::HdrOnly { samples }
            };
            switch_to(&mut segments, &mut current, after_oit);
        } else if inp.has_lit_blended {
            if current.is_reactive() {
                switch_to(
                    &mut segments,
                    &mut current,
                    MainTargetConfig::HdrOnly { samples },
                );
            }
            if inp.effects_need_reactive {
                switch_to(
                    &mut segments,
                    &mut current,
                    MainTargetConfig::HdrWithReactive { samples: 1 },
                );
            }
        } else if inp.effects_need_reactive && !current.is_reactive() {
            switch_to(
                &mut segments,
                &mut current,
                MainTargetConfig::HdrWithReactive { samples: 1 },
            );
        }

        // 5. Distortion particles require copying post-transparent HDR to SceneCopy.
        if inp.has_distortion {
            let next = current;
            switch_to(&mut segments, &mut current, next);
        }

        Self { segments }
    }

    /// Number of full-resolution HDR+Depth RenderPass openings.
    #[inline]
    pub fn split_count(&self) -> u16 {
        self.segments.len() as u16
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pure_opaque_and_sprites_uses_single_pass_without_reactive() {
        let plan = MainSplitPlan::plan(MainSplitInputs {
            samples: 1,
            ..Default::default()
        });
        assert_eq!(plan.split_count(), 1);
        assert_eq!(
            plan.segments,
            vec![MainTargetConfig::HdrOnly { samples: 1 }]
        );
    }

    #[test]
    fn water_overlays_volumetric_particles_sprites_coalesce_to_two_splits() {
        let plan = MainSplitPlan::plan(MainSplitInputs {
            samples: 1,
            has_diffusion: false,
            post_opaque_copy: true,
            has_water: true,
            has_fluid: false,
            has_water_overlays: true,
            has_volumetric_fog: true,
            fog_needs_depth_resolve: false,
            has_oit: false,
            has_lit_blended: false,
            has_oit_transmissive: false,
            has_waiting_glass: false,
            reactive_attached: true,
            effects_need_reactive: true,
            has_distortion: false,
        });
        assert_eq!(
            plan.split_count(),
            2,
            "water + overlays + volumetric + particles + sprites must coalesce into <=2 splits, got {:?}",
            plan.segments
        );
        assert_eq!(
            plan.segments,
            vec![
                MainTargetConfig::HdrOnly { samples: 1 },
                MainTargetConfig::HdrWithReactive { samples: 1 },
            ]
        );
    }

    #[test]
    fn only_a_fluid_over_water_copies_the_scene_again() {
        let count = |has_water, has_fluid| {
            MainSplitPlan::plan(MainSplitInputs {
                samples: 1,
                post_opaque_copy: true,
                has_water,
                has_fluid,
                reactive_attached: true,
                ..Default::default()
            })
            .split_count()
        };
        assert_eq!(count(true, false), 2);
        assert_eq!(count(false, true), 2);
        assert_eq!(count(true, true), 3);
    }

    #[test]
    fn worst_case_water_oit_particles_distortion_stays_within_four_splits() {
        let plan = MainSplitPlan::plan(MainSplitInputs {
            samples: 1,
            has_diffusion: false,
            post_opaque_copy: true,
            has_water: true,
            has_fluid: false,
            has_water_overlays: true,
            has_volumetric_fog: true,
            fog_needs_depth_resolve: false,
            has_oit: true,
            has_lit_blended: false,
            has_oit_transmissive: false,
            has_waiting_glass: false,
            reactive_attached: true,
            effects_need_reactive: true,
            has_distortion: true,
        });
        assert!(
            plan.split_count() <= 4,
            "worst case water + OIT + particles + distortion must stay <=4 splits, got {} ({:?})",
            plan.split_count(),
            plan.segments
        );
        assert_eq!(plan.split_count(), 4);
    }

    #[test]
    fn oit_with_distortion_and_no_water_uses_three_splits() {
        let plan = MainSplitPlan::plan(MainSplitInputs {
            samples: 1,
            post_opaque_copy: false,
            has_oit: true,
            reactive_attached: true,
            effects_need_reactive: true,
            has_distortion: true,
            ..Default::default()
        });
        assert_eq!(plan.split_count(), 3);
    }
}
