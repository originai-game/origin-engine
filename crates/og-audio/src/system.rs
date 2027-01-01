//! The tick side: `install` registers the records and the `og.audio`
//! system, which turns AudioSource changes into the tick's commands, keeps
//! each playing source's playhead (so `SoundEnded` lands on a tick that only
//! depends on the world), and hands the commands to an attached sink.

use crate::command::{
    Command, FLAG_LOOP, FLAG_PRESENTATION, FLAG_SPATIAL, Op, TickPacket, encode, fx,
};
use crate::play_at::PlayAtDesc;
use crate::rt::{AtomicMixStats, AudioSimTx, BusMeterSnapshot, VisemeWeights};
use crate::schema::{
    Audio, AudioBusFx, AudioBusNode, AudioEvent, AudioEventVoice, AudioListener, AudioMix,
    AudioPlayback, AudioSnapshot, AudioSource, AudioStream, BUS_COUNT, CameraPose, GRAPH_LEN,
    GRAPH_STRIDE, LipSync, MAX_BUSES, Parent, ReverbZone, SoundEnded, SoundScatter, SoundStarted,
    Transform, Volume, end_reason, panning_model, zone_weight,
};
use crate::sound::SoundBank;
use og_core::IdMap;
use og_core::glam::{Mat4, Quat, Vec3, Vec4};
use og_core::hash::StableHasher;
use og_core::{Reflect, Result};
use og_ecs::{Entity, QueryDesc, SystemContext, SystemDesc, World};
use std::collections::{BTreeSet, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

mod scatter;
mod synths;
mod tick;
pub use tick::{clamp_pitch, restored};
use tick::{fresh_mix, run};
pub(crate) use tick::{fx_hash, fx_state};

/// The system's name in the schedule.
pub const SYSTEM_NAME: &str = "og.audio";

/// Packets a non-capture sink may leave undrained before the oldest are
/// dropped (about 17 s at 60 Hz). Capture retains every packet.
pub const MAX_QUEUED_PACKETS: usize = 1024;

/// Fractional acoustic occlusion & diffraction result returned by [`Occluder`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct OcclusionSample {
    /// 0.0 = unobstructed, 1.0 = fully occluded (direct attenuation + low-pass).
    pub occlusion: f32,
    /// 0.0 = open air, 1.0 = fully obstructed (diffracted / indirect path attenuation).
    pub obstruction: f32,
}

/// Evaluates fractional acoustic occlusion between a source and the listener
/// (the host casts a 5-ray multi-wall + diffraction bundle); `og.AudioSource.occlude`
/// asks it. Receives `(source_pos, listener_pos, source_entity, listener_entity)`
/// so both endpoints' own colliders are excluded.
pub type Occluder =
    Arc<dyn Fn(Vec3, Vec3, Entity, Option<Entity>) -> OcclusionSample + Send + Sync>;

/// Whether the world is shared with other peers now (a room's lockstep
/// runs): the camera is then each peer's own and is not heard from.
pub type Shared = Arc<dyn Fn() -> bool + Send + Sync>;

/// How audio joins a world.
#[derive(Clone, Default)]
pub struct AudioDesc {
    /// The bank sources' `sound` handles index; a fresh one when `None`.
    pub bank: Option<SoundBank>,
    /// Continue this link (and its bank) instead of making a new one, so a
    /// sink attached to it keeps receiving: a hot reload's rebuilt world
    /// passes the old world's link. Ignored when its tick rate differs.
    pub link: Option<AudioLink>,
    /// Occlusion's ray (none: nothing occludes).
    pub occluder: Option<Occluder>,
    /// Whether the world is shared now (none: never).
    pub shared: Option<Shared>,
}

impl std::fmt::Debug for AudioDesc {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("AudioDesc")
            .field("bank", &self.bank)
            .field("link", &self.link)
            .field("occluder", &self.occluder.is_some())
            .field("shared", &self.shared.is_some())
            .finish()
    }
}

