//! Where the knobs of the live synths stand ([`crate::live_synth`]): world
//! state, so a save, a load and a rollback bring the sound back as it was
//! without the game turning anything again.
//!
//! A synth is here from its first turn or its first voice until its sound is
//! destroyed. Each tick glides its knobs, and tells the voices that play it
//! the ones that moved ([`Op::Synth`]).

use crate::command::{Command, Op};
use crate::live_synth::{LiveSynth, MAX_LAYERS, clamped, knob};
use crate::sound::SoundBank;
use og_core::bytes::{ByteReader, ByteWriter};
use og_core::{IdMap, Result};
use og_ecs::StateBlock;
use std::any::Any;
use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};

/// The state block's name.
pub(super) const BLOCK: &str = "og.audio.synths";

/// One knob: where it stands, where it is going, and in how many ticks it
/// is there.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Knob {
    now: f32,
    to: f32,
    left: u32,
}

#[derive(Clone, Debug, PartialEq)]
struct Layer {
    knobs: [Knob; knob::COUNT],
    /// The LFO's phase at the end of this tick, whole periods.
    phase: f64,
    /// And at its start: made again each tick, never saved.
    began: f64,
}

impl Layer {
    /// Moves the knobs one tick on, and the LFO with them.
    fn step(&mut self, seconds: f64, mut moved: impl FnMut(usize, f32)) {
        let was = self.knobs[knob::LFO_RATE].now;
        for (i, k) in self.knobs.iter_mut().enumerate() {
            if k.left == 0 {
                continue;
            }
            k.now = if k.left == 1 {
                k.to
            } else {
                k.now + (k.to - k.now) / k.left as f32
            };
            k.left -= 1;
            moved(i, k.now);
        }
        let mean = 0.5 * (f64::from(was) + f64::from(self.knobs[knob::LFO_RATE].now));
        self.began = self.phase;
        self.phase += mean * seconds;
    }
}

fn layers(patch: &LiveSynth) -> Vec<Layer> {
    (patch.layers.iter())
        .map(|l| Layer {
            knobs: l.knobs.map(|v| Knob {
                now: v,
                to: v,
                left: 0,
            }),
            phase: 0.0,
            began: 0.0,
        })
        .collect()
}

/// Every live synth in use, by its sound's handle.
type State = BTreeMap<u64, Vec<Layer>>;

/// Makes `synth` one of `patch`: a save may hold a sound of the same handle
/// that was made with another number of layers, whose knobs are not these.
fn fit(synth: &mut Vec<Layer>, patch: &LiveSynth) {
    if synth.len() != patch.layers.len() {
        *synth = layers(patch);
    }
}

/// [`State`], shared by the system, the world's block and the calls that turn
/// knobs.
#[derive(Clone, Default)]
pub(super) struct Synths(Arc<Mutex<State>>);

fn command(tick: u64, voice: u32, layer: usize, knob: usize) -> Command {
    let mut c = Command::new(Op::Synth, tick);
    c.voice = voice;
    c.sound = (layer << 8 | knob) as u64;
    c
}

impl Synths {
    fn lock(&self) -> MutexGuard<'_, State> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Sends knob `knob` of layer `layer` of `sound`, whose patch is
    /// `patch`, to `value` over `ticks`. One already on its way there keeps
    /// its time.
    pub(super) fn turn(
        &self,
        (sound, patch): (u64, &LiveSynth),
        (layer, knob, value): (usize, usize, f32),
        ticks: u32,
    ) {
        let mut state = self.lock();
        let synth = state.entry(sound).or_default();
        fit(synth, patch);
        let k = &mut synth[layer].knobs[knob];
        let to = clamped(knob, value);
        if k.to != to {
            k.to = to;
            k.left = ticks.max(1);
        }
    }

    /// Moves every synth one tick on. What moved, by sound: (layer, knob,
    /// value at the tick's end).
    pub(super) fn step(
        &self,
        bank: &SoundBank,
        tick_rate: u32,
    ) -> IdMap<u64, Vec<(usize, usize, f32)>> {
        let mut state = self.lock();
        state.retain(|&sound, synth| {
            let data = bank.get(sound);
            let patch = data.as_ref().and_then(|s| s.live_synth());
            patch.is_some_and(|patch| {
                fit(synth, patch);
                true
            })
        });
        let mut out = IdMap::new();
        for (&sound, synth) in state.iter_mut() {
            let mut moved = Vec::new();
            for (n, layer) in synth.iter_mut().enumerate() {
                layer.step(1.0 / f64::from(tick_rate), |i, v| moved.push((n, i, v)));
            }
            if !moved.is_empty() {
                out.insert(sound, moved);
            }
        }
        out
    }

