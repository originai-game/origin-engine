//! Sound: inside the tick, the engine's og.audio system (after the game's systems and physics) turns AudioSource changes into a deterministic, time-stamped command stream; outside the tick the host's mixer renders it (an AudioWorklet on the web, the output device, a capture or a null sink natively).
//! The stream, not the PCM, is world state: snapshots, restore and the world hash cover it, and nothing a sink does reaches the world. Spatial sound is computed in the tick, from world transforms (og.Transform down og.Parent), so it is in the stream.
#![og::module(audio, core(AudioSource, createSound, SoundDesc))]

/// SoundEnded.reason: a one-shot played to its end.
pub const SOUND_FINISHED: u32 = 0;

/// SoundEnded.reason: `playing` was set to false.
pub const SOUND_STOPPED: u32 = 1;

/// SoundEnded.reason: the AudioSource was removed from a living entity.
pub const SOUND_REMOVED: u32 = 2;

/// SoundEnded.reason: `sound` changed while it played.
pub const SOUND_REPLACED: u32 = 3;

/// SoundEnded.reason: more sources played than Audio.maxVoices, or live synths with more than 128 layers between them, and this one stood lowest (priority, then volume, then age).
pub const SOUND_CULLED: u32 = 4;

/// SoundEnded.reason: AudioSource.retrigger started the sound again from the top; a new voice plays it.
pub const SOUND_RETRIGGERED: u32 = 5;

/// The bus a source plays on; every bus passes through master.
pub enum AudioBus {
    /// The master bus: what every bus passes through.
    master,
    /// Music.
    music,
    /// Sound effects.
    sfx,
    /// Interface sounds.
    ui,
    /// Character speech and dialogue.
    voice,
}

/// An AudioBus field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AudioBus)]
pub struct AudioBus;

/// How an AudioListener places spatial sources between the ears, as Web Audio's PannerNode.panningModel.
pub enum PanningModel {
    /// The stereo panner (Web Audio's equal-power law): for speakers.
    equalpower,
    /// For headphones: a spherical-head model (Brown and Duda, 1998) that delays the far ear by the interaural time difference (up to 0.66 ms) and shadows its highs (up to -20 dB), so a source moves between the ears; front and back, up and down are not told apart (no pinna).
    hrtf,
}

/// How the mixer resamples a voice whose pitch or sound rate differs from the output's.
pub enum AudioResampler {
    /// Linear interpolation: the engine's mix before round 4, cheaper, with duller highs (-3.4 dB at 15 kHz from 44.1 kHz) and images (-11.5 dB there).
    linear,
    /// A Kaiser-windowed sinc (beta 7, 16 taps, 2048 phases; widened up to 64 taps for a voice pitched up to 4x): flat to the highs, images below -70 dB.
    sinc,
}

/// An AudioResampler field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AudioResampler)]
pub struct AudioResampler;

/// A PanningModel field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = PanningModel)]
pub struct PanningModel;

/// A sound an entity plays. Level-triggered: while `playing` is true it plays (inserting a source plays it), setting it false stops it, and a one-shot that reaches its end sets it back to false and sends og.SoundEnded.
/// A one-shot of F frames at rate R and pitch p started in tick S ends in tick S + ceil(F * tickRate / (R * p)) - 1. A despawned entity's voice is silenced without an event.
#[og::aliases("sound emitter, AudioSource, AudioStreamPlayer, play a sound")]
#[og::component]
pub struct AudioSource {
    #[og::group("Sound")]
    /// The sound, from og.load.sound; 0 plays nothing. A handle not yet loaded waits and starts on the first tick it is there.
    pub sound: Sound,
    /// The bus it plays on.
    #[og::default(sfx)]
    pub bus: AudioBus,
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub volume: f32,
    /// Playback rate: 2 is an octave up and half as long.
    #[og::default(1)]
    #[og::min(0.0625)]
    #[og::max(16)]
    #[og::tunable]
    pub playbackRate: f32,
    /// Stereo position of a non-spatial source, -1 left to 1 right.
    #[og::min(-1)]
    #[og::max(1)]
    #[og::tunable]
    pub pan: f32,
    /// Loop between loopStart and loopEnd, seamlessly.
    pub r#loop: bool,
    /// Where a loop restarts.
    #[og::min(0)]
    #[og::unit(s)]
    pub loopStart: f32,
    /// Where a loop wraps; 0 is the sound's end.
    #[og::min(0)]
    #[og::unit(s)]
    pub loopEnd: f32,
    #[og::group("Distance")]
    /// Attenuate and pan by the entity's world transform (its og.Transform down og.Parent) relative to the listener.
    pub spatial: bool,
    /// Full volume up to this distance, as Web Audio's PannerNode.refDistance.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub refDistance: f32,
    /// No quieter past this distance, as Web Audio's PannerNode.maxDistance.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// How fast volume falls with distance, in Web Audio's inverse model: ref / (ref + rolloff * (clamp(d, ref, max) - ref)).
    #[og::default(1)]
    #[og::min(0)]
    #[og::tunable]
    pub rolloffFactor: f32,
    #[og::group("Playing and priority")]
    /// Plays while true; the engine sets it false when a one-shot ends.
    #[og::default(true)]
    pub playing: bool,
    /// When more than Audio.maxVoices would play, the lowest priority is stopped first (then the quietest, then the oldest), with SoundEnded reason SOUND_CULLED.
    #[og::default(128)]
    #[og::min(0)]
    #[og::max(255)]
    pub priority: u32,
    #[og::group("Filters")]
    /// A low-pass filter on this source, its cutoff; 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub lowpass: f32,
    /// A spatial source behind a collider (a physics ray to the listener) plays at Audio.occlusionGain through a low-pass at Audio.occlusionCutoff.
    pub occlude: bool,
    /// A spatial source's low-pass by distance: the cutoff at maxDistance, from 20 kHz at refDistance (log-linear between); 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub distanceCutoff: f32,
    #[og::group("Timing")]
    /// Starts at this world time (seconds since tick 0), to the sample, even inside a tick; 0 or a time past starts at once. Music.nextBar and Music.nextBeat give musical times.
    #[og::min(0)]
    #[og::unit(time)]
    pub startAt: f64,
    /// Where in the sound it starts, in seconds of the sound: started at startAt (or at once) from this far in, to the sample and at full gain, so a resumed phrase continues instead of restarting. Past a one-shot's end it plays nothing; a loop wraps into its region.
    #[og::min(0)]
    #[og::unit(s)]
    pub startOffset: f64,
    /// Starts, stops and volume changes ramp over this long: a crossfade is one source stopped and another started with the same fade; 0 is 5 ms.
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    #[og::group("Doppler and cone")]
    /// Doppler: how much the source's and listener's tick velocities along the line between them shift a spatial source's pitch: times (c - DF * vListener) / (c - DF * vSource), c Audio.speedOfSound, DF this times AudioListener.dopplerFactor (OpenAL's). 1 is physical, 0 off; DF * v is held within c/2.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub dopplerFactor: f32,
    /// Directivity: a spatial source plays at full volume while the listener is within this half-angle of the source's +Z, as SpotLight.angle counts a cone; pi with outerAngle pi is omnidirectional. Half of Web Audio's and three.js PositionalAudio's coneInnerAngle, in radians.
    #[og::default(3.1415927)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub innerAngle: f32,
    /// Past this half-angle from the source's +Z it plays at outerGain; between innerAngle and this the gain falls linearly with the angle.
    #[og::default(3.1415927)]
    #[og::min(0)]
    #[og::max(3.1416)]
    #[og::unit(rad)]
    #[og::tunable]
    pub outerAngle: f32,
    /// The gain outside outerAngle.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub outerGain: f32,
    #[og::group("Voice and routing")]
    /// Past Audio.maxVoices it goes virtual instead of being culled: silent, its playhead running on (a one-shot still ends on its tick), and heard again from where it would be, fading in, once it stands within the cap. Without it the source is culled (SOUND_CULLED, playing false).
    pub virtualize: bool,
    /// Set true to start the sound again from the top (its startOffset, its startAt) this tick, playing or not, without a level change on `playing`: the voice playing ends (SOUND_RETRIGGERED) and a new one starts in the same tick. The engine sets it back to false and `playing` true.
    pub retrigger: bool,
    /// A user bus of the bus graph (5 to 15, declared by an og.AudioBusNode) it plays into instead of `bus`; 0, or an index no node declares, plays on `bus`.
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
}