#[derive(Default)]
struct LinkState {
    attached: bool,
    capture: bool,
    resync: bool,
    /// The next packet's [`TickPacket::after`].
    after: Option<u64>,
    last_tick: Option<u64>,
    last_live: Vec<u32>,
    /// The world's voices the sink sounds, by what it was sent.
    sounding: BTreeSet<u32>,
    /// What waits for the sink, each with `sounding` as it was before.
    packets: VecDeque<(TickPacket, BTreeSet<u32>)>,
    dropped: u64,
    /// The tick the world will run next (the end of the audio produced so far).
    next_tick: u64,
    /// A rollback's replay of ticks the sink already heard ([`AudioLink::rewound`]).
    replay: Option<Replay>,
    /// The plays each recent tick sent the sink: (voice, sound).
    sent: std::collections::BTreeMap<u64, Vec<(u32, u64)>>,
    feedback: Vec<Command>,
    next_feedback: u32,
    /// Last per-peer local bus gains sent to the sink (og.Audio.{master,music,sfx,ui}
    /// multiplied by AudioSnapshot gains). Presentation-only: never enters AudioStream
    /// or world_hash.
    local_bus_sent: [f32; BUS_COUNT],
    /// Optional lock-free RT sender for native `DeviceSink`: when set, `publish`
    /// pushes packets directly into `sim_to_rt` so the audio callback
    /// never locks `LinkState`.
    rt_tx: Option<AudioSimTx>,
    /// Deterministic fire-and-forget spatial one-shots queued via `og.audio.playAt`
    /// during the current tick and consumed by `og.audio` into the hashed command stream.
    play_at_queue: Vec<PlayAtDesc>,
    /// Presentation lookup of active ECS entity -> mixer voice id (for RT viseme queries).
    entity_voices: IdMap<u64, u32>,
}

impl LinkState {
    /// Notes the voices `commands` start and stop in the sink.
    fn hear(&mut self, commands: &[Command]) {
        for c in commands {
            match c.op {
                Op::Play => {
                    self.sounding.insert(c.voice);
                }
                Op::Stop => {
                    self.sounding.remove(&c.voice);
                }
                Op::StopAll => self.sounding.clear(),
                _ => {}
            }
        }
    }
}

/// The ticks a rollback runs again (presentation only: nothing here reaches
/// the world, its stream hash or the command stream it hashes).
#[derive(Clone, Debug)]
struct Replay {
    /// The present: the ticks below it were heard once already.
    until: u64,
    /// A play the first run did not send is still worth sending this many
    /// ticks late (about 100 ms); later, it is dropped.
    late: u64,
    /// The voices whose play came later than that.
    missed: BTreeSet<u32>,
}

/// Whether a voice the sink missed the start of is still worth joining where
/// it now is (`play`): a loop, or anything else while at most a tenth of it
/// has gone by. A blow or a step is over; a song is not.
fn joins(play: &Command) -> bool {
    play.looping() || play.position <= 0.1 * f64::from(play.loop_end)
}

/// The ticks of plays kept to recognise a replayed one.
const KEEP_SENT: u64 = 256;

/// `AudioStream.listener`'s bits while the camera is the listener (Godot's
/// rule: without a listener entity, the camera is heard from). A live
/// entity's bits are at most 2^53 - 1 (`og_core::handle`), so it is never
/// one.
const CAMERA_LISTENER: u64 = u64::MAX;

/// The connection between one world's audio system and its sink (a mixer
/// on the web Worker, cpal, or the null sink). Cloning shares it.
#[derive(Clone)]
pub struct AudioLink {
    state: Arc<Mutex<LinkState>>,
    bank: SoundBank,
    tick_rate: u32,
    listen: crate::listen::Listen,
    atomic_stats: Arc<AtomicMixStats>,
    /// Where the live synths' knobs stand: world state (the world's block
    /// holds the same).
    synths: synths::Synths,
    /// Presentation-side output latency reported by the host audio sink
    /// (`f64::to_bits`). Strictly outside ECS/snapshots/world_hash.
    output_latency_bits: Arc<AtomicU64>,
    /// The world's clock stands ([`AudioLink::hold`]).
    pub(crate) held: Arc<AtomicBool>,
}

impl std::fmt::Debug for AudioLink {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "AudioLink({} Hz, {:?})", self.tick_rate, self.bank)
    }
}

