//! The presentation barrier: where a frame meets the presentation's async
//! stages, by one policy ([`FrameKind`]).
//!
//! Each stage does work off the frame and owes it by a tick: the textures
//! being prepared (the texture workers), the terrain tiles a view wants and
//! the glyphs a frame asks for. The pipelines a fade draws with are the reveal's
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

/// Settle due work before drawing when the frame's kind requires it.
pub(crate) fn frame(eng: &Engine) {
    if eng.render.borrow().display.kind.settles() {
        settle(eng);
    }
}

/// Every stage's work due by the world's tick, for a frame that settles
/// and a probe capture: the textures being prepared (natively waited for;
/// the web cannot wait for its Worker), every terrain tile the next draw
/// wants and glyph the UI's texts wait for, and each streamed video's frame
/// (natively waited for as it is extracted).
pub(crate) fn settle(eng: &Engine) {
    textures(eng);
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
}

/// Whether a stage, or what feeds one, still has work: textures being
/// prepared, a model still fading in (or held for its pipelines),
/// a terrain not drawn before its tiles are made, snow near the eye still settling, pipelines compiling, a stream group loading or preparing, a tick held
/// for a cell's files, a tile of a generated world or a building asked for and not ready, a remote call, or the host's own (its page).
pub(crate) fn busy(eng: &Engine) -> bool {
    let compiling = {
        let rs = eng.render.borrow();
        // Taken after a drawn frame, which these runs have none of.
        (rs.compile && rs.backend.is_some() && !crate::present::display::draws_none(&rs))
            || crate::present::loading::compiling(&rs)
    };
    compiling || scene_arriving(eng)
}

/// Background pipeline warmup need not change a single pixel. A frame
/// that actually skips a draw already invalidates its meter on submission.
pub(crate) fn scene_arriving(eng: &Engine) -> bool {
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
