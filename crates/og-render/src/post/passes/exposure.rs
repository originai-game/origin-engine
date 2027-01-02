//! The post chain's exposure: its rows, its adaptation and its checkpoint.

use super::*;

impl PostPasses {
    /// The post uniform's exposure row (`Post.exposure` in post.wgsl: the
    /// manual EV or the auto one's compensation, the mode, the metered range), which the flare passes and
    /// TAA read as well. Auto exposure always reads the adapted exposure
    /// (exposure.wgsl, at once at adaptation speed 0).
    pub fn exposure_rows(exposure: Exposure) -> [f32; 4] {
        match exposure {
            Exposure::Manual { ev } => [ev, 0.0, 0.0, 0.0],
            Exposure::Auto {
                compensation,
                min_ev,
                max_ev,
                ..
            } => [compensation, 1.0, min_ev, max_ev.max(min_ev)],
        }
    }

    /// Asks for the glare's pipelines; whether they are made.
    pub fn glare_ahead(&self) -> bool {
        let made = [self.glare[0].ahead(), self.glare[1].ahead()];
        made.iter().all(|&m| m)
    }

    /// Advances the adapted exposure's clock to this frame's tick and writes
    /// the adaptation's and the pre-exposure's uniforms. `slot` is the
    /// texture this frame writes; `incident` is the incident meter's share
    /// of the metered luminance (`incident::weight`), `outside`
    /// `ExposureMeter::outside` (0 without this frame's `ExposureState::outside`). The frame's
    /// pre-exposure and adapt passes do the rest. Auto exposure adapts (at
    /// once in a direction whose speed is 0, [`Exposure::adaptation`]); a
    /// manual one starts the next auto frame afresh. `at_once`: it reaches
    /// the metered exposure this frame (a capture's frames, between which no
    /// time passes: an effect that undoes the meter is drawn by the frame
    /// before's, so they settle on it together).
    #[allow(clippy::too_many_arguments)]
    pub fn advance_exposure(
        &mut self,
        queue: &wgpu::Queue,
        exposure: Exposure,
        background_luma: f32,
        incident: f32,
        outside: f32,
        tick: u64,
        tick_rate: f32,
        frame_dt_s: f32,
        slot: usize,
        at_once: bool,
    ) {
        let before = self
            .exposure
            .drawn
            .take()
            .is_some_and(|(written, both)| written != slot || both);
        self.exposure
            .pre
            .write(queue, exposure, before, background_luma);
        let Exposure::Auto {
            compensation,
            min_ev,
            max_ev,
            ..
        } = exposure
        else {
            self.exposure.last = None;
            return;
        };
        self.exposure.drawn = Some((slot, false));
        let (up, down) = exposure.adaptation().unwrap_or((0.0, 0.0));
        // The previous adapted exposure must be in the texture this frame
        // reads; a frame whose tick went back starts again. A frame of tick
        // 0, before the first tick, meters at once and is never adapted
        // from: one host draws it (the web shell's first frame, behind the
        // play gate) and another does not (`og run` draws from tick 1), so
        // the adaptation starts at the first ticked frame's metered
        // exposure on every host (web findings #5: Lantern Vale's first two
        // seconds were brighter on the web, which adapted from its tick 0
        // frame).
        let (dt, snap) = match self.exposure.last {
            _ if tick == 0 || at_once => (0.0, true),
            Some((t, written, both)) if tick >= t && (written != slot || both) => {
                let dt = if frame_dt_s > 0.0 {
                    frame_dt_s.clamp(1e-4, 1.0)
                } else {
                    (tick - t) as f32 / tick_rate.max(1e-3)
                };
                (dt, false)
            }
            _ => (0.0, true),
        };
        self.exposure.last = (tick > 0).then_some((tick, slot, false));
        let u = AdaptUniform {
            speed: [dt, up, down, snap as u32 as f32],
            meter: [
                compensation,
                min_ev,
                max_ev.max(min_ev),
                crate::scene::ADAPT_EASE_EV,
            ],
            incident: [incident, outside, 0.0, 0.0],
        };
        crate::traffic::write_buffer(queue, &self.adapt_buffer, 0, bytemuck::bytes_of(&u));
    }

    /// The next frame starts afresh: it adapts from nothing and is stored
    /// by its own incident light (a capture's first frame, which draws the
    /// same whatever was drawn before it).
    pub fn forget_exposure(&mut self) {
        self.exposure.last = None;
        self.exposure.drawn = None;
        self.exposure.pre.set_manual(None);
    }

    fn texels_copy(
        encoder: &mut crate::Encoder,
        from: &wgpu::Texture,
        from_x: u32,
        to: &wgpu::Texture,
        to_x: u32,
    ) {
        encoder.copy_texture_to_texture(
            wgpu::TexelCopyTextureInfo {
                texture: from,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: from_x,
                    y: 0,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyTextureInfo {
                texture: to,
                mip_level: 0,
                origin: wgpu::Origin3d {
                    x: to_x,
                    y: 0,
                    z: 0,
                },
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::Extent3d {
                width: EXPOSURE_TEXELS,
                height: 1,
                depth_or_array_layers: 1,
            },
        );
    }

    /// Keeps the exposures as they are now (the adapted one and the last
    /// frame's pre-exposure with it); the answer names them for
    /// [`PostPasses::restore_exposure`]. Recorded into `encoder`, so it
    /// copies what the frames submitted before it wrote.
    pub fn save_exposure(&mut self, encoder: &mut crate::Encoder) -> u64 {
        let id = self.exposure.next_id;
        self.exposure.next_id += 1;
        let at = (id % EXPOSURE_SAVES as u64) as u32;
        if let Some((written, _)) = self.exposure.drawn {
            Self::texels_copy(
                encoder,
                &self.exposure.textures[written],
                0,
                &self.exposure.saves,
                at * EXPOSURE_TEXELS,
            );
        }
        self.exposure.ring[at as usize] = Some(ExposureSave {
            id,
            drawn: self.exposure.drawn.is_some(),
            last_tick: self.exposure.last.map(|(t, ..)| t),
            manual: self.exposure.pre.manual(),
        });
        id
    }

    /// Brings back the exposures [`PostPasses::save_exposure`] kept as
    /// `id`; one no longer kept (or 0) starts the next frame afresh.
    /// Recorded into `encoder`.
    pub fn restore_exposure(&mut self, encoder: &mut crate::Encoder, id: u64) {
        let at = (id % EXPOSURE_SAVES as u64) as usize;
        let entry = self.exposure.ring[at].filter(|s| s.id == id && id != 0);
        let kept = entry.filter(|s| s.drawn);
        if kept.is_some() {
            for t in &self.exposure.textures {
                let from = at as u32 * EXPOSURE_TEXELS;
                Self::texels_copy(encoder, &self.exposure.saves, from, t, 0);
            }
        }
        // Both textures hold them: whichever the next frame reads.
        self.exposure.drawn = kept.map(|_| (0, true));
        self.exposure.last = kept.and_then(|s| s.last_tick).map(|tick| (tick, 0, true));
        self.exposure.pre.set_manual(entry.and_then(|s| s.manual));
    }
}
