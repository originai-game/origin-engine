use super::*;

/// One running emitter this frame. The renderer keeps its particles by
/// `id` between frames (a system absent from a frame is dropped).
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleSystem {
    /// Stable identity (the entity's id): state is kept per id.
    pub id: u64,
    pub emitter: EmitterHandle,
    /// The emitter's local to world transform at the tick: what the
    /// simulation spawns from and steps with.
    pub transform: Mat4,
    /// Where the frame draws the emitter, in `transform`'s frame: the
    /// emitter is drawn at `transform * drawn` (a display frame between
    /// ticks: the blend of the tick before's place and the tick's), its
    /// local-space particles with it. The identity draws the tick. Picture
    /// only, and relative so a move of the render origin leaves it as it is.
    pub drawn: Mat4,
    /// How far before the tick the frame is drawn, as a share of a tick
    /// (0 to 1; 0 draws the tick): every particle is drawn as it was that
    /// much of its own time earlier, and one born since is not drawn.
    pub behind: f32,
    pub seed: u64,
    /// The tick emission started.
    pub start_tick: u64,
    /// Emission stops at this tick (the particles live out); `None` keeps
    /// emitting while the emitter's cycle does.
    pub stop_tick: Option<u64>,
    /// The system's clock: the game's tick (hold it still for hit-stop).
    pub tick: u64,
    /// How fast its particles' time runs against the tick: 1 normal, 0.25 a
    /// quarter speed, 0 frozen (og.TimeGroup's group scale). Spawning,
    /// ageing and motion all run on it; the tick still says how far to step.
    pub time_scale: f32,
    /// The tick's world-space wind and motors, sampled at each particle.
    pub air: Arc<Air>,
    /// Where its emitter's seeking particles go ([`ParticleEmitter::seek`]), in
    /// `transform`'s frame: its own place by default.
    pub target: Vec3,
    /// Multiplies its emitter's colour (linear): a composed effect
    /// instance's tint. 1 draws the emitter as it is.
    pub tint: Vec3,
    /// Multiplies its emitter's alpha (0..1), on the particles that are
    /// alive too.
    pub opacity: f32,
    /// Multiplies its emitter's `emission` (0..1): a composed effect
    /// instance's share of the particles born.
    pub emission: f32,
    /// Radians it turns the hue of every colour it draws, about the grey
    /// axis (the WGSL library's `hue_rotate`): a composed effect
    /// instance's hue. 0 draws it as it is.
    pub hue: f32,
    /// A sprite-mode emitter's ([`ParticleRender::Sprite`]) layer in the
    /// 2D sprite order instead of its own (a layered composed effect's);
    /// `None` keeps the emitter's. Its sub-emitters keep theirs.
    pub layer: Option<i32>,
}

impl ParticleSystem {
    pub fn new(id: u64, emitter: EmitterHandle, transform: Mat4, seed: u64, tick: u64) -> Self {
        ParticleSystem {
            id,
            emitter,
            transform,
            drawn: Mat4::IDENTITY,
            behind: 0.0,
            seed,
            start_tick: 0,
            stop_tick: None,
            tick,
            time_scale: 1.0,
            air: Arc::default(),
            target: Vec3::ZERO,
            tint: Vec3::ONE,
            opacity: 1.0,
            emission: 1.0,
            hue: 0.0,
            layer: None,
        }
    }

    /// The emitter's transform as the frame draws it (`transform * drawn`;
    /// `transform` itself at the tick).
    pub fn drawn_transform(&self) -> Mat4 {
        if self.drawn == Mat4::IDENTITY {
            self.transform
        } else {
            self.transform * self.drawn
        }
    }

    /// The drawn instant against the tick in the system's own seconds at
    /// `tick_rate`: `-behind` of a tick at its time scale (0 at the tick).
    pub fn present_seconds(&self, tick_rate: f32) -> f32 {
        if self.behind.is_nan() || self.behind <= 0.0 {
            return 0.0;
        }
        -self.behind.min(1.0) / tick_rate.max(1e-3) * time_scale(self)
    }
}

/// A system's time against the tick, piecewise: from `tick` on, its time
/// runs from `time` seconds at `scale` (re-anchored where the scale
/// changes). At scale 1 from the start tick it is the tick's own time,
/// computed as before, so an unscaled system steps bit for bit as it did.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ParticleClock {
    pub tick: u64,
    pub time: f64,
    pub scale: f32,
    /// The `start_tick` this clock belongs to; changing `start_tick` resets it.
    pub start_tick: u64,
    /// Cached `(stop_tick, emitter_time)` once the system reaches `stop_tick`,
    /// so later `time_scale` changes never shift when emission stopped.
    pub stop: Option<(u64, f64)>,
    /// Cumulative world distance moved while actively emitting since
    /// `start_tick` (drives [`ParticleEmitter::rate_over_distance`]).
    pub distance: f64,
}