impl AudioLink {
    /// A non-world one-shot on the UI bus. It is never saved, hashed or
    /// replayed from a world snapshot, and creates no ECS entity or event.
    pub fn play_feedback(
        &self,
        tick: u64,
        sound: u64,
        volume: f32,
        pitch: f32,
        pan: f32,
        lowpass: f32,
    ) -> std::result::Result<(), String> {
        if !volume.is_finite()
            || volume < 0.0
            || !pitch.is_finite()
            || pitch <= 0.0
            || !pan.is_finite()
            || !lowpass.is_finite()
            || lowpass < 0.0
        {
            return Err(
                "feedback requires finite volume >= 0, pitch > 0, pan, and lowpass >= 0".into(),
            );
        }
        if self.bank.get(sound).is_none() {
            return Err("feedback sound is not loaded".into());
        }
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if !state.attached || state.replay.is_some() {
            return Ok(());
        }
        state.next_feedback = state.next_feedback.wrapping_add(1).max(1);
        let mut command = Command::new(Op::Play, tick);
        command.flags = FLAG_PRESENTATION;
        command.bus = crate::schema::Bus::Ui as u8;
        command.voice = state.next_feedback;
        command.sound = sound;
        command.gain = volume;
        command.pitch = pitch;
        command.pan = pan.clamp(-1.0, 1.0);
        command.lowpass = lowpass;
        state.feedback.push(command);
        Ok(())
    }

    /// Presentation-only UI modal audio ducking: smoothly lowers `Bus::Music`
    /// (`0.40×`) and `Bus::Sfx` (`0.50×`) via `fx::UI_DUCK` while a UI modal
    /// is open without mutating user bus volumes or affecting `world_hash`.
    pub fn set_ui_duck(&self, tick: u64, active: bool) {
        let mut state = self.state.lock().expect("audio link");
        if !state.attached || state.replay.is_some() {
            return;
        }
        for (bus, gain) in [
            (
                crate::schema::Bus::Music as u8,
                if active { 0.40 } else { 1.0 },
            ),
            (
                crate::schema::Bus::Sfx as u8,
                if active { 0.50 } else { 1.0 },
            ),
        ] {
            let mut command = Command::new(Op::Fx, tick);
            command.flags = FLAG_PRESENTATION;
            command.bus = bus;
            command.voice = crate::command::fx::UI_DUCK;
            command.gain = gain;
            state.feedback.push(command);
        }
    }

    /// Discard unheard presentation sounds on restore; never replay them.
    pub fn clear_feedback(&self) {
        let mut state = self.state.lock().unwrap_or_else(|e| e.into_inner());
        state.feedback.clear();
        for (packet, _) in &mut state.packets {
            packet.commands.retain(|c| c.flags & FLAG_PRESENTATION == 0);
        }
    }

    /// The world's clock stands (a loading screen covers it) or goes on.
    /// Meanwhile music and the UI's sounds play on and every other voice stops
    /// where it is. Presentation only.
    pub fn hold(&self, on: bool) {
        self.held.store(on, Ordering::Relaxed);
    }

    /// Whether [`AudioLink::hold`] said so.
    pub fn held(&self) -> bool {
        self.held.load(Ordering::Relaxed)
    }

    /// The sounds.
    pub fn bank(&self) -> &SoundBank {
        &self.bank
    }

    /// Ticks per second of the world.
    pub fn tick_rate(&self) -> u32 {
        self.tick_rate
    }

    /// What the sink's mixer rendered last (the probe's `listen`).
    pub fn listen(&self) -> &crate::listen::Listen {
        &self.listen
    }

    /// Lock-free read of the RT 3-band speech viseme envelope for `entity`'s active `AudioSource`.
    pub fn viseme_for_entity(&self, entity: u64) -> VisemeWeights {
        let voice = self
            .state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entity_voices
            .get(&entity)
            .copied()
            .unwrap_or(0);
        self.atomic_stats.load_viseme(voice)
    }

    pub(crate) fn set_entity_voices(&self, voices: IdMap<u64, u32>) {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .entity_voices = voices;
    }

