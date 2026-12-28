//! og-tests' gfx scenes in a browser.
//!
//! One scene at a time: [`og_gfx_open`] builds it and a renderer on WebGPU,
//! [`og_gfx_render`] draws frames to the renderer's offscreen target exactly
//! as `og_tests::harness::render_built` does natively (the scene's update before
//! each), and [`og_gfx_capture`] reads the last one back as RGBA8.
//! [`og_gfx_cpu_culling`] makes the scenes opened after it cull on the CPU
//! (as a device without indirect draws, `OG_GFX_CULLING=cpu` natively). The
//! comparison and the timing are the runner's
//! (`packages/engine/tests/web/reference-gfx.ts`).

#[cfg(target_arch = "wasm32")]
mod web {
    use og_render::{Backend, RenderDesc, RenderTarget, Renderer};
    use og_tests::contract::scatter::ScatterCheck;
    use og_tests::contract::taau::{TAAU_CASES, TAAU_FRAMES};
    use og_tests::registry::{self, GfxScene};
    use std::cell::{Cell, RefCell};
    use wasm_bindgen::prelude::*;

    struct Open {
        built: GfxScene,
        renderer: Renderer,
        frame: u32,
    }

    thread_local! {
        static OPEN: RefCell<Option<Open>> = const { RefCell::new(None) };
        static CPU_CULLING: Cell<bool> = const { Cell::new(false) };
        /// A bisect's cut-down ([`og_gfx_bisect`]), applied to every scene
        /// opened after it.
        static BISECT: RefCell<String> = const { RefCell::new(String::new()) };
        /// The open renderer's uncaptured WebGPU errors since it opened. The
        /// browser only prints them to its own console (natively wgpu
        /// panics on one: presentation.rs `watch`); a capture with any fails
        /// with them, so the runner names the error behind a broken frame.
        static GPU_ERRORS: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
    }

    /// How many times a wait asks the browser, yielding between: about four
    /// minutes, since a renderer's first frames wait for a driver with an
    /// empty shader cache, longer when other pages compile beside it. The
    /// runner bounds the whole wait in seconds.
    const POLLS: u32 = 60_000;

    fn err(e: impl std::fmt::Display) -> JsValue {
        JsValue::from_str(&e.to_string())
    }

    /// Every scene id held to a reference frame, in the registry's order.
    #[wasm_bindgen]
    pub fn og_gfx_scenes() -> Vec<String> {
        registry::checked()
    }

    /// Every WGSL module the renderer compiles (`og_render::shader_sources`),
    /// as JSON `[{label, wgsl, needs}]`: reference-gfx.ts hands each to the
    /// browser's own WGSL compiler, whose uniformity analysis refuses what
    /// naga's (crates/og-render/tests/shaders.rs) lets through: a derivative
    /// after a return that depends on a per-pixel value made the whole
    /// terrain module invalid in Chrome, and every frame with it.
    #[wasm_bindgen]
    pub fn og_gfx_shader_sources() -> String {
        let all: Vec<_> = og_render::shader_sources()
            .into_iter()
            .map(|s| {
                serde_json::json!({ "label": s.label, "wgsl": s.wgsl,
                    "needs": s.needs.names().collect::<Vec<_>>() })
            })
            .collect();
        serde_json::Value::from(all).to_string()
    }

    /// Every visible scattered copy must reach the rendered image, not
    /// just the cull's counters (`og_tests::contract::scatter`).
    #[wasm_bindgen]
    pub async fn og_gfx_check_scatter() -> Result<u32, JsValue> {
        let check = ScatterCheck::new();
        let mut renderer = Renderer::new(&RenderDesc {
            backend: Backend::WebGpu,
            ..ScatterCheck::desc()
        })
        .await
        .map_err(err)?;
        renderer
            .device()
            .on_uncaptured_error(std::sync::Arc::new(|e: og_render::wgpu::Error| {
                web_sys::console::error_1(&e.to_string().into())
            }));
        renderer
            .render(&check.scene, &RenderTarget::Offscreen)
            .map_err(err)?;
        tick().await?;
        renderer
            .render(&check.scene, &RenderTarget::Offscreen)
            .map_err(err)?;
        // Background pipelines are released after the second frame.
        // Wait for compilation, not for an image assertion to pass.
        settle("scatter").await?;
        renderer
            .render(&check.scene, &RenderTarget::Offscreen)
            .map_err(err)?;
        let image = capture(&renderer, "scatter").await?;
        check.verify(&image).map_err(err)
    }

