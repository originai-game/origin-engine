//! Renders gfx scenes headless, for evidence, timing and reference capture.
//!
//!   og-gfx SCENE...|--all [--out frame.png] [--frames N]
//!   og-gfx --all --capture DIR [--frames N]   frames to DIR/<tier>/<scene>.png, stats to DIR/report.txt
//!   og-gfx SCENE --sequence DIR [--length N] [--step S]  N frames (120) after the settled one, S ticks (1) apart, to DIR/NNNN.png
//!   og-gfx --costs [--frames N]               the feature-cost table (markdown)
//!   og-gfx --costs-of SUBSYSTEM [--frames N]  the effect rows of one subsystem alone (the
//!                                             scene ids' prefix: fx, 2d, sky, water, terrain…)
//!
//! Prints the backend tier, the frame stats, setup, CPU-submit and frame
//! times, and the comparison with the committed reference when one exists.
//! `setup+first` runs from making the renderer to the end of the GPU's
//! work on the first frame, whatever frames the scene settles over after
//! it, with its parts: making the renderer, the first frame's submit (its
//! compiles are waited for there) and the GPU's wait.
//! Frame times run the scene's per-frame update (moving sprites) each frame.
//! `--sequence` records the scene in motion for a clip: from its settled
//! frame, with the same camera and settings, each frame one tick on (the
//! scene's update for the frame after, else `frame.tick` advanced by one),
//! deterministic as the scene is; frame 0000 is the settled frame.
//! `--step S` draws every S-th tick for a time-lapse (each tick between
//! still runs; a frame's history is the drawn frame S ticks before).
//! `OG_GFX_DEBUG_CASCADES=1` draws the cascade debug view instead.
//! `OG_GFX_AO_HALF=1` runs the scene's ambient occlusion at half resolution
//! (`AoResolution::Half`).
//! `OG_GFX_QUALITY=low|medium|high` draws the scene at a graphics preset
//! (`RenderQuality::preset`, what `og.render.applyQuality` writes); unset,
//! the scene's own quality (the default, medium's).
//! `OG_GFX_SIZE=1920x1080` draws the scene at that size (a timing at
//! another resolution; the references are the scene's own size).
//! `OG_GFX_AA=off|taa` draws the scene with that antialiasing instead of
//! its own.
//! `OG_GFX_CULLING=cpu` culls on the CPU, as a device without indirect
//! draws does (`RenderDesc::without_downlevel`); `gpu` (the default) on the
//! GPU where the device can.
//! `OG_GFX_PER_DRAW=1` reads each indirect draw's args from a buffer of its
//! own, as WebKit does (`RenderDesc::indirect_per_draw`).
//! `OG_GFX_COMPACT=1` sets every mesh of the scene to
//! `VertexEncoding::Compact` (16-byte vertices where a plain material draws
//! it; quantised, so the frame is close to the reference, not equal).
//! `OG_GFX_PIPELINE_CACHE=DIR` keeps compiled pipelines in DIR across runs
//! where the backend can (Vulkan; `RenderInfo::pipeline_cache`).
//! `OG_GFX_PASSES=1` adds, with `--frames`, each render-graph pass's GPU
//! milliseconds a frame, largest first, over `--frames` more frames: its
//! time alone on the GPU (`GpuPass::ms`), after the frame's `span=` (its
//! first timestamp to its last), the part of it with two or more passes
//! in flight (`overlapped=`, which no pass is charged) and with none
//! (`idle=`). Where passes overlap (Apple GPUs start an encoder as soon
//! as it is encoded), the passes alone sum to far less than the span.
//! `OG_GFX_SERIAL=1` waits for the GPU after every timed frame and reports
//! the mean wait as `gpu=`: the GPU's time per frame (its work starts at
//! the frame's submit), which a frame time overlapped with the next
//! frame's CPU work hides when the CPU is the slower side (the dev build).
//! An upper bound: the GPU idles between frames and may clock down. With
//! `OG_GFX_PASSES`, the passes' frames also run each pass alone
//! (`Renderer::set_gpu_serial`): each pass's time is then its cost in
//! isolation, and they sum to about the frame's GPU time.
//! `gpu_low=` is the lowest quarter's frame: what is left of the GPU's
//! time with another process drawing on the same GPU.
//! `OG_GFX_MOVE=turn|walk` moves the camera over the timed frames: `turn`
//! sweeps its target 15 degrees either side about its up axis, `walk`
//! carries it 3 m back and forth along its view, each once in 120 frames
//! (what a frame keeps from the last one only while the camera stands
//! still shows here; the capture is the still camera's).
//! `OG_GFX_CLOCK=1` runs the clock over the timed frames as a game's
//! does: each frame one tick on where the scene's update leaves the tick
//! (drifting clouds, the live sky's refresh).
//! `OG_GFX_CLOUDS=off` draws the scene without its og.Clouds (with
//! `OG_GFX_SERIAL`, their cost is the difference).
//! `OG_GFX_COMPILES=1` compiles on one worker, so each pipeline compiles
//! alone, and lists every pipeline the first frame made with its
//! milliseconds, slowest first, then those the frames asked for without
//! waiting (pipelines started ahead of their first draw, lit variants
//! narrowed in the background: pipeline_features.rs; each frame draws with
//! the variant made for its own features, never the full one) and the
//! renderer's drop time. Empty the
//! driver's shader cache first for cold times (NVIDIA:
//! `__GL_SHADER_DISK_CACHE=0`; Mesa: `MESA_SHADER_CACHE_DISABLE=true`).

