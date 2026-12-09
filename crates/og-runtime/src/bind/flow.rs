//! A game's flow (`og api show flow`): a Yarn dialogue of
//! segments. `og.flow.load` prepares a loaded dialogue: each node with an
//! `og-flow` header names its segment, a timeline of footage (its own video
//! track, which plays on a deck), a live scene (a `scene` track), or both.
//! `og.flow.start` spawns the flow (og.Flow) and its decks (og.FlowDeck, each
//! with og.Timeline, og.VideoPlayer and og.AudioSource) and starts its
//! conversation holding at each flow node (og.story's StartDesc.hold).
//!
//! The og.flow system runs before og.timeline (which runs before og.video and
//! og.audio). Each tick it reads the current deck's og.Timeline time against
//! the segment's markers: the window opens at `flow.open` and locks at
//! `flow.lock`; optional `flow.loopStart`..`flow.loopEnd` loops an idle choice
//! beat until the player chooses; at the cut (`flow.cut`, else the end) — or
//! immediately for `#immediate` choices or held segments — the pending choice
//! (else `#default`) is taken, the conversation runs to its next hold, and
//! that node's segment starts on a deck.
//!
//! All simulation state lives in ECS components (`og.Flow`, `og.FlowDeck`,
//! decks' `og.Timeline`/`og.VideoPlayer`/`og.AudioSource`), `og.story`'s state
//! block, and `og.flow`'s own `FlowBlock` state block (ops, gestures,
//! inspected clues, transcript backlog, cross-segment BGM state, and the
//! project-declared flow handle), so snapshots, restore, and replay are exact.

mod chart;
mod load;
mod music;
mod playback;
mod presentation;
mod probe;
mod qte;
mod state;

pub use load::og_flow_load;
pub(crate) use load::refresh;
use music::{apply_music_cmd, despawn_music, step_music};
pub(crate) use playback::enable;
use presentation::flow_fit;
pub(crate) use presentation::{after_restore, extract_plates};
pub(crate) use probe::register_commands;
use qte::{offers, qte_tick, qte_timeout};

use crate::bind::story::{
    og_story_advance, og_story_choose, og_story_start, og_story_stop, og_story_view,
};
use crate::engine::{Engine, engine};
use crate::host::codec::Layout;
use crate::host::wire::{
    ChoiceView, FlowChart, FlowCheckpoint, FlowGestureDesc, FlowHotspot, FlowInfo, FlowJumpDesc,
    FlowMusicDesc, FlowStartDesc, FlowTranscriptLine, FlowView, QteView, ToJson, WindowView,
    WireValue, record,
};
use og_ecs::{Entity, QueryDesc, SchemaId, SystemContext, SystemDesc, World};
use og_timeline::segment::{MusicHeader, QTE_CHOICES, Qte, QteKind};
use og_timeline::{HotspotKey, HotspotKind};
use serde_json::{Value, json};
use state::{FlowBlock, Op, Saved};
use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex, MutexGuard};

pub(crate) const FLOW: &str = "og.Flow";
pub(crate) const DECK: &str = "og.FlowDeck";
const SEGMENT: &str = "og.FlowSegment";
const CHOICE: &str = "og.FlowChoice";
const CHAPTER: &str = "og.FlowChapter";
const ENDED: &str = "og.FlowEnded";
const INSPECTED: &str = "og.FlowInspected";
const QTE_RESULT: &str = "og.FlowQteResult";
/// og.flow's records, registered together.
pub(crate) const RECORDS: [&str; 8] = [
    FLOW, DECK, SEGMENT, CHOICE, CHAPTER, ENDED, INSPECTED, QTE_RESULT,
];
pub(crate) const SYSTEM: &str = "og.flow";
const TIMELINE: &str = "og.Timeline";
const PLAYER: &str = crate::bind::video::PLAYER;
const AUDIO: &str = "og.AudioSource";
/// The node header that names a segment (and holds the conversation).
const HEADER: &str = og_story::graph::FLOW_HEADER;
const MAX_DECKS: u32 = 3;