    /// Foreground geometry must not borrow background history under
    /// camera or object motion (`og_tests::contract::taau`).
    #[wasm_bindgen]
    pub async fn og_gfx_check_taau_motion() -> Result<u32, JsValue> {
        let mut checked = 0;
        for case in TAAU_CASES {
            let name = case.name;
            let mut scene = case.scene();
            let mut renderer = Renderer::new(&RenderDesc {
                backend: Backend::WebGpu,
                ..case.desc()
            })
            .await
            .map_err(err)?;
            GPU_ERRORS.with(|errors| errors.borrow_mut().clear());
            renderer.device().on_uncaptured_error(std::sync::Arc::new(
                |e: og_render::wgpu::Error| {
                    GPU_ERRORS.with(|errors| errors.borrow_mut().push(e.to_string()));
                },
            ));
            renderer.set_render_scale(case.scale);
            // Release and settle background compilation, not an image
            // assertion: each case below has a fixed number of renders.
            for _ in 0..2 {
                renderer
                    .render(&scene, &RenderTarget::Offscreen)
                    .map_err(err)?;
                tick().await?;
            }
            settle(&format!("TAAU {name}")).await?;
            renderer.reset_history();
            for frame in 0..TAAU_FRAMES {
                case.step(&mut scene, frame);
                renderer
                    .render(&scene, &RenderTarget::Offscreen)
                    .map_err(err)?;
            }
            let image = capture(&renderer, &format!("TAAU {name}")).await?;
            let errors = GPU_ERRORS.with(|errors| std::mem::take(&mut *errors.borrow_mut()));
            if !errors.is_empty() {
                return Err(err(format!("TAAU {name}: {}", errors.join("\n"))));
            }
            checked += case.check(&image).map_err(err)?;
        }
        Ok(checked)
    }

    /// Waits for every pipeline the renderer requested to compile.
    async fn settle(what: &str) -> Result<(), JsValue> {
        for _ in 0..POLLS {
            let pipelines = og_render::pipeline_stats();
            if pipelines.requested == pipelines.settled {
                return Ok(());
            }
            tick().await?;
        }
        Err(err(format!("{what}: pipelines did not finish compiling")))
    }

    /// The renderer's last frame, read back.
    async fn capture(renderer: &Renderer, what: &str) -> Result<og_render::RgbaImage, JsValue> {
        let mut request = renderer.begin_capture().map_err(err)?;
        for _ in 0..POLLS {
            if let Some(image) = request.try_finish(renderer).map_err(err)? {
                return Ok(image);
            }
            tick().await?;
        }
        Err(err(format!(
            "{what}: capture did not land in {POLLS} polls"
        )))
    }

    /// Whether the scenes opened from now on cull on the CPU
    /// (as a device without indirect draws) rather than on the GPU.
    #[wasm_bindgen]
    pub fn og_gfx_cpu_culling(cpu: bool) {
        CPU_CULLING.with(|c| c.set(cpu));
    }