use og_render::{
    Antialias, Bloom, Exposure, FrameStats, LightDesc, LightKind, RenderTarget, Renderer,
};
use og_tests::harness::{self, compare};
use og_tests::registry::{self, GfxScene};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Instant;

fn main() {
    og_build_id::init();
    og_render::set_pipeline_cache_dir(std::env::var_os("OG_GFX_PIPELINE_CACHE").map(Into::into));
    if compiles() {
        og_render::set_compile_workers(1);
        og_render::log_compiles(true);
    }
    let mut args = std::env::args().skip(1);
    let (mut names, mut out, mut frames, mut capture, mut check_dir, mut costs, mut list_checked) =
        (Vec::new(), None, 0u32, None, None, false, false);
    let mut only: Option<String> = None;
    let (mut sequence, mut length, mut step) = (None::<PathBuf>, 120u32, 1u32);
    while let Some(a) = args.next() {
        match a.as_str() {
            "--all" => names.extend(registry::all()),
            "--list-checked" => list_checked = true,
            "--check" => check_dir = Some(PathBuf::from(args.next().expect("--check DIR"))),
            "--out" => out = Some(args.next().expect("--out PATH")),
            "--capture" => capture = Some(PathBuf::from(args.next().expect("--capture DIR"))),
            "--costs" => costs = true,
            "--sequence" => sequence = Some(PathBuf::from(args.next().expect("--sequence DIR"))),
            "--step" => step = args.next().and_then(|v| v.parse().ok()).expect("--step N"),
            "--length" => {
                length = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .expect("--length N")
            }
            "--costs-of" => {
                costs = true;
                only = Some(args.next().expect("--costs-of SUBSYSTEM"));
            }
            "--frames" => {
                frames = args
                    .next()
                    .and_then(|v| v.parse().ok())
                    .expect("--frames N")
            }
            "-h" | "--help" => {
                println!(
                    "og-gfx SCENE...|--all [--out frame.png] [--frames N] [--capture DIR]\nog-gfx --list-checked\nog-gfx --check DIR SCENE...\nog-gfx SCENE --sequence DIR [--length N] [--step N]\nog-gfx --costs [--frames N]\nscenes: {}",
                    registry::names().join(", ")
                );
                return;
            }
            flag if flag.starts_with('-') => {
                eprintln!("og-gfx: unknown option `{flag}`");
                std::process::exit(2);
            }
            name => names.push(name.to_string()),
        }
    }
    if list_checked {
        for id in registry::checked() {
            println!("{id}");
        }
        return;
    }
    if costs {
        let table = if let Some(only) = only {
            effect_table(frames.max(10), Some(&only))
        } else {
            cost_table(frames.max(100))
        };
        match table {
            Ok(table) => print!("{table}"),
            Err(e) => {
                eprintln!("og-gfx --costs: {e}");
                std::process::exit(1);
            }
        }
        return;
    }
    if names.is_empty() {
        eprintln!(
            "og-gfx: name a scene ({}) or --all",
            registry::names().join(", ")
        );
        std::process::exit(2);
    }
    if let Some(dir) = check_dir {
        let mut failed = false;
        for name in &names {
            match harness::check(name, &dir) {
                Ok(report) => println!("{report}"),
                Err(e) => {
                    eprintln!("og-gfx --check {name}: {e}");
                    failed = true;
                }
            }
        }
        std::process::exit(if failed { 1 } else { 0 });
    }
    if let Some(dir) = sequence {
        let [name] = names.as_slice() else {
            eprintln!("og-gfx --sequence: name one scene");
            std::process::exit(2);
        };
        if let Err(e) = record(name, &dir, length, step) {
            eprintln!("og-gfx {name}: {e}");
            std::process::exit(1);
        }
        return;
    }
    let mut failed = false;
    let mut report = String::new();
    for name in &names {
        match run(
            name,
            out.as_deref().filter(|_| names.len() == 1),
            frames,
            capture.as_deref(),
        ) {
            Ok(line) => {
                println!("{line}");
                report.push_str(&line);
                report.push('\n');
            }
            Err(e) => {
                eprintln!("og-gfx {name}: {e}");
                let _ = writeln!(report, "{name}: ERROR {e}");
                failed = true;
            }
        }
    }
    if let Some(dir) = capture {
        let path = dir.join("report.txt");
        if let Err(e) = std::fs::create_dir_all(&dir).and_then(|_| std::fs::write(&path, report)) {
            eprintln!("og-gfx: {}: {e}", path.display());
            failed = true;
        }
    }
    std::process::exit(if failed { 1 } else { 0 });
}

/// What [`time_frames`] measured.
type Timing = (f64, f64, Option<[f64; 2]>, FrameStats);