    /// Queues a deterministic one-shot spatial (or 2D) SFX (`og.audio.playAt`)
    /// without spawning an ECS entity. Consumed on the current tick by `og.audio`
    /// with deterministic seeded jitter and hashed into `og.AudioStream.hash`.
    pub fn play_at(&self, desc: PlayAtDesc) -> std::result::Result<(), String> {
        if !desc.volume.is_finite()
            || desc.volume < 0.0
            || !desc.pitch.is_finite()
            || desc.pitch <= 0.0
            || !desc.volume_jitter.is_finite()
            || !desc.pitch_jitter.is_finite()
        {
            return Err("playAt requires finite volume >= 0, pitch > 0, and finite jitter".into());
        }
        if desc.sound == 0 {
            return Ok(());
        }
        self.state
            .lock()
            .expect("audio link")
            .play_at_queue
            .push(desc);
        Ok(())
    }

    /// Sends knob `knob` ([`crate::live_synth::knob`]) of layer `layer` of the
    /// live synth `sound` to `value` over `glide` seconds, the synth's own
    /// when `None` (`og.audio.setLiveSynth`). World state: the tick's
    /// `og.audio` moves it.
    pub fn turn_synth(
        &self,
        sound: u64,
        (layer, knob, value): (usize, usize, f32),
        glide: Option<f32>,
    ) -> std::result::Result<(), String> {
        use crate::live_synth::{MAX_GLIDE, knob as knobs};
        let data = self.bank.get(sound);
        let patch = (data.as_ref().and_then(|s| s.live_synth())).ok_or("not a live synth")?;
        if layer >= patch.layers.len() {
            return Err(format!(
                "layer {layer}: it has {} (from 0)",
                patch.layers.len()
            ));
        }
        if knob >= knobs::COUNT || !value.is_finite() {
            return Err(format!("knob {knob} at {value}"));
        }
        let glide = glide.unwrap_or(patch.glide).clamp(0.0, MAX_GLIDE);
        let ticks = (glide * self.tick_rate as f32).round() as u32;
        (self.synths).turn((sound, patch), (layer, knob, value), ticks);
        Ok(())
    }

    pub(crate) fn take_play_at(&self) -> Vec<PlayAtDesc> {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        std::mem::take(&mut s.play_at_queue)
    }

    /// The sink mixer's latest counters, once a mixer has rendered into this link
    /// (lock-free atomic read).
    pub fn mix_stats(&self) -> Option<crate::mixer::MixStats> {
        self.atomic_stats.load()
    }

    /// Lock-free snapshot of all 16 buses' latest peak and RMS levels.
    pub fn bus_meters(&self) -> BusMeterSnapshot {
        self.atomic_stats.bus_meters()
    }

    /// Reports the host audio device + ring buffer latency in seconds (presentation-only).
    /// Never writes ECS or affects simulation state / `world_hash`.
    pub fn report_output_latency(&self, seconds: f64) {
        let clamped = if seconds.is_finite() {
            seconds.clamp(0.0, 10.0)
        } else {
            0.0
        };
        self.output_latency_bits
            .store(clamped.to_bits(), Ordering::Relaxed);
    }

    /// Presentation-only output latency in seconds (0.0 headless).
    /// Simulation ticks are forbidden from calling this (enforced by runtime).
    pub fn presentation_output_latency(&self) -> f64 {
        f64::from_bits(self.output_latency_bits.load(Ordering::Relaxed))
    }

    pub fn atomic_stats(&self) -> Arc<AtomicMixStats> {
        self.atomic_stats.clone()
    }