    /// Cuts every scene opened from now on down, to bisect a frame that
    /// draws wrong on one backend: a comma list of `keep:<n>` (the first n instances of the
    /// first instance's mesh, the rest kept), `first` (only the first
    /// instance's mesh), `noshadow` (the sun casts none), `nomeshlets` (no
    /// batch draws through the meshlet path), `apart` (the cull submitted
    /// before the frame, not with it), `direct` (the lit passes draw the
    /// culled regions with `draw_indexed`, not the indirect args), `samemat` and `samemesh` (every
    /// instance the first's material or mesh), `sphere:<segments>x<rings>`
    /// (the first instance's mesh's instances drawn with that sphere).
    /// Empty: none.
    #[wasm_bindgen]
    pub fn og_gfx_bisect(spec: String) {
        BISECT.with(|b| *b.borrow_mut() = spec);
    }

    fn cut_down(built: &mut GfxScene) -> Result<(), String> {
        let spec = BISECT.with(|b| b.borrow().clone());
        Renderer::debug_cull_apart(false);
        Renderer::debug_cull_direct(false);
        for knob in spec.split(',').map(str::trim).filter(|k| !k.is_empty()) {
            let scene = &mut built.scene;
            let mesh = scene.objects.instances.first().map(|i| i.mesh);
            match knob.split_once(':') {
                None if knob == "first" => scene.objects.instances.retain(|i| Some(i.mesh) == mesh),
                None if knob == "noshadow" => scene.lighting.light.cast_shadows = false,
                None if knob == "nomeshlets" => scene.objects.meshlets = false,
                None if knob == "apart" => Renderer::debug_cull_apart(true),
                None if knob == "direct" => Renderer::debug_cull_direct(true),
                None if knob == "samemat" => {
                    let m = scene.objects.instances.first().map(|i| i.material);
                    for i in &mut scene.objects.instances {
                        i.material = m.expect("an instance");
                    }
                }
                None if knob == "samemesh" => {
                    for i in &mut scene.objects.instances {
                        i.mesh = mesh.expect("an instance");
                    }
                }
                Some(("sphere", sr)) => {
                    let (a, b) = sr
                        .split_once('x')
                        .and_then(|(a, b)| Some((a.parse().ok()?, b.parse().ok()?)))
                        .ok_or_else(|| format!("bisect: sphere:{sr}"))?;
                    let m = scene.add_mesh(og_render::shapes::sphere(a, b));
                    for i in scene
                        .objects
                        .instances
                        .iter_mut()
                        .filter(|i| Some(i.mesh) == mesh)
                    {
                        i.mesh = m;
                    }
                }
                Some(("keep", n)) => {
                    let n: usize = n.parse().map_err(|_| format!("bisect: keep:{n}"))?;
                    let mut kept = 0;
                    scene.objects.instances.retain(|i| {
                        if Some(i.mesh) != mesh {
                            return true;
                        }
                        kept += 1;
                        kept <= n
                    });
                }
                _ => return Err(format!("bisect: no knob {knob}")),
            }
        }
        Ok(())
    }

    /// Builds og-tests scene `scene` and its renderer
    /// (WebGPU, headless). Resolves to a JSON description: tier, adapter,
    /// antialiasing, the frames it renders before its capture and its size.
    #[wasm_bindgen]
    pub async fn og_gfx_open(scene: String) -> Result<String, JsValue> {
        // A panic aborts with only "unreachable" in the console; its message
        // (a wgpu validation error, say) is what the runner reports.
        static HOOK: std::sync::Once = std::sync::Once::new();
        HOOK.call_once(|| {
            std::panic::set_hook(Box::new(|info| {
                web_sys::console::error_1(&format!("og-tests-web panicked: {info}").into());
            }))
        });
        OPEN.with(|o| o.borrow_mut().take());
        og_render::set_pipeline_mode(og_render::PipelineMode::Async);
        let mut built = registry::build(&scene).map_err(err)?;
        built.desc.backend = Backend::WebGpu;
        cut_down(&mut built).map_err(err)?;
        if CPU_CULLING.with(Cell::get) {
            built.desc.without_downlevel = og_render::wgpu::DownlevelFlags::INDIRECT_EXECUTION;
        }
        let mut renderer = Renderer::new(&built.desc).await.map_err(err)?;
        GPU_ERRORS.with(|e| e.borrow_mut().clear());
        renderer
            .device()
            .on_uncaptured_error(std::sync::Arc::new(|e: og_render::wgpu::Error| {
                GPU_ERRORS.with(|errors| errors.borrow_mut().push(e.to_string()));
            }));
        renderer.set_render_scale(built.render_scale);
        let info = renderer.info();
        let json = format!(
            "{{\"tier\":{:?},\"adapter\":{:?},\"software\":{},\"antialias\":\"{:?}\",\"frames\":{},\"width\":{},\"height\":{}}}",
            info.backend_tier(),
            info.adapter,
            info.software(),
            info.antialias,
            built.frames.max(1),
            built.desc.width,
            built.desc.height,
        );
        OPEN.with(|o| {
            *o.borrow_mut() = Some(Open {
                built,
                renderer,
                frame: 0,
            })
        });
        Ok(json)
    }

