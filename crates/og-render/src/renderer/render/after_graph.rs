//! The passes over the finished frame, the graph's last nodes, each timed
//! as the graph's passes are and listed only in a frame where it drew
//! (`Timed::WhenDrawn`), so the UI's budget reads from
//! `gpuPasses`: the viewport views over the finished frame, the lines
//! drawn under the overlay, the overlay and the paint pass among its runs,
//! and the HDR output's encode, in that order. Everything here is drawn
//! again each frame: a display frame may skip a draw here whose pipeline is
//! not ready (gpu/deferred.rs).

use super::*;

impl Renderer {
    /// Presents a UI that hides the scene without advancing any world history:
    /// the loading screen ([`crate::FrameGlobals::cover`]), or a page drawn
    /// before the scene can be. `None` leaves presentation to the frame graph;
    /// with `frame_skipped` nothing was presented. It is drawn offscreen and
    /// then copied to the surface; without one the caller hands it on.
    pub fn render_cover(&mut self, scene: &RenderScene) -> Result<Option<FrameStats>, RenderError> {
        let size = (self.out_width, self.out_height);
        let covers = scene.frame.cover.is_some();
        let composed = self.display.is_some();
        if covers {
            // Asked for before the scene's, which would hold them up.
            self.paint.start_paint();
            if self.surface.is_some() && !composed {
                self.glass.start_copy();
            }
        }
        if (cfg!(target_arch = "wasm32") && self.keep_frame)
            || !scene.frame.display
            || scene.frame.prepare_scripted
            || self.capturing
            // What a game draws over its UI is under its loading screen.
            || (!covers && (scene.ui.overlay.is_some() || scene.look.color_filter.is_some()))
        {
            return Ok(None);
        }
        let hides = ui::paint::PaintRenderer::covers_output(&scene.ui.paint, size, covers, |t| {
            scene.contains_texture(t) && !scene.texture_drawn_on_gpu(t) && scene.texture_opaque(t)
        });
        // What is under it is the scene's frame's to draw: none of it, nor the
        // pipelines it takes, is waited for here.
        let Some(paint) = hides.map(|first| scene.ui.paint.from_quad(first)) else {
            return Ok(None);
        };
        if let Some(stale) = scene.stale_handle(0, &[]) {
            return Err(RenderError::InvalidHandle(stale));
        }
        let _policy = crate::deferred::FramePolicy::open(false);
        self.paint.start_paint();
        self.sync(scene)?;
        let routed = self.prepare_frame_overlay(scene, &paint, &None);
        self.upload_paint(
            scene,
            &paint,
            match composed {
                true => &RenderTarget::Surface,
                false => &RenderTarget::Offscreen,
            },
        );
        let mut stats = FrameStats::default();
        if !self.paint.drawn() {
            return Ok(None);
        }
        for run in &self.paint.runs {
            if let ui::paint::PaintBind::Texture(t) = run.bind {
                if scene.texture_drawn_on_gpu(t) {
                    return Ok(None);
                }
                if !self.texture_uploaded(scene, t) {
                    crate::deferred::skip();
                    return Ok(Some(stats));
                }
            }
        }
        let mut encoder = Encoder::untimed(self.device.create_command_encoder(&Default::default()));
        let kept = &self.temporal.persistent;
        let output = &kept.offscreen_view;
        let twin = |own: &'_ Option<wgpu::TextureView>| own.clone().filter(|_| !composed);
        let (linear, encoded) = (twin(&kept.offscreen_linear), twin(&kept.offscreen_encoded));
        let under = self.glass_targets.as_ref().filter(|_| routed);
        crate::post::fullscreen_pass(
            &mut encoder,
            "cover",
            under.map_or(output, |g| &g.source_view),
            wgpu::LoadOp::Clear(wgpu::Color::BLACK),
            None,
            &self.sprite.white_sprite_group,
        );
        let _skip = crate::deferred::Skipping::open();
        OverlayPass::draw(
            self,
            &OverlayPlan {
                scene,
                cam: &frame::camera_frame(
                    &scene.frame.camera,
                    size.0 as f32 / size.1 as f32,
                    Vec2::ZERO,
                ),
                overlay_frame: None,
                line_frame: &Default::default(),
                color_filter: None,
                to: FinishedFrame {
                    routed,
                    overlay_view: match self.output_format.has_srgb_suffix() {
                        true => None,
                        false => linear.as_ref(),
                    },
                    paint_view: match ui::paint::encoded_format(self.output_format)
                        == self.output_format
                    {
                        true => Some(output),
                        false => encoded.as_ref(),
                    },
                    output,
                    output_texture: Some(&kept.offscreen),
                },
            },
            &mut encoder,
            &mut stats,
        );
        // Chrome may display even an acquired but unsubmitted surface: it is
        // acquired once every draw, and the copy to it, is available.
        let shows = self.surface.is_some();
        let copies = composed || !shows || self.glass.copies();
        if !copies || crate::deferred::skipped_now() != 0 {
            return Ok(Some(stats));
        }
        let mut shown = None;
        if shows
            && let Some((surface, to, _)) =
                self.acquire_surface_frame(&RenderTarget::Surface, false)?
        {
            let from = &self.temporal.persistent.offscreen_view;
            match &self.display {
                Some(display) => display.encode(
                    &self.device,
                    &self.queue,
                    &mut encoder,
                    (from, &to),
                    scene.look.range_limit,
                ),
                None => self.glass.copy(&self.device, &mut encoder, from, &to),
            };
            stats.draw_calls += 1;
            shown = Some(surface);
        }
        self.queue.submit([encoder.finish()]);
        if let Some(surface) = shown {
            self.queue.present(surface);
        }
        #[cfg(target_arch = "wasm32")]
        self.track_submission();
        // It fades off the scene once that is whole: part of what it waits for.
        if covers {
            self.paint.start_fade();
        }
        Ok(Some(stats))
    }
}

