//! Audio events (`og.AudioEvent`): the `og.audioEvents` system, before
//! `og.audio`. A triggered event picks one of its sounds (weighted random,
//! round-robin or shuffle), jitters its volume and pitch, honours its
//! cooldown and voice limit, and spawns a voice entity: an
//! `og.AudioSource`, an `og.AudioEventVoice` and an `og.Parent` to the
//! event's entity (so a spatial event is heard where its entity is), or at
//! the place another system plays it ([`play_event`]). Voices that ended are
//! despawned the tick after.
//!
//! Each play draws from a random stream of its own, forked from the audio's
//! (`og.AudioMix.rng`, from the world's seed) by the tick, the event and which
//! of the tick's plays it is: a replay, a restore and a second run with the
//! same seed choose the same sounds at the same pitches, no play perturbs
//! another's or the game's own `og.Rng`, and a rollback that takes one play
//! back leaves the others as they were heard.

use crate::schema::{
    AudioEvent, AudioEventVoice, AudioMix, AudioSource, BUS_COUNT, MAX_BUSES, Parent, Transform,
    event_order,
};
use og_core::glam::Vec3;
use og_core::hash::StableHasher;
use og_core::{Reflect, Result, Rng};
use og_ecs::{Entity, QueryDesc, SystemContext, SystemDesc, World};
use std::collections::BTreeMap;

/// The system's name in the schedule.
pub const EVENTS_SYSTEM: &str = "og.audioEvents";

/// The label the audio random stream is forked from the world's seed with.
pub const RNG_LABEL: &str = "og.audio";

pub(crate) fn install(world: &mut World) -> Result<()> {
    world.add_system(
        SystemDesc::new(EVENTS_SYSTEM)
            .write::<AudioEvent>()
            .write::<AudioEventVoice>()
            .write::<AudioSource>()
            .write::<Parent>()
            .write::<Transform>()
            .read::<AudioMix>()
            // 0: events, 1: their voices.
            .query(QueryDesc::new().write::<AudioEvent>())
            .query(
                QueryDesc::new()
                    .read::<AudioEventVoice>()
                    .write::<AudioSource>(),
            ),
        run,
    )?;
    Ok(())
}

/// A voice of an event, as the tick finds it.
struct Live {
    e: Entity,
    play: u32,
}

/// The positions of `sounds` that hold a sound.
fn valid(ev: &AudioEvent) -> Vec<usize> {
    let s = ev.sounds.as_slice();
    (0..s.len()).filter(|&i| s[i] != 0).collect()
}

/// The position of the sound this play takes, drawing from `rng` as the
/// order needs (round-robin draws nothing).
fn pick(ev: &mut AudioEvent, rng: &mut Rng) -> Option<usize> {
    let ok = valid(ev);
    if ok.is_empty() {
        return None;
    }
    let i = match ev.order {
        event_order::ROUND_ROBIN => {
            if ev.played == 0 {
                ok[0]
            } else {
                *ok.iter()
                    .find(|&&i| i > ev.index as usize)
                    .unwrap_or(&ok[0])
            }
        }
        event_order::SHUFFLE => {
            // Each sound draws a lot, and the highest of those left plays: one
            // more or less in the bag seldom changes which.
            let lots: Vec<(u32, usize)> = ok.iter().map(|&i| (rng.next_u32(), i)).collect();
            let drawn = |free: &dyn Fn(usize) -> bool| lots.iter().filter(|l| free(l.1)).max();
            let (bag, last) = (ev.bag, ev.index as usize);
            let next = drawn(&|i| bag & (1 << i) == 0).or_else(|| {
                // A new round; never the one just played first.
                ev.bag = 0;
                drawn(&|i| ok.len() == 1 || ev.played == 0 || i != last)
            });
            let &(_, i) = next.expect("one is left of a full bag");
            ev.bag |= 1 << i;
            i
        }
        _ => {
            let w = ev.weights.as_slice();
            let weight = |i: usize| w.get(i).copied().unwrap_or(1.0).max(0.0);
            let total: f64 = ok.iter().map(|&i| f64::from(weight(i))).sum();
            let r = rng.next_f64();
            if total > 0.0 {
                let mut at = r * total;
                let mut chosen = *ok.last().expect("not empty");
                for &i in &ok {
                    let wi = f64::from(weight(i));
                    if at < wi {
                        chosen = i;
                        break;
                    }
                    at -= wi;
                }
                chosen
            } else {
                ok[(r * ok.len() as f64) as usize % ok.len()]
            }
        }
    };
    Some(i)
}