    /// Draws `n` frames of the open scene, each after its update (frame
    /// indices continue across calls). Returns the last frame's counts as
    /// JSON; with GPU culling they are `counts_lag` frames old (the browser
    /// cannot wait for the frame's own; every frame asks for its counts).
    #[wasm_bindgen]
    pub fn og_gfx_render(n: u32) -> Result<String, JsValue> {
        OPEN.with(|o| {
            let mut o = o.borrow_mut();
            let open = o.as_mut().ok_or_else(|| err("no scene open"))?;
            let renderer = &mut open.renderer;
            let mut stats = og_render::FrameStats::default();
            for _ in 0..n {
                if let Some(update) = open.built.update {
                    update(&mut open.built.scene, open.frame);
                }
                open.frame += 1;
                renderer.request_culling_counts();
                stats = renderer
                    .render(&open.built.scene, &RenderTarget::Offscreen)
                    .map_err(err)?;
            }
            Ok(format!(
                "{{\"gpu_culling\":{},\"draws\":{},\"instances\":{},\"culled\":{},\"occluded\":{},\"triangles\":{},\"shadow_casters\":{},\"counts_lag\":{},\"bundles\":{},\"bundles_direct\":{}}}",
                stats.gpu_culling,
                stats.draw_calls,
                stats.instances,
                stats.culled,
                stats.occluded,
                stats.triangles,
                stats.shadow_casters,
                stats.counts_lag,
                stats.bundles,
                stats.bundles_direct,
            ))
        })
    }

    /// Draws a deterministic converged capture frame of the open scene
    /// (`Renderer::render_capture`, resetting temporal TAA/GI/exposure history)
    /// so repeated captures of the same scene with different post filters share
    /// identical base pixels.
    ///
    /// A capture waits for every pipeline it meets, and a wait compiles on the
    /// GPU process's main task: a cold driver spent minutes and 15 GB there,
    /// and lost the device. So, as the web host does (`captureReady`,
    /// packages/engine/src/web/worker/run.ts), frames that wait for none ask
    /// for them first, until one asks for nothing new. A page without the
    /// worker's hook (worker/device.ts) compiles as it draws.
    #[wasm_bindgen]
    pub async fn og_gfx_render_reference() -> Result<(), JsValue> {
        loop {
            let asked = og_render::pipeline_stats().asks;
            OPEN.with(|o| {
                let mut o = o.borrow_mut();
                let open = o.as_mut().ok_or_else(|| err("no scene open"))?;
                let frame = &mut open.built.scene.frame;
                let display = std::mem::replace(&mut frame.display, true);
                frame.prepare_scripted = true;
                let drawn = open
                    .renderer
                    .render(&open.built.scene, &RenderTarget::Offscreen);
                let frame = &mut open.built.scene.frame;
                frame.display = display;
                frame.prepare_scripted = false;
                drawn.map(|_| ()).map_err(err)
            })?;
            settle("reference frame").await?;
            if og_render::pipeline_stats().asks == asked {
                break;
            }
        }
        OPEN.with(|o| {
            let mut o = o.borrow_mut();
            let open = o.as_mut().ok_or_else(|| err("no scene open"))?;
            open.renderer
                .render_capture(&open.built.scene, &RenderTarget::Offscreen)
                .map(|_| ())
                .map_err(err)
        })
    }

