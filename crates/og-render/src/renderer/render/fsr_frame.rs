//! FSR 3.1 in TAA's place (post/fsr.rs): its frame prepared where the
//! quality asks for it and the frame is not supersampled, else its
//! resources released.

use super::*;

pub(super) struct PrepareFsrInputs<'a> {
    pub scene: &'a RenderScene,
    pub cam: &'a frame::CameraFrame,
    pub taa: bool,
    pub slot: usize,
}

impl Renderer {
    /// Whether FSR 3.1 will resolve this frame instead of built-in TAA.
    pub(super) fn will_use_fsr(&self, scene: &RenderScene, taa: bool) -> bool {
        let post_size = self.history_size();
        let render = if self.width > post_size.0 || self.height > post_size.1 {
            std::cmp::Ordering::Greater
        } else if self.width < post_size.0 || self.height < post_size.1 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        };
        taa && scene
            .frame
            .quality
            .upscaler
            .drawn(render, self.info.caps.contains(Caps::COMPUTE))
            == crate::Upscaler::Fsr3
    }

    /// Whether the quality's upscaler resolves with FSR 3.1 at some render
    /// scale ([`crate::Upscaler::drawn`]), so TAA's history is made for its
    /// compute writes whichever resolves this frame.
    pub(super) fn fsr_history(&self, scene: &RenderScene) -> bool {
        let fsr = self.info.caps.contains(Caps::COMPUTE);
        let upscaler = scene.frame.quality.upscaler;
        upscaler.drawn(std::cmp::Ordering::Less, fsr) == crate::Upscaler::Fsr3
    }

    /// Prepares or releases the frame's FSR upscale; returns whether it runs.
    #[allow(clippy::too_many_lines)]
    pub(super) fn prepare_fsr(
        &mut self,
        PrepareFsrInputs {
            scene,
            cam,
            taa,
            slot,
        }: PrepareFsrInputs<'_>,
    ) -> bool {
        // FSR 3.1 in TAA's place (post/fsr.rs), where the quality's
        // upscaler draws it (`Upscaler::drawn`, automatic quality's rungs'
        // rule too).
        let post_size = self.history_size();
        let fsr = self.will_use_fsr(scene, taa);
        match self
            .graph
            .fsr_views(&self.post.black, &self.persistent, slot)
        {
            Some((color, depth, prepass_views, reactive, output, previous_output)) if fsr => {
                let frame = post::fsr::FsrFrame {
                    render: (self.width, self.height),
                    upscale: post_size,
                    jitter: self.taa_jitter(),
                    phases: frame::jitter_phases((self.width, self.height), post_size),
                    inv_view_proj: cam.jittered_view_proj.inverse(),
                    view_proj: cam.view_proj,
                    prev_view_proj: self.history.taa_history.unwrap_or(cam.view_proj),
                    proj: cam.proj,
                    reset: self.history.taa_history.is_none(),
                    still: self
                        .history
                        .taa_history
                        .is_none_or(|p| still_camera(&p, &cam.view_proj)),
                    tick: scene.frame.tick,
                    tick_rate: scene.frame.tick_rate,
                    frame_dt_s: scene.frame.frame_dt_s,
                    color,
                    depth,
                    prepass: prepass_views,
                    reactive,
                    output,
                    previous_output,
                };
                self.post.fsr.prepare(&self.queue, &frame);
            }
            _ => self.post.fsr.release(),
        }
        fsr
    }
}
