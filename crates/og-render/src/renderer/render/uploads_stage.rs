//! The frame's uploads past the instance records: the skinned records and
//! the joint palette, the crowds' card atlases, the strips and sprites, the
//! overlay's instances and uniform, and the sprites' 2D light strips and
//! ambient, in that order. The particles' and the 2D lights' own uploads
//! are their passes' upload steps.

use super::*;

pub(super) struct UploadFrameInputs<'a> {
    pub scene: &'a RenderScene,
    pub target: &'a RenderTarget<'a>,
    pub crowd_gpu: bool,
    pub skinned_data: &'a [crate::skin::SkinnedInstanceGpu],
    pub palette_slots: usize,
    pub joint_matrices: &'a [[[f32; 4]; 4]],
    pub prev_joint_matrices: Option<(u32, &'a [[[f32; 4]; 4]])>,
    pub crowd_previous_slot: Option<u32>,
    pub crowd_frame: &'a crate::crowd::CrowdFrame,
    pub scatter_batches: &'a mut scatter::ScatterBatches,
    pub ribbon_frame: &'a crate::ribbons::RibbonFrame,
    pub sprite_frame: &'a sprites::SpriteFrame,
    pub overlay_frame: &'a Option<crate::overlay::OverlayFrame>,
    /// The overlay was built this frame (else its instances are last
    /// frame's, on the device already).
    pub overlay_fresh: bool,
    pub light_slots: &'a crate::light2d::LightSlots,
}

pub(super) struct UploadFrameOutputs {
    pub ui_uniform: Option<[f32; 12]>,
}

impl Renderer {
    /// Uploads the frame's skinned, sprite and overlay data.
    #[allow(clippy::too_many_lines)]
    pub(super) fn upload_frame(
        &mut self,
        UploadFrameInputs {
            scene,
            target,
            crowd_gpu,
            skinned_data,
            palette_slots,
            joint_matrices,
            prev_joint_matrices,
            crowd_previous_slot,
            crowd_frame,
            scatter_batches,
            ribbon_frame,
            sprite_frame,
            overlay_frame,
            overlay_fresh,
            light_slots,
        }: UploadFrameInputs<'_>,
    ) -> UploadFrameOutputs {
        if !skinned_data.is_empty() || crowd_gpu {
            grow_and_write(
                &self.device,
                &self.queue,
                &mut self.instances.skinned_buffer,
                "skinned instances",
                bytemuck::cast_slice(skinned_data),
            );
            let morphs_changed = std::mem::take(&mut self.cache.morphs_dirty);
            let packed_morphs: Vec<[f32; 4]> = if morphs_changed {
                let mut out = Vec::with_capacity(self.cache.morph_data_len as usize);
                for (i, morph) in scene.morphs().iter().enumerate() {
                    if let Some(m) = morph {
                        let n = scene.meshes()[i].vertices.len();
                        crate::renderer::assets::pack_morphs(m, n, &mut out);
                    }
                }
                out
            } else {
                Vec::new()
            };
            self.instances.palette.write(
                &self.device,
                &self.queue,
                &self.palette_layout,
                palette_slots,
                joint_matrices,
                prev_joint_matrices,
                crowd_previous_slot.map(|at| (at, crowd_frame.previous.as_slice())),
                &packed_morphs,
                morphs_changed,
            );
        }
        // The crowds' cards' atlases, baked from the palette's clips.
        self.prepare_crowd_cards(scene, crowd_frame, &mut scatter_batches.cards);
        grow_and_write(
            &self.device,
            &self.queue,
            &mut self.strips.ribbon_buffer,
            "strips",
            bytemuck::cast_slice(&ribbon_frame.vertices),
        );
        grow_and_write(
            &self.device,
            &self.queue,
            &mut self.sprite.sprite_buffer,
            "sprites",
            bytemuck::cast_slice(&sprite_frame.instances),
        );
        let mut ui_uniform = None;
        if let (Some(of), Some(o)) = (overlay_frame, &scene.ui.overlay) {
            if overlay_fresh {
                self.overlay.upload.write(
                    &self.device,
                    &self.queue,
                    &mut self.overlay.buffer,
                    "overlay instances",
                    &of.instances,
                );
            }
            let u = overlay::OverlayRenderer::uniform(
                self.out_width,
                self.out_height,
                o,
                !self.output_format.is_srgb()
                    && self.output_format != HDR_FORMAT
                    && !self.has_linear_view(target),
                self.output_format,
                self.info.wide_gamut,
            );
            ui_uniform = Some(u);
        }
        // The glyph atlas's pages the paint arena, the world's and the
        // overlay's text draw from: the plots that changed.
        {
            let glyphs = scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
            self.paint.upload_glyphs(&self.device, &self.queue, &glyphs);
        }
        // og-ui's paint arena (ui/paint.rs): uploaded when it changed.
        if !scene.ui.paint.is_empty() {
            let textures = self.cache.textures.len();
            // An image waits for its texture: a loaded one re-resolves.
            let revisions = og_core::hash::hash_words([textures as u64]);
            // Held only here: whoever paints fills the atlas between frames.
            let glyphs = scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
            self.paint.upload(
                &self.device,
                &self.queue,
                &scene.ui.paint,
                &glyphs,
                |t| t.index() < textures,
                revisions,
                (self.out_width, self.out_height),
            );
            drop(glyphs);
            if self.paint_layered(target) {
                self.paint.ensure_layer(
                    &self.device,
                    &self.queue,
                    &self.sprite.sprite_layout,
                    &self.sprite.sprite_sampler,
                    (self.out_width, self.out_height),
                );
            }
            // Its images' sprite groups, made before the pass binds them.
            for k in 0..self.paint.runs.len() {
                if let ui::paint::PaintBind::Texture(t) = self.paint.runs[k].bind {
                    self.sprite_group(Some(t));
                }
            }
        }
        // The sprite shaders' light map strips and ambient
        // (`SpriteFxFrame::light`).
        let ambient_2d = scene.sprite.lighting_2d.map_or(Vec3::ONE, |l| l.ambient);
        crate::traffic::write_buffer(
            &self.queue,
            &self.sprite.sprite_fx_buffer,
            16,
            bytemuck::bytes_of(&[
                light_slots.count() as f32,
                ambient_2d.x,
                ambient_2d.y,
                ambient_2d.z,
            ]),
        );
        UploadFrameOutputs { ui_uniform }
    }
}
