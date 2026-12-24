//! Drawing the surviving clusters: lit, resolved from the visibility buffer and into shadows.

use super::*;
use crate::gpu::bundle::Encode;

impl MeshletGpu {
    /// Draws the frame's clustered batches of lit view `view` (0 the
    /// camera) into `pass` (`lit_samples` is absent for the depth prepass):
    /// groups 0 and 2 are bound by the caller; `material(b)` is batch `b`'s
    /// material group. Returns the draws made.
    pub fn draw<'m, E: Encode>(
        &self,
        pass: &mut E,
        batches: &[Batch],
        view: u32,
        lit_samples: Option<u32>,
        features: crate::pipeline_features::Features,
        material: impl Fn(&Batch) -> &'m wgpu::BindGroup,
    ) -> u32 {
        let mut n = 0;
        for d in self.frame.iter().filter(|d| d.view == view && d.lit) {
            let b = &batches[d.batch as usize];
            let pipeline = if let Some(samples) = lit_samples {
                self.lit
                    .get(&(b.faces, b.effects, b.lit_discard(samples)))
                    .and_then(|v| v.get(features))
            } else {
                self.prepass
                    .get(&(b.faces, b.lit_discard(1)))
                    .and_then(|p| p.get())
            };
            let (Some(pipeline), Some((_, group))) = (pipeline, self.mesh_groups.get(&b.mesh))
            else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, material(b), &[]);
            pass.set_bind_group(3, group, &[d.first_item * 8]);
            if let Some(past) = self.reuse.drawn.filter(|_| {
                view == 0
                    && match reuse::TEST.as_str() {
                        "prepass" => lit_samples.is_none(),
                        "main" => lit_samples.is_some(),
                        _ => true,
                    }
            }) {
                let (listed, rest) = reuse::draws_at(d.row);
                pass.set_index_buffer(self.reuse.indices.slice(..), wgpu::IndexFormat::Uint32);
                pass.draw_indexed_indirect(&self.reuse.table, listed);
                if past {
                    pass.draw_indirect(&self.reuse.table, rest);
                }
            } else {
                pass.draw_indirect(&self.draws, d.row as u64 * 16);
            }
            n += 1;
        }
        n
    }

    /// What the device said when it refused the visibility buffer's resolve
    /// (`vis.rs`): the visibility buffer is off on it from then on.
    pub fn visibility_buffer_refused(&self) -> Option<&str> {
        self.vis_buffer.refused()
    }

    /// Draws the camera's soft batches' resolves into `pass` (the camera's
    /// lit pass, or its prepass with `prepass`): indirect 8x8 tile quads for
    /// only the tiles classified active for each batch; groups 0 and 2 bound
    /// by the caller. Returns the draws made.
    pub fn draw_resolve<'m, E: Encode>(
        &self,
        pass: &mut E,
        batches: &[Batch],
        prepass: bool,
        features: crate::pipeline_features::Features,
        material: impl Fn(&Batch) -> &'m wgpu::BindGroup,
    ) -> u32 {
        let Some(group) = self
            .vis_buffer
            .resolve_group()
            .filter(|_| self.vis_buffer.ready())
        else {
            return 0;
        };
        let mut n = 0;
        for d in self.frame.iter().filter(|d| d.soft) {
            let b = &batches[d.batch as usize];
            let pipeline = if prepass {
                self.vis_buffer.prepass.as_ref().and_then(|p| p.get())
            } else {
                self.vis_buffer
                    .lit
                    .get(&b.effects)
                    .and_then(|v| v.get(features))
            };
            let Some(pipeline) = pipeline else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, material(b), &[]);
            pass.set_bind_group(3, group, &[d.row * vis::ROW_OFFSET_STRIDE]);
            pass.draw_indirect(&self.vis_buffer.tile_draws, d.row as u64 * 16);
            n += 1;
        }
        n
    }

    /// Draws the clustered casters of shadow view `view` into a shadow
    /// pass whose slot (group 0) the caller bound; `material(b)` is batch
    /// `b`'s material group (read by alpha-tested and dissolving casters).
    /// Returns the draws made.
    pub fn draw_shadow<'m>(
        &self,
        pass: &mut impl Encode,
        batches: &[Batch],
        view: u32,
        material: impl Fn(&Batch) -> &'m wgpu::BindGroup,
    ) -> u32 {
        let mut n = 0;
        for d in self.frame.iter().filter(|d| d.view == view) {
            let b = &batches[d.batch as usize];
            let (Some(pipeline), Some((_, group))) = (
                self.shadow
                    .get(&(b.faces, b.dissolve))
                    .and_then(|p| p.get()),
                self.mesh_groups.get(&b.mesh),
            ) else {
                continue;
            };
            pass.set_pipeline(pipeline);
            pass.set_bind_group(1, material(b), &[]);
            pass.set_bind_group(3, group, &[d.first_item * 8]);
            pass.draw_indirect(&self.draws, d.row as u64 * 16);
            n += 1;
        }
        n
    }
}

pub(super) fn entry(binding: u32, buffer: &wgpu::Buffer) -> wgpu::BindGroupEntry<'_> {
    wgpu::BindGroupEntry {
        binding,
        resource: buffer.as_entire_binding(),
    }
}
