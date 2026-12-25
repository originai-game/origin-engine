use super::*;

// ---------------------------------------------------------------------------
// The spawn schedule (computed on the CPU for both paths).
// ---------------------------------------------------------------------------

/// What one tick of a system does.
#[derive(Clone, Debug, PartialEq)]
pub struct TickStep {
    pub tick: u64,
    /// Seconds since the system started, at the end of this tick.
    pub time: f32,
    /// The index of the first particle spawned this tick.
    pub first: u64,
    /// Bursts first, then time-rate spawns, then distance crossings.
    pub count: u32,
    pub bursts: u32,
    pub distance_count: u32,
    /// Fractions of the tick to the first crossing and between crossings.
    pub distance_phase: [f32; 2],
    /// The emitter's transform during this tick.
    pub transform: Mat4,
    /// The emitter's transform at the start of this tick (for sub-tick spawn
    /// interpolation along continuous motion; `None` after a reset or burst).
    pub prev_transform: Option<Mat4>,
    /// The seconds of particle time this tick takes: the tick's length
    /// times the system's time scale.
    pub dt: f32,
    /// The emitter's velocity during this tick (its translation's move
    /// since the last tick/frame; 0 after a reset).
    pub velocity: Vec3,
    /// The air during this tick, including local motors.
    pub air: Arc<Air>,
    /// Where its seeking particles go, in `transform`'s frame.
    pub target: Vec3,
    /// System-level emission share during this tick (0..1).
    pub emission: f32,
    /// A step rebuilding a past the game has already lived: a prewarm's,
    /// or a restart's before the tick it reaches. It reports no events.
    pub replay: bool,
}

/// Virtual elapsed seconds prepended at `start_tick` when `prewarm` is enabled
/// on a looping emitter.
pub fn prewarm_seconds(e: &ParticleEmitter) -> f64 {
    if e.prewarm && e.looping {
        f64::from(e.max_lifetime().max(e.duration).max(0.0))
    } else {
        0.0
    }
}

/// Cumulative particles spawned by world distance traveled (`rate_over_distance`).
pub(super) fn dist_spawned(e: &ParticleEmitter, distance: f64) -> u64 {
    if e.rate_over_distance <= 0.0 || distance <= 0.0 {
        return 0;
    }
    (distance * f64::from(e.rate_over_distance)).floor() as u64
}

/// How many bursts (summed counts) have fired strictly before `end` seconds
/// into one cycle of `duration` seconds (a repeat at or past it is cut off).
fn bursts_in_cycle(bursts: &[Burst], end: f64, duration: f64) -> u64 {
    let limit = end.min(duration);
    bursts.iter().fold(0u64, |n, b| {
        n.saturating_add(u64::from(b.count).saturating_mul(repeats_before(b, limit)))
    })
}

/// How many of a burst's repeats fire strictly before `limit` seconds into
/// its cycle: closed form, however many cycles it repeats.
fn repeats_before(b: &Burst, limit: f64) -> u64 {
    let cycles = u64::from(b.cycles.max(1));
    let time = f64::from(b.time.max(0.0));
    let interval = f64::from(b.interval.max(0.0));
    if time >= limit {
        return 0;
    }
    if interval <= 0.0 {
        return cycles;
    }
    // Repeat `i` fires at `time + i * interval`; the division's rounding
    // is settled against that sum, the time a repeat fires at.
    let at = |i: u64| time + i as f64 * interval;
    let mut k = (((limit - time) / interval).ceil() as u64).min(cycles);
    while k > 0 && at(k - 1) >= limit {
        k -= 1;
    }
    while k < cycles && at(k) < limit {
        k += 1;
    }
    k
}