    /// Attaches a lock-free [`AudioSimTx`] for real-time audio hardware callbacks.
    pub fn attach_rt(&self, rt_tx: AudioSimTx) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.attached = true;
        s.capture = false;
        s.resync = true;
        s.local_bus_sent = [-1.0; BUS_COUNT];
        s.packets.clear();
        s.rt_tx = Some(rt_tx);
    }

    /// Starts queueing packets for a sink. The next tick sends a resync
    /// (every playing voice at its playhead) so a sink attached mid-game,
    /// such as an AudioContext unlocked at the first gesture, hears the
    /// music already playing.
    pub fn attach(&self) {
        self.attach_sink(false);
    }

    /// Capture must retain all commands between pumps, including the first
    /// packet that anchors the driven mixer's clock.
    pub(crate) fn attach_sink(&self, capture: bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.attached = true;
        s.capture = capture;
        s.resync = true;
        s.local_bus_sent = [-1.0; BUS_COUNT];
        s.packets.clear();
    }

    /// Stops queueing; the queue is dropped.
    pub fn detach(&self) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        s.attached = false;
        s.packets.clear();
        s.feedback.clear();
        s.rt_tx = None;
    }

    pub fn attached(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .attached
    }

    /// Every packet queued since the last drain, oldest first.
    pub fn drain(&self) -> Vec<TickPacket> {
        self.state
            .lock()
            .expect("audio link")
            .packets
            .drain(..)
            .map(|(packet, _)| packet)
            .collect()
    }

    /// The tick the world runs next: audio exists up to this tick's start.
    pub fn next_tick(&self) -> u64 {
        self.state
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .next_tick
    }

    /// A rollback put the world back to tick `to` and runs it forward again
    /// to `until`, the present: the sink already heard those ticks. Until
    /// then a replayed tick's packet drops each play the first run sent for
    /// the same voice and sound on that tick, keeps a new one only when it
    /// is at most `late` ticks old (else it would start too late to belong:
    /// about 100 ms), and the last replayed tick names the live voices, so
    /// a voice only the mispredicted run started stops, and starts at its
    /// playhead one the world plays and the sink does not: a loop that began
    /// too long ago, or a voice only that run stopped. No gap resync (the
    /// mixer's voices are right but for those). Packets of those ticks the
    /// sink has not drained yet are dropped first: it never heard them.
    /// This is presentation only; the world's audio is the world's.
    pub fn rewound(&self, to: u64, until: u64, late: u64) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        if to >= until {
            return;
        }
        let kept = s.packets.partition_point(|(p, _)| p.tick < to);
        let unheard = s.packets.split_off(kept);
        for (packet, _) in &unheard {
            s.sent.remove(&packet.tick);
        }
        if let Some((_, before)) = unheard.into_iter().next() {
            s.sounding = before;
        }
        let (until, missed) = match s.replay.take() {
            Some(r) => (r.until.max(until), r.missed),
            None => (until, BTreeSet::new()),
        };
        s.replay = Some(Replay {
            until,
            late,
            missed,
        });
        s.last_tick = to.checked_sub(1);
    }

    /// Packets dropped because the sink did not drain.
    pub fn dropped(&self) -> u64 {
        self.state.lock().unwrap_or_else(|e| e.into_inner()).dropped
    }

    /// Notes the tick. Whether it must resync the sink, and whether it is the
    /// last of a rollback's replay: both need every voice at its playhead.
    fn begin(&self, tick: u64) -> (bool, bool) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let gap = s.last_tick.is_some_and(|t| t + 1 != tick);
        if gap {
            // A restore or a skipped tick: the mixer's voices are not the world's.
            s.resync = true;
            s.after = s.after.or(Some(s.next_tick));
        }
        s.last_tick = Some(tick);
        s.next_tick = tick + 1;
        let resync = s.attached && std::mem::take(&mut s.resync);
        let last = s.replay.as_ref().is_some_and(|r| tick + 1 >= r.until);
        (resync, s.attached && last)
    }

    /// Queues the tick for the sink. `voices`: in a replay's last tick, what
    /// starts each voice at its playhead.
    fn publish(
        &self,
        packet: TickPacket,
        voices: &[Command],
        live: Vec<u32>,
        local_gains: [f32; BUS_COUNT],
        ramp: f64,
    ) {
        let mut s = self.state.lock().unwrap_or_else(|e| e.into_inner());
        let after = s.after.take();
        if !s.attached {
            s.last_live = live;
            return;
        }
        let mut packet = TickPacket { after, ..packet };
        let tick = packet.tick;
        let mut local_bus_cmds = Vec::new();
        for (b, (&g, was)) in local_gains
            .iter()
            .zip(s.local_bus_sent.iter_mut())
            .enumerate()
        {
            let g = g.max(0.0);
            if packet.resync || g.to_bits() != was.to_bits() {
                let mut c = Command::new(Op::Bus, tick);
                c.bus = b as u8;
                c.gain = g;
                c.position = if packet.resync { 0.0 } else { ramp };
                local_bus_cmds.push(c);
                *was = g;
            }
        }
        if !local_bus_cmds.is_empty() {
            // Replace any sim-level Op::Bus (which carries only AudioSnapshot gain)
            // with the combined per-peer local volume * snapshot gain, keeping any
            // leading StopAll first on resync.
            packet.commands.retain(|c| c.op != Op::Bus);
            let insert_at =
                usize::from(packet.commands.first().is_some_and(|c| c.op == Op::StopAll));
            packet.commands.splice(insert_at..insert_at, local_bus_cmds);
        }
        // The replay this tick ends.
        let mut over = None;
        match s.replay.take() {
            Some(mut r) if tick < r.until && !packet.resync => {
                let heard = s.sent.remove(&tick).unwrap_or_default();
                let mut again = Vec::new();
                packet.commands.retain(|c| {
                    if c.op != Op::Play {
                        return true;
                    }
                    let key = (c.voice, c.sound);
                    if heard.contains(&key) {
                        again.push(key);
                        return false;
                    }
                    let fresh = r.until - tick <= r.late;
                    if fresh {
                        again.push(key);
                    } else {
                        r.missed.insert(c.voice);
                    }
                    fresh
                });
                s.sent.insert(tick, again);
                if tick + 1 >= r.until {
                    over = Some(r);
                } else {
                    s.replay = Some(r);
                }
            }
            replay => {
                match replay {
                    Some(r) if tick < r.until => s.replay = Some(r),
                    ended => over = ended,
                }
                let plays: Vec<(u32, u64)> = packet
                    .commands
                    .iter()
                    .filter(|c| c.op == Op::Play)
                    .map(|c| (c.voice, c.sound))
                    .collect();
                if !plays.is_empty() {
                    s.sent.insert(tick, plays);
                }
            }
        }
        let before = s.sounding.clone();
        s.hear(&packet.commands);
        if let Some(r) = &over
            && !packet.resync
        {
            let absent = |c: &&Command| {
                live.binary_search(&c.voice).is_ok() && !s.sounding.contains(&c.voice)
            };
            let joining: BTreeSet<u32> = (voices.iter())
                .filter(|c| c.op == Op::Play && (!r.missed.contains(&c.voice) || joins(c)))
                .filter(absent)
                .map(|c| c.voice)
                .collect();
            let started = (voices.iter()).filter(|c| joining.contains(&c.voice));
            packet.commands.extend(started);
            s.sounding.extend(joining);
        }
        let floor = tick.saturating_sub(KEEP_SENT);
        s.sent.retain(|t, _| *t >= floor);
        // Appended after the deterministic stream was hashed and its replay
        // history recorded. These voices belong only to this presentation.
        for command in s.feedback.drain(..) {
            if command.tick == tick {
                packet.commands.push(command);
            }
        }
        // Within a replay `live` is of the past: naming it would stop a voice
        // that started later and is not sent again. Its last tick names them.
        let past = s.replay.is_some();
        if packet.resync || over.is_some() || (!past && live != s.last_live) {
            packet.live = Some(live.clone());
            s.sounding.retain(|v| live.binary_search(v).is_ok());
        }
        s.last_live = live;
        if packet.commands.is_empty() && packet.live.is_none() {
            return;
        }
        if let Some(rt_tx) = &mut s.rt_tx {
            if rt_tx.try_push(packet).is_err() {
                s.dropped += 1;
                s.resync = true;
            }
            return;
        }
        if !s.capture && s.packets.len() >= MAX_QUEUED_PACKETS {
            // Where the ticks turned back is still so for the packet behind.
            let after = s.packets.pop_front().and_then(|(p, _)| p.after);
            if let Some((next, _)) = s.packets.front_mut() {
                next.after = after.or(next.after);
            }
            s.dropped += 1;
            s.resync = true;
        }
        s.packets.push_back((packet, before));
    }
}