/// Renders `frames` frames of a built scene (after its warm-up frames) and
/// returns the mean wall time and CPU-submit time per frame in ms, the
/// mean GPU wait per frame (`OG_GFX_SERIAL`; `None` without) and the last
/// frame's statistics (exact, after the timing).
fn time_frames(
    renderer: &mut Renderer,
    built: &mut GfxScene,
    first_frame: u32,
    frames: u32,
) -> Result<Timing, String> {
    let serial = std::env::var_os("OG_GFX_SERIAL").is_some();
    let clock = std::env::var_os("OG_GFX_CLOCK").is_some();
    let mut tick = built.scene.frame.tick;
    let t = Instant::now();
    let mut cpu = 0.0;
    let mut gpu = Vec::new();
    let mut stats = FrameStats::default();
    let still = built.scene.frame.camera;
    for f in 0..frames {
        if let Some(update) = built.update {
            update(&mut built.scene, first_frame + f);
        }
        if clock && built.scene.frame.tick == tick {
            built.scene.frame.tick += 1;
        }
        tick = built.scene.frame.tick;
        move_camera(&mut built.scene.frame.camera, &still, f)?;
        let c = Instant::now();
        stats = renderer
            .render(&built.scene, &RenderTarget::Offscreen)
            .map_err(|e| e.to_string())?;
        cpu += c.elapsed().as_secs_f64();
        if serial {
            let w = Instant::now();
            renderer.wait_idle().map_err(|e| e.to_string())?;
            gpu.push(w.elapsed().as_secs_f64());
        }
        if std::env::var_os("OG_TMP_FRAMES").is_some() {
            println!(
                "TMPFRAME {f} cpu={:.3} all={:.3} tri={}",
                0.0,
                c.elapsed().as_secs_f64() * 1000.0,
                stats.triangles
            );
        }
    }
    renderer.wait_idle().map_err(|e| e.to_string())?;
    built.scene.frame.camera = still;
    let ms = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
    renderer.finish_stats(&mut stats);
    let per_frame = |s: f64| s * 1000.0 / frames as f64;
    gpu.sort_by(f64::total_cmp);
    let gpu = serial.then(|| [per_frame(gpu.iter().sum()), gpu[gpu.len() / 4] * 1000.0]);
    Ok((ms, per_frame(cpu), gpu, stats))
}

/// Timed frame `f`'s camera under `OG_GFX_MOVE`: `still` turned or walked.
fn move_camera(
    camera: &mut og_render::Camera,
    still: &og_render::Camera,
    f: u32,
) -> Result<(), String> {
    let Ok(motion) = std::env::var("OG_GFX_MOVE") else {
        return Ok(());
    };
    let phase = (f as f32 * std::f32::consts::TAU / 120.0).sin();
    let view = still.target - still.position;
    match motion.as_str() {
        "turn" => {
            let turn = glam::Quat::from_axis_angle(
                still.up.normalize_or(glam::Vec3::Y),
                phase * 15f32.to_radians(),
            );
            camera.target = still.position + turn * view;
        }
        "walk" => {
            let step = view.normalize_or_zero() * 3.0 * phase;
            camera.position = still.position + step;
            camera.target = still.target + step;
        }
        other => return Err(format!("OG_GFX_MOVE={other}: turn or walk")),
    }
    Ok(())
}

/// The GPU milliseconds a frame of each render-graph pass, largest first,
/// over `frames` more frames (`OG_GFX_PASSES`), after the frames' mean
/// span, overlapped and idle time; each pass alone under `OG_GFX_SERIAL`.
/// Empty where the device has no timestamp queries.
fn gpu_passes(
    renderer: &mut Renderer,
    built: &mut GfxScene,
    frames: u32,
) -> Result<String, String> {
    static START: std::sync::OnceLock<Instant> = std::sync::OnceLock::new();
    renderer.set_clock(Some(|| {
        START.get_or_init(Instant::now).elapsed().as_secs_f64() * 1000.0
    }));
    let serial = std::env::var_os("OG_GFX_SERIAL").is_some();
    if serial {
        Renderer::set_gpu_serial(1);
    }
    let first = built.frames.max(1) + frames;
    let still = built.scene.frame.camera;
    for f in 0..frames {
        if let Some(update) = built.update {
            update(&mut built.scene, first + f);
        }
        move_camera(&mut built.scene.frame.camera, &still, f)?;
        renderer
            .render(&built.scene, &RenderTarget::Offscreen)
            .map_err(|e| e.to_string())?;
    }
    built.scene.frame.camera = still;
    let timed = renderer.gpu_timings(true);
    if serial {
        Renderer::set_gpu_serial(0);
    }
    renderer.set_clock(None);
    let mut total = std::collections::BTreeMap::<String, f64>::new();
    for pass in timed.iter().flat_map(|f| &f.passes) {
        if let Some(ms) = pass.ms() {
            *total.entry(pass.name.clone()).or_default() += ms;
        }
    }
    let mut rows: Vec<_> = total.into_iter().collect();
    rows.sort_by(|a, b| b.1.total_cmp(&a.1));
    let mean = |ms: f64| ms / timed.len().max(1) as f64;
    let mut line = String::new();
    for (name, ms) in rows {
        let _ = write!(line, " {name}={:.3}", mean(ms));
    }
    Ok(if line.is_empty() {
        line
    } else {
        format!(
            " passes{}: span={:.3} overlapped={:.3} idle={:.3}{line}",
            if serial { " (serial)" } else { "" },
            mean(timed.iter().map(og_render::GpuFrame::ms).sum()),
            mean(timed.iter().map(og_render::GpuFrame::overlapped_ms).sum()),
            mean(timed.iter().map(|f| f.idle).sum()),
        )
    })
}

