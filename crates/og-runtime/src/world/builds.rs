//! Levels a game builds in code behind the loading screen (`og api show
//! loading`): what of it is world state.
//!
//! og.loading.cover writes `og.LoadingState.to`. As the next tick starts
//! [`before_tick`] (the probe's before-tick hook, so a replay, a rollback's
//! re-simulation and a restored world all run it) sends og.LoadingCovered,
//! and that tick's systems build. A build that reports og.loading.stage goes
//! on tick by tick until one of 1; one that reports none is over as the tick
//! after it starts. Stages reported with no cover asked for are
//! GameDesc.start's: the opening's build, with an empty `to`.
//!
//! **Every build ends.** One that reports nothing for [`STALL_TICKS`] is
//! given up at that tick, on every host, and says which stage it stood at.
//!
//! When a tick runs is the host's: [`step`] tells it what the next one does,
//! and [`crate::present::loading`] holds the clock by it. How long that took
//! reaches no tick. The resource and the event are lazy
//! (`crate::engine::lazy`).

use crate::engine::{Engine, engine, running};
use crate::host::wire::{LoadingCoverDesc, LoadingStageDesc, record};
use crate::world::scenes::layout;
use og_ecs::World;
use serde_json::json;

/// The resource a build is kept in.
pub(crate) const STATE: &str = "og.LoadingState";
/// The event that starts one.
pub(crate) const COVERED: &str = "og.LoadingCovered";
/// Registered together.
pub(crate) const RECORDS: [&str; 2] = [STATE, COVERED];

/// A build that reports no stage for this many ticks is given up.
const STALL_TICKS: u32 = 600;
/// The longest `to`, in bytes (`str<256>`).
const TO_BYTES: usize = 256;

/// What the next tick does for a build.
#[derive(Clone, Debug, PartialEq)]
pub(crate) enum Step {
    /// There is none.
    None,
    /// It sends og.LoadingCovered: the cover must be up first.
    Starts(String),
    /// It goes on building: ticks run under the cover.
    Goes { to: String, fraction: f32 },
    /// It is built; the next tick is the first played.
    Built(String),
}

#[derive(Clone, Debug, Default)]
struct State {
    to: String,
    building: bool,
    fraction: f32,
    reported: u32,
}

fn state(eng: &Engine, world: &World) -> Option<State> {
    let id = world.id_by_name(STATE).ok()?;
    let bytes = world.resource_bytes(id).ok()?;
    let r = layout(eng, STATE)
        .ok()?
        .read::<record::LoadingState>(&bytes)
        .ok()?;
    Some(State {
        to: r.to,
        building: r.building,
        fraction: r.fraction,
        reported: r.reported,
    })
}

fn write(eng: &Engine, world: &mut World, s: &State) -> Result<(), String> {
    crate::engine::lazy::ensure(eng, world, STATE)?;
    let id = world
        .id_by_name(STATE)
        .map_err(|e| e.reason().to_string())?;
    let v = json!({
        "to": s.to, "building": s.building,
        "fraction": s.fraction, "reported": s.reported,
    });
    let bytes = layout(eng, STATE)?.encode(None, Some(&v))?;
    world
        .insert_resource_bytes(id, &bytes)
        .map_err(|e| e.reason().to_string())
}

/// What the next tick does for the build `world` holds.
pub(crate) fn step(eng: &Engine, world: &World) -> Step {
    match state(eng, world) {
        Some(s) if s.building && s.fraction < 1.0 => Step::Goes {
            to: s.to,
            fraction: s.fraction,
        },
        Some(s) if s.building => Step::Built(s.to),
        Some(s) if !s.to.is_empty() => Step::Starts(s.to),
        _ => Step::None,
    }
}

/// As each tick starts: a cover asked for starts its build, one that is
/// built or stands still is over.
pub(crate) fn before_tick(eng: &Engine, world: &mut World) {
    let Some(s) = state(eng, world) else { return };
    let tick = world.time().tick as u32;
    let result = if s.building {
        let stalled = s.fraction < 1.0 && tick.saturating_sub(s.reported) > STALL_TICKS;
        if s.fraction < 1.0 && !stalled {
            return;
        }
        if stalled {
            let what = if s.to.is_empty() {
                "the opening"
            } else {
                &s.to
            };
            warn(
                eng,
                tick,
                format!(
                    "og.loading.stage: the build of {what} stands at {} and reported nothing for {STALL_TICKS} ticks; it is taken as over. Report a last stage of 1",
                    s.fraction
                ),
            );
        }
        write(eng, world, &State::default())
    } else if s.to.is_empty() {
        return;
    } else {
        let to = s.to.clone();
        let started = State {
            building: true,
            // None reported yet: over with this tick, unless it reports one.
            fraction: 1.0,
            reported: tick,
            ..s
        };
        write(eng, world, &started).and_then(|()| send(eng, world, &to))
    };
    if let Err(e) = result {
        warn(eng, tick, format!("og.loading: {e}"));
    }
}

fn send(eng: &Engine, world: &mut World, to: &str) -> Result<(), String> {
    crate::engine::lazy::ensure(eng, world, COVERED)?;
    let id = world
        .id_by_name(COVERED)
        .map_err(|e| e.reason().to_string())?;
    let bytes = layout(eng, COVERED)?.encode(None, Some(&json!({ "to": to })))?;
    world
        .send_bytes(id, &bytes)
        .map_err(|e| e.reason().to_string())
}

fn warn(eng: &Engine, tick: u32, text: String) {
    eng.state
        .borrow_mut()
        .log
        .push(json!({ "tick": tick, "warning": true, "text": text }));
}

/// `change` on the world: at once between ticks, as the system returns
/// inside one.
fn apply(
    id: u32,
    eng: &Engine,
    change: impl FnOnce(&Engine, &mut World) -> Result<(), String> + 'static,
) -> Result<(), String> {
    let Some(f) = running(id) else {
        return change(eng, &mut *eng.world()?);
    };
    // SAFETY: the frame is published while its system runs.
    unsafe { f.ctx() }.defer(move |w| {
        engine(id)
            .and_then(|eng| change(&eng, w))
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e))
    });
    Ok(())
}

/// `og.loading.cover`.
pub fn og_loading_cover(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let d: LoadingCoverDesc = crate::host::wire::decode(desc, "desc")?;
    if d.to.is_empty() || d.to.len() > TO_BYTES {
        return Err(format!(
            "LoadingCoverDesc.to is {} bytes; name where the game is going in 1 to {TO_BYTES}",
            d.to.len()
        ));
    }
    let eng = engine(world)?;
    apply(world, &eng, move |eng, w| {
        write(
            eng,
            w,
            &State {
                to: d.to,
                ..State::default()
            },
        )
    })
}

/// `og.loading.stage`.
pub fn og_loading_stage(world: u32, desc: Option<&[u8]>) -> Result<(), String> {
    let d: LoadingStageDesc = crate::host::wire::decode(desc, "desc")?;
    if !(0.0..=1.0).contains(&d.fraction) {
        return Err(format!(
            "LoadingStageDesc.fraction is {}; give how far the build is, 0 to 1",
            d.fraction
        ));
    }
    let eng = engine(world)?;
    crate::present::loading::staged(&eng, d.fraction, &d.label);
    apply(world, &eng, move |eng, w| {
        let s = state(eng, w).unwrap_or_default();
        let reported = w.time().tick as u32;
        write(
            eng,
            w,
            &State {
                // Before the cover asked for is up, a stage is not its build's.
                building: s.building || s.to.is_empty(),
                fraction: d.fraction,
                reported,
                ..s
            },
        )
    })
}
