//! Draw strips stage.

use super::*;

/// Which of the main camera's strips a draw takes: every one, those of an
/// ordered look into the OIT pass (oit.rs), the multiplies and
/// subtractions after its resolve, or their marks in the reactive target
/// (post/reactive.rs): every one, or with `oit` the ones the OIT pass does
/// not mark for itself.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum StripPart {
    All,
    /// Every one, for a camera other than the main one (a view's, a mirror's):
    /// the scene's depth is not its own.
    View,
    Oit(oit::Oit),
    After,
    /// The distortions, over a copy of everything drawn before them.
    Distort,
    Reactive {
        oit: bool,
    },
}

impl Renderer {
    /// Draws the main camera's strips of `part`; `marked`: in the main
    /// pass's part with the reactive target (post/reactive.rs).
    pub(super) fn frame_draw_strips(
        &self,
        pass: &mut impl Encode,
        runs: &[ribbons::RibbonRun],
        diagnostic: bool,
        part: StripPart,
        marked: bool,
    ) -> u32 {
        let mut draws = 0;
        for run in runs.iter().filter(|r| r.layer.is_none()) {
            let look = if diagnostic {
                ribbons::StripLook::Medium
            } else {
                run.look
            };
            let ordered = look.ordered();
            // Only their own part (and their marks) has the image to bend.
            let bends = look == ribbons::StripLook::Distort;
            if bends != (part == StripPart::Distort) && !matches!(part, StripPart::Reactive { .. })
            {
                continue;
            }
            let reactive;
            let pipeline = match part {
                StripPart::All | StripPart::View | StripPart::Distort => None,
                StripPart::Reactive { oit: true } if ordered => continue,
                StripPart::Reactive { .. } => {
                    reactive = self.strip_reactive(look, run.points, run.hook);
                    match &reactive {
                        Some(p) => Some(p),
                        None => continue,
                    }
                }
                StripPart::After if ordered => continue,
                StripPart::After => None,
                StripPart::Oit(_) if !ordered => continue,
                StripPart::Oit(mode) => {
                    let source = match (run.points && self.strips.gpu_trails.is_some(), run.hook) {
                        (true, Some(h)) => oit::Source::StripHook(look, h),
                        (true, None) => oit::Source::Strip(look),
                        (false, Some(h)) => oit::Source::RibbonHook(look, h),
                        (false, None) => oit::Source::Ribbon(look),
                    };
                    match self.oit_pipeline(source, mode, self.frame_features) {
                        Some(p) => Some(p),
                        None => continue,
                    }
                }
            };
            self.draw_strip_run(
                pass,
                pipeline,
                look,
                run.texture,
                run.points,
                run.first,
                run.count,
                run.effect,
                run.hook,
                bends || (part != StripPart::View && run.hook.is_some()),
                marked,
            );
            draws += 1;
        }
        draws
    }

    /// The reactive pipeline of a strip run of `look`, from its points or
    /// not, with `hook` (post/reactive.rs): its own pipeline's vertex
    /// state, its `*_reactive` fragment entry, made on first use.
    pub(super) fn strip_reactive(
        &self,
        look: ribbons::StripLook,
        points: bool,
        hook: Option<usize>,
    ) -> Option<wgpu::RenderPipeline> {
        let strips = &self.strips;
        let points = points && strips.gpu_trails.is_some();
        let module = match hook {
            Some(h) => strips.hook_modules.get(&h)?.clone(),
            None => strips.ribbon_shader.get().clone(),
        };
        let layout = match points {
            true => strips.strip_pl.clone()?,
            false => strips.ribbon_pl.clone(),
        };
        strips
            .reactive
            .get(&self.device, (points, look, hook), move |device| {
                crate::post::reactive::pipeline(
                    device,
                    &[],
                    HdrPipeline {
                        alpha_to_coverage: false,
                        label: if points { "strip" } else { "ribbon" },
                        layout: &layout,
                        module: &module,
                        vs: if points { "vs_strip" } else { "vs" },
                        fs: look.fs(),
                        buffers: if points { &[] } else { RIBBON_BUFFERS },
                        cull: None,
                        depth_write: false,
                        depth_compare: wgpu::CompareFunction::GreaterEqual,
                        blend: None,
                        samples: 1,
                    },
                )
            })
    }

