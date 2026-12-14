// The keep's sound: the combat music on its bus, ducked under the blows; the
// braziers' fire and the wind; the stone courtyard's reverb and the deeper
// one under the Ash Gate; a hum synthesised for the gate's glow; footfalls
// from the clips' step markers; and mixer snapshots for the hunt and the
// finisher's slow motion.
import { defineResource, defineSystem, f32, og, u32, type AudioSource, type Entity, type World } from "@origingame/engine";
import { BRAZIERS } from "./courtyard.ts";
import { must } from "./must.ts";

export const Soundstage = defineResource("Soundstage", { steps: u32(0), beats: u32(0), streak: u32(0), huntMix: f32(0) });

/** Play base/sounds/<id> once, as presentation. */
export function sound(world: World, id: string, volume = 0.85): void {
  must(og.audio.playFeedback(world, must(og.load.sound(world, `base/sounds/${id}`)), { volume }));
}

const load = (world: World, id: string) => must(og.load.sound(world, `base/sounds/${id}`));

function source(world: World, name: string, desc: Partial<AudioSource>, at?: { x: number; y: number; z: number }): Entity {
  const e = must(world.spawn({ name, position: at ?? { x: 0, y: 0, z: 0 } }));
  must(world.insert(e, og.AudioSource, { playing: true, loop: true, ...desc }));
  return e;
}

export function startAudio(world: World): void {
  og.audio.defineCues(world, {
    parry: { layers: [{ wave: "triangle", freq: 1760, freqEnd: 1320, attack: 0.001, sustain: 0.02, decay: 0.5, gain: 0.35 }, { wave: "sine", freq: 2637, attack: 0.001, decay: 0.35, gain: 0.2 }] },
    combo: { layers: [{ wave: "noise", attack: 0.0005, sustain: 0.02, decay: 0.12, punch: 0.6, lowpass: 6000, lpSlide: -4, gain: 0.32 }, { wave: "sine", freq: 180, slide: -2, sustain: 0.02, decay: 0.12, punch: 0.5, gain: 0.36 }], pitch: 1.4, volume: 0.5 },
    flask: { layers: [{ freq: 330, slide: 2.2, vibDepth: 0.04, vibRate: 18, arpAt: 0.18, arp: 1.5, sustain: 0.25, decay: 0.25, duty: 0.4, gain: 0.3 }], pitch: 0.7, volume: 0.6 },
  });

  const music = source(world, "music", { sound: load(world, "music-combat"), bus: "music", volume: 0.32, fade: 2 });
  must(world.insert(music, og.Music, { bpm: 96, beatsPerBar: 4 }));
  source(world, "wind", { sound: load(world, "wind-loop"), bus: "sfx", volume: 0.22 });
  for (const [i, [x, z]] of BRAZIERS.entries()) {
    source(world, `brazier-fire-${i}`, { sound: load(world, "fire-loop"), volume: 0.45, spatial: true, refDistance: 1.5, maxDistance: 18, occlude: true, startOffset: i * 0.37 }, { x, y: 1.2, z });
  }
  // The gate's glow hums: a low drone synthesised once.
  const hum = must(og.audio.synth({ layers: [{ wave: "sine", freq: 55, attack: 0.4, sustain: 3.2, decay: 0.4, gain: 0.5, vibDepth: 0.02, vibRate: 0.3 }, { wave: "triangle", freq: 110.5, attack: 0.4, sustain: 3.2, decay: 0.4, gain: 0.18 }] }));
  const humSound = must(og.audio.createSound(world, { samples: hum.samples, rate: hum.rate, channels: 1 }));
  source(world, "ash-gate-hum", { sound: humSound, volume: 0.6, spatial: true, refDistance: 2, maxDistance: 14, loopStart: 0.5, loopEnd: 3.5 }, { x: 0, y: 2, z: -11 });

  // Music ducks under the blows; the blows glue together and ring off the stone.
  const fx = (name: string, desc: object) => must(world.insert(must(world.spawn({ name, bare: true })), og.AudioBusFx, desc));
  fx("bus/music", { bus: "music", duck: true, duckBus: "sfx", duckDepth: 7 });
  fx("bus/sfx", { bus: "sfx", threshold: -14, ratio: 3, reverb: 0.15, eqLow: 2 });

  const zone = (name: string, at: { x: number; y: number; z: number }, size: { x: number; y: number; z: number }, desc: object) => {
    const e = must(world.spawn({ name, position: at }));
    must(world.insert(e, og.Volume, { size, fade: 1.5 }));
    must(world.insert(e, og.ReverbZone, desc));
  };
  zone("reverb/courtyard", { x: 0, y: 2, z: 0 }, { x: 24, y: 6, z: 24 }, { send: 0.35, room: 0.7, damping: 0.45 });
  zone("reverb/gate", { x: 0, y: 2.5, z: -10.6 }, { x: 4, y: 5, z: 2.5 }, { send: 0.6, room: 0.95, damping: 0.2 });

  const snapshot = (name: string, desc: object) => must(world.insert(must(world.spawn({ name, bare: true })), og.AudioSnapshot, desc));
  // Bus order: master, music, sfx, ui, voice.
  snapshot("mix/hunt", { fade: 1.5, volume: [1, 1.5, 1, 1, 1] });
  snapshot("mix/finisher", { fade: 0.3, volume: [1, 0.4, 1, 1, 1], lowpass: [0, 0, 1400] });

  for (const body of ["knight", "revenant-0"]) {
    must(world.insert(world.find(body)!, og.AudioEvent, { sounds: [load(world, "footstep")], volume: body === "knight" ? 0.35 : 0.5, pitchJitter: 2, volumeJitter: 2, spatial: true, maxVoices: 2, playbackRate: body === "knight" ? 1 : 0.8 }));
  }
}

