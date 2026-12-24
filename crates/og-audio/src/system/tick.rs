use super::*;
use crate::live_synth::MAX_SOUNDING_LAYERS;
use std::collections::{BTreeMap, BTreeSet};

/// Where entities are in the world this tick: each child's `og.Parent`
/// (query 6), so a source, listener or zone on a child entity is placed at
/// its `og.Transform` composed down the chain, as the renderer composes
/// `og.MatrixWorld` and physics places soft bodies (one helper,
/// `og_core::math::world_pose`). A function of the tick's transforms alone.
pub(super) struct Places {
    /// Parents by child bits; empty when nothing is parented.
    parents: IdMap<u64, Entity>,
    frames: IdMap<u64, Mat4>,
}

impl Places {
    fn read(ctx: &SystemContext<'_>) -> Result<Places> {
        let mut parents = IdMap::new();
        for a in ctx.query(6)? {
            for &e in a.entities() {
                let p = ctx.get::<Parent>(e)?;
                parents.insert(e.to_bits(), Entity::from_bits(p.entity));
            }
        }
        Ok(Places {
            parents,
            frames: ctx.parent_frames()?,
        })
    }

    /// `e`'s transform in the world: its own composed down `og.Parent` (a
    /// parent without `og.Transform` ends the chain).
    pub(super) fn world(&self, ctx: &SystemContext<'_>, e: Entity) -> Result<Transform> {
        let t = ctx.get::<Transform>(e)?;
        let parent = |c: Entity| self.parents.get(&c.to_bits()).copied();
        if og_ecs::transform::under_parent_frame(e, &self.frames, parent) {
            let m = og_ecs::transform::world_matrix(e, &self.frames, parent, |p| {
                ctx.get::<Transform>(p).ok()
            });
            let (scale, quaternion, position) = m.to_scale_rotation_translation();
            return Ok(Transform {
                position,
                quaternion,
                scale,
            });
        }
        if self.parents.is_empty() {
            return Ok(t);
        }
        let (position, quaternion, scale) = og_core::math::world_pose(
            e,
            (t.position, t.quaternion, t.scale),
            |c| self.parents.get(&c.to_bits()).copied(),
            |p| {
                ctx.get::<Transform>(p)
                    .ok()
                    .map(|t| (t.position, t.quaternion, t.scale))
            },
        );
        Ok(Transform {
            position,
            quaternion,
            scale,
        })
    }
}

/// The listener's frame: position, rotation, volume, and what Doppler and
/// the HRTF read.
#[derive(Clone, Copy)]
struct Ear {
    entity: Option<Entity>,
    position: Vec3,
    inverse: Quat,
    volume: f32,
    /// Metres per second: the world position's change since last tick.
    velocity: Vec3,
    /// `AudioListener.dopplerFactor`.
    doppler: f32,
    /// The listener's panning model is the HRTF.
    hrtf: bool,
    /// The user buses an og.AudioBusNode declares, one bit per index.
    user_buses: u32,
}

/// A tick velocity in m/s: the change of a world position over one tick. A
/// jump at or past the speed of sound is a teleport (a warp, a respawn) and
/// counts as standing still, so it shifts nothing.
fn tick_velocity(prev: Vec3, now: Vec3, tick_rate: u32, speed: f32) -> Vec3 {
    let v = (now - prev) * tick_rate as f32;
    if v.length() < speed { v } else { Vec3::ZERO }
}

/// Doppler's pitch ratio for a source at `p` moving at `v`: OpenAL 1.1's
/// model (Web Audio's former PannerNode one), `(c - DF·vl) / (c - DF·vs)`,
/// with `vs` and `vl` the source's and the listener's speeds along the line
/// from the source to the listener, `c` the speed of sound and `DF` the
/// source's `dopplerFactor` times the listener's. Each `DF·v` is held
/// within ±c/2, so the ratio stays within 1/3..3. Exactly 1 when nothing
/// moves along that line or `DF` is 0.
fn doppler(ear: &Ear, p: Vec3, v: Vec3, s: &AudioSource, speed: f32) -> f32 {
    let df = s.doppler_factor.max(0.0) * ear.doppler;
    if !(df > 0.0 && speed > 0.0) {
        return 1.0;
    }
    let d = ear.position - p;
    let dist = d.length();
    if dist <= 1e-6 {
        return 1.0;
    }
    let u = d / dist;
    let half = 0.5 * speed;
    let vs = (df * v.dot(u)).clamp(-half, half);
    let vl = (df * ear.velocity.dot(u)).clamp(-half, half);
    (speed - vl) / (speed - vs)
}

/// Web Audio's PannerNode cone gain (three.js PositionalAudio's
/// `setDirectionalCone`), its cone given as half-angles in radians: 1
/// while the listener is within `innerAngle` of the source's forward (its
/// world +Z, as three.js orients a PositionalAudio), `outerGain` past
/// `outerAngle`, linear in the angle between. Exactly 1 for the default
/// pi/pi. The angle is og-core's deterministic `atan2`.
fn cone_gain(s: &AudioSource, t: &Transform, ear: Vec3) -> f32 {
    use std::f32::consts::PI;
    let hi = s.inner_angle.clamp(0.0, PI);
    let ho = s.outer_angle.clamp(0.0, PI);
    if hi >= PI && ho >= PI {
        return 1.0;
    }
    let to = (ear - t.position).normalize_or_zero();
    let forward = og_core::facing::forward(t.quaternion.normalize()).normalize_or_zero();
    if to == Vec3::ZERO || forward == Vec3::ZERO {
        return 1.0;
    }
    let c = to.dot(forward).clamp(-1.0, 1.0);
    let angle = og_core::math::atan2((1.0 - c * c).max(0.0).sqrt(), c);
    let outer_gain = s.outer_gain.clamp(0.0, 1.0);
    if angle <= hi {
        1.0
    } else if angle >= ho {
        outer_gain
    } else {
        let x = (angle - hi) / (ho - hi);
        (1.0 - x) + outer_gain * x
    }
}

/// Gain and pan of a spatial source at `p` (Web Audio's inverse distance
/// model, equal-power pan by the source's direction in the listener's frame).
fn spatialise(ear: &Ear, p: Vec3, s: &AudioSource) -> (f32, f32) {
    let d = p - ear.position;
    let dist = d.length();
    let refd = s.ref_distance.max(0.0);
    let maxd = s.max_distance.max(refd);
    let clamped = dist.clamp(refd, maxd);
    let denom = refd + s.rolloff_factor.max(0.0) * (clamped - refd);
    let attenuation = if denom > 0.0 { refd / denom } else { 1.0 };
    let pan = if dist > 1e-6 {
        let local = ear.inverse * d;
        (local.x / dist).clamp(-1.0, 1.0)
    } else {
        0.0
    };
    (attenuation * ear.volume, pan)
}

/// What one playing source sends this tick.
#[derive(Clone, Copy)]
struct Wanted {
    gain: f32,
    pan: f32,
    pitch: f32,
    bus: u32,
    flags: u32,
    loop_start: u32,
    loop_end: u32,
    lowpass: f32,
    /// The source's world position (a spatial one's; zero otherwise).
    position: Vec3,
    /// The HRTF panner's direction in the listener's frame; zero on the
    /// stereo panner.
    direction: Vec3,
    /// Smoothed fractional occlusion in 0..1.
    occlusion: f32,
}

