use super::*;
use crate::author::perf;
use og_api::wire::{
    EngineA11yNode, EngineA11yUpdate, EngineAdvanceAnswer, EngineCommandOutput, EngineCursorImage,
    EngineFrameAnswer, EngineLogLine, EngineTextTarget,
};

// ── the tick ────────────────────────────────────────────────────────────────

/// At a tick boundary: pending bundles, a scene waiting for its bundle,
/// GameDesc.start. `Err` once GameDesc.start has thrown, at this boundary
/// or an earlier one: no tick runs on the half-built world.
pub(crate) fn tick_boundary(eng: &Engine) -> Result<(), String> {
    let start = trace::start();
    crate::world::assets::resolve_releases(eng);
    crate::world::assets::numbers::sweep(eng);
    let tick = eng.world_ref().map(|w| w.time().tick).unwrap_or(0);
    eng.assets.borrow_mut().poll(tick);
    crate::world::uncooked::poll(eng, tick);
    crate::world::data::poll(eng, tick);
    crate::world::scenes::before_boundary(eng);
    super::stream::update(eng);
    super::assets::retranscode(eng);
    super::stream::sound_chunks(eng);
    super::stream::resolve(eng);
    crate::present::feel::apply_pending_tween_grants(eng)?;
    schedule_queued(eng)?;
    if eng.state.borrow().boot_scene.is_some() {
        boot_scene(eng);
    }
    if let Some(e) = &eng.state.borrow().start_failed {
        return Err(e.clone());
    }
    let result = run_start(eng);
    trace::preparation("tick boundary", start);
    result
}

/// The scripts systems scheduled during the last tick (og.commands.schedule
/// inside a system), handed to the probe from this tick.
fn schedule_queued(eng: &Engine) -> Result<(), String> {
    let scripts = std::mem::take(&mut eng.state.borrow_mut().queued_scripts);
    for script in scripts {
        let report = rprobe::with_probe(eng, false, |p, w| p.schedule(w, &script))?
            .map_err(|e| e.to_string())?;
        let mut st = eng.state.borrow_mut();
        for text in report.warnings {
            st.log
                .push(json!({ "tick": og_ecs::last_tick(), "warning": true, "text": text }));
        }
    }
    Ok(())
}

/// Whether GameDesc.start is still waiting for what it needs (the boot
/// scene, the locale's font faces; run_start): no tick runs before it.
fn start_waiting(eng: &Engine) -> bool {
    eng.state.borrow().start.is_some()
}

/// The wall time since `t0` the ticks took, less the probe's screenshots
/// taken on the way (a 1280x720 PNG is a fifth of a second in a dev build:
/// a step time that counted it read as a stall on every screenshot tick).
fn step_ms(eng: &Engine, t0: f64) -> f64 {
    (rprobe::now_ms() - t0 - eng.render.borrow_detached().capture_ms).max(0.0)
}

/// Up to `steps` ticks through the probe (due command steps run on the
/// way). `Err` names the tick and the failing system.
pub(crate) fn advance_probe(eng: &Engine, steps: u64) -> Result<u64, String> {
    og_lanes::with_context(&eng.lane_ctx, || {
        og_lanes::with_enabled(eng.lanes.get(), || advance_here(eng, steps))
    })
}

fn advance_here(eng: &Engine, steps: u64) -> Result<u64, String> {
    if eng.stepping.get() {
        return Err("advance was called from inside a system".into());
    }
    eng.render.borrow_mut_detached().capture_ms = 0.0;
    let t0 = rprobe::now_ms();
    let mut left = steps;
    let tick = loop {
        // A batch has exactly the boundaries of repeated single advances:
        // host answers and pending assets must reach the next fixed tick.
        pump_platform(eng, false)?;
        tick_boundary(eng)?;
        if start_waiting(eng) {
            break eng.world_ref()?.time().tick;
        }
        let chunk = left.min(1);
        let stepped = rprobe::with_probe(eng, false, |p, w| p.advance(w, chunk));
        super::modules::end_of_ticks();
        super::stream::sound_chunks(eng);
        pump_platform(eng, false)?;
        let tick = stepped?.map_err(err)?;
        left -= chunk;
        if left == 0 || eng.probe.borrow().quit_requested() {
            break tick;
        }
    };
    if steps > 0 {
        eng.state.borrow_mut().step_ms = step_ms(eng, t0) / steps as f64;
    }
    publish_pending_mask(eng);
    Ok(tick)
}

/// `og_engine_advance`.
pub fn advance(id: u32, steps: u32) -> EngineAdvanceAnswer {
    let eng = match engine(id) {
        Ok(e) => e,
        Err(e) => {
            return EngineAdvanceAnswer {
                reason: Some(e),
                ..Default::default()
            };
        }
    };
    match advance_probe(&eng, u64::from(steps)) {
        Ok(tick) => EngineAdvanceAnswer {
            ok: true,
            value: Some(tick as f64),
            ready: !start_waiting(&eng),
            reason: None,
        },
        Err(e) => EngineAdvanceAnswer {
            reason: Some(e),
            ..Default::default()
        },
    }
}

/// `og_engine_frame`: a harness's frame, whose interval in the
/// performance record is the engine's clock between frames (a harness's
/// `elapsed_ms` is its own clock, one tick in a scripted run).
pub fn frame(id: u32, elapsed_ms: f64) -> EngineFrameAnswer {
    frame_value(id, elapsed_ms, None)
}

fn refused(reason: impl Into<String>) -> EngineFrameAnswer {
    EngineFrameAnswer {
        reason: Some(reason.into()),
        ..Default::default()
    }
}