// QTE state bitmask fields in `Flow.qteState[slot]`.
const QTE_STARTED: u32 = 1 << 0;
const QTE_RESOLVED: u32 = 1 << 1;
const QTE_GRADE_SHIFT: u32 = 2;
const QTE_GRADE_MASK: u32 = 3 << QTE_GRADE_SHIFT;
const GRADE_MISS: u32 = 1;
const GRADE_GOOD: u32 = 2;
const GRADE_PERFECT: u32 = 3;

fn grade_name(state: u32) -> &'static str {
    match (state & QTE_GRADE_MASK) >> QTE_GRADE_SHIFT {
        GRADE_MISS => "miss",
        GRADE_GOOD => "good",
        GRADE_PERFECT => "perfect",
        _ => "",
    }
}

fn set_grade(state: &mut u32, grade: u32) {
    *state = (*state & !QTE_GRADE_MASK) | ((grade & 3) << QTE_GRADE_SHIFT);
}

/// Prepared per-choice metadata, indexed stably by `ChoiceView.id` so
/// multi-group Yarn option blocks never misindex.
#[derive(Clone, Debug)]
pub(super) struct ChoiceMeta {
    pub index: u32,
    pub key: String,
    pub slot: Option<usize>,
    pub qte: Option<Qte>,
    pub outcome: Option<String>,
    pub immediate: bool,
    pub conditional: bool,
    pub to: Vec<u32>,
}

/// A flow node of a prepared dialogue.
#[derive(Clone, Debug)]
pub(super) struct Node {
    pub title: String,
    pub display_title: String,
    pub segment: String,
    pub timeline: u64,
    pub first: Option<(u64, f32)>,
    pub poster: u64,
    pub video_width: u32,
    pub video_height: u32,
    /// Whether the segment's first video carries an alpha channel (`alpha: true`).
    pub video_alpha: bool,
    pub open: f32,
    pub lock: f32,
    pub cut: f32,
    pub chapter: String,
    pub ending: String,
    /// Seconds its segment dissolves in over the one before (0: a cut).
    pub dissolve: f32,
    /// Optional `og-flow-music` header directive.
    pub music: Option<MusicHeader>,
    /// Optional idle choice loop `[loopStart, loopEnd)`.
    pub loop_region: Option<(f32, f32)>,
    /// Its segment's hotspot keys.
    pub hotspots: Vec<HotspotKey>,
    /// `flow.hold`: where its segment stops for og.flow.advance.
    pub hold: Option<f32>,
    /// Its footage plays under the scene (`layer under`): og.timeline puts
    /// it on the camera, and the view's picture is 0.
    pub under: bool,
    /// Whether this segment has a live `scene` track.
    pub live: bool,
    /// Its `#outcome:<name>` choices: (ChoiceView.index, name).
    pub outcomes: Vec<(u32, String)>,
    /// Choice metadata in declaration order.
    pub choices_list: Vec<ChoiceMeta>,
    /// Choice metadata index by `ChoiceView.id`.
    pub choice_by_id: BTreeMap<String, usize>,
    /// The flow nodes its own steps may lead to (a node without choices).
    pub next: Vec<u32>,
}

impl Node {
    fn choice_meta(&self, c: &ChoiceView) -> Option<&ChoiceMeta> {
        self.choice_by_id
            .get(&c.id)
            .and_then(|&i| self.choices_list.get(i))
            .or_else(|| self.choices_list.iter().find(|m| m.index == c.index))
    }

    fn choice_by_index(&self, index: u32) -> Option<&ChoiceMeta> {
        self.choices_list.iter().find(|m| m.index == index)
    }
}

/// A dialogue og.flow.load prepared: its flow nodes by id.
#[derive(Debug, Default)]
pub(super) struct Prepared {
    pub nodes: BTreeMap<u32, Node>,
    /// Its flow nodes in file order.
    pub order: Vec<u32>,
    /// The flow nodes the dialogue's start leads to first.
    pub roots: Vec<u32>,
}