/// Where spatial sources are heard from: the entity's world transform (its og.Transform down og.Parent, so a listener under a camera rig hears from the rig), looking down its -Z with +X to the right (three.js's convention). The first listener in query order is used; with none, the camera (og.Camera's pose), whose movement is the Doppler velocity; with no camera, or while a room's lockstep runs (each peer's camera is its own), the origin looking down -Z: a game in a room puts og.AudioListener on one entity, the same on every peer (the listener is shared simulation, as what it hears is: a peer's own listener desynchronizes the room).
#[og::component]
pub struct AudioListener {
    /// A gain on every spatial source this listener hears.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub volume: f32,
    /// Scales every spatial source's Doppler shift (AudioSource.dopplerFactor); 0 turns Doppler off for this listener.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::tunable]
    pub dopplerFactor: f32,
    /// How spatial sources are placed between the ears: equalpower (speakers) or hrtf (headphones). Non-spatial sources keep their pan either way; the stereo path is unchanged while it is equalpower.
    #[og::default(equalpower)]
    pub panningModel: PanningModel,
}

/// Bus volumes; master scales every bus. A change ramps over 256 frames in the mixer.
#[og::resource]
pub struct Audio {
    /// Gain of the master bus, applied to every sound.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub master: f32,
    /// Gain of the music bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub music: f32,
    /// Gain of the sfx bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub sfx: f32,
    /// Gain of the ui bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub ui: f32,
    /// Gain of the voice bus.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub voice: f32,
    /// The most sources that play at once; past it the lowest AudioSource.priority is stopped (SoundEnded reason SOUND_CULLED).
    #[og::default(32)]
    #[og::min(1)]
    #[og::max(256)]
    pub maxVoices: u32,
    /// The gain of an occluded source (AudioSource.occlude).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub occlusionGain: f32,
    /// The low-pass cutoff of an occluded source.
    #[og::default(900)]
    #[og::min(20)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub occlusionCutoff: f32,
    /// The shared reverb's room size (the AudioBusFx.reverb sends feed it).
    #[og::default(0.6)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub reverbRoom: f32,
    /// The shared reverb's damping of high frequencies.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub reverbDamping: f32,
    /// The speed of sound Doppler shifts are computed against (AudioSource.dopplerFactor).
    #[og::default(343.3)]
    #[og::min(1)]
    #[og::max(10000)]
    #[og::unit(mps)]
    #[og::tunable]
    pub speedOfSound: f32,
    /// How voices are resampled: sinc (the default) or linear, the mix before round 4, for a game that relies on its exact output. A sound at the output's rate played at pitch 1 is its own samples either way.
    #[og::default(sinc)]
    pub resampler: AudioResampler,
}

/// A bus's insert effects: a high- and low-pass (12 dB/octave), a compressor, side-chain ducking by another bus, and a send to the shared reverb, whose return joins master. One entity per bus (the first in query order counts); without one a bus passes straight through.
/// Changes reach the mixer through the command stream, so they are deterministic and in the world hash; the PCM is the mixer's.
#[og::aliases(
    "ducking, side-chain, compressor, low-pass, mixer effects, Unity AudioMixer, Godot AudioEffect"
)]
#[og::component]
pub struct AudioBusFx {
    #[og::group("Bus")]
    /// The bus these effects are on.
    #[og::default(music)]
    pub bus: AudioBus,
    #[og::group("Filters and reverb send")]
    /// Low-pass cutoff; 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub lowpass: f32,
    /// High-pass cutoff; 0 is off.
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub highpass: f32,
    /// How much of the bus goes to the reverb.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub reverb: f32,
    #[og::group("Compressor")]
    /// The compressor's threshold; 0 dB is off.
    #[og::min(-60)]
    #[og::max(0)]
    #[og::unit(db)]
    #[og::tunable]
    pub threshold: f32,
    /// The compressor's ratio: dB in over the threshold per dB out.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(30)]
    #[og::tunable]
    pub ratio: f32,
    /// The compressor's attack.
    #[og::default(0.005)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(s)]
    #[og::tunable]
    pub attack: f32,
    /// The compressor's release.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(3)]
    #[og::unit(s)]
    #[og::tunable]
    pub release: f32,
    /// Gain after the compressor.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub makeup: f32,
    #[og::group("Ducking")]
    /// Turns this bus down while duckBus is loud: music under effects or dialogue.
    pub duck: bool,
    /// The bus that ducks this one.
    #[og::default(sfx)]
    pub duckBus: AudioBus,
    /// How far it is turned down.
    #[og::default(9)]
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(db)]
    #[og::tunable]
    pub duckDepth: f32,
    /// How loud the key bus must be.
    #[og::default(-36)]
    #[og::min(-80)]
    #[og::max(0)]
    #[og::unit(db)]
    #[og::tunable]
    pub duckThreshold: f32,
    /// How fast it goes down.
    #[og::default(0.02)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(s)]
    #[og::tunable]
    pub duckAttack: f32,
    /// How fast it comes back.
    #[og::default(0.4)]
    #[og::min(0)]
    #[og::max(5)]
    #[og::unit(s)]
    #[og::tunable]
    pub duckRelease: f32,
    #[og::group("Routing")]
    /// A user bus (5 to 15, an og.AudioBusNode) these effects are on instead of `bus`; 0 uses `bus`.
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
    #[og::group("Equaliser")]
    /// The equaliser's low shelf (RBJ, 12 dB/octave): its gain below eqLowFreq; 0 dB is flat.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub eqLow: f32,
    /// The low shelf's corner frequency.
    #[og::default(200)]
    #[og::min(20)]
    #[og::max(2000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub eqLowFreq: f32,
    /// The equaliser's mid band (a peak, or a notch below 0 dB): its gain at eqMidFreq; 0 dB is flat.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub eqMid: f32,
    /// The mid band's centre frequency.
    #[og::default(1000)]
    #[og::min(40)]
    #[og::max(16000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub eqMidFreq: f32,
    /// The mid band's Q: higher is narrower.
    #[og::default(0.7)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::tunable]
    pub eqMidQ: f32,
    /// The equaliser's high shelf: its gain above eqHighFreq; 0 dB is flat.
    #[og::min(-24)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub eqHigh: f32,
    /// The high shelf's corner frequency.
    #[og::default(5000)]
    #[og::min(1000)]
    #[og::max(20000)]
    #[og::unit(hz)]
    #[og::tunable]
    pub eqHighFreq: f32,
    #[og::group("Delay")]
    /// An echo after the compressor: the delay's time, to the sample; 0 is off.
    #[og::min(0)]
    #[og::max(2)]
    #[og::unit(s)]
    #[og::tunable]
    pub delay: f32,
    /// How much of each echo feeds the next.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(0.95)]
    #[og::tunable]
    pub delayFeedback: f32,
    /// How loud the echoes are, added to the dry bus.
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub delayMix: f32,
    #[og::group("Distortion")]
    /// A tanh waveshaper after the equaliser: its drive, 0 (off) to 1 (heavy: 20x into the curve), scaled so a full-scale input stays at full scale.
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub distortion: f32,
    /// How much of the distorted signal replaces the clean one.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub distortionMix: f32,
}

