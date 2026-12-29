//! The probe GI's pass (gi_probes.rs): the due probes' relighting (its
//! cascades' and the live regions'), in compute, into the irradiance
//! field (field.rs); and the field's frame.

use super::*;

pub(super) struct GiProbesPass;

impl Pass for GiProbesPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::GiProbes,
        name: "gi-probes",
        needs: Caps::COMPUTE,
    };
    type State = Option<crate::gi_probes::GiProbes>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ();
    type Plan<'f> = ();

    fn state(r: &Renderer) -> &Self::State {
        &r.gi_probes
    }

    /// The pass runs when probes are due.
    fn bind<'f>(r: &'f Renderer, _: &'f mut (), _: ()) -> Option<()> {
        Self::state(r)
            .as_ref()
            .is_some_and(|g| g.due())
            .then_some(())
    }

    fn encode<'f>(st: &Self::State, _: &(), _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        let g = st.as_ref().expect("planned with it");
        cx.ctx.r.record_gi_probes(g, cx.encoder);
    }
}

impl Renderer {
    /// The probes' trace and blend over what the frame's lights, shadows,
    /// sky and field hold.
    fn record_gi_probes(&self, g: &crate::gi_probes::GiProbes, encoder: &mut Encoder) {
        let ibl = self.lights.ibl.views();
        g.record(
            &self.device,
            encoder,
            &self.lights.frame_buffer,
            (&self.shadows.atlas.array_view, &self.shadows.compare),
            (&self.lights.reflections.view, &ibl.sampler),
            &self.lights.field,
            &self.sky.cloud_shadow.view,
        );
    }

    /// The probe GI's next slice relit and nothing else drawn: a step of a
    /// capture's startup ([`Renderer::render_capture`]) after a frame of
    /// `scene` drew everything the probes read (the shadows, the sky, the
    /// lights and the field's header), which a capture's frames never
    /// change. A probe's light is the same as a whole frame would leave
    /// it; the frame around it is not drawn.
    pub(in crate::renderer) fn relight_probes(&mut self, scene: &RenderScene) {
        self.prepare_field(scene);
        let Some(g) = &mut self.gi_probes else {
            return;
        };
        g.write_params(&self.queue);
        if !g.due() {
            return;
        }
        let mut encoder = Encoder::untimed(self.device.create_command_encoder(
            &wgpu::CommandEncoderDescriptor {
                label: Some("gi probes (capture)"),
            },
        ));
        if let Some(g) = &self.gi_probes {
            self.record_gi_probes(g, &mut encoder);
            self.lights.field.bump();
        }
        self.queue.submit(Some(encoder.finish()));
    }

    /// Whether the probe GI lights `scene` on this renderer, in this frame or
    /// once its probes wait no longer.
    pub fn traces_field(&self, scene: &RenderScene) -> bool {
        self.runs(FramePass::GiProbes)
            && scene.frame.quality.global_illumination
            && !self.info.without.contains(LitFeatures::GI)
            && (scene.look.post.gi.is_some() || !scene.lighting.live_regions.is_empty())
    }