/// What a flow showed at the end of the last tick (og.flow.view).
#[derive(Clone, Debug, Default)]
struct Shown {
    conversation: u32,
    dialogue: String,
    deck: u64,
    previous_deck: u64,
    has_picture: bool,
    prev_has_picture: bool,
    under: bool,
    prev_under: bool,
    under_texture: u64,
    prev_under_texture: u64,
    alpha: bool,
    prev_alpha: bool,
    live_handoff: bool,
    node: String,
    segment: String,
    texture: u64,
    time: f32,
    open: f32,
    lock: f32,
    cut: f32,
    speed: f32,
    video_width: u32,
    video_height: u32,
    dt: f32,
    window: u32,
    pending: i32,
    paused: bool,
    looping: bool,
    chapter: String,
    ending: String,
    ended: bool,
    held: bool,
    /// The node's `#outcome` names (og.flow.advance checks them).
    outcomes: Vec<String>,
    hotspots: Vec<FlowHotspot>,
    qtes: Vec<QteView>,
    previous: u64,
    mix: f32,
    /// The first frames of the segments the node in place may cut to,
    /// for the streaming queue ([`prefetch`]).
    ahead: Vec<Ahead>,
}

/// A segment's first frame a cut may need: its video (handle), the time
/// it starts at and the seconds until the cut.
#[derive(Clone, Copy, Debug, Default)]
pub(crate) struct Ahead {
    pub video: u64,
    pub from: f32,
    pub seconds: f64,
}

/// og.flow on one engine.
#[derive(Default)]
pub(crate) struct Rt {
    /// Prepared dialogues by name (asset-level, kept across reloads).
    flows: BTreeMap<String, Arc<Prepared>>,
    /// Deterministic world state saved and restored by `FlowBlock`.
    saved: Saved,
    /// Cached per-flow views rebuilt every tick and on restore.
    views: BTreeMap<u64, Shown>,
    /// Presentation-only viewport fit overrides per flow (`og.flow.setFit`).
    fits: BTreeMap<u64, og_render::PlateFit>,
    warned: BTreeSet<String>,
}

pub(crate) type ModuleState = Arc<Mutex<Rt>>;

fn lock(m: &Mutex<Rt>) -> MutexGuard<'_, Rt> {
    m.lock().unwrap_or_else(|e| e.into_inner())
}

fn state(engine_id: u32) -> Result<ModuleState, String> {
    Ok(engine(engine_id)?.modules.flow.clone())
}

pub(super) fn bad(m: impl Into<String>) -> og_core::Error {
    og_core::Error::new(og_core::ErrorKind::Invalid, m.into())
}

/// A flow node's id: FNV-1a of its title (never 0, which is none).
fn node_id(title: &str) -> u32 {
    let mut h: u32 = 0x811c_9dc5;
    for b in title.bytes() {
        h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
    }
    h.max(1)
}

fn warn(eng: &Engine, rt: &ModuleState, text: String) {
    if !lock(rt).warned.insert(text.clone()) {
        return;
    }
    if let Ok(mut st) = eng.state.try_borrow_mut() {
        st.log
            .push(json!({ "tick": og_ecs::last_tick(), "warning": true, "text": text }));
    }
}

/// Attaches the `og.flow` deterministic state block to `world` once `og.Flow`
/// is registered (`registry::ATTACH`).
pub(crate) fn attach(mount: crate::engine::Mount<'_>, world: &mut World) -> Result<(), String> {
    let block = FlowBlock(mount.modules.flow.clone());
    match world.add_state_block(SYSTEM, Box::new(block)) {
        Err(e) if e.reason().contains("already added") => Ok(()),
        r => r.map_err(|e| e.reason().to_string()),
    }
}

// ── og.flow.start ────────────────────────────────────────────────────────────

fn insert(eng: &Engine, world: &mut World, e: Entity, name: &str, v: Value) -> Result<(), String> {
    let layout = eng
        .state
        .borrow()
        .layouts
        .get(name)
        .cloned()
        .ok_or_else(|| format!("{name} has no layout"))?;
    let id = world.id_by_name(name).map_err(|e| e.reason().to_string())?;
    let base = world.get_bytes(e, id).ok();
    let bytes = layout.encode(base.as_deref(), Some(&v))?;
    world
        .insert_bytes(e, id, &bytes)
        .map_err(|e| e.reason().to_string())
}