/// Particles spawned with a spawn time before `elapsed` seconds:
/// (continuous, bursts).
pub(super) fn spawned_before(e: &ParticleEmitter, elapsed: f64, stop: f64) -> (u64, u64) {
    // A one-shot of no duration is an instant: its bursts at 0 fire. A
    // looping emitter's cycle is never 0 ([`ParticleEmitter::validate`]).
    let duration = (e.duration.max(0.0) as f64).max(1e-6);
    let end = if e.looping {
        elapsed.min(stop)
    } else {
        elapsed.min(stop).min(duration)
    };
    if end <= 0.0 {
        return (0, 0);
    }
    let continuous = match &e.rate_over_time {
        None => (e.rate.max(0.0) as f64 * end).floor() as u64,
        // The rate's integral over whole cycles and the part of the last.
        Some(c) => {
            let cycle = |t: f64| f64::from(c.integral((t / duration) as f32).max(0.0)) * duration;
            let full = (end / duration).floor();
            let area = full * cycle(duration) + cycle(end - full * duration);
            (e.rate.max(0.0) as f64 * area).floor() as u64
        }
    };
    let bursts = if e.looping {
        let full = (end / duration).floor();
        let per_cycle = bursts_in_cycle(&e.bursts, duration, duration);
        (full as u64)
            .saturating_mul(per_cycle)
            .saturating_add(bursts_in_cycle(&e.bursts, end - full * duration, duration))
    } else {
        bursts_in_cycle(&e.bursts, end, duration)
    };
    (continuous, bursts)
}

/// The spawns between two [`spawned_before`] counts, the earlier first:
/// the index of the first, how many (bursts and continuous) and how many
/// of them are bursts. The counts never fall (a rate is never negative:
/// [`ParticleEmitter::validate`]); were one to, nothing spawns.
fn spawns_between((c0, b0): (u64, u64), (c1, b1): (u64, u64)) -> (u64, u64, u64) {
    let bursts = b1.saturating_sub(b0);
    (
        c0.saturating_add(b0),
        c1.saturating_sub(c0).saturating_add(bursts),
        bursts,
    )
}

/// The spawn indices `from..to` a system may hold alive once `clock` has
/// stepped its tick `sys.tick`: `to` the next it spawns, `from` the first
/// spawned within its longest lifetime of the system's own time (two ticks
/// wider: a particle's age adds up in f32 on its slot, this range from the
/// f64 clock, and rounding must never leave a living one out). Spawn index `i` is in
/// slot `i % max_particles`, so every slot outside the range is dead and a
/// draw of only these slots draws the same. A system slowed or frozen by
/// its time scale keeps its old particles in range, as they keep living.
pub fn live_spawns(
    e: &ParticleEmitter,
    sys: &ParticleSystem,
    tick_rate: f32,
    clock: &ParticleClock,
) -> std::ops::Range<u64> {
    if sys.tick < sys.start_tick {
        return 0..0;
    }
    let dt = 1.0 / tick_rate.max(1e-3) as f64;
    let stop = clock.stop_time(sys.stop_tick, sys.start_tick, dt);
    let index = |t: f64| {
        let (c, b) = spawned_before(e, t, stop);
        c.saturating_add(b)
    };
    let now = clock.at(sys.tick + 1, dt);
    if e.rate_over_distance > 0.0 {
        let total = index(now).saturating_add(dist_spawned(e, clock.distance));
        if total == 0 {
            return 0..0;
        }
        return total.saturating_sub(u64::from(e.max_particles))..total;
    }
    // Keep at least two normal ticks of safety margin even when frozen (scale == 0).
    let reach = f64::from(e.max_lifetime()) + 2.0 * dt * f64::from(clock.scale.max(1.0));
    let to = index(now);
    index(now - reach).min(to)..to
}

