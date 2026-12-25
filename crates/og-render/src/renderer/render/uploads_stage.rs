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
    pub sprite_instances: &'a [sprites::SpriteInstance],
    pub overlay_frame: &'a Option<crate::overlay::OverlayFrame>,
    /// The overlay was built this frame (else its instances are last
    /// frame's, on the device already).
    pub overlay_fresh: bool,
    pub light_slots: &'a crate::light2d::LightSlots,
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
            sprite_instances,
            overlay_frame,
            overlay_fresh,
            light_slots,
        }: UploadFrameInputs<'_>,
    ) {
        if !skinned_data.is_empty() || crowd_gpu || !crowd_frame.cards.is_empty() {
            let bytes: &[u8] = bytemuck::cast_slice(skinned_data);
            if !bytes.is_empty() {
                if bytes.len() as u64 > self.rw.instances.skinned_buffer.size() {
                    let usage = self.rw.instances.skinned_buffer.usage();
                    self.rw.instances.skinned_buffer = crate::traffic::create_buffer(
                        &self.device,
                        &wgpu::BufferDescriptor {
                            label: Some("skinned instances"),
                            size: (bytes.len() as u64).next_power_of_two(),
                            usage,
                            mapped_at_creation: false,
                        },
                    );
                    self.rw.instances.skinned_upload.invalidate();
                }
                self.rw.instances.skinned_upload.write(
                    &self.queue,
                    &self.rw.instances.skinned_buffer,
                    bytes,
                    std::slice::from_ref(&(0..bytes.len())),
                );
            }
            let morphs_changed = std::mem::take(&mut self.rw.cache.morphs_dirty);
            let packed_morphs: Vec<[f32; 4]> = if morphs_changed {
                crate::renderer::assets::pack_scene_morphs(scene, self.rw.cache.morph_data_len)
            } else {
                Vec::new()
            };
            let moved = self.rw.instances.palette.write(
                &self.device,
                &self.queue,
                &self.shared.palette_layout,
                palette_slots,
                joint_matrices,
                prev_joint_matrices,
                crowd_previous_slot.map(|at| (at, crowd_frame.previous.as_slice())),
                &packed_morphs,
                morphs_changed,
            );
            self.particles.gpu.effect_meshes.bind_pose(
                &self.device,
                &self.rw.instances.palette,
                moved,
                (&self.shared.default_white, &self.sprite.sprite_sampler),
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
        // Only the sprite instances that changed since the last frame.
        let _ = self.sprite.sprite_upload.write(
            &self.device,
            &self.queue,
            &mut self.sprite.sprite_buffer,
            "sprites",
            sprite_instances,
        );
        if let (Some(of), Some(o)) = (overlay_frame, &scene.ui.overlay) {
            if overlay_fresh {
                let _ = self.overlay.upload.write(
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
                !self.output_format.has_srgb_suffix()
                    && self.output_format != HDR_FORMAT
                    && !self.has_linear_view(target),
            );
            crate::traffic::write_buffer(
                &self.queue,
                &self.overlay.uniform,
                0,
                bytemuck::cast_slice(&u),
            );
        }
        self.upload_paint(scene, target);
        // The sprite shaders' light map strips and ambient
        // (`SpriteFxFrame::light`).
        let ambient_2d = scene.sprite.lighting_2d.map_or(Vec3::ONE, |l| l.ambient);
        let fx_vals = [
            light_slots.count() as f32,
            ambient_2d.x,
            ambient_2d.y,
            ambient_2d.z,
        ];
        let fx_words: [u32; 4] = bytemuck::cast(fx_vals);
        if self.sprite.last_sprite_fx != Some(fx_words) {
            crate::traffic::write_buffer(
                &self.queue,
                &self.sprite.sprite_fx_buffer,
                16,
                bytemuck::bytes_of(&fx_vals),
            );
            self.sprite.last_sprite_fx = Some(fx_words);
        }
    }

    pub(super) fn upload_paint(&mut self, scene: &RenderScene, target: &RenderTarget) {
        // The UI materials' pipelines, as the pack adds them.
        self.paint
            .warm_materials(&self.device, &scene.ui.ui_materials);
        // Lock the glyph atlas once per frame: `paint.upload()` already invokes
        // `upload_glyphs()` internally, so only upload glyphs directly when the
        // paint arena is empty (world/overlay text without UI paint).
        if !scene.ui.paint.is_empty() {
            let textures = self.rw.cache.textures.len();
            // An image waits for its texture: a loaded one re-resolves.
            let revisions = og_core::hash::hash_words([textures as u64]);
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
        } else if !scene.sprite.texts.is_empty()
            || scene
                .ui
                .overlay
                .as_ref()
                .is_some_and(|o| !o.texts.is_empty())
        {
            let glyphs = scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
            self.paint.upload_glyphs(&self.device, &self.queue, &glyphs);
        }
    }
}
