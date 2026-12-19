import { file, ref } from "@origingame/engine/author";

// Yrden striking what stands in it: a forked violet bolt from the sigil to
// its target (the effect's beam target), a flash and a crack.
const bolt = (width: number, jitter: number, alpha: number) => ({
  at: 0,
  life: 0.22,
  node: { kind: "beam" as const, color: [2.6 * alpha, 1.3 * alpha, 4.6 * alpha, 1] as const, effect: ref("base/vfx/cinematic-realism/beam"), jitter, segments: 14, to: [0, 1.4, 0] as const, width },
});
export default file.vfx({
  duration: 0.6,
  looping: false,
  events: [{ name: "strike", time: 0 }],
  params: [],
  elements: [
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/zap"), volume: 1, pitch: [0.9, 1.15] } },
    bolt(0.16, 0.32, 1),
    bolt(0.07, 0.6, 0.7),
    bolt(0.05, 0.85, 0.5),
    { at: 0, life: 0.12, node: { kind: "glow", color: [2.2, 1, 4, 0.8], size: { kind: "curve", keys: [[0, 0.2], [0.3, 0.7], [1, 0]] } } },
    { at: 0, life: 0.2, offset: [0, 0.6, 0], node: { kind: "light", color: [0.75, 0.5, 1], distance: 9, intensity: { kind: "curve", keys: [[0, 30], [1, 0]] } } },
    { at: 0, node: { kind: "shake", trauma: 0.12 } },
  ],
});
