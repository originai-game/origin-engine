//! The presentation barrier: where a frame meets the presentation's async
//! stages, by one policy ([`FrameKind`]).
//!
//! Each stage does work off the frame and owes it by a tick: the textures
//! being prepared (the texture workers), og.motion's results (its GPU
//! batches), the terrain tiles a view wants and the glyphs a frame asks
//! for. The pipelines a fade draws with are the reveal's
//! (`crate::present::reveal`, which reads the same policy). A frame either
//! settles them, every one at the world's tick, or steps them with what
//! has come back:
//!
//! - a display frame and a scripted one never wait: the world goes on
//!   while results are late, and the frame draws what is ready (a streamed
//!   video keeps the frame it shows until its decoder has the next);
//! - a recorded frame ([`FrameKind::Recorded`], `og render`) and a probe
//!   capture settle everything, so two runs draw the same frames.
//!
//! [`busy`] is the other side of the same barrier: whether any stage, or
//! the streaming that feeds them, still has work (`og.loading.idle`).
//!
//! Presentation only: nothing here reaches a tick.

use crate::engine::Engine;
#[cfg(doc)]
use crate::present::display::FrameKind;

/// Before a frame is drawn at the world's tick: its stages' due work,
/// settled when the frame's kind settles, stepped otherwise.
pub(crate) fn frame(eng: &Engine) {
    if eng.render.borrow().display.kind.settles() {
        settle(eng);
    } else if motion(eng) {
        crate::bind::motion::present::step(eng);
    }
}

/// Every stage's work due by the world's tick, for a frame that settles
/// and a probe capture: the textures being prepared (natively waited for;
/// the web cannot wait for its Worker), og.motion's results, every
/// terrain tile the next draw wants and glyph the UI's texts wait for, and each streamed video's
/// frame (natively waited for as it is extracted). False while og.motion is
/// still behind where it cannot wait (the web): no frame, ask again.
pub(crate) fn settle(eng: &Engine) -> bool {
    textures(eng);
    if motion(eng) && !crate::bind::motion::present::settle(eng) {
        return false;
    }
    let mut rs = eng.render.borrow_mut();
    rs.terrain.settle = true;
    crate::bind::video::settle(&mut rs);
    let rs = &mut *rs;
    if let Some(ui) = &mut rs.ui {
        let mut atlas = rs.scene.ui.glyphs.lock().unwrap_or_else(|e| e.into_inner());
        ui.settle(
            &mut rs.ui_faces,
            &mut atlas,
            &rs.ui_icons,
            (&rs.textures, &|h| rs.scene.texture_size(h)),
        );
    }
    true
}

/// Whether a stage, or what feeds one, still has work: textures being
/// prepared, a model still fading in (or held for its pipelines),
/// a terrain not drawn before its tiles are made, snow near the eye still settling, pipelines compiling, a stream group loading or preparing, a tick held
/// for a cell's files, a tile of a generated world or a building asked for and not ready, a remote call, or the host's own (its page).
pub(crate) fn busy(eng: &Engine) -> bool {
    let now = crate::present::reveal::tick(eng);
    let drawing = {
        let rs = eng.render.borrow();
        rs.decoded.preparing()
            || rs
                .backend
                .as_ref()
                .map(|b| b.frame_stats())
                .is_some_and(|s| s.placement_pending || s.snow_pending)
            || rs.terrain.streamer.any_arriving()
            || rs.reveal.active(now)
            // Taken after a drawn frame, which these runs have none of.
            || (rs.compile && rs.backend.is_some() && !crate::present::display::draws_none(&rs))
            || crate::present::loading::compiling(&rs)
            || rs.probe_bakes.pending
    };
    let streaming = {
        let a = eng.assets.borrow();
        a.stream.preparing() || a.stream.holding()
    };
    drawing
        || streaming
        || crate::world::tiles::busy(eng)
        || crate::world::buildings::busy(eng)
        || crate::engine::hooks().is_some_and(|h| !h.loading_idle(eng.id))
}

/// Whether og.motion has work: an entity holds an og.MotionAgent, the
/// Presenter still holds ticks to step, or the open bundle declares the
/// model (its manifest's `motion` entry, motion/present/load.rs
/// `declares`), which loads before any agent needs it. Every world
/// registers the schema, so this asks for rows, and reads the manifest
/// here: a game that uses none never loads the `motion` engine module.
///
pub(crate) fn motion(eng: &Engine) -> bool {
    let declared = {
        let a = eng.assets.borrow();
        a.default_bundle.is_some_and(|i| {
            matches!(&a.entries[i].payload,
                crate::world::assets::Payload::Bundle { bundle, .. } if bundle.manifest().motion.is_some())
        })
    };
    declared
        || eng
            .world_ref()
            .is_ok_and(|w| crate::present::extract::any_rows(&w, crate::bind::motion::AGENT))
        || !eng.render.borrow_detached().motion.behind.is_empty()
}

/// Natively, until no texture is being prepared: the frame draws the
/// models and maps the world holds instead of hiding a model or drawing
/// the placeholder for as long as the worker happened to take. A model of
/// a stream group still waits for its group's upgrade, as on display.
fn textures(eng: &Engine) {
    #[cfg(not(target_arch = "wasm32"))]
    while eng.render.borrow().decoded.preparing() {
        std::thread::sleep(std::time::Duration::from_millis(1));
        crate::world::assets::retranscode(eng);
    }
    #[cfg(target_arch = "wasm32")]
    let _ = eng;
}
