// The score, and the few sounds the player needs: the shield taking a blow and
// giving one, fire taking hold, the bell struck by them and by him, the wall breached.
import { defineResource, defineSystem, f32, og, u32, type World } from "@origingame/engine";
import { Captain_ } from "./captain.ts";
import { Horde } from "./horde.ts";
import { must } from "./must.ts";
import { Pitch } from "./pitch.ts";
import { Tolls } from "./tolls.ts";
import { Rampart } from "./walls.ts";
import { Siege, Stage } from "./waves.ts";
import { Warlord } from "./warlord.ts";

export const Soundstage = defineResource("Soundstage", { bell: f32(0), breaches: u32(0), gate: u32(0), lit: u32(0), tolled: u32(0) });
const TRACKS = ["title", "battle", "boss"] as const;

export function startAudio(world: World): void {
  og.audio.defineCues(world, {
    push: { layers: [{ wave: "sine", freq: 92, freqEnd: 44, attack: 0.001, sustain: 0.03, decay: 0.24, punch: 0.6, gain: 0.7 }, { wave: "noise", attack: 0.001, sustain: 0.02, decay: 0.13, lowpass: 1500, gain: 0.35 }], volume: 0.55 },
    kindle: { layers: [{ wave: "noise", attack: 0.12, sustain: 0.18, decay: 0.8, lowpass: 900, lpSlide: 2, gain: 0.6 }], volume: 0.6 },
    toll: { layers: [{ wave: "sine", freq: 98, attack: 0.002, decay: 4.6, gain: 0.7 }, { wave: "sine", freq: 196, attack: 0.002, decay: 3.4, gain: 0.4 }, { wave: "sine", freq: 235, attack: 0.002, decay: 2.8, gain: 0.25 }, { wave: "sine", freq: 372, attack: 0.002, decay: 1.6, gain: 0.16 }], volume: 1 },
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
  { reads: [Horde, Rampart, Siege, Warlord, Pitch, Tolls, Captain_], writes: [Soundstage, og.AudioSource], after: ["Waves", "Bellbreaker"] },
  (_q, time, world) => {
    const stage = must(world.resource(Soundstage));
    const siege = must(world.resource(Siege)).stage;
    const { came, fell } = must(world.get(world.find("warlord")!, Warlord));
    const track = siege !== Stage.Assault || fell > 0 ? "title" : came > 0 ? "boss" : "battle";
    for (const id of TRACKS) {
      const e = world.find(`music/${id}`)!;
      const on = id === track;
      if (must(world.get(e, og.AudioSource)).playing !== on) must(world.set(e, og.AudioSource, { playing: on }));
    }
    const horde = must(world.resource(Horde));
    const wall = must(world.resource(Rampart));
    if (world.find("captain") !== null && must(world.get(world.find("captain")!, Captain_)).pushed === time.tick && horde.struck > 0) must(og.audio.cue(world, "push"));
    const { lit } = must(world.resource(Pitch)), { at } = must(world.resource(Tolls));
    if (lit > stage.lit) must(og.audio.cue(world, "kindle"));
    if (at > stage.tolled) must(og.audio.cue(world, "toll"));
    Object.assign(stage, { lit, tolled: at });
    if (wall.breaches > stage.breaches || (wall.gateDown && stage.gate === 0)) must(og.audio.cue(world, "breach"));
    if (stage.bell > horde.bell && time.tick % 45 === 0) must(og.audio.cue(world, "bell"));
    if (time.tick % 45 === 0) stage.bell = horde.bell;
    stage.breaches = wall.breaches;
    stage.gate = wall.gateDown ? 1 : 0;
  },
);
