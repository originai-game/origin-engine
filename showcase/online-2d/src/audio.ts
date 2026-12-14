// The farm's sound, made at run time: a slow dusk tune in a major
// pentatonic synthesised as one sound of delayed note layers on the music
// bus (og.audio.createSynthSound, clocked by og.Music), the rain's hiss on
// the effects bus, faded in and out with og.tween as the rain comes and
// goes, and the farm's cues (og.audio.defineCues): a farmer's steps on the
// walk flipbook's `step` events, the hoe and the can as their abilities are
// used, a harvest, a sowing, and the rooster at dawn.
import { og, defineResource, defineSystem, u32, type SfxLayerDesc, type World } from "@origingame/engine";
import { Field } from "./crops.ts";
import { Dawn } from "./daylight.ts";
import { Farmer } from "./farmers.ts";
import { Rainfall } from "./weather.ts";
import { must } from "./state.ts";

/** What was heard: cues played, and whether the rain's hiss is up. */
export const Soundtrack = defineResource("FarmSoundtrack", { cues: u32(), steps: u32(), hiss: u32(), harvested: u32(), sown: u32() });

const BPM = 72;
const BEAT = 60 / BPM;
/** The tune, a note a beat over four bars (0 a rest), in C major pentatonic. */
const TUNE = [262, 330, 392, 0, 440, 392, 330, 0, 294, 330, 262, 0, 196, 220, 262, 0];
const BASS = [131, 110, 147, 98];
/** The rain's hiss at full intensity. */
const HISS = 0.45;

function tune(): SfxLayerDesc[] {
  const notes: SfxLayerDesc[] = [];
  TUNE.forEach((freq, i) => {
    if (freq > 0) notes.push({ wave: "triangle", freq, delay: i * BEAT, attack: 0.02, sustain: BEAT * 0.5, decay: BEAT * 0.6, gain: 0.14, lowpass: 2400 });
  });
  BASS.forEach((freq, bar) => notes.push({ wave: "sine", freq, delay: bar * 4 * BEAT, attack: 0.05, sustain: BEAT * 3, decay: BEAT, gain: 0.22 }));
  return notes;
}

export function startAudio(world: World): void {
  const music = must(og.audio.createSynthSound(world, { layers: tune(), seed: 3 }));
  const band = must(world.spawn({ name: "music", bare: true }));
  must(world.insert(band, og.AudioSource, { sound: music, bus: "music", volume: 0.5, loop: true, loopEnd: 16 * BEAT }));
  // Bar 1 is now: the tune starts over with the farm (world time runs on through a return to the title).
  must(world.insert(band, og.Music, { bpm: BPM, beatsPerBar: 4, start: must(world.resource(og.Time)).elapsed }));
  const rain = must(og.audio.createSynthSound(world, { layers: [{ wave: "noise", freq: 0, attack: 0.2, sustain: 4, decay: 0.2, gain: 0.5, lowpass: 5000, highpass: 400 }], seed: 9 }));
  const hiss = must(world.spawn({ name: "rain-hiss", bare: true }));
  must(world.insert(hiss, og.AudioSource, { sound: rain, bus: "sfx", volume: 0, loop: true }));
  og.audio.defineCues(world, {
    step: { layers: [{ wave: "noise", attack: 0.001, sustain: 0, decay: 0.05, lowpass: 2200, highpass: 300, gain: 0.45 }], volume: 0.3, vary: 0.3 },
    hoe: { layers: [{ wave: "noise", attack: 0.0005, sustain: 0.02, decay: 0.12, punch: 0.6, lowpass: 6000, lpSlide: -4, gain: 0.32 }, { wave: "sine", freq: 180, slide: -2, sustain: 0.02, decay: 0.12, punch: 0.5, gain: 0.36 }], volume: 0.45, pitch: 0.6 },
    pour: { layers: [{ wave: "noise", attack: 0.15, sustain: 0.05, decay: 0.25, lowpass: 900, lpSlide: 2.5, highpass: 250, gain: 0.5 }], volume: 0.4, pitch: 0.8 },
    harvest: { layers: [{ freq: 660, slide: 2.5, sustain: 0.03, decay: 0.09, duty: 0.3, gain: 0.35 }], volume: 0.5 },
    sow: { layers: [{ wave: "triangle", freq: 1800, attack: 0.0005, sustain: 0, decay: 0.025, gain: 0.35 }], volume: 0.4 },
    dawn: { layers: [{ freq: 523.25, sustain: 0.08, decay: 0.05, duty: 0.3, gain: 0.25 }, { freq: 659.25, sustain: 0.08, decay: 0.05, duty: 0.3, delay: 0.12, gain: 0.25 }, { freq: 783.99, sustain: 0.2, decay: 0.3, duty: 0.3, vibDepth: 0.01, vibRate: 6, delay: 0.24, gain: 0.3 }], volume: 0.4, pitch: 0.75 },
  });
}

/** Cues for what happened; the rain's hiss follows the rain. */
export const Sound = defineSystem(
  "Sound",
  { reads: [og.FlipbookEvent, og.AbilityUsed, Dawn], writes: [Soundtrack], access: { resources: [Field, Rainfall], read: [Farmer], write: [og.AudioSource] } },
  (_q, _t, world) => {
    const s = must(world.resource(Soundtrack));
    const cue = (name: string) => {
      must(og.audio.cue(world, name));
      s.cues += 1;
    };
    for (const ev of world.events(og.FlipbookEvent)) {
      if (ev.name !== "step" || !world.has(ev.entity, Farmer)) continue;
      cue("step");
      s.steps += 1;
      og.assert.reachable("a step is heard");
    }
    for (const used of world.events(og.AbilityUsed)) cue(world.find(`hoe-${must(world.get(used.owner, Farmer)).seat}`) === used.ability ? "hoe" : "pour");
    const field = must(world.resource(Field));
    if (field.harvested > s.harvested) cue("harvest");
    if (field.sown > s.sown) cue("sow");
    s.harvested = field.harvested;
    s.sown = field.sown;
    for (const _ of world.events(Dawn)) cue("dawn");
    const raining = must(world.resource(Rainfall)).raining;
    if (raining !== s.hiss) {
      s.hiss = raining;
      must(og.tween.to(world, { entity: world.find("rain-hiss")!, component: og.AudioSource, field: "volume", to: raining ? HISS : 0, duration: 2, ease: "power1.inOut" }));
      og.assert.reachable("the rain is heard");
    }
  },
);

export function audioFacts(world: World) {
  const s = must(world.resource(Soundtrack));
  return { cues: s.cues, heardSteps: s.steps, hiss: s.hiss };
}