thread_local! {
    /// Each engine's link by engine id, per thread: an engine id is an index
    /// into og-runtime's engines of the thread that made it (thread-local),
    /// so two threads each have an engine 0. Every caller (the runtime, the
    /// host's sink calls, the probe) runs on the engine's thread; a sink's
    /// own threads hold a clone of the link, never look it up.
    static LINKS: std::cell::RefCell<IdMap<u32, AudioLink>> =
        const { std::cell::RefCell::new(IdMap::new()) };
}

/// Publishes an engine's link so its host's sink can find it by engine id
/// on the engine's thread.
pub fn publish_link(engine: u32, link: AudioLink) {
    LINKS.with(|l| l.borrow_mut().insert(engine, link));
}

/// The link of an engine of this thread, if `publish_link` was called for it.
pub fn link(engine: u32) -> Option<AudioLink> {
    LINKS.with(|l| l.borrow().get(&engine).cloned())
}

/// Forgets an engine's link (on destroy); its sink stops receiving.
pub fn retire_link(engine: u32) -> Option<AudioLink> {
    let link = LINKS.with(|l| l.borrow_mut().remove(&engine));
    if let Some(l) = &link {
        l.detach();
    }
    link
}

/// Registers `og.Volume` and grants og.audio its read: what a host calls
/// the first time a game uses the component, so an og.ReverbZone is
/// bounded by the volume on its entity.
pub fn enable_volumes(world: &mut World) -> Result<()> {
    world.register::<Volume>()?;
    world.grant(SYSTEM_NAME, &[Volume::NAME])
}