fn run(
    name: &str,
    out: Option<&str>,
    frames: u32,
    capture: Option<&Path>,
) -> Result<String, String> {
    let mut built = registry::build(name)?;
    match std::env::var("OG_GFX_CULLING").as_deref() {
        Ok("cpu") => {
            built.desc.without_downlevel = og_render::wgpu::DownlevelFlags::INDIRECT_EXECUTION
        }
        Ok("gpu") | Err(_) => {}
        Ok(other) => return Err(format!("OG_GFX_CULLING={other}: cpu or gpu")),
    }
    if std::env::var_os("OG_GFX_PER_DRAW").is_some() {
        built.desc.indirect_per_draw = true;
    }
    if std::env::var_os("OG_GFX_DEBUG_CASCADES").is_some() {
        built.scene.frame.debug = og_render::DebugView::Cascades;
    }
    if std::env::var_os("OG_GFX_COMPACT").is_some() {
        for i in 0..built.scene.mesh_count() {
            if let Some(mesh) = built.scene.mesh_handle(i) {
                built
                    .scene
                    .set_vertex_encoding(mesh, og_render::VertexEncoding::Compact);
            }
        }
    }
    match std::env::var("OG_GFX_CLOUDS").as_deref() {
        Ok("off") => built.scene.atmosphere.clouds = None,
        Err(_) => {}
        Ok(other) => return Err(format!("OG_GFX_CLOUDS={other}: off")),
    }
    if std::env::var_os("OG_GFX_DEBUG_AO").is_some() {
        built.scene.frame.debug = og_render::DebugView::AmbientOcclusion;
    }
    if std::env::var_os("OG_GFX_AO_HALF").is_some()
        && let Some(ao) = &mut built.scene.look.post.ao
    {
        ao.resolution = og_render::AoResolution::Half;
    }
    match std::env::var("OG_GFX_QUALITY").as_deref() {
        Ok("low") => {
            built.scene.frame.quality =
                og_render::RenderQuality::preset(og_render::QualityPreset::Low)
        }
        Ok("medium") => {
            built.scene.frame.quality =
                og_render::RenderQuality::preset(og_render::QualityPreset::Medium)
        }
        Ok("high") => {
            built.scene.frame.quality =
                og_render::RenderQuality::preset(og_render::QualityPreset::High)
        }
        Err(_) => {}
        Ok(other) => return Err(format!("OG_GFX_QUALITY={other}: low, medium or high")),
    }
    if let Ok(size) = std::env::var("OG_GFX_SIZE") {
        let parsed = size
            .split_once('x')
            .and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
        let Some((w, h)) = parsed else {
            return Err(format!("OG_GFX_SIZE={size}: WIDTHxHEIGHT"));
        };
        (built.desc.width, built.desc.height) = (w, h);
    }
    match std::env::var("OG_GFX_AA").as_deref() {
        Ok("off") => built.desc.antialias = Antialias::Off,
        Ok("taa") => built.desc.antialias = Antialias::Taa,
        Err(_) => {}
        Ok(other) => return Err(format!("OG_GFX_AA={other}: off or taa")),
    }
    let t0 = Instant::now();
    let mut renderer = Renderer::new_blocking(&built.desc).map_err(|e| e.to_string())?;
    renderer.set_render_scale(built.render_scale);
    let made_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let mut stats = FrameStats::default();
    let (mut setup_ms, mut submit_ms, mut first_compiles) = (0.0, 0.0, Vec::new());
    for f in 0..built.frames.max(1) {
        if let Some(update) = built.update {
            update(&mut built.scene, f);
        }
        stats = renderer
            .render(&built.scene, &RenderTarget::Offscreen)
            .map_err(|e| e.to_string())?;
        if f == 0 {
            // The first frame alone, on the GPU's side too: the frames a
            // scene settles over (and the full variants its second frame
            // starts) are not the wait before its first picture.
            submit_ms = t0.elapsed().as_secs_f64() * 1000.0 - made_ms;
            renderer.wait_idle().map_err(|e| e.to_string())?;
            setup_ms = t0.elapsed().as_secs_f64() * 1000.0;
            first_compiles = og_render::take_compile_times();
        }
    }
    renderer.finish_stats(&mut stats);
    renderer.wait_idle().map_err(|e| e.to_string())?;
    // The reference frame is the last of the scene's own frames.
    let image = renderer.read_offscreen().map_err(|e| e.to_string())?;
    let timing = if frames > 0 {
        let first = built.frames.max(1);
        Some(time_frames(&mut renderer, &mut built, first, frames)?)
    } else {
        None
    };
    let passes = match (&timing, std::env::var_os("OG_GFX_PASSES")) {
        (Some(_), Some(_)) => gpu_passes(&mut renderer, &mut built, frames)?,
        _ => String::new(),
    };
    let info = renderer.info();
    let tier = info.backend_tier();
    let mut line = format!(
        "{name}: {}x{} tier={tier} adapter=\"{}\" aa={:?} draws={} batches={} instances={} culled={} triangles={} shadow_passes={} shadow_casters={} lights={} sprites={} glyphs={} sprite_draws={} setup+first={setup_ms:.1}ms (renderer {made_ms:.1}, submit {submit_ms:.1}, gpu {:.1})",
        image.width,
        image.height,
        info.adapter,
        info.antialias,
        stats.draw_calls,
        stats.batches,
        stats.instances,
        stats.culled,
        stats.triangles,
        stats.shadow_passes,
        stats.shadow_casters,
        stats.lights,
        stats.sprites,
        stats.glyphs,
        stats.sprite_draws,
        setup_ms - made_ms - submit_ms
    );
    if info.pipeline_cache {
        line.push_str(" pipeline_cache");
    }
    if stats.gpu_culling {
        let _ = write!(
            line,
            " gpu_culling occluded={} occluder_draws={}",
            stats.occluded, stats.occluder_draws
        );
    }
    if let Some((ms, cpu, gpu, last)) = &timing {
        let _ = write!(line, " frame={ms:.3}ms cpu={cpu:.3}ms");
        if let Some([gpu, low]) = gpu {
            let _ = write!(line, " gpu={gpu:.3}ms gpu_low={low:.3}ms");
        }
        let _ = write!(line, " ({frames} frames)");
        // GPU culling's occlusion uses the frame before's visibility: the
        // last timed frame shows it settled.
        if last.gpu_culling {
            let _ = write!(
                line,
                " last: draws={} triangles={} occluded={} shadow_casters={}",
                last.draw_calls, last.triangles, last.occluded, last.shadow_casters
            );
        }
    }
    line.push_str(&passes);
    let reference = harness::reference_path(&tier, name);
    if reference.exists() {
        let expected = harness::load_png(&reference)?;
        let c = compare::compare(
            &image.pixels,
            &expected.pixels,
            expected.width,
            expected.height,
            &built.tolerance,
        )?;
        let _ = write!(
            line,
            " vs reference: rmse={:.5} max_diff={} outliers={}",
            c.rmse, c.max_channel_diff, c.outliers
        );
    }
    if let Some(dir) = capture {
        harness::save_reference(&dir.join(&tier).join(format!("{name}.png")), &image)?;
    }
    if let Some(path) = out {
        harness::save_png(Path::new(path), &image)?;
        let _ = write!(line, "\n  -> {path}");
    }
    if compiles() {
        // What the frames asked for without waiting (started ahead of a
        // draw, or narrowed in the background: pipeline_features.rs) is
        // compiled here, before the drop, to list its times. The drop
        // then waits for none.
        og_render::settle_pipelines();
        let after = og_render::take_compile_times();
        let t = Instant::now();
        drop(renderer);
        let drop_ms = t.elapsed().as_secs_f64() * 1000.0;
        let _ = write!(line, "\n  drop={drop_ms:.1}ms");
        compile_list(&mut line, "first frame", first_compiles);
        compile_list(&mut line, "after it", after);
    }
    Ok(line)
}

