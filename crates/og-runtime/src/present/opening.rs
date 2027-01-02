//! The opening scene: what the first tick left before the camera, and what
//! it asked the engine to bring there. A host that covers it with the
//! engine's own loading screen holds the clock, draws frames and asks after
//! each ([`opening`]) whether to lift the screen: once a frame showed every
//! model, texture, tile and draw of it, none fading in.
//!
//! **One tick runs behind the screen, the first**: no countdown goes on and
//! no enemy walks while the player sees nothing. Streamed ground and
//! buildings the first tick asks for are answered in it
//! ([`crate::world::making`]). A cell, a scene change and the like come as
//! the next tick starts, before its systems: that much of the second tick is
//! done ahead ([`begin`]), so the screen lifts on the world its systems find.
//! Every host's world is the same at the end of it.
//!
//! What a frame can still wait for is asked where [`super::barrier`] asks
//! it. Three things differ, because the clock is held:
//!
//! - **A fade ends by ticks**, so what is fading in is drawn whole
//!   ([`super::reveal::Reveal::open`]).
//! - **Light gathered over frames is waited for**: a house is dark until the
//!   bounced light round the camera shows, and a room's reflections are
//!   captured again once it reaches them, most of a frame's time for seconds
//!   ([`super::probes::ProbeBakes::opening`]). The renderer answers both.
//! - **Only what the opening shows is waited for**: of the streaming groups
//!   those a model of the last frame is hidden for, and no pipeline
//!   og.render.compile makes for later (it goes on once the screen lifts).
//!
//! **The wait ends.** While no tick runs the world does not change, so
//! nothing joins what is waited for: it is a finite set, and the light takes a
//! number of frames that does not depend on it. Each of it is made or fails,
//! and what failed (or a group refused for the budget) is not waited for: the
//! scene is then shown without it, as in play. No time limit stands in for
//! that: a cold driver compiles for a minute.

use crate::engine::{Engine, engine};
use crate::present::probes::Lacks;
use og_api::input::InjectedInput;
use og_api::wire::EngineOpening;
use std::collections::BTreeSet;

/// How far the opening is, for one renderer's state.
#[derive(Default)]
pub(crate) struct Opening {
    /// A host asked and has not been told it is whole.
    covered: bool,
    whole: bool,
    /// A frame was drawn since the last question; how many before it found
    /// nothing left.
    drawn: bool,
    clear: u32,
    /// The renderer's count of scenes drawn ([`RenderBackend::history`]), as
    /// of the last frame: one that waits for its turn on the GPU draws none.
    ///
    /// [`RenderBackend::history`]: super::extract::RenderBackend::history
    count: u64,
    /// The streaming groups models of the last frame are hidden for.
    waiting: BTreeSet<String>,
    /// All that was ever left for a frame, and what is left of it now. What
    /// compiles behind the game is in neither.
    asked: u32,
    left: u32,
}

impl Opening {
    /// A frame was drawn without the models of these streaming groups, the
    /// renderer's `count`th if it counts them.
    pub(crate) fn drawn(&mut self, waiting: &BTreeSet<String>, count: Option<u64>) {
        let drew = count.is_none_or(|n| n != self.count);
        self.count = count.unwrap_or_default();
        if !self.whole && drew {
            self.drawn = true;
            self.waiting.clone_from(waiting);
        }
    }

    /// Whether the scene under the screen was drawn whole.
    pub(crate) fn whole(&self) -> bool {
        self.whole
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
    let tick = eng.world_ref().is_ok_and(|w| w.time().tick == 0);
    let begun = !tick && begin(&eng);
    let pipelines = og_render::frame_pipelines_pending();
    let content = left(&eng) + u32::from(!begun);
    let scene = content + u32::from(og_render::frame_skipped() > 0);
    let mut rs = eng.render.borrow_mut();
    let rs = &mut *rs;
    let renderer = rs.backend.as_ref().and_then(|b| b.room_renderer());
    if !rs.opening.covered && renderer.is_some() {
        rs.probe_bakes.begin(super::probes::probe_cache_dir());
    }
    rs.probe_bakes.opening = Some(if content > 0 {
        Lacks::Content
    } else if scene + pipelines > 0 {
        Lacks::Pipelines
    } else {
        Lacks::Nothing
    });
    let rooms = rs.probe_bakes.pending;
    let left = pipelines + scene + u32::from(rooms);
    let o = &mut rs.opening;
    o.asked += left.saturating_sub(o.left);
    o.left = left;
    let drawn = std::mem::take(&mut o.drawn);
    if scene + pipelines > 0 {
        o.clear = 0;
    } else if drawn {
        // What came for one frame may ask for more, which the next finds.
        o.clear += 1;
        let renderer = rs.backend.as_ref().and_then(|b| b.room_renderer());
        let lit = o.clear > 1 && renderer.is_none_or(|r| r.field_shown(o.clear.into()));
        o.whole = lit && !rooms;
    }
    o.covered = !o.whole;
    if o.whole {
        rs.probe_bakes.opening = None;
    }
    EngineOpening {
        whole: o.whole,
        tick,
        made: o.asked - left,
        left,
    }
}

/// The second tick's start, before its systems; false while it is held for a
/// file. A session's waits for its peers and is not taken ahead.
fn begin(eng: &Engine) -> bool {
    let first =
        |w: &og_ecs::World| w.time().tick == 1 && !crate::world::stream::cells::in_session(eng, w);
    if !eng.world_ref().is_ok_and(|w| first(&w)) {
        return true;
    }
    crate::author::probe::with_probe(eng, false, |p, w| p.begin(w)).unwrap_or(true)
}

/// The cover goes up again, for a scene or a level: what it waits for is
/// counted afresh.
pub(super) fn again(eng: &Engine) {
    let mut rs = eng.render.borrow_mut();
    rs.opening = Opening {
        count: rs.opening.count,
        ..Default::default()
    };
}

/// The host's clock goes on (`og_present_resume`), whole or not.
pub(super) fn resume(eng: &Engine) {
    if let Ok(mut rs) = eng.render.try_borrow_mut()
        && std::mem::take(&mut rs.opening.covered)
    {
        rs.opening.whole = true;
        rs.probe_bakes.opening = None;
    }
}

/// `input` as the first tick after the loading screen is to have it: a key
/// or button as it is, no way the pointer or wheel went (a camera would turn
/// by all of it at once).
pub(crate) fn seen(eng: &Engine, mut input: InjectedInput) -> Option<InjectedInput> {
    // A frame may be drawing, which no input waits for.
    if eng.render.borrow_detached().opening.covered {
        match &mut input {
            InjectedInput::Wheel { .. } => return None,
            InjectedInput::Pointer {
                movement_x,
                movement_y,
                ..
            } => (*movement_x, *movement_y) = (0.0, 0.0),
            _ => {}
        }
    }
    Some(input)
}

/// The work under way on what no frame draws yet: a scene ahead of placing it.
/// Its pipelines are made behind the frames' own, so all of them are counted.
pub(super) fn preparing(eng: &Engine) -> u32 {
    let (requested, ready) = og_render::pipeline_counts();
    eng.render.borrow().decoded.awaited() as u32
        + og_render::textures_deferred()
        + og_render::meshes_deferred()
        + requested.saturating_sub(ready)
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
    ];
    let count = groups
        + rs.decoded.awaited()
        + rs.terrain.streamer.left()
        + some.into_iter().filter(|&b| b).count();
    count as u32 + fonts + og_render::textures_deferred() + og_render::meshes_deferred()
}
