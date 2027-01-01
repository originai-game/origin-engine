//! The engine modules mounted on every world beyond the core, as `hello`
//! lists them in `modules`: physics (og-physics), audio (og-audio) and the
//! UI (og-ui), with the binding symbols of the IDL's `physics` and `ui`
//! modules. Audio has no symbols: game code drives it through its
//! components, and the hosts' sinks read the command stream.
//!
//! The schedule a world gets, in order:
//!
//! 1. `og.physics.queries`: initializes the live simulation once, so `og.physics.castRay`
//!    and friends answer from inside the game's systems;
//! 2. `og.ui.begin`: opens the UI frame from `og.Input` and the viewport;
//! 3. the game's update systems (declaration order, then `after`/`before`);
//! 4. `og.physics`: steps the simulation and writes the dynamic bodies back;
//! 5. the game's late systems (`SystemDesc.phase`), which read the stepped
//!    world: the camera controllers and what follows a body;
//! 6. `og.camera`, then `og.ui.end`: reads the stepped world and lays out anchored UI;
//! 7. `og.ui.sound`: starts a voice for each UI event of the tick;
//! 8. `og.audio`: turns the tick's AudioSource changes into commands.
//!
//! The UI's interaction state is the `og.ui` state block, so snapshots and
//! the world hash carry it with the physics world (`og.physics`) and the
//! audio stream (its resources).

mod ui_config;
pub use ui_config::og_ui_configure;
pub(crate) use ui_config::{UiSettings, settings};
mod ui_desc;
mod ui_frame;
pub(crate) use ui_desc::{UiAnswers, sync_frame_header_revs};
pub use ui_desc::{
    og_ui_frame_cursor, og_ui_frame_direction, og_ui_frame_pointer, og_ui_frame_theme,
    og_ui_frame_viewport, og_ui_has_icon, og_ui_node_rect, og_ui_seconds, og_ui_theme,
    og_ui_viewport,
};
pub(crate) use ui_frame::{UiFrame, unit_of, with_frame};
mod widgets;
pub(crate) use widgets::emit;
mod game_widgets;
use crate::{present::extract, world::assets};
pub use game_widgets::{
    og_ui_feedback, og_ui_preview_viewport, og_ui_set_haptics, og_ui_set_virtual_cursor,
    og_ui_tick, og_ui_virtual_cursor,
};

pub(crate) mod docs;
/// The tick's camera and anchored entities the UI reads.
pub(crate) mod ui_world;

use crate::engine::{Engine, engine, running};
use crate::host::wire;
use og_core::glam::Vec3;
use og_ecs::{Entity, SystemDesc, World};
use og_physics::{
    MeshDesc, OverlapDesc, Physics, PhysicsQuery, PhysicsSystem, QueryFilter, RaycastDesc,
    ShapeCastDesc, ShapeDesc,
};
use og_ui::icons::IconAtlas;
use og_ui_model::{Insets, Viewport};
use serde_json::json;
use std::cell::Cell;

/// The system that opens the UI frame, before the game's systems.
pub const UI_BEGIN: &str = "og.ui.begin";
/// The system that closes and lays out the UI frame, after them.
pub const UI_END: &str = "og.ui.end";
/// The system that plays the UI's event sounds (before og.audio, so they
/// start in the tick of their input).
pub const UI_SOUND: &str = "og.ui.sound";

thread_local! {
    /// The engine whose UI frame is open (between `og.ui.begin` and `og.ui.end`).
    static BUILDING: Cell<Option<u32>> = const { Cell::new(None) };
    /// The engine whose UI frame was opened last: where a call outside a
    /// frame logs its warning.
    static LAST: Cell<Option<u32>> = const { Cell::new(None) };
}

fn err(e: og_core::Error) -> String {
    e.reason().to_string()
}

/// What the modules hand the engine for one world.
pub(crate) struct Mounted {
    pub physics: PhysicsSystem,
    pub audio: og_audio::AudioLink,
    /// The world's gameplay actions (og-input's action map, og.input.*).
    pub actions: og_input::SharedActions,
    /// Pre-tick host input router bridging UI snapshots and simulation deltas.
    pub input_router: crate::host::input_router::SharedInputRouter,
}

