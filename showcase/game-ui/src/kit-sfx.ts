import type { SfxDesc } from "@origingame/engine";

// The kits' sound cues: src/main.ts names them once at start
// (og.audio.defineCues); gameplay plays one with og.audio.cue(world, name,
// { pitch, gain, combo }). Edit a cue's synth or add your own here.
export const KIT_SFX = {
  shoot: { preset: "laser", seed: 11, pitch: 0.72, duration: 0.55, volume: 0.42 },
  laser: { preset: "laser", seed: 23, pitch: 1.25, duration: 0.75, volume: 0.4 },
  slash: { preset: "whoosh", seed: 7, pitch: 1.35, duration: 0.6, volume: 0.42 },
  hit: { preset: "hit", seed: 19, pitch: 1.05, duration: 0.7, volume: 0.45 },
  kill: { preset: "explosion", seed: 31, pitch: 1.15, duration: 0.68, volume: 0.48 },
  jump: { preset: "jump", seed: 5, pitch: 1.05, duration: 0.72, volume: 0.36 },
  land: { preset: "land", seed: 13, pitch: 0.95, duration: 0.65, volume: 0.34 },
  coin: { preset: "coin", seed: 17, pitch: 1.0, duration: 0.8, volume: 0.4 },
  pickup: { preset: "pickup", seed: 29, pitch: 1.05, duration: 0.82, volume: 0.4 },
  hurt: { preset: "hurt", seed: 41, pitch: 0.92, duration: 0.85, volume: 0.48 },
  shield: { preset: "powerup", seed: 47, pitch: 0.85, duration: 0.72, volume: 0.4 },
  dash: { preset: "whoosh", seed: 53, pitch: 1.65, duration: 0.45, volume: 0.38 },
  build: { preset: "door", seed: 59, pitch: 1.35, duration: 0.55, volume: 0.4 },
  upgrade: { preset: "levelup", seed: 61, pitch: 1.1, duration: 0.78, volume: 0.42 },
  sell: { preset: "coin", seed: 67, pitch: 0.82, duration: 0.7, volume: 0.36 },
  card: { preset: "whoosh", seed: 71, pitch: 2.1, duration: 0.28, volume: 0.32 },
  match: { preset: "pickup", seed: 73, pitch: 1.18, duration: 0.65, volume: 0.42 },
  beat: {
    seed: 79,
    volume: 0.4,
    layers: [
      { wave: "sine", freq: 150, freqEnd: 52, attack: 0.001, sustain: 0.015, decay: 0.085, punch: 0.9, gain: 0.85 },
      { wave: "triangle", freq: 920, attack: 0.001, sustain: 0.008, decay: 0.03, gain: 0.22 },
    ],
  },
  accent: {
    seed: 83,
    volume: 0.44,
    layers: [
      { wave: "triangle", freq: 660, arpAt: 0.025, arp: 1.5, attack: 0.002, sustain: 0.03, decay: 0.14, gain: 0.65 },
      { wave: "sine", freq: 220, freqEnd: 88, attack: 0.001, sustain: 0.02, decay: 0.1, punch: 0.6, gain: 0.5 },
    ],
  },
  miss: { preset: "error", seed: 89, pitch: 0.88, duration: 0.65, volume: 0.38 },
  beacon: { preset: "powerup", seed: 97, pitch: 1.18, duration: 1.05, volume: 0.45 },
  ui: { preset: "select", seed: 3, pitch: 1.05, duration: 0.55, volume: 0.32 },
  win: { preset: "levelup", seed: 101, pitch: 1.0, duration: 1.15, volume: 0.48 },
  lose: { preset: "death", seed: 103, pitch: 0.9, duration: 1.05, volume: 0.46 },
  engine: {
    seed: 107,
    volume: 0.28,
    layers: [
      { wave: "saw", freq: 72, freqEnd: 86, attack: 0.012, sustain: 0.09, decay: 0.09, lowpass: 340, q: 1.2, drive: 1.4, gain: 0.55 },
      { wave: "triangle", freq: 144, attack: 0.01, sustain: 0.08, decay: 0.08, lowpass: 480, gain: 0.3 },
    ],
  },
} satisfies Readonly<Record<string, SfxDesc>>;

/** A cue KIT_SFX names. */
export type KitSfx = keyof typeof KIT_SFX;