#[cfg(target_arch = "wasm32")]
impl Renderer {
    /// The page draws its own loading screen.
    pub(super) fn keep_loading(&mut self) {}
}

#[cfg(not(target_arch = "wasm32"))]
impl Renderer {
    /// Before a window's first frame: until one is whole, its frames draw
    /// what they can to [`RenderTarget::Offscreen`] and wait for no pipeline
    /// (`frame_skipped` says so), so that the window's thread stays free.
    /// `events` takes the window's events, between the parts of a long frame.
    pub fn retry_first(&mut self, events: fn()) {
        self.awaiting_display = true;
        self.loading_events = Some(events);
    }

    /// `work` behind the loading screen of another process's window: the
    /// screen is presented over `link` while it runs, not on a surface.
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    pub fn loading_on<T>(
        &mut self,
        link: &mut Option<shared_frames::FrameLink>,
        work: impl FnOnce(&mut Self) -> T,
    ) -> T {
        self.loading_link = link.take();
        let done = work(self);
        *link = self.loading_link.take();
        done
    }

    /// The frame just drawn, in the window of [`Self::loading_on`]'s link.
    #[cfg(any(target_os = "macos", target_os = "linux", windows))]
    pub fn present_linked(&mut self) {
        if let Some(mut link) = self.loading_link.take() {
            link.present(self);
            self.loading_link = Some(link);
        }
    }

    /// Between two parts of long work: while the loading screen is on show,
    /// the window's events are taken and the screen is presented again,
    /// below a display's rate so that neither waits for the display.
    pub fn keep_loading(&mut self) {
        const APART: std::time::Duration = std::time::Duration::from_millis(33);
        let Some((done, scale, at)) = self.loading_shown else {
            // The game's own screen is up, which only its next frame draws.
            if let Some(events) = self.loading_events {
                events();
            }
            return;
        };
        if at.elapsed() < APART {
            return;
        }
        if let Some(events) = self.loading_events {
            events();
        }
        // (A device lost here is replaced by the next frame.)
        let _ = self.present_loading(done, scale);
    }