    /// One run of strips (`RibbonRun`, or a layered 2D trail's
    /// `RunSource::Strip`): from the strip points (`points`, faced in the
    /// vertex shader; group 2 is theirs) or the strip vertices.
    #[allow(clippy::too_many_arguments)]
    pub(super) fn draw_strip_run(
        &self,
        pass: &mut impl Encode,
        // An OIT pipeline in place of the run's own (oit.rs).
        pipeline: Option<&wgpu::RenderPipeline>,
        look: ribbons::StripLook,
        texture: Option<TextureHandle>,
        points: bool,
        first: u32,
        count: u32,
        // The effect material it draws with (effect.rs) and its optional hook.
        effect: Option<crate::EffectMaterialHandle>,
        hook: Option<usize>,
        // Whether it reads the scene behind it: the image a distortion bends,
        // the depth a hook may ask for.
        behind: bool,
        // In the main pass's part with the reactive target (post/reactive.rs).
        marked: bool,
    ) {
        use crate::post::reactive::{MARKED, pick};
        let samples = if marked { 1 | MARKED } else { self.samples };
        let (group, offset) = self.particles.gpu.effects.bind(effect);
        pass.set_bind_group(3, group, &[offset]);
        let gpu = self.strips.gpu_trails.as_ref().filter(|_| points);
        let Some(pipeline) = (match (pipeline, hook, gpu) {
            (Some(p), _, _) => Some(p),
            (None, Some(h), _) => self
                .strips
                .hook_pipelines
                .get(&(
                    gpu.is_some(),
                    look,
                    samples,
                    h,
                    self.frame_features.filter_index(),
                ))
                .and_then(|p| p.get()),
            (None, None, Some(g)) => pick(&g.pipelines[look as usize], marked),
            (None, None, None) => pick(&self.strips.ribbon_pipelines[look as usize], marked),
        }) else {
            return;
        };
        pass.set_pipeline(pipeline);
        pass.set_bind_group(
            1,
            match texture {
                None => &self.sprite.white_sprite_group,
                Some(t) => self.rw.cache.ribbon_groups[t.index()]
                    .as_ref()
                    .expect("made before the pass"),
            },
            &[],
        );
        let behind = behind.then(|| {
            let scene = [
                (self.graph.try_view(GraphTarget::SceneCopy))
                    .filter(|_| look == ribbons::StripLook::Distort)
                    .unwrap_or(&self.post.white),
                (self.graph.try_view(GraphTarget::LinDepth)).unwrap_or(&self.post.far_depth),
            ];
            match gpu {
                Some(g) => g.scene_group(&self.device, scene),
                None => ribbons_gpu::strip_group(
                    &self.device,
                    &self.particles.gpu.effects.strip_layout,
                    None,
                    scene,
                ),
            }
        });
        match gpu {
            Some(g) => {
                pass.set_bind_group(2, behind.as_ref().unwrap_or(&g.draw_group), &[]);
                // Six vertices a point: its segment to the next.
                pass.draw(first * 6..(first + count) * 6, 0..1);
            }
            None => {
                let plain = &self.particles.gpu.effects.strip_group;
                pass.set_bind_group(2, behind.as_ref().unwrap_or(plain), &[]);
                let stride = std::mem::size_of::<ribbons::RibbonVertex>() as u64;
                let start = first as u64 * stride;
                pass.set_vertex_buffer(
                    0,
                    self.strips
                        .ribbon_buffer
                        .slice(start..start + count as u64 * stride),
                );
                pass.draw(0..count, 0..1);
            }
        }
    }
}