/// A user bus of the bus graph: bus `index` (5 to 15) sums the sources whose AudioSource.userBus (or AudioEvent.userBus) names it, runs its og.AudioBusFx (the one whose userBus is the index), and plays into its `parent`: a built-in bus or a user bus of a lower index, so the graph has no cycles (any other parent is master). Its volume is multiplied down the chain to master. The first node in query order for an index counts; a removed node's sources play on their `bus`.
/// The graph reaches the mixer as commands in the stream (only what changed each tick), so it is deterministic and in the world hash.
#[og::component]
pub struct AudioBusNode {
    /// The bus's index, 5 to 15.
    #[og::default(5)]
    #[og::min(5)]
    #[og::max(15)]
    pub index: u32,
    /// The bus it plays into: 0 master, 1 music, 2 sfx, 3 ui, 4 voice, or a user bus below `index`.
    #[og::min(0)]
    #[og::max(15)]
    pub parent: u32,
    /// The bus's gain.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(2)]
    #[og::tunable]
    pub volume: f32,
}

/// A mixer snapshot (combat, underwater, paused): per-bus volumes and filters the mix blends towards while `active`, and back when not. Each tick og.audio moves `weight` by tickDuration / fade and sends the blend in the stream; bus gains ramp linearly across each tick.
/// At weight w a bus's gain is multiplied by 1 + w * (volume - 1); its low-pass moves from 20 kHz and its high-pass from 20 Hz to the snapshot's cutoffs, log2-linear in w. Snapshots multiply gains and meet filters (the lowest low-pass and highest high-pass, AudioBusFx's included); they never write og.Audio or og.AudioBusFx.
#[og::component]
pub struct AudioSnapshot {
    /// Blends in while true, out while false.
    pub active: bool,
    /// Seconds a full blend in or out takes; 0 is at once.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    #[og::tunable]
    pub fade: f32,
    /// How far it is blended in, 0 to 1 (written by og.audio each tick).
    #[og::min(0)]
    #[og::max(1)]
    #[og::readonly]
    pub weight: f32,
    /// Per bus, by index (master, music, sfx, ui, voice, then user buses 5 to 15), the gain it multiplies in at full weight; buses past the list's length keep 1: `{ volume: [1, 0.3] }` turns the music down.
    pub volume: List<f32, 16>,
    /// Per bus, a low-pass cutoff in Hz at full weight; 0 or past the list's length is none: `{ lowpass: [0, 0, 600] }` muffles sfx (underwater).
    pub lowpass: List<f32, 16>,
    /// Per bus, a high-pass cutoff in Hz at full weight; 0 or past the list's length is none.
    pub highpass: List<f32, 16>,
}

/// How a AudioEvent chooses its next sound.
pub enum AudioEventOrder {
    /// A weighted random pick each time (AudioEvent.weights), drawn from the engine's seeded stream.
    random,
    /// The sounds in turn, from the first.
    roundRobin,
    /// Random, every sound once before any repeats (and never the last one twice in a row across rounds).
    shuffle,
}

/// A AudioEventOrder field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = AudioEventOrder)]
pub struct AudioEventOrder;

/// An audio event: one of a set of sounds played on each trigger, with pitch and volume jitter, a cooldown and a voice limit (footsteps, impacts, gunshots). Set `trigger` to play it.
/// The og.audioEvents system (before og.audio) picks the sound and the jitter from the engine's own random stream (og.Rng's seed forked with the label og.audio, kept in the world), so the same seed and triggers play the same sounds on every host and replay. Each play spawns a voice entity, an og.AudioSource parented to this one, despawned when it ends; only `played`, `last`, `index`, `bag` and `voices` feed back.
#[og::component]
pub struct AudioEvent {
    #[og::group("Sounds")]
    /// The variations (og.load.sound or og.audio.createSound); 0s are skipped.
    pub sounds: List<Sound, 8>,
    /// Weights of a random pick, by position in `sounds`; past the list's length 1.
    pub weights: List<f32, 8>,
    /// How the next sound is chosen.
    #[og::default(random)]
    pub order: AudioEventOrder,
    #[og::group("Level and pitch")]
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub volume: f32,
    /// Each play's volume varies uniformly by up to this many dB either way.
    #[og::min(0)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub volumeJitter: f32,
    /// Playback rate.
    #[og::default(1)]
    #[og::min(0.0625)]
    #[og::max(16)]
    #[og::tunable]
    pub playbackRate: f32,
    /// Each play's pitch varies uniformly by up to this many semitones either way.
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub pitchJitter: f32,
    #[og::group("Limits")]
    /// A trigger sooner than this after the last play is ignored (and still reset).
    #[og::min(0)]
    #[og::max(60)]
    #[og::unit(s)]
    #[og::tunable]
    pub cooldown: f32,
    /// The most voices of this event at once; 0 is no limit.
    #[og::min(0)]
    #[og::max(64)]
    pub maxVoices: u32,
    /// At maxVoices, the oldest voice is stopped (SOUND_STOPPED) for the new one; false ignores the trigger instead.
    #[og::default(true)]
    pub steal: bool,
    #[og::group("Voices")]
    /// The bus its voices play on.
    #[og::default(sfx)]
    pub bus: AudioBus,
    /// A user bus its voices play into instead (AudioSource.userBus).
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
    /// Its voices are spatial, heard at this entity's world transform.
    pub spatial: bool,
    /// Its spatial voices are occluded by physics colliders between the entity and listener.
    pub occlude: bool,
    /// AudioSource.refDistance of its voices.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub refDistance: f32,
    /// AudioSource.maxDistance of its voices.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// AudioSource.priority of its voices.
    #[og::default(128)]
    #[og::min(0)]
    #[og::max(255)]
    pub priority: u32,
    #[og::group("Trigger")]
    /// Set true to play it this tick; the engine sets it back to false.
    pub trigger: bool,
    #[og::group("State")]
    /// Plays so far (written by og.audioEvents).
    #[og::readonly]
    pub played: u32,
    /// The world time of the last play (written by og.audioEvents).
    #[og::unit(time)]
    #[og::readonly]
    pub last: f64,
    /// The position in `sounds` played last (written by og.audioEvents).
    #[og::readonly]
    pub index: u32,
    /// A shuffle's sounds already played this round, one bit each (written by og.audioEvents).
    #[og::readonly]
    pub bag: u32,
    /// Its voices playing now (written by og.audioEvents).
    #[og::readonly]
    pub voices: u32,
}

