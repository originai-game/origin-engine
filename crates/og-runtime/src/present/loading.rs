//! The loading screen (`og api show loading`): when it covers the game, when
//! the clock stands still for it and when it comes off. What it looks like is
//! the game's component (`@origingame/engine/ui` mountLoading), which reads
//! [`og_loading_status`].
//!
//! Before each display frame [`hold`] is asked whether the clock stands. It
//! covers for four things: the opening, a scene change whose scene is not
//! prepared, a save restored in another scene, and a level built in code
//! ([`crate::world::builds`]). Each ends
//! the same way: the world stands still until a frame drew all of it
//! ([`super::opening`]), then the cover comes off.
//!
//! - **A short load does not flash.** A scene change holds the last picture
//!   for [`GRACE_MS`] before it covers, and a cover that went up stays
//!   [`LEAST_MS`].
//! - **A tick learns nothing of it.** A held clock owes no time, so ticks come
//!   later and are the same. A script's frames and a replay hold nothing. A
//!   shared world's clock is not this host's to hold: it is covered and goes
//!   on.
//!
//! Presentation only: nothing here is world state.

use crate::engine::{Engine, engine, hooks};
use crate::host::wire::LoadingStatus;
use crate::world::builds::{self, Step};
use crate::world::scenes;
use std::cell::RefCell;

/// How long a scene change holds the last picture before it covers, in ms.
const GRACE_MS: f64 = 150.0;
/// The least a cover stays once it is up, in ms.
const LEAST_MS: f64 = 500.0;
/// How long the screen fades in over the scene it covers, in ms (ui/loading.ts
/// `duration-200`): nothing under it changes before it is opaque.
const FADE_MS: f64 = 200.0;
/// The most a frame moves the screen's motion on, in ms.
pub(crate) const FRAME_MS: f64 = 100.0;
/// How far the bar is once a scene's files are here and once it is ready to be
/// placed, and once a game's own stages are done; the first whole frame takes
/// the rest.
const FILES: f32 = 0.3;
const PREPARED: f32 = 0.9;
const STAGES: f32 = 0.5;
/// The most of what the first whole frame takes that is counted: the light it
/// gathers over the last frames is not.
const COUNTED: f32 = 0.85;
/// How long the bar takes for most of the way it may go on between two counts
/// ([`Cover::creep`]), in ms.
const CREEP_MS: f64 = 10_000.0;
/// The most of what its phase has left the bar goes on by between two counts.
const CREEP: f32 = 0.85;

/// The ground of a game that names none.
const GROUND: &str = "#14161b";

/// The cover of one engine.
#[derive(Default)]
pub(crate) struct ModuleState(RefCell<Cover>);

#[derive(Clone, Default)]
struct Cover {
    /// What the clock stands for, and since when (ms).
    going: Option<(String, f64)>,
    /// The cover is up since (ms).
    up: Option<f64>,
    /// A frame was drawn with it up.
    seen: bool,
    /// The first frame that could draw it was (ms).
    shown: Option<f64>,
    /// Nothing it covers is to be seen: it goes up at once, with no fade.
    cut: bool,
    /// What it goes to is in the world: only the picture is waited for.
    placed: bool,
    /// How far everything is as counted, the most the next counts can make of
    /// it, and what the bar shows, each 0 to 1 of what is left after `from`.
    real: f32,
    end: f32,
    bar: f32,
    /// When the bar last crept on (ms).
    crept: Option<f64>,
    /// All the work counted ahead of placing a scene, and what is left of it.
    asked: u32,
    left: u32,
    /// How far it was when the world behind the cover was there to be drawn.
    drawn_from: Option<f32>,
    stage: String,
    error: String,
    /// A page's gate takes the player's first press before the cover comes off.
    gate: bool,
    /// A harness's page: its clock is its own, and nobody waits to play.
    harness: bool,
    /// Everything is there.
    ready: bool,
    /// How far the page's own bar had come: the opening's goes on from there.
    from: f32,
    /// The opening was shown once.
    opened: bool,
    /// A save put this scene in place since the last frame.
    restored: Option<String>,
    /// When the last frame it held was (ms).
    framed: Option<f64>,
    /// The time its screen's motion goes by, which a long frame moves on by
    /// [`FRAME_MS`] at most, and when it last did (ms).
    clock: f64,
    asked_at: Option<f64>,
}

impl Cover {
    /// Moves its clock on to the real time `at`.
    fn tick(&mut self, at: f64) -> f64 {
        let over = self.asked_at.replace(at).map_or(0.0, |was| at - was);
        self.clock += over.clamp(0.0, FRAME_MS);
        if self.seen && self.shown.is_none() {
            self.shown = Some(self.clock);
        }
        self.clock
    }

