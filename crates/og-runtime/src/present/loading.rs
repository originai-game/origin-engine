//! The loading screen (`og api show loading`): who draws it
//! (project.ts's `publish { loading }`), the stages the game reports and
//! whether it is done. Presentation only: nothing here is world state or
//! reaches a tick. The host tells its page ([`crate::Hooks::loading`]); a
//! native host has none, and keeps what was reported for og.loading.status
//! and the probe.

use crate::engine::{Engine, engine, hooks};
use crate::host::wire::{LoadingScreen, LoadingStageDesc, LoadingStatus};
use std::cell::RefCell;

/// The stage id og.loading.done reports.
pub(crate) const DONE: &str = "done";

/// What the game reported, on one engine.
#[derive(Default)]
pub(crate) struct ModuleState(RefCell<Reported>);

#[derive(Clone, Default)]
struct Reported {
    stage: String,
    fraction: f32,
    label: String,
    done: bool,
}

/// project.ts's choice (`engine` without one).
pub(crate) fn screen(eng: &Engine) -> LoadingScreen {
    match eng.state.borrow().project.as_ref().and_then(|p| p.loading) {
        Some(LoadingScreen::Game) => LoadingScreen::Game,
        Some(LoadingScreen::Page) => LoadingScreen::Page,
        _ => LoadingScreen::Engine,
    }
}

fn idle(eng: &Engine) -> bool {
    !crate::present::barrier::busy(eng)
}

/// The pipelines the renderer's cache has asked for and how many are made,
/// the same count on every host (og-render's `pipeline_counts`); none
/// without a renderer.
fn pipelines(rs: &crate::present::extract::RenderState) -> (u32, u32) {
    if rs.backend.is_some() {
        og_render::pipeline_counts()
    } else {
        (0, 0)
    }
}

/// Whether pipelines are compiling, but for the ones [`compile_step`] makes
/// while the game is played: no frame draws less without them.
pub(crate) fn compiling(rs: &crate::present::extract::RenderState) -> bool {
    if rs.compile_rest {
        return og_render::frame_pipelines_pending() > 0;
    }
    let (requested, ready) = pipelines(rs);
    ready < requested
}

/// Whether the backend compiles few pipelines at once (a browser). A full
/// lit variant takes as long as the one a game draws with, so there they are
/// made once it is played.
pub(crate) fn few(rs: &crate::present::extract::RenderState) -> bool {
    rs.backend.as_ref().is_some_and(|b| b.compiles_few())
}

/// At most this many pipelines compile at once for og.render.compile, so
/// the ones a frame needs are not queued behind all of them.
const COMPILING: u32 = 8;
/// The same once the game is played on a host that compiles few ([`few`]): Chrome's threads share the
/// driver's locks with the one that runs every frame's commands: with 8
/// compiling, a frame took that thread three times as long.
const COMPILING_IN_PLAY: u32 = 1;
/// At most this many asked for a frame (one the renderer makes on its own
/// thread is made there), so the loading screen keeps drawing.
const MADE_A_FRAME: u32 = 4;

/// After a frame was drawn: what og.render.compile asked for, a few
/// pipelines a frame, until the renderer has none left to make. A frame
/// that left draws out still waits for its own pipelines (a web page's
/// first ones), and those come first. Natively that is every pipeline;
/// where few compile at once first those without the full lit variants
/// ([`RenderState::compile`](crate::present::extract::RenderState), which
/// og.loading.idle waits for), then, once the game no longer waits, those.
pub(crate) fn compile_step(rs: &mut crate::present::extract::RenderState) {
    let rest = !rs.compile;
    if rest && (!rs.compile_rest || rs.loading)
        || og_render::frame_skipped() != 0
        || rs.opening.covered()
    {
        return;
    }
    let few = few(rs);
    let Some(backend) = rs.backend.as_mut() else {
        (rs.compile, rs.compile_rest) = (false, false);
        return;
    };
    let most = if few && !rs.loading {
        COMPILING_IN_PLAY
    } else {
        COMPILING
    };
    for _ in 0..MADE_A_FRAME {
        let (requested, ready) = og_render::pipeline_counts();
        if requested - ready >= most {
            return;
        }
        if !backend.warm(rest || !few) {
            if rest {
                rs.compile_rest = false;
            } else if !few {
                rs.compile = false;
            } else if requested == ready {
                (rs.compile, rs.compile_rest) = (false, true);
            }
            return;
        }
    }
}

/// `og.render.compile`: the renderer's pipelines, a few a frame, and the
/// work a played tick first reaches ([`warm_tick`]) after the next frame.
pub fn og_render_compile(world: u32) {
    if let Ok(eng) = engine(world) {
        let mut rs = eng.render.borrow_mut();
        rs.compile = true;
        rs.warm_tick = true;
    }
}