impl ParticleClock {
    /// A fresh clock anchored at `start_tick` with any looping prewarm offset.
    pub fn at_start(e: &ParticleEmitter, start_tick: u64, scale: f32) -> Self {
        ParticleClock {
            tick: start_tick,
            time: prewarm_seconds(e),
            scale,
            start_tick,
            stop: None,
            distance: 0.0,
        }
    }

    /// Seconds of the system's time at the start of `tick`.
    pub fn at(&self, tick: u64, dt: f64) -> f64 {
        self.time + tick.saturating_sub(self.tick) as f64 * (dt * f64::from(self.scale))
    }

    /// Seconds of emitter time at `stop_tick` (or infinity without one),
    /// preferring the latched time once `stop_tick` was reached.
    pub fn stop_time(&self, stop_tick: Option<u64>, start_tick: u64, dt: f64) -> f64 {
        let Some(s) = stop_tick.map(|s| s.max(start_tick)) else {
            return f64::INFINITY;
        };
        if let Some((saved, t)) = self.stop
            && saved == s
        {
            return t;
        }
        self.at(s, dt)
    }
}

/// One tick of a particle system as that tick left it: what its spawns and
/// steps on that tick read ([`ParticleHistory`]).
#[derive(Clone, Debug, PartialEq)]
pub struct ParticleTick {
    pub tick: u64,
    pub transform: Mat4,
    pub start_tick: u64,
    pub stop_tick: Option<u64>,
    pub time_scale: f32,
    pub air: Arc<Air>,
    pub target: Vec3,
    pub emission: f32,
    /// The system's clock as stepping one tick at a time leaves it.
    pub clock: ParticleClock,
}

/// A particle system's ticks, as many as its live particles can come from
/// (one lifetime at its time scale), recorded as each tick ends whether or
/// not a frame was drawn (og-render's `RenderScene::particle_history`). The renderer
/// steps a system through the ticks it has not drawn from these, not from
/// the frame's system alone, so its particles are a function of the ticks:
/// the same after a frame on every tick, after ticks stepped without frames
/// and after a restore that brought the history back.
/// Presentation state: never the world's.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct ParticleHistory {
    pub(crate) ticks: std::collections::VecDeque<ParticleTick>,
}

impl ParticleHistory {
    /// Records `sys` at its tick: its clock follows the tick before's as a
    /// tick-by-tick step would (re-anchored where the scale changes, from
    /// the start tick after a gap or restart), and ticks no live particle
    /// (its own or, `subs` being its sub-emitters' emitters, theirs) can
    /// come from any more are dropped. The same tick again replaces it (a
    /// held clock).
    pub fn record(
        &mut self,
        e: &ParticleEmitter,
        subs: &[Option<&ParticleEmitter>],
        sys: &ParticleSystem,
        tick_rate: f32,
    ) {
        let scale = time_scale(sys);
        let dt = 1.0 / tick_rate.max(1e-3) as f64;
        // The same tick again (a held clock), or ticks a rewind took back
        // (og.net's rollback): recorded again from the tick before.
        while self.ticks.back().is_some_and(|t| t.tick >= sys.tick) {
            self.ticks.pop_back();
        }
        let clock = match self.ticks.back() {
            Some(t) if t.tick + 1 == sys.tick && t.start_tick == sys.start_tick => {
                advance_clock(e, t.clock, sys, sys.tick, dt, Some(t.transform))
            }
            _ => {
                self.ticks.clear();
                advance_clock(
                    e,
                    ParticleClock::at_start(e, sys.start_tick, scale),
                    sys,
                    sys.tick,
                    dt,
                    None,
                )
            }
        };
        self.ticks.push_back(ParticleTick {
            tick: sys.tick,
            transform: sys.transform,
            start_tick: sys.start_tick,
            stop_tick: sys.stop_tick,
            time_scale: scale,
            air: sys.air.clone(),
            target: sys.target,
            emission: sys.emission,
            clock,
        });
        let window = window(family_lifetime(e, subs), scale, tick_rate);
        while self
            .ticks
            .front()
            .is_some_and(|t| t.tick + window <= sys.tick)
        {
            self.ticks.pop_front();
        }
    }

