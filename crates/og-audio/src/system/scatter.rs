//! Sound scatters (`og.SoundScatter`): each tick's grains, as one-shot
//! starts for the mix to place and play ([`PlayAtDesc`], no entity).
//!
//! Every draw comes from the engine's seeded stream for audio
//! (`og.AudioMix.rng`), in the scatters' entity order and each grain's
//! order: a replay, a restore and a second run with the same seed scatter
//! the same grains.

use super::tick::{Places, clamp_pitch, collect_entities};
use super::*;
use crate::schema::{SCATTER_VOICES, SoundScatter};
use og_core::Rng;

/// The share of a burst still to come that one tick emits: 95% of it
/// within `burst_time`, densest first, as debris settles.
fn burst_share(dt: f32, burst_time: f32) -> f32 {
    if burst_time <= dt {
        return 1.0;
    }
    1.0 - og_core::math::exp(-3.0 * dt / burst_time)
}

/// This tick's grains of every scatter.
pub(super) fn emit(
    ctx: &mut SystemContext<'_>,
    places: &Places,
    bank: &SoundBank,
) -> Result<Vec<PlayAtDesc>> {
    let entities = collect_entities(ctx, 9)?;
    if entities.is_empty() {
        return Ok(Vec::new());
    }
    let time = ctx.time();
    let (now, dt) = (time.elapsed() as f32, time.dt());
    let mut mix = *ctx.resource::<AudioMix>()?;
    let mut rng = Rng::default();
    rng.restore(mix.rng);
    let mut grains = Vec::new();
    for e in entities {
        let mut sc = ctx.get::<SoundScatter>(e)?;
        let before = sc;
        let mut busy: Vec<f32> = sc
            .busy
            .as_slice()
            .iter()
            .copied()
            .filter(|&end| end > now)
            .collect();
        let sounds: Vec<u64> = sc
            .sounds
            .as_slice()
            .iter()
            .copied()
            .filter(|&s| s != 0)
            .collect();
        let mut count = 0u32;
        if sc.playing && sc.rate > 0.0 {
            sc.owed += sc.rate * dt;
            count = sc.owed as u32;
            sc.owed -= count as f32;
        } else {
            sc.owed = 0.0;
        }
        if sc.burst > 0 {
            let share = burst_share(dt, sc.burst_time);
            let n = ((sc.burst as f32 * share).ceil() as u32).clamp(1, sc.burst);
            sc.burst -= n;
            count += n;
        }
        let budget = (sc.max_voices as usize).clamp(1, SCATTER_VOICES);
        let frame = (count > 0 && !sounds.is_empty())
            .then(|| places.world(ctx, e))
            .transpose()?;
        for _ in 0..if frame.is_some() { count } else { 0 } {
            let frame = frame.expect("checked");
            // Every grain draws alike, dropped or not, so the budget
            // never shifts the grains after it.
            let sound = sounds[rng.integer(0, sounds.len() as i64 - 1) as usize];
            let at = Vec3::new(
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
                rng.range_f32(-1.0, 1.0),
            ) * sc.extent;
            let db = rng.range_f32(-1.0, 1.0) * sc.volume_jitter.max(0.0);
            let semis = rng.range_f32(-1.0, 1.0) * sc.pitch_jitter.max(0.0);
            let start = rng.range_f32(0.0, 1.0) * sc.offset_jitter.clamp(0.0, 0.9);
            let Some((rate, frames)) = bank.info(sound) else {
                continue;
            };
            if busy.len() >= budget {
                sc.dropped = sc.dropped.wrapping_add(1);
                continue;
            }
            let pitch =
                clamp_pitch(sc.pitch * og_core::math::exp(semis * (std::f32::consts::LN_2 / 12.0)));
            let seconds = frames as f32 * (1.0 - start) / (rate.max(1) as f32 * pitch);
            busy.push(now + seconds);
            sc.emitted = sc.emitted.wrapping_add(1);
            grains.push(PlayAtDesc {
                sound,
                position: sc
                    .spatial
                    .then(|| frame.position + frame.quaternion * (at * frame.scale)),
                entity: Some(e),
                bus: sc.bus.min(BUS_COUNT as u32 - 1) as u8,
                volume: sc.volume.max(0.0)
                    * og_core::math::exp(db * (std::f32::consts::LN_10 / 20.0)),
                pitch,
                ref_distance: sc.ref_distance,
                max_distance: sc.max_distance,
                start,
                ..PlayAtDesc::default()
            });
        }
        sc.busy = og_core::List::from_slice(&busy)?;
        if sc != before {
            ctx.set(e, sc)?;
        }
    }
    if rng.save() != mix.rng {
        mix.rng = rng.save();
        *ctx.resource_mut::<AudioMix>()? = mix;
    }
    Ok(grains)
}
