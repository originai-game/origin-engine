//! The command stream: what the tick tells the mixer, one fixed-size record
//! per command, time-stamped with the tick that produced it.
//!
//! Record (`COMMAND_BYTES` = 56, little-endian, no padding):
//!
//! | offset | type | field | meaning |
//! |---:|---|---|---|
//! | 0 | u8 | `op` | 1 play, 2 stop, 3 params, 4 bus, 5 stop-all, 6 fx, 7 cue, 8 hrtf, 9 synth |
//! | 1 | u8 | `flags` | bit 0 loop, bit 1 spatial |
//! | 2 | u8 | `bus` | 0 master, 1 music, 2 sfx, 3 ui, 4..15 user buses (the bus a voice plays on, or a `bus` or `fx` op sets) |
//! | 3 | u8 | reserved | 0 |
//! | 4 | u32 | `voice` | the voice id (0 for `bus`, `stop-all`; the parameter for `fx`, [`fx`]) |
//! | 8 | u64 | `tick` | the tick whose start the command takes effect at |
//! | 16 | u64 | `sound` | the sound handle (`play`); `synth`: the layer times 256 plus the knob ([`crate::live_synth::knob`]) |
//! | 24 | f32 | `gain` | voice gain, the bus gain for `bus`, the value for `fx`, `synth`; `hrtf`: the direction's x (right) |
//! | 28 | f32 | `pitch` | playback rate; `hrtf`: y (up) |
//! | 32 | f32 | `pan` | -1 left .. 1 right; `hrtf`: z (behind) |
//! | 36 | u32 | `loop_start` | loop start, frames of the sound |
//! | 40 | u32 | `loop_end` | loop end (exclusive), frames; 0 = the sound's end |
//! | 44 | f32 | `lowpass` | the voice's low-pass cutoff in Hz (play, params); 0 open |
//! | 48 | f64 | `position` | `play`: where it starts, frames of the sound (negative: starts that many frames later, sample-accurately); `cue`: the frame of the sound it starts from once that delay is over (`AudioSource.startOffset`); `params`, `stop`: the ramp in seconds (0: the default 256 frames); `bus`: 0 the default ramp, negative a linear ramp across the whole tick (a snapshot's blend) |

/// What a command does.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Op {
    /// Start `voice` playing `sound` at `position` with these parameters.
    Play = 1,
    /// Fade `voice` out and drop it.
    Stop = 2,
    /// Change `voice`'s gain, pitch, pan, bus, flags and loop region.
    Params = 3,
    /// Set bus `bus`'s gain (`position` negative: ramping linearly across
    /// the tick, a mixer snapshot's blend).
    Bus = 4,
    /// Stop every voice (a resync's first command; never in the hashed stream).
    StopAll = 5,
    /// Set one effect parameter of bus `bus`: `voice` is the parameter ([`fx`]), `gain` its value.
    Fx = 6,
    /// `voice`, just played, starts `position` frames into its sound (after
    /// its play's delay), at full gain: `AudioSource.startOffset`. Follows
    /// its `play` in the same tick; only sent for an offset above 0.
    Cue = 7,
    /// `voice`'s direction from the listener, in the listener's frame (a
    /// unit vector: x right in `gain`, y up in `pitch`, z behind in `pan`),
    /// for the HRTF panner (`og.AudioListener.panningModel` hrtf); the zero
    /// vector puts the voice back on the stereo panner. Sent only while the
    /// listener uses the HRTF, after the voice's `play` or `params` in the
    /// same tick, when the direction changed.
    Hrtf = 8,
    /// Turns a knob of the live synth `voice` plays: to `gain`, in a straight
    /// line across the tick. The knob `LFO_PHASE` puts that layer's LFO at
    /// `position`. A voice that has not sounded yet takes both at once.
    Synth = 9,
}

/// The effect parameters an `fx` command sets (its `voice` field).
pub mod fx {
    /// Low-pass insert cutoff, Hz (0: off).
    pub const LOWPASS: u32 = 1;
    /// High-pass insert cutoff, Hz (0: off).
    pub const HIGHPASS: u32 = 2;
    /// Send to the reverb, 0..1.
    pub const REVERB: u32 = 3;
    /// Compressor threshold, dB (0: off).
    pub const THRESHOLD: u32 = 4;
    pub const RATIO: u32 = 5;
    /// Seconds.
    pub const ATTACK: u32 = 6;
    pub const RELEASE: u32 = 7;
    /// dB.
    pub const MAKEUP: u32 = 8;
    /// The ducking key: 1 + the key bus's index (0: no ducking).
    pub const DUCK_KEY: u32 = 9;
    /// dB the bus is turned down by.
    pub const DUCK_DEPTH: u32 = 10;
    /// dB the key must exceed.
    pub const DUCK_THRESHOLD: u32 = 11;
    pub const DUCK_ATTACK: u32 = 12;
    pub const DUCK_RELEASE: u32 = 13;
    /// The reverb's room size, 0..1 (any bus; the reverb is shared).
    pub const ROOM: u32 = 20;
    /// The reverb's damping, 0..1.
    pub const DAMPING: u32 = 21;
    /// The voices' resampler (any bus): 1 the windowed sinc, 0 linear
    /// interpolation (`og.Audio.resampler`).
    pub const RESAMPLER: u32 = 22;
    /// The bus a user bus (4 to 15) plays into: its index.
    pub const PARENT: u32 = 30;
    /// The equaliser: low shelf gain (dB) and corner (Hz), mid band gain
    /// (dB), centre (Hz) and Q, high shelf gain (dB) and corner (Hz).
    pub const EQ_LOW: u32 = 31;
    pub const EQ_LOW_FREQ: u32 = 32;
    pub const EQ_MID: u32 = 33;
    pub const EQ_MID_FREQ: u32 = 34;
    pub const EQ_MID_Q: u32 = 35;
    pub const EQ_HIGH: u32 = 36;
    pub const EQ_HIGH_FREQ: u32 = 37;
    /// The echo: its time (s, 0 off), feedback and mix.
    pub const DELAY: u32 = 38;
    pub const DELAY_FEEDBACK: u32 = 39;
    pub const DELAY_MIX: u32 = 40;
    /// The waveshaper: its drive (0 off .. 1) and mix.
    pub const DISTORTION: u32 = 41;
    pub const DISTORTION_MIX: u32 = 42;
    /// Presentation-only UI modal ducking multiplier (`0..=1`, multiplied in
    /// `Mixer::chain` without clobbering user `Op::Bus` volumes).
    pub const UI_DUCK: u32 = 43;
    /// Parameters a bus's chain keeps (ids below this).
    pub const COUNT: usize = 44;
}