    /// What is counted now, and the most its phase comes to. It never goes back.
    fn reach(&mut self, real: f32, end: f32) {
        self.real = self.real.max(real.clamp(0.0, 1.0));
        self.end = end;
        self.bar = self.bar.max(self.real);
    }

    /// One long piece of work counts as nothing until it is done: meanwhile the
    /// bar goes on slowly, never to the end of its phase.
    fn creep(&mut self, now: f64) {
        let over = self.crept.replace(now).map_or(0.0, |at| now - at);
        let to = self.real + (self.end - self.real).max(0.0) * CREEP;
        let share = 1.0 - og_core::math::double::exp(-over / CREEP_MS);
        self.bar += (to - self.bar).max(0.0) * share as f32;
    }

    fn progress(&self) -> f32 {
        self.from + (1.0 - self.from) * self.bar
    }

    /// Goes to `to`, unless it does already.
    fn go(&mut self, to: &str, now: f64) {
        if self.going.as_ref().is_none_or(|(at, _)| at != to) {
            *self = Cover {
                going: Some((to.to_string(), now)),
                up: self.up,
                seen: self.seen,
                shown: self.shown,
                clock: self.clock,
                asked_at: self.asked_at,
                framed: self.framed,
                opened: self.opened,
                gate: self.gate,
                from: if self.opened { 0.0 } else { self.from },
                ..Cover::default()
            };
        }
    }

    /// Whether nothing under it is seen.
    fn opaque(&self, now: f64) -> bool {
        let faded = |at| self.cut || now - at >= FADE_MS;
        self.shown.is_some_and(faded)
    }

    fn raise(&mut self, now: f64) {
        if self.up.is_none() {
            (self.up, self.seen, self.shown) = (Some(now), false, None);
        }
    }
}

/// What a display frame's clock does.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Clock {
    Runs,
    Stands,
    /// It stands but for one tick of the work behind the cover: the world's
    /// first, or a level's build, a frame between two of its steps.
    One,
}

/// How far loading is while its screen covers the game.
pub(crate) fn cover(eng: &Engine) -> Option<f32> {
    let c = eng.modules.loading.0.borrow();
    c.up.map(|_| c.progress())
}

/// Whether the clock may stand for the loading screen: only a display has
/// anything to cover, and a script's clock is its own.
fn holds(eng: &Engine) -> bool {
    let rs = eng.render.borrow_detached();
    rs.display.kind.displayed()
        && rs.backend.as_ref().is_some_and(|b| b.presents())
        && !crate::present::display::draws_none(&rs)
        && eng.probe.borrow().steps_left() == 0
        && !eng.modules.loading.0.borrow().harness
}

/// Whether the tick just run asked for a scene or a level: a frame that
/// catches up takes no more, so that [`hold`] is asked before the next does it.
pub(crate) fn asked(eng: &Engine) -> bool {
    holds(eng)
        && eng.world_ref().is_ok_and(|w| {
            (scenes::pending(eng, &w).is_some() || matches!(builds::step(eng, &w), Step::Starts(_)))
                && !crate::world::stream::cells::in_session(eng, &w)
        })
}