/// The lower of two cutoffs, 0 being open.
fn min_cutoff(a: f32, b: f32) -> f32 {
    match (a > 0.0, b > 0.0) {
        (true, true) => a.min(b),
        (true, false) => a,
        _ => b,
    }
}

/// A spatial source's cutoff by distance: 20 kHz at `refDistance`, `at_max`
/// at `maxDistance`, log-linear between.
fn distance_cutoff(dist: f32, s: &AudioSource) -> f32 {
    if s.distance_cutoff <= 0.0 {
        return 0.0;
    }
    let refd = s.ref_distance.max(0.0);
    let maxd = s.max_distance.max(refd + 1e-3);
    let t = ((dist - refd) / (maxd - refd)).clamp(0.0, 1.0);
    if t <= 0.0 {
        return 0.0;
    }
    let (lo, hi) = (
        og_core::math::ln(s.distance_cutoff.clamp(20.0, 20_000.0)),
        og_core::math::ln(20_000.0),
    );
    og_core::math::exp(hi + (lo - hi) * t)
}

/// Where a source is heard from this tick, beside its own record: its world
/// position last tick (none on its first) and the tick rate, for Doppler.
#[derive(Clone, Copy)]
struct Motion {
    prev: Option<Vec3>,
    tick_rate: u32,
}

/// Applies fractional occlusion (`0..1`) to direct `gain` and log-linear `lowpass`.
fn apply_occlusion(gain: &mut f32, lowpass: &mut f32, audio: &Audio, occ: f32) {
    let occ = occ.clamp(0.0, 1.0);
    if occ <= 1e-4 {
        return;
    }
    let occ_gain = audio.occlusion_gain.clamp(0.0, 1.0);
    *gain *= 1.0 + (occ_gain - 1.0) * occ;
    let occ_cut = audio.occlusion_cutoff.clamp(20.0, 20_000.0);
    let hi = og_core::math::ln(20_000.0);
    let lo = og_core::math::ln(occ_cut);
    let cut = og_core::math::exp(hi + (lo - hi) * occ);
    *lowpass = min_cutoff(*lowpass, cut);
}

#[allow(clippy::too_many_arguments)]
fn wanted(
    ctx: &SystemContext<'_>,
    places: &Places,
    e: Entity,
    s: &AudioSource,
    ear: &Ear,
    audio: &Audio,
    occluder: Option<&Occluder>,
    prev_occlusion: Option<f32>,
    motion: Motion,
    rate: u32,
    frames: u64,
) -> Wanted {
    let (mut gain, mut pan) = (s.volume.max(0.0), s.pan.clamp(-1.0, 1.0));
    let mut flags = if s.looping { FLAG_LOOP as u32 } else { 0 };
    let mut lowpass = if s.lowpass > 0.0 {
        s.lowpass.clamp(20.0, 20_000.0)
    } else {
        0.0
    };
    let mut pitch = clamp_pitch(s.pitch);
    let (mut position, mut direction) = (Vec3::ZERO, Vec3::ZERO);
    let mut occlusion = 0.0f32;
    if s.spatial {
        let t = places.world(ctx, e).unwrap_or_default();
        let p = t.position;
        position = p;
        let (g, sp) = spatialise(ear, p, s);
        gain *= g * cone_gain(s, &t, ear.position);
        pan = sp;
        let speed = audio.speed_of_sound;
        let v = motion
            .prev
            .map_or(Vec3::ZERO, |q| tick_velocity(q, p, motion.tick_rate, speed));
        pitch = clamp_pitch(s.pitch * doppler(ear, p, v, s, speed));
        if ear.hrtf {
            direction = (ear.inverse * (p - ear.position)).normalize_or_zero();
            if direction == Vec3::ZERO {
                // At the listener: straight ahead.
                direction = og_core::facing::CAMERA_FORWARD;
            }
        }
        flags |= FLAG_SPATIAL as u32;
        lowpass = min_cutoff(lowpass, distance_cutoff(p.distance(ear.position), s));
        if s.occlude {
            let target_occ = occluder
                .map(|o| o(p, ear.position, e, ear.entity).occlusion.clamp(0.0, 1.0))
                .unwrap_or(0.0);
            occlusion = match prev_occlusion {
                Some(prev) => {
                    let dt = 1.0 / motion.tick_rate.max(1) as f32;
                    let alpha = 1.0 - og_core::math::exp(-dt / 0.08);
                    let next = prev + (target_occ - prev) * alpha;
                    if (next - target_occ).abs() < 1e-4 {
                        target_occ
                    } else {
                        next.clamp(0.0, 1.0)
                    }
                }
                None => target_occ,
            };
            apply_occlusion(&mut gain, &mut lowpass, audio, occlusion);
        }
    }
    let to_frames = |sec: f32| -> u32 {
        let f = (f64::from(sec.max(0.0)) * f64::from(rate)).round();
        f.min(frames as f64) as u32
    };
    let loop_start = to_frames(s.loop_start);
    let mut loop_end = if s.loop_end > 0.0 {
        to_frames(s.loop_end)
    } else {
        frames as u32
    };
    if loop_end <= loop_start {
        loop_end = frames as u32;
    }
    let loop_start = loop_start.min(loop_end.saturating_sub(1));
    let declared = s.user_bus < MAX_BUSES as u32 && ear.user_buses & (1 << s.user_bus) != 0;
    Wanted {
        gain,
        pan,
        pitch,
        bus: if declared {
            s.user_bus
        } else {
            s.bus.min(BUS_COUNT as u32 - 1)
        },
        flags,
        loop_start,
        loop_end,
        lowpass,
        position,
        direction,
        occlusion,
    }
}

/// Pitch as the mixer will use it.
pub fn clamp_pitch(p: f32) -> f32 {
    if p.is_finite() {
        p.clamp(1.0 / 16.0, 16.0)
    } else {
        1.0
    }
}

/// The `hrtf` command that puts `voice` at `direction` (zero: back on the
/// stereo panner).
/// Gives the voices that start in a tick their ids: the tick (its low 22
/// bits, so an older voice's is lower) and 10 bits of the sound and how many
/// of it the tick already started. A rollback that takes one sound back leaves
/// the others their ids, and the sink plays none of them again
/// ([`AudioLink::rewound`]).
struct VoiceNames {
    tick: u64,
    taken: BTreeSet<u32>,
    plays: BTreeMap<u64, u32>,
}

impl VoiceNames {
    fn name(&mut self, sound: u64) -> u32 {
        let nth = self.plays.entry(sound).or_default();
        let mut h = StableHasher::new();
        h.write_u64(sound);
        h.write_u64(u64::from(*nth));
        *nth += 1;
        let mut voice = ((self.tick as u32) << 10 | (h.finish() >> 54) as u32).max(1);
        while !self.taken.insert(voice) {
            voice = voice.wrapping_add(1).max(1);
        }
        voice
    }
}

fn hrtf_command(tick: u64, voice: u32, direction: Vec3) -> Command {
    let mut c = Command::new(Op::Hrtf, tick);
    c.voice = voice;
    c.gain = direction.x;
    c.pitch = direction.y;
    c.pan = direction.z;
    c
}