/// The modules' systems that run before the game's: physics' one-time
/// initialization, pre-tick host input routing, action sampling, and UI begin.
pub(crate) fn mount_front(
    world: &mut World,
    engine_id: u32,
    profile: u32,
    input_router: crate::host::input_router::SharedInputRouter,
) -> Result<(PhysicsSystem, og_input::SharedActions), String> {
    world
        .add_system(
            SystemDesc::new("og.input.intents").read::<og_input::PauseIntent>(),
            |ctx| {
                for intent in ctx.events::<og_input::PauseIntent>()? {
                    ctx.set_time_scale(intent.scale)?;
                }
                Ok(())
            },
        )
        .map_err(err)?;
    let physics = PhysicsSystem::register(
        world,
        Physics {
            profile,
            ..Physics::default()
        },
    )
    .map_err(err)?;
    physics.set_mesh_source(Some(std::sync::Arc::new(move |h| {
        geometry_mesh(engine_id, h)
    })));
    let (desc, run) = physics.query_system();
    world.add_system(desc, run).map_err(err)?;
    // Pre-tick host input routing: converts previous frame's UiInputSnapshot
    // touch zones + presentation pointers into 16B Q15 NormalizedVirtualActions
    // for og-input::ActionMap before og.input.actions samples.
    let actions: og_input::SharedActions = Default::default();
    let route_actions = actions.clone();
    let route_router = input_router.clone();
    world
        .add_system(SystemDesc::new("og.host.input_router"), move |_ctx| {
            let coarse = viewport_of(engine_id).coarse_pointer;
            let delta = {
                let mut router = crate::host::input_router::lock(&route_router);
                router.set_surface(og_input::InputSurface::from_coarse(coarse));
                router.resolve_pre_tick()
            };
            let mut map = og_input::actions::lock(&route_actions);
            map.set_surface(delta.surface);
            map.set_virtual_actions(delta.virtual_actions);
            map.set_ui_device(delta.device);
            Ok(())
        })
        .map_err(err)?;
    // Gameplay actions, read deterministically from og.Input/Pointers/Gamepad
    // and pre-tick NormalizedVirtualActions (zero viewport/UI callbacks).
    og_input::install(world, actions.clone()).map_err(err)?;
    let feed = actions.clone();
    let ui_router = input_router;
    world
        .add_system(
            SystemDesc::new(UI_BEGIN)
                .read::<og_input::Input>()
                .read::<og_input::Gamepad>()
                .read::<og_input::Pointers>()
                .read::<og_input::TextInput>()
                .read::<og_input::A11yAction>(),
            move |ctx| {
                let pad = ctx.resource::<og_input::Gamepad>().ok().map(|g| *g);
                let input = crate::host::input_router::lock(&ui_router)
                    .build_ui_frame(pad.as_ref(), og_input::actions::lock(&feed).feed());
                let viewport = viewport_of(engine_id);
                ui_frame::record(engine_id, &input, viewport, &ctx.time());
                BUILDING.with(|b| b.set(Some(engine_id)));
                LAST.with(|l| l.set(Some(engine_id)));
                Ok(())
            },
        )
        .map_err(err)?;
    Ok((physics, actions))
}

/// The modules' systems that run after the game's update systems: the
/// physics step, then the game's late systems (`late` schedules them), the
/// camera, the UI's end and audio. UI state belongs to the presentation
/// checkpoint.
#[allow(clippy::too_many_arguments)]
pub(crate) fn mount_back(
    world: &mut World,
    engine_id: u32,
    physics: PhysicsSystem,
    link: Option<og_audio::AudioLink>,
    actions: og_input::SharedActions,
    input_router: crate::host::input_router::SharedInputRouter,
    feel: &crate::present::feel::Feel,
    feel_records: &crate::present::feel::Records,
    late: impl FnOnce(&mut World) -> Result<(), String>,
) -> Result<Mounted, String> {
    crate::bind::physics_ext::schedule_ragdoll_targets(world, engine_id, &physics)?;
    crate::bind::garment::schedule(world, engine_id, &physics)?;
    crate::bind::physics_ext::schedule_env(world, engine_id, &physics)?;
    physics
        .schedule_with_river_drag(world, move |drag| {
            if let Ok(eng) = engine(engine_id) {
                eng.modules.water.react(drag);
            }
        })
        .map_err(err)?;
    let reads = crate::bind::physics_ext::env_reads(world);
    crate::bind::weathered::schedule(world, engine_id, &physics, reads)?;
    late(world)?;
    crate::present::feel::install_camera(world, engine_id, feel, feel_records, &physics)?;
    let feed = ui_world::Feed::of(world);
    let router_back = input_router.clone();
    world
        .add_system(
            feed.desc(UI_END).write::<og_input::PauseIntent>(),
            move |ctx| {
                let t = ctx.time();
                let end = UiEnd {
                    seconds: t.seconds(t.tick + 1) + held_seconds(engine_id),
                    tick: t.tick,
                    rate: t.rate,
                };
                end_ui(
                    engine_id,
                    &router_back,
                    end,
                    |vp| feed.view(|id| ctx.resource_bytes(id).ok(), vp),
                    &|bits| {
                        ui_world::position(bits, |e| {
                            ctx.is_alive(e).then(|| ctx.matrix_world(e).ok()).flatten()
                        })
                    },
                );
                Ok(())
            },
        )
        .map_err(err)?;
    // Queue feedback before og.audio publishes this tick's packet. The
    // mixer receives it after hashing the simulation stream, with no ECS voice.
    let modal_ducked = std::sync::atomic::AtomicBool::new(false);
    world
        .add_system(SystemDesc::new(UI_SOUND), move |ctx| {
            // The TSX UI's controls and og.ui.feedback play the pack's sounds.
            let (next, shakes, modal_now) = engine(engine_id)
                .ok()
                .and_then(|eng| {
                    eng.render
                        .borrow_mut_detached()
                        .ui
                        .as_mut()
                        .map(|n| (n.take_sounds(), n.take_shakes(), n.has_modal()))
                })
                .unwrap_or_default();
            // An `<Effect>`'s shakes go strictly into CameraPresentation (outside ECS / world_hash).
            if !shakes.is_empty()
                && let Some(feel) = engine(engine_id)
                    .ok()
                    .and_then(|eng| eng.state.borrow().feel.clone())
            {
                crate::bind::vfx::lock(&feel.camera_presentation).extend_ops(
                    shakes
                        .into_iter()
                        .map(crate::present::feel::CameraOp::Shake),
                );
            }
            let Some(link) = og_audio::link(engine_id) else {
                return Ok(());
            };
            if modal_ducked.swap(modal_now, std::sync::atomic::Ordering::Relaxed) != modal_now {
                link.set_ui_duck(ctx.time().tick, modal_now);
            }
            for og_ui::tree::Play {
                sound,
                volume,
                pitch,
                pan,
                lowpass,
            } in next
            {
                if sound == 0 {
                    continue;
                }
                if let Err(reason) =
                    link.play_feedback(ctx.time().tick, sound, volume, pitch, pan, lowpass)
                {
                    note_warnings(engine_id, ctx.time().tick, vec![reason]);
                }
            }
            Ok(())
        })
        .map_err(err)?;
    let audio = og_audio::install(
        world,
        &og_audio::AudioDesc {
            link,
            occluder: Some(crate::bind::agents::occluder(&physics)),
            // In a room the camera is each peer's own (og.Camera is session state).
            shared: Some(std::sync::Arc::new(move || {
                crate::bind::net::session_running(engine_id)
            })),
            ..og_audio::AudioDesc::default()
        },
    )
    .map_err(err)?;
    // The sounds' QOA frames are decoded beside the tick: natively on the
    // bank's own thread, on the web by the host's decoder Worker
    // (og-audio's `decode.rs`). Once per bank: a reload keeps the old one.
    #[cfg(not(target_arch = "wasm32"))]
    audio.bank().start_decode_thread();
    Ok(Mounted {
        physics,
        audio,
        actions,
        input_router,
    })
}