/// One frame handed `elapsed_ms`, answered as `og_engine_frame` is.
/// `interval_ms` is the presenting host's interval since its last drawn
/// frame (`og_present_frame`), which the performance record takes; `None`
/// for a harness's frame.
pub(crate) fn frame_value(id: u32, elapsed_ms: f64, interval_ms: Option<f64>) -> EngineFrameAnswer {
    let eng = match engine(id) {
        Ok(e) => e,
        Err(e) => return refused(e),
    };
    og_lanes::with_context(&eng.lane_ctx, || {
        og_lanes::with_enabled(eng.lanes.get(), || {
            frame_here(id, &eng, elapsed_ms, interval_ms)
        })
    })
}

fn frame_here(
    id: u32,
    eng: &Engine,
    elapsed_ms: f64,
    interval_ms: Option<f64>,
) -> EngineFrameAnswer {
    if eng.stepping.get() {
        return refused("frame was called from inside a system");
    }
    // A playing video player with `wait` whose frame the last frame could
    // not show holds the clock as a pause does: no tick runs and no time is
    // owed, so the world (and its sound, rendered up to its tick) waits for
    // the footage instead of running ahead of it.
    let held = eng.probe.borrow().paused();
    let paused = held || eng.render.borrow_detached().buffering();
    let (mut due, before, tick_ms) = {
        let mut st = eng.state.borrow_mut();
        let tick_ms = 1000.0 / f64::from(st.rate);
        let before = st.accumulator_ms;
        if paused || !elapsed_ms.is_finite() || elapsed_ms < 0.0 {
            (0, before, tick_ms)
        } else {
            let cap = f64::from(st.max_catch_up_ticks) * tick_ms;
            st.accumulator_ms = (st.accumulator_ms + elapsed_ms).min(cap);
            let n = (st.accumulator_ms / tick_ms).floor() as u32;
            st.accumulator_ms -= f64::from(n) * tick_ms;
            (n, before, tick_ms)
        }
    };
    let t0 = rprobe::now_ms();
    // The host's pump at each boundary, as an advance has it: host answers
    // and the TSX UI's ops since the last boundary. The frame shows the UI
    // its last tick lays out, so only the boundary before that tick draws
    // it: the ones before are laid out over, and the one after is by the
    // next frame's. A play step about to look at the UI finds it drawn.
    let pump = |undrawn: bool| {
        let undrawn = undrawn
            && eng
                .world_ref()
                .is_ok_and(|w| !eng.probe.borrow().looks_at_ui(&w));
        pump_platform(eng, undrawn)
    };
    if let Err(e) = pump(due > 1).and_then(|()| tick_boundary(eng)) {
        return refused(e);
    }
    // A scene a timeline's scene track places as the next tick starts
    // holds the clock as that footage does while it is still being
    // prepared (asked after the boundary, which starts its groups' reads):
    // the world before the cut stays on screen, and the frames drawn
    // meanwhile make its pipelines.
    let scene_waits = crate::bind::timeline::waiting(eng);
    // No tick before GameDesc.start has run, and no time owed for the wait,
    // nor while the loading screen waits for what it covers.
    let starting = start_waiting(eng);
    let clock = crate::present::loading::hold(eng, starting);
    let loading_waits = clock != crate::present::loading::Clock::Runs;
    if let Some(link) = og_audio::link(id) {
        link.hold(loading_waits);
    }
    if starting || scene_waits || loading_waits {
        eng.state.borrow_mut().accumulator_ms = before;
        due = 0;
    }
    // Work behind the cover is nobody's time: it makes what is waited for.
    if clock == crate::present::loading::Clock::One && !paused && !scene_waits {
        due = 1;
    }
    {
        let mut rs = eng.render.borrow_mut_detached();
        rs.capture_ms = 0.0;
    }
    crate::bind::net::frame_clock(id, Some(t0 as u64));
    // Each tick of a frame that catches up has its own boundary, as an
    // advance's batch does: what a boundary puts in place (a streaming
    // group) lands at the same tick however the host's frames fall.
    let stepped = (|| -> Result<og_core::Result<u32>, String> {
        let mut taken = 0;
        loop {
            let n = match rprobe::with_probe(eng, false, |p, w| p.frame(w, u32::from(due > 0)))? {
                Ok(n) => n,
                Err(e) => return Ok(Err(e)),
            };
            taken += n;
            if n == 0 || taken >= due || crate::present::loading::asked(eng) {
                return Ok(Ok(taken));
            }
            super::modules::end_of_ticks();
            pump(taken + 1 < due)?;
            tick_boundary(eng)?;
        }
    })();
    crate::bind::net::frame_clock(id, None);
    let frame_t0 = t0;
    super::modules::end_of_ticks();
    super::stream::sound_chunks(eng);
    let caught_up = due > 1 && matches!(&stepped, Ok(Ok(taken)) if *taken >= due);
    let stepped = stepped.and_then(|r| pump(caught_up).map(|()| r));
    let ticks = match stepped {
        Ok(Ok(n)) => n,
        // A system failed: the world's clock stays on the tick it threw in
        // (Time advances only after a tick's systems ran), which a catch-up
        // frame may have reached several ticks past the last answer's.
        Ok(Err(e)) => {
            let tick = eng.world_ref().map(|w| w.time().tick as f64).ok();
            return EngineFrameAnswer {
                tick,
                ..refused(err(e))
            };
        }
        Err(e) => return refused(e),
    };
    if ticks > 0 {
        eng.state.borrow_mut().step_ms = step_ms(eng, t0) / f64::from(ticks);
    }
    // The clock stands for the loading screen, whose own goes on. Its host may
    // hand the frame no time, so it is measured here.
    if loading_waits && ticks == 0 {
        super::modules::cover_ui(eng, crate::present::loading::since_last(eng));
    }
    // Handed no time, the page's first screen is drawn again behind the play gate.
    if elapsed_ms == 0.0 && interval_ms.is_none() && ticks == 0 {
        super::modules::landed_ui(eng);
    }
    // The inspector's panel, built between the ticks and the frame: its
    // edits land between ticks (development builds).
    #[cfg(not(feature = "publish"))]
    {
        if held {
            crate::author::inspector::present_paused(eng);
        }
        crate::author::inspector::frame(eng);
    }
    // Drawn between the last two ticks by the accumulator's fraction
    // (RenderSettings.interpolate), or at the tick on a tick boundary.
    let after = eng.state.borrow().accumulator_ms;
    let prev_interp = eng.render.borrow_detached().interp.drawn.is_some();
    let alpha = super::interpolate::frame_alpha(before, after, tick_ms, ticks < due, prev_interp);
    let needed = crate::present::display::needs_frame(eng, ticks);
    let drawn = if needed {
        cut_waits(eng, paused);
        render(eng, alpha, interval_ms, t0)
    } else {
        Ok(false)
    };
    let rendered = match drawn {
        Ok(r) => r,
        Err(e) => return refused(e),
    };
    // A frame not drawn (no renderer, capture-only) is a row of the
    // performance record too: its interval and work.
    if !rendered {
        if !eng.render.is_in_flight() {
            let _ = drain_completed_frame(eng);
        }
        let tick = eng.world_ref().map(|w| w.time().tick).unwrap_or(0);
        perf::frame(
            id,
            tick,
            interval_ms,
            rprobe::now_ms() - t0,
            0.0,
            &[],
            &[],
            &og_render::FrameStats::default(),
        );
    }
    // Automatic quality reads the drawn frame: its interval, the engine's
    // work on it (ticks and render) and the GPU's newest time.
    let page = {
        let (gpu_ms, upscale_ms) = {
            let st = eng.state.borrow();
            // The upscaler's resolve: the temporal passes (TAAU's or FSR's).
            let resolve = st
                .gpu_ms
                .iter()
                .filter(|(n, _)| n == "taa" || n == "taa-sharpen")
                .map(|(_, ms)| *ms)
                .reduce(|a, b| a + b);
            (st.gpu_frame_ms, resolve)
        };
        let mut rs = eng.render.borrow_mut_detached();
        if rendered {
            crate::present::display::after_frame(
                &mut rs,
                elapsed_ms,
                rprobe::now_ms() - frame_t0,
                gpu_ms,
                upscale_ms,
            );
        }
        crate::present::display::page_asks(&rs)
    };
    let tick = eng.world_ref().map(|w| w.time().tick).unwrap_or(0);
    let (behind, step_ms, render_ms, serial) = {
        let st = eng.state.borrow();
        (
            st.accumulator_ms,
            st.step_ms,
            st.render_ms,
            st.render_serial,
        )
    };
    let (text, copy): (Value, Option<String>) = eng
        .render
        .try_borrow_mut_detached()
        .ok()
        .and_then(|mut rs| {
            let ui = rs.ui.as_mut()?;
            Some((ui.text_target(), ui.take_copy()))
        })
        .unwrap_or((Value::Null, None));
    if eng.render.is_in_flight() {
        eng.render.borrow_mut_detached().deferred_text_entry = Some((text.clone(), copy.clone()));
    } else if let Some(b) = eng.render.borrow_mut().backend.as_mut() {
        b.text_entry(&text, copy.as_deref());
    }
    // `cursor`: the pointer's shape the UI resolved (og.ui.frameCursor, a
    // CSS cursor name): the web shell sets the canvas's. `cursorImage`, on
    // the frames where it changed: the first of its `url()` images that
    // loads (`{width, height, rgba: <base64>, hotspot: [x, y]}`), or null.
    let shape = crate::host::ui_cursor::shape(eng);
    if eng.render.is_in_flight() {
        eng.render.borrow_mut_detached().deferred_cursor = Some(shape.clone());
    } else if let Some(b) = eng.render.borrow_mut().backend.as_mut() {
        b.cursor(&shape);
    }
    let cursor = shape.keyword;
    let cursor_image = {
        let mut st = eng.state.borrow_mut();
        let id = shape.id();
        (st.cursor_sent.map(|(_, i)| i) != Some(id.1)).then(|| {
            st.cursor_sent = Some(id);
            shape.image.as_ref().map(|i| EngineCursorImage {
                width: i.width,
                height: i.height,
                rgba: og_core::base64::encode(&i.rgba),
                hotspot: i.hotspot,
            })
        })
    };
    let a11y = a11y_changed(eng);
    let pointer_lock = eng
        .world_ref()
        .ok()
        .and_then(|w| w.resource::<og_input::PointerLock>().ok().map(|l| l.wanted))
        .unwrap_or(false);
    let probe = eng.probe.borrow();
    // `paused`: the clock was held for this frame or is held after it (a
    // host pump at one of its boundaries may resume or pause it).
    // `behind`: real time the accumulator holds that no tick has simulated
    // yet, so a host can place an input event within the next tick.
    // `text`: the focused text control (where the page's text target goes,
    // the selection a copy takes), `copy`: text a Ctrl/Cmd+C or X took.
    // `stepMs`: wall milliseconds a tick took (the mean of this frame's, or
    // the last frame's that ticked), `renderMs`: the last render's.
    // `pending`: the command channel's steps still to run (a script has
    // ended when it is 0, wherever a restore moved og.Time).
    // `pointerLock`: og.PointerLock.wanted, the game's ask for the pointer
    // lock (the web shell requests it on the next press, exits it when
    // false, and reports `locked` back as input).
    // `fullscreen`, `lowPower`, `rawMouse`: what the player's settings ask
    // of the page (the web shell enters or leaves fullscreen, keeps the
    // power preference for the next load, asks pointer lock for raw input).
    let mut answer = EngineFrameAnswer {
        ok: true,
        ticks: Some(ticks),
        tick: Some(tick as f64),
        rendered: Some(rendered),
        paused: Some(held || probe.paused()),
        loading: Some(crate::present::loading::cover(eng).is_some()),
        quit: Some(probe.quit_requested()),
        behind: Some(behind),
        text: Some(frame_text_target(&text)),
        step_ms: Some(step_ms),
        render_ms: Some(render_ms),
        serial: Some(serial),
        copy,
        pending: Some(probe.steps_left() as u32),
        pointer_lock: Some(pointer_lock),
        fullscreen: page["fullscreen"].as_bool(),
        low_power: page["lowPower"].as_bool(),
        raw_mouse: page["rawMouse"].as_bool(),
        cursor: Some(cursor.into()),
        ..Default::default()
    };
    // `buffering`: a playing video player with `wait` could not show its
    // frame, or a scene a timeline or menu reveals is still being prepared, so the
    // clock holds (no tick runs) until it can: the web shell
    // tells its page (ShellOptions.onBuffering) to show it is loading.
    if scene_waits
        || eng
            .render
            .try_borrow_detached()
            .is_ok_and(|rs| rs.buffering())
    {
        answer.buffering = Some(true);
    }
    if let Some(image) = cursor_image {
        answer.cursor_image = Some(image);
    }
    // `haptics`: the patterns the UI's feedback played since the last
    // frame, at the player's strength (og.ui.setHaptics), each a list of
    // [startMs, ms, low, high] pulses: the web shell rumbles the pad and
    // vibrates the phone; a native host rumbles its pad.
    let haptics = haptics_played(eng);
    let mut bridged_rumble: Vec<[f64; 4]> = Vec::new();
    if !haptics.is_empty() {
        if super::api::is_gamepad_active(eng) {
            for pattern in &haptics {
                if let Some(&[_, ms, low, high]) = pattern
                    .iter()
                    .max_by(|a, b| a[2].max(a[3]).total_cmp(&b[2].max(b[3])))
                    && ms > 0.0
                    && (low > 0.0 || high > 0.0)
                {
                    bridged_rumble.push([-1.0, f64::from(low), f64::from(high), f64::from(ms)]);
                }
            }
        }
        answer.haptics = Some(
            haptics
                .into_iter()
                .map(|p| p.into_iter().map(Vec::from).collect())
                .collect(),
        );
    }
    // `rumble`: what og.input.rumble asked for since the last frame (plus
    // bridged UI haptics when a gamepad is active), each [pad, low, high, ms]
    // (pad -1: every connected pad): output only.
    let mut rumble = super::api::rumble_played(eng);
    rumble.extend(bridged_rumble);
    if !rumble.is_empty() {
        answer.rumble = Some(rumble.into_iter().map(Vec::from).collect());
    }
    // `a11y`: what changed in the UI's accessibility tree since the last
    // answer (og-ui `a11y::web`), for a host that mirrors it (create
    // option `a11y`: the web shell's DOM mirror).
    if let Some(tree) = a11y {
        answer.a11y = Some(tree);
    }
    publish_pending_mask(eng);
    answer
}

