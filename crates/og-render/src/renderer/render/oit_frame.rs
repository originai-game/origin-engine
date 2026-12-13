//! The frame's order-independent transparency: what the main camera's OIT
//! pass may draw (blended meshes, billboards, alpha particles and strips),
//! whether the frame runs it (three targets: never without MRT), and its
//! pipelines for every blended surface of the frame.

use super::*;

pub(super) struct PlanOitFrameInputs<'a> {
    pub scene: &'a RenderScene,
    pub batches: &'a [Batch],
    pub skinned_batches: &'a [Batch],
    pub sprite_frame: &'a sprites::SpriteFrame,
    pub ribbon_frame: &'a crate::ribbons::RibbonFrame,
    pub particle_frame: &'a particles_gpu::ParticleFrame,
}

pub(super) struct PlanOitFrameOutputs {
    pub oit_candidates: bool,
    pub oit_frame: Option<oit::Oit>,
}

impl Renderer {
    /// Decides the frame's OIT mode and makes its pipelines.
    #[allow(clippy::too_many_lines)]
    pub(super) fn plan_oit_frame(
        &mut self,
        PlanOitFrameInputs {
            scene,
            batches,
            skinned_batches,
            sprite_frame,
            ribbon_frame,
            particle_frame,
        }: PlanOitFrameInputs<'_>,
    ) -> PlanOitFrameOutputs {
        // Order-independent transparency (oit.rs): the main camera's
        // blended meshes, billboards, and particles and strips of an
        // ordered look go
        // to its OIT pass, whose pipelines are made here for every blended
        // surface of the frame (a debug view keeps the sorted blending:
        // its channels are not colours to weight).
        let oit_billboards: Vec<oit::Source> = sprite_frame
            .billboard_shadows
            .iter()
            .chain(sprite_frame.billboards.iter().map(|(_, r)| r))
            .filter_map(|r| self.oit_billboard(r, scene))
            .collect();
        let mut oit_strips: Vec<oit::Source> = Vec::new();
        for r in ribbon_frame
            .runs
            .iter()
            .filter(|r| r.layer.is_none() && r.look.ordered())
        {
            let look = r.look;
            let src = match (r.points, r.hook) {
                (true, Some(h)) => oit::Source::StripHook(look, h),
                (true, None) => oit::Source::Strip(look),
                (false, Some(h)) => oit::Source::RibbonHook(look, h),
                (false, None) => oit::Source::Ribbon(look),
            };
            if !oit_strips.contains(&src) {
                oit_strips.push(src);
            }
        }
        let oit_particles = particle_frame.oit_sources(scene.frame.camera_layers);
        // What needs no culling: billboards, particles, effect meshes and strips.
        let oit_candidates =
            !oit_billboards.is_empty() || !oit_particles.is_empty() || !oit_strips.is_empty();
        // Its targets are three, each blended its own way (sorted
        // blending without MRT or independent blending).
        let oit_frame = (scene.frame.debug == DebugView::None
            && self.info.caps.contains(Caps::MRT | Caps::INDEPENDENT_BLEND)
            && (oit_candidates
                || batches.iter().any(|b| b.transparent && b.blend)
                || skinned_batches.iter().any(|b| b.transparent && b.blend)))
        .then(|| {
            self.oit.frame_mode(
                &self.device,
                &self.queue,
                self.width,
                self.height,
                self.samples,
            )
        });
        if let Some(mode) = oit_frame {
            self.ensure_oit_pipelines(
                mode,
                batches,
                skinned_batches,
                &oit_billboards,
                &oit_particles,
                &oit_strips,
                scene.shaders(),
            );
        }
        PlanOitFrameOutputs {
            oit_candidates,
            oit_frame,
        }
    }
}
