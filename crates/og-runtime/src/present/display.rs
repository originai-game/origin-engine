//! How the frame is presented (`og.render.setDisplay`, `og.render.display`):
//! the player's graphics settings (the frame cap, battery saver, render
//! scale, automatic quality (og-render's `AutoQuality`), the graphics
//! preset, fullscreen and the GPU's power preference), and what a
//! presenting host reports back (the display's rate, device losses, GPU
//! memory, whether the page is fullscreen, the adapter's power preference);
//! and the host's mouse (`og.input.setMouse`: raw input, what the browser
//! granted).
//!
//! Presentation only. The settings live in the engine's render state, not
//! in the world, so the world's hash, snapshots, saves and replays never
//! see them; and only a host that presents to a display
//! (`RenderBackend::presents`) applies the render scale and automatic
//! quality, so a headless run (`og run --commands`, `og test`, the
//! reference captures) draws every frame at its fixed size and scale 1.
//! The frame cap is kept by the engine's pacer (`present/pacing.rs`), which
//! a presenting host hands every display frame (`og_present_frame`); the
//! frame answer carries what the host does for the player: `fullscreen`
//! (the host enters or leaves it), `lowPower` (the shell keeps it for the
//! next load: the adapter is chosen once, at the boot) and `rawMouse`
//! (pointer lock's unadjustedMovement). The graphics preset (`quality`) is
//! drawn on every host, as RenderSettings' quality is.

use crate::engine::engine;
use crate::host::wire;
use crate::host::wire::ToJson;
use crate::present::extract::RenderState;
use og_render::{
    AutoQuality, AutoQualityBounds, FrameSample, QualityPreset, Upscaler, step_preset,
};
use serde_json::{Value, json};

/// The IDL `FrameCap`'s variants, in order.
const FRAME_CAPS: &[&str] = &["auto", "display", "fps60", "fps30", "fps120", "fps144"];

/// The IDL `GraphicsQuality`'s variants, in order, with og-render's preset.
const PRESETS: [(&str, QualityPreset); 3] = [
    ("medium", QualityPreset::Medium),
    ("low", QualityPreset::Low),
    ("high", QualityPreset::High),
];

/// The IDL `PowerPreference` of a low-power choice.
fn power(low_power: bool) -> crate::host::wire::PowerPreference {
    if low_power {
        wire::PowerPreference::LowPower
    } else {
        wire::PowerPreference::HighPerformance
    }
}

/// The battery saver's frame rate and largest render scale.
const SAVER_FPS: u32 = 30;
const SAVER_SCALE: f32 = 0.75;

/// The display's interval taken where the host measured none (60 Hz).
const UNKNOWN_DISPLAY_MS: f64 = 1000.0 / 60.0;

/// The share by which the frame budget must move before automatic quality
/// takes it: a measured interval's jitter (59.94 against 60 Hz) keeps the
/// controller's state; another display or frame cap (60 against 75 Hz) is
/// new bounds.
const BUDGET_MOVE: f64 = 0.05;

/// Whether automatic quality takes `bounds` in place of `held`: any bound
/// but the budget changed, or the budget moved by more than
/// [`BUDGET_MOVE`].
fn bounds_moved(held: AutoQualityBounds, bounds: AutoQualityBounds) -> bool {
    let (a, b) = (held.budget_ms, bounds.budget_ms);
    let budget_held = (a - b).abs() <= a.abs().max(b.abs()) * BUDGET_MOVE;
    !budget_held
        || held
            != AutoQualityBounds {
                budget_ms: held.budget_ms,
                ..bounds
            }
}

/// The settings as set (`DisplaySettings`), every field filled.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Settings {
    pub frame_cap: usize,
    pub battery_saver: bool,
    pub render_scale: f32,
    pub cloth_subdivisions: u32,
    pub auto_quality: bool,
    pub auto_min_scale: f32,
    pub auto_preset_steps: u8,
    /// The player's graphics preset, drawn in place of RenderSettings'
    /// quality fields; `None` draws the game's.
    pub quality: Option<QualityPreset>,
    /// No full-screen flashes, and calmer cameras.
    pub reduce_flashing: bool,
    /// The player wants the page fullscreen.
    pub fullscreen: bool,
    /// The GPU adapter the next load asks for: low power (the integrated
    /// GPU of a laptop with two) instead of high performance.
    pub low_power: bool,
}