    /// Presents the loading screen `scene` is drawn behind, out of sight (true):
    /// the game's own once all of it can be drawn, until then what the window
    /// opened with. False while the screen fades in over a scene on show, which
    /// is then drawn as ever. Called before the scene is drawn, whose
    /// `frame_skipped` the host reads.
    pub fn present_cover(
        &mut self,
        scene: &RenderScene,
        done: f32,
        scale: f32,
    ) -> Result<bool, RenderError> {
        let drawn = self.render_cover(scene)?.is_some();
        if !drawn && !self.awaiting_display {
            return Ok(false);
        }
        if drawn && crate::deferred::frame_skipped() == 0 {
            (self.cover_drawn, self.loading_shown) = (true, None);
            #[cfg(any(target_os = "macos", target_os = "linux", windows))]
            self.present_linked();
        } else if !self.cover_drawn {
            self.present_loading(done, scale)?;
        }
        // (Else the last picture of it stays.)
        Ok(true)
    }

    /// What the window shows until the game draws its own loading screen.
    pub fn set_opening_look(&mut self, look: crate::gpu::opening::OpeningLook) {
        self.opening_look = look;
    }

    /// Presents the loading screen in place of a frame, `done` of 1 ready,
    /// `scale` device pixels to a CSS px.
    pub fn present_loading(&mut self, done: f32, scale: f32) -> Result<(), RenderError> {
        self.loading_shown = Some((done, scale, std::time::Instant::now()));
        #[cfg(any(target_os = "macos", target_os = "linux", windows))]
        if let Some(mut link) = self.loading_link.take() {
            link.present_loading(self, done);
            self.loading_link = Some(link);
            return Ok(());
        }
        if let Some((surface, view, _)) =
            self.acquire_surface_frame(&RenderTarget::Surface, false)?
        {
            let mut encoder = self.device.create_command_encoder(&Default::default());
            crate::gpu::opening::Opening::draw(
                &mut self.opening,
                (&self.device, &self.queue),
                &mut encoder,
                &view,
                &self.opening_look,
                (done, scale),
            );
            self.queue.submit([encoder.finish()]);
            self.queue.present(surface);
        }
        Ok(())
    }
}

/// Where the frame's passes after the graph draw: the output, or a view of
/// it in its other encoding, and whether the frame goes through the glass
/// source on its way.
#[derive(Clone, Copy)]
pub(super) struct FinishedFrame<'f> {
    /// The frame goes through the glass source.
    pub routed: bool,
    /// The output's sRGB view the overlay blends in (`None`: the output).
    pub overlay_view: Option<&'f wgpu::TextureView>,
    /// Where the paint pass blends encoded values: the output or its
    /// plain view (`None`: the pass's layer, drawn over the output).
    pub paint_view: Option<&'f wgpu::TextureView>,
    pub output: &'f wgpu::TextureView,
    /// The output's texture when the renderer owns it (the offscreen
    /// target): what the paint pass's layer copies to blend over.
    pub output_texture: Option<&'f wgpu::Texture>,
}

/// A frame's viewport views (split-screen, views.rs).
pub(super) struct ViewportViewsPlan<'f> {
    pub tonemap: (crate::Tonemap, crate::AgxLook),
    pub hdr_curve: [f32; 4],
    pub view_plans: &'f [views::ViewPlan],
    pub viewport_format: wgpu::TextureFormat,
    pub to: FinishedFrame<'f>,
}

pub(super) struct ViewportViewsPass;