fn voice_command(op: Op, tick: u64, voice: u32, sound: u64, w: &Wanted, position: f64) -> Command {
    Command {
        op,
        flags: w.flags as u8,
        bus: w.bus as u8,
        voice,
        tick,
        sound,
        gain: w.gain,
        pitch: w.pitch,
        pan: w.pan,
        loop_start: w.loop_start,
        loop_end: w.loop_end,
        lowpass: w.lowpass,
        position,
    }
}

/// The playhead after one tick: frames of the sound per tick at this pitch.
/// Returns the new cursor and whether a one-shot reached its end.
fn advance(cursor: f64, rate: u32, tick_rate: u32, w: &Wanted, frames: u64) -> (f64, bool) {
    let step = f64::from(rate) * f64::from(w.pitch) / f64::from(tick_rate);
    let mut c = cursor + step;
    if w.flags & FLAG_LOOP as u32 != 0 {
        let (a, b) = (f64::from(w.loop_start), f64::from(w.loop_end));
        if b > a && c >= b {
            c = a + (c - a) % (b - a);
        }
        (c, false)
    } else {
        (c, c >= frames as f64)
    }
}

/// [`advance`] for a source of `sound`. A live stream's playhead does not
/// pass the frames pushed so far: the source waits with its stream, as the
/// mixer's voice does, and ends once the stream is finished and every frame
/// pushed is behind it.
fn advance_in(
    bank: &SoundBank,
    sound: u64,
    cursor: f64,
    rate: u32,
    tick_rate: u32,
    w: &Wanted,
    frames: u64,
) -> (f64, bool) {
    let (c, done) = advance(cursor, rate, tick_rate, w, frames);
    match bank.live_stream(sound) {
        Some((pushed, finished)) => {
            let c = c.min(pushed as f64);
            (c, finished && c >= pushed as f64)
        }
        None => (c, done),
    }
}

fn ended(ctx: &SystemContext<'_>, e: Entity, p: &AudioPlayback, reason: u32) -> Result<()> {
    ctx.send(SoundEnded {
        entity: e.to_bits(),
        sound: p.sound,
        voice: p.voice,
        reason,
    })
}

/// A bus's first-version effect parameters ([`fx`] 1 to 13) as the mixer
/// takes them.
fn first_params(f: &AudioBusFx) -> [(u32, f32); 13] {
    let duck_key = if f.duck {
        f.duck_bus.min(MAX_BUSES as u32 - 1) + 1
    } else {
        0
    };
    [
        (fx::LOWPASS, f.lowpass.max(0.0)),
        (fx::HIGHPASS, f.highpass.max(0.0)),
        (fx::REVERB, f.reverb.clamp(0.0, 1.0)),
        (fx::THRESHOLD, f.threshold.min(0.0)),
        (fx::RATIO, f.ratio.max(1.0)),
        (fx::ATTACK, f.attack.max(0.0)),
        (fx::RELEASE, f.release.max(0.0)),
        (fx::MAKEUP, f.makeup),
        (fx::DUCK_KEY, duck_key as f32),
        (fx::DUCK_DEPTH, f.duck_depth.max(0.0)),
        (fx::DUCK_THRESHOLD, f.duck_threshold),
        (fx::DUCK_ATTACK, f.duck_attack.max(0.0)),
        (fx::DUCK_RELEASE, f.duck_release.max(0.0)),
    ]
}

/// A bus's equaliser, echo and waveshaper ([`fx`] 31 to 42).
fn graph_params(f: &AudioBusFx) -> [(u32, f32); 12] {
    [
        (fx::EQ_LOW, f.eq_low.clamp(-24.0, 24.0)),
        (fx::EQ_LOW_FREQ, f.eq_low_freq.clamp(20.0, 20_000.0)),
        (fx::EQ_MID, f.eq_mid.clamp(-24.0, 24.0)),
        (fx::EQ_MID_FREQ, f.eq_mid_freq.clamp(20.0, 20_000.0)),
        (fx::EQ_MID_Q, f.eq_mid_q.clamp(0.1, 10.0)),
        (fx::EQ_HIGH, f.eq_high.clamp(-24.0, 24.0)),
        (fx::EQ_HIGH_FREQ, f.eq_high_freq.clamp(20.0, 20_000.0)),
        (fx::DELAY, f.delay.clamp(0.0, 2.0)),
        (fx::DELAY_FEEDBACK, f.delay_feedback.clamp(0.0, 0.95)),
        (fx::DELAY_MIX, f.delay_mix.clamp(0.0, 1.0)),
        (fx::DISTORTION, f.distortion.clamp(0.0, 1.0)),
        (fx::DISTORTION_MIX, f.distortion_mix.clamp(0.0, 1.0)),
    ]
}

/// The bus graph's parameters ([`GRAPH_STRIDE`] per bus): a user bus's
/// gain (its node's volume times the snapshots'), parent and every effect;
/// a built-in bus's equaliser, echo and waveshaper (its gain and
/// first-version effects go as before: constants here).
fn graph_state(
    chosen: &[Option<AudioBusFx>; MAX_BUSES],
    nodes: &[Option<AudioBusNode>; MAX_BUSES],
    snap: &SnapMix,
) -> [f32; GRAPH_LEN] {
    let mut out = [0.0f32; GRAPH_LEN];
    let mut at = 0;
    for b in 0..MAX_BUSES {
        let f = chosen[b].unwrap_or_default();
        let user = b >= BUS_COUNT;
        let (gain, parent) = match (user, nodes[b]) {
            (true, Some(n)) => (
                n.volume.max(0.0) * snap.gain[b],
                if (n.parent as usize) < b { n.parent } else { 0 },
            ),
            _ => (1.0, 0),
        };
        out[at] = gain;
        at += 1;
        out[at] = parent as f32;
        at += 1;
        let first = if user {
            let mut f = f;
            f.lowpass = min_cutoff(f.lowpass.max(0.0), snap.lowpass[b]);
            f.highpass = f.highpass.max(snap.highpass[b]);
            f
        } else {
            AudioBusFx::default()
        };
        for &(_, v) in &first_params(&first) {
            out[at] = v;
            at += 1;
        }
        for &(_, v) in &graph_params(&f) {
            out[at] = v;
            at += 1;
        }
    }
    debug_assert_eq!(at, GRAPH_LEN);
    out
}

/// og.AudioMix as install makes it: the default graph, and the audio
/// events' stream forked from the world's og.Rng.
pub(super) fn fresh_mix(world: &World) -> AudioMix {
    let rng = world
        .resource::<og_core::Rng>()
        .map(|r| r.fork(crate::events::RNG_LABEL))
        .unwrap_or_default();
    AudioMix {
        sent: graph_list(&default_graph()),
        rng: rng.save(),
    }
}

/// After a restore: a save written before og.AudioMix existed holds none,
/// so it is made as install makes it (from the restored og.Rng's seed, so
/// every restore of that save makes the same one). A restored world that
/// has one keeps it.
pub fn restored(world: &mut World) -> Result<()> {
    if world.id::<AudioMix>().is_ok() && !world.has_resource::<AudioMix>() {
        world.insert_resource(fresh_mix(world))?;
    }
    Ok(())
}

/// The graph of a world with no user bus, effect or snapshot.
fn default_graph() -> [f32; GRAPH_LEN] {
    graph_state(&[None; MAX_BUSES], &[None; MAX_BUSES], &SnapMix::default())
}

fn graph_list(v: &[f32]) -> og_core::List<f32, 512> {
    og_core::List::from_slice(v).expect("the graph fits its list")
}