/// The retained tree's text query is also the native backend's JSON input.
/// Project its fixed fields here without changing that input or the probe.
fn frame_text_target(text: &Value) -> Option<EngineTextTarget> {
    if text.is_null() {
        return None;
    }
    Some(EngineTextTarget {
        path: text["path"].as_str().unwrap_or_default().into(),
        rect: std::array::from_fn(|i| text["rect"][i].as_f64().unwrap_or_default()),
        caret: std::array::from_fn(|i| text["caret"][i].as_f64().unwrap_or_default()),
        multiline: text["multiline"].as_bool().unwrap_or_default(),
        selection: text["selection"].as_str().unwrap_or_default().into(),
        composing: text["composing"].as_bool().unwrap_or_default(),
        r#type: text["type"].as_str().map(str::to_owned),
        inputmode: text["inputmode"].as_str().map(str::to_owned),
        autocomplete: text["autocomplete"].as_str().map(str::to_owned),
        secret: text["secret"].as_bool(),
    })
}

/// The new core's accessibility update for a host that mirrors it, when
/// what the tree shows changed since the last frame answer.
fn a11y_changed(eng: &Engine) -> Option<EngineA11yUpdate> {
    if !eng.state.borrow().a11y_mirror {
        return None;
    }
    let update = eng
        .render
        .try_borrow_mut_detached()
        .ok()?
        .ui
        .as_mut()?
        .a11y()?;
    // `a11y::web` owns the probe/web projection. Keep its explicit null
    // ranges, empty live setting, and ordered states/children in the ABI.
    Some(EngineA11yUpdate {
        full: update["full"].as_bool().unwrap_or_default(),
        focus: update["focus"].as_str().unwrap_or_default().into(),
        nodes: update["nodes"]
            .as_array()?
            .iter()
            .map(|node| EngineA11yNode {
                path: node["path"].as_str().unwrap_or_default().into(),
                role: node["role"].as_str().unwrap_or_default().into(),
                name: node["name"].as_str().unwrap_or_default().into(),
                description: node["description"].as_str().unwrap_or_default().into(),
                value: node["value"].as_str().unwrap_or_default().into(),
                states: node["states"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
                value_min: node["valueMin"].as_f64(),
                value_max: node["valueMax"].as_f64(),
                value_now: node["valueNow"].as_f64(),
                level: node["level"].as_u64().map(|n| n as u32),
                live: node["live"].as_str().unwrap_or_default().into(),
                atomic: node["atomic"].as_bool().unwrap_or_default(),
                x: node["x"].as_f64().unwrap_or_default(),
                y: node["y"].as_f64().unwrap_or_default(),
                width: node["width"].as_f64().unwrap_or_default(),
                height: node["height"].as_f64().unwrap_or_default(),
                children: node["children"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(Value::as_str)
                    .map(str::to_owned)
                    .collect(),
            })
            .collect(),
    })
}

/// The haptic patterns the UI played since the last frame answer.
fn haptics_played(eng: &Engine) -> Vec<Vec<[f32; 4]>> {
    let Ok(mut rs) = eng.render.try_borrow_mut_detached() else {
        return Vec::new();
    };
    let Some(next) = rs.ui.as_mut() else {
        return Vec::new();
    };
    next.take_haptics()
        .iter()
        .map(|h| {
            h.pulses()
                .iter()
                .map(|p| [p.start_ms, p.ms, p.low, p.high])
                .collect()
        })
        .collect()
}

/// The scene at the world's tick as a frame draws it: between the last two
/// ticks at `alpha` (`None`: at the tick), its baked probes loaded and the
/// display's scale and quality applied. `display`: a frame that goes on
/// from the one before (per-object motion blur moves from it, and the
/// streamed mips count it); a reference capture is a still. The one
/// extraction a display frame and a probe capture share.
pub(crate) fn extract_frame(
    eng: &Engine,
    world: &og_ecs::World,
    alpha: Option<f32>,
    display: bool,
) -> Result<(), String> {
    // An invalid bone attachment refuses the frame here: extraction reads
    // the same (cached) frames and draws without them on an error.
    world.parent_frames_arc().map_err(err)?;
    let texel_paint = super::art::texel_paint(eng);
    // Until the scene was whole once, a display frame meters its exposure
    // afresh: adapting from the frames of a scene still fading in starts
    // the player's view seconds away from its settled light.
    let loading = display
        && !eng.render.borrow().loaded
        && !crate::present::loading::opened(eng)
        && crate::present::barrier::scene_arriving(eng);
    let mut rs = eng.render.borrow_mut();
    rs.loaded |= display && !loading;
    rs.scene.frame.loading = loading;
    rs.scene.frame.cover = display
        .then(|| crate::present::loading::cover(eng))
        .flatten();
    rs.scene.frame.arriving =
        rs.probe_bakes.opening == Some(crate::present::probes::Lacks::Content);
    // A player still to press start leaves time for what only play needs.
    rs.scene.frame.waiting = crate::present::loading::ready(eng);
    let loading = rs.loading && !rs.scene.frame.waiting;
    rs.scene.frame.awaited =
        (loading || rs.compile || rs.compile_rest) && crate::present::loading::few(&rs);
    rs.art.contract = super::art::contract(eng);
    rs.art.texel_paint = texel_paint;
    rs.interp.alpha = alpha;
    rs.interp.display = display;
    super::extract::extract(world, &mut rs);
    if world.id_by_name(crate::bind::flow::FLOW).is_ok() {
        crate::bind::flow::extract_plates(eng, world, &mut rs);
    }
    if display {
        super::stream::mips::frame(eng, &mut rs);
    }
    rs.interp.alpha = None;
    super::probes::load_bakes(eng, &mut rs);
    rs.interp.display = false;
    crate::present::display::before_render(&mut rs);
    Ok(())
}

/// Applies a finished frame's bookkeeping to `Engine::state`, perf/trace logs,
/// and uploaded-texture release. Shared by synchronous and pipelined frames.
fn finish_completed_frame(eng: &Engine, mut completed: CompletedFrame) {
    {
        let mut rs = eng.render.borrow_mut();
        super::assets::release_uploaded_textures(eng, &mut rs);
    }
    crate::world::stream::warn_waiting(eng, completed.waiting_groups, &mut completed.notes);
    crate::present::loading::drawn(eng);
    if completed.warm_tick {
        crate::present::loading::warm_tick(eng.id);
    }
    let mut st = eng.state.borrow_mut();
    st.render_ms = completed.render_ms;
    st.render_serial = perf::sample(eng.id, &completed.frame);
    super::trace::frame(
        eng.id,
        completed.tick,
        completed.t0,
        st.render_ms,
        &completed.passes,
    );
    super::trace::gpu_frames(eng.id, &completed.gpu);
    #[cfg(not(feature = "publish"))]
    perf::waited_to_draw(eng.id, &completed.frame.traffic, |what| {
        let owner = crate::author::describe::owner(&eng.render.borrow(), what)?;
        let world = eng.world_ref().ok()?;
        Some(crate::author::physics_probe::entity_label(&world, owner))
    });
    perf::frame(
        eng.id,
        completed.tick,
        completed.interval_ms,
        completed.finished_ms - completed.began,
        st.render_ms,
        &completed.passes,
        &completed.gpu,
        &completed.frame,
    );
    if let Some(newest) = completed.gpu.last() {
        // Each timed pass's own time; one the GPU could not time is left
        // out, not reported as 0. Passes that ran at once each count their
        // whole time, so the frame's GPU time is its span.
        st.gpu_ms = newest
            .passes
            .iter()
            .filter_map(|p| Some((p.name.clone(), p.ms()?)))
            .collect();
        st.gpu_frame_ms = Some(newest.ms());
    }
    st.pass_ms = completed.passes;
    st.frame = completed.frame;
    for n in completed.notes {
        if st.ui_warned.insert(n.clone()) {
            st.log.push(json!({
                "tick": completed.tick,
                "warning": true,
                "text": n,
            }));
        }
    }
}

/// Drains any completed bookkeeping or worker error left by a flushed
/// pipelined frame. Caller must ensure no frame is currently in flight (or
/// call `eng.render.flush()` first).
fn drain_completed_frame(eng: &Engine) -> Result<(), String> {
    let (completed, err) = {
        let mut rs = eng.render.borrow_mut();
        (rs.last_completed.take(), rs.last_error.take())
    };
    if let Some(completed) = completed {
        finish_completed_frame(eng, completed);
    }
    match err {
        Some(e) => Err(e),
        None => Ok(()),
    }
}

/// The longest the last picture stands for what a cut shows, in ms. A page's
/// textures come from its Workers, which none of its frames can wait for.
const CUT_MS: f64 = if cfg!(target_arch = "wasm32") {
    1000.0
} else {
    100.0
};
/// The longest a frame of a cut waits for the models its cells just spawned,
/// which decode in the background, in ms.
const DECODE_MS: f64 = 50.0;
/// The ticks after a cut in which what comes late is drawn whole as it comes.
const ARRIVAL_TICKS: u64 = 180;

/// Decides whether the last picture stands for this tick too while its frame is
/// drawn unseen: the camera cut to where a cell is still to spawn, as the next
/// tick starts, or, on the display, whose models and textures are on their way.
/// Shown now, a room would stand empty for a frame.
fn cut_waits(eng: &Engine, paused: bool) {
    let Ok(world) = eng.world_ref() else {
        return;
    };
    let tick = world.time().tick;
    let tick_ms = 1000.0 / f64::from(world.time().rate.max(1));
    let (cut, arriving) = {
        let rs = eng.render.borrow_detached();
        let camera = crate::present::extract::read_resource::<crate::host::wire::record::Camera>(
            &world,
            rs.camera.as_ref(),
        );
        let cut = (camera.filter(|_| rs.backend.is_some()))
            .and_then(|c| rs.interp.cut_to_show(tick, c.position));
        (cut, rs.interp.arriving(tick))
    };
    let Some(at) = cut.or(arriving) else {
        return;
    };
    // How long they take is the machine's, which no script's frame shows.
    let displayed = eng.render.borrow_detached().display.kind.displayed();
    drop(world);
    if displayed {
        // What the workers have done since the tick began: put in place at the
        // next one, it would miss this frame.
        let began = rprobe::now_ms();
        loop {
            super::assets::retranscode(eng);
            super::stream::refresh(eng);
            let decoding = (eng.world_ref())
                .is_ok_and(|world| crate::world::stream::cells::decoding(eng, &world));
            // A page decodes them as it asks for them.
            if cfg!(target_arch = "wasm32")
                || cut.is_none()
                || !decoding
                || rprobe::now_ms() - began >= DECODE_MS
            {
                break;
            }
            std::thread::sleep(std::time::Duration::from_millis(1));
        }
    }
    let Ok(world) = eng.world_ref() else {
        return;
    };
    let now = rprobe::now_ms();
    let (coming, waited) = {
        let rs = eng.render.borrow();
        let uploads = || {
            (rs.backend.as_ref())
                .and_then(|b| b.textures_awaited(&rs.scene))
                .is_some_and(|awaited| !awaited.is_empty())
        };
        let coming = displayed && (rs.decoded.preparing() || rs.reveal.holding() || uploads());
        (coming, rs.interp.waited(now))
    };
    let more = crate::world::stream::cells::spawning(eng, &world)
        || coming
        || (displayed && crate::world::stream::cells::decoding(eng, &world));
    // The clock holds for a cell's file (a page reads it from the network): the
    // wait for what it brings starts once it is there.
    let held = displayed && crate::world::stream::cells::waiting(eng, &world).is_some();
    let ticks = ((CUT_MS / tick_ms) as u64).max(1);
    let waits = more
        && !paused
        && cut.is_some()
        && if displayed {
            held || waited + tick_ms <= CUT_MS
        } else {
            (at..at + ticks).contains(&tick)
        };
    let interp = &mut eng.render.borrow_mut().interp;
    if waits {
        interp.cut_waits(at, now, held);
    } else {
        // With more on its way, past the next frame: that one may run several ticks.
        interp.arrives(at, if more { at + ARRIVAL_TICKS } else { tick });
    }
}

/// Draws the frame, between the last two ticks at `alpha`
/// (`super::interpolate`) or at the tick (`None`). For the performance
/// record: `interval_ms` is the presenting host's time since its last drawn
/// frame (`None`: a harness's frame), `began` when the frame's work began.
fn render(
    eng: &Engine,
    alpha: Option<f32>,
    interval_ms: Option<f64>,
    began: f64,
) -> Result<bool, String> {
    // Joining any previous pipelined frame happens here via `borrow()` before
    // we touch the renderer or extract the next frame.
    if eng.render.borrow().backend.is_none() {
        drain_completed_frame(eng)?;
        return Ok(false);
    }
    drain_completed_frame(eng)?;
    let t0 = rprobe::now_ms();
    // A lost device is replaced before the frame is extracted, and what the
    // new one takes in other encodings is decoded again for it first.
    if let Some(b) = eng.render.borrow_mut().backend.as_mut() {
        if b.skip_display() {
            return Ok(false);
        }
        b.recover()?;
    }
    if std::mem::take(&mut eng.assets.borrow_mut().stream.deferred_images) {
        super::stream::refresh(eng);
    }
    super::assets::retranscode(eng);
    // The tick this frame shows: its notes (and a missing glyph) are this tick's.
    let tick = eng.world_ref().map(|w| w.time().tick).unwrap_or(0);
    // The async stages' work due by this tick, as the frame's kind asks:
    // a recorded frame settles it, any other draws what is ready.
    crate::present::barrier::frame(eng);
    // The drawables' owners are made again: until the frame is drawn
    // they describe no frame's cull record.
    #[cfg(not(feature = "publish"))]
    {
        eng.render.borrow_mut().drawn_frame = None;
    }
    eng.render.borrow_mut().scene.frame.frame_dt_s =
        interval_ms.map_or(0.0, |ms| (ms / 1000.0) as f32);
    eng.render.waiting();
    perf::timed(eng.id, perf::EXTRACT, || {
        extract_frame(eng, &*eng.world_ref()?, alpha, true)
    })?;
    eng.render.waiting();
    let pending = PendingFrame {
        tick,
        interval_ms,
        began,
        t0,
        engine_id: eng.id,
    };
    let completed = {
        let mut rs = eng.render.borrow_mut();
        let rs = &mut *rs;
        if perf::continuous_counts(eng.id)
            && let Some(b) = rs.backend.as_mut()
        {
            b.count_frames();
        }
        rs.display.drawn = Some(tick);
        let pipeline = interval_ms.is_some()
            && !rs.display.capture_only
            && !rs.warm_tick
            && rs.display.kind == crate::FrameKind::Display
            // Behind the loading screen the host draws twice.
            && rs.scene.frame.cover.is_none()
            && rs.backend.as_ref().is_some_and(|b| b.supports_pipelined());
        if pipeline {
            let spare = rs.spare_scene.take().unwrap_or_default();
            let scene = std::mem::replace(&mut rs.scene, spare);
            let started = if let Some(b) = rs.backend.as_mut() {
                b.set_clock(Some(rprobe::render_clock()));
                b.start_render(scene)
            } else {
                Ok(Some(scene))
            };
            match started {
                Ok(None) => {
                    perf::dispatched(eng.id);
                    rs.pending_frame = Some(pending);
                    None
                }
                Ok(Some(returned)) => {
                    rs.spare_scene = Some(std::mem::replace(&mut rs.scene, returned));
                    Some(rs.apply_rendered_frame(pending))
                }
                Err(err) => {
                    let (returned, e) = *err;
                    rs.spare_scene = Some(std::mem::replace(&mut rs.scene, returned));
                    return Err(e);
                }
            }
        } else {
            if let Some(b) = rs.backend.as_mut() {
                b.set_clock(Some(rprobe::render_clock()));
                b.render(&rs.scene)?;
            }
            Some(rs.apply_rendered_frame(pending))
        }
    };
    match completed {
        None => {
            eng.render.mark_in_flight();
        }
        Some(completed) => {
            finish_completed_frame(eng, completed);
        }
    }
    Ok(true)
}

/// `og_engine_call`: the probe's JSON-RPC entry.
pub fn call_rpc(id: u32, frame: &str) -> String {
    match og_probe::rpc::parse(frame) {
        Ok(call) => answer_call(id, &call),
        Err(error) => error,
    }
}

/// `og_engine_take_outputs`.
pub fn take_outputs(id: u32) -> Vec<EngineCommandOutput> {
    match engine(id) {
        Ok(eng) => {
            let outputs = std::mem::take(&mut eng.state.borrow_mut().outputs);
            outputs
                .into_iter()
                .map(|o| {
                    let file = o.file_name();
                    let (kind, data) = match &o.payload {
                        og_probe::Payload::Png { bytes, .. } => {
                            ("png", og_core::base64::encode(bytes))
                        }
                        og_probe::Payload::Json(_) => {
                            ("json", String::from_utf8_lossy(&o.bytes()).into_owned())
                        }
                        og_probe::Payload::Text(t) => ("text", t.clone()),
                        og_probe::Payload::Wav(bytes) => ("wav", og_core::base64::encode(bytes)),
                    };
                    EngineCommandOutput {
                        tick: o.tick as f64,
                        action: o.action,
                        file,
                        kind: kind.into(),
                        data,
                    }
                })
                .collect()
        }
        Err(_) => Vec::new(),
    }
}

/// `og_engine_take_log`.
pub fn take_log(id: u32) -> Vec<EngineLogLine> {
    match engine(id) {
        Ok(eng) => {
            if !eng.render.is_in_flight() {
                let _ = drain_completed_frame(&eng);
            }
            let mut st = eng.state.borrow_mut();
            let mut log = std::mem::take(&mut st.log);
            for w in std::mem::take(&mut eng.assets.borrow_mut().warnings) {
                log.push(json!({ "tick": 0, "warning": true, "text": w }));
            }
            for w in super::agents::take_warnings(id) {
                log.push(json!({ "tick": 0, "warning": true, "text": w }));
            }
            for w in st.physics.iter().flat_map(|p| p.take_warnings()) {
                log.push(json!({ "tick": 0, "warning": true, "text": w }));
            }
            log.into_iter()
                .map(|v| EngineLogLine {
                    tick: v["tick"].as_f64().unwrap_or_default(),
                    warning: v["warning"].as_bool().unwrap_or(false),
                    text: v["text"].as_str().unwrap_or_default().into(),
                })
                .collect()
        }
        Err(_) => Vec::new(),
    }
}

/// Direct in-process probe call returning a JSON `Value` with zero JSON-RPC 2.0 string round-trip.
pub fn call_value(id: u32, method: &str, params: Value) -> Result<Value, og_probe::rpc::RpcError> {
    let internal = |message: String| og_probe::rpc::RpcError {
        code: og_probe::rpc::INTERNAL_ERROR,
        message,
    };
    let eng = engine(id).map_err(internal)?;
    #[cfg(not(feature = "publish"))]
    if method == "advance" {
        let count = og_probe::rpc::steps(&params)?;
        return advance_probe(&eng, count)
            .map(|tick| json!(tick))
            .map_err(|error| internal(format!("advance: {error}")));
    }
    // `hello` only says who is speaking. The runtime asks it while creating
    // an engine (packages/engine/src/runtime.ts learnBuild), so with
    // `deferStart` it must not run GameDesc.start before the host has
    // attached its renderer and handed over its textures.
    if method != "hello" {
        tick_boundary(&eng).map_err(internal)?;
    }
    // `state().timings.triangles` reports the last frame's GPU counts: read
    // them for it alone. Natively the read waits for the GPU, so a call
    // that reports none (a host draining assertion_events every frame)
    // must not pay it; dump_render and a `timings.triangles` check read
    // their own.
    if method == "state" {
        rprobe::read_counts(&eng);
    }
    if method == "snapshot" || method == "run" {
        capture_ui_checkpoint(&eng).map_err(internal)?;
    }
    let answer = rprobe::with_probe(&eng, true, |p, w| {
        rprobe::invoke_value(p, w, method, &params)
    });
    let swapped = answer.as_ref().is_ok_and(|a| a.1);
    let warnings_at = swapped.then(|| eng.state.borrow().warnings.len());
    let registered = rprobe::after_reload(&eng, swapped);
    rprobe::resync_names(&eng);
    let (mut res, _) = answer.map_err(internal)?;
    registered.map_err(internal)?;
    // A mixed edit refreshes cooked files *after* world migration. Its
    // failures belong in the reload receipt too, as for an asset-only edit.
    if let Some(start) = warnings_at
        && let Ok(value) = &mut res
        && let Some(warnings) = value.get_mut("warnings").and_then(Value::as_array_mut)
    {
        let state = eng.state.borrow();
        warnings.extend(
            state
                .warnings
                .iter()
                .skip(start)
                .cloned()
                .map(Value::String),
        );
    }
    res
}

/// Answers one parsed JSON-RPC call (a host's own transport: the native
/// WebSocket server's `Pending::call`), exactly as [`call_rpc`] does.
pub fn answer_call(id: u32, call: &og_probe::rpc::Call) -> String {
    #[cfg(not(feature = "publish"))]
    crate::author::seam5::watch(id);
    match call_value(id, &call.method, call.params.clone()) {
        Ok(value) => og_probe::rpc::result_frame(&call.id, value),
        Err(err) => og_probe::rpc::error_frame(&call.id, err.code, &err.message),
    }
}

/// Captures dirty TS reactive UI stores into the host checkpoint before taking
/// a snapshot from Rust (probe RPC / `run` programs).
pub(crate) fn capture_ui_checkpoint(eng: &Engine) -> Result<(), String> {
    let Some(host) = hooks() else {
        return Ok(());
    };
    let time = eng.world_ref()?.time();
    host.pump_platform(&Dispatch::ui_checkpoint_capture(eng.id, &time))
}

/// A store checkpoint a restore or a rewind left that the game's stores
/// have not taken (one applied between ticks): taken now, as the tick
/// starts, so no system of the tick reads a store the restore replaced.
pub(crate) fn take_restored_ui_stores(eng: &Engine, world: &mut og_ecs::World) {
    let waiting = eng
        .render
        .try_borrow_detached()
        .is_ok_and(|rs| rs.ui.as_ref().is_some_and(|ui| ui.store_restored));
    let Some(host) = hooks().filter(|_| waiting) else {
        return;
    };
    let time = world.time();
    let taken = eng.with_world_mut(world, || {
        host.pump_platform(&Dispatch::ui_checkpoint_capture(eng.id, &time))
    });
    if let Err(e) = taken {
        eng.state.borrow_mut().log.push(serde_json::json!({
            "tick": time.tick, "warning": true, "text": format!("og.ui.scope: the restored stores: {e}"),
        }));
    }
}

/// Publishes the 6-bit pending host-queue bitmask into `FrameHeader::pending_platform_msgs`
/// so JS boundary pumps skip idle FFI crossings in `O(1)`.
pub(crate) fn publish_pending_mask(eng: &Engine) {
    use og_api::shared_layout::{
        PENDING_LOG, PENDING_PLATFORM, PENDING_ROOM, PENDING_SERVER, PENDING_SHARED,
    };
    let id = eng.id;
    let mut mask = 0u32;
    if crate::host::platform::has_outbox(id) {
        mask |= PENDING_PLATFORM;
    }
    if crate::host::server::has_outbox(id) {
        mask |= PENDING_SERVER;
    }
    if crate::bind::net::has_outbox(id) {
        mask |= PENDING_ROOM;
    }
    if crate::bind::shared::has_outbox(id) {
        mask |= PENDING_SHARED;
    }
    let has_log = !eng.state.borrow().log.is_empty()
        || eng
            .state
            .borrow()
            .physics
            .as_ref()
            .is_some_and(|p| p.has_warnings())
        || !eng.assets.borrow().warnings.is_empty()
        || super::agents::has_warnings(id);
    if has_log {
        mask |= PENDING_LOG;
    }
    #[cfg(not(feature = "publish"))]
    if crate::author::inspector::has_panel_update(eng) {
        mask |= og_api::shared_layout::PENDING_INSPECTOR;
    }
    crate::data_plane::frame_header::update(|h| {
        h.pending_platform_msgs = mask;
    });
}

/// The host's pump at a tick boundary, with the world's time: host answers
/// and the TSX UI's ops since the last boundary.
fn pump_platform(eng: &Engine, undrawn: bool) -> Result<(), String> {
    let Some(host) = hooks() else {
        return Ok(());
    };
    publish_pending_mask(eng);
    let time = eng.world_ref()?.time();
    perf::timed(eng.id, perf::HOST, || {
        host.pump_platform(&Dispatch::platform_pump(eng.id, &time, undrawn))
    })
}