/// project.ts's `flow` (its dialogue's asset id), before GameDesc.start:
/// loaded, prepared and started as a game's og.story.load, og.flow.load
/// and og.flow.start would.
pub(crate) fn start_project_flow(
    eng: &crate::engine::Engine,
    dialogue: String,
) -> Result<(), String> {
    let start = || {
        let story = crate::bind::story::og_story_load(eng.id, dialogue)?;
        og_flow_load(eng.id, story.name.clone())?;
        start_declared(eng.id, &story.name)
    };
    start().map_err(|e| format!("project.ts's `flow`: {e}"))
}

/// Starts the flow project.ts's `flow` declares (dialogue `name`, loaded
/// and prepared): og.flow.current's from now on.
fn start_declared(world: u32, name: &str) -> Result<(), String> {
    let desc = crate::host::wire::encode_value(&FlowStartDesc {
        dialogue: name.into(),
        ..Default::default()
    });
    let flow = og_flow_start(world, Some(&desc))?;
    let st = state(world)?;
    lock(&st).saved.declared = Some(flow);
    Ok(())
}

pub fn og_flow_current(world: u32) -> Option<u64> {
    let st = state(world).ok()?;
    let rt = lock(&st);
    rt.saved.declared.filter(|f| rt.views.contains_key(f))
}

pub fn og_flow_start(world: u32, desc: Option<&[u8]>) -> Result<u64, String> {
    let d: FlowStartDesc = crate::host::wire::decode(desc, "desc")?;
    let eng = engine(world)?;
    if eng.stepping.get() {
        return Err("og.flow.start spawns a flow's decks: call it outside a system".into());
    }
    if !lock(&eng.modules.flow).flows.contains_key(&d.dialogue) {
        return Err(format!(
            "the dialogue '{}' is not prepared: og.flow.load it in setup",
            d.dialogue
        ));
    }
    let decks = if d.decks == 0 {
        MAX_DECKS
    } else {
        d.decks.min(MAX_DECKS)
    };
    let story_desc = crate::host::wire::encode_value(&crate::host::wire::StartDesc {
        dialogue: d.dialogue.clone(),
        node: d.node.clone(),
        hold: HEADER.into(),
        ..Default::default()
    });
    let conversation = og_story_start(world, Some(&story_desc))?;
    let mut w = eng.world().map_err(|e| {
        format!("og.flow.start spawns a flow's decks: call it outside a system ({e})")
    })?;
    let spawn = |w: &mut World| w.spawn(()).map_err(|e| e.reason().to_string());
    let flow = spawn(&mut w)?;
    let mut first = 0u64;
    for _ in 0..decks {
        let e = spawn(&mut w)?;
        if first == 0 {
            first = e.to_bits();
        }
        insert(&eng, &mut w, e, TIMELINE, json!({ "playing": false }))?;
        insert(
            &eng,
            &mut w,
            e,
            PLAYER,
            json!({ "playing": false, "wait": true }),
        )?;
        insert(&eng, &mut w, e, AUDIO, json!({}))?;
        insert(
            &eng,
            &mut w,
            e,
            DECK,
            json!({ "flow": flow.to_bits() as f64 }),
        )?;
    }
    insert(
        &eng,
        &mut w,
        flow,
        FLOW,
        json!({
            "conversation": conversation,
            "decks": decks,
            "current": first as f64,
            "paused": d.paused,
            "speed": 1.0,
            "looping": false,
        }),
    )?;
    lock(&eng.modules.flow).views.insert(
        flow.to_bits(),
        Shown {
            conversation,
            dialogue: d.dialogue.clone(),
            deck: first,
            pending: -1,
            paused: d.paused,
            speed: 1.0,
            mix: 1.0,
            ..Shown::default()
        },
    );
    Ok(flow.to_bits())
}

// ── og.flow.view and the ops ─────────────────────────────────────────────────

/// Whether a choice is an `#outcome`, which the game takes, never the player.
fn outcome(c: &ChoiceView) -> bool {
    matches!(&c.tags, WireValue::Object(tags) if tags.contains_key("outcome"))
}