/// One play of an event, beside its own values.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct EventPlay {
    /// Where it is heard (world space); `None`: where the event's entity is.
    pub at: Option<Vec3>,
    /// Multiplies og.AudioEvent.volume.
    pub volume: f32,
    /// Multiplies og.AudioEvent.playbackRate.
    pub pitch: f32,
}

/// The components [`play_event`] needs its system to write.
pub const EVENT_WRITES: [&str; 6] = [
    AudioEvent::NAME,
    AudioEventVoice::NAME,
    AudioSource::NAME,
    Parent::NAME,
    Transform::NAME,
    AudioMix::NAME,
];

/// Plays the og.AudioEvent on `event` once for each of `plays`, in order, as
/// its `trigger` does: its pick, jitter, cooldown and voice limit. A play
/// never takes the voice of one before it in the same call. How many played.
pub fn play_event(ctx: &mut SystemContext<'_>, event: Entity, plays: &[EventPlay]) -> Result<u32> {
    let query = QueryDesc::new()
        .read::<AudioEventVoice>()
        .read::<AudioSource>();
    let voices: Vec<Entity> = (ctx.query_with(&query)?)
        .flat_map(|a| a.entities().to_vec())
        .collect();
    let mut live = Vec::new();
    for e in voices {
        let v = ctx.get::<AudioEventVoice>(e)?;
        if v.event == event.to_bits() && ctx.get::<AudioSource>(e)?.playing {
            live.push(Live { e, play: v.play });
        }
    }
    let mut ev = ctx.get::<AudioEvent>(event)?;
    let before = ev;
    let mut count = live.len() as u32;
    let audio = ctx.resource::<AudioMix>()?.rng;
    for (k, play) in plays.iter().enumerate() {
        let mut rng = stream(audio, ctx.time().tick, event, k as u64 + 1);
        start(ctx, event, &mut ev, (&mut live, &mut count), &mut rng, play)?;
    }
    ev.voices = count;
    if ev != before {
        ctx.set(event, ev)?;
    }
    Ok(ev.played.wrapping_sub(before.played))
}

/// The random stream of play `nth` of `event` in `tick` (0: its trigger's).
fn stream(audio: u32, tick: u64, event: Entity, nth: u64) -> Rng {
    let mut h = StableHasher::new();
    for v in [u64::from(audio), tick, event.to_bits(), nth] {
        h.write_u64(v);
    }
    let seed = h.finish();
    Rng::new((seed ^ (seed >> 32)) as u32)
}