/// The spawns of `tick` for a system with distance interval `[d0, d1]`.
#[allow(clippy::too_many_arguments)]
fn tick_step_at(
    e: &ParticleEmitter,
    sys: &ParticleSystem,
    tick: u64,
    tick_rate: f32,
    transform: Mat4,
    clock: &ParticleClock,
    d0: f64,
    d1: f64,
) -> TickStep {
    let dt = 1.0 / tick_rate.max(1e-3) as f64;
    let stop_tick = sys.stop_tick.map(|s| s.max(sys.start_tick));
    let stop = clock.stop_time(sys.stop_tick, sys.start_tick, dt);
    let m0 = dist_spawned(e, d0);
    let m1 = dist_spawned(e, d1);
    let (time, first, count, bursts) = if tick < sys.start_tick {
        (0.0, 0, 0, 0)
    } else if stop_tick.is_some_and(|s| tick >= s) {
        // Already at or past stop_tick: never spawn new particles even if a
        // later time_scale change shifts `clock.at(stop_tick, dt)`.
        let (t0, t1) = (clock.at(tick, dt), clock.at(tick + 1, dt));
        let (c0, b0) = spawned_before(e, t0, stop);
        (t1 as f32, c0.saturating_add(b0).saturating_add(m0), 0, 0)
    } else {
        let (t0, t1) = (clock.at(tick, dt), clock.at(tick + 1, dt));
        let (c0, b0) = spawned_before(e, t0, stop);
        let (c1, b1) = spawned_before(e, t1, stop);
        let (first, count, bursts) = spawns_between((c0, b0), (c1, b1));
        let dist = m1.saturating_sub(m0);
        (
            t1 as f32,
            first.saturating_add(m0),
            count.saturating_add(dist).min(u32::MAX as u64) as u32,
            bursts.min(u32::MAX as u64) as u32,
        )
    };
    // Keep the fractional metre carried from earlier ticks. Pooling these
    // with time-rate spawns would move every crossing when a timer fires.
    let distance_count = m1.saturating_sub(m0).min(u64::from(count)) as u32;
    let distance_phase = if distance_count == 0 {
        [0.0; 2]
    } else {
        let rate = f64::from(e.rate_over_distance);
        let stride = 1.0 / ((d1 - d0) * rate);
        [((1.0 - (d0 * rate).fract()) * stride) as f32, stride as f32]
    };
    TickStep {
        tick,
        time,
        first,
        count,
        bursts,
        distance_count,
        distance_phase,
        transform,
        prev_transform: None,
        dt: (1.0 / tick_rate.max(1e-3)) * clock.scale,
        velocity: Vec3::ZERO,
        air: sys.air.clone(),
        target: sys.target,
        emission: sys.emission,
        replay: false,
    }
}

/// The spawns of `tick` for a system.
pub fn tick_step(
    e: &ParticleEmitter,
    sys: &ParticleSystem,
    tick: u64,
    tick_rate: f32,
    transform: Mat4,
    clock: &ParticleClock,
) -> TickStep {
    tick_step_at(
        e,
        sys,
        tick,
        tick_rate,
        transform,
        clock,
        clock.distance,
        clock.distance,
    )
}

/// Prepends virtual pre-warm steps ending at `prewarm_seconds(e)` so a looping
/// `prewarm` emitter starts full at `sys.start_tick` (even when `start_tick == 0`).
#[allow(clippy::too_many_arguments)]
fn push_prewarm_steps(
    e: &ParticleEmitter,
    sys: &ParticleSystem,
    window: u64,
    scale: f32,
    dt: f64,
    transform: Mat4,
    air: &Arc<Air>,
    emission: f32,
    steps: &mut Vec<TickStep>,
) {
    let prewarm_s = prewarm_seconds(e);
    if prewarm_s <= 0.0 || sys.tick < sys.start_tick {
        return;
    }
    let pre_scale = if scale > 0.0 { scale } else { 1.0 };
    let pre_dt = dt * f64::from(pre_scale);
    if pre_dt <= 0.0 {
        return;
    }
    let real_n = sys.tick - sys.start_tick + 1;
    let rem = window.saturating_sub(real_n);
    if rem == 0 {
        return;
    }
    let total_pre = (prewarm_s / pre_dt).ceil() as u64;
    let run_pre = total_pre.min(rem);
    for j in (0..run_pre).rev() {
        let t_end = (prewarm_s - j as f64 * pre_dt).max(0.0);
        let t_start = (t_end - pre_dt).max(0.0);
        let (first, count, bursts) = spawns_between(
            spawned_before(e, t_start, f64::INFINITY),
            spawned_before(e, t_end, f64::INFINITY),
        );
        steps.push(TickStep {
            tick: sys.start_tick,
            time: t_end as f32,
            first,
            count: count.min(u32::MAX as u64) as u32,
            bursts: bursts.min(u32::MAX as u64) as u32,
            distance_count: 0,
            distance_phase: [0.0; 2],
            transform,
            prev_transform: None,
            dt: (t_end - t_start) as f32,
            velocity: Vec3::ZERO,
            air: air.clone(),
            target: sys.target,
            emission,
            replay: true,
        });
    }
}

