import { file, ref } from "@origingame/engine/author";

// Aard, the sign of force: a blast from the caster's hand along the effect's
// +Z. The air bends in fronts that race ahead, pale rings ride
// them, and dust, streaks and grit are thrown down the cone.
const forward = { rotate: [90, 0, 0] as const };
export default file.vfx({
  duration: 1.9,
  looping: false,
  events: [{ name: "blast", time: 0.05 }],
  params: [],
  elements: [
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/blast-small"), volume: 1, pitch: [0.62, 0.7] } },
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/whoosh"), volume: 1, pitch: [1.2, 1.3] } },
    { at: 0, node: { kind: "shake", trauma: 0.75 } },
    { at: 0, life: 0, offset: [0, 0, 0.3], ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/aard-shock") } },
    // Three rings ride the blast's fronts, each wider and slower than the last.
    {
      at: 0,
      life: 0.45,
      offset: [0, 0, 0.5],
      velocity: [0, 0, 18],
      acceleration: [0, 0, -18],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [2.6, 3.6, 5.2, 1],
        shape: { kind: "ring", ring: { inner: 0.84, band: 0.5, segments: 64, length: 360, start: 0, height: [0, 0], colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]] } },
        faceCamera: false,
        scale: { kind: "curve", keys: [[0, 0.3], [0.35, 1.2], [1, 1.9]] },
        effect: { alpha: { kind: "curve", keys: [[0, 1], [0.6, 0.55], [1, 0]] }, doubleSided: true },
      },
    },
    {
      at: 0.06,
      life: 0.5,
      offset: [0, 0, 0.5],
      velocity: [0, 0, 15],
      acceleration: [0, 0, -15],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [1.8, 2.6, 4, 1],
        shape: { kind: "ring", ring: { inner: 0.9, band: 0.5, segments: 64, length: 360, start: 0, height: [0, 0], colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]] } },
        faceCamera: false,
        scale: { kind: "curve", keys: [[0, 0.3], [0.35, 1.5], [1, 2.4]] },
        effect: { alpha: { kind: "curve", keys: [[0, 1], [0.6, 0.55], [1, 0]] }, doubleSided: true },
      },
    },
    {
      at: 0.13,
      life: 0.55,
      offset: [0, 0, 0.5],
      velocity: [0, 0, 12],
      acceleration: [0, 0, -12],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [1.1, 1.7, 2.8, 1],
        shape: { kind: "ring", ring: { inner: 0.93, band: 0.5, segments: 64, length: 360, start: 0, height: [0, 0], colors: [[1, 1, 1, 0], [1, 1, 1, 1], [1, 1, 1, 0]] } },
        faceCamera: false,
        scale: { kind: "curve", keys: [[0, 0.3], [0.35, 1.8], [1, 2.9]] },
        effect: { alpha: { kind: "curve", keys: [[0, 1], [0.6, 0.55], [1, 0]] }, doubleSided: true },
      },
    },
    { at: 0, life: 0, offset: [0, -0.95, 0.5], ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/aard-dust") } },
    { at: 0, life: 0, offset: [0, -0.9, 0.6], ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/aard-grit") } },
    { at: 0, life: 0, ...forward, node: { kind: "emitter", seed: 0, asset: ref("base/fx/aard-streaks") } },
    { at: 0, life: 0.2, node: { kind: "glow", color: [2.4, 3.4, 5, 0.95], size: { kind: "curve", keys: [[0, 0.3], [0.25, 1.9], [1, 0]] } } },
    { at: 0, life: 0.3, offset: [0, 0.2, 1], node: { kind: "light", color: [0.6, 0.8, 1], distance: 14, intensity: { kind: "curve", keys: [[0, 60], [1, 0]] } } },
  ],
});