/// Registers audio's records (`og.AudioSource`, `og.AudioListener`,
/// `og.Audio`, `og.SoundStarted`, `og.SoundEnded`, the engine-owned
/// `og.AudioPlayback` and `og.AudioStream`, and `og.Transform` and
/// `og.Parent` when absent),
/// inserts the resources, and appends the `og.audio` system to the schedule.
/// Call it after the game's systems so the system sees the tick's changes.
pub fn install(world: &mut World, desc: &AudioDesc) -> Result<AudioLink> {
    world.register::<Transform>()?;
    world.register::<Parent>()?;
    world.register::<AudioSource>()?;
    world.register::<AudioListener>()?;
    let audio_id = world.register_scoped::<Audio>(og_core::StateScope::Session)?;
    world.set_scope(audio_id, og_core::StateScope::Session)?;
    world.register::<SoundStarted>()?;
    world.register::<SoundEnded>()?;
    world.register::<AudioPlayback>()?;
    world.register::<AudioStream>()?;
    world.register::<AudioBusFx>()?;
    world.register::<ReverbZone>()?;
    world.register::<AudioBusNode>()?;
    world.register::<AudioSnapshot>()?;
    world.register::<AudioEvent>()?;
    world.register::<AudioEventVoice>()?;
    world.register::<SoundScatter>()?;
    world.register::<AudioMix>()?;
    world.register::<LipSync>()?;
    crate::music::register(world)?;
    if !world.has_resource::<Audio>() {
        world.insert_resource(Audio::default())?;
    }
    world.insert_resource(fresh_mix(world))?;
    let tick_rate = world.time().rate;
    world.insert_resource(AudioStream {
        hash: 0,
        commands: 0,
        voices: 0,
        tick_rate,
        bus_sent: Vec4::splat(-1.0),
        voice_sent: -1.0,
        fx: fx_hash(&fx_state(&[None; BUS_COUNT], &Audio::default())),
        listener: 0,
        listener_at: Vec3::ZERO,
    })?;
    let link = match &desc.link {
        Some(l) if l.tick_rate == tick_rate => {
            // The new world's first tick resyncs the sink (a gap in ticks).
            l.clear_feedback();
            l.state.lock().unwrap_or_else(|e| e.into_inner()).resync = true;
            AudioLink {
                synths: synths::Synths::default(),
                ..l.clone()
            }
        }
        _ => AudioLink {
            state: Arc::new(Mutex::new(LinkState {
                local_bus_sent: [-1.0; BUS_COUNT],
                ..LinkState::default()
            })),
            bank: desc.bank.clone().unwrap_or_default(),
            tick_rate,
            listen: crate::listen::Listen::default(),
            atomic_stats: Arc::new(AtomicMixStats::new()),
            synths: synths::Synths::default(),
            output_latency_bits: Arc::new(AtomicU64::new(0.0f64.to_bits())),
            held: Arc::default(),
        },
    };
    world.add_state_block(synths::BLOCK, Box::new(link.synths.clone()))?;
    crate::music::install(world)?;
    crate::events::install(world)?;
    let system_link = link.clone();
    let occluder = desc.occluder.clone();
    let shared = desc.shared.clone();
    let mut desc = SystemDesc::new(SYSTEM_NAME)
        .read::<Audio>()
        .read::<AudioListener>()
        .read::<Transform>()
        .read::<Parent>()
        .read::<AudioBusFx>()
        .read::<AudioBusNode>()
        .write::<AudioSnapshot>()
        .write::<AudioMix>()
        .write::<ReverbZone>()
        .write::<AudioSource>()
        .write::<SoundScatter>()
        .write::<AudioPlayback>()
        .write::<AudioStream>()
        .write::<SoundStarted>()
        .write::<SoundEnded>()
        // 0: playing sources, 1: sources not yet started,
        // 2: playheads whose source was removed, 3: listeners.
        .query(
            QueryDesc::new()
                .write::<AudioSource>()
                .write::<AudioPlayback>(),
        )
        .query(
            QueryDesc::new()
                .write::<AudioSource>()
                .without::<AudioPlayback>(),
        )
        .query(
            QueryDesc::new()
                .write::<AudioPlayback>()
                .without::<AudioSource>(),
        )
        .query(QueryDesc::new().read::<AudioListener>().read::<Transform>())
        // 4: bus effects.
        .query(QueryDesc::new().read::<AudioBusFx>())
        // 5: reverb zones.
        .query(QueryDesc::new().write::<ReverbZone>().read::<Transform>())
        // 6: child entities, whose sources, listeners and zones are
        // placed down the og.Parent chain.
        .query(QueryDesc::new().read::<Parent>())
        // 7: user buses, 8: mixer snapshots, 9: sound scatters.
        .query(QueryDesc::new().read::<AudioBusNode>())
        .query(QueryDesc::new().write::<AudioSnapshot>())
        .query(QueryDesc::new().write::<SoundScatter>().read::<Transform>());
    // The camera as the listener, read only when the world has it (a game's
    // host always registers og.Camera, as ui_world declares its read;
    // without it the origin stand-in holds).
    if world.id_by_name("og.Camera").is_ok() {
        desc = desc.read::<CameraPose>();
    }
    world.add_system(desc, move |ctx| {
        // A shared world hears only what every peer holds alike.
        let camera = !shared.as_ref().is_some_and(|s| s());
        run(ctx, &system_link, occluder.as_ref(), camera)
    })?;
    Ok(link)
}