/// A scatter of sound grains, as a particle emitter is of sprites: `rate` grains a second while `playing`, and `burst` more thinning out over `burstTime`, each one of `sounds` at a random place in a box about the entity, with its own volume, pitch and start. For debris, rain on a roof, a crowd, a fire's crackle, leaves: many small sounds from a few samples (og.load.soundVariants).
/// og.audio draws every grain from the engine's own random stream (og.Rng's seed forked with the label og.audio, kept in the world), so the same seed scatters the same grains on every host and replay. A grain is a one-shot voice with no entity and no og.SoundStarted; all of a tick's grains start on that tick. `maxVoices` is the scatter's own budget, apart from og.Audio.maxVoices.
#[og::aliases(
    "granular sound, particle sound, sound emitter, debris sound, impact scatter, rubble, crackle, GameSynth particles, Wwise random container, FMOD scatterer instrument"
)]
#[og::component]
pub struct SoundScatter {
    #[og::group("Grains")]
    /// The grains' sounds (og.load.soundVariants, og.load.sound or og.audio.createSound); 0s are skipped.
    pub sounds: List<Sound, 8>,
    /// Emits `rate` grains a second while true.
    pub playing: bool,
    /// Grains a second while `playing`.
    #[og::min(0)]
    #[og::max(240)]
    #[og::tunable]
    pub rate: f32,
    /// Grains to emit beside the rate, most at once and the rest thinning out over `burstTime`: set it on an impact or a collapse, to a count that grows with its force. The engine counts it down to 0.
    #[og::min(0)]
    #[og::max(256)]
    pub burst: u32,
    /// The time a burst's grains are spread over; 0 emits them in one tick.
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub burstTime: f32,
    /// Half the size of the box grains are placed in, about the entity and along its axes.
    #[og::unit(m)]
    pub extent: Vector3,
    #[og::group("Level and pitch")]
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::tunable]
    pub volume: f32,
    /// Each grain's volume varies uniformly by up to this many dB either way.
    #[og::min(0)]
    #[og::max(24)]
    #[og::unit(db)]
    #[og::tunable]
    pub volumeJitter: f32,
    /// Playback rate.
    #[og::default(1)]
    #[og::min(0.0625)]
    #[og::max(16)]
    #[og::tunable]
    pub playbackRate: f32,
    /// Each grain's pitch varies uniformly by up to this many semitones either way.
    #[og::min(0)]
    #[og::max(24)]
    #[og::tunable]
    pub pitchJitter: f32,
    /// Each grain starts up to this share of the way into its sound.
    #[og::min(0)]
    #[og::max(0.9)]
    #[og::tunable]
    pub offsetJitter: f32,
    #[og::group("Voices")]
    /// The bus its grains play on.
    #[og::default(sfx)]
    pub bus: AudioBus,
    /// Its grains are spatial, each heard where it was placed; false plays them centred.
    #[og::default(true)]
    pub spatial: bool,
    /// AudioSource.refDistance of its grains.
    #[og::default(1)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub refDistance: f32,
    /// AudioSource.maxDistance of its grains.
    #[og::default(100)]
    #[og::min(0)]
    #[og::unit(m)]
    #[og::tunable]
    pub maxDistance: f32,
    /// The most grains sounding at once; a grain past it is dropped (counted in `dropped`).
    #[og::default(12)]
    #[og::min(1)]
    #[og::max(32)]
    pub maxVoices: u32,
    #[og::group("State")]
    /// Grains started so far (written by og.audio).
    #[og::readonly]
    pub emitted: u32,
    /// Grains dropped at `maxVoices` so far (written by og.audio).
    #[og::readonly]
    pub dropped: u32,
    /// The share of a grain the rate still owes (written by og.audio).
    #[og::readonly]
    pub owed: f32,
    /// The world times its sounding grains end at (written by og.audio).
    #[og::readonly]
    pub busy: List<f32, 32>,
}

/// PCM a game made itself (og.audio.createSound): a tone, a procedural effect, a recording it synthesised.
#[og::desc]
pub struct SoundDesc {
    /// The samples, -1 to 1 (clamped), interleaved by channel: frames * channels values; at least one frame.
    pub samples: Float32Array,
    /// Samples per second per channel.
    #[og::default(48000)]
    #[og::min(8000)]
    #[og::max(192000)]
    #[og::unit(hz)]
    pub rate: u32,
    /// Interleaved channels, 1 or 2.
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(2)]
    pub channels: u32,
}

/// The shared reverb sounds like this room inside the og.Volume on its entity (none: everywhere). While the og.AudioListener is inside, og.audio eases the reverb's room size, damping and one bus's send towards the zone's, fading with the volume's `fade`.
/// Each tick the listener's weight in every zone (`weight`) is a function of its position, the strongest zone wins (ties to the first in query order), and the eased values reach the mixer as fx commands in the stream. It never writes Audio.reverbRoom, Audio.reverbDamping or AudioBusFx.reverb, the open air's; it sits at its world transform.
#[og::component]
pub struct ReverbZone {
    /// The bus whose reverb send the zone sets.
    #[og::default(sfx)]
    pub bus: AudioBus,
    /// That bus's send to the reverb inside (its AudioBusFx.reverb outside).
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub send: f32,
    /// The reverb's room size inside (Audio.reverbRoom outside).
    #[og::default(0.85)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub room: f32,
    /// The reverb's damping of high frequencies inside (Audio.reverbDamping outside).
    #[og::default(0.3)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::tunable]
    pub damping: f32,
    /// How much of this zone the listener hears, 0 to 1: 1 inside, 0 past the fade (written by og.audio each tick).
    #[og::min(0)]
    #[og::max(1)]
    #[og::readonly]
    pub weight: f32,
    /// A user bus (5 to 15, declared by an og.AudioBusNode) whose reverb send the zone sets instead of `bus`; 0 sets `bus`.
    #[og::min(0)]
    #[og::max(15)]
    pub userBus: u32,
}