/// The command that sends entry `i` of the graph's state.
fn graph_command(i: usize, v: f32, tick: u64, ramp: f64) -> Option<Command> {
    let (b, k) = (i / GRAPH_STRIDE, i % GRAPH_STRIDE);
    let user = b >= BUS_COUNT;
    let param = match k {
        0 if user => {
            let mut c = Command::new(Op::Bus, tick);
            c.bus = b as u8;
            c.gain = v;
            c.position = ramp;
            return Some(c);
        }
        1 if user => fx::PARENT,
        2..15 if user => (k - 1) as u32,
        15.. => fx::EQ_LOW + (k - 15) as u32,
        _ => return None,
    };
    let mut c = Command::new(Op::Fx, tick);
    c.bus = b as u8;
    c.voice = param;
    c.gain = v;
    Some(c)
}

/// What the mixer snapshots add up to this tick, per bus.
#[derive(Clone, Copy)]
struct SnapMix {
    gain: [f32; MAX_BUSES],
    /// Cutoffs in Hz, 0 none.
    lowpass: [f32; MAX_BUSES],
    highpass: [f32; MAX_BUSES],
    /// A weight moved this tick: gains ramp across it.
    moving: bool,
}

impl Default for SnapMix {
    fn default() -> Self {
        SnapMix {
            gain: [1.0; MAX_BUSES],
            lowpass: [0.0; MAX_BUSES],
            highpass: [0.0; MAX_BUSES],
            moving: false,
        }
    }
}

pub(super) fn collect_entities(ctx: &SystemContext<'_>, q: usize) -> Result<Vec<Entity>> {
    let mut out = Vec::new();
    for a in ctx.query(q)? {
        out.extend_from_slice(a.entities());
    }
    Ok(out)
}

/// Moves every snapshot's weight a tick towards its target (written
/// back) and adds up their effect at the new weights.
fn snapshots(ctx: &SystemContext<'_>, tick_rate: u32) -> Result<SnapMix> {
    let mut mix = SnapMix::default();
    let entities = collect_entities(ctx, 8)?;
    let (top, bottom) = (og_core::math::ln(20_000.0), og_core::math::ln(20.0));
    for e in entities {
        let mut s = ctx.get::<AudioSnapshot>(e)?;
        let target = if s.active { 1.0f32 } else { 0.0 };
        let was = s.weight.clamp(0.0, 1.0);
        let w = if s.fade <= 0.0 {
            target
        } else {
            let step = 1.0 / (s.fade * tick_rate as f32);
            if target > was {
                (was + step).min(target)
            } else {
                (was - step).max(target)
            }
        };
        if w.to_bits() != s.weight.to_bits() {
            s.weight = w;
            ctx.set(e, s)?;
        }
        mix.moving |= w != was;
        if w <= 0.0 {
            continue;
        }
        for (b, &v) in s.volume.as_slice().iter().enumerate().take(MAX_BUSES) {
            mix.gain[b] *= 1.0 + (v.max(0.0) - 1.0) * w;
        }
        for (b, &c) in s.lowpass.as_slice().iter().enumerate().take(MAX_BUSES) {
            if c > 0.0 {
                let c = og_core::math::exp(
                    top + (og_core::math::ln(c.clamp(20.0, 20_000.0)) - top) * w,
                );
                mix.lowpass[b] = min_cutoff(mix.lowpass[b], c);
            }
        }
        for (b, &c) in s.highpass.as_slice().iter().enumerate().take(MAX_BUSES) {
            if c > 0.0 {
                let c = og_core::math::exp(
                    bottom + (og_core::math::ln(c.clamp(20.0, 20_000.0)) - bottom) * w,
                );
                mix.highpass[b] = mix.highpass[b].max(c);
            }
        }
    }
    Ok(mix)
}

pub(crate) const FX_STATE_LEN: usize = BUS_COUNT * 13 + 3;

/// Every built-in bus's effect parameters as the mixer takes them ([`fx`]
/// ids), with the shared reverb's room and damping on master.
pub(crate) fn fx_state(
    chosen: &[Option<AudioBusFx>; BUS_COUNT],
    audio: &Audio,
) -> [(u8, u32, f32); FX_STATE_LEN] {
    let mut out = [(0u8, 0u32, 0.0f32); FX_STATE_LEN];
    let mut at = 0;
    for (b, f) in chosen.iter().enumerate() {
        let f = f.unwrap_or_default();
        for &(k, v) in &first_params(&f) {
            out[at] = (b as u8, k, v);
            at += 1;
        }
    }
    out[at] = (0, fx::ROOM, audio.reverb_room.clamp(0.0, 1.0));
    out[at + 1] = (0, fx::DAMPING, audio.reverb_damping.clamp(0.0, 1.0));
    out[at + 2] = (0, fx::RESAMPLER, (audio.resampler != 0) as u32 as f32);
    out
}

pub(crate) fn fx_hash(state: &[(u8, u32, f32)]) -> u64 {
    let mut h = StableHasher::new();
    for (b, k, v) in state {
        h.write_u32(u32::from(*b) << 16 | *k);
        h.write_u32(v.to_bits());
    }
    h.finish()
}

fn fx_commands(state: &[(u8, u32, f32)], tick: u64) -> impl Iterator<Item = Command> + '_ {
    state.iter().map(move |&(b, k, v)| {
        let mut c = Command::new(Op::Fx, tick);
        c.bus = b;
        c.voice = k;
        c.gain = v;
        c
    })
}

/// A voice that plays on this tick, for the voice cap.
struct Sounding {
    e: Entity,
    voice: u32,
    priority: u32,
    gain: f32,
    /// Virtual now (past the cap with `virtualize`): silent in the mixer.
    is_virtual: bool,
    /// Its source's `virtualize`.
    virtualize: bool,
    /// The layers it takes: a live synth's ([`MAX_SOUNDING_LAYERS`]), else 0.
    layers: usize,
    /// The play that makes it heard again at its playhead (the tick's start).
    play: Command,
    direction: Vec3,
}

/// A source waiting to start this tick.
struct Fresh {
    e: Entity,
    s: AudioSource,
    w: Wanted,
    rate: u32,
    frames: u64,
    /// Seconds into the tick it starts at.
    delay: f64,
    /// As [`Sounding::layers`].
    layers: usize,
    /// Past the cap with `virtualize`: it starts virtual (its playhead runs, unheard).
    is_virtual: bool,
}

/// A voice's standing under the voice cap: higher priority, then louder,
/// then newer is kept.
type Standing = (u32, u32, u64);

fn standing(priority: u32, gain: f32, newness: u64) -> Standing {
    (priority, gain.max(0.0).to_bits(), newness)
}

