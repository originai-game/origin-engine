//! The grass's fill passes, its list of shown blades and its draws.

use super::*;
use crate::gpu::bundle::Encode;

impl GrassRenderer {
    /// Fills this frame's new chunks, lists the blades the view shows and
    /// writes the draws' arguments (before every pass that draws them).
    pub(crate) fn encode(
        &mut self,
        encoder: &mut crate::Encoder,
        frame: &GrassFrame,
        terrain_draws: &[impl GroundDraw],
    ) {
        let Some([sites, evaluate, scan, compact, mark, place, list, _]) =
            self.fill.as_ref().and_then(|f| f.ready())
        else {
            return;
        };
        if frame.fields.is_empty() {
            return;
        }
        let Some(growth) = self.growth.ready() else {
            return;
        };
        {
            let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
                label: Some("grass"),
                timestamp_writes: None,
            });
            for field in &frame.fields {
                let f = &self.fields[field.slot];
                if field.jobs > 0 {
                    pass.set_bind_group(0, &f.fill_group, &[]);
                    pass.set_bind_group(1, terrain_draws[field.terrain_draw].group(), &[0]);
                    pass.set_bind_group(2, &field.maps, &[]);
                    pass.set_pipeline(sites);
                    pass.dispatch_workgroups(field.slices, 1, 1);
                    pass.set_bind_group(0, &f.growth_group, &[0]);
                    pass.set_pipeline(growth);
                    pass.dispatch_workgroups(field.slices, 1, 1);
                    pass.set_bind_group(0, &f.fill_group, &[]);
                    pass.set_pipeline(evaluate);
                    pass.dispatch_workgroups(field.slices, 1, 1);
                    pass.set_pipeline(scan);
                    pass.dispatch_workgroups(field.jobs, 1, 1);
                    pass.set_pipeline(compact);
                    pass.dispatch_workgroups(field.slices, 1, 1);
                }
                if !field.draws.is_empty() {
                    pass.set_bind_group(0, &f.show_group, &[]);
                    pass.set_pipeline(mark);
                    pass.dispatch_workgroups(field.show_slices, 1, 1);
                    pass.set_pipeline(place);
                    pass.dispatch_workgroups(field.shown_chunks.div_ceil(64), 1, 1);
                    pass.set_pipeline(list);
                    pass.dispatch_workgroups(field.show_slices, 1, 1);
                }
            }
        }
        self.unfilled = false;
    }

    /// The fields drawn this frame whose light grids are not of the
    /// irradiance field at `revision`.
    fn unlit<'a>(
        &'a self,
        frame: &'a GrassFrame,
        revision: u64,
    ) -> impl Iterator<Item = &'a GrassField> {
        let gi = !(self.off).contains(crate::pipeline_features::Features::GI);
        (frame.fields.iter()).filter(move |f| {
            gi && !f.draws.is_empty()
                && self.fields[f.slot].light_key.get() != Some((f.light_key, revision))
        })
    }

    /// Whether a light grid is to be gathered ([`Self::encode_light`]).
    pub(crate) fn light_due(&self, frame: &GrassFrame, revision: u64) -> bool {
        self.unlit(frame, revision).next().is_some()
    }

    /// Gathers the light grids from the irradiance field, which holds this
    /// frame's light at `revision`.
    pub(crate) fn encode_light(
        &self,
        encoder: &mut crate::Encoder,
        frame: &GrassFrame,
        terrain_draws: &[impl GroundDraw],
        revision: u64,
    ) {
        // A grid keeps its key until it is gathered, so a frame before the
        // pipeline is ready never marks one done.
        let Some([.., light]) = self.fill.as_ref().and_then(|f| f.ready()) else {
            return;
        };
        let mut pass = encoder.begin_compute_pass(&wgpu::ComputePassDescriptor {
            label: Some("grass light"),
            timestamp_writes: None,
        });
        pass.set_pipeline(light);
        for field in self.unlit(frame, revision) {
            let f = &self.fields[field.slot];
            pass.set_bind_group(0, &field.light, &[]);
            pass.set_bind_group(1, terrain_draws[field.terrain_draw].group(), &[0]);
            let groups = f.light.texture().height() / 8;
            pass.dispatch_workgroups(groups, groups, 1);
            f.light_key.set(Some((field.light_key, revision)));
        }
    }

    /// Draws this frame's fields into a lit pass no prepass laid their
    /// depth for (a mirror's), as [`Self::draw`]: their depth, then the
    /// blades it keeps. Lit straight away, a field seen along the ground
    /// lights every blade behind another.
    pub(crate) fn draw_alone(
        &self,
        pass: &mut impl Encode,
        frame: &GrassFrame,
        fx: Option<&wgpu::BindGroup>,
    ) -> u32 {
        let made = |kind: GrassPass| {
            (self.pipelines.as_ref()).is_some_and(|p| p[kind as usize].get().is_some())
        };
        if self.samples > 1 || !made(GrassPass::Depth) || !made(GrassPass::LitOver) {
            return self.draw(pass, GrassPass::Lit, frame, fx, f32::INFINITY);
        }
        self.draw(pass, GrassPass::Depth, frame, fx, f32::INFINITY)
            + self.draw(pass, GrassPass::LitOver, frame, fx, f32::INFINITY)
    }

    /// Draws this frame's fields into a pass whose group 0 (and, lit, group
    /// 2: `fx`) the caller bound: the levels of detail that stand within
    /// `reach` of the camera or throw their shadow there (a cascade's
    /// [`crate::shadow_fit::Cascade::reach`]; infinite: all of them). Answers
    /// the draws made.
    pub(crate) fn draw(
        &self,
        pass: &mut impl Encode,
        kind: GrassPass,
        frame: &GrassFrame,
        fx: Option<&wgpu::BindGroup>,
        reach: f32,
    ) -> u32 {
        let Some(pipeline) = self.pipelines.as_ref().and_then(|p| p[kind as usize].get()) else {
            return 0;
        };
        let mut draws = 0;
        for field in &frame.fields {
            if kind == GrassPass::Shadow && !field.cast {
                continue;
            }
            let f = &self.fields[field.slot];
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, &f.draw_group, &[]);
            if kind != GrassPass::Shadow
                && let Some(fx) = fx
            {
                pass.set_bind_group(2, fx, &[]);
            }
            pass.set_index_buffer(self.indices.slice(..), wgpu::IndexFormat::Uint32);
            for &draw in &field.draws {
                // A level none of whose blades shades what the pass holds
                // (a near cascade's: only its vertices would be spent).
                let l = draw % 4;
                if l > 0 && field.shades_from[l as usize - 1] > reach {
                    continue;
                }
                pass.draw_indexed_indirect(&f.args, u64::from(draw) * 20);
                draws += 1;
            }
        }
        draws
    }
}