/// Presentation-only audio-driven lip sync: maps real-time 3-band speech viseme energy from an entity's `og.AudioSource` (on `AudioBus.voice`) onto blendshape morph targets during render extraction without mutating simulation state.
#[og::component]
pub struct LipSync {
    /// Match jaw, round and wide mouth targets by name on each primitive (GNM, jawOpen/mouthPucker/mouthStretchLeft/Right or viseme_aa/O/E). Replaces numeric indices. Three bands approximate vowels, not phoneme recognition.
    pub named: bool,
    /// Entity carrying the `og.AudioSource` to meter (0 = this entity).
    pub source: Entity,
    /// Morph target index for jaw/open mouth (`4294967295` disables).
    #[og::default(4294967295)]
    pub jawMorph: u32,
    /// Morph target index for rounded/low vowel (`oo`; `4294967295` disables).
    #[og::default(4294967295)]
    pub ooMorph: u32,
    /// Morph target index for wide/high vowel (`ee`; `4294967295` disables).
    #[og::default(4294967295)]
    pub eeMorph: u32,
    /// Gain multiplier applied to viseme weights.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(8)]
    #[og::tunable]
    pub gain: f32,
    /// Temporal smoothing factor (`0` = raw, `0.9` = heavy smoothing).
    #[og::default(0.35)]
    #[og::min(0)]
    #[og::max(0.99)]
    #[og::tunable]
    pub smoothing: f32,
    /// Target mesh index (`-1` broadcasts to all skinned primitives).
    #[og::default(-1)]
    #[og::min(-1)]
    pub mesh: i32,
}

/// A musical clock: tempo, metre and where bar 1 starts. The og.music system (before og.audio) writes the bar and beat and the times of the next beat and bar line every tick, and sends MusicBeat for every beat; an AudioSource whose startAt is nextBar starts on the bar line to the sample, so stems started together stay in step and a stinger lands on the downbeat.
#[og::component]
pub struct Music {
    /// Beats per minute.
    #[og::default(120)]
    #[og::min(20)]
    #[og::max(400)]
    #[og::unit(bpm)]
    #[og::tunable]
    pub bpm: f32,
    /// Beats per bar.
    #[og::default(4)]
    #[og::min(1)]
    #[og::max(16)]
    pub beatsPerBar: u32,
    /// The world time of bar 1's first beat. Can be negative when starting partway through a song.
    #[og::unit(time)]
    pub start: f64,
    /// The bar the next tick starts in, from 1 (0 before start; written by og.music).
    #[og::readonly]
    pub bar: u32,
    /// The beat in that bar, from 1 (written by og.music).
    #[og::readonly]
    pub beat: u32,
    /// The world time of the next beat from the next tick on (written by og.music).
    #[og::unit(time)]
    #[og::readonly]
    pub nextBeat: f64,
    /// The world time of the next bar line from the next tick on (written by og.music).
    #[og::unit(time)]
    #[og::readonly]
    pub nextBar: f64,
}

/// A beat of a Music clock, sent in the tick whose interval holds it (systems read it the tick after).
#[og::event]
pub struct MusicBeat {
    /// The entity with the Music.
    pub entity: Entity,
    /// The bar, from 1.
    pub bar: u32,
    /// The beat in the bar, from 1 (1 is the bar line).
    pub beat: u32,
    /// Its world time.
    #[og::unit(time)]
    pub time: f64,
}

/// A source started (systems read it the tick after). All starts in a tick use ascending entity slot-index order, ignoring generation, including AudioEvent voices, retriggers and replacements; not author call or archetype order. startAt still controls sample timing.
#[og::event]
pub struct SoundStarted {
    /// The entity whose AudioSource started.
    pub entity: Entity,
    /// The sound.
    pub sound: Sound,
    /// The voice id in the command stream.
    pub voice: u32,
}

/// A sound ended, sent in the tick it happens (systems read it the tick after).
#[og::event]
pub struct SoundEnded {
    /// The entity whose AudioSource ended.
    pub entity: Entity,
    /// The sound.
    pub sound: Sound,
    /// The voice id in the command stream.
    pub voice: u32,
    /// Why: SOUND_FINISHED (0), SOUND_STOPPED (1), SOUND_REMOVED (2), SOUND_REPLACED (3), SOUND_CULLED (4) or SOUND_RETRIGGERED (5).
    pub reason: u32,
}

/// Presentation-only one-shot parameters.
#[og::desc]
pub struct AudioFeedbackDesc {
    /// Linear gain.
    #[og::default(1)]
    #[og::min(0)]
    pub volume: f32,
    /// Playback rate, strictly greater than zero.
    #[og::default(1)]
    pub playbackRate: f32,
}

/// Play a presentation-only one-shot on the UI bus in this tick (the next tick when called between ticks). Creates no world entity or event, changes no simulation hash, and is not saved or replayed on restore. Silently unheard when no audio sink is attached. Use AudioSource for gameplay audio.
#[og::returns("Refused for an unloaded sound or invalid volume/playbackRate.")]
pub fn playFeedback(
    /// The world whose presentation audio sink plays it.
    world: World,
    /// A loaded sound.
    sound: Sound,
    /// Volume and playback rate.
    #[og::optional]
    desc: AudioFeedbackDesc,
) -> Result<Void> {
}

/// Make a sound from PCM the game computed: it plays, loops and pitches as a loaded one (AudioSource.sound, AudioEvent.sounds), always resident, stored as 16-bit PCM, and og.load.soundInfo reports it. Between ticks or inside a system alike; the handle is the next one the bank gives, so a game that makes its sounds in the same order on every launch (in GameDesc.start) names the same handles in its saves. Free it with og.audio.destroySound.
#[og::returns(
    "Refused for no samples, a length that is not whole frames, a rate or channel count out of range, or a number that is not finite."
)]
pub fn createSound(
    /// The world that owns the sound.
    world: World,
    /// The samples and their format.
    desc: SoundDesc,
) -> Result<Sound> {
}

/// Oscillator waveform for procedural SFX synthesis.
pub enum SfxWave {
    /// PolyBLEP band-limited pulse/square wave (controlled by duty).
    square,
    /// PolyBLEP band-limited sawtooth wave.
    saw,
    /// Pure sine wave.
    sine,
    /// Triangle wave.
    triangle,
    /// Deterministic white or sample-and-hold noise (SplitMix64).
    noise,
}

/// An authored mono PCM source for a synth layer, instead of its oscillator. Linear interpolation; outside a non-looping recording the source is silent. Envelope, pitch slide, vibrato and filters still apply.
#[og::desc]
pub struct SfxSampleDesc {
    /// Finite mono PCM samples in -1..1; at least one sample.
    pub samples: List<f32>,
    /// Recording sample rate in Hz, 8000..192000.
    pub rate: u32,
    /// Layer frequency that plays the recording at original speed.
    #[og::default(440)]
    #[og::min(1)]
    #[og::unit(hz)]
    pub reference: f32,
    /// Wrap at the recording's end; envelope duration remains explicit.
    pub r#loop: bool,
}

