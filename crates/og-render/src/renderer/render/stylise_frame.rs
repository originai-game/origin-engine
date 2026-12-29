//! The stylise passes' frame: the conformed colour table remade when the
//! scene's colours change, the canvas's measured relief, and their uniform.

use super::*;

pub(super) struct PrepareFrameStyliseInputs<'a> {
    pub scene: &'a RenderScene,
    pub camera: &'a Camera,
    pub cam: &'a frame::CameraFrame,
    pub pixel: Option<crate::PixelFit>,
    pub lens: Option<LensDistortion>,
    pub prepass: bool,
}

impl Renderer {
    /// Prepares the stylise passes' table, canvas statistics and uniform.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_frame_stylise(
        &mut self,
        PrepareFrameStyliseInputs {
            scene,
            camera,
            cam,
            pixel,
            lens,
            prepass,
        }: PrepareFrameStyliseInputs<'_>,
    ) {
        let st = &scene.look.stylise;
        // The stylise passes' parameters, palette and canvas.
        let (colors, revision) = scene.conformed_colors();
        if revision != self.rw.conformed.0 {
            let (size, bytes) = crate::stylise::conformed_table(colors);
            self.rw.conformed = (
                revision,
                crate::post::texture_with_data(
                    &self.device,
                    &self.queue,
                    size,
                    wgpu::TextureFormat::R32Uint,
                    &bytes,
                ),
            );
        }
        // The canvas's mean height and spread, measured once per texture
        // revision: the wash reads the paper's relief about them.
        if let Some(t) = st.paint.and_then(|p| p.canvas) {
            let key = Some((t.index(), scene.texture_revision(t.index())));
            if key != self.rw.canvas_stats.0 {
                self.rw.canvas_stats = (key, scene.texture(t).map_or([0.0; 2], canvas_stats));
            }
        }
        if st.chain_bits() != 0
            || self.plate_ink(scene)
            || lens.is_some()
            || pixel.is_some()
            || self.history_size() != (self.out_width, self.out_height)
        {
            self.write_frame_stylise_uniform(
                st,
                scene,
                (camera, cam),
                pixel,
                lens,
                prepass,
                self.rw.canvas_stats.1,
            );
        }
    }
}