/// What the clock does for this display frame; puts the cover up and takes it
/// off. Asked after the tick boundary, which starts the reads
/// of what is waited for. `starting`: GameDesc.start has not run yet, so
/// there is no first tick to show.
pub(crate) fn hold(eng: &Engine, starting: bool) -> Clock {
    if !holds(eng) {
        return Clock::Runs;
    }
    let real = crate::author::probe::now_ms();
    let Ok(world) = eng.world_ref() else {
        return Clock::Runs;
    };
    let first = world.time().tick == 0;
    let shared = crate::world::stream::cells::in_session(eng, &world);
    let (pending, step) = (scenes::pending(eng, &world), builds::step(eng, &world));
    drop(world);
    let mut c = eng.modules.loading.0.borrow().clone();
    let now = c.tick(real);
    let restored = c.restored.take();
    if !c.opened && c.going.is_none() {
        c.go("", now);
        c.raise(now);
        c.cut = true;
    } else if c.opened
        && let Some(to) = &restored
    {
        c.go(to, now);
        c.raise(now);
        (c.cut, c.placed) = (true, true);
    }
    if !c.opened && !starting {
        // Its first tick runs behind the cover.
        c.placed = true;
    }
    let (mut held, mut one) = (false, false);
    if starting {
        held = true;
    } else if let Some(id) = pending {
        c.error.clear();
        match scenes::coming(eng, &id) {
            // Drawn whole as it is placed: no cover.
            scenes::Coming::Whole if c.up.is_none() => c.going = None,
            scenes::Coming::Whole if c.opaque(now) => c.placed = true,
            scenes::Coming::Whole => held = true,
            scenes::Coming::Busy(files) => {
                c.go(&scenes::name_of(eng, &id), now);
                let left = super::opening::preparing(eng);
                c.asked += left.saturating_sub(c.left);
                c.left = left;
                let made = match files >= 1.0 {
                    true => heaviest_last(c.asked - left, c.asked),
                    false => 0.0,
                };
                c.reach(files * FILES + made * (PREPARED - FILES), PREPARED);
                let since = c.going.as_ref().map_or(now, |g| g.1);
                if now - since >= GRACE_MS {
                    c.raise(now);
                }
                held = true;
            }
            // It never will be: placing it says why in the log.
            scenes::Coming::Never(why) => {
                c.go(&scenes::name_of(eng, &id), now);
                c.raise(now);
                c.error = why;
                held = true;
            }
        }
    } else {
        match step {
            Step::Starts(to) => {
                c.go(&to, now);
                c.raise(now);
                // The build is one long tick: the cover is on show first.
                (held, one) = (true, c.opaque(now));
                c.placed = one;
            }
            Step::Goes { to, fraction } => {
                // (Up already, but for a save made in the middle of one.)
                c.go(&to, now);
                c.raise(now);
                c.placed = true;
                c.reach(STAGES * fraction, STAGES);
                (held, one) = (true, true);
            }
            Step::Built(_) | Step::None if c.going.is_some() && c.placed => {
                held = !picture(eng, &mut c, now);
                one = held && first;
            }
            _ => {}
        }
    }
    // What failed gets no nearer.
    match c.error.is_empty() {
        true => c.creep(real),
        false => c.crept = None,
    }
    let was = eng.modules.loading.0.replace(c.clone());
    if was.opened && c.placed && (!was.placed || restored.is_some()) {
        super::opening::again(eng);
    }
    if was.up.is_none() && c.up.is_some() {
        eng.render.borrow_mut().loading = true;
    }
    if was.up.is_some() != c.up.is_some() {
        cover_input(eng, c.up.is_some());
    }
    if was.up.is_some() && c.up.is_none() {
        revealed(eng);
    }
    match held {
        // A shared world goes on under the cover.
        _ if shared => Clock::Runs,
        true if one => Clock::One,
        true => Clock::Stands,
        false => Clock::Runs,
    }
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
/// ([`RenderState::compile`](crate::present::extract::RenderState)), then,
/// once the loading screen is off, those.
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
        if !backend.warm(&rs.scene, rest || !few) {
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

/// How far `made` of `all` pieces are in time: the small ones, which most are,
/// are done first, and the few lit pipelines last.
fn heaviest_last(made: u32, all: u32) -> f32 {
    let share = made as f32 / all.max(1) as f32;
    share * share * share
}

/// Whether a frame drew everything and the cover had its least time: then it
/// is off, or stays for the player's first press.
fn picture(eng: &Engine, c: &mut Cover, now: f64) -> bool {
    let o = super::opening::opening(eng.id);
    let from = *c.drawn_from.get_or_insert(c.real);
    let made = heaviest_last(o.made, o.made + o.left);
    c.reach(from + (1.0 - from) * made * COUNTED, 1.0);
    if !o.whole {
        return false;
    }
    c.reach(1.0, 1.0);
    c.ready = true;
    if c.gate || c.up.is_some_and(|up| now - up < LEAST_MS) {
        return false;
    }
    (c.going, c.up, c.opened, c.placed, c.ready) = (None, None, true, false, false);
    true
}

/// The cover came off: the page hears it, and the next one starts afresh.
fn revealed(eng: &Engine) {
    super::opening::resume(eng);
    {
        let mut rs = eng.render.borrow_mut();
        rs.loading = false;
        #[cfg(not(feature = "publish"))]
        if let Some(renderer) = rs.backend.as_ref().and_then(|b| b.room_renderer()) {
            rs.probe_bakes.at_reveal = Some((renderer.history().0, renderer.room_captures()));
        }
    }
    if let Some(h) = hooks() {
        h.revealed(eng.id);
    }
}

/// A display frame was drawn: with the cover up, the player has seen it.
pub(crate) fn drawn(eng: &Engine) {
    let mut c = eng.modules.loading.0.borrow_mut();
    c.seen |= c.up.is_some();
}

/// Real time since the last frame held, in ms; 0 for the first.
pub(crate) fn since_last(eng: &Engine) -> f64 {
    let now = crate::author::probe::now_ms();
    let last = eng.modules.loading.0.borrow_mut().framed.replace(now);
    last.map_or(0.0, |at| now - at)
}

/// The cover went up or came off: the game gets no input under it. The keys
/// still held as it comes off are down for the game from then on.
fn cover_input(eng: &Engine, on: bool) {
    let Some(router) = eng.state.borrow().input_router.clone() else {
        return;
    };
    let held = crate::host::input_router::lock(&router).cover(on);
    if !held.is_empty() {
        let _ = crate::author::probe::with_probe(eng, false, |p, w| {
            for key in &held {
                p.input_at(w, key, 0.0);
            }
            true
        });
    }
}

/// Everything is there, and only the player's first press is waited for.
pub(crate) fn ready(eng: &Engine) -> bool {
    eng.modules.loading.0.borrow().ready
}

/// Whether the opening was shown.
pub(crate) fn opened(eng: &Engine) -> bool {
    eng.modules.loading.0.borrow().opened
}

/// A save put `scene` in place of another: what it shows is brought behind the
/// cover, as a change's is.
pub(crate) fn restored(eng: &Engine, scene: String) {
    eng.modules.loading.0.borrow_mut().restored = Some(scene);
}

/// A stage the game reported, for the component and the page.
pub(crate) fn staged(eng: &Engine, fraction: f32, label: &str) {
    eng.modules.loading.0.borrow_mut().stage = label.to_string();
    if let Some(h) = hooks() {
        h.loading(eng.id, f64::from(fraction), label);
    }
}

/// A page opens the game: its own bar stands at `from`, and its gate takes the
/// player's first press before the cover comes off. The component is told once
/// everything is there. `None`: a harness's page, which has neither a gate nor
/// a loading screen.
pub fn set_loading_gate(id: u32, from: Option<f32>) {
    if let Ok(eng) = engine(id) {
        let mut c = eng.modules.loading.0.borrow_mut();
        (c.gate, c.harness) = (from.is_some(), from.is_none());
        c.from = from.unwrap_or_default().clamp(0.0, 1.0);
    }
}

/// The page's gate had its press.
pub fn loading_pressed(id: u32) {
    if let Ok(eng) = engine(id) {
        eng.modules.loading.0.borrow_mut().gate = false;
    }
}

/// `og_loading_retry`: what failed is asked for again.
pub fn og_loading_retry(world: u32) {
    let Ok(eng) = engine(world) else { return };
    let pending = eng.world_ref().ok().and_then(|w| scenes::pending(&eng, &w));
    if let Some(id) = pending {
        scenes::retry(&eng, &id);
    }
}

/// `og.loading.status`.
pub fn og_loading_status(world: u32) -> LoadingStatus {
    let Ok(eng) = engine(world) else {
        return LoadingStatus::default();
    };
    let c = eng.modules.loading.0.borrow().clone();
    let st = eng.state.borrow();
    let project = st.project.as_ref();
    let look = project.and_then(|p| p.loading.as_ref());
    LoadingStatus {
        name: project.and_then(|p| p.name.clone()).unwrap_or_default(),
        image: look.and_then(|l| l.image.clone()).unwrap_or_default(),
        color: look
            .and_then(|l| l.color.clone())
            .unwrap_or_else(|| GROUND.into()),
        covered: c.up.is_some(),
        cut: c.cut,
        progress: c.progress(),
        stage: c.stage,
        to: c.going.map(|g| g.0).unwrap_or_default(),
        waiting: c.gate && c.ready,
        error: c.error,
    }
}

/// What a desktop window shows before the game can draw its loading screen:
/// project.ts `publish.loading`, its image read from the game's files. One that
/// cannot be read is left out, and the log says so.
#[cfg(not(target_arch = "wasm32"))]
pub fn opening_look(id: u32) -> og_render::opening::OpeningLook {
    use og_render::opening::{OpeningLook, Picture};
    let mut look = OpeningLook::default();
    let Ok(eng) = engine(id) else { return look };
    let root = std::path::PathBuf::from(eng.assets.borrow().root.clone());
    let mut st = eng.state.borrow_mut();
    let Some(l) = st.project.as_ref().and_then(|p| p.loading.clone()) else {
        return look;
    };
    if let Some(n) = l
        .color
        .and_then(|c| u32::from_str_radix(c.trim_start_matches('#'), 16).ok())
    {
        look.ground = [(n >> 16) as u8, (n >> 8) as u8, n as u8];
    }
    let Some(file) = l.file else { return look };
    let read = std::fs::read(root.join(&file))
        .map_err(|e| e.to_string())
        .and_then(|b| image::load_from_memory(&b).map_err(|e| e.to_string()));
    match read {
        Ok(i) => {
            let i = i.into_rgba8();
            look.image = Some(std::sync::Arc::new(Picture {
                width: i.width(),
                height: i.height(),
                rgba: i.into_raw(),
            }));
        }
        Err(e) => st.log.push(serde_json::json!({
            "tick": 0, "warning": true,
            "text": format!("project.ts publish.loading.image: {file}: {e}"),
        })),
    }
    look
}