impl Default for Settings {
    fn default() -> Settings {
        Settings {
            frame_cap: 0,
            battery_saver: false,
            render_scale: 1.0,
            cloth_subdivisions: 0,
            auto_quality: true,
            auto_min_scale: og_render::MIN_RENDER_SCALE,
            auto_preset_steps: 1,
            quality: None,
            reduce_flashing: false,
            fullscreen: false,
            low_power: false,
        }
    }
}

impl Settings {
    /// A `DisplaySettings` desc over `base` (the settings now): fields left
    /// out (or null) keep `base`'s values, but `quality: null`, which is the
    /// game's own quality; a value out of its bounds takes its nearest
    /// bound.
    pub fn parse(d: Option<&[u8]>, base: &Settings) -> Result<Settings, String> {
        let t: wire::DisplaySettings = wire::decode(d, "settings")?;
        let fields = match wire::decode::<wire::WireValue>(d, "settings")? {
            wire::WireValue::Object(fields) => fields,
            _ => Default::default(),
        };
        // Patch: a field left out (or null) keeps `base`'s value.
        let given = |k: &str| {
            fields
                .get(k)
                .is_some_and(|value| !matches!(value, wire::WireValue::Null))
        };
        let frame_cap = if given("frameCap") {
            t.frame_cap as usize
        } else {
            base.frame_cap
        };
        // `quality: null` is the game's own quality.
        let quality = if fields.contains_key("quality") {
            t.quality.map(|q| PRESETS[q as usize].1)
        } else {
            base.quality
        };
        let low_power = if given("powerPreference") {
            t.power_preference == wire::PowerPreference::LowPower
        } else {
            base.low_power
        };
        let scale = |v: f32| v.clamp(og_render::MIN_RENDER_SCALE, og_render::MAX_RENDER_SCALE);
        Ok(Settings {
            frame_cap,
            quality,
            low_power,
            reduce_flashing: if given("reduceFlashing") {
                t.reduce_flashing
            } else {
                base.reduce_flashing
            },
            fullscreen: if given("fullscreen") {
                t.fullscreen
            } else {
                base.fullscreen
            },
            battery_saver: if given("batterySaver") {
                t.battery_saver
            } else {
                base.battery_saver
            },
            render_scale: scale(if given("renderScale") {
                t.render_scale
            } else {
                base.render_scale
            }),
            cloth_subdivisions: if given("clothSubdivisions") {
                t.cloth_subdivisions.min(8)
            } else {
                base.cloth_subdivisions
            },
            auto_quality: if given("autoQuality") {
                t.auto_quality
            } else {
                base.auto_quality
            },
            auto_min_scale: scale(if given("autoMinScale") {
                t.auto_min_scale
            } else {
                base.auto_min_scale
            }),
            auto_preset_steps: if given("autoPresetSteps") {
                t.auto_preset_steps.min(2) as u8
            } else {
                base.auto_preset_steps
            },
        })
    }

    fn wire(&self) -> crate::host::wire::DisplaySettings {
        wire::DisplaySettings {
            frame_cap: wire::FrameCap::ALL[self.frame_cap],
            battery_saver: self.battery_saver,
            render_scale: self.render_scale,
            cloth_subdivisions: self.cloth_subdivisions,
            auto_quality: self.auto_quality,
            auto_min_scale: self.auto_min_scale,
            auto_preset_steps: u32::from(self.auto_preset_steps),
            quality: self.quality.map(|q| {
                let i = PRESETS.iter().position(|(_, p)| *p == q).unwrap_or(0);
                wire::GraphicsQuality::ALL[i]
            }),
            reduce_flashing: self.reduce_flashing,
            fullscreen: self.fullscreen,
            power_preference: power(self.low_power),
        }
    }

    /// The most frames a second (0: the display's rate) on a device of
    /// this class (`phone`: a coarse pointer).
    pub fn max_fps(&self, phone: bool) -> u32 {
        let cap = match FRAME_CAPS[self.frame_cap] {
            "display" => 0,
            "fps60" => 60,
            "fps30" => 30,
            "fps120" => 120,
            "fps144" => 144,
            _ if phone => 60,
            _ => 0,
        };
        if self.battery_saver { SAVER_FPS } else { cap }
    }

