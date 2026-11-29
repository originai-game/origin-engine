//! og-tests' gfx scenes in a browser (docs/ci.md §Browser reference tiers).
//!
//! One scene at a time: [`og_gfx_open`] builds it and a renderer on WebGPU,
//! [`og_gfx_render`] draws frames to the renderer's offscreen target exactly
//! as `og_tests::gfx::render_built` does natively (the scene's update before
//! each), and [`og_gfx_capture`] reads the last one back as RGBA8.
//! [`og_gfx_cpu_culling`] makes the scenes opened after it cull on the CPU
//! (as a device without indirect draws, `OG_GFX_CULLING=cpu` natively). The
//! comparison and the timing are the runner's
//! (`packages/engine/tests/web/reference-gfx.ts`).

#[cfg(target_arch = "wasm32")]
mod web {
    use og_render::{Backend, RenderTarget, Renderer};
    use og_tests::scenes::{self, GfxScene};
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

    fn err(e: impl std::fmt::Display) -> JsValue {
        JsValue::from_str(&e.to_string())
    }

    /// Every scene og-tests knows, in its order.
    #[wasm_bindgen]
    pub fn og_gfx_scenes() -> Vec<String> {
        scenes::SCENES.iter().map(|s| s.to_string()).collect()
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

    /// Every visible scattered cube must reach the rendered image, not
    /// just the cull's counters. A browser scan once counted correctly but
    /// wrote copies at corrupt offsets, leaving holes in the drawn grass.
    #[wasm_bindgen]
    pub async fn og_gfx_check_scatter() -> Result<u32, JsValue> {
        use og_render::{
            Antialias, Background, Camera, Exposure, Material, Projection, RenderDesc, RenderScene,
            Terrain, TerrainData, TerrainScatter, Tonemap, shapes,
        };
        let mut scene = RenderScene::new();
        let data = TerrainData::flat([32.0; 2].into(), 33, 33);
        let ground = scene.add_terrain(data.clone());
        scene.world.terrains.push(Terrain {
            cast_shadows: false,
            ..Terrain::new(ground)
        });
        let cube = scene.add_mesh(shapes::cuboid([1.0; 3].into()));
        let red = scene.add_material(Material {
            base_color: [0.0, 0.0, 0.0, 1.0],
            emissive: [8.0, 0.0, 0.0],
            ..Default::default()
        });
        let scatter = TerrainScatter {
            density: 0.3,
            distance: 100.0,
            fade: 0.0,
            scale: [0.75; 2],
            seed: 5,
            gpu: false,
            ..Default::default()
        };
        scene.world.scatters.push(og_render::ScatterDraw {
            id: 0,
            terrain: 0,
            mesh: cube,
            material: red,
            scatter,
            cast_shadows: false,
            impostor: None,
            impostor_distance: 0.0,
            with: None,
            lods: [None; 2],
            lod_materials: [None; 2],
            instances: None,
        });
        scene.frame.camera = Camera {
            position: [0.0, 60.0, 0.0].into(),
            target: [0.0; 3].into(),
            up: [0.0, 0.0, -1.0].into(),
            projection: Projection::Orthographic { height: 40.0 },
            exposure: Exposure::linear(1.0),
            ..Default::default()
        };
        scene.lighting.environment.background = Background::Color([0.0; 3].into());
        scene.lighting.light.cast_shadows = false;
        scene.look.post.tonemap = Tonemap::None;
        scene.atmosphere.fog = None;
        let expected =
            scene.world.terrains[0].scatter(&data, &scatter, scene.frame.camera.position);
        let mut renderer = Renderer::new(&RenderDesc {
            width: 256,
            height: 256,
            backend: Backend::WebGpu,
            antialias: Antialias::Off,
            ..scenes::base_desc()
        })
        .await
        .map_err(err)?;
        renderer
            .device()
            .on_uncaptured_error(std::sync::Arc::new(|e: og_render::wgpu::Error| {
                web_sys::console::error_1(&e.to_string().into())
            }));
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .map_err(err)?;
        tick().await?;
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .map_err(err)?;
        // Background pipelines are released after the second frame.
        // Wait for compilation, not for an image assertion to pass.
        for _ in 0..10_000 {
            let pipelines = og_render::pipeline_stats();
            if pipelines.requested == pipelines.settled {
                break;
            }
            tick().await?;
        }
        let pipelines = og_render::pipeline_stats();
        if pipelines.requested != pipelines.settled {
            return Err(err("scatter pipelines did not finish compiling"));
        }
        renderer
            .render(&scene, &RenderTarget::Offscreen)
            .map_err(err)?;
        let mut request = renderer.begin_capture().map_err(err)?;
        for _ in 0..10_000 {
            if let Some(image) = request.try_finish(&renderer).map_err(err)? {
                let missing = expected
                    .iter()
                    .filter(|(_, transform)| {
                        let p = transform.w_axis;
                        let x = (128.0 + p.x * 256.0 / 40.0).floor() as usize;
                        let y = (128.0 + p.z * 256.0 / 40.0).floor() as usize;
                        let pixel = &image.pixels[(y * 256 + x) * 4..][..4];
                        pixel[0] < 200 || u16::from(pixel[0]) < 2 * u16::from(pixel[1])
                    })
                    .count();
                if missing != 0 || expected.len() < 128 {
                    return Err(err(format!(
                        "scatter lost {missing} of {} visible copies",
                        expected.len()
                    )));
                }
                return Ok(expected.len() as u32);
            }
            tick().await?;
        }
        Err(err("scatter capture did not land in 10000 polls"))
    }

    /// Foreground geometry must not borrow background history under
    /// camera or object motion. Integer/fractional pans exercise thin
    /// bars; a rotating sphere also changes the previous surface depth.
    #[wasm_bindgen]
    pub async fn og_gfx_check_taau_motion() -> Result<u32, JsValue> {
        use og_render::{
            AmbientOcclusion, Antialias, Background, Camera, Exposure, Material, Projection,
            RenderDesc, RenderScene, Tonemap, Upscaler, shapes,
        };
        let mut checked = 0;
        for (name, scale, pan, prepass, uncover_pixels, corners) in [
            ("stationary half", 0.5, 0.0, false, 0, false),
            ("moving full", 1.0, 1.0, false, 0, false),
            ("moving half", 0.5, 1.0, false, 0, false),
            ("moving half with prepass", 0.5, 1.0, true, 0, false),
            ("uncovered half with prepass", 0.5, 0.0, true, 16, false),
            (
                "uncovered edge half with prepass",
                0.5,
                0.0,
                true,
                14,
                false,
            ),
            (
                "uncovered corner half with prepass",
                0.5,
                0.0,
                true,
                14,
                true,
            ),
            ("fractional pan half with prepass", 0.5, 0.5, true, 0, false),
            (
                "fractional uncover half with prepass",
                0.5,
                0.25,
                true,
                14,
                false,
            ),
            ("moving sphere half with prepass", 0.5, 0.0, true, 0, false),
        ] {
            let uncover = uncover_pixels > 0;
            let sphere = name == "moving sphere half with prepass";
            let mut scene = RenderScene::new();
            scene.frame.quality.upscaler = Upscaler::Taau;
            // At z=0, one world step of 6/64 projects to exactly one
            // output pixel; the plane's width projects to two.
            scene.frame.camera = Camera {
                position: [0.0, 0.0, 6.0].into(),
                target: [0.0; 3].into(),
                projection: Projection::Perspective {
                    fov_y_degrees: 90.0,
                },
                exposure: Exposure::linear(1.0),
                ..Default::default()
            };
            scene.lighting.environment.background = Background::Color([1.0; 3].into());
            scene.lighting.light.cast_shadows = false;
            if sphere {
                // Isolate background leakage from the sphere's specular light.
                scene.lighting.light.intensity = 0.0;
                scene.lighting.environment.intensity = 0.0;
                scene.lighting.hemisphere.2 = 0.0;
            }
            scene.look.post.tonemap = Tonemap::None;
            // AO requests the real depth/velocity prepass. The emissive
            // bars do not take ambient lighting or its occlusion.
            scene.look.post.ao = prepass.then(AmbientOcclusion::default);
            scene.atmosphere.fog = None;
            let mesh = scene.add_mesh(if sphere {
                shapes::sphere(64, 32)
            } else {
                shapes::plane_xy(0.1875, if corners { 0.1875 } else { 4.0 })
            });
            let red = scene.add_material(Material {
                base_color: [0.0, 0.0, 0.0, 1.0],
                emissive: [1.0, 0.0, 0.0],
                ..Default::default()
            });
            let centers: Vec<i32> = if sphere {
                vec![128]
            } else if uncover {
                (0..64).map(|i| 3 + 4 * i).collect()
            } else {
                vec![48, 80, 112, 144, 176, 208]
            };
            for &x in &centers {
                scene.add_instance(mesh, red, Default::default());
                let instance = scene.objects.instances.last_mut().unwrap();
                instance.transform.w_axis.x = (x as f32 - 128.0) * 0.09375;
                if corners {
                    // A two-pixel square covers y=64..66. At its corner
                    // the bilinear footprint can be mostly white even
                    // though the current sample and output pixel are red.
                    instance.transform.w_axis.y = -0.09375;
                }
            }
            if uncover {
                // The grey occluder covers x=64..128 at z=1. Moving it
                // fourteen or sixteen output pixels exposes white gaps
                // among the red bars. Grey lies inside their colour box, so
                // colour clipping alone cannot reject the old occluder.
                let cover = scene.add_mesh(shapes::plane_xy(5.0, 4.0));
                let grey = scene.add_material(Material {
                    base_color: [0.0, 0.0, 0.0, 1.0],
                    emissive: [0.25; 3],
                    ..Default::default()
                });
                scene.add_instance(cover, grey, Default::default());
                let cover = scene.objects.instances.last_mut().unwrap();
                cover.transform.w_axis.x = -2.5;
                cover.transform.w_axis.z = 1.0;
                if pan > 0.0 {
                    // Put the old edge at x=62. Its depth footprint
                    // spans the cover and background, so whole-footprint
                    // rejection deliberately leaves the per-tap test.
                    cover.transform.w_axis.x -= 2.0 * (5.0 / 64.0);
                }
            }
            let mut renderer = Renderer::new(&RenderDesc {
                width: 256,
                height: 128,
                backend: Backend::WebGpu,
                antialias: Antialias::Taa,
                ..scenes::base_desc()
            })
            .await
            .map_err(err)?;
            GPU_ERRORS.with(|errors| errors.borrow_mut().clear());
            renderer.device().on_uncaptured_error(std::sync::Arc::new(
                |e: og_render::wgpu::Error| {
                    GPU_ERRORS.with(|errors| errors.borrow_mut().push(e.to_string()));
                },
            ));
            renderer.set_render_scale(scale);
            // Release and settle background compilation, not an image
            // assertion: each case below has a fixed number of renders.
            for _ in 0..2 {
                renderer
                    .render(&scene, &RenderTarget::Offscreen)
                    .map_err(err)?;
                tick().await?;
            }
            for _ in 0..10_000 {
                let pipelines = og_render::pipeline_stats();
                if pipelines.requested == pipelines.settled {
                    break;
                }
                tick().await?;
            }
            let pipelines = og_render::pipeline_stats();
            if pipelines.requested != pipelines.settled {
                return Err(err(format!(
                    "TAAU {name}: pipelines did not finish compiling"
                )));
            }
            renderer.reset_history();
            for frame in 0_u32..88 {
                let step = if uncover && pan > 0.0 {
                    u32::from(frame == 87)
                } else {
                    frame.saturating_sub(64)
                };
                let x = step as f32 * 0.09375 * pan;
                scene.frame.camera.position.x = x;
                scene.frame.camera.target.x = x;
                if uncover || sphere {
                    scene.objects.previous_transforms = scene
                        .objects
                        .instances
                        .iter()
                        .map(|i| i.transform)
                        .collect();
                    if sphere {
                        let (s, c) = (-0.12 * step as f32).sin_cos();
                        let transform = &mut scene.objects.instances[0].transform;
                        transform.x_axis = [8.0 * c, 0.0, -8.0 * s, 0.0].into();
                        transform.y_axis = [0.0, 8.0, 0.0, 0.0].into();
                        transform.z_axis = [8.0 * s, 0.0, 8.0 * c, 0.0].into();
                        transform.w_axis = [step as f32 * 0.08, 0.0, 0.0, 1.0].into();
                    } else if frame == 87 {
                        scene
                            .objects
                            .instances
                            .last_mut()
                            .unwrap()
                            .transform
                            .w_axis
                            .x += uncover_pixels as f32 * (5.0 / 64.0);
                    }
                }
                renderer
                    .render(&scene, &RenderTarget::Offscreen)
                    .map_err(err)?;
            }
            let mut request = renderer.begin_capture().map_err(err)?;
            let mut image = None;
            for _ in 0..10_000 {
                image = request.try_finish(&renderer).map_err(err)?;
                if image.is_some() {
                    break;
                }
                tick().await?;
            }
            let image = image
                .ok_or_else(|| err(format!("TAAU {name}: capture did not land in 10000 polls")))?;
            let errors = GPU_ERRORS.with(|errors| std::mem::take(&mut *errors.borrow_mut()));
            if !errors.is_empty() {
                return Err(err(format!("TAAU {name}: {}", errors.join("\n"))));
            }
            if sphere {
                // A radius-four sphere at x=23*.08, z=0, viewed from z=6.
                // The tangent rays bound its silhouette independently of
                // the renderer. These pixels are wholly inside it, not
                // half-covered edge pixels: at most 1/4 white (sRGB 137)
                // is a generous allowance for the red surface's resolve.
                let cx = 23.0_f32 * 0.08;
                let root = 4.0 * (cx * cx + 20.0).sqrt();
                for side in [-1.0, 1.0] {
                    let edge = 128.0 + 64.0 * (6.0 * cx + side * root) / 20.0;
                    let x = if side < 0.0 {
                        edge.ceil() + 1.0
                    } else {
                        edge.floor() - 2.0
                    } as usize;
                    let pixel = &image.pixels[(64 * 256 + x) * 4..][..4];
                    if !(pixel[0] > 188 && pixel[1] < 137 && pixel[2] < 137) {
                        return Err(err(format!(
                            "TAAU {name}: fully covered sphere mixed background at ({x},64): {pixel:?}"
                        )));
                    }
                    checked += 1;
                }
                continue;
            }
            if uncover {
                if pan > 0.0 {
                    // The last-frame quarter-pixel pan puts this bar at
                    // x=62.75, fully covering pixel 62. The moving cover
                    // is now fourteen pixels away; its old history tap
                    // must not dilute the uncovered red foreground.
                    let pixel = &image.pixels[(64 * 256 + 62) * 4..][..4];
                    if !(pixel[0] > 188 && pixel[1] < 188 && pixel[2] < 188) {
                        return Err(err(format!(
                            "TAAU {name}: uncovered foreground retained the occluder at (62,64): {pixel:?}"
                        )));
                    }
                    checked += 1;
                    continue;
                }
                if corners {
                    let pixel = &image.pixels[(64 * 256 + 74) * 4..][..4];
                    if !(pixel[0] > 188 && pixel[1] < 188 && pixel[2] < 188) {
                        return Err(err(format!(
                            "TAAU {name}: uncovered foreground mixed with another surface at (74,64): {pixel:?}"
                        )));
                    }
                    checked += 1;
                }
                // A fourteen-pixel shift is not a multiple of the bar
                // spacing: borrowing the cover's motion lands a white
                // gap on a red bar in the old frame, exposing the error.
                for x in [68, 72, 76, 77] {
                    let pixel = &image.pixels[(64 * 256 + x) * 4..][..4];
                    if !pixel[..3].iter().all(|c| *c > 188) {
                        return Err(err(format!(
                            "TAAU {name}: uncovered background took unrelated history at ({x},64): {pixel:?}"
                        )));
                    }
                    checked += 1;
                }
                continue;
            }
            for center in centers {
                for dx in [-1, 0, 8] {
                    let at = center as f32 - 23.0 * pan;
                    let x = (at.floor() as i32 + dx) as usize;
                    // Only a fully covered pixel has an unambiguous red
                    // result. A fractional pan leaves one such pixel in
                    // each two-pixel bar; integer pans leave two.
                    if dx != 8 && ((x as f32) < at - 1.0 || x as f32 + 1.0 > at + 1.0) {
                        continue;
                    }
                    let pixel = &image.pixels[(64 * 256 + x) * 4..][..4];
                    // 188 is half linear light encoded as sRGB. Inside a
                    // bar, its colour must be nearer red than white or
                    // black; between bars, nearer white than red.
                    let foreground = pixel[0] > 188 && pixel[1] < 188 && pixel[2] < 188;
                    let background = pixel[..3].iter().all(|c| *c > 188);
                    if if dx == 8 { !background } else { !foreground } {
                        return Err(err(format!(
                            "TAAU {name}: {} at ({x},64): {pixel:?}",
                            if dx == 8 {
                                "foreground trailed into sky"
                            } else {
                                "bar took background history"
                            }
                        )));
                    }
                    checked += 1;
                }
            }
        }
        Ok(checked)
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
    /// antialiasing, whether the scene has a reference on this tier, the
    /// frames it renders before its capture and its tolerance.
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
        let mut built = scenes::build(&scene).map_err(err)?;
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
        // `tolerance` against this tier's own reference, `cross` against
        // another tier's (og_tests::compare::tolerance_for, which a software
        // adapter never gets).
        let t = &built.tolerance;
        let c = built.tolerance.widened(built.cross_tolerance);
        let json = format!(
            "{{\"tier\":{:?},\"adapter\":{:?},\"software\":{},\"antialias\":\"{:?}\",\"frames\":{},\"width\":{},\"height\":{},\"tolerance\":{{\"channel\":{},\"outliers\":{},\"rmse\":{},\"bias\":{}}},\"cross\":{{\"channel\":{},\"outliers\":{},\"rmse\":{},\"bias\":{}}}}}",
            info.backend_tier(),
            info.adapter,
            info.software(),
            info.antialias,
            built.frames.max(1),
            built.desc.width,
            built.desc.height,
            t.channel,
            t.max_outlier_fraction,
            t.rmse,
            t.max_bias,
            c.channel,
            c.max_outlier_fraction,
            c.rmse,
            c.max_bias,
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
        for _ in 0..10_000 {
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
        Err(err("capture: the copy did not land in 10000 polls"))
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
        for _ in 0..10_000 {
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
        Err(err("the cull readback did not land in 10000 polls"))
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
    /// UiDesc.colorVision does (docs/ui.md §3.2).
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