export const Soundscape = defineSystem(
  "Soundscape",
  { reads: [og.AnimationEvent, og.MusicBeat, og.Parried, og.Damaged, og.Time, og.AiAgent], writes: [Soundstage, og.AudioEvent, og.AudioSnapshot], after: ["Cinematography"] },
  (_q, _time, world) => {
    const stage = must(world.resource(Soundstage));
    for (const ev of world.events(og.AnimationEvent)) {
      if (ev.name !== "step" || !ev.dominant || !world.has(ev.entity, og.AudioEvent)) continue;
      must(world.set(ev.entity, og.AudioEvent, { trigger: true }));
      stage.steps += 1;
      og.assert.reachable("a footfall sounds");
    }
    const beats = world.events(og.MusicBeat).length;
    if (beats > 0) og.assert.reachable("the music keeps the beat");
    stage.beats += beats;
    for (const _ of world.events(og.Parried)) must(og.audio.cue(world, "parry"));
    // A streak of the knight's blows rises in pitch; a blow on him ends it.
    for (const d of world.events(og.Damaged)) {
      if (d.target === world.find("knight")) stage.streak = 0;
      else if (d.source === world.find("knight")) must(og.audio.cue(world, "combo", { combo: stage.streak++ }));
    }
    // The hunt's mix swells while the revenant is awake; the finisher's muffles all but the blow.
    const foe = world.find("revenant-0");
    const awake = foe !== null && must(world.get(foe, og.AiAgent)).active;
    const hunt = world.find("mix/hunt")!;
    if (must(world.get(hunt, og.AudioSnapshot)).active !== awake) must(world.set(hunt, og.AudioSnapshot, { active: awake }));
    stage.huntMix = must(world.get(hunt, og.AudioSnapshot)).weight;
    const slow = must(world.resource(og.Time)).scale < 1;
    const fin = world.find("mix/finisher")!;
    if (must(world.get(fin, og.AudioSnapshot)).active !== slow) must(world.set(fin, og.AudioSnapshot, { active: slow }));
  },
);

export function audioFacts(world: World) {
  const stage = must(world.resource(Soundstage));
  const music = must(world.get(world.find("music")!, og.Music));
  return { footsteps: stage.steps, musicBar: music.bar, huntMix: Number(stage.huntMix.toFixed(2)) };
}