    /// Tick `tick`'s record.
    pub fn at(&self, tick: u64) -> Option<&ParticleTick> {
        let first = self.ticks.front()?.tick;
        self.ticks
            .get(usize::try_from(tick.checked_sub(first)?).ok()?)
            .filter(|t| t.tick == tick)
    }

    /// The ticks recorded, oldest first.
    pub fn ticks(&self) -> impl Iterator<Item = &ParticleTick> {
        self.ticks.iter()
    }

    /// Translates every recorded emitter transform by `delta` (render origin rebase).
    pub fn shift(&mut self, delta: Vec3) {
        for r in &mut self.ticks {
            r.transform.w_axis.x += delta.x;
            r.transform.w_axis.y += delta.y;
            r.transform.w_axis.z += delta.z;
            shift_particle_air(&mut r.air, delta);
        }
    }
}

/// Keep the sampled gusts and motor centres in the same render frame as the particles.
pub fn shift_particle_air(air: &mut Arc<Air>, delta: Vec3) {
    if air.gusts.amount > 0.0 || !air.motors.is_empty() {
        Arc::make_mut(air).shift(delta);
    }
}

/// `sys`'s time scale (non-finite as 1, negative as 0).
pub fn time_scale(sys: &ParticleSystem) -> f32 {
    if sys.time_scale.is_finite() {
        sys.time_scale.max(0.0)
    } else {
        1.0
    }
}

/// Advances `clock` from the tick before `tick` to `tick`: restarts cleanly
/// on `start_tick` changes, stays anchored at `start_tick` while delayed,
/// re-anchors on `time_scale` changes, latches `stop_tick`, and accumulates
/// world distance moved while emitting for `rate_over_distance`.
pub(crate) fn advance_clock(
    e: &ParticleEmitter,
    clock: ParticleClock,
    sys: &ParticleSystem,
    tick: u64,
    dt: f64,
    prev_transform: Option<Mat4>,
) -> ParticleClock {
    let scale = time_scale(sys);
    if clock.start_tick != sys.start_tick || tick < sys.start_tick {
        return ParticleClock::at_start(e, sys.start_tick, scale);
    }
    let mut next = if tick == sys.start_tick {
        ParticleClock::at_start(e, sys.start_tick, scale)
    } else if clock.scale == scale {
        clock
    } else {
        ParticleClock {
            tick,
            time: clock.at(tick, dt),
            scale,
            start_tick: clock.start_tick,
            stop: clock.stop,
            distance: clock.distance,
        }
    };
    next.stop = match sys.stop_tick.map(|s| s.max(sys.start_tick)) {
        None => None,
        Some(s) => match next.stop {
            Some((saved, t)) if saved == s => Some((saved, t)),
            _ if tick >= s => Some((s, next.at(s, dt))),
            _ => None,
        },
    };
    if e.rate_over_distance > 0.0
        && scale > 0.0
        && let Some(pm) = prev_transform
    {
        let stop_tick = sys.stop_tick.map(|s| s.max(sys.start_tick));
        let stopped = stop_tick.is_some_and(|s| tick >= s);
        let duration = (e.duration.max(0.0) as f64).max(1e-6);
        let t0 = next.at(tick, dt);
        if !stopped && (e.looping || t0 < duration) {
            let delta = (sys.transform.w_axis - pm.w_axis).truncate().length();
            if delta.is_finite() {
                next.distance += f64::from(delta);
            }
        }
    }
    next
}

/// How long after the tick that made it a particle of `e`'s family can
/// still be seen: its own lifetime, then the longest of its sub-emitters'
/// (`subs`, `e.sub_emitters`' emitters in order), whose particle can be
/// born as its parent dies.
pub fn family_lifetime(e: &ParticleEmitter, subs: &[Option<&ParticleEmitter>]) -> f32 {
    let child = subs
        .iter()
        .take(e.sub_emitters.len())
        .flatten()
        .map(|c| c.max_lifetime())
        .fold(0.0, f32::max);
    e.max_lifetime() + child
}

/// A family's lifetime ([`family_lifetime`]) in ticks at `scale` (slowed
/// particles live more ticks), replayed at most 16 normal lifetimes back.
pub(crate) fn window(life: f32, scale: f32, tick_rate: f32) -> u64 {
    let window = (life as f64 * tick_rate as f64).ceil() as u64 + 1;
    if scale >= 1.0 {
        window
    } else {
        (window as f64 / f64::from(scale.max(1.0 / 16.0))).ceil() as u64
    }
}