/// The moment a [`end_ui`] presents.
struct UiEnd {
    /// Motion's clock: the tick's end, unscaled (a paused game's menus still
    /// move), never the wall clock.
    seconds: f64,
    tick: u64,
    rate: u32,
}

/// How long the loading screen has held the clock in all, which the UI's goes
/// on by ([`cover_ui`]); 0 in a script's run, which it never holds.
fn held_seconds(id: u32) -> f64 {
    engine(id).map_or(0.0, |eng| eng.state.borrow().ui_held_ms / 1000.0)
}

/// The UI takes its frame's input, lays out and paints. `view` answers the
/// camera anchored elements project with, `position` where an entity is.
/// The scene is only read, so a frame being drawn is not waited for.
fn end_ui(
    engine_id: u32,
    router: &crate::host::input_router::SharedInputRouter,
    end: UiEnd,
    view: impl FnOnce(&Viewport) -> Option<og_ui::view::WorldView>,
    position: &dyn Fn(u64) -> Option<og_core::glam::Vec3>,
) {
    if let Ok(eng) = engine(engine_id) {
        crate::bind::i18n::ensure_packs(&eng);
    }
    BUILDING.with(|b| b.set(None));
    // The pack's images load once the core draws.
    crate::present::ui::pack_images(engine_id);
    let (mut warnings, mut missing) = (Vec::new(), Vec::new());
    if let Some(eng) = engine(engine_id)
        .ok()
        .filter(|e| e.render.borrow_detached().ui.is_some())
        && let rs = &mut *eng.render.try_borrow_inputs().expect("render state")
        && let crate::present::extract::RenderState {
            ui: Some(next),
            ui_draw,
            ui_faces,
            ui_icons,
            textures,
            decoded,
            geo,
            scene,
            models,
            geometries,
            fx,
            backend,
            pending_frame,
            ..
        } = rs
    {
        let scene = crate::present::extract::inputs(scene, backend, pending_frame);
        // Apply visual-only touch zone feedback from HostInputRouter.
        next.sync_materials(ui_draw, scene);
        {
            let router = crate::host::input_router::lock(router);
            next.apply_zone_feedback(router.zone_feedback());
        }
        // The tick's camera and anchored entities.
        let view = view(&eng.state.borrow().ui_frame.viewport());
        let glyphs = scene.ui.glyphs.clone();
        let mut atlas = glyphs.lock().unwrap_or_else(|e| e.into_inner());
        warnings = next.end(
            engine_id,
            (ui_faces, &mut atlas, ui_icons),
            view,
            (textures, &|h| {
                decoded.queued_size(h).or_else(|| scene.texture_size(h))
            }),
            (end.seconds, end.tick),
            end.rate.max(1),
            // What an `<Effect>` plays, by the handle the game
            // holds: og.load.vfx's effect, or og.load.emitter's
            // emitter as an effect of that one element.
            &|handle| {
                crate::bind::vfx::ui_effect(
                    &eng,
                    handle,
                    &|h| scene.emitter(h).cloned(),
                    &|h| scene.effect_material(h).cloned(),
                    &|i| textures.get(i).map(|t| t.to_bits()),
                )
                .or_else(|| {
                    crate::world::assets::index_of(handle)
                        .and_then(|i| fx.emitters.get(i))
                        .and_then(|h| scene.emitter(*h))
                        .map(og_ui::tree::EffectSource::of)
                })
            },
            &crate::author::probe::now_ms,
            Some(position),
            // What hides an anchored node with `occlusion`:
            // the meshes drawn as the tick started.
            &mut |from, to, skip| {
                crate::present::geometry::blocked(geo, scene, models, geometries, (from, to), skip)
            },
        );
        missing = next.take_missing();
        // Export fresh read-only UiInputSnapshot for next frame's
        // Pre-Tick HostInputRouter (never touches og-input directly).
        let snapshot = next.export_input_snapshot();
        next.publish_frame_header(engine_id, &snapshot);
        crate::host::input_router::lock(router).update_snapshot(snapshot);
    }
    ui_desc::sync_frame_header_revs(engine_id);
    if !warnings.is_empty() {
        note_warnings(engine_id, end.tick, warnings);
    }
    // The characters the frame's texts draw that their faces lack,
    // found by the core on the CPU: the same with a renderer or none.
    // A character an installed font pack covers loads that pack
    // instead: it draws from the next frame.
    if let Ok(eng) = engine(engine_id) {
        crate::bind::i18n::frame_missed(&eng, &missing);
    }
    if !missing.is_empty()
        && let Ok(eng) = engine(engine_id)
    {
        let missing = crate::bind::i18n::resolve_missing_chars(&eng, missing);
        crate::present::faces::warn_undrawn(&eng, end.tick, &missing);
    }
}

