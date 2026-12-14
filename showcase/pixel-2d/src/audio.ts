// The cavern's sound, made at run time: a four-bar chiptune loop
// synthesised as one sound of delayed note layers (og.audio.createSynthSound)
// and played on the music bus, its clock an og.Music whose og.MusicBeat
// pulses the lamps' flames on every bar line; and the game's cues
// (og.audio.defineCues), played as the events they belong to arrive.
import { og, CHARACTER_JUMPED, CHARACTER_LANDED, defineResource, defineSystem, u32, type SfxLayerDesc, type World } from "@origingame/engine";
import { Torch } from "./level.ts";
import { Runner } from "./runner.ts";
import { must } from "./state.ts";

/** The beats heard and the bars that pulsed the lamps. */
export const Beat = defineResource("CavernBeat", { beats: u32(), bars: u32() });

const BPM = 96;
const BEAT = 60 / BPM;
/** The melody, a note a beat over four bars (0 a rest), as frequencies in a minor pentatonic. */
const MELODY = [220, 0, 262, 294, 330, 0, 294, 262, 196, 0, 220, 262, 247, 220, 196, 0];
const BASS = [110, 98, 87, 98];

function loop(): SfxLayerDesc[] {
  const notes: SfxLayerDesc[] = [];
  MELODY.forEach((freq, i) => {
    if (freq > 0) notes.push({ wave: "square", duty: 0.25, freq, delay: i * BEAT, attack: 0.005, sustain: BEAT * 0.45, decay: BEAT * 0.4, gain: 0.16, lowpass: 3200 });
  });
  BASS.forEach((freq, bar) => {
    notes.push({ wave: "triangle", freq, delay: bar * 4 * BEAT, attack: 0.01, sustain: BEAT * 3.2, decay: BEAT * 0.7, gain: 0.3 });
  });
  for (let i = 0; i < 16; i++) notes.push({ wave: "noise", freq: 0, delay: i * BEAT + BEAT / 2, attack: 0.001, sustain: 0.01, decay: 0.05, gain: 0.05, highpass: 6000 });
  return notes;
}

export function startAudio(world: World): void {
  const music = must(og.audio.createSynthSound(world, { layers: loop(), seed: 7 }));
  const player = must(world.spawn({ name: "music" }));
  must(world.insert(player, og.AudioSource, { sound: music, bus: "music", volume: 0.55, loop: true, loopEnd: 16 * BEAT }));
  must(world.insert(player, og.Music, { bpm: BPM, beatsPerBar: 4, start: must(world.resource(og.Time)).elapsed }));
  og.audio.defineCues(world, {
    jump: { layers: [{ freq: 280, slide: 3.5, sustain: 0.05, decay: 0.12, duty: 0.35, lowpass: 5000, gain: 0.35 }], volume: 0.5 },
    land: { layers: [{ wave: "sine", freq: 120, slide: -3, sustain: 0.01, decay: 0.12, gain: 0.6 }, { wave: "noise", sustain: 0, decay: 0.06, lowpass: 900, gain: 0.25 }], volume: 0.6 },
    step: { layers: [{ wave: "noise", attack: 0.001, sustain: 0, decay: 0.05, lowpass: 2200, highpass: 300, gain: 0.45 }], volume: 0.35, vary: 0.3 },
    slash: { layers: [{ wave: "noise", attack: 0.15, sustain: 0.05, decay: 0.25, lowpass: 900, lpSlide: 2.5, highpass: 250, gain: 0.5 }], volume: 0.6 },
    hit: { layers: [{ wave: "noise", attack: 0.0005, sustain: 0.02, decay: 0.12, punch: 0.6, lowpass: 6000, lpSlide: -4, gain: 0.32 }, { wave: "sine", freq: 180, slide: -2, sustain: 0.02, decay: 0.12, punch: 0.5, gain: 0.36 }] },
    hurt: { layers: [{ wave: "saw", freq: 440, slide: -2.8, sustain: 0.06, decay: 0.2, punch: 0.3, lowpass: 3500, gain: 0.35 }] },
    ember: { layers: [{ freq: 988, arpAt: 0.06, arp: 1.335, sustain: 0.05, decay: 0.22, punch: 0.4, duty: 0.25, gain: 0.35 }], volume: 0.6 },
    crumble: { layers: [{ wave: "noise", attack: 0.002, sustain: 0.1, decay: 0.9, punch: 0.5, lowpass: 2500, lpSlide: -2, gain: 0.45 }, { wave: "sine", freq: 70, slide: -1, sustain: 0.1, decay: 0.5, gain: 0.4 }], volume: 0.5 },
  });
}

/** Cues for what happened; on each bar line the lamps flare and settle. */
export const Soundtrack = defineSystem(
  "Soundtrack",
  {
    reads: [og.MusicBeat, og.CharacterEvent, og.FlipbookEvent, og.PickedUp, og.Damaged, og.PixelDetached, og.AbilityUsed],
    writes: [Beat],
    access: { read: [Runner, og.Ability, Torch], write: [og.Light2D] },
  },
  (_q, _t, world) => {
    const beat = must(world.resource(Beat));
    for (const b of world.events(og.MusicBeat)) {
      beat.beats += 1;
      if (b.beat !== 1) continue;
      beat.bars += 1;
      for (const lamp of [0, 1, 2, 3, 4]) {
        const torch = world.find(`lamp-${lamp}/torch`);
        if (torch !== null) must(og.tween.fromTo(world, { entity: torch, component: og.Light2D, field: "intensity", from: 2.6, to: 1.85, duration: BEAT * 2, ease: "power2.out" }));
      }
      og.assert.reachable("a bar line pulses the lamps");
    }
    for (const ev of world.events(og.CharacterEvent)) {
      if (ev.kind === CHARACTER_JUMPED) must(og.audio.cue(world, "jump"));
      else if (ev.kind === CHARACTER_LANDED) must(og.audio.cue(world, "land", { gain: Math.min(1.5, -ev.speed / 10) }));
    }
    for (const ev of world.events(og.FlipbookEvent)) if (ev.name === "step" && world.has(ev.entity, Runner)) must(og.audio.cue(world, "step"));
    for (const used of world.events(og.AbilityUsed)) if (world.has(used.owner, Runner)) must(og.audio.cue(world, "slash", { pitch: used.ability === must(world.get(used.owner, Runner)).dash ? 0.7 : 1 }));
    let combo = 0;
    for (const _ of world.events(og.PickedUp)) must(og.audio.cue(world, "ember", { combo: combo++ }));
    for (const d of world.events(og.Damaged)) must(og.audio.cue(world, world.has(d.target, Runner) ? "hurt" : "hit"));
    if (world.events(og.PixelDetached).length > 0) must(og.audio.cue(world, "crumble"));
  },
);

export function audioFacts(world: World) {
  const b = must(world.resource(Beat));
  return { beats: b.beats, bars: b.bars };
}