/// One oscillator or PCM sample layer of a procedural sound effect (og.audio.synth, og.audio.createSynthSound).
#[og::desc]
pub struct SfxLayerDesc {
    /// Optional recording instead of wave. FM is oscillator-only; sample layers reject it.
    pub sample: Option<SfxSampleDesc>,
    /// Oscillator waveform.
    #[og::default(square)]
    pub wave: SfxWave,
    /// Start frequency; 0 is 440 for an oscillator or a sample, and white noise for a noise layer. A noise layer at 24000 or over is white too; a lower rate draws a new level that often (a stepped rumble).
    #[og::min(0)]
    #[og::max(48000)]
    #[og::unit(hz)]
    pub freq: f64,
    /// Optional target end frequency overriding slide when > 0 (0: use slide).
    #[og::min(0)]
    #[og::max(48000)]
    #[og::unit(hz)]
    pub freqEnd: f64,
    /// Pitch slide in octaves per second.
    #[og::min(-24)]
    #[og::max(24)]
    pub slide: f64,
    /// Seconds in when the frequency multiplies by arp (0: never).
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub arpAt: f64,
    /// Frequency multiplier applied at arpAt.
    #[og::min(0)]
    #[og::max(16)]
    pub arp: f64,
    /// Vibrato depth in octaves.
    #[og::min(0)]
    #[og::max(4)]
    pub vibDepth: f64,
    /// Vibrato modulation rate.
    #[og::min(0)]
    #[og::max(100)]
    #[og::unit(hz)]
    pub vibRate: f64,
    /// Attack ramp duration.
    #[og::default(0.002)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub attack: f64,
    /// Sustain duration.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub sustain: f64,
    /// Decay duration.
    #[og::default(0.15)]
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub decay: f64,
    /// Envelope sustain level (1 keeps attack-sustain-decay; below 1 enables ADSR decay to sustainLevel).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub sustainLevel: f64,
    /// Release tail duration after sustain.
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub release: f64,
    /// Smoothed initial punch boost over sustain.
    #[og::min(0)]
    #[og::max(2)]
    pub punch: f64,
    /// Square pulse duty cycle.
    #[og::default(0.5)]
    #[og::min(0.02)]
    #[og::max(0.98)]
    #[og::unit(ratio)]
    pub duty: f64,
    /// Low-pass filter cutoff (0: off).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub lowpass: f64,
    /// Low-pass cutoff slide in octaves per second.
    #[og::min(-24)]
    #[og::max(24)]
    pub lpSlide: f64,
    /// Low-pass resonance Q (> 0 uses a Cytomic 2-pole SVF; 0 uses one-pole).
    #[og::min(0)]
    #[og::max(20)]
    pub q: f64,
    /// High-pass filter cutoff (0: off).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub highpass: f64,
    /// FM modulator frequency (0: off).
    #[og::min(0)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub fmFreq: f64,
    /// FM modulation index in radians (0: off).
    #[og::min(0)]
    #[og::max(32)]
    pub fmIndex: f64,
    /// Soft-clip saturation drive (> 0 enables tanh waveshaping).
    #[og::min(0)]
    #[og::max(32)]
    pub drive: f64,
    /// Layer output gain.
    #[og::default(0.5)]
    #[og::min(0)]
    #[og::max(4)]
    pub gain: f64,
    /// Start delay from time 0.
    #[og::min(0)]
    #[og::max(30)]
    #[og::unit(s)]
    pub delay: f64,
}

/// Deterministic sound effect mixed from one or more oscillator or sample layers.
pub struct SfxDesc {
    /// Layers to mix, in order.
    pub layers: List<SfxLayerDesc>,
    /// Deterministic RNG seed for noise and variation.
    #[og::default(1)]
    #[og::optional]
    pub seed: u32,
    /// Global pitch multiplier.
    #[og::default(1)]
    #[og::min(0.1)]
    #[og::max(10)]
    #[og::optional]
    pub pitch: f32,
    /// Global envelope duration multiplier.
    #[og::default(1)]
    #[og::min(0.05)]
    #[og::max(20)]
    #[og::optional]
    pub duration: f32,
    /// Global output volume multiplier.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::optional]
    pub volume: f32,
    /// Randomised per-seed pitch/duration jitter share.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    #[og::optional]
    pub vary: f32,
}

/// Synthesised PCM audio samples (og.audio.synth), returned as a native Float32Array over binary wire.
pub struct SfxSamples {
    /// Mono floating-point PCM samples in [-1, 1].
    pub samples: Float32Array,
    /// Sample rate.
    #[og::unit(hz)]
    pub rate: u32,
    /// Channel count (1 mono).
    pub channels: u32,
}

/// Synthesise a deterministic procedural sound effect into a Float32Array (48 kHz mono PCM), without mutating world state.
#[og::aliases("procedural sound, sfx synthesizer, generate audio, chiptune, sound effect")]
#[og::returns(
    "Refused when no layer is provided, or when a parameter is not finite."
)]
pub fn synth(
    /// The layers and variation settings.
    desc: SfxDesc,
) -> Result<SfxSamples> {
}

/// Synthesise a deterministic procedural sound effect and register it directly into the world's sound bank, answering a playable Sound handle. Free it with og.audio.destroySound.
#[og::returns("Refused when synthesis fails or the engine has no audio bank.")]
pub fn createSynthSound(
    /// The world that owns the sound.
    world: World,
    /// The layers and variation settings.
    desc: SfxDesc,
) -> Result<Sound> {
}

/// How og.audio.cue plays a cue.
#[og::desc]
pub struct CueDesc {
    /// Playback rate multiplier, clamped with the combo's to 0.25..4.
    #[og::default(1)]
    #[og::min(0)]
    pub pitch: f32,
    /// Volume multiplier, clamped to 0..2.
    #[og::default(1)]
    #[og::min(0)]
    pub gain: f32,
    /// A streak's count: above 0 it raises the pitch 6% a step for up to 12 steps (at most double).
    #[og::min(0)]
    pub combo: u32,
}

/// Name the game's sound cues (`hit`, `coin`, `win`): each is synthesised now (og.audio.createSynthSound), in the order given, so it plays at once and its handle is the same on every launch and across restores. Call it in GameDesc.start, before a reset point is captured; a name already defined keeps its sound. The bank is a presentation store (og.ui.scope `og.audio.cues`), never world state.
#[og::aliases("sound bank, sfx bank, sound cues, semantic sfx, preload sounds, warm sounds")]
#[og::host(false)]
pub fn defineCues(
    /// The world.
    world: World,
    /// Each cue's name and synth description.
    cues: Map<SfxDesc>,
) {
}

/// Play a cue og.audio.defineCues named, as og.audio.playFeedback plays (presentation only: no entity, no event, no hash). A cue whose synthesis failed is synthesised again here.
#[og::aliases("play sfx, play sound effect, one shot, ui sound, feedback sound")]
#[og::host(false)]
#[og::returns("Refused for a name og.audio.defineCues never named, a synthesis that fails, or as og.audio.playFeedback refuses.")]
pub fn cue(
    /// The world.
    world: World,
    /// The cue's name.
    name: String,
    /// Pitch, gain and combo.
    #[og::optional]
    desc: CueDesc,
) -> Result<Void> {
}

/// How long after its world time a sample leaves the speaker, as the host reports it: on the web the AudioContext's baseLatency and outputLatency and the worklet ring's buffer, natively the device's latency and the mixer's buffer; 0 headless. Stored on AudioLink (presentation-only, never in ECS or world_hash). Calling inside a simulation tick returns DeterminismViolation.
#[og::returns("Seconds; 0 headless. Refused with DeterminismViolation inside a simulation tick.")]
pub fn outputLatency(
    /// The world.
    world: World,
) -> Result<f64> {
}