    /// The render scale at the top of automatic quality's ladder (and the
    /// one drawn without it).
    pub fn max_scale(&self) -> f32 {
        if self.battery_saver {
            self.render_scale.min(SAVER_SCALE)
        } else {
            self.render_scale
        }
    }

    pub fn auto(&self) -> bool {
        self.auto_quality || self.battery_saver
    }
}

/// The kind of frame a host steps, the one frame policy: what each async
/// presentation stage (textures being prepared, og.motion's GPU results,
/// the pipelines a fade draws with, terrain tiles, glyphs) makes a frame
/// wait for. `crate::present::barrier` applies it to every stage.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum FrameKind {
    /// For the display: it shows the work that is ready and never waits.
    /// A fade is held at nothing while the pipelines its model draws with
    /// compile, and automatic quality samples it.
    #[default]
    Display,
    /// A zero-tick display draw warming the pipelines of a scripted run.
    Prepare,
    /// Stepped for a script or a harness (`og run` without `--realtime`,
    /// the web Worker's probe `frame`): it never waits, and reproduces run
    /// to run, so it reads a fade by its ticks. Drawn at the configured
    /// quality, no sample of automatic quality.
    Scripted,
    /// Written out frame by frame (`og render`): it settles every stage's
    /// work due by its tick, as a probe capture does, so two runs draw the
    /// same frames. A scripted frame otherwise.
    Recorded,
}

impl FrameKind {
    /// Drawn for the display: automatic quality samples it, and a fade
    /// waits for its pipelines in it.
    pub fn displayed(self) -> bool {
        matches!(self, FrameKind::Display | FrameKind::Prepare)
    }

    /// Its ticks come as fast as the machine makes them, not at the pace of
    /// a clock: how long a peer of its room is silent says nothing of it
    /// (og.Lockstep.stallTimeoutMs counts for the paced alone).
    pub fn unpaced(self) -> bool {
        matches!(self, FrameKind::Scripted | FrameKind::Recorded)
    }

    /// It waits for the work due by its tick (`crate::present::barrier`).
    pub fn settles(self) -> bool {
        self == FrameKind::Recorded
    }

    /// `display`, `scripted` or `recorded`.
    pub fn parse(text: &str) -> Result<FrameKind, String> {
        match text {
            "display" => Ok(FrameKind::Display),
            "scripted" => Ok(FrameKind::Scripted),
            "recorded" => Ok(FrameKind::Recorded),
            _ => Err(format!(
                "frame kind '{text}': give display, scripted or recorded"
            )),
        }
    }
}

/// What the engine keeps of its display.
#[derive(Default)]
pub(crate) struct DisplayState {
    pub settings: Settings,
    /// Which display frames are drawn, and the display's interval
    /// (`og_present_frame`).
    pub pacer: super::pacing::Pacer,
    pub auto: Option<AutoQuality>,
    /// The kind of frame the host steps: what the presentation's async
    /// stages make it wait for ([`FrameKind`], `crate::present::barrier`).
    pub kind: FrameKind,
    /// Capture-only: what is seen is a probe capture's, and a frame is
    /// drawn only when one needs it ([`set_capture_only`]).
    pub capture_only: bool,
    /// The tick of the last frame drawn.
    pub drawn: Option<u64>,
    /// The render scale and preset steps the last frame drew with.
    pub scale: f32,
    pub step: u8,
    /// The last drawn frame's milliseconds blocked on the display's
    /// swapchain (og-render's `FrameStats::present_wait_us`): the GPU's
    /// time, taken out of the engine's work automatic quality reads.
    pub surface_wait_ms: f64,
    /// The page is fullscreen now, as the host last reported it.
    pub fullscreen: bool,
    /// The power preference the host's GPU adapter was made with (`true`:
    /// low power); `None` where the host made none by preference (a
    /// native run).
    pub booted_low_power: Option<bool>,
    /// The host's mouse (`og.input.setMouse`, `og.input.mouse`).
    pub mouse: Mouse,
}