/// The UI of a paused game whose inspector is open. No tick ends, so its
/// panel would neither paint nor take a click: this presents the tree at the
/// last tick's time with the input `takes` leaves of the frame's. What was
/// for the game's own UI is dropped, as its clock stands still.
#[cfg(not(feature = "publish"))]
pub(crate) fn paused_ui(eng: &Engine, takes: impl FnOnce(&mut og_input::frame::InputFrame)) {
    let Some(router) = eng.state.borrow().input_router.clone() else {
        return;
    };
    let mut input = {
        let mut router = crate::host::input_router::lock(&router);
        let input = router.build_ui_frame(None, Vec::new());
        router.end_tick();
        input
    };
    takes(&mut input);
    still_ui(eng, input);
}

/// The UI of a frame the loading screen holds the clock for: its motion goes
/// on with real time, and it takes the presses the game does not get
/// (`HostInputRouter::cover`). What was held stays added to the UI's clock, so
/// it never goes back.
pub(crate) fn cover_ui(eng: &Engine, elapsed_ms: f64) {
    let Some(router) = eng.state.borrow().input_router.clone() else {
        return;
    };
    eng.state.borrow_mut().ui_held_ms += elapsed_ms.clamp(0.0, crate::present::loading::FRAME_MS);
    let input = {
        let mut router = crate::host::input_router::lock(&router);
        let input = router.build_ui_frame(None, Vec::new());
        router.end_tick();
        input
    };
    still_ui(eng, input);
}

/// A frame drawn while the clock stands before play began (the page's play
/// gate): no tick ends to paint the UI again, so what of the default UI
/// landed since the last one (its icons, the input glyphs) is painted here.
pub(crate) fn landed_ui(eng: &Engine) {
    crate::present::ui::pack_images(eng.id);
    let outdated = eng
        .render
        .borrow_detached()
        .ui
        .as_ref()
        .is_some_and(|ui| ui.outdated());
    if outdated {
        still_ui(eng, Default::default());
    }
}

/// The UI presented between ticks, at the last tick's time, with `input`.
fn still_ui(eng: &Engine, input: og_input::frame::InputFrame) {
    let Some(router) = eng.state.borrow().input_router.clone() else {
        return;
    };
    let Ok(world) = eng.world_ref() else { return };
    let css = viewport_of(eng.id);
    let unit = unit_of(eng, &css);
    {
        let frame = &mut eng.state.borrow_mut().ui_frame;
        (frame.css, frame.unit, frame.input) = (css, unit, input.zoomed(unit));
    }
    let still = |on: bool| {
        if let Some(ui) = eng.render.borrow_mut_detached().ui.as_mut() {
            ui.still = on;
            if !on {
                // Played now, or not at all: the next tick's are its own.
                ui.take_sounds();
                ui.take_shakes();
            }
        }
    };
    let t = world.time();
    let end = UiEnd {
        seconds: t.seconds(t.tick) + held_seconds(eng.id),
        tick: t.tick.saturating_sub(1),
        rate: t.rate,
    };
    let feed = ui_world::Feed::of(&world);
    still(true);
    end_ui(
        eng.id,
        &router,
        end,
        |vp| feed.view(|id| world.resource_bytes(id).ok(), vp),
        &|bits| {
            ui_world::position(bits, |e| {
                world
                    .is_alive(e)
                    .then(|| world.matrix_world(e).ok())
                    .flatten()
            })
        },
    );
    still(false);
}

/// A tick that failed between begin and end leaves no frame open.
pub(crate) fn end_of_ticks() {
    BUILDING.with(|b| b.set(None));
}

fn note_warnings(engine_id: u32, tick: u64, warnings: Vec<String>) {
    let Ok(eng) = engine(engine_id) else { return };
    let Ok(mut st) = eng.state.try_borrow_mut() else {
        return;
    };
    for w in warnings {
        let text = if w.starts_with("og.ui: ") {
            w
        } else {
            format!("og.ui: {w}")
        };
        if st.ui_warned.insert(text.clone()) {
            st.log
                .push(json!({ "tick": tick, "warning": true, "text": text }));
        }
    }
}

// ── the viewport ────────────────────────────────────────────────────────────