/// What a live synth's layer makes, for its filter to shape.
pub enum LiveSynthSource {
    /// A sine: a hum, a drone, a whistle.
    sine,
    /// A triangle: softer than a square, with a few odd overtones.
    triangle,
    /// A band-limited sawtooth: every overtone, a buzz.
    saw,
    /// A band-limited square: the odd overtones, hollow.
    square,
    /// White noise: wind, rain, surf, steam, fire, an exhaust's breath.
    noise,
    /// Sines at whole multiples of `frequency`, each at its level in `harmonics`: an engine's orders, an organ, a rotor.
    harmonics,
    /// Short sines that ring, fall silent and rise in pitch as bubbles in water do, `rate` of them a second: a drip, a brook, a boil.
    bubbles,
}

/// What a live synth's filter passes.
pub enum LiveSynthFilter {
    /// Below the cutoff: a duller sound as it closes.
    lowpass,
    /// A band about the cutoff, narrower as the resonance rises: wind whistling through a gap.
    bandpass,
    /// Above the cutoff: hiss and air.
    highpass,
}

/// How a live synth's LFO moves.
pub enum LiveSynthLfo {
    /// A sine: a steady wobble or tremolo.
    sine,
    /// A smooth wander between random levels, a new one each period: gusts, a flame, an idling engine.
    random,
}

/// One layer of a live synth: a source through a resonant filter, with an LFO on the cutoff and the level. Its source, filter, LFO shape and harmonics are fixed; its numbers are the knobs og.audio.setLiveSynth turns as it plays.
#[og::desc]
pub struct LiveSynthLayer {
    /// What it makes.
    #[og::default(sine)]
    pub source: LiveSynthSource,
    /// What the filter passes.
    #[og::default(lowpass)]
    pub filter: LiveSynthFilter,
    /// How the LFO moves.
    #[og::default(sine)]
    pub lfo: LiveSynthLfo,
    /// A `harmonics` source's levels from the first (`frequency` itself) up, at most 32; a list that is not given is the first alone. For a four-stroke engine, give `frequency` half its turns a second: the 2nd harmonic is then the crankshaft, and a four-cylinder's firing the 4th.
    pub harmonics: List<f32>,
    /// The layer's level beside the others.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    #[og::unit(ratio)]
    pub volume: f32,
    /// The oscillator's pitch, the first harmonic's, or the middle bubble's; AudioSource.playbackRate and its Doppler shift multiply it.
    #[og::default(220)]
    #[og::min(1)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub frequency: f32,
    /// The filter's cutoff (a band-pass's centre).
    #[og::default(20000)]
    #[og::min(20)]
    #[og::max(20000)]
    #[og::unit(hz)]
    pub cutoff: f32,
    /// The filter's resonance, Q: 0.7 is flat, higher rings at the cutoff.
    #[og::default(0.7)]
    #[og::min(0.5)]
    #[og::max(20)]
    pub resonance: f32,
    /// The share of white noise beside the source, before the filter (a `noise` source is all noise).
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub noise: f32,
    /// The LFO's rate: a gust's below 1, a tremolo's about 6, an engine's firing strokes tens to hundreds.
    #[og::min(0)]
    #[og::max(400)]
    #[og::unit(hz)]
    pub lfoRate: f32,
    /// How far the LFO moves the cutoff either way, in octaves.
    #[og::min(0)]
    #[og::max(4)]
    pub lfoCutoff: f32,
    /// How far the LFO lowers the level at its trough: 1 falls silent there.
    #[og::min(0)]
    #[og::max(1)]
    #[og::unit(ratio)]
    pub lfoGain: f32,
    /// `harmonics`: each is divided by its number to this power, so 0 plays `harmonics` as given and a higher tilt is duller. Turn it down as an engine takes load.
    #[og::min(0)]
    #[og::max(4)]
    pub tilt: f32,
    /// `bubbles`: how many a second, on average.
    #[og::default(20)]
    #[og::min(0)]
    #[og::max(500)]
    #[og::unit(hz)]
    pub rate: f32,
    /// `bubbles`: how far a bubble's pitch lies from `frequency` at most, either way, in octaves.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(4)]
    pub spread: f32,
    /// `bubbles`: how much a bubble's pitch rises as it fades.
    #[og::default(0.1)]
    #[og::min(0)]
    #[og::max(1)]
    pub rise: f32,
}

/// A live synth's patch (og.audio.createLiveSynth): its layers, added up.
pub struct LiveSynthDesc {
    /// 1 to 8 layers.
    pub layers: List<LiveSynthLayer>,
    /// The time a turned knob glides to its new value over, so a turn every tick is one smooth sweep.
    #[og::default(0.05)]
    #[og::min(0)]
    #[og::max(5)]
    #[og::unit(s)]
    #[og::optional]
    pub glide: f32,
}

/// The knobs of one layer of a live synth to turn (og.audio.setLiveSynth): each one given moves, the others stay. A value outside a knob's range is held to it.
#[og::desc]
pub struct LiveSynthParams {
    /// Which layer, from 0.
    pub layer: u32,
    /// LiveSynthLayer.volume.
    #[og::unit(ratio)]
    pub volume: Option<f32>,
    /// LiveSynthLayer.frequency.
    #[og::unit(hz)]
    pub frequency: Option<f32>,
    /// LiveSynthLayer.cutoff.
    #[og::unit(hz)]
    pub cutoff: Option<f32>,
    /// LiveSynthLayer.resonance.
    pub resonance: Option<f32>,
    /// LiveSynthLayer.noise.
    #[og::unit(ratio)]
    pub noise: Option<f32>,
    /// LiveSynthLayer.lfoRate.
    #[og::unit(hz)]
    pub lfoRate: Option<f32>,
    /// LiveSynthLayer.lfoCutoff.
    pub lfoCutoff: Option<f32>,
    /// LiveSynthLayer.lfoGain.
    #[og::unit(ratio)]
    pub lfoGain: Option<f32>,
    /// LiveSynthLayer.tilt.
    pub tilt: Option<f32>,
    /// LiveSynthLayer.rate.
    #[og::unit(hz)]
    pub rate: Option<f32>,
    /// LiveSynthLayer.spread.
    pub spread: Option<f32>,
    /// LiveSynthLayer.rise.
    pub rise: Option<f32>,
    /// The time this turn glides over instead of LiveSynthDesc.glide.
    #[og::unit(s)]
    pub glide: Option<f32>,
}

/// Make a sound that is synthesised as it plays, with no samples and no end, from up to 8 layers of oscillators, noise, harmonics and bubbles: wind, running water, an engine, a hum, rain, a fire. Play it with an og.AudioSource (spatial, on a bus, with its volume and playbackRate as any sound), and turn its layers' knobs from the game with og.audio.setLiveSynth: wind speed to a noise's cutoff, a river's flow to its bubbles' rate, engine revs to its harmonics' frequency and load to their tilt. Every source playing it hears the same knobs, each with its own noise and bubbles. Free it with og.audio.destroySound.
/// Where the knobs stand is world state: a save, a load and a rollback bring them back, and the sound goes on from there. Noise, bubbles and random LFOs follow from the world's tick, so the same moment sounds the same again. At most 128 layers sound at once over all sources: past that a source is culled as one past og.Audio.maxVoices is, the lowest priority first (og.SoundEnded says culled; with `virtualize` it is heard again once there is room), and dump_audio lists the layers each voice takes.
#[og::aliases(
    "runtime synth, real-time synthesis, procedural audio, parametric sound, RTPC, wind sound, water sound, river sound, waterfall sound, engine sound, additive synthesis, GameSynth, Wwise SoundSeed, FMOD parameter, Web Audio oscillator"
)]
#[og::returns("Refused when the engine has no audio bank, there are no layers or more than 8, a layer has more than 32 harmonics, or a number is not finite.")]
pub fn createLiveSynth(
    /// The world that owns the sound.
    world: World,
    /// Its layers and where their knobs start.
    desc: LiveSynthDesc,
) -> Result<Sound> {
}