/// The reverb zones around a listener at `ear` (query 5): each zone's
/// weight written back when it changed, and overlapping zones blended by
/// their weights across all 16 buses (`0..MAX_BUSES`), easing the shared
/// reverb's room/damping and each targeted bus's send smoothly from open air.
fn zones(
    ctx: &SystemContext<'_>,
    places: &Places,
    ear: Vec3,
    chosen: &mut [Option<AudioBusFx>; MAX_BUSES],
    room: &mut Audio,
) -> Result<()> {
    let entities = collect_entities(ctx, 5)?;
    let mut w_sum = 0.0f32;
    let mut w_max = 0.0f32;
    let mut room_acc = 0.0f32;
    let mut damp_acc = 0.0f32;
    let mut bus_w_sum = [0.0f32; MAX_BUSES];
    let mut bus_w_max = [0.0f32; MAX_BUSES];
    let mut bus_send_acc = [0.0f32; MAX_BUSES];

    for e in entities {
        let z = ctx.get::<ReverbZone>(e)?;
        // og.Volume is the game's to add (enable_volumes): a zone without
        // one, or in a world that never named it, has no bounds.
        let volume = ctx.get::<Volume>(e).ok();
        let w = zone_weight(volume.as_ref(), &places.world(ctx, e)?, ear);
        if w.to_bits() != z.weight.to_bits() {
            ctx.set(e, ReverbZone { weight: w, ..z })?;
        }
        if w > 0.0 {
            w_sum += w;
            w_max = w_max.max(w);
            room_acc += z.room.clamp(0.0, 1.0) * w;
            damp_acc += z.damping.clamp(0.0, 1.0) * w;
            let b = if z.user_bus >= BUS_COUNT as u32 && (z.user_bus as usize) < MAX_BUSES {
                z.user_bus as usize
            } else {
                z.bus.min(BUS_COUNT as u32 - 1) as usize
            };
            bus_w_sum[b] += w;
            bus_w_max[b] = bus_w_max[b].max(w);
            bus_send_acc[b] += z.send.clamp(0.0, 1.0) * w;
        }
    }
    if w_sum <= 0.0 {
        return Ok(());
    }
    let blend = w_max.clamp(0.0, 1.0);
    let room_target = room_acc / w_sum;
    let damp_target = damp_acc / w_sum;
    let open_room = room.reverb_room.clamp(0.0, 1.0);
    let open_damp = room.reverb_damping.clamp(0.0, 1.0);
    room.reverb_room = open_room + (room_target - open_room) * blend;
    room.reverb_damping = open_damp + (damp_target - open_damp) * blend;

    for b in 0..MAX_BUSES {
        if bus_w_sum[b] <= 0.0 {
            continue;
        }
        let b_blend = bus_w_max[b].clamp(0.0, 1.0);
        let send_target = bus_send_acc[b] / bus_w_sum[b];
        let mut f = chosen[b].unwrap_or(AudioBusFx {
            bus: if b < BUS_COUNT { b as u32 } else { 0 },
            user_bus: if b >= BUS_COUNT { b as u32 } else { 0 },
            ..AudioBusFx::default()
        });
        let open_send = f.reverb.clamp(0.0, 1.0);
        f.reverb = open_send + (send_target - open_send) * b_blend;
        chosen[b] = Some(f);
    }
    Ok(())
}