/// Records `length` frames of `name` in motion to `dir` (`--sequence`):
/// the settled frame as 0000, then each frame `step` ticks on (a
/// time-lapse past 1), every tick between run but only the last drawn.
fn record(name: &str, dir: &Path, length: u32, step: u32) -> Result<(), String> {
    let mut built = registry::build(name)?;
    // Temporary: `OG_GFX_SIZE`, `OG_GFX_QUALITY=high` and `OG_GFX_AA`, as a still reads them.
    if let Ok(size) = std::env::var("OG_GFX_SIZE") {
        let (w, h) = size.split_once('x').ok_or("OG_GFX_SIZE")?;
        built.desc.width = w.parse().map_err(|_| "OG_GFX_SIZE")?;
        built.desc.height = h.parse().map_err(|_| "OG_GFX_SIZE")?;
    }
    if std::env::var("OG_GFX_QUALITY").as_deref() == Ok("high") {
        built.scene.frame.quality =
            og_render::RenderQuality::preset(og_render::QualityPreset::High);
    }
    match std::env::var("OG_GFX_AA").as_deref() {
        Ok("off") => built.desc.antialias = Antialias::Off,
        Ok("taa") => built.desc.antialias = Antialias::Taa,
        _ => {}
    }
    let mut renderer = Renderer::new_blocking(&built.desc).map_err(|e| e.to_string())?;
    renderer.set_render_scale(built.render_scale);
    let settled = built.frames.max(1);
    let save = |renderer: &mut Renderer, n: u32| -> Result<(), String> {
        renderer.wait_idle().map_err(|e| e.to_string())?;
        let image = renderer.read_offscreen().map_err(|e| e.to_string())?;
        harness::save_png(&dir.join(format!("{n:04}.png")), &image)
    };
    for f in 0..settled {
        if let Some(update) = built.update {
            update(&mut built.scene, f);
        }
        renderer
            .render(&built.scene, &RenderTarget::Offscreen)
            .map_err(|e| e.to_string())?;
    }
    save(&mut renderer, 0)?;
    let mut f = settled;
    for n in 1..=length {
        for _ in 0..step.max(1) {
            let tick = built.scene.frame.tick;
            if let Some(update) = built.update {
                update(&mut built.scene, f);
            }
            if built.scene.frame.tick == tick {
                built.scene.frame.tick += 1;
            }
            f += 1;
        }
        renderer
            .render(&built.scene, &RenderTarget::Offscreen)
            .map_err(|e| e.to_string())?;
        save(&mut renderer, n)?;
    }
    println!(
        "{name}: {} frames, {} ticks apart -> {}",
        length + 1,
        step.max(1),
        dir.display()
    );
    Ok(())
}