    /// The open scene's last frame as RGBA8, rows top to bottom; resolves
    /// when the GPU has finished every frame submitted before it.
    #[wasm_bindgen]
    pub async fn og_gfx_capture() -> Result<Vec<u8>, JsValue> {
        let mut request = OPEN.with(|o| {
            let o = o.borrow();
            let open = o.as_ref().ok_or_else(|| err("no scene open"))?;
            open.renderer.begin_capture().map_err(err)
        })?;
        // Poll until the copy lands, yielding to the browser between tries
        // (the readback's map completes on its event loop).
        for _ in 0..POLLS {
            let done = OPEN.with(|o| {
                let o = o.borrow();
                let open = o.as_ref().ok_or_else(|| err("the scene was closed"))?;
                request.try_finish(&open.renderer).map_err(err)
            })?;
            if let Some(image) = done {
                let errors = GPU_ERRORS.with(|e| std::mem::take(&mut *e.borrow_mut()));
                if !errors.is_empty() {
                    return Err(err(format!("WebGPU errors: {}", errors.join("\n"))));
                }
                return Ok(image.pixels);
            }
            tick().await?;
        }
        Err(err(format!(
            "capture: the copy did not land in {POLLS} polls"
        )))
    }

    /// The open scene's GPU culling counts and buffer names after its last
    /// frame, as JSON (`{"instances", "batches", "buffers": [{name, bytes}]}`),
    /// or `null` when the scene culled on the CPU. A debug readback: the
    /// runner compares one frame's cull between two browsers.
    #[wasm_bindgen]
    pub fn og_gfx_cull_layout() -> Result<String, JsValue> {
        OPEN.with(|o| {
            let o = o.borrow();
            let open = o.as_ref().ok_or_else(|| err("no scene open"))?;
            Ok(match open.renderer.debug_cull_counts() {
                None => "null".to_string(),
                Some((n, b)) => {
                    let buffers = open.renderer.debug_cull_buffers();
                    let list: Vec<String> = buffers
                        .iter()
                        .map(|(name, buf)| {
                            format!("{{\"name\":{name:?},\"bytes\":{}}}", buf.size())
                        })
                        .collect();
                    format!(
                        "{{\"instances\":{n},\"batches\":{b},\"buffers\":[{}]}}",
                        list.join(",")
                    )
                }
            })
        })
    }

    /// The open scene's last frame's render-graph passes in execution
    /// order, as a JSON array of names (a bisect reads which passes drew).
    #[wasm_bindgen]
    pub fn og_gfx_passes() -> Result<String, JsValue> {
        OPEN.with(|o| {
            let o = o.borrow();
            let open = o.as_ref().ok_or_else(|| err("no scene open"))?;
            let names = open
                .renderer
                .frame_graph()
                .map(|p| p.ordered_names())
                .unwrap_or_default();
            Ok(format!("{names:?}"))
        })
    }