/// One tick of the mix; `camera`: whether og.Camera may stand in for a
/// missing listener (not in a shared world, where it is each peer's own).
pub(super) fn run(
    ctx: &mut SystemContext<'_>,
    link: &AudioLink,
    occluder: Option<&Occluder>,
    camera: bool,
) -> Result<()> {
    let tick = ctx.time().tick;
    let (resync, replayed) = link.begin(tick);
    // Every voice at its playhead is wanted beside the tick's commands.
    let whole = resync || replayed;
    let bank = link.bank.clone();
    let attached = link.attached();
    // What the games pushed into live streams since their rings were full.
    bank.pump_streams(attached);
    let turned = link.synths.step(&bank, link.tick_rate);
    let mut stream = *ctx.resource::<AudioStream>()?;
    let audio = *ctx.resource::<Audio>()?;
    let tick_rate = stream.tick_rate.max(1);
    let t0 = tick as f64 / f64::from(tick_rate);
    let t1 = (tick + 1) as f64 / f64::from(tick_rate);
    let mut commands: Vec<Command> = Vec::new();
    // In a resync tick, or a replay's last: the voices that sound during this tick, at their
    // playheads at its start.
    let mut snapshot: Vec<Command> = Vec::new();
    let mut live: Vec<u32> = Vec::new();
    // (voice, entity) of every source that plays on or starts this tick: the
    // presentation's entity -> voice lookup is the heard ones among them.
    let mut voiced: Vec<(u32, u64)> = Vec::new();

    // Mixer snapshots, then the built-in buses' gains (a snapshot's blend
    // ramps them across the tick). Local player bus sliders (og.Audio) are
    // StateScope::Session and applied only in AudioLink::publish so changing
    // local volume never mutates AudioStream or world_hash.
    let snap = snapshots(ctx, tick_rate)?;
    let ramp = if snap.moving { -1.0 } else { 0.0 };
    let sim_gains: [f32; BUS_COUNT] = [
        snap.gain[0].max(0.0),
        snap.gain[1].max(0.0),
        snap.gain[2].max(0.0),
        snap.gain[3].max(0.0),
        snap.gain[4].max(0.0),
    ];
    let mut local_gains = audio.gains();
    for (b, g) in local_gains.iter_mut().enumerate() {
        *g = g.max(0.0) * sim_gains[b];
    }
    let s4 = stream.bus_sent.to_array();
    let sent: [f32; BUS_COUNT] = [s4[0], s4[1], s4[2], s4[3], stream.voice_sent];
    for (b, (&g, &was)) in sim_gains.iter().zip(sent.iter()).enumerate() {
        if g != was {
            let mut c = Command::new(Op::Bus, tick);
            c.bus = b as u8;
            c.gain = g;
            c.position = ramp;
            commands.push(c);
        }
    }
    stream.bus_sent = Vec4::from_array([sim_gains[0], sim_gains[1], sim_gains[2], sim_gains[3]]);
    stream.voice_sent = sim_gains[4];

    // The listener.
    let mut ear = Ear {
        entity: None,
        position: Vec3::ZERO,
        inverse: Quat::IDENTITY,
        volume: 1.0,
        velocity: Vec3::ZERO,
        doppler: 1.0,
        hrtf: false,
        user_buses: 0,
    };
    let mut nodes: [Option<AudioBusNode>; MAX_BUSES] = [None; MAX_BUSES];
    let node_entities = collect_entities(ctx, 7)?;
    for e in node_entities {
        let n = ctx.get::<AudioBusNode>(e)?;
        let i = n.index as usize;
        if (BUS_COUNT..MAX_BUSES).contains(&i) && nodes[i].is_none() {
            nodes[i] = Some(n);
            ear.user_buses |= 1 << i;
        }
    }
    let places = Places::read(ctx)?;
    let listener = ctx.query(3)?.find_map(|a| a.entities().first().copied());
    if let Some(e) = listener {
        let t = places.world(ctx, e)?;
        let l = ctx.get::<AudioListener>(e)?;
        ear.entity = Some(e);
        ear.position = t.position;
        ear.inverse = t.quaternion.normalize().inverse();
        ear.volume = l.volume.max(0.0);
        ear.doppler = l.doppler_factor.max(0.0);
        ear.hrtf = l.panning_model == panning_model::HRTF;
        if stream.listener == e.to_bits() {
            ear.velocity = tick_velocity(
                stream.listener_at,
                t.position,
                tick_rate,
                audio.speed_of_sound,
            );
        }
        stream.listener = e.to_bits();
        stream.listener_at = t.position;
    } else if let Some(cam) = camera
        .then(|| ctx.resource_copy::<CameraPose>().ok())
        .flatten()
    {
        // Godot's rule: without a listener entity, the camera is heard
        // from (its pose, at og.AudioListener's defaults); its Doppler
        // velocity is the view's movement since the last tick.
        ear.position = cam.position;
        ear.inverse = cam.quaternion.normalize().inverse();
        if stream.listener == CAMERA_LISTENER {
            ear.velocity = tick_velocity(
                stream.listener_at,
                cam.position,
                tick_rate,
                audio.speed_of_sound,
            );
        }
        stream.listener = CAMERA_LISTENER;
        stream.listener_at = cam.position;
    } else {
        // No camera resource, or a shared world's: the origin looking down -Z.
        stream.listener = 0;
        stream.listener_at = Vec3::ZERO;
    }

    // Bus effects: every parameter again when any changed.
    let mut chosen: [Option<AudioBusFx>; MAX_BUSES] = [None; MAX_BUSES];
    let fx_entities = collect_entities(ctx, 4)?;
    for e in fx_entities {
        let f = ctx.get::<AudioBusFx>(e)?;
        let b = if (BUS_COUNT as u32..MAX_BUSES as u32).contains(&f.user_bus) {
            f.user_bus as usize
        } else {
            f.bus.min(BUS_COUNT as u32 - 1) as usize
        };
        if chosen[b].is_none() {
            chosen[b] = Some(f);
        }
    }
    let mut room = audio;
    zones(ctx, &places, ear.position, &mut chosen, &mut room)?;
    // A snapshot's filters on the built-in buses ride their first-version
    // effects (unchanged at weight 0).
    for (b, slot) in chosen.iter_mut().enumerate().take(BUS_COUNT) {
        if snap.lowpass[b] > 0.0 || snap.highpass[b] > 0.0 {
            let mut f = slot.unwrap_or(AudioBusFx {
                bus: b as u32,
                ..AudioBusFx::default()
            });
            f.lowpass = min_cutoff(f.lowpass.max(0.0), snap.lowpass[b]);
            f.highpass = f.highpass.max(snap.highpass[b]);
            *slot = Some(f);
        }
    }
    let builtin: [Option<AudioBusFx>; BUS_COUNT] = std::array::from_fn(|b| chosen[b]);
    let fx_now = fx_state(&builtin, &room);
    let fx_now_hash = fx_hash(&fx_now);
    if fx_now_hash != stream.fx {
        commands.extend(fx_commands(&fx_now, tick));
        stream.fx = fx_now_hash;
    }
    // The bus graph: what changed since it was last sent.
    let graph = graph_state(&chosen, &nodes, &snap);
    let mut mix = *ctx.resource::<AudioMix>()?;
    let defaults;
    let was: &[f32] = if mix.sent.len() == GRAPH_LEN {
        mix.sent.as_slice()
    } else {
        defaults = default_graph();
        &defaults
    };
    let mut graph_changed = false;
    for (i, (&v, &w)) in graph.iter().zip(was).enumerate() {
        if v.to_bits() != w.to_bits() {
            graph_changed = true;
            commands.extend(graph_command(i, v, tick, ramp));
        }
    }
    if graph_changed || mix.sent.len() != GRAPH_LEN {
        mix.sent = graph_list(&graph);
        *ctx.resource_mut::<AudioMix>()? = mix;
    }

    // Playheads whose AudioSource was removed.
    let orphans = collect_entities(ctx, 2)?;
    for e in orphans {
        let p = ctx.get::<AudioPlayback>(e)?;
        let mut c = Command::new(Op::Stop, tick);
        c.voice = p.voice;
        commands.push(c);
        ended(ctx, e, &p, end_reason::REMOVED)?;
        ctx.remove::<AudioPlayback>(e)?;
    }

    // Playing sources (folded with decode-ahead planning so AudioPlayback is decoded once).
    let playing = collect_entities(ctx, 0)?;
    let mut decode_heads = if attached {
        Vec::with_capacity(playing.len())
    } else {
        Vec::new()
    };
    let mut to_start: Vec<Entity> = Vec::new();
    // The voices that play on, heard or virtual.
    let mut sounding: Vec<Sounding> = Vec::new();
    for e in playing {
        let s = ctx.get::<AudioSource>(e)?;
        let mut p = ctx.get::<AudioPlayback>(e)?;
        if attached
            && !p.is_virtual
            && let Some(sound) = bank.get(p.sound)
        {
            decode_heads.push(crate::decode::Head {
                sound,
                cursor: p.cursor,
                pitch: p.pitch,
                looping: p.flags & FLAG_LOOP as u32 != 0,
                loop_start: u64::from(p.loop_start),
                loop_end: u64::from(p.loop_end),
            });
        }
        let stop = |commands: &mut Vec<Command>, voice: u32, fade: f32| {
            let mut c = Command::new(Op::Stop, tick);
            c.voice = voice;
            c.position = f64::from(fade.max(0.0));
            commands.push(c);
        };
        if s.retrigger {
            // From the top in this tick: this voice ends, a new one starts.
            if !p.is_virtual {
                stop(&mut commands, p.voice, s.fade);
            }
            ended(ctx, e, &p, end_reason::RETRIGGERED)?;
            ctx.remove::<AudioPlayback>(e)?;
            ctx.set(
                e,
                AudioSource {
                    playing: true,
                    retrigger: false,
                    ..s
                },
            )?;
            to_start.push(e);
            continue;
        }
        if !s.playing {
            stop(&mut commands, p.voice, s.fade);
            ended(ctx, e, &p, end_reason::STOPPED)?;
            ctx.remove::<AudioPlayback>(e)?;
            continue;
        }
        let info = if s.sound == p.sound {
            bank.info(s.sound)
        } else {
            None
        };
        let Some((rate, frames)) = info else {
            // Another sound (or this one left the bank): end this voice and
            // start the new sound as a fresh source.
            stop(&mut commands, p.voice, 0.0);
            ended(ctx, e, &p, end_reason::REPLACED)?;
            ctx.remove::<AudioPlayback>(e)?;
            to_start.push(e);
            continue;
        };
        let motion = Motion {
            // A source that was not spatial last tick has no position yet.
            prev: (p.flags & FLAG_SPATIAL as u32 != 0).then_some(p.position),
            tick_rate,
        };
        let w = wanted(
            ctx,
            &places,
            e,
            &s,
            &ear,
            &audio,
            occluder,
            Some(p.occlusion),
            motion,
            rate,
            frames,
        );
        let changed = w.gain != p.gain
            || w.pan != p.pan
            || w.pitch != p.pitch
            || w.bus != p.bus
            || w.flags != p.flags
            || w.loop_start != p.loop_start
            || w.loop_end != p.loop_end
            || w.lowpass != p.lowpass;
        // A virtual voice is not in the mixer: it is told nothing until it
        // is heard again (then a play at its playhead, below).
        let heard = !p.is_virtual;
        if changed && heard {
            commands.push(voice_command(
                Op::Params,
                tick,
                p.voice,
                p.sound,
                &w,
                f64::from(s.fade.max(0.0)),
            ));
        }
        if w.direction != p.direction && heard {
            commands.push(hrtf_command(tick, p.voice, w.direction));
        }
        if heard && let Some(moved) = turned.get(&p.sound) {
            commands.extend(
                (moved.iter()).map(|&(l, k, v)| super::synths::turned(tick, p.voice, l, k, v)),
            );
        }
        let play = voice_command(Op::Play, tick, p.voice, p.sound, &w, p.cursor);
        if whole && heard {
            snapshot.push(voice_command(
                Op::Play,
                tick,
                p.voice,
                p.sound,
                &w,
                p.cursor,
            ));
            if w.direction != Vec3::ZERO {
                snapshot.push(hrtf_command(tick, p.voice, w.direction));
            }
            (link.synths).set_up(&bank, (tick, p.voice, p.sound), &mut snapshot);
        }
        let (cursor, done) = advance_in(&bank, s.sound, p.cursor, rate, tick_rate, &w, frames);
        if done {
            ended(ctx, e, &p, end_reason::FINISHED)?;
            ctx.set(
                e,
                AudioSource {
                    playing: false,
                    ..s
                },
            )?;
            ctx.remove::<AudioPlayback>(e)?;
            continue;
        }
        if heard {
            live.push(p.voice);
        }
        voiced.push((p.voice, e.to_bits()));
        sounding.push(Sounding {
            e,
            voice: p.voice,
            priority: s.priority,
            gain: w.gain,
            is_virtual: p.is_virtual,
            virtualize: s.virtualize,
            layers: bank.synth_layers(s.sound),
            play,
            direction: w.direction,
        });
        p.cursor = cursor;
        p.gain = w.gain;
        p.pan = w.pan;
        p.pitch = w.pitch;
        p.bus = w.bus;
        p.flags = w.flags;
        p.loop_start = w.loop_start;
        p.loop_end = w.loop_end;
        p.lowpass = w.lowpass;
        p.position = w.position;
        p.direction = w.direction;
        p.occlusion = w.occlusion;
        ctx.set(e, p)?;
    }
    if attached {
        crate::decode::plan(&bank, decode_heads);
    }

    // All starts share one slot-index order, including AudioEvent voices,
    // retriggers and replacements. Archetype/query order and the path that
    // requested a start must not change event order, voice ids or cap ties.
    // A source whose startAt is after this tick waits.
    let mut fresh_entities = collect_entities(ctx, 1)?;
    fresh_entities.extend(to_start);
    og_core::sort::sort_by_key(&mut fresh_entities, |e| e.index());
    let mut fresh: Vec<Fresh> = Vec::new();
    for e in fresh_entities {
        let mut s = ctx.get::<AudioSource>(e)?;
        if s.retrigger {
            // Not playing (stopped, ended, culled or never started): it
            // plays from the top, `playing` set back to true.
            s.retrigger = false;
            s.playing = true;
            ctx.set(e, s)?;
        }
        if !s.playing || s.start_at >= t1 {
            continue;
        }
        // A sound not (yet) in the bank waits: it starts on the first tick it is there.
        let Some((rate, frames)) = bank.info(s.sound) else {
            continue;
        };
        let motion = Motion {
            prev: None,
            tick_rate,
        };
        let w = wanted(
            ctx, &places, e, &s, &ear, &audio, occluder, None, motion, rate, frames,
        );
        let delay = if s.start_at > t0 {
            s.start_at - t0
        } else {
            0.0
        };
        fresh.push(Fresh {
            e,
            s,
            w,
            rate,
            frames,
            delay,
            layers: bank.synth_layers(s.sound),
            is_virtual: false,
        });
    }

    // The voice cap, and the live synths' layers under theirs: the lowest standing is culled (or goes virtual, with
    // `virtualize`), playing or not yet started; a virtual voice back
    // within the cap is heard again from its playhead.
    let cap = audio.max_voices.max(1) as usize;
    let layers = (sounding.iter().map(|v| v.layers))
        .chain(fresh.iter().map(|f| f.layers))
        .sum::<usize>();
    if sounding.len() + fresh.len() > cap
        || layers > MAX_SOUNDING_LAYERS
        || sounding.iter().any(|v| v.is_virtual)
    {
        // (standing, index into sounding, index into fresh)
        let mut all: Vec<(Standing, Option<usize>, Option<usize>)> = Vec::new();
        for (i, v) in sounding.iter().enumerate() {
            all.push((
                standing(v.priority, v.gain, u64::from(v.voice)),
                Some(i),
                None,
            ));
        }
        for (i, f) in fresh.iter().enumerate() {
            all.push((
                standing(f.s.priority, f.w.gain, u64::MAX / 2 + i as u64),
                None,
                Some(i),
            ));
        }
        og_core::sort::sort_by_key(&mut all, |a| std::cmp::Reverse(a.0));
        let mut cull_fresh = vec![false; fresh.len()];
        let (mut kept, mut sounding_layers) = (0, 0);
        for (_, playing, starting) in all {
            let layers =
                playing.map_or(0, |i| sounding[i].layers) + starting.map_or(0, |i| fresh[i].layers);
            let within = kept < cap && sounding_layers + layers <= MAX_SOUNDING_LAYERS;
            if within {
                kept += 1;
                sounding_layers += layers;
            }
            if let Some(i) = playing {
                let v = &sounding[i];
                let set_virtual = |ctx: &SystemContext<'_>, is_virtual: bool| -> Result<()> {
                    let p = ctx.get::<AudioPlayback>(v.e)?;
                    ctx.set(v.e, AudioPlayback { is_virtual, ..p })
                };
                if within && v.is_virtual {
                    // Heard again where it would have been (a resumed play fades in).
                    commands.push(v.play);
                    if whole {
                        snapshot.push(v.play);
                    }
                    if v.direction != Vec3::ZERO {
                        let h = hrtf_command(tick, v.voice, v.direction);
                        commands.push(h);
                        if whole {
                            snapshot.push(h);
                        }
                    }
                    let mut knobs = Vec::new();
                    (link.synths).set_up(&bank, (tick, v.voice, v.play.sound), &mut knobs);
                    commands.extend_from_slice(&knobs);
                    if whole {
                        snapshot.extend_from_slice(&knobs);
                    }
                    live.push(v.voice);
                    set_virtual(ctx, false)?;
                } else if !within && !v.is_virtual {
                    let mut c = Command::new(Op::Stop, tick);
                    c.voice = v.voice;
                    commands.push(c);
                    live.retain(|x| *x != v.voice);
                    snapshot.retain(|c| c.voice != v.voice);
                    if v.virtualize {
                        set_virtual(ctx, true)?;
                    } else {
                        let p = ctx.get::<AudioPlayback>(v.e)?;
                        ended(ctx, v.e, &p, end_reason::CULLED)?;
                        let s = ctx.get::<AudioSource>(v.e)?;
                        ctx.set(
                            v.e,
                            AudioSource {
                                playing: false,
                                ..s
                            },
                        )?;
                        ctx.remove::<AudioPlayback>(v.e)?;
                    }
                }
            }
            if let Some(i) = starting
                && !within
            {
                if fresh[i].s.virtualize {
                    fresh[i].is_virtual = true;
                } else {
                    cull_fresh[i] = true;
                }
            }
        }
        let mut k = 0;
        fresh.retain(|f| {
            let keep = !cull_fresh[k];
            k += 1;
            if !keep {
                let _ = ctx.send(SoundEnded {
                    entity: f.e.to_bits(),
                    sound: f.s.sound,
                    voice: 0,
                    reason: end_reason::CULLED,
                });
                let _ = ctx.set(
                    f.e,
                    AudioSource {
                        playing: false,
                        ..f.s
                    },
                );
            }
            keep
        });
    }

    let mut names = VoiceNames {
        tick,
        taken: voiced.iter().map(|v| v.0).collect(),
        plays: BTreeMap::new(),
    };
    for Fresh {
        e,
        s,
        w,
        rate,
        frames,
        delay,
        layers: _,
        is_virtual,
    } in fresh
    {
        let voice = names.name(s.sound);
        // A start inside the tick: that many frames of the sound later.
        let position = -(delay * f64::from(rate) * f64::from(w.pitch));
        // A start part-way into the sound (startOffset): a cue after the play.
        let cue = if s.start_offset > 0.0 && s.start_offset.is_finite() {
            s.start_offset * f64::from(rate)
        } else {
            0.0
        };
        let mut started = Vec::with_capacity(3);
        if s.fade > 0.0 {
            // Fade in: start silent, then ramp to the gain.
            let silent = Wanted { gain: 0.0, ..w };
            started.push(voice_command(
                Op::Play,
                tick,
                voice,
                s.sound,
                &silent,
                position,
            ));
            started.push(voice_command(
                Op::Params,
                tick,
                voice,
                s.sound,
                &w,
                f64::from(s.fade),
            ));
        } else {
            started.push(voice_command(Op::Play, tick, voice, s.sound, &w, position));
        }
        if cue > 0.0 {
            started.insert(1, voice_command(Op::Cue, tick, voice, s.sound, &w, cue));
        }
        if w.direction != Vec3::ZERO {
            started.push(hrtf_command(tick, voice, w.direction));
        }
        link.synths.begin(&bank, s.sound, link.tick_rate);
        (link.synths).set_up(&bank, (tick, voice, s.sound), &mut started);
        if !is_virtual {
            commands.extend_from_slice(&started);
            if whole {
                snapshot.extend_from_slice(&started);
            }
        }
        ctx.send(SoundStarted {
            entity: e.to_bits(),
            sound: s.sound,
            voice,
        })?;
        // The playhead as if it had started `cue` frames earlier: the sound
        // reaches frame f at delay + (f - cue) / rate, so a one-shot ends on
        // the tick its rest ends in.
        let (cursor, done) =
            advance_in(&bank, s.sound, position + cue, rate, tick_rate, &w, frames);
        if done {
            // Shorter than one tick: it starts and ends in this tick.
            ctx.send(SoundEnded {
                entity: e.to_bits(),
                sound: s.sound,
                voice,
                reason: end_reason::FINISHED,
            })?;
            ctx.set(
                e,
                AudioSource {
                    playing: false,
                    ..s
                },
            )?;
            continue;
        }
        if !is_virtual {
            live.push(voice);
        }
        voiced.push((voice, e.to_bits()));
        ctx.insert(
            e,
            AudioPlayback {
                voice,
                sound: s.sound,
                cursor,
                gain: w.gain,
                pan: w.pan,
                pitch: w.pitch,
                bus: w.bus,
                flags: w.flags,
                loop_start: w.loop_start,
                loop_end: w.loop_end,
                lowpass: w.lowpass,
                position: w.position,
                direction: w.direction,
                is_virtual,
                occlusion: w.occlusion,
            },
        )?;
    }

    // Fire-and-forget deterministic spatial one-shots (`og.audio.playAt`).
    let mut play_ats = link.take_play_at();
    play_ats.extend(scatter::emit(ctx, &places, &bank)?);
    for (seq, req) in play_ats.into_iter().enumerate() {
        let Some((_rate, frames)) = bank.info(req.sound) else {
            continue;
        };
        if frames == 0 {
            continue;
        }
        let (mut gain, pitch) = crate::play_at::apply_jitter(&req, stream.hash, tick, seq as u32);
        let mut pan = req.pan.clamp(-1.0, 1.0);
        let mut flags = 0u8;
        let mut lowpass = 0.0f32;
        let mut direction = Vec3::ZERO;
        if let Some(pos) = req.position {
            let synthetic = AudioSource {
                sound: req.sound,
                spatial: true,
                ref_distance: req.ref_distance,
                max_distance: req.max_distance,
                ..AudioSource::default()
            };
            let (g, sp) = spatialise(&ear, pos, &synthetic);
            gain *= g;
            pan = sp;
            flags |= FLAG_SPATIAL;
            if ear.hrtf {
                direction = (ear.inverse * (pos - ear.position)).normalize_or_zero();
                if direction == Vec3::ZERO {
                    direction = og_core::facing::CAMERA_FORWARD;
                }
            }
            let src_entity = req.entity.unwrap_or_else(|| Entity::from_bits(0));
            if req.occlude
                && let Some(o) = occluder
            {
                let occ = o(pos, ear.position, src_entity, ear.entity).occlusion;
                apply_occlusion(&mut gain, &mut lowpass, &audio, occ);
            }
        }
        let voice = names.name(req.sound);
        let bus = if (req.bus as usize) < MAX_BUSES
            && ((req.bus as usize) < BUS_COUNT || ear.user_buses & (1 << req.bus) != 0)
        {
            req.bus
        } else {
            req.bus.min(BUS_COUNT as u8 - 1)
        };
        let cmd = Command {
            op: Op::Play,
            flags,
            bus,
            voice,
            tick,
            sound: req.sound,
            gain,
            pitch: clamp_pitch(pitch),
            pan,
            loop_start: 0,
            loop_end: frames as u32,
            lowpass,
            position: f64::from(req.start.clamp(0.0, 0.99)) * frames as f64,
        };
        commands.push(cmd);
        if direction != Vec3::ZERO {
            commands.push(hrtf_command(tick, voice, direction));
        }
    }

    // The stream hash covers every tick that has commands.
    if !commands.is_empty() {
        let mut h = StableHasher::new();
        h.write_u64(stream.hash);
        h.write(&encode(&commands));
        stream.hash = h.finish();
        stream.commands += commands.len() as u64;
    }
    live.sort_unstable();
    stream.voices = live.len() as u32;
    *ctx.resource_mut::<AudioStream>()? = stream;

    let packet = if resync {
        let mut all = vec![Command::new(Op::StopAll, tick)];
        let s4 = stream.bus_sent.to_array();
        let sent_all: [f32; BUS_COUNT] = [s4[0], s4[1], s4[2], s4[3], stream.voice_sent];
        for (b, &g) in sent_all.iter().enumerate() {
            let mut c = Command::new(Op::Bus, tick);
            c.bus = b as u8;
            c.gain = g;
            all.push(c);
        }
        all.extend(fx_commands(&fx_now, tick));
        all.extend(
            graph
                .iter()
                .enumerate()
                .filter_map(|(i, &v)| graph_command(i, v, tick, 0.0)),
        );
        all.append(&mut snapshot);
        TickPacket {
            tick,
            commands: all,
            live: None,
            resync: true,
            after: None,
        }
    } else {
        TickPacket {
            tick,
            commands,
            live: None,
            resync: false,
            after: None,
        }
    };
    // `live` is sorted above. A source that starts this tick has its playhead
    // only after the tick's commands apply, so the lookup is built from the
    // tick's own decisions rather than a query.
    let mut entity_voices = og_core::IdMap::new();
    for (voice, entity) in voiced {
        if live.binary_search(&voice).is_ok() {
            entity_voices.insert(entity, voice);
        }
    }
    link.set_entity_voices(entity_voices);
    link.publish(packet, &snapshot, live, local_gains, ramp);
    Ok(())
}