#[cfg(test)]
mod feedback_tests {
    use super::*;
    use crate::schema::Bus;

    #[test]
    fn play_feedback_forwards_pan_and_lowpass_and_ui_duck_sets_presentation_flag() {
        let bank = SoundBank::new();
        let sound = bank
            .insert_pcm("click", 48_000, 1, &[1000i16; 128])
            .unwrap();
        let link = AudioLink {
            state: Arc::new(Mutex::new(LinkState {
                local_bus_sent: [-1.0; BUS_COUNT],
                ..LinkState::default()
            })),
            bank,
            tick_rate: 60,
            listen: crate::listen::Listen::default(),
            atomic_stats: Arc::new(AtomicMixStats::new()),
            synths: synths::Synths::default(),
            output_latency_bits: Arc::new(AtomicU64::new(0.0f64.to_bits())),
            held: Arc::default(),
        };
        link.attach();

        link.play_feedback(1, sound, 0.8, 1.05, -0.35, 3200.0)
            .expect("play_feedback");
        link.set_ui_duck(1, true);

        let fb = link.state.lock().unwrap().feedback.clone();
        assert_eq!(fb.len(), 3);
        assert_eq!(fb[0].op, Op::Play);
        assert!((fb[0].pan - (-0.35)).abs() < 1e-5);
        assert!((fb[0].lowpass - 3200.0).abs() < 1e-5);
        assert_ne!(fb[0].flags & FLAG_PRESENTATION, 0);
        assert_eq!(fb[1].op, Op::Fx);
        assert_eq!(fb[1].voice, fx::UI_DUCK);
        assert_eq!(fb[1].bus, Bus::Music as u8);
        assert!((fb[1].gain - 0.40).abs() < 1e-5);
        assert_ne!(fb[1].flags & FLAG_PRESENTATION, 0);
        assert_eq!(fb[2].bus, Bus::Sfx as u8);
        assert!((fb[2].gain - 0.50).abs() < 1e-5);
    }
}