    /// The bytes of the open scene's GPU culling buffer `name`
    /// ([`og_gfx_cull_layout`]) as the last frame left them.
    #[wasm_bindgen]
    pub async fn og_gfx_cull_buffer(name: String) -> Result<Vec<u8>, JsValue> {
        let state = std::rc::Rc::new(Cell::new(None::<bool>));
        let staging = OPEN.with(|o| {
            let o = o.borrow();
            let open = o.as_ref().ok_or_else(|| err("no scene open"))?;
            let r = &open.renderer;
            let buffers = r.debug_cull_buffers();
            let (_, src) = buffers
                .iter()
                .find(|(n, _)| *n == name)
                .ok_or_else(|| err(format!("no cull buffer {name}")))?;
            let staging = r
                .device()
                .create_buffer(&og_render::wgpu::BufferDescriptor {
                    label: Some("cull readback"),
                    size: src.size(),
                    usage: og_render::wgpu::BufferUsages::MAP_READ
                        | og_render::wgpu::BufferUsages::COPY_DST,
                    mapped_at_creation: false,
                });
            let mut encoder = r.device().create_command_encoder(&Default::default());
            encoder.copy_buffer_to_buffer(src, 0, &staging, 0, src.size());
            r.queue().submit(Some(encoder.finish()));
            let done = state.clone();
            staging
                .slice(..)
                .map_async(og_render::wgpu::MapMode::Read, move |res| {
                    done.set(Some(res.is_ok()))
                });
            Ok::<_, JsValue>(staging)
        })?;
        for _ in 0..POLLS {
            match state.get() {
                Some(true) => {
                    let bytes = staging.slice(..).get_mapped_range().map_err(err)?.to_vec();
                    staging.unmap();
                    return Ok(bytes);
                }
                Some(false) => return Err(err("the cull readback did not map")),
                None => tick().await?,
            }
        }
        Err(err(format!(
            "the cull readback did not land in {POLLS} polls"
        )))
    }

    fn color_filter(vision: &str, filter: &str) -> Result<Option<og_render::ColorFilter>, JsValue> {
        let v = og_render::ColorVision::from_name(vision)
            .ok_or_else(|| err(format!("no colour vision {vision}")))?;
        let f = match filter {
            "correct" => og_render::ColorVisionFilter::Correct,
            "simulate" => og_render::ColorVisionFilter::Simulate,
            _ => return Err(err(format!("no colour vision filter {filter}"))),
        };
        Ok(og_render::ColorFilter::new(v, f, 1.0))
    }

    /// Puts the open scene's frame through colour vision `vision` (`none`
    /// takes the filter off) corrected or simulated (`filter`), as
    /// UiDesc.colorVision does.
    #[wasm_bindgen]
    pub fn og_gfx_color_filter(vision: String, filter: String) -> Result<(), JsValue> {
        let f = color_filter(&vision, &filter)?;
        OPEN.with(|o| {
            let mut o = o.borrow_mut();
            let open = o.as_mut().ok_or_else(|| err("no scene open"))?;
            open.built.scene.look.color_filter = f;
            Ok(())
        })
    }

    /// RGBA8 `pixels` through the CPU's colour filter
    /// (`og_render::ColorFilter::apply_srgb8`), alpha kept: what the GPU
    /// pass must draw from them, within rounding.
    #[wasm_bindgen]
    pub fn og_gfx_color_filter_cpu(
        vision: String,
        filter: String,
        mut pixels: Vec<u8>,
    ) -> Result<Vec<u8>, JsValue> {
        if let Some(f) = color_filter(&vision, &filter)? {
            for p in pixels.chunks_exact_mut(4) {
                let o = f.apply_srgb8([p[0], p[1], p[2]]);
                p[..3].copy_from_slice(&o);
            }
        }
        Ok(pixels)
    }

    /// One macrotask (setTimeout 0), so the browser can finish GPU work.
    async fn tick() -> Result<(), JsValue> {
        let set_timeout: js_sys::Function =
            js_sys::Reflect::get(&js_sys::global(), &JsValue::from_str("setTimeout"))?.into();
        let promise = js_sys::Promise::new(&mut |resolve, _| {
            let _ = set_timeout.call2(&JsValue::NULL, &resolve, &JsValue::from(0));
        });
        wasm_bindgen_futures::JsFuture::from(promise)
            .await
            .map(|_| ())
    }

    /// Drops the open scene and its renderer.
    #[wasm_bindgen]
    pub fn og_gfx_close() {
        OPEN.with(|o| o.borrow_mut().take());
    }
}