/// The host's mouse while the pointer is locked: the player's raw-input
/// setting and what the browser granted (IDL `input.MouseInfo`).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Mouse {
    pub raw: bool,
    pub raw_active: bool,
    pub raw_unsupported: bool,
}

impl Default for Mouse {
    fn default() -> Mouse {
        Mouse {
            raw: true,
            raw_active: false,
            raw_unsupported: false,
        }
    }
}

impl DisplayState {
    /// `upscaler`: the frame's under TAA (`None` without), `fsr`: the
    /// device draws FSR 3.1.
    fn bounds(&self, phone: bool, upscaler: Option<Upscaler>, fsr: bool) -> AutoQualityBounds {
        let display = if self.pacer.display_ms() > 0.0 {
            self.pacer.display_ms()
        } else {
            UNKNOWN_DISPLAY_MS
        };
        let fps = self.settings.max_fps(phone);
        let max_scale = self.settings.max_scale();
        AutoQualityBounds {
            max_scale,
            min_scale: self.settings.auto_min_scale.min(max_scale),
            preset_steps: self.settings.auto_preset_steps,
            // A cap faster than the display is the display's interval.
            budget_ms: if fps > 0 {
                (1000.0 / f64::from(fps)).max(display)
            } else {
                display
            },
            upscaler,
            fsr,
        }
    }
}

fn phone(rs: &RenderState) -> bool {
    rs.viewport.as_ref().is_some_and(|v| v.coarse_pointer)
}

/// Before a frame is drawn, after extraction: on a presenting host, the
/// render scale and the preset cap automatic quality chose (or the
/// settings' scale without it). Elsewhere nothing: scale 1, the game's
/// quality.
pub(crate) fn before_render(rs: &mut RenderState) {
    let level = rs.display.settings.cloth_subdivisions;
    rs.scene.objects.cloth_subdivisions = if level == 0 { 2 } else { level };
    // The player's preset replaces the game's quality fields on every host,
    // as RenderSettings' own do; automatic quality's steps cap it below.
    if let Some(q) = rs.display.settings.quality {
        rs.scene.frame.quality = og_render::RenderQuality::preset(q);
    }
    let Some(presents) = rs.backend.as_ref().map(|b| b.presents()) else {
        return;
    };
    if !presents {
        // A shared display may disconnect while the renderer lives on.
        // Drop its timing history and restore native-sized headless draws.
        let d = &mut rs.display;
        d.auto = None;
        d.step = 0;
        if d.scale != 1.0 {
            d.scale = 1.0;
            if let Some(b) = rs.backend.as_mut() {
                b.set_render_scale(1.0);
            }
        }
        return;
    }
    let phone = phone(rs);
    let upscaled = rs.display.settings.auto() && rs.display.kind.displayed();
    let (upscaler, fsr) = match rs
        .backend
        .as_ref()
        .and_then(|b| upscaled.then(|| b.info()).flatten())
    {
        Some(i) => (
            (i.antialias == og_render::Antialias::Taa).then_some(rs.scene.frame.quality.upscaler),
            i.caps.contains(og_render::Caps::COMPUTE),
        ),
        None => (None, false),
    };
    let d = &mut rs.display;
    let (scale, step) = if !d.kind.displayed() {
        (d.settings.max_scale(), 0)
    } else if d.settings.auto() {
        let bounds = d.bounds(phone, upscaler, fsr);
        let auto = d.auto.get_or_insert_with(|| AutoQuality::new(bounds));
        if bounds_moved(auto.bounds(), bounds) {
            auto.set_bounds(bounds);
        }
        (auto.scale(), auto.step())
    } else {
        d.auto = None;
        (d.settings.max_scale(), 0)
    };
    d.scale = scale;
    d.step = step;
    if let Some(preset) = step_preset(step) {
        rs.scene.objects.cloth_subdivisions = rs
            .scene
            .objects
            .cloth_subdivisions
            .min(if step >= 2 { 1 } else { 2 });
        rs.scene.frame.quality = rs.scene.frame.quality.capped(preset);
    }
    if let Some(b) = rs.backend.as_mut() {
        b.set_render_scale(scale);
    }
}

