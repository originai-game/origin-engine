//! The opening scene: what the first tick left before the camera, and what
//! it asked the engine to bring there. A host that covers it with the
//! engine's own loading screen holds the clock, draws frames and asks after
//! each ([`opening`]) whether to lift the screen: once a frame showed every
//! model, texture, tile and draw of it, none fading in.
//!
//! Tiles of a streamed world, buildings made beside the game and the cells
//! about an anchor enter the world at a tick, some ticks after they were
//! asked for. So the opening goes on that far ([`ticks`]): until the game has
//! taken all the first one asked for, each at the tick a scripted run brings
//! it, and the cells wanted are loaded. They are the game's own ticks,
//! its systems run in them and its clock counts them; what they wait for is
//! made before they are taken. A player sees none of them, so what one does
//! at the loading screen waits ([`hold`]) for the first tick after it.
//!
//! A host whose clock goes on before that ([`resume`]: a script's, or play
//! begun early) ends the opening there, and the rest comes in play.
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
//! **The wait ends.** The ticks are few ([`TICKS`]), and while none runs the
//! world does not change, so nothing joins what is waited for: it is a
//! finite set, fixed by the ticks taken. Each of it is made or fails, and what failed (or a group refused
//! for the budget) is not waited for: the scene is then shown without it, as
//! in play. No time limit stands in for that: a cold driver compiles for a
//! minute.

use crate::engine::{Engine, engine};
use crate::host::wire::LoadingScreen;
use crate::world::making;
use og_api::input::{InjectedInput, PointerAction};
use og_api::wire::EngineOpening;
use std::collections::BTreeSet;

/// The most ticks the opening takes: two seconds at 60 Hz. What a game asks
/// for longer ahead than that comes in play.
const TICKS: u64 = 120;

/// The frames drawn with nothing left before the screen lifts. What came for
/// one may ask for more, and light gathered over frames (bounced light, the
/// antialiasing) is dark or rough in the first ones that have it all.
const SETTLE: u32 = 8;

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
    /// The streaming groups models of the last frame are hidden for.
    waiting: BTreeSet<String>,
    /// How many terrain tiles and buildings had been asked for at the first
    /// question.
    asked: Option<[u32; 2]>,
    /// The most that was left at once beside the pipelines, and the most
    /// ever said to be made.
    most: u32,
    made: u32,
    /// What the player did at the screen, each with its time in the tick.
    held: Vec<(InjectedInput, f32)>,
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
    let (tick, ticks) = match its_own {
        true => (false, 0),
        false => ticks(&eng),
    };
    let pipelines = og_render::frame_pipelines_pending();
    let left = match its_own {
        true => undrawn(),
        false => undrawn() + left(&eng) + ticks,
    };
    let mut rs = eng.render.borrow_mut();
    let made = og_render::pipeline_counts().1;
    let o = &mut rs.opening;
    o.most = o.most.max(left);
    o.made = o.made.max(made + o.most - left);
    if pipelines + left > 0 {
        o.clear = 0;
    } else if std::mem::take(&mut o.drawn) {
        o.clear += 1;
        o.whole = o.clear == SETTLE || its_own;
    }
    o.covered = !o.whole;
    let answer = EngineOpening {
        whole: o.whole,
        tick,
        made: o.made,
        left: pipelines + left,
    };
    let held = match o.whole {
        true => std::mem::take(&mut o.held),
        false => Vec::new(),
    };
    drop(rs);
    deliver(&eng, held);
    answer
}

/// The host's clock goes on (`og_present_resume`), whole or not.
pub(super) fn resume(eng: &Engine) {
    let held = {
        let Ok(mut rs) = eng.render.try_borrow_mut() else {
            return;
        };
        let o = &mut rs.opening;
        if !std::mem::take(&mut o.covered) {
            return;
        }
        o.whole = true;
        std::mem::take(&mut o.held)
    };
    deliver(eng, held);
}

/// Whether `input` is kept for the first tick after the loading screen. Of
/// how far a pointer went nothing is: a camera would turn by all of it at
/// once.
pub(crate) fn hold(eng: &Engine, input: &InjectedInput, at: f32) -> bool {
    // In play a frame may be drawing, which no input waits for.
    let mut rs = eng.render.borrow_mut_detached();
    let o = &mut rs.opening;
    if !o.covered {
        return false;
    }
    let mut input = input.clone();
    match &mut input {
        InjectedInput::Wheel { .. } => return true,
        InjectedInput::Pointer {
            action,
            id,
            movement_x,
            movement_y,
            ..
        } => {
            (*movement_x, *movement_y) = (0.0, 0.0);
            let moved = |e: &(InjectedInput, f32)| matches!(e.0, InjectedInput::Pointer { action: PointerAction::Move, id: of, .. } if of == *id);
            if *action == PointerAction::Move && o.held.last().is_some_and(moved) {
                o.held.pop();
            }
        }
        _ => {}
    }
    o.held.push((input, at));
    true
}

fn deliver(eng: &Engine, held: Vec<(InjectedInput, f32)>) {
    if held.is_empty() {
        return;
    }
    let _ = crate::author::probe::with_probe(eng, true, |p, w| {
        for (input, at) in &held {
            p.input_at(w, input, *at);
        }
    });
}

/// Whether the host is to take a tick now, and how much the ticks to come
/// wait for. How many the opening takes is the world's to say, never how fast
/// a machine is: every host shows it at the same one.
fn ticks(eng: &Engine) -> (bool, u32) {
    let Ok(world) = eng.world_ref() else {
        return (false, 0);
    };
    let now = world.time().tick;
    // The first may wait: for what the game's start needs, or for the files
    // of a cell it loads. A session's ticks are its peers' too.
    if now == 0 || crate::world::stream::cells::in_session(eng, &world) {
        return (now == 0, u32::from(now == 0));
    }
    let cells = crate::world::stream::cells::arriving(eng, &world);
    drop(world);
    let modules = &eng.modules;
    let asked = *(eng.render.borrow_mut().opening.asked).get_or_insert_with(|| {
        [
            making::next(&modules.tiles.desk),
            making::next(&modules.buildings.desk),
        ]
    });
    let (tiles, tiles_come) = crate::world::tiles::ahead(eng, asked[0]);
    let (buildings, buildings_come) = crate::world::buildings::ahead(eng, asked[1]);
    let more = now < TICKS && (tiles_come || buildings_come || cells);
    let unmade = if more { tiles + buildings } else { 0 };
    (more && unmade == 0, unmade as u32 + u32::from(more))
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