/// Whether `OG_GFX_COMPILES` asks for each pipeline's compile time.
fn compiles() -> bool {
    std::env::var_os("OG_GFX_COMPILES").is_some()
}

/// `times` as lines of `out` under `title`, slowest first.
fn compile_list(out: &mut String, title: &str, mut times: Vec<og_render::CompileTime>) {
    times.sort_by(|a, b| b.ms.total_cmp(&a.ms));
    let total: f64 = times.iter().map(|t| t.ms).sum();
    let _ = write!(
        out,
        "\n  compiles, {title}: {} made, {total:.1}ms",
        times.len()
    );
    for t in times {
        let here = if t.worker { "" } else { " (renderer thread)" };
        let _ = write!(out, "\n  {:>9.1}ms {}{here}", t.ms, t.name);
    }
}

/// A named change to a scene for the cost table, over [`features_off`].
type Variant = (&'static str, fn(&mut GfxScene));

/// The cost table's base: the scene with every feature the defaults turn on
/// (TAA, bloom, auto exposure, ambient occlusion, screen-space reflections
/// and global illumination) off, so each variant adds one.
fn features_off(g: &mut GfxScene) {
    g.desc.antialias = Antialias::Off;
    g.scene.frame.camera.exposure = Exposure::Manual { ev: 0.0 };
    let post = &mut g.scene.look.post;
    post.bloom = None;
    post.ao = None;
    post.ssr = None;
    post.gi = None;
}

/// The defaults [`features_off`] took away, back.
fn defaults_on(g: &mut GfxScene) {
    g.desc.antialias = og_render::RenderDesc::default().antialias;
    g.scene.frame.camera.exposure = Exposure::default();
    let d = og_render::PostEffects::default();
    let post = &mut g.scene.look.post;
    post.bloom = d.bloom;
    post.ao = d.ao;
    post.ssr = d.ssr;
    post.gi = d.gi;
}

/// Four local lights around the camera's target (alternating point and
/// spot), the first two shadowed when `shadowed`.
fn local_lights(g: &mut GfxScene, shadowed: bool) {
    let c = g.scene.frame.camera.target;
    for i in 0..4 {
        let a = i as f32 * std::f32::consts::FRAC_PI_2;
        g.scene.lighting.lights.push(LightDesc {
            kind: if i % 2 == 0 {
                LightKind::Point
            } else {
                LightKind::Spot {
                    direction: glam::Vec3::NEG_Y,
                    angle_degrees: 40.0,
                    penumbra: 0.3,
                }
            },
            position: c + glam::Vec3::new(a.cos() * 4.0, 3.0, a.sin() * 4.0),
            color: glam::Vec3::ONE,
            intensity: 20.0,
            range: 12.0,
            radius: 0.0,
            cast_shadows: shadowed && i < 2,
            mobility: og_render::LightMobility::Movable,
        });
    }
}

const VARIANTS: &[Variant] = &[
    ("features off (CSM on)", |_| {}),
    ("no shadows at all", |g| {
        g.scene.lighting.light.cast_shadows = false
    }),
    ("TAA", |g| g.desc.antialias = Antialias::Taa),
    ("MSAA 4x", |g| g.desc.antialias = Antialias::Msaa4),
    ("bloom", |g| {
        g.scene.look.post.bloom = Some(Bloom::default())
    }),
    ("auto exposure", |g| {
        g.scene.frame.camera.exposure = Exposure::default()
    }),
    ("4 point/spot lights", |g| local_lights(g, false)),
    ("4 lights, 2 shadowed", |g| local_lights(g, true)),
    ("AO (GTAO)", |g| {
        g.scene.look.post.ao = Some(og_render::AmbientOcclusion {
            method: og_render::AoMethod::Gtao,
            ..Default::default()
        })
    }),
    ("AO (SSAO)", |g| {
        g.scene.look.post.ao = Some(og_render::AmbientOcclusion {
            method: og_render::AoMethod::Ssao,
            ..Default::default()
        })
    }),
    ("AO (GTAO, half resolution)", |g| {
        g.scene.look.post.ao = Some(og_render::AmbientOcclusion {
            method: og_render::AoMethod::Gtao,
            resolution: og_render::AoResolution::Half,
            ..Default::default()
        })
    }),
    ("AO (SSAO, half resolution)", |g| {
        g.scene.look.post.ao = Some(og_render::AmbientOcclusion {
            method: og_render::AoMethod::Ssao,
            resolution: og_render::AoResolution::Half,
            ..Default::default()
        })
    }),
    ("outline (scene-wide)", |g| {
        g.scene.look.post.outline = Some(og_render::Outline::default())
    }),
    ("depth of field (low)", |g| {
        g.scene.look.post.depth_of_field = Some(og_render::DepthOfField::default())
    }),
    ("depth of field (high)", |g| {
        g.scene.look.post.depth_of_field = Some(og_render::DepthOfField {
            quality: og_render::DofQuality::High,
            ..Default::default()
        })
    }),
    ("motion blur", |g| {
        g.scene.look.post.motion_blur = Some(og_render::MotionBlur::default())
    }),
    ("grading (LUT, vignette, aberration, grain)", |g| {
        og_tests::stage::grade::grade(&mut g.scene)
    }),
    ("8 decals", |g| {
        let c = g.scene.frame.camera.target;
        for i in 0..8 {
            let p = c + glam::Vec3::new(i as f32 - 4.0, 0.0, (i % 3) as f32 - 1.0);
            g.scene.effects.decals.push(og_render::Decal::on_surface(
                p,
                glam::Vec3::Y,
                glam::Vec2::splat(2.0),
                1.0,
                i as f32,
            ));
        }
    }),
    ("toon + rim on every material", |g| {
        let handles: Vec<_> = g.scene.material_handles().collect();
        for h in handles {
            if let Some(m) = g.scene.standard_material(h).copied() {
                g.scene.set_standard_material(
                    h,
                    og_render::StandardMaterial {
                        toon: 1,
                        rimIntensity: 0.5,
                        ..m
                    },
                );
            }
        }
    }),
    (
        "the defaults (TAA, bloom, auto exposure, AO, SSR, GI), 4 lights / 2 shadowed",
        |g| {
            defaults_on(g);
            local_lights(g, true);
        },
    ),
];

/// The best frame time of five runs of `frames` frames, after 30 warm-up
/// frames: on a machine shared with other GPU and CPU work the minimum is the
/// steadiest estimate of the uncontended cost.
fn best_ms(built: &mut GfxScene, frames: u32) -> Result<(f64, FrameStats), String> {
    let mut renderer = Renderer::new_blocking(&built.desc).map_err(|e| e.to_string())?;
    renderer.set_render_scale(built.render_scale);
    let mut stats = FrameStats::default();
    for f in 0..30 {
        if let Some(update) = built.update {
            update(&mut built.scene, f);
        }
        stats = renderer
            .render(&built.scene, &RenderTarget::Offscreen)
            .map_err(|e| e.to_string())?;
    }
    let mut best = f64::MAX;
    for r in 0..5 {
        best = best.min(time_frames(&mut renderer, built, 30 + r * frames, frames)?.0);
    }
    Ok((best, stats))
}

/// The effect scenes, each against itself with the effect removed (`only`:
/// the rows of one subsystem, the scene ids' prefix, with their own header).
fn effect_table(frames: u32, only: Option<&str>) -> Result<String, String> {
    let mut table = String::new();
    if let Some(subsystem) = only {
        let probe = Renderer::new_blocking(&registry::default_desc()).map_err(|e| e.to_string())?;
        let _ = writeln!(
            table,
            "{subsystem} effect costs on {} ({}), 1280x720, best of 5 runs of {frames} frames (`og-gfx --costs-of {subsystem}`).\n",
            probe.info().adapter,
            probe.info().backend_tier(),
        );
    } else {
        let _ = writeln!(
            table,
            "\nEffect scenes (each against itself with the effect removed):\n"
        );
    }
    let _ = writeln!(table, "| Scene | ms | without the effect | Δ | draws |");
    let _ = writeln!(table, "|---|---|---|---|---|");
    type Strip = fn(&mut GfxScene);
    let effect_rows: &[(&str, &str, Strip)] = &[
        ("fx-particles", "particles (GPU)", |g| {
            g.scene.effects.particles.clear()
        }),
        ("fx-particles@cpu", "particles (CPU path)", |g| {
            g.scene.effects.particles.clear()
        }),
        ("2d-lights", "2D lights + soft shadows", |g| {
            g.scene.sprite.lighting_2d = None;
        }),
        ("2d-lights", "2D glow buffer", |g| {
            g.scene.look.post.glow = None
        }),
        (
            "fx-shrine",
            "trails, ribbons, beams (effect and plain)",
            |g| {
                g.scene.effects.trails.clear();
                g.scene.effects.ribbons.clear();
                g.scene.effects.beams.clear();
            },
        ),
        ("fx-decals", "decals", |g| g.scene.effects.decals.clear()),
        ("stylise-toon", "outlines (prepass + pass)", |g| {
            g.scene.look.post.outline = None;
            let handles: Vec<_> = g.scene.material_handles().collect();
            for h in handles {
                if let Some(m) = g.scene.standard_material(h).copied() {
                    g.scene.set_standard_material(
                        h,
                        og_render::StandardMaterial {
                            outlineWidth: 0.0,
                            ..m
                        },
                    );
                }
            }
        }),
        ("characters-fx", "skinned instances (vs none)", |g| {
            g.scene.objects.skinned_instances.clear()
        }),
        ("sky-gradient-fog", "fog (distance and height)", |g| {
            g.scene.atmosphere.fog = None
        }),
        (
            "sky-gradient-fog@dusk",
            "sky look drawn per pixel (vs the cubemap)",
            |g| g.scene.lighting.environment.background = og_render::Background::Sky,
        ),
        (
            "water-heights",
            "height-field water (refraction, foam, SSR)",
            |g| g.scene.world.water.clear(),
        ),
        ("2d-water", "2D water line", |g| {
            g.scene.sprite.water_2d.clear()
        }),
        (
            "2d-fluid",
            "2D fluids as metaballs (ten fluids in three fields, two groups)",
            |g| g.scene.sprite.metaballs.clear(),
        ),
        (
            "materials-hooks",
            "material shader hooks (dissolves, grass, full mode, skinned ripple)",
            |g| {
                let handles: Vec<_> = g.scene.material_handles().collect();
                for h in handles {
                    g.scene.set_material_shader(h, None);
                }
            },
        ),
        ("weather-rain", "rain (particles, fog)", |g| {
            g.scene.effects.particles.clear();
            g.scene.atmosphere.fog = None;
        }),
        ("terrain-grass", "terrain from 1.8 m (2 km clipmap)", |g| {
            g.scene.world.terrains.clear()
        }),
        ("terrain-mid", "terrain from 150 m", |g| {
            g.scene.world.terrains.clear()
        }),
        ("terrain-far", "terrain from 700 m up", |g| {
            g.scene.world.terrains.clear()
        }),
        (
            "terrain-mid",
            "terrain casting shadows (its shadow passes)",
            |g| {
                for t in &mut g.scene.world.terrains {
                    t.cast_shadows = false;
                }
            },
        ),
        (
            "water-lake@planar",
            "planar reflection (vs the screen's)",
            |g| {
                for w in &mut g.scene.world.water {
                    w.reflection = og_render::WaterReflection::Auto;
                }
            },
        ),
        ("water-underwater", "caustics on the bed", |g| {
            for w in &mut g.scene.world.water {
                w.caustics = 0.0;
            }
        }),
        (
            "water-underwater",
            "underwater view (fog, the surface from below; vs no water)",
            |g| g.scene.world.water.clear(),
        ),
        ("terrain-grass", "grass scatter (tufts, shadowed)", |g| {
            g.scene.world.scatters.clear()
        }),
        ("water-fluid-3d", "3D fluid surface (screen space)", |g| {
            g.scene.world.fluids_3d.clear()
        }),
        (
            "gi-probes",
            "the irradiance field (3 cascades traced and gathered)",
            |g| g.scene.look.post.gi = None,
        ),
        ("gi-light-volume", "a live irradiance region", |g| {
            g.scene.lighting.live_regions.clear()
        }),
        ("gi-ssgi", "screen-space GI over the field", |g| {
            g.scene.frame.quality.ssgi = false
        }),
    ];
    for (scene, label, strip) in effect_rows {
        if only.is_some_and(|subsystem| !scene.starts_with(&format!("{subsystem}-"))) {
            continue;
        }
        let mut with = registry::build(scene)?;
        let (ms, stats) = best_ms(&mut with, frames)?;
        let mut without = registry::build(scene)?;
        strip(&mut without);
        let (ms0, _) = best_ms(&mut without, frames)?;
        let _ = writeln!(
            table,
            "| `{scene}`: {label} | {ms:.3} | {ms0:.3} | {:+.3} | {} |",
            ms - ms0,
            stats.draw_calls
        );
    }
    Ok(table)
}

fn cost_table(frames: u32) -> Result<String, String> {
    let mut table = String::new();
    let probe = Renderer::new_blocking(&registry::default_desc()).map_err(|e| e.to_string())?;
    let _ = writeln!(
        table,
        "Feature costs on {} ({}), 1280x720, best of 2 sweeps x 5 runs of {frames} frames (`og-gfx --costs`).\n",
        probe.info().adapter,
        probe.info().backend_tier()
    );
    drop(probe);
    // Bring the GPU to its working clock before the first measurement.
    let mut warm = registry::build("spheres-20k")?;
    let t = Instant::now();
    while t.elapsed().as_secs_f64() < 1.0 {
        best_ms(&mut warm, 20)?;
    }
    let _ = writeln!(
        table,
        "| Variant | gltf-reference ms | Δ | draws | spheres-20k ms | Δ | draws |"
    );
    let _ = writeln!(table, "|---|---|---|---|---|---|---|");
    // Two sweeps over every cell, keeping each cell's best: slow drift from
    // other work on the machine hits both sweeps differently.
    let scenes_timed = ["gltf-reference", "spheres-20k"];
    let mut cells = vec![[(f64::MAX, 0u32); 2]; VARIANTS.len()];
    for _sweep in 0..2 {
        for (i, (_, apply)) in VARIANTS.iter().enumerate() {
            for (k, scene) in scenes_timed.iter().enumerate() {
                let mut built = registry::build(scene)?;
                features_off(&mut built);
                apply(&mut built);
                let (ms, stats) = best_ms(&mut built, frames)?;
                cells[i][k] = (cells[i][k].0.min(ms), stats.draw_calls);
            }
        }
    }
    for (i, (label, _)) in VARIANTS.iter().enumerate() {
        let mut row = format!("| {label} |");
        for (k, &(ms, draws)) in cells[i].iter().enumerate() {
            let delta = if i == 0 {
                String::new()
            } else {
                format!("{:+.3}", ms - cells[0][k].0)
            };
            let _ = write!(row, " {ms:.3} | {delta} | {draws} |");
        }
        let _ = writeln!(table, "{row}");
    }
    let mut sprites = registry::build("sprites-20k")?;
    let (ms, stats) = best_ms(&mut sprites, frames)?;
    let _ = writeln!(
        table,
        "\n`sprites-20k` (20,000 sprites moved and resubmitted every frame, orthographic): {ms:.3} ms per frame, {} draws ({} sprite draws).",
        stats.draw_calls, stats.sprite_draws
    );
    table.push_str(&effect_table(frames, None)?);
    let mut text = registry::build("2d-text")?;
    let (ms, stats) = best_ms(&mut text, frames)?;
    let _ = writeln!(
        table,
        "`2d-text` ({} glyphs): {ms:.3} ms per frame, {} draws.",
        stats.glyphs, stats.draw_calls
    );
    Ok(table)
}