    /// What the probe GI traces this frame on this renderer: its cascades
    /// (the quality's count and rays; none, with live regions alone) and
    /// the live regions; none when it has neither, or the quality's GI
    /// switch, a device without compute, a renderer without GI or a frame
    /// whose probes wait says so.
    pub(in crate::renderer) fn frame_gi_probes<'s>(
        &self,
        scene: &'s RenderScene,
    ) -> Option<(crate::gi_probes::Trace, &'s [crate::IrradianceRegion])> {
        if !self.traces_field(scene) || scene.frame.probes_wait {
            return None;
        }
        let q = &scene.frame.quality;
        let regions = &scene.lighting.live_regions;
        let regions = &regions[..regions.len().min(crate::field::REGIONS)];
        let rays = q.gi_rays.clamp(32, 256);
        let trace = match scene.look.post.gi {
            Some(g) => crate::gi_probes::Trace {
                spacing: g.spacing,
                cascades: q.gi_cascades.clamp(1, crate::gi_probes::CASCADES as u32),
                rays,
                intensity: g.intensity,
                capture: self.capturing,
            },
            None if !regions.is_empty() => crate::gi_probes::Trace {
                spacing: 1.0,
                cascades: 0,
                rays,
                intensity: 1.0,
                capture: self.capturing,
            },
            None => return None,
        };
        Some((trace, regions))
    }

    /// The irradiance field's frame (field.rs): its baked regions (those a
    /// traced live region does not hold), then the probe GI's live entries
    /// (gi_probes.rs), the buffer and the moments atlas grown to hold them
    /// before the frame groups that bind them are made, and its header. A
    /// renderer without GI draws none of it.
    pub(in crate::renderer) fn prepare_field(&mut self, scene: &RenderScene) {
        let trace = self.frame_gi_probes(scene);
        let relit = trace.map_or(&[][..], |(_, r)| r);
        let baked = if self.info.without.contains(LitFeatures::GI) {
            &[][..]
        } else {
            &scene.lighting.baked.volumes[..]
        };
        let coats = self.count_coats(scene);
        self.lights.on_hair = self.lamps_on_hair(scene);
        // Room for as many as there ever were: lamps that come and go never make
        // the buffer again nor change how finely hair is lit.
        let lamps = self.lights.on_hair.len();
        if lamps > self.lights.on_hair_most {
            self.lights.on_hair_most = lamps.next_power_of_two();
        }
        let limits = self.device.limits();
        let most = (limits.max_storage_buffer_binding_size).min(limits.max_buffer_size) / 16;
        let field = &mut self.lights.field;
        let live_at = field.plan_baked(baked, relit);
        let live = trace.map_or(0, |(t, r)| crate::gi_probes::live_probes(&t, r));
        // The hair of each coat (systems/groom/density.rs) after the probes:
        // as much for each, so a coat that moves never makes the buffer again.
        let volumes_at = live_at + live * crate::field::RECORD;
        let volumes = match &self.world.strands {
            Some(s) => s.volume_vec4s(
                coats,
                self.lights.on_hair_most,
                (most as usize).saturating_sub(volumes_at),
            ),
            None => 0,
        };
        let fit = field.ensure(&self.device, &self.queue, (volumes_at, volumes), live);
        if fit.moved || fit.emptied {
            // The groups binding the buffer and the atlas: the frame's and
            // the effect passes' (the screen GI reads the field).
            self.lights.environment = None;
            self.graph.invalidate();
            if let Some(g) = self.gi_probes.as_mut().filter(|_| fit.emptied) {
                g.restart();
            }
        }
        let baked_changed = self.lights.field.write_baked(&self.queue);
        match trace {
            Some((trace, regions)) => {
                let g = self
                    .gi_probes
                    .get_or_insert_with(|| crate::gi_probes::GiProbes::new(&self.device));
                if baked_changed {
                    g.wake();
                }
                let cache = &self.rw.cache;
                let resource_key = (scene.id(), cache.asset_rev);
                let textures = |t: crate::TextureHandle| {
                    // Neither a render target nor a playing video stands
                    // still to be sampled.
                    let still = !cache.stream_serials.contains_key(&t.index());
                    let gpu = (cache.textures.get(t.index())).filter(|g| still && !g.target)?;
                    let revision = cache.texture_revisions[t.index()];
                    (revision != crate::DEFERRED_REVISION).then_some((&gpu.view, revision))
                };
                g.prepare(
                    &self.device,
                    &self.queue,
                    scene,
                    trace,
                    regions,
                    live_at,
                    resource_key,
                    &textures,
                );
            }
            None => {
                if let Some(g) = &mut self.gi_probes {
                    g.disable();
                }
            }
        }
        let live = self
            .gi_probes
            .as_ref()
            .map_or(&[][..], crate::gi_probes::GiProbes::entries);
        self.lights
            .field
            .write_header(&self.queue, live, if volumes > 0 { volumes_at } else { 0 });
        self.prepare_coats(scene, volumes_at, volumes);
    }
}