/// The play surface an engine's UI lays out in: what the host set with
/// [`set_viewport`], else the render target at 1 CSS pixel per device
/// pixel, else 1280×720; a native host (which sets none) on macOS edits
/// text with the Mac's keys ([`native_keys`]). A `cover` command's
/// rectangle ([`set_cover`]) is its `covered`, whichever of these it is,
/// and the renderer's surface its gamut and range.
pub(crate) fn viewport_of(engine_id: u32) -> Viewport {
    let Ok(eng) = engine(engine_id) else {
        return preview_of(engine_id).unwrap_or_else(|| native_keys(Viewport::default()));
    };
    let Ok(rs) = eng.render.try_borrow_frame() else {
        return preview_of(engine_id).unwrap_or_else(|| native_keys(Viewport::default()));
    };
    let inputs = rs.submitted_frame();
    let mut v = preview_of(engine_id).or(rs.viewport).unwrap_or_else(|| {
        let size = inputs
            .map(|f| f.size)
            .or_else(|| rs.backend.as_ref().map(|b| b.size()));
        native_keys(match size {
            Some((w, h)) if w > 0 && h > 0 => Viewport::new(w as f32, h as f32),
            _ => Viewport::default(),
        })
    });
    if let Some(c) = rs.cover {
        v.covered = c;
    }
    // The UI's colours and `color-gamut`/`dynamic-range` follow what the
    // attached renderer's surface presents, on either host.
    if let Some(frame) = inputs {
        v.wide_gamut = frame.wide_gamut;
        v.high_range = frame.hdr;
    } else if let Some(info) = rs.backend.as_ref().and_then(|b| b.info()) {
        v.wide_gamut = info.wide_gamut;
        v.high_range = info.hdr;
    }
    v
}

/// The command channel's `cover:<x>,<y>,<width>,<height>` (CSS pixels) or
/// `cover:none`: where a host's own control covers the play surface
/// (`Viewport.covered`), kept over whatever the host reports until
/// cleared. A native run has no shell, so a playtest the published page
/// is held to covers the page's Back (12, 12, 40 by 40 on a desktop page)
/// and its frames lay out as the page's do.
// A publish build registers no command, so nothing reaches it there.
#[cfg_attr(feature = "publish", allow(dead_code))]
pub(crate) fn set_cover(engine_id: u32, args: &[String]) -> Result<(), String> {
    let arg = args
        .first()
        .filter(|a| !a.is_empty())
        .ok_or("write cover:<x>,<y>,<width>,<height> (CSS pixels, such as cover:12,12,40,40) or cover:none")?;
    let cover = if arg == "none" {
        None
    } else {
        let n: Vec<f32> = arg
            .split(',')
            .map(|s| s.trim().parse::<f32>().ok().filter(|x| x.is_finite() && *x >= 0.0))
            .collect::<Option<_>>()
            .filter(|n: &Vec<f32>| n.len() == 4)
            .ok_or_else(|| format!("cover:{arg}: write four numbers, x,y,width,height in CSS pixels (such as 12,12,40,40), or none"))?;
        Some(og_ui_model::Rect::new(n[0], n[1], n[2], n[3]))
    };
    engine(engine_id)?.render.borrow_mut().cover = cover;
    Ok(())
}

/// A native host's viewport takes the platform's editing keys: on macOS
/// Command takes the shortcuts and Option the words, as a Mac text field
/// does (`Viewport.macKeys`); elsewhere Control. The web host says which
/// with [`set_viewport`] (the browser's platform), so this is the native
/// hosts' alone.
pub(crate) fn native_keys(v: Viewport) -> Viewport {
    Viewport {
        mac_keys: cfg!(target_os = "macos"),
        ..v
    }
}

/// The host's play surface: CSS pixels, device pixels per CSS pixel, the
/// safe area, the small and large viewports (`smallWidth`…`largeHeight`,
/// the page's with the browser's controls shown and hidden), the pointer kind, the page's motion, contrast and
/// transparency preferences and whether text controls take macOS's keys. The web host calls it when the canvas
/// is sized; native hosts take the render target's size.
pub fn set_viewport(engine_id: u32, w: wire::Viewport) -> Result<(), String> {
    let eng = engine(engine_id)?;
    let s = w.safe_area;
    let c = w.covered.unwrap_or_default();
    let v = Viewport {
        width: w.width.max(1.0),
        height: w.height.max(1.0),
        dpr: w.dpr,
        safe_area: Insets {
            left: s.left,
            top: s.top,
            right: s.right,
            bottom: s.bottom,
        },
        small: [w.small_width.unwrap_or(0.0), w.small_height.unwrap_or(0.0)],
        large: [w.large_width.unwrap_or(0.0), w.large_height.unwrap_or(0.0)],
        coarse_pointer: w.coarse_pointer,
        reduced_motion: w.reduced_motion.unwrap_or(false),
        high_contrast: w.high_contrast.unwrap_or(false),
        reduced_transparency: false,
        mac_keys: cfg!(target_os = "macos"),
        covered: og_ui_model::Rect::new(c.x, c.y, c.width, c.height),
        // The renderer's surface says (viewport_of).
        wide_gamut: false,
        high_range: false,
    };
    eng.render.borrow_mut().viewport = Some(v);
    Ok(())
}

// ── physics ─────────────────────────────────────────────────────────────────

/// og-physics' filter for a QueryFilter; an `exclude` of 0 names no entity.
pub(crate) fn filter(f: wire::QueryFilter) -> Result<QueryFilter, String> {
    let exclude = match f.exclude {
        Some(0) => return Err("filter.exclude: 0 is not an entity".into()),
        e => e.map(Entity::from_bits),
    };
    Ok(QueryFilter {
        mask: f.mask,
        include_sensors: f.include_sensors,
        exclude,
        kind_flags: f.kind_flags,
    })
}