/// The choices the player sees: a node's without its `#outcome`s.
fn seen(choices: Vec<ChoiceView>) -> Vec<ChoiceView> {
    choices.into_iter().filter(|c| !outcome(c)).collect()
}

/// The choice taken when nothing was: `#default`, else the first enabled
/// one the player sees.
fn default_choice(choices: &[ChoiceView]) -> Option<u32> {
    let shown = || choices.iter().filter(|c| c.enabled && !outcome(c));
    shown()
        .find(|c| matches!(&c.tags, WireValue::Object(tags) if tags.contains_key("default")))
        .or_else(|| shown().next())
        .map(|c| c.index)
}

/// Reads `VideoPlayer.texture` live from the world when `og.flow` ran before
/// `og.video` assigned it on Tick 1.
fn live_deck_texture(eng: &Engine, deck_bits: u64) -> u64 {
    if deck_bits == 0 {
        return 0;
    }
    let Ok(w) = eng.world_ref() else {
        return 0;
    };
    let Ok(id) = w.id_by_name(PLAYER) else {
        return 0;
    };
    let Some(l) = eng.state.borrow().layouts.get(PLAYER).cloned() else {
        return 0;
    };
    w.get_bytes(Entity::from_bits(deck_bits), id)
        .ok()
        .and_then(|b| l.read::<record::VideoPlayer>(&b).ok())
        .map_or(0, |p| p.texture)
}

pub fn og_flow_view(world: u32, flow: f64) -> Option<FlowView> {
    let eng = engine(world).ok()?;
    let st = eng.modules.flow.clone();
    let key = flow as u64;
    let s = lock(&st).views.get(&key).cloned()?;
    let fit = match flow_fit(&eng, &st, key) {
        og_render::PlateFit::Contain => crate::host::wire::BackgroundFit::Contain,
        og_render::PlateFit::Cover => crate::host::wire::BackgroundFit::Cover,
    };
    let mut texture = s.texture;
    if texture == 0 && s.has_picture {
        texture = live_deck_texture(&eng, s.deck);
    }
    let mut previous = s.previous;
    if previous == 0 && s.previous_deck != 0 && s.prev_has_picture {
        previous = live_deck_texture(&eng, s.previous_deck);
    }
    let mut mix = s.mix;
    // Live-scene 1-frame handoff: keep previous footage visible while the new
    // live scene is queued for placement on the next `before_tick`.
    if s.live_handoff
        && texture == 0
        && previous != 0
        && crate::bind::timeline::scene_pending(world, s.deck)
    {
        texture = previous;
        previous = 0;
        mix = 1.0;
    }
    let (buffering, buffer_progress) = crate::bind::video::buffering_state(&eng);
    let choices = if s.window > 0 {
        og_story_view(world, s.conversation)
            .map(|v| seen(v.choices))
            .unwrap_or_default()
    } else {
        Vec::new()
    };
    let ticks = |secs: f32| {
        if s.dt > 0.0 {
            (secs.max(0.0) / s.dt).ceil() as u32
        } else {
            0
        }
    };
    let window = (s.window > 0).then(|| WindowView {
        ticks_left: ticks(s.lock - s.time),
        ticks_total: ticks(s.lock - s.open),
        default_choice: default_choice(&choices).unwrap_or(0),
        pending: u32::try_from(s.pending).ok(),
        locked: s.window == 2,
        held: s.held || s.looping,
    });
    Some(FlowView {
        flow: key,
        dialogue: s.dialogue,
        node: s.node,
        segment: s.segment,
        texture,
        time: s.time,
        cut: s.cut,
        speed: s.speed,
        video_width: s.video_width,
        video_height: s.video_height,
        choices,
        window,
        hotspots: s.hotspots,
        qtes: s.qtes,
        previous,
        mix,
        paused: s.paused,
        held: s.held,
        looping: s.looping,
        buffering,
        buffer_progress,
        fit,
        chapter: s.chapter,
        ending: s.ending,
        ended: s.ended,
    })
}