impl Pass for ViewportViewsPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::ViewportViews,
        name: "views",
        needs: Caps::NONE,
    };
    type State = views::Views;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = ViewportViewsPlan<'f>;
    type Plan<'f> = ViewportViewsPlan<'f>;

    fn state(r: &Renderer) -> &Self::State {
        &r.views
    }

    fn bind<'f>(
        _: &'f Renderer,
        _: &'f mut (),
        plan: Self::BindIn<'f>,
    ) -> Option<ViewportViewsPlan<'f>> {
        Some(plan)
    }

    /// Viewport views over the finished frame, under the lines and the
    /// overlay.
    fn encode<'f>(
        st: &Self::State,
        plan: &ViewportViewsPlan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let r = cx.ctx.r;
        let FinishedFrame {
            routed,
            overlay_view,
            output,
            ..
        } = plan.to;
        for p in plan
            .view_plans
            .iter()
            .filter(|p| matches!(p.dest, views::Dest::Viewport(_)))
        {
            // Into the glass source when the frame is routed through it,
            // so the blit at the end keeps them.
            let routed_view =
                r.glass_targets
                    .as_ref()
                    .filter(|_| routed)
                    .and_then(|g| match overlay_view {
                        None => Some(&g.source_view),
                        Some(_) => g.source_linear_view.as_ref(),
                    });
            let dest = routed_view.unwrap_or(overlay_view.unwrap_or(output));
            st.resolve(
                &r.device,
                &r.queue,
                cx.encoder,
                p,
                plan.tonemap,
                plan.hdr_curve,
                dest,
                plan.viewport_format,
                false,
            );
            cx.stats.draw_calls += 1;
        }
    }
}

/// A frame's overlay, and the lines and the paint drawn among it.
pub(super) struct OverlayPlan<'f> {
    pub scene: &'f RenderScene,
    pub cam: &'f frame::CameraFrame,
    pub overlay_frame: Option<&'f crate::overlay::OverlayFrame>,
    pub line_frame: &'f crate::lines::LineFrame,
    pub color_filter: Option<crate::ColorFilter>,
    pub to: FinishedFrame<'f>,
}

pub(super) struct OverlayPass;

impl Pass for OverlayPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::Overlay,
        name: "overlay",
        needs: Caps::NONE,
    };
    type State = ();
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    type BindIn<'f> = OverlayPlan<'f>;
    type Plan<'f> = OverlayPlan<'f>;

    fn state(_: &Renderer) -> &Self::State {
        &()
    }

    fn bind<'f>(_: &'f Renderer, _: &'f mut (), plan: Self::BindIn<'f>) -> Option<OverlayPlan<'f>> {
        Some(plan)
    }

    /// The overlay over the finished frame. A frame routed through the
    /// glass source (src/post/glass.rs) draws it there when the paint
    /// reads what is under it or a colour filter reads the whole frame,
    /// and copies the source to the output at the end; otherwise the
    /// source is copied first and the overlay draws into the output.
    fn encode<'f>(_: &(), plan: &OverlayPlan<'f>, _: FramePass, cx: &mut EncodeCx<'_, 'f>) {
        Self::draw(cx.ctx.r, plan, cx.encoder, cx.stats);
    }
}

