import { defineResource, defineSystem, og, u32, type SfxLayerDesc, type World } from "@origingame/engine";
import { StudyRequest } from "./state.ts";
import { Testimony, readLine } from "./testimony.ts";

/** What the study's sound did: bars of the score counted, page turns played. */
export const StudySound = defineResource("StudySound", {
  bars: u32(0),
  pageTurns: u32(0),
});

/** Bus volumes the settings screen sets, by their names in og.Audio. */
const BUSES = ["master", "music", "sfx", "voice"] as const;
export type StudyBus = (typeof BUSES)[number];

/**
 * The study's mix: a 72 bpm clock in three under the score (the lamp breathes on each bar),
 * the score ducked under Solen's voice, a testimony snapshot that muffles the score while
 * Solen speaks, and a synthesised page turn played at the desk when evidence is filed.
 */
export function startSound(world: World): void {
  const clock = world.spawn({ name: "score-clock" });
  if (!clock.ok) throw new Error(clock.reason);
  const bpm = 72;
  const beat = 60 / bpm;
  const layers: SfxLayerDesc[] = [];
  // A descending bass under a delayed, unresolved bell response in each bar.
  for (const [bar, [bass, bell]] of ([[110, 329.63], [98, 293.66], [87.31, 261.63], [82.41, 207.65]] as const).entries()) {
    const delay = bar * 3 * beat;
    layers.push({ wave: "triangle", freq: bass, delay, attack: 0.32, sustain: 1.28, decay: 0.9, lowpass: 460, gain: 0.23 });
    layers.push({ wave: "sine", freq: bell, delay: delay + beat, attack: 0.012, decay: 1.55, gain: 0.12 });
    layers.push({ wave: "sine", freq: bell * 2.01, delay: delay + beat, attack: 0.005, decay: 0.42, gain: 0.035 });
  }
  const score = og.audio.createSynthSound(world, { layers, seed: 72 });
  if (!score.ok) throw new Error(score.reason);
  world.insert(clock.value, og.AudioSource, { sound: score.value, bus: "music", loop: true, loopEnd: 12 * beat, volume: 0.45 });
  world.insert(clock.value, og.Music, { bpm, beatsPerBar: 3, start: 0 });

  const fx = world.spawn({ name: "music-bus-fx" });
  if (!fx.ok) throw new Error(fx.reason);
  world.insert(fx.value, og.AudioBusFx, { bus: "music", duck: true, duckBus: "voice", duckDepth: 12, duckThreshold: -40, reverb: 0.25 });

  const snap = world.spawn({ name: "testimony-snapshot" });
  if (!snap.ok) throw new Error(snap.reason);
  world.insert(snap.value, og.AudioSnapshot, { active: false, fade: 0.6, volume: [1, 0.55, 0.8, 1, 1.1], lowpass: [0, 1400] });

  const page = og.audio.createSynthSound(world, { layers: [{ wave: "noise", attack: 0.15, sustain: 0.05, decay: 0.25, lowpass: 900, lpSlide: 2.5, highpass: 250, gain: 0.5 }], seed: 5, pitch: 1.6, duration: 0.35, volume: 0.6 });
  if (!page.ok) throw new Error(page.reason);
  const desk = world.spawn({ name: "page-turn", position: { x: 0, y: 0.95, z: -0.55 } });
  if (!desk.ok) throw new Error(desk.reason);
  world.insert(desk.value, og.AudioSource, { sound: page.value, bus: "sfx", playing: false, spatial: true, volume: 0.8 });
}

/** One bus's volume (0 to 1.5), as the settings screen shows it. */
export function busVolume(world: World, bus: StudyBus): number {
  const a = world.resource(og.Audio);
  return a.ok ? a.value[bus] : 1;
}

/** Moves the mix with the story: beats, the testimony snapshot, page turns and the settings' bus volumes. */
export const StudyMix = defineSystem(
  "StudyMix",
  {
    reads: [og.MusicBeat, og.StoryEvent, og.SoundStarted, StudyRequest],
    writes: [og.AudioSource, og.AudioSnapshot, og.PointLight],
    access: { resources: [Testimony], resourcesWrite: [StudySound, og.Audio] },
  },
  (_q, _time, world) => {
    const s = world.resource(StudySound);
    if (!s.ok) return;
    const lamp = world.find("desk-lamp-light");
    for (const beat of world.events(og.MusicBeat)) {
      if (beat.beat !== 1) continue;
      s.value.bars += 1;
      og.assert.reachable("the score's clock reaches a bar line", { bar: beat.bar });
      if (lamp !== null) og.tween.to(world, { entity: lamp, component: og.PointLight, field: "intensity", from: 9, to: 10.5, duration: 0.4, yoyo: true, repeat: 1, ease: "power1.inOut" });
    }

    const snap = world.find("testimony-snapshot");
    const speaking = readLine(world)?.speakerId === "solen";
    if (snap !== null) world.set(snap, og.AudioSnapshot, { active: speaking });

    const page = world.find("page-turn");
    if (page !== null && world.events(og.StoryEvent).some((e) => e.name === "evidence")) world.set(page, og.AudioSource, { playing: true });
    for (const ev of world.events(og.SoundStarted)) {
      if (ev.entity === page) {
        s.value.pageTurns += 1;
        og.assert.reachable("a page turns as evidence is filed", {});
      }
    }

    const audio = world.resource(og.Audio);
    for (const req of world.events(StudyRequest)) {
      const bus = BUSES.find((b) => req.action === `volume.${b}`);
      if (bus && audio.ok) audio.value[bus] = Math.max(0, Math.min(1.5, Number(req.value)));
    }
  },
);

/** Sound facts for tests. */
export function soundFacts(world: World) {
  const s = world.resource(StudySound);
  const music = world.find("score-clock");
  const m = music === null ? null : world.get(music, og.Music);
  const snapE = world.find("testimony-snapshot");
  const snap = snapE === null ? null : world.get(snapE, og.AudioSnapshot);
  const audio = world.resource(og.Audio);
  return {
    bars: s.ok ? s.value.bars : 0,
    musicBar: m && m.ok ? m.value.bar : 0,
    pageTurns: s.ok ? s.value.pageTurns : 0,
    snapshotActive: snap && snap.ok && snap.value.active ? 1 : 0,
    snapshotWeight: snap && snap.ok ? Math.round(snap.value.weight * 100) / 100 : 0,
    masterVolume: audio.ok ? Math.round(audio.value.master * 100) / 100 : 0,
    musicVolume: audio.ok ? Math.round(audio.value.music * 100) / 100 : 0,
    voiceVolume: audio.ok ? Math.round(audio.value.voice * 100) / 100 : 0,
  };
}