/// After a drawn frame: its interval (ms since the last frame), the
/// engine's work on it and the GPU's time and its upscaler's where
/// measured, for automatic quality.
pub(crate) fn after_frame(
    rs: &mut RenderState,
    interval_ms: f64,
    cpu_ms: f64,
    gpu_ms: Option<f64>,
    upscale_ms: Option<f64>,
) {
    if !rs.display.kind.displayed() || interval_ms <= 0.0 {
        return;
    }
    if let Some(auto) = rs.display.auto.as_mut() {
        auto.sample(FrameSample {
            interval_ms,
            // A frame that waited for the swapchain was waiting for the
            // GPU: counted as work, a GPU-bound frame read as a CPU-bound
            // one that no smaller render scale helps.
            cpu_ms: (cpu_ms - rs.display.surface_wait_ms).max(0.0),
            gpu_ms,
            upscale_ms,
        });
    }
}

/// The frame cap resolved (0: the display's rate), which the pacer keeps.
pub(crate) fn max_fps(rs: &RenderState) -> u32 {
    rs.display.settings.max_fps(phone(rs))
}

/// The kind of frame the host steps from now on ([`FrameKind`]): a
/// script's or a harness's (a scripted run's frame time is its machine's
/// load, so letting automatic quality read it made the same script draw at
/// another render scale from run to run: the web tiers' looks and
/// Meridian, 2026-11-06), one written out (`og render`), or the display's.
/// Host-only; the game API is unchanged.
pub fn set_frame_kind(id: u32, kind: FrameKind) {
    if let Ok(eng) = engine(id) {
        eng.render.borrow_mut().display.kind = kind;
    }
}

/// Capture-only frames (a script's or a harness's run that reads frames
/// only through the probe's captures): a frame steps its ticks and is drawn
/// only when a later capture, or the ticks, need it ([`needs_frame`]). A
/// capture draws its own frames until what they gather has converged, and
/// what the renderer steps by the tick (tracks in grass and snow, cloth,
/// fluids, debris) has missed none, so it shows what one of a run
/// drawing every frame shows. A software renderer draws none between
/// captures: that state then starts again at each. Host-only.
pub fn set_capture_only(id: u32, on: bool) {
    if let Ok(eng) = engine(id) {
        eng.render.borrow_mut().display.capture_only = on;
    }
}

/// Whether nothing is drawn but captures: a capture-only run on a software
/// renderer, whose frames cost more than what they would keep.
pub(crate) fn draws_none(rs: &RenderState) -> bool {
    rs.display.capture_only
        && (rs.backend.as_ref())
            .and_then(|b| b.info())
            .is_some_and(|i| i.software())
}

/// Whether the frame that took `ticks` is drawn: every one, but in a
/// capture-only run ([`set_capture_only`]) only
///
/// - a tenth of a second after the last: tracks, debris and foam catch up
///   on that many ticks ([`og_render::MAX_CATCH_UP`]), and a track pressed
///   at 40 m/s is still one track (its `step_motion`);
/// - at every tick while the renderer simulates cloth, a soft body, a
///   garment or a fluid of the world, or something throws water as it moves
///   through one (`atmosphere::each_tick`);
/// - while something waits for a frame (pipelines, rooms' light, a loading
///   screen), so that it is over at the tick it is over at in a run
///   drawing every one;
/// - while a step to come reads the last frame drawn;
/// - at the tick the clock stands at.
pub(crate) fn needs_frame(eng: &crate::engine::Engine, ticks: u32) -> bool {
    // Asked without waiting for a frame still being drawn beside the ticks.
    if !eng.render.borrow_detached().display.capture_only {
        return true;
    }
    let (last, rate) = {
        let rs = eng.render.borrow();
        if draws_none(&rs) {
            return false;
        }
        if rs.warm_tick || !rs.scene.objects.prepare.is_empty() {
            return true;
        }
        (rs.display.drawn, u64::from(eng.state.borrow().rate))
    };
    let tick = eng.world_ref().map_or(0, |w| w.time().tick);
    let apart = (rate / 10).clamp(1, og_render::MAX_CATCH_UP);
    last.is_none_or(|last| tick < last || tick - last >= apart || (ticks == 0 && tick != last))
        || eng.world_ref().is_ok_and(|w| {
            crate::present::atmosphere::each_tick(&w, &eng.render.borrow_detached().draw.atmo)
        })
        || eng.probe.borrow().reads_frames()
        || crate::present::barrier::busy(eng)
}