impl OverlayPass {
    pub(super) fn draw(
        r: &Renderer,
        plan: &OverlayPlan<'_>,
        encoder: &mut Encoder,
        stats: &mut FrameStats,
    ) {
        let &OverlayPlan {
            scene,
            cam,
            overlay_frame,
            line_frame,
            color_filter,
            to:
                FinishedFrame {
                    routed,
                    overlay_view,
                    paint_view,
                    output,
                    output_texture,
                },
        } = plan;
        let runs: &[overlay::OverlayRun] = overlay_frame.map_or(&[], |f| &f.runs);
        let decode = !r.output_format.has_srgb_suffix() && r.output_format != HDR_FORMAT;
        let mut layered = None;
        let mut paint_to = paint_view;
        if let (Some(g), true) = (&r.glass_targets, routed) {
            // A colour filter keeps the whole overlay in the source, and
            // so does a paint that reads what is under it.
            let over_content = color_filter.is_some() || r.paint.reads_target_uploaded();
            // The overlay draws into the source through the view it blends in.
            layered = match (over_content, overlay_view) {
                (false, _) => None,
                (true, None) => Some(&g.source_view),
                (true, Some(_)) => g.source_linear_view.as_ref(),
            };
            // The paint pass with it, through the view that keeps what its
            // shader encodes.
            if layered.is_some() {
                paint_to = match decode {
                    true => Some(&g.source_view),
                    false => g.source_encoded_view.as_ref(),
                };
            } else {
                // The source as it is now to the output, filtered (only the
                // scene, where the overlay has no view into the source).
                stats.draw_calls += match &color_filter {
                    Some(f) => r.glass.filter(&r.queue, encoder, g, output, f, decode),
                    None => r.glass.blit(encoder, g, output),
                };
            }
        }
        // Lines over the finished frame (debug draw, screen lines), under
        // the overlay, where the overlay draws (lines.rs).
        if line_frame.overlay.1 > 0 {
            let srgb_view = overlay_view.is_some();
            r.lines.set_overlay_uniform(
                &r.queue,
                &lines::LineUniform::new(
                    cam.view_proj,
                    cam.proj,
                    r.out_width,
                    r.out_height,
                    scene.frame.css_height,
                    !srgb_view
                        && !r.output_format.has_srgb_suffix()
                        && r.output_format != HDR_FORMAT,
                ),
            );
            let target = layered.unwrap_or(overlay_view.unwrap_or(output));
            stats.draw_calls += r.lines.draw_overlay(encoder, target, srgb_view, line_frame);
        }
        // The overlay: over the finished frame, in the output (or its sRGB
        // view), or in the glass source the frame is routed through.
        // og-ui's paint arena draws at the UI's layer: after the runs
        // under it, before a game's screen layers over it (ui/paint.rs),
        // blending encoded values: in the overlay's pass where that does
        // too, else in a pass of its own on `paint_to`, else in its layer,
        // drawn here over the target.
        let paint = r.paint.drawn() && !scene.ui.paint.is_empty();
        // A paint whose backdrops end its pass draws in passes of its own.
        let paint_shared = decode && overlay_view.is_none() && !r.paint.splits();
        fn paint_group(r: &Renderer, bind: ui::paint::PaintBind) -> &wgpu::BindGroup {
            match bind {
                ui::paint::PaintBind::Texture(t) => r.rw.cache.sprite_groups[t.index()]
                    .as_ref()
                    .expect("made at upload"),
                // A glyph page and a group's result are the pass's own.
                ui::paint::PaintBind::White
                | ui::paint::PaintBind::Glyphs(..)
                | ui::paint::PaintBind::Group(_) => &r.sprite.white_sprite_group,
            }
        }
        let group1 = |bind| paint_group(r, bind);
        let cx = ui::paint::GroupCx {
            device: &r.device,
            queue: &r.queue,
            group1: &group1,
            layout: &r.sprite.sprite_layout,
            sampler: &r.sprite.sprite_sampler,
            materials: &plan.scene.ui.ui_materials,
            time: plan.scene.ui.paint.time,
            // The texels the GPU holds: a stand-in's or a replaced
            // texture's until its upload (assets.rs's budget).
            texture_revision: &|t| match plan.scene.texture_drawn_on_gpu(t) {
                true => None,
                false => r.rw.cache.texture_revisions.get(t.index()).copied(),
            },
            texture_view: &|t| r.rw.cache.textures.get(t.index()).map(|g| g.view.clone()),
        };
        // The groups' layers and their filters, before anything reads them.
        if paint {
            stats.draw_calls += r.paint.record_groups(encoder, &cx);
        }
        // What a backdrop reads where the paint draws in the target: the
        // glass source the frame goes through ([`PaintRenderer::reads_target`]).
        let paint_pass = |encoder: &mut crate::Encoder, view, load| {
            let under = match layered {
                Some(_) => ui::paint::Under::Target(view, (r.out_width, r.out_height)),
                None => ui::paint::Under::None,
            };
            r.paint.record_main(encoder, &cx, view, load, under)
        };
        // The pass's own layer, drawn where the paint lies among the runs.
        let paint_layer = match (paint, paint_to) {
            (true, None) => r.paint.layer(),
            _ => None,
        };
        let paint_at = overlay_frame.map_or(0, |f| f.ui_at).min(runs.len());
        if !runs.is_empty() || paint {
            let linear = overlay_view.is_some();
            let target = layered.unwrap_or(overlay_view.unwrap_or(output));
            // The texture under `target`, which the paint pass's layer
            // copies to blend over in encoded values.
            let behind = match layered {
                Some(_) => r.glass_targets.as_ref().map(|g| g.source()),
                None => output_texture,
            };
            // The runs under the paint and those over it, each in a pass
            // of its own.
            let mut cuts: Vec<usize> = Vec::new();
            if paint {
                cuts.push(paint_at);
            }
            cuts.push(runs.len());
            let mut from = 0;
            let mut painted = !paint;
            for &to in &cuts {
                let paint_here = !painted && from == paint_at;
                painted |= paint_here;
                let paint_own = paint_to.filter(|_| paint_here && !paint_shared);
                if let Some(view) = paint_own {
                    stats.draw_calls += paint_pass(encoder, view, wgpu::LoadOp::Load);
                }
                let over = paint_here && paint_own.is_none() && !paint_shared;
                if let (true, Some(texture)) = (over, behind) {
                    stats.draw_calls += r.paint.copy_behind(encoder, texture);
                }
                if let (true, Some(layer)) = (paint_here, paint_layer) {
                    let clear = wgpu::LoadOp::Clear(wgpu::Color::TRANSPARENT);
                    let under = ui::paint::Under::Layer(over && behind.is_some());
                    stats.draw_calls += r.paint.record_main(encoder, &cx, layer, clear, under);
                }
                if to > from || (paint_here && paint_own.is_none()) {
                    let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                        label: Some("overlay"),
                        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                            view: target,
                            depth_slice: None,
                            resolve_target: None,
                            ops: wgpu::Operations {
                                load: wgpu::LoadOp::Load,
                                store: wgpu::StoreOp::Store,
                            },
                        })],
                        depth_stencil_attachment: None,
                        timestamp_writes: None,
                        occlusion_query_set: None,
                        multiview_mask: None,
                    });
                    if paint_here && paint_shared {
                        stats.draw_calls += r.paint.draw(&mut pass, |bind| paint_group(r, bind));
                    } else if paint_here && paint_own.is_none() {
                        stats.draw_calls += r.paint.composite(&mut pass, behind.is_some());
                    }
                    if to > from {
                        stats.draw_calls += r.draw_overlay_runs(&mut pass, &runs[from..to], linear);
                    }
                }
                from = to;
            }
        }
        if let (Some(g), Some(_)) = (&r.glass_targets, layered) {
            stats.draw_calls += match &color_filter {
                Some(f) => r.glass.filter(&r.queue, encoder, g, output, f, decode),
                None => r.glass.blit(encoder, g, output),
            };
        }
    }
}