fn shape(s: wire::ShapeDesc) -> ShapeDesc {
    ShapeDesc {
        shape: s.shape as u32,
        size: s.size,
        radius: s.radius,
        height: s.height,
        mesh: s.mesh,
    }
}

/// The one live simulation, initialized before gameplay: before physics
/// the tick-start state, after physics and between ticks the last step.
pub(crate) fn query(world: u32) -> Result<PhysicsQuery, String> {
    let eng = engine(world)?;
    let physics = eng
        .state
        .borrow()
        .physics
        .clone()
        .ok_or("this engine has no physics")?;
    if running(world).is_some() {
        return physics.tick_query().map_err(err);
    }
    physics.query(&*eng.world_ref()?).map_err(err)
}

fn raycast_hit(h: og_physics::RaycastHit) -> wire::RaycastHit {
    wire::RaycastHit {
        feature_kind: h.feature.0,
        feature_index: h.feature.1,
        entity: h.entity.to_bits(),
        body: h.body.to_bits(),
        point: h.point,
        normal: h.normal,
        distance: h.distance,
        surface_tag: h.surface_tag,
    }
}

fn raycast(query: &PhysicsQuery, d: wire::RaycastDesc) -> Result<Option<wire::RaycastHit>, String> {
    let desc = RaycastDesc {
        origin: d.origin,
        direction: d.direction,
        max_distance: d.max_distance,
        solid: d.solid,
        filter: filter(d.filter)?,
    };
    let hit = query.raycast(&desc).map_err(err)?;
    Ok(hit.map(raycast_hit))
}

/// Each of `casts` against one view of the colliders, in order; the first
/// refused refuses them all, by its place.
fn each<D, H>(
    world: u32,
    what: &str,
    casts: Vec<D>,
    cast: impl Fn(&PhysicsQuery, D) -> Result<H, String>,
) -> Result<Vec<H>, String> {
    let query = query(world)?;
    casts
        .into_iter()
        .enumerate()
        .map(|(i, d)| cast(&query, d).map_err(|e| format!("{what} {i}: {e}")))
        .collect()
}