fn queue(world: u32, flow: f64, op: Op) -> Result<(), String> {
    let st = state(world)?;
    let key = flow as u64;
    let s = lock(&st)
        .views
        .get(&key)
        .cloned()
        .ok_or_else(|| format!("entity {key} is no flow (og.flow.start)"))?;
    match &op {
        Op::Choose(i) => {
            if s.window != 1 {
                return Err(if s.window == 2 {
                    "the window has locked: the cut takes what was chosen".into()
                } else {
                    "no choice window is open (flow.open to flow.lock)".into()
                });
            }
            let v =
                og_story_view(world, s.conversation).ok_or("the flow's conversation is gone")?;
            let c =
                v.choices.iter().find(|c| c.index == *i).ok_or_else(|| {
                    format!("choice {i} is not offered (hidden, or no such choice)")
                })?;
            if !c.enabled {
                return Err(format!("choice {i} is disabled: {}", c.reason));
            }
            if outcome(c) {
                let label = match &c.tags {
                    WireValue::Object(tags) => match tags.get("outcome") {
                        Some(WireValue::String(s)) => s.as_str(),
                        _ => "",
                    },
                    _ => "",
                };
                return Err(format!(
                    "choice {i} is an #outcome: the game takes it with og.flow.advance(world, flow, \"{label}\")"
                ));
            }
        }
        Op::Advance(o) => {
            if s.ended {
                return Err("the flow has ended: nothing is left to advance".into());
            }
            match o {
                Some(o) if !s.outcomes.contains(o) => {
                    return Err(if s.outcomes.is_empty() {
                        format!(
                            "node '{}' has no #outcome choices: call og.flow.advance(world, flow) without one",
                            s.node
                        )
                    } else {
                        format!(
                            "node '{}' has no #outcome:{o}; its outcomes are {}",
                            s.node,
                            s.outcomes.join(", ")
                        )
                    });
                }
                None if !s.outcomes.is_empty()
                    && og_story_view(world, s.conversation)
                        .is_some_and(|v| seen(v.choices).is_empty()) =>
                {
                    return Err(format!(
                        "node '{}' ends only by its outcomes: name one ({})",
                        s.node,
                        s.outcomes.join(", ")
                    ));
                }
                _ => {}
            }
        }
        Op::Skip => {
            if s.ended {
                return Err("the flow has ended: nothing is left to skip".into());
            }
        }
        Op::SetSpeed(sp) => {
            if !(sp.is_finite() && (0.25..=4.0).contains(sp)) {
                return Err(format!("flow speed {sp} is outside 0.25 to 4.0"));
            }
        }
        Op::Seek(t) => {
            if s.ended {
                return Err("the flow has ended: nothing is left to seek".into());
            }
            if !(t.is_finite() && *t >= 0.0) {
                return Err(format!("seek time {t} must be finite and >= 0"));
            }
        }
        Op::Inspect(id) => {
            if !s
                .hotspots
                .iter()
                .any(|h| h.kind == "inspect" && h.id == *id)
            {
                return Err(format!(
                    "inspect hotspot '{id}' is not active on node '{}'",
                    s.node
                ));
            }
        }
        Op::Jump(j) => {
            if j.node.is_empty() {
                return Err("FlowJumpDesc.node names the flow node to jump to".into());
            }
            let dialogue = crate::bind::story::dialogue_of(world, s.conversation)
                .ok_or("the flow's conversation is gone")?;
            let exists = lock(&st)
                .flows
                .get(&dialogue)
                .is_some_and(|p| p.nodes.contains_key(&node_id(&j.node)));
            if !exists {
                return Err(format!(
                    "dialogue '{dialogue}' has no flow node '{}'",
                    j.node
                ));
            }
        }
        Op::Play | Op::Pause | Op::Stop | Op::SetMusic(_) => {}
    }
    lock(&st).saved.ops.push((key, op));
    Ok(())
}

pub fn og_flow_choose(world: u32, flow: f64, index: u32) -> Result<(), String> {
    queue(world, flow, Op::Choose(index))
}

pub fn og_flow_play(world: u32, flow: f64) -> Result<(), String> {
    queue(world, flow, Op::Play)
}

pub fn og_flow_pause(world: u32, flow: f64) -> Result<(), String> {
    queue(world, flow, Op::Pause)
}

pub fn og_flow_skip(world: u32, flow: f64) -> Result<(), String> {
    queue(world, flow, Op::Skip)
}