    /// `sound` starts to play this tick, after [`Self::step`]: a live synth
    /// no one used before is in use from now on.
    pub(super) fn begin(&self, bank: &SoundBank, sound: u64, tick_rate: u32) {
        let mut state = self.lock();
        if state.contains_key(&sound) {
            return;
        }
        if let Some(patch) = bank.get(sound).as_ref().and_then(|s| s.live_synth()) {
            let mut synth = layers(patch);
            for layer in &mut synth {
                layer.step(1.0 / f64::from(tick_rate), |_, _| {});
            }
            state.insert(sound, synth);
        }
    }

    /// What `voice` must be told after its play to sound as `sound` stands:
    /// each knob away from its patch, and each LFO under way.
    pub(super) fn set_up(
        &self,
        bank: &SoundBank,
        (tick, voice, sound): (u64, u32, u64),
        out: &mut Vec<Command>,
    ) {
        let state = self.lock();
        let Some(synth) = state.get(&sound) else {
            return;
        };
        let Some(data) = bank.get(sound) else {
            return;
        };
        let Some(patch) = data.live_synth() else {
            return;
        };
        for (n, (layer, start)) in synth.iter().zip(&patch.layers).enumerate() {
            for (i, (k, v)) in layer.knobs.iter().zip(start.knobs).enumerate() {
                if k.now != v {
                    out.push(turned(tick, voice, n, i, k.now));
                }
            }
            if layer.began != 0.0 {
                let mut c = command(tick, voice, n, knob::LFO_PHASE);
                c.position = layer.began;
                out.push(c);
            }
        }
    }
}

/// The command that turns a voice's knob.
pub(super) fn turned(tick: u64, voice: u32, layer: usize, knob: usize, value: f32) -> Command {
    let mut c = command(tick, voice, layer, knob);
    c.gain = value;
    c
}

impl StateBlock for Synths {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> Result<()> {
        let mut bytes = Vec::new();
        let mut w = ByteWriter::new(&mut bytes);
        let state = self.lock();
        w.length(state.len());
        for (&sound, synth) in state.iter() {
            w.u64(sound);
            w.length(synth.len());
            for layer in synth {
                w.f64(layer.phase);
                for k in &layer.knobs {
                    w.f32(k.now);
                    w.f32(k.to);
                    w.u32(k.left);
                }
            }
        }
        writer
            .write_all(&bytes)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        Ok(Box::new(read(bytes)?))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        *self.lock() = decoded
            .map(|d| *d.downcast::<State>().expect("decoded by Synths::decode"))
            .unwrap_or_default();
    }

    /// A knob is no place in the world.
    fn shift(&mut self, _shift: &og_ecs::Shift) {}

    fn form(&self, bytes: &[u8]) -> Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Records};
        let mut out = Records::default();
        for (i, (sound, synth)) in read(bytes)?.into_iter().enumerate() {
            out.global
                .push((format!("synth {i} sound"), Field::Handle(sound)));
            for (n, layer) in synth.iter().enumerate() {
                let at = format!("synth {i} layer {n}");
                let knobs: Vec<_> = layer.knobs.iter().map(|k| (k.now, k.to, k.left)).collect();
                out.global.push((format!("{at} knobs"), Field::of(&knobs)));
                out.global
                    .push((format!("{at} lfo"), Field::of(&layer.phase)));
            }
        }
        Ok(BlockForm::Entities(out))
    }
}

fn read(bytes: &[u8]) -> Result<State> {
    let mut r = ByteReader::new(bytes, "live synths");
    let mut state = State::new();
    for _ in 0..r.count(12)? {
        let sound = r.u64()?;
        let mut synth = Vec::new();
        for _ in 0..r.count(8)? {
            let phase = r.f64()?;
            let mut knobs = [Knob {
                now: 0.0,
                to: 0.0,
                left: 0,
            }; knob::COUNT];
            for k in &mut knobs {
                *k = Knob {
                    now: r.f32()?,
                    to: r.f32()?,
                    left: r.u32()?,
                };
                if !(k.now.is_finite() && k.to.is_finite()) {
                    return Err(r.error("a knob that is not finite"));
                }
            }
            if !phase.is_finite() {
                return Err(r.error("an LFO phase that is not finite"));
            }
            synth.push(Layer {
                knobs,
                phase,
                began: phase,
            });
        }
        if synth.is_empty() || synth.len() > MAX_LAYERS {
            return Err(r.error("a live synth with no layer or too many"));
        }
        state.insert(sound, synth);
    }
    r.finish()?;
    Ok(state)
}