pub fn og_physics_raycast(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<Option<wire::RaycastHit>, String> {
    let d = wire::decode(desc, "desc")?;
    raycast(&query(world)?, d)
}

pub fn og_physics_raycasts(
    world: u32,
    rays: &[u8],
) -> Result<Vec<Option<wire::RaycastHit>>, String> {
    each(world, "ray", wire::decode(Some(rays), "rays")?, raycast)
}

pub fn og_physics_raycast_all(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<Vec<wire::RaycastHit>, String> {
    let d: wire::RaycastAllDesc = wire::decode(desc, "desc")?;
    let ray = RaycastDesc {
        origin: d.origin,
        direction: d.direction,
        max_distance: d.max_distance,
        solid: d.solid,
        filter: filter(d.filter)?,
    };
    let max_hits = d.max_hits;
    let hits = query(world)?
        .raycast_all(&og_physics::RaycastAllDesc { ray, max_hits })
        .map_err(err)?;
    Ok(hits.into_iter().map(raycast_hit).collect())
}

pub fn og_physics_project_point(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<std::option::Option<crate::host::wire::PointProjection>, String> {
    (|| -> Result<_, String> {
        let d: wire::ProjectPointDesc = wire::decode(desc, "desc")?;
        let desc = og_physics::ProjectPointDesc {
            point: d.point,
            max_distance: d.max_distance,
            solid: d.solid,
            filter: filter(d.filter)?,
        };
        let p = query(world)?.project_point(&desc).map_err(err)?;
        Ok(p.map(|p| wire::PointProjection {
            entity: p.entity.to_bits(),
            body: p.body.to_bits(),
            point: p.point,
            normal: p.normal,
            distance: p.distance,
            inside: p.inside,
            surface_tag: p.surface_tag,
        }))
    })()
}

pub fn og_physics_cast_motion(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<Option<wire::MotionCastHit>, String> {
    let d: wire::MotionCastDesc = wire::decode(desc, "desc")?;
    let hit = query(world)?
        .motion_cast(&og_physics::MotionCastDesc {
            shape: shape(d.shape),
            position: d.position,
            rotation: d.quaternion,
            pivot: d.pivot,
            linear: d.linear,
            angular: d.angular,
            filter: filter(d.filter)?,
        })
        .map_err(err)?;
    Ok(hit.map(|h| wire::MotionCastHit {
        entity: h.entity.to_bits(),
        body: h.body.to_bits(),
        fraction: h.fraction,
        point: h.point,
        normal: h.normal,
        surface_tag: h.surface_tag,
    }))
}

pub fn og_physics_pid_correction(
    world: u32,
    entity: f64,
    desc: Option<&[u8]>,
) -> Result<Option<wire::PidCorrection>, String> {
    if entity.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&entity) {
        return Err(format!("{entity} is not an entity"));
    }
    let d: wire::PidDesc = wire::decode(desc, "desc")?;
    let result = query(world)?
        .pid_correction(
            Entity::from_bits(entity as u64),
            &og_physics::PidDesc {
                position: d.position,
                rotation: d.quaternion,
                linear: d.linear,
                angular: d.angular,
                dt: d.dt,
                kp: d.kp,
                ki: d.ki,
                kd: d.kd,
                linear_integral: d.linear_integral,
                angular_integral: d.angular_integral,
            },
        )
        .map_err(err)?;
    Ok(result.map(|r| wire::PidCorrection {
        linear: r.linear,
        angular: r.angular,
        linear_integral: r.linear_integral,
        angular_integral: r.angular_integral,
    }))
}

fn shape_cast_hit(h: og_physics::ShapeCastHit) -> wire::ShapeCastHit {
    wire::ShapeCastHit {
        entity: h.entity.to_bits(),
        body: h.body.to_bits(),
        distance: h.distance,
        point: h.point,
        normal: h.normal,
        surface_tag: h.surface_tag,
    }
}

fn shape_cast(
    query: &PhysicsQuery,
    d: wire::ShapeCastDesc,
) -> Result<Option<wire::ShapeCastHit>, String> {
    let desc = ShapeCastDesc {
        shape: shape(d.shape),
        position: d.position,
        rotation: d.quaternion,
        direction: d.direction,
        max_distance: d.max_distance,
        filter: filter(d.filter)?,
    };
    let hit = query.shape_cast(&desc).map_err(err)?;
    Ok(hit.map(shape_cast_hit))
}

pub fn og_physics_shape_cast(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<Option<wire::ShapeCastHit>, String> {
    let d = wire::decode(desc, "desc")?;
    shape_cast(&query(world)?, d)
}

pub fn og_physics_shape_casts(
    world: u32,
    casts: &[u8],
) -> Result<Vec<Option<wire::ShapeCastHit>>, String> {
    each(
        world,
        "cast",
        wire::decode(Some(casts), "casts")?,
        shape_cast,
    )
}

pub fn og_physics_shape_cast_all(
    world: u32,
    desc: Option<&[u8]>,
) -> Result<Vec<crate::host::wire::ShapeCastHit>, String> {
    (|| -> Result<_, String> {
        let d: wire::ShapeCastAllDesc = wire::decode(desc, "desc")?;
        let cast = ShapeCastDesc {
            shape: shape(d.shape),
            position: d.position,
            rotation: d.quaternion,
            direction: d.direction,
            max_distance: d.max_distance,
            filter: filter(d.filter)?,
        };
        let hits = query(world)?
            .shape_cast_all(&og_physics::ShapeCastAllDesc {
                cast,
                max_hits: d.max_hits,
            })
            .map_err(err)?;
        Ok(hits.into_iter().map(shape_cast_hit).collect())
    })()
}

pub fn og_physics_overlap(world: u32, desc: Option<&[u8]>) -> Result<Vec<u64>, String> {
    (|| -> Result<_, String> {
        let d: wire::OverlapDesc = wire::decode(desc, "desc")?;
        let desc = OverlapDesc {
            shape: shape(d.shape),
            position: d.position,
            rotation: d.quaternion,
            filter: filter(d.filter)?,
        };
        let hits = query(world)?.overlap(&desc).map_err(err)?;
        Ok(hits.iter().map(|e| e.to_bits()).collect())
    })()
}

pub fn og_physics_overlap_point(world: u32, desc: Option<&[u8]>) -> Result<Vec<u64>, String> {
    (|| -> Result<_, String> {
        let d: wire::PointOverlapDesc = wire::decode(desc, "desc")?;
        let desc = og_physics::PointOverlapDesc {
            point: d.point,
            filter: filter(d.filter)?,
        };
        let hits = query(world)?.overlap_point(&desc).map_err(err)?;
        Ok(hits.iter().map(|e| e.to_bits()).collect())
    })()
}

pub fn og_physics_contacts(world: u32, entity: f64) -> Result<Vec<wire::TouchingContact>, String> {
    if entity.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&entity) {
        return Err(format!("{entity} is not an entity"));
    }
    let eng = engine(world)?;
    let physics = eng.state.borrow().physics.clone();
    let physics = physics.ok_or("this engine has no physics")?;
    let of = Entity::from_bits(entity as u64);
    let touches = match running(world) {
        Some(frame) => {
            // SAFETY: the frame is published while its system runs, and no
            // game code is called here.
            let ctx = unsafe { frame.ctx() };
            physics.contacts(of, &|e| ctx.is_alive(e))
        }
        None => {
            let world = eng.world_ref()?;
            physics.contacts(of, &|e| world.is_alive(e))
        }
    };
    Ok(touches
        .into_iter()
        .map(|t| wire::TouchingContact {
            collider: t.collider.to_bits(),
            other: t.other.to_bits(),
            other_body: t.other_body.to_bits(),
            point: t.point,
            normal: t.normal,
            force: t.force,
            friction: t.friction,
            slip: t.slip,
            surface_tag: t.surface_tag,
            other_surface_tag: t.other_surface_tag,
        })
        .collect())
}

pub fn og_physics_mass_properties(
    world: u32,
    entity: f64,
) -> Result<Option<crate::host::wire::MassProperties>, String> {
    if entity.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&entity) {
        return Err(format!("{entity} is not an entity"));
    }
    query(world)?;
    let eng = engine(world)?;
    let physics = eng
        .state
        .borrow()
        .physics
        .clone()
        .ok_or("this engine has no physics")?;
    Ok(physics
        .mass_properties(Entity::from_bits(entity as u64))
        .map(|mp| wire::MassProperties {
            mass: mp.mass,
            center_of_mass: mp.center_of_mass,
            inertia: mp.inertia,
        }))
}

pub fn og_physics_velocity_at_point(
    world: u32,
    entity: f64,
    point: &[u8],
) -> Result<Option<Vec3>, String> {
    if entity.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&entity) {
        return Err(format!("{entity} is not an entity"));
    }
    let pt: Vec3 = wire::decode(Some(point), "point")?;
    query(world)?;
    let eng = engine(world)?;
    let physics = eng
        .state
        .borrow()
        .physics
        .clone()
        .ok_or("this engine has no physics")?;
    physics
        .velocity_at_point(Entity::from_bits(entity as u64), pt)
        .map_err(err)
}

/// Registers a mesh with the engine's physics and remembers it, so a hot
/// reload's new physics gets it too.
pub(crate) fn set_mesh(eng: &Engine, handle: u64, mesh: MeshDesc) -> Result<(), String> {
    let physics = eng
        .state
        .borrow()
        .physics
        .clone()
        .ok_or("this engine has no physics")?;
    physics.set_mesh(handle, mesh.clone()).map_err(err)?;
    eng.state.borrow_mut().physics_meshes.insert(handle, mesh);
    Ok(())
}

/// Remembers generated geometry `handle` as a physics mesh without handing
/// it to physics: a convex or triangle-mesh collider that names it takes it
/// from physics' mesh source ([`geometry_mesh`]) the first time it is built,
/// the same geometry [`set_mesh`] would have given. A game that never makes
/// such a collider never reaches the physics module.
/// Refused as [`set_mesh`] refuses it.
pub(crate) fn note_mesh(eng: &Engine, handle: u64, mesh: MeshDesc) -> Result<(), String> {
    mesh.check(handle).map_err(err)?;
    eng.state.borrow_mut().physics_meshes.insert(handle, mesh);
    Ok(())
}

/// Gives the engine's physics a triangle-mesh collider the cook baked for
/// geometry `handle`, and remembers it, so a hot reload's new physics gets
/// it too.
pub(crate) fn set_baked_collider(eng: &Engine, handle: u64, bytes: Vec<u8>) -> Result<(), String> {
    let Some(physics) = eng.state.borrow().physics.clone() else {
        return Ok(());
    };
    physics.set_baked_collider(handle, &bytes).map_err(err)?;
    eng.state.borrow_mut().physics_baked.insert(handle, bytes);
    Ok(())
}

pub fn og_physics_set_mesh(world: u32, mesh: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let answer = (|| -> Result<_, String> {
        let eng = engine(world)?;
        let d: wire::MeshDesc = wire::decode(desc, "desc")?;
        if mesh.fract() != 0.0 || !(0.0..9_007_199_254_740_992.0).contains(&mesh) {
            return Err(format!("{mesh} is not a geometry handle"));
        }
        let (positions, flat) = (d.positions, d.indices);
        if !flat.len().is_multiple_of(3) {
            return Err(format!(
                "MeshDesc.indices holds {} numbers: triangles are triples",
                flat.len()
            ));
        }
        let indices = flat.chunks(3).map(|t| [t[0], t[1], t[2]]).collect();
        set_mesh(&eng, mesh as u64, MeshDesc { positions, indices })?;
        if let Some(index) = crate::world::assets::index_of(mesh) {
            crate::world::assets::numbers::changed(&eng, index);
        }
        Ok(())
    })();
    match answer {
        Ok(()) => Ok(()),
        Err(e) => Err(e),
    }
}

/// Geometry `handle` of engine `engine_id` as a physics mesh (physics'
/// mesh source: a collider naming a geometry nobody registered). None from
/// another thread than the engine's, or while its renderer is borrowed.
fn geometry_mesh(engine_id: u32, handle: u64) -> Option<MeshDesc> {
    let eng = engine(engine_id).ok()?;
    let rs = eng.render.try_borrow().ok()?;
    let m = *rs
        .geometries
        .get(crate::world::assets::index_of(handle as f64)?)?;
    Some(mesh_of(rs.scene.mesh(m)?))
}

/// The geometry of a render mesh, as physics takes it.
pub(crate) fn mesh_of(data: &og_render::MeshData) -> MeshDesc {
    MeshDesc {
        positions: data
            .vertices
            .iter()
            .map(|v| Vec3::from(v.position))
            .collect(),
        indices: data
            .indices
            .chunks(3)
            .filter(|t| t.len() == 3)
            .map(|t| [t[0], t[1], t[2]])
            .collect(),
    }
}

// ── ui: the game widget set ─────────────────────────────────────────────────

/// The UI on one engine: the viewport og.ui.previewViewport set, which
/// wins over the host's.
#[derive(Default)]
pub(crate) struct ModuleState {
    preview: Cell<Option<Viewport>>,
}

/// The previewed viewport of an engine, when one is set.
fn preview_of(engine_id: u32) -> Option<Viewport> {
    engine(engine_id).ok()?.modules.ui.preview.get()
}

/// An engine's UI surface, CSS px, and the UI events its pack gives a
/// pack-wide sound: `og inspect ui` reads them (og-host-node `og_node_ui_frame`).
pub fn ui_surface(engine: u32) -> Option<(og_ui_model::Viewport, Vec<String>)> {
    let eng = crate::engine::engine(engine).ok()?;
    let sounds = eng
        .render
        .try_borrow()
        .ok()?
        .ui
        .as_ref()
        .map(|n| n.pack_sound_events())
        .unwrap_or_default();
    Some((viewport_of(engine), sounds))
}