pub fn og_flow_advance(world: u32, flow: f64, outcome: Option<String>) -> Result<(), String> {
    queue(world, flow, Op::Advance(outcome.filter(|o| !o.is_empty())))
}

pub fn og_flow_stop(world: u32, flow: f64) -> Result<(), String> {
    queue(world, flow, Op::Stop)
}

pub fn og_flow_set_speed(world: u32, flow: f64, speed: f64) -> Result<(), String> {
    queue(world, flow, Op::SetSpeed(speed as f32))
}

pub fn og_flow_set_fit(world: u32, flow: f64, fit: String) -> Result<(), String> {
    let parsed = match fit.as_str() {
        "cover" => og_render::PlateFit::Cover,
        "contain" => og_render::PlateFit::Contain,
        _ => {
            return Err(format!(
                "unknown BackgroundFit '{fit}': use 'cover' or 'contain'"
            ));
        }
    };
    let st = state(world)?;
    let key = flow as u64;
    let mut rt = lock(&st);
    if !rt.views.contains_key(&key) {
        return Err(format!("entity {key} is no flow (og.flow.start)"));
    }
    rt.fits.insert(key, parsed);
    Ok(())
}

pub fn og_flow_seek(world: u32, flow: f64, time: f64) -> Result<(), String> {
    queue(world, flow, Op::Seek(time as f32))
}

pub fn og_flow_inspect(world: u32, flow: f64, hotspot: String) -> Result<(), String> {
    queue(world, flow, Op::Inspect(hotspot))
}

pub fn og_flow_gesture(world: u32, flow: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let d: FlowGestureDesc = crate::host::wire::decode(desc, "desc")?;
    if !matches!(d.kind.as_str(), "swipe" | "drag") {
        return Err(format!(
            "FlowGestureDesc.kind '{}' must be 'swipe' or 'drag'",
            d.kind
        ));
    }
    if !matches!(d.direction.as_str(), "up" | "down" | "left" | "right") {
        return Err(format!(
            "FlowGestureDesc.direction '{}' must be 'up', 'down', 'left', or 'right'",
            d.direction
        ));
    }
    let st = state(world)?;
    let key = flow as u64;
    if !lock(&st).views.contains_key(&key) {
        return Err(format!("entity {key} is no flow (og.flow.start)"));
    }
    lock(&st).saved.gestures.push((key, d));
    Ok(())
}

pub fn og_flow_set_music(world: u32, flow: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let d: FlowMusicDesc = crate::host::wire::decode(desc, "desc")?;
    queue(world, flow, Op::SetMusic(d))
}

pub fn og_flow_history(world: u32, flow: f64) -> Vec<FlowTranscriptLine> {
    let Ok(st) = state(world) else {
        return Vec::new();
    };
    lock(&st)
        .saved
        .history
        .get(&(flow as u64))
        .map(|h| h.lines.clone())
        .unwrap_or_default()
}

pub fn og_flow_checkpoint(world: u32, flow: f64) -> Result<FlowCheckpoint, String> {
    let st = state(world)?;
    let key = flow as u64;
    let s = lock(&st)
        .views
        .get(&key)
        .cloned()
        .ok_or_else(|| format!("entity {key} is no flow (og.flow.start)"))?;
    if s.node.is_empty() {
        return Err("the flow has no active node yet".into());
    }
    let dialogue = crate::bind::story::dialogue_of(world, s.conversation)
        .ok_or("the flow's conversation is gone")?;
    let vars = crate::bind::story::all_vars(world);
    Ok(FlowCheckpoint {
        dialogue,
        node: s.node,
        vars: vars.into(),
    })
}

pub fn og_flow_jump(world: u32, flow: f64, desc: Option<&[u8]>) -> Result<(), String> {
    let d: FlowJumpDesc = crate::host::wire::decode(desc, "desc")?;
    queue(world, flow, Op::Jump(d))
}

pub fn og_flow_chart(world: u32, dialogue: String) -> Result<FlowChart, String> {
    let st = state(world)?;
    let p = lock(&st).flows.get(&dialogue).cloned().ok_or_else(|| {
        format!("the dialogue '{dialogue}' is not prepared: og.flow.load it in setup")
    })?;
    Ok(chart::build(world, &p))
}

