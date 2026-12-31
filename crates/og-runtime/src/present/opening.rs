//! The opening scene: what the first tick left before the camera. A host
//! that covers it with the engine's own loading screen holds the clock,
//! draws frames and asks after each ([`opening`]) whether to lift the
//! screen: once a frame showed every model, texture, tile and draw of it,
//! none fading in.
//!
//! What a frame can still wait for is asked where [`super::barrier`] asks
//! it. Two things differ, because the clock is held:
//!
//! - **A fade ends by ticks**, so what is fading in is drawn whole
//!   ([`super::reveal::Reveal::open`]).
//! - **Only what the opening shows is waited for**: of the streaming groups
//!   those a model of the last frame is hidden for, and no pipeline
//!   og.render.compile makes for later (it goes on once the screen lifts).
//!
//! **The wait ends.** While no tick runs the world does not change, so
//! nothing joins what is waited for: it is a finite set, fixed by the ticks
//! taken. Each of it is made or fails, and what failed (or a group refused
//! for the budget) is not waited for: the scene is then shown without it, as
//! in play. No time limit stands in for that: a cold driver compiles for a
//! minute.

use crate::engine::{Engine, engine};
use crate::host::wire::LoadingScreen;
use og_api::wire::EngineOpening;
use std::collections::BTreeSet;

/// How far the opening is, for one renderer's state.
#[derive(Default)]
pub(crate) struct Opening {
    /// A host asked and has not been told it is whole.
    covered: bool,
    whole: bool,
    /// A frame was drawn since the last question, and nothing was left at
    /// the one before.
    drawn: bool,
    clear: bool,
    /// The streaming groups models of the last frame are hidden for.
    waiting: BTreeSet<String>,
    /// The most that was left at once beside the pipelines, and the most
    /// ever said to be made.
    most: u32,
    made: u32,
}

impl Opening {
    /// A frame was drawn without the models of these streaming groups.
    pub(crate) fn drawn(&mut self, waiting: &BTreeSet<String>) {
        if !self.whole {
            self.drawn = true;
            self.waiting.clone_from(waiting);
        }
    }

    /// Whether a host's loading screen covers the frames.
    pub(crate) fn covered(&self) -> bool {
        self.covered
    }
}

/// `og_present_opening`: asked after a frame drawn with the clock held.
pub fn opening(id: u32) -> EngineOpening {
    let whole = EngineOpening {
        whole: true,
        ..Default::default()
    };
    let Ok(eng) = engine(id) else { return whole };
    {
        let rs = eng.render.borrow();
        if rs.opening.whole || rs.backend.is_none() {
            return whole;
        }
    }
    // A game that draws its own loading screen needs a frame for it, no more.
    let its_own = super::loading::screen(&eng) != LoadingScreen::Engine;
    // The first tick may wait: for what the game's start needs, or for the
    // files of a cell it loads.
    let tick = !its_own && eng.world_ref().is_ok_and(|w| w.time().tick == 0);
    let pipelines = og_render::frame_pipelines_pending();
    let left = match its_own {
        true => undrawn(),
        false => undrawn() + left(&eng) + u32::from(tick),
    };
    let mut rs = eng.render.borrow_mut();
    let made = og_render::pipeline_counts().1;
    let o = &mut rs.opening;
    o.most = o.most.max(left);
    o.made = o.made.max(made + o.most - left);
    // What came for the last frame may have asked for more: the frame after
    // it, which finds nothing left either, shows it all.
    if pipelines + left > 0 {
        o.clear = false;
    } else if std::mem::take(&mut o.drawn) {
        o.whole = std::mem::replace(&mut o.clear, true) || its_own;
    }
    o.covered = !o.whole;
    EngineOpening {
        whole: o.whole,
        tick,
        made: o.made,
        left: pipelines + left,
    }
}

/// What the last frame left out of what it was given.
fn undrawn() -> u32 {
    u32::from(og_render::frame_skipped() > 0)
        + og_render::textures_deferred()
        + og_render::meshes_deferred()
}

/// What of the scene the last frame was not given yet, or not whole.
fn left(eng: &Engine) -> u32 {
    let fonts = crate::fonts_pending();
    let groups = {
        let (rs, assets) = (eng.render.borrow(), eng.assets.borrow());
        let waiting = rs.opening.waiting.iter();
        waiting.filter(|name| assets.stream.coming(name)).count()
    };
    let mut rs = eng.render.borrow_mut();
    let fades = rs.reveal.open();
    let stats = rs.backend.as_ref().map(|b| b.frame_stats());
    let some = [
        fades,
        stats.is_some_and(|s| s.placement_pending),
        stats.is_some_and(|s| s.snow_pending),
        !rs.scene.objects.prepare.is_empty(),
        rs.probe_bakes.pending,
    ];
    let count = groups
        + rs.decoded.awaited()
        + rs.terrain.streamer.left()
        + some.into_iter().filter(|&b| b).count();
    count as u32 + fonts
}
