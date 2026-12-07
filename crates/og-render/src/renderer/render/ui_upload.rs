//! The UI's tables and groups, uploaded after the graph is prepared: its
//! depth occluders read the graph's view depth, its glass the backdrop
//! pyramid.

use super::*;

pub(super) struct UploadUiInputs<'a> {
    pub scene: &'a RenderScene,
    pub overlay_frame: &'a Option<crate::overlay::OverlayFrame>,
    /// The overlay was built this frame: its tables are written (else they
    /// are last frame's, on the device already).
    pub overlay_fresh: bool,
    pub ui_uniform: Option<[f32; 12]>,
    pub glass_on: bool,
}

impl Renderer {
    /// Uploads the overlay UI's tables and groups.
    pub(super) fn upload_ui(
        &mut self,
        UploadUiInputs {
            scene,
            overlay_frame,
            overlay_fresh,
            ui_uniform,
            glass_on,
        }: UploadUiInputs<'_>,
    ) {
        let depth = self
            .graph
            .try_view(GraphTarget::LinDepth)
            .unwrap_or(&self.post.far_depth);
        self.paint.set_scene_depth(&self.device, Some(depth));
        // The UI's tables and groups: after the graph, whose view depth
        // occluders read.
        if let (Some(of), Some(_), Some(u)) = (overlay_frame, &scene.ui.overlay, ui_uniform) {
            let textures = &self.cache.textures;
            let backdrop = self.glass_targets.as_ref().filter(|_| glass_on).map(|g| {
                (
                    &g.pyramid_view,
                    &g.behind_view,
                    &g.source_view,
                    !self.output_format.has_srgb_suffix() && self.output_format != HDR_FORMAT,
                )
            });
            self.ui.upload(
                &self.device,
                &self.queue,
                &self.overlay.layout,
                scene,
                of,
                overlay_fresh,
                u,
                backdrop,
                |t| textures.get(t.index()).map(|g| g.view.clone()),
                |i| textures.get(i).map(|g| g.view.clone()),
                depth,
                &self.mips,
            );
        }
    }
}