impl Op {
    fn from_u8(v: u8) -> Option<Op> {
        Some(match v {
            1 => Op::Play,
            2 => Op::Stop,
            3 => Op::Params,
            4 => Op::Bus,
            5 => Op::StopAll,
            6 => Op::Fx,
            7 => Op::Cue,
            8 => Op::Hrtf,
            9 => Op::Synth,
            _ => return None,
        })
    }
}

/// `flags` bit: the voice loops.
pub const FLAG_LOOP: u8 = 1;
/// `flags` bit: the voice is spatial (informational; gain and pan are already applied).
pub const FLAG_SPATIAL: u8 = 2;
/// A presentation-only voice, in a separate namespace from world voices.
pub const FLAG_PRESENTATION: u8 = 4;

/// Bytes per encoded command.
pub const COMMAND_BYTES: usize = 56;

/// One command.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Command {
    pub op: Op,
    pub flags: u8,
    pub bus: u8,
    pub voice: u32,
    pub tick: u64,
    pub sound: u64,
    pub gain: f32,
    pub pitch: f32,
    pub pan: f32,
    pub loop_start: u32,
    pub loop_end: u32,
    /// The voice's low-pass cutoff in Hz; 0 is open.
    pub lowpass: f32,
    pub position: f64,
}

impl Command {
    /// A command with every parameter at its neutral value.
    pub fn new(op: Op, tick: u64) -> Command {
        Command {
            op,
            flags: 0,
            bus: 0,
            voice: 0,
            tick,
            sound: 0,
            gain: 1.0,
            pitch: 1.0,
            pan: 0.0,
            loop_start: 0,
            loop_end: 0,
            lowpass: 0.0,
            position: 0.0,
        }
    }

    pub fn looping(&self) -> bool {
        self.flags & FLAG_LOOP != 0
    }

    /// Appends the 56-byte record.
    pub fn encode_into(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&[self.op as u8, self.flags, self.bus, 0]);
        out.extend_from_slice(&self.voice.to_le_bytes());
        out.extend_from_slice(&self.tick.to_le_bytes());
        out.extend_from_slice(&self.sound.to_le_bytes());
        out.extend_from_slice(&self.gain.to_le_bytes());
        out.extend_from_slice(&self.pitch.to_le_bytes());
        out.extend_from_slice(&self.pan.to_le_bytes());
        out.extend_from_slice(&self.loop_start.to_le_bytes());
        out.extend_from_slice(&self.loop_end.to_le_bytes());
        out.extend_from_slice(&self.lowpass.to_le_bytes());
        out.extend_from_slice(&self.position.to_le_bytes());
    }

    /// Reads one record; `None` for a short slice or an unknown op.
    pub fn decode(b: &[u8]) -> Option<Command> {
        if b.len() < COMMAND_BYTES {
            return None;
        }
        let u32_at = |o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        let u64_at = |o: usize| u64::from_le_bytes(b[o..o + 8].try_into().unwrap());
        let f32_at = |o: usize| f32::from_le_bytes(b[o..o + 4].try_into().unwrap());
        Some(Command {
            op: Op::from_u8(b[0])?,
            flags: b[1],
            bus: b[2],
            voice: u32_at(4),
            tick: u64_at(8),
            sound: u64_at(16),
            gain: f32_at(24),
            pitch: f32_at(28),
            pan: f32_at(32),
            loop_start: u32_at(36),
            loop_end: u32_at(40),
            lowpass: f32_at(44),
            position: f64::from_le_bytes(b[48..56].try_into().unwrap()),
        })
    }
}

/// Encodes commands back to back.
pub fn encode(commands: &[Command]) -> Vec<u8> {
    let mut out = Vec::with_capacity(commands.len() * COMMAND_BYTES);
    for c in commands {
        c.encode_into(&mut out);
    }
    out
}

/// Decodes back-to-back records (stops at the first malformed one).
pub fn decode(bytes: &[u8]) -> Vec<Command> {
    bytes
        .as_chunks::<COMMAND_BYTES>()
        .0
        .iter()
        .map_while(|c| Command::decode(c))
        .collect()
}

/// What one tick hands the sink.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TickPacket {
    /// The tick the commands are stamped with.
    pub tick: u64,
    /// The tick's commands, in emission order. In a resync packet: stop-all,
    /// the four bus gains, then a play per live voice at its playhead.
    pub commands: Vec<Command>,
    /// The voice ids alive after this tick, sorted, when the set changed
    /// (voices not in it are dropped: their entity was despawned).
    pub live: Option<Vec<u32>>,
    /// The commands replace the mixer's state (first packet after attach,
    /// after a restore, or after a gap in ticks).
    pub resync: bool,
    /// The ticks do not go on from the last one's (a restore): the tick that
    /// was to come next, up to whose start there is audio. This one's goes
    /// on from there.
    pub after: Option<u64>,
}