/// `og_present_fullscreen`: the host's window went fullscreen or left it
/// (the page's `fullscreenchange`, the desktop window): `DisplayInfo.fullscreen`,
/// and the player's setting follows it, so a player who leaves with Escape
/// finds Fullscreen off on the settings page and the host does not ask for
/// it again.
pub fn set_fullscreen(id: u32, on: bool) {
    if let Ok(eng) = engine(id)
        && let Ok(mut rs) = eng.render.try_borrow_mut()
    {
        rs.display.fullscreen = on;
        rs.display.settings.fullscreen = on;
    }
}

/// The power preference the host's GPU adapter was made with (`true`: low
/// power), at the boot: the settings take it too, so the page reports no
/// restart until the player picks the other.
pub fn set_power_preference(id: u32, low_power: bool) {
    if let Ok(eng) = engine(id)
        && let Ok(mut rs) = eng.render.try_borrow_mut()
    {
        rs.display.booted_low_power = Some(low_power);
        rs.display.settings.low_power = low_power;
    }
}

/// What the browser granted the pointer lock (the web shell's
/// requestPointerLock): raw movement now (`active`), and whether it
/// refused unadjustedMovement (`unsupported`).
pub fn set_mouse_report(id: u32, active: bool, unsupported: bool) {
    if let Ok(eng) = engine(id)
        && let Ok(mut rs) = eng.render.try_borrow_mut()
    {
        rs.display.mouse.raw_active = active;
        rs.display.mouse.raw_unsupported = unsupported;
    }
}

/// What the frame answer tells the page: fullscreen wanted, the power
/// preference for the next load, raw mouse input.
pub(crate) fn page_asks(rs: &RenderState) -> Value {
    json!({
        "fullscreen": rs.display.settings.fullscreen,
        "lowPower": rs.display.settings.low_power,
        "rawMouse": rs.display.mouse.raw,
    })
}

/// Destroy the renderer's device (a test hook: the device-loss checks of
/// the web host, `og_web_lose_device`); the next frame finds it lost and
/// the host makes the renderer again. False without a renderer.
pub fn lose_device(id: u32) -> bool {
    engine(id).is_ok_and(|eng| {
        eng.render
            .try_borrow_mut()
            .is_ok_and(|mut rs| rs.backend.as_mut().is_some_and(|b| b.lose_device()))
    })
}

/// The frames the renderer drew that the GPU has not finished
/// (`RenderBackend::frames_in_flight`; 0 without a renderer): a web
/// harness's frame answers once one is left.
pub fn frames_in_flight(id: u32) -> u32 {
    engine(id).map_or(0, |eng| {
        eng.render
            .try_borrow_mut()
            .ok()
            .and_then(|mut rs| rs.backend.as_mut().map(|b| b.frames_in_flight()))
            .unwrap_or(0)
    })
}

/// The renderer's GPU memory as `GpuMemory`, or null without one.
pub(crate) fn gpu_memory(rs: &RenderState) -> Value {
    gpu(rs).to_json()
}

pub(crate) fn gpu(rs: &RenderState) -> Option<crate::host::wire::GpuMemory> {
    let m = rs.backend.as_ref().and_then(|b| b.gpu_memory())?;
    Some(wire::GpuMemory {
        textures: m.textures as f64,
        meshes: m.meshes as f64,
        render_targets: m.render_targets as f64,
        buffers: m.buffers as f64,
        crowd_atlases: m.crowd_atlases as f64,
        crowd_workspace: m.crowd_workspace as f64,
        total: m.total() as f64,
        parts: (m.parts.iter())
            .map(|&(name, bytes)| wire::GpuMemoryPart {
                name: name.to_string(),
                bytes: bytes as f64,
            })
            .collect(),
    })
}

