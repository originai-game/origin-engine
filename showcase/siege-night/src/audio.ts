// The score, and the few sounds the player needs: a parry's ring, a blow
// that lands, the bell struck, the wall breached.
import { defineResource, defineSystem, f32, og, u32, type World } from "@origingame/engine";
import { Horde } from "./horde.ts";
import { must } from "./must.ts";
import { Rampart } from "./walls.ts";
import { Siege, Stage } from "./waves.ts";

export const Soundstage = defineResource("Soundstage", { bell: f32(0), breaches: u32(0), gate: u32(0) });
const TRACKS = ["title", "battle"] as const;

export function startAudio(world: World): void {
  og.audio.defineCues(world, {
    parry: { layers: [{ wave: "triangle", freq: 1760, freqEnd: 1320, attack: 0.001, sustain: 0.02, decay: 0.5, gain: 0.35 }, { wave: "sine", freq: 2637, attack: 0.001, decay: 0.35, gain: 0.2 }] },
    cut: { layers: [{ wave: "noise", attack: 0.0005, sustain: 0.02, decay: 0.12, punch: 0.6, lowpass: 5200, lpSlide: -4, gain: 0.3 }, { wave: "sine", freq: 150, slide: -2, sustain: 0.02, decay: 0.14, punch: 0.5, gain: 0.4 }], pitch: 1, volume: 0.45 },
    bell: { layers: [{ wave: "sine", freq: 196, attack: 0.002, decay: 2.6, gain: 0.5 }, { wave: "sine", freq: 470, attack: 0.002, decay: 1.6, gain: 0.25 }, { wave: "sine", freq: 743, attack: 0.002, decay: 0.8, gain: 0.14 }], volume: 0.7 },
    breach: { layers: [{ wave: "sine", freq: 58, freqEnd: 26, attack: 0.003, sustain: 0.2, decay: 1.8, gain: 0.9 }, { wave: "noise", attack: 0.004, sustain: 0.3, decay: 2.2, lowpass: 700, gain: 0.7 }], volume: 0.9 },
  });
  for (const id of TRACKS) {
    const e = must(world.spawn({ name: `music/${id}` }));
    must(world.insert(e, og.AudioSource, { sound: must(og.load.sound(world, `base/sounds/${id}`)), bus: "music", loop: true, playing: id === "title", volume: 0.5, fade: 1.5 }));
  }
}

export const Soundscape = defineSystem(
  "Soundscape",
  { reads: [Horde, Rampart, Siege, og.Parried], writes: [Soundstage, og.AudioSource], after: ["Waves"] },
  (_q, time, world) => {
    const stage = must(world.resource(Soundstage));
    const siege = must(world.resource(Siege)).stage;
    for (const id of TRACKS) {
      const e = world.find(`music/${id}`)!;
      const on = id === (siege === Stage.Assault ? "battle" : "title");
      if (must(world.get(e, og.AudioSource)).playing !== on) must(world.set(e, og.AudioSource, { playing: on }));
    }
    const horde = must(world.resource(Horde));
    const wall = must(world.resource(Rampart));
    if (horde.struck > 0) must(og.audio.cue(world, "cut"));
    for (const _ of world.events(og.Parried)) must(og.audio.cue(world, "parry"));
    if (wall.breaches > stage.breaches || (wall.gateDown && stage.gate === 0)) must(og.audio.cue(world, "breach"));
    if (stage.bell > horde.bell && time.tick % 45 === 0) must(og.audio.cue(world, "bell"));
    if (time.tick % 45 === 0) stage.bell = horde.bell;
    stage.breaches = wall.breaches;
    stage.gate = wall.gateDown ? 1 : 0;
  },
);