/// Turn the knobs of one layer of a live synth (`layer`, the first if not given): each glides to its new value over the synth's `glide`, in every source playing it, from this tick on. Call it from a system, every tick, with the game's state for a continuous sweep.
/// In a room every peer must turn the same knobs to the same values, as every peer's og.AudioSource must hold the same volume and playbackRate: both are world state, in the world's hash. Take them from state the peers share (a vehicle's revs, og.atmosphere.windAt at a character), never from og.Camera or anything else of one player's; peers that differ raise og.Desync.
#[og::returns("Refused for a sound og.audio.createLiveSynth did not make, a layer it does not have, or a value that is not finite.")]
pub fn setLiveSynth(
    /// The world that owns the sound.
    world: World,
    /// The live synth.
    sound: Sound,
    /// The layer and its knobs to turn.
    params: LiveSynthParams,
) -> Result<Void> {
}

/// Parameters for a live lock-free PCM audio stream (`og.audio.createStream`).
#[og::desc]
pub struct AudioStreamDesc {
    /// Sample rate in Hz.
    #[og::default(48000)]
    #[og::min(8000)]
    #[og::max(192000)]
    #[og::unit(hz)]
    pub rate: u32,
    /// Interleaved channels, 1 (mono) or 2 (stereo).
    #[og::default(1)]
    #[og::min(1)]
    #[og::max(2)]
    pub channels: u32,
    /// How many sample frames may stand ready for the mixer at once: what goes on playing while the game's ticks are held up. More than this may be pushed; the rest waits and follows as these play.
    #[og::default(96000)]
    #[og::min(1024)]
    #[og::max(960000)]
    pub capacityFrames: u32,
}

/// Real-time 3-band speech viseme meter weights sampled from a playing `AudioBus.voice` source (presentation-only).
pub struct AudioViseme {
    /// Broadband RMS energy (0..1).
    pub rms: f32,
    /// Jaw / open-mouth weight (0..1).
    pub jaw: f32,
    /// Low/rounded vowel (`oo`) weight (0..1).
    pub oo: f32,
    /// High/wide vowel (`ee`) weight (0..1).
    pub ee: f32,
    /// Silence complement (`1 - jaw`, 0..1).
    pub silence: f32,
}

/// Mono PCM samples drained from the native microphone capture ring (`og.audio.micRead`).
pub struct MicReadResult {
    /// Captured mono `f32` PCM samples in `-1..1`.
    pub samples: Float32Array,
    /// Input device sample rate in Hz (0 if inactive).
    #[og::unit(hz)]
    pub sampleRate: u32,
    /// Whether simple energy VAD detected voice activity in this chunk.
    pub voiceActive: bool,
}

/// Create a live lock-free PCM audio stream sound handle for streaming TTS or procedural voice audio. Play it on an `og.AudioSource` (typically on `AudioBus.voice`), push chunks with `og.audio.pushStream`, and finish with `og.audio.finishStream`. Free it with og.audio.destroySound.
#[og::returns("Refused if rate/channels are out of range or the engine has no audio bank.")]
pub fn createStream(
    /// The world that owns the stream sound.
    world: World,
    /// Stream sample rate, channels, and ring capacity.
    #[og::optional]
    desc: AudioStreamDesc,
) -> Result<Sound> {
}

/// Free a sound og.audio.createSound, createSynthSound, createLiveSynth or createStream made: its samples or its stream's ring, and its listing (og.load.soundInfo refuses it). Its handle then names nothing and is never given to another sound; a voice already playing it plays to its end. Not in a snapshot: restoring one taken before the free does not bring it back, and an og.AudioSource or og.AudioEvent that names it then plays nothing, until the game makes the sound again and names the new one. Call it between ticks, after despawning or re-pointing what plays it.
#[og::aliases("free sound, dispose audio buffer, unload generated sound, close stream")]
#[og::returns(
    "Refused for a sound og.audio did not make (a loaded one goes with its bundle: og.load.release) or one destroyed, an engine without audio, inside a system, or while a record still names it (the refusal names the record)."
)]
pub fn destroySound(
    /// The world that owns the sound.
    world: World,
    /// The sound.
    sound: Sound,
) -> Result<Void> {
}

/// Push interleaved floating-point PCM samples (`-1..1`) into a live stream created by `og.audio.createStream` without blocking. Every whole frame is taken, however much the stream already holds, so a provider that delivers faster than real time is pushed as it arrives; the stream's length is every frame pushed, the same in a replay and on any machine. A source playing the stream waits while it has played everything pushed so far.
#[og::returns(
    "The samples taken: every whole frame given (a trailing half frame of a stereo stream is not). Refused for a sound that is not an open stream, or one already finished."
)]
pub fn pushStream(
    /// The world that owns the stream sound.
    world: World,
    /// Live stream sound handle.
    sound: Sound,
    /// Interleaved floating-point PCM samples in `-1..1`.
    samples: Float32Array,
) -> Result<u32> {
}

/// Mark a live stream complete: its `og.AudioSource` ends (og.SoundEnded, reason finished) on the tick it has played every frame pushed, however late they came.
#[og::returns("Refused for an unknown stream handle.")]
pub fn finishStream(
    /// The world that owns the stream sound.
    world: World,
    /// Live stream sound handle.
    sound: Sound,
) -> Result<Void> {
}

/// Read the latest real-time 3-band speech viseme weights metered from an entity's playing `AudioBus.voice` source. Presentation-only: calling inside a simulation tick returns `DeterminismViolation`.
#[og::returns("Current viseme weights. Refused with DeterminismViolation inside a simulation tick.")]
pub fn viseme(
    /// The world.
    world: World,
    /// Entity playing an `og.AudioSource` on `AudioBus.voice`.
    entity: Entity,
) -> Result<AudioViseme> {
}

/// Start capturing mono microphone audio into a lock-free ring buffer (native hosts with audio device support only).
#[og::returns("Refused when microphone capture is unavailable on this host or inside a simulation tick.")]
pub fn micStart(
    /// The world.
    world: World,
) -> Result<Void> {
}

/// Stop capturing microphone audio and release the input stream.
pub fn micStop(
    /// The world.
    world: World,
) {
}

/// Drain up to `maxSamples` mono `f32` PCM samples from the microphone capture ring (presentation-only; returns empty if inactive or inside a simulation tick).
pub fn micRead(
    /// The world.
    world: World,
    /// Maximum number of samples to drain.
    maxSamples: u32,
) -> MicReadResult {
}