/// `og.render.setDisplay`.
pub fn og_render_set_display(world: u32, settings: Option<&[u8]>) -> Result<(), String> {
    let r = (|| -> Result<(), String> {
        let eng = engine(world)?;
        let mut rs = eng
            .render
            .try_borrow_mut()
            .map_err(|_| "the renderer is busy drawing".to_string())?;
        let s = Settings::parse(settings, &rs.display.settings)?;
        rs.display.settings = s;
        Ok(())
    })();
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

/// `og.render.resetDisplay`: every setting back to its default.
pub fn og_render_reset_display(world: u32) -> Result<(), String> {
    let r = engine(world).and_then(|eng| {
        let mut rs = eng
            .render
            .try_borrow_mut()
            .map_err(|_| "the renderer is busy drawing".to_string())?;
        rs.display.settings = Settings::default();
        Ok(())
    });
    match r {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

/// `og.render.display`.
pub fn og_render_display(world: u32) -> Option<wire::DisplayInfo> {
    let eng = engine(world).ok()?;
    let rs = eng.render.try_borrow().ok()?;
    let d = &rs.display;
    let presenting = rs.backend.as_ref().is_some_and(|b| b.presents());
    let (w, h) = rs.backend.as_ref().map_or((0, 0), |b| b.scene_size());
    Some(wire::DisplayInfo {
        settings: d.settings.wire(),
        presenting,
        max_fps: max_fps(&rs),
        display_hz: if d.pacer.display_ms() > 0.0 {
            (1000.0 / d.pacer.display_ms()) as f32
        } else {
            0.0
        },
        render_scale: if presenting { d.scale } else { 1.0 },
        preset_steps: if presenting { u32::from(d.step) } else { 0 },
        scene_width: w,
        scene_height: h,
        frame_ms: d.auto.as_ref().map_or(0.0, |a| a.cost_ms()) as f32,
        device_losses: rs.backend.as_ref().map_or(0, |b| b.device_losses()),
        gpu: gpu(&rs),
        vsync: rs.backend.as_ref().is_some_and(|b| b.vsync()),
        fullscreen: d.fullscreen,
        power_preference: power(d.booted_low_power.unwrap_or(false)),
        restart_needed: d
            .booted_low_power
            .is_some_and(|b| b != d.settings.low_power),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::RenderBackend;
    use og_render::{RenderScene, RgbaImage};
    use std::cell::Cell;
    use std::rc::Rc;

    struct Window {
        connected: Rc<Cell<bool>>,
        scale: Rc<Cell<f32>>,
    }

    impl RenderBackend for Window {
        fn tier(&self) -> String {
            "dx12".into()
        }
        fn size(&self) -> (u32, u32) {
            (1920, 1080)
        }
        fn presents(&self) -> bool {
            self.connected.get()
        }
        fn set_render_scale(&mut self, scale: f32) {
            self.scale.set(scale);
        }
        fn render(&mut self, _: &RenderScene) -> Result<(), String> {
            unreachable!()
        }
        fn capture(&mut self, _: &RenderScene, _: u32, _: u32) -> Option<RgbaImage> {
            None
        }
    }

    #[test]
    fn scale_tracks_the_display_without_leaking_into_headless_frames() {
        let connected = Rc::new(Cell::new(false));
        let scale = Rc::new(Cell::new(1.0));
        let mut rs = RenderState::new(json!({}));
        rs.backend = Some(Box::new(Window {
            connected: connected.clone(),
            scale: scale.clone(),
        }));
        rs.display.kind = FrameKind::Display;
        rs.display.settings.render_scale = 0.75;
        rs.display.settings.auto_quality = false;
        before_render(&mut rs);
        assert_eq!(scale.get(), 1.0);
        connected.set(true);
        before_render(&mut rs);
        assert_eq!(scale.get(), 0.75);
        rs.display.settings.auto_quality = true;
        before_render(&mut rs);
        assert!(rs.display.auto.is_some());
        connected.set(false);
        before_render(&mut rs);
        assert_eq!(scale.get(), 1.0);
        assert!(rs.display.auto.is_none());
        assert_eq!(rs.display.step, 0);
        connected.set(true);
        rs.display.settings.auto_quality = false;
        before_render(&mut rs);
        assert_eq!(scale.get(), 0.75);
    }
}