/// The ticks a system's state (with its sub-emitters', `subs`) must step
/// through to reach `sys.tick`,
/// written over `steps` (a buffer the caller keeps, so a system stepped
/// every tick plans without allocating), and whether it restarts from
/// empty.
///
/// With `history` holding the tick before `sys.tick`, every tick before
/// `sys.tick` steps as recorded (its transform, start, stop, scale, air,
/// emission and clock), and `sys.tick` from the clock the tick before left;
/// a restart replays the window from its first recorded tick, or from the
/// start tick when that is later: a system first recorded after its start
/// (spawned in its start tick) steps the ticks before its first record as
/// that record (its clock runs from the start). Without, the
/// frame's system stands for them: `clock` is re-anchored at the system's
/// time scale, from its start on a reset or `start_tick` change, else from
/// the first tick not yet stepped, and a moving emitter spawns along the
/// path between the frames.
#[allow(clippy::too_many_arguments)]
pub fn plan_ticks(
    e: &ParticleEmitter,
    subs: &[Option<&ParticleEmitter>],
    sys: &ParticleSystem,
    last_tick: Option<u64>,
    prev_transform: Option<Mat4>,
    tick_rate: f32,
    clock: &mut ParticleClock,
    history: Option<&ParticleHistory>,
    steps: &mut Vec<TickStep>,
) -> bool {
    steps.clear();
    let scale = time_scale(sys);
    let window = window(family_lifetime(e, subs), scale, tick_rate);
    let rate = tick_rate.max(1e-3);
    let dt = 1.0 / rate as f64;
    let start_changed = last_tick.is_some() && clock.start_tick != sys.start_tick;
    let just_started = !start_changed
        && last_tick.is_some_and(|l| l < sys.start_tick)
        && sys.tick >= sys.start_tick;
    if sys.tick < sys.start_tick {
        let reset = last_tick.is_none() || start_changed;
        *clock = ParticleClock::at_start(e, sys.start_tick, scale);
        return reset;
    }
    let before = sys.tick.checked_sub(1);
    if let Some((h, prev)) = history
        .zip(before)
        .and_then(|(h, b)| Some((h, h.at(b)?)))
        .filter(|(_, prev)| prev.start_tick == sys.start_tick)
    {
        // The ticks from the start to the first record step as that record.
        let front = h.ticks.front();
        let first = front.map_or(sys.tick, |t| t.tick.min(sys.start_tick));
        let rec = |t: u64| {
            h.at(t)
                .or(front.filter(|f| t >= sys.start_tick && t < f.tick))
        };
        let (reset, from) = match last_tick {
            Some(last)
                if !start_changed
                    && sys.tick >= last
                    && sys.tick - last <= window
                    && last + 1 >= first =>
            {
                (false, (last + 1).max(sys.start_tick))
            }
            _ => (
                true,
                sys.tick
                    .saturating_sub(window - 1)
                    .max(first)
                    .max(sys.start_tick),
            ),
        };
        if (reset || just_started) && from == sys.start_tick {
            let (first_transform, first_air, first_emission) =
                match rec(from).filter(|_| from < sys.tick) {
                    Some(r) => (r.transform, &r.air, r.emission),
                    None => (sys.transform, &sys.air, sys.emission),
                };
            push_prewarm_steps(
                e,
                sys,
                window,
                scale,
                dt,
                first_transform,
                first_air,
                first_emission,
                steps,
            );
        }
        *clock = advance_clock(e, prev.clock, sys, sys.tick, dt, Some(prev.transform));
        let now = *clock;
        steps.extend((from..=sys.tick).map(|t| {
            let prev_rec = t.checked_sub(1).and_then(rec);
            let prev_m = prev_rec
                .map(|r| r.transform)
                .or_else(|| (!reset && t == from).then_some(prev_transform).flatten());
            let mut step = match rec(t).filter(|_| t < sys.tick) {
                Some(r) => {
                    let at = ParticleSystem {
                        transform: r.transform,
                        start_tick: r.start_tick,
                        stop_tick: r.stop_tick,
                        time_scale: r.time_scale,
                        air: r.air.clone(),
                        target: r.target,
                        emission: r.emission,
                        tick: t,
                        ..*sys
                    };
                    let d0 = prev_rec.map_or(r.clock.distance, |p| p.clock.distance);
                    tick_step_at(
                        e,
                        &at,
                        t,
                        tick_rate,
                        r.transform,
                        &r.clock,
                        d0,
                        r.clock.distance,
                    )
                }
                None => tick_step_at(
                    e,
                    sys,
                    t,
                    tick_rate,
                    sys.transform,
                    &now,
                    prev.clock.distance,
                    now.distance,
                ),
            };
            if let Some(pm) = prev_m {
                step.prev_transform = Some(pm);
                step.velocity = (step.transform.w_axis - pm.w_axis).truncate() * rate;
            }
            step.replay = reset && t < sys.tick;
            step
        }));
        return reset;
    }
    let (reset, from) = match last_tick {
        Some(last) if !start_changed && sys.tick >= last && sys.tick - last <= window => {
            (false, (last + 1).max(sys.start_tick))
        }
        _ => (
            true,
            sys.tick.saturating_sub(window - 1).max(sys.start_tick),
        ),
    };
    if reset {
        *clock = ParticleClock::at_start(e, sys.start_tick, scale);
    }
    if (reset || just_started) && from == sys.start_tick {
        push_prewarm_steps(
            e,
            sys,
            window,
            scale,
            dt,
            sys.transform,
            &sys.air,
            sys.emission,
            steps,
        );
    }
    let n = (from..=sys.tick).count();
    let velocity = match (reset, prev_transform) {
        (false, Some(prev)) if n > 0 => {
            (sys.transform.w_axis - prev.w_axis).truncate() * (rate / n as f32)
        }
        _ => Vec3::ZERO,
    };
    for (i, t) in (from..=sys.tick).enumerate() {
        // Moving emitters spawn along the path between the frames.
        let (prev_m, transform) = match (reset, prev_transform) {
            (false, Some(prev)) if n > 0 => {
                let mut m0 = sys.transform;
                let mut m1 = sys.transform;
                if n > 1 {
                    let f0 = i as f32 / n as f32;
                    let f1 = (i + 1) as f32 / n as f32;
                    m0.w_axis = prev.w_axis.lerp(sys.transform.w_axis, f0);
                    m1.w_axis = prev.w_axis.lerp(sys.transform.w_axis, f1);
                } else {
                    m0 = prev;
                }
                (Some(m0), m1)
            }
            _ => (None, sys.transform),
        };
        let d0 = clock.distance;
        let step_sys = ParticleSystem {
            transform,
            ..sys.clone()
        };
        *clock = advance_clock(e, *clock, &step_sys, t, dt, prev_m);
        let d1 = clock.distance;
        steps.push(TickStep {
            prev_transform: prev_m,
            velocity,
            replay: reset && t < sys.tick,
            ..tick_step_at(e, &step_sys, t, tick_rate, transform, clock, d0, d1)
        });
    }
    reset
}