pub(super) struct HdrOutputPass;

impl Pass for HdrOutputPass {
    const DESC: PassDesc = PassDesc {
        pass: FramePass::HdrOutput,
        name: "hdr-output",
        needs: Caps::NONE,
    };
    type State = Option<display::Output>;
    type Frame = ();
    type PlanIn<'a> = ();
    type UploadIn<'a> = ();
    /// The frame drawn (the offscreen target), where it goes and how
    /// bright it may be (the scene's `range_limit`).
    type BindIn<'f> = (
        &'f wgpu::TextureView,
        &'f wgpu::TextureView,
        og_draw::RangeLimit,
    );
    /// The frame drawn (the offscreen target), the surface's view and the
    /// limit.
    type Plan<'f> = (
        &'f wgpu::TextureView,
        &'f wgpu::TextureView,
        og_draw::RangeLimit,
    );

    fn state(r: &Renderer) -> &Self::State {
        &r.display
    }

    fn bind<'f>(r: &'f Renderer, _: &'f mut (), views: Self::BindIn<'f>) -> Option<Self::Plan<'f>> {
        r.display.as_ref().map(|_| views)
    }

    fn encode<'f>(
        st: &Self::State,
        &(output, destination, limit): &Self::Plan<'f>,
        _: FramePass,
        cx: &mut EncodeCx<'_, 'f>,
    ) {
        let display = st.as_ref().expect("planned with it");
        let r = cx.ctx.r;
        display.encode(
            &r.device,
            &r.queue,
            cx.encoder,
            (output, destination),
            limit,
        );
        cx.stats.draw_calls += 1;
    }
}