/// One play of `ev` (on `e`), unless it cools down or its voices are full:
/// `live` are those from earlier ticks, `count` all of them.
fn start(
    ctx: &mut SystemContext<'_>,
    e: Entity,
    ev: &mut AudioEvent,
    (live, count): (&mut Vec<Live>, &mut u32),
    rng: &mut Rng,
    play: &EventPlay,
) -> Result<()> {
    let now = ctx.time().elapsed();
    if ev.played > 0 && now - ev.last < f64::from(ev.cooldown.max(0.0)) {
        return Ok(());
    }
    if ev.max_voices > 0 && *count >= ev.max_voices {
        // Stop the oldest; og.audio fades it this tick.
        let oldest = (0..live.len()).min_by_key(|&i| live[i].play);
        let Some(oldest) = oldest.filter(|_| ev.steal) else {
            return Ok(());
        };
        let oldest = live.swap_remove(oldest).e;
        let s = ctx.get::<AudioSource>(oldest)?;
        ctx.set(
            oldest,
            AudioSource {
                playing: false,
                ..s
            },
        )?;
        *count -= 1;
    }
    let Some(i) = pick(ev, rng) else {
        return Ok(());
    };
    let mut volume = ev.volume.max(0.0) * play.volume;
    if ev.volume_jitter > 0.0 {
        let db = rng.range_f32(-ev.volume_jitter, ev.volume_jitter);
        volume *= og_core::math::exp(db * (std::f32::consts::LN_10 / 20.0));
    }
    let mut pitch = ev.pitch * play.pitch;
    if ev.pitch_jitter > 0.0 {
        let semis = rng.range_f32(-ev.pitch_jitter, ev.pitch_jitter);
        pitch *= og_core::math::exp(semis * (std::f32::consts::LN_2 / 12.0));
    }
    let user_bus = if (BUS_COUNT as u32..MAX_BUSES as u32).contains(&ev.user_bus) {
        ev.user_bus
    } else {
        0
    };
    ev.played += 1;
    ev.index = i as u32;
    ev.last = now;
    let sound = ev.sounds.as_slice()[i];
    let source = AudioSource {
        sound,
        bus: ev.bus.min(BUS_COUNT as u32 - 1),
        volume,
        pitch,
        spatial: ev.spatial,
        occlude: ev.occlude,
        ref_distance: ev.ref_distance,
        max_distance: ev.max_distance,
        priority: ev.priority,
        user_bus,
        ..AudioSource::default()
    };
    let voice = AudioEventVoice {
        event: e.to_bits(),
        sound,
        play: ev.played,
    };
    match play.at {
        Some(position) => {
            let at = Transform {
                position,
                ..Transform::default()
            };
            ctx.spawn((source, voice, at))?;
        }
        None => {
            let parent = Parent {
                entity: e.to_bits(),
            };
            ctx.spawn((source, voice, parent, Transform::default()))?;
        }
    }
    *count += 1;
    Ok(())
}

fn run(ctx: &mut SystemContext<'_>) -> Result<()> {
    // The voices: ended ones (and those whose event is gone) despawned,
    // the others counted per event.
    let mut voices = Vec::new();
    for a in ctx.query(1)? {
        voices.extend_from_slice(a.entities());
    }
    let mut live: BTreeMap<u64, Vec<Live>> = BTreeMap::new();
    for e in voices {
        let v = ctx.get::<AudioEventVoice>(e)?;
        let s = ctx.get::<AudioSource>(e)?;
        let event = Entity::from_bits(v.event);
        if !s.playing || !ctx.is_alive(event) || ctx.get::<AudioEvent>(event).is_err() {
            ctx.despawn(e)?;
            continue;
        }
        let of_event = live.entry(v.event).or_default();
        of_event.push(Live { e, play: v.play });
    }

    let mut events = Vec::new();
    for a in ctx.query(0)? {
        events.extend_from_slice(a.entities());
    }
    let audio = ctx.resource::<AudioMix>()?.rng;
    for e in events {
        let mut ev = ctx.get::<AudioEvent>(e)?;
        let before = ev;
        let mut mine = live.remove(&e.to_bits()).unwrap_or_default();
        let mut count = mine.len() as u32;
        if std::mem::take(&mut ev.trigger) {
            let play = EventPlay {
                at: None,
                volume: 1.0,
                pitch: 1.0,
            };
            let mut rng = stream(audio, ctx.time().tick, e, 0);
            start(ctx, e, &mut ev, (&mut mine, &mut count), &mut rng, &play)?;
        }
        ev.voices = count;
        if ev != before {
            ctx.set(e, ev)?;
        }
    }
    Ok(())
}