/// Behind the play gate and for og.render.compile, outside a tick: the
/// first-use work of what a played tick reaches, done ahead so the first
/// played frame does not do it. The UI's pack images load, and the physics
/// builds a query view of the world, which makes its height fields' chunk
/// shapes into the cache its step takes them from. Neither runs a game
/// system or a tick: the world, the UI, its stores and every queue a tick
/// reads are as they were, so the ticks after it are the same. What it
/// leaves is caches: loaded images and the chunk shapes, each a function
/// of what it was made from.
pub fn warm_tick(id: u32) {
    let Ok(eng) = engine(id) else { return };
    if eng.stepping.get() {
        return;
    }
    let physics = eng.state.borrow().physics.clone();
    crate::present::ui::pack_images(id);
    if let Ok(world) = eng.world_ref()
        && crate::present::extract::any_rows(&world, "og.CrowdAnimation")
    {
        let mut rs = eng.render.borrow_mut();
        let crowds = super::fx::crowds(&world, &rs);
        let super::extract::RenderState { fx, scene, .. } = &mut *rs;
        for c in crowds.values() {
            let clip = (c.skeleton, c.skin, c.clip, c.rate);
            super::fx::bake_ahead(fx, scene, clip, c.looping, c.variation);
        }
    }
    if let (Some(physics), Ok(world)) = (physics, eng.world_ref()) {
        // A world without the physics settings, or without a collider, has
        // nothing to build (and so never loads the physics engine module).
        if crate::present::extract::any_rows(&world, "og.Collider") {
            let _ = physics.query(&world);
        }
    }
}

/// `og.loading.stage`.
pub fn og_loading_stage(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let d: LoadingStageDesc = crate::host::wire::decode(desc, "desc")?;
    if !(0.0..=1.0).contains(&d.fraction) {
        return Err(format!(
            "LoadingStageDesc.fraction is {}; give how far the stage is, 0 to 1",
            d.fraction
        ));
    }
    if d.id == DONE {
        return og_loading_done(world);
    }
    let eng = engine(world)?;
    {
        let mut r = eng.modules.loading.0.borrow_mut();
        if r.stage.is_empty() && !r.done {
            let mut rs = eng.render.borrow_mut();
            if !crate::present::display::draws_none(&rs)
                // (A script's frames never settle them.)
                && rs.display.kind.displayed()
                && let Some(b) = rs.backend.as_ref()
                && b.room_renderer().is_some()
            {
                let directory = b.probe_cache_dir();
                rs.probe_bakes.begin(directory);
            }
        }
        r.stage.clone_from(&d.id);
        r.fraction = d.fraction;
        r.label.clone_from(&d.label);
    }
    waits(&eng);
    if let Some(h) = hooks() {
        h.loading(world, &d.id, f64::from(d.fraction), &d.label);
    }
    Ok(())
}

/// `og.loading.done`: once; again does nothing.
pub fn og_loading_done(world: u32) -> Result<(), String> {
    let eng = engine(world)?;
    {
        let mut r = eng.modules.loading.0.borrow_mut();
        if r.done {
            return Ok(());
        }
        r.done = true;
        #[cfg(not(feature = "publish"))]
        {
            let mut rs = eng.render.borrow_mut();
            if let Some(renderer) = rs.backend.as_ref().and_then(|b| b.room_renderer()) {
                rs.probe_bakes.at_done = Some((renderer.history().0, renderer.room_captures()));
            }
        }
        r.fraction = 1.0;
    }
    waits(&eng);
    if let Some(h) = hooks() {
        h.loading(world, DONE, 1.0, "");
    }
    Ok(())
}

/// Whether the game called og.loading.done.
pub(crate) fn done(eng: &Engine) -> bool {
    eng.modules.loading.0.borrow().done
}

/// A game that reports its loading, or asks whether it is over, waits for
/// og.render.compile until og.loading.done.
fn waits(eng: &Engine) {
    eng.render.borrow_mut().loading = !done(eng);
}

/// `og.loading.idle`.
pub fn og_loading_idle(world: u32) -> bool {
    engine(world).is_ok_and(|eng| {
        waits(&eng);
        idle(&eng)
    })
}

/// `og.loading.status`.
pub fn og_loading_status(world: u32) -> LoadingStatus {
    let Ok(eng) = engine(world) else {
        return LoadingStatus::default();
    };
    waits(&eng);
    let r = eng.modules.loading.0.borrow().clone();
    let (pipelines_requested, pipelines_ready) = pipelines(&eng.render.borrow());
    LoadingStatus {
        pipelines_requested,
        pipelines_ready,
        screen: screen(&eng),
        stage: r.stage,
        fraction: r.fraction,
        label: r.label,
        done: r.done,
        idle: idle(&eng),
    }
}