/// The layouts and ids the system writes.
struct Recs {
    flow: (SchemaId, Layout),
    deck: (SchemaId, Layout),
    timeline: (SchemaId, Layout),
    player: (SchemaId, Layout),
    audio: (SchemaId, Layout),
}

fn rec(ctx: &SystemContext<'_>, eng: &Engine, name: &str) -> og_core::Result<(SchemaId, Layout)> {
    let l = eng
        .state
        .borrow()
        .layouts
        .get(name)
        .cloned()
        .ok_or_else(|| bad(format!("{name} has no layout")))?;
    Ok((ctx.id_by_name(name)?, l))
}

fn patch(
    ctx: &mut SystemContext<'_>,
    r: &(SchemaId, Layout),
    e: Entity,
    v: Value,
) -> og_core::Result<()> {
    let old = ctx.get_bytes(e, r.0)?;
    let out = r.1.encode(Some(&old), Some(&v)).map_err(bad)?;
    if out != old {
        ctx.set_bytes(e, r.0, &out)?;
    }
    Ok(())
}

fn send(ctx: &mut SystemContext<'_>, eng: &Engine, name: &str, v: Value) -> og_core::Result<()> {
    let (id, l) = rec(ctx, eng, name)?;
    ctx.send_bytes(id, &l.encode(None, Some(&v)).map_err(bad)?)
}

/// One flow's decks, by entity id (a stable order).
type Decks = Vec<(Entity, record::FlowDeck)>;

/// Every segment the node in place may cut to (each choice's and its own
/// steps' flow nodes), by its first frame, needed at the cut.
fn ahead(prep: &Prepared, node: &Node, time: f32) -> Vec<Ahead> {
    let seconds = f64::from((node.cut - time).max(0.0));
    let mut seen_ids = BTreeSet::new();
    node.choices_list
        .iter()
        .flat_map(|c| c.to.iter())
        .chain(&node.next)
        .filter(|id| seen_ids.insert(**id))
        .filter_map(|id| prep.nodes.get(id)?.first)
        .map(|(video, from)| Ahead {
            video,
            from,
            seconds,
        })
        .collect()
}

/// The first frames the flows on `eng` may cut to (crate::bind::video's
/// `wanted_chunks` asks for their chunks).
pub(crate) fn prefetch(eng: &Engine) -> Vec<Ahead> {
    lock(&eng.modules.flow)
        .views
        .values()
        .flat_map(|s| s.ahead.iter().copied())
        .collect()
}

/// The deck dissolving out under the current one, if any.
fn previous(flow: &record::Flow) -> Option<Entity> {
    (flow.previous != 0).then(|| Entity::from_bits(flow.previous))
}

fn flow_json(f: &record::Flow) -> Value {
    json!({
        "conversation": f.conversation,
        "decks": f.decks,
        "current": f.current as f64,
        "node": f.node,
        "pending": f.pending,
        "window": f.window,
        "paused": f.paused,
        "chapter": f.chapter,
        "ended": f.ended,
        "held": f.held,
        "previous": f.previous as f64,
        "dissolve": f.dissolve,
        "dissolveLeft": f.dissolve_left,
        "qte": f.qte,
        "qteState": f.qte_state,
        "speed": f.speed,
        "looping": f.looping,
    })
}

/// A flow node shows no Yarn lines (its captions are the segment's): a
/// line it reaches is warned of and passed.
fn skip_lines(eng: &Engine, st: &ModuleState, f: Entity, conv: u32) {
    for _ in 0..64 {
        let Some(v) = og_story_view(eng.id, conv) else {
            return;
        };
        if v.held || v.ended || !v.choices.is_empty() {
            return;
        }
        warn(
            eng,
            st,
            format!(
                "flow {}: node '{}' says '{}': a flow node shows no Yarn lines; put what is said in its segment's caption track",
                f.to_bits(),
                v.node,
                v.key
            ),
        );
        if og_story_advance(eng.id, conv).is_err() {
            return;
        }
    }
}
