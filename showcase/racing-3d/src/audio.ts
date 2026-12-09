// The sound. An engine tone made at start (og.audio.createSound from
// samples), looped on the car, its pitch following the speed, or the revs for
// a car with a gearbox. A race adds: the rival's engine, heard from where it
// is (spatial, through an og.AudioListener riding the car); a music loop on a
// musical clock (og.Music) that comes in on the bar after the `go`; the sfx
// bus's insert effects (og.AudioBusFx: a compressor, and the music ducked
// under the engines); and a mix that dims the engines on the results
// (og.AudioSnapshot). The circuit's tunnel echoes (og.ReverbZone, in
// content/scenes/circuit.ts).
import { defineSystem, math, og, type Entity, type World } from "@origingame/engine";
import { Drive } from "./car.ts";
import { must, named } from "./must.ts";
import { RaceFinished, RaceGo, RaceStaged } from "./race.ts";

/** A sine with its first overtones, one second looped: the engine's hum, pitched by og.AudioSource.playbackRate. */
function engineTone(world: World) {
  const rate = 48000;
  const samples = new Float32Array(rate);
  for (let i = 0; i < rate; i++) {
    const t = (i / rate) * Math.PI * 2 * 55;
    samples[i] = 0.3 * math.sin(t) + 0.15 * math.sin(2 * t) + 0.08 * math.sin(3 * t);
  }
  return must(og.audio.createSound(world, { samples, rate, channels: 1 }));
}

/** Two bars at 128 bpm: a bass on the beat and a fifth above it on the off-beat, A minor to F. */
function musicLoop(world: World) {
  const rate = 48000;
  const beat = 60 / 128;
  const samples = new Float32Array(Math.round(rate * beat * 8));
  const roots = [55, 55, 55, 55, 43.65, 43.65, 49, 49];
  for (let i = 0; i < samples.length; i++) {
    const at = i / rate;
    const b = Math.floor(at / beat);
    const inBeat = at - b * beat;
    const root = roots[b] ?? 55;
    const pluck = math.exp(-inBeat * 9);
    const off = inBeat > beat / 2 ? math.exp(-(inBeat - beat / 2) * 14) : 0;
    samples[i] = 0.35 * pluck * math.sin(Math.PI * 2 * root * at) + 0.12 * off * math.sin(Math.PI * 2 * root * 3 * at);
  }
  return must(og.audio.createSound(world, { samples, rate, channels: 1 }));
}

export function startAudio(world: World): void {
  must(world.insert(named(world, "car"), og.AudioSource, { sound: engineTone(world), bus: "sfx", loop: true, volume: 0.4, playbackRate: 0.6 }));
}

/** An engine's pitch: the revs for a car with a gearbox, else the speed. */
function pitch(world: World, car: Entity, kmh: number): number {
  const v = must(world.get(car, og.Vehicle));
  return v.model === "drivetrain" ? 0.5 + 1.5 * (v.rpm / v.maxRpm) : 0.6 + Math.min(1.4, kmh / 60);
}

/** The engines' pitch. */
export const EngineNote = defineSystem("EngineNote", { reads: [Drive, og.Vehicle], writes: [og.AudioSource], after: ["Ground"] }, (_q, _t, world) => {
  const car = named(world, "car");
  must(world.set(car, og.AudioSource, { playbackRate: pitch(world, car, must(world.resource(Drive)).kmh) }));
  const rival = world.find("rival");
  if (rival !== null && world.has(rival, og.AudioSource)) {
    must(world.set(rival, og.AudioSource, { playbackRate: pitch(world, rival, Math.abs(must(world.get(rival, og.Vehicle)).speed) * 3.6) }));
  }
});

/** The race's sound, set up when a race is first staged. */
function raceSound(world: World): void {
  const rival = named(world, "rival");
  must(world.insert(rival, og.AudioSource, { sound: engineTone(world), bus: "sfx", loop: true, volume: 0.5, spatial: true, refDistance: 4, maxDistance: 80 }));
  // The listener rides the car, facing its way (a listener hears down its -Z; the car faces +Z).
  const ears = must(world.spawn({ name: "car/ears", parent: named(world, "car"), quaternion: og.transform.fromHeading(Math.PI) }));
  must(world.insert(ears, og.AudioListener, {}));
  const music = must(world.spawn({ name: "music" }));
  must(world.insert(music, og.Music, { bpm: 128, beatsPerBar: 4 }));
  must(world.insert(music, og.AudioSource, { sound: musicLoop(world), bus: "music", loop: true, volume: 0.5, playing: false }));
  const fx = must(world.spawn({ name: "mix/sfx" }));
  must(world.insert(fx, og.AudioBusFx, { bus: "sfx", threshold: -18, ratio: 3 }));
  const ducked = must(world.spawn({ name: "mix/music" }));
  must(world.insert(ducked, og.AudioBusFx, { bus: "music", duck: true, duckBus: "sfx", duckDepth: 6 }));
  const results = must(world.spawn({ name: "mix/results" }));
  must(world.insert(results, og.AudioSnapshot, { active: false, fade: 1, volume: [1, 0.35, 1], lowpass: [0, 1200, 0] }));
}

export const RaceSound = defineSystem(
  "RaceSound",
  {
    reads: [RaceStaged, RaceGo, RaceFinished],
    writes: [og.AudioSource, og.AudioSnapshot, og.AudioListener, og.AudioBusFx, og.Music],
    access: { write: [og.Transform, og.Parent] },
    after: ["Laps"],
  },
  (_q, _t, world) => {
    for (const _ of world.events(RaceStaged)) {
      if (world.find("car/ears") === null) raceSound(world);
      else {
        must(world.set(named(world, "mix/results"), og.AudioSnapshot, { active: false }));
        must(world.set(named(world, "music"), og.AudioSource, { playing: false }));
      }
    }
    for (const _ of world.events(RaceGo)) {
      const music = named(world, "music");
      must(world.set(music, og.AudioSource, { playing: true, startAt: must(world.get(music, og.Music)).nextBar }));
      og.assert.reachable("the music comes in on the bar");
    }
    for (const _ of world.events(RaceFinished)) {
      must(world.set(named(world, "mix/results"), og.AudioSnapshot, { active: true }));
      og.assert.reachable("the results dim the engines");
    }
  },
);
