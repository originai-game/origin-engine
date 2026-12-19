import { file, ref } from "@origingame/engine/author";

// Quen breaking on a blow: the shell bursts outward in a ring of bent air
// and gold shards, and throws back what struck it.
export default file.vfx({
  duration: 1.4,
  looping: false,
  events: [{ name: "burst", time: 0 }],
  params: [],
  elements: [
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/crack"), volume: 1, pitch: [0.8, 0.9] } },
    { at: 0, node: { kind: "sound", asset: ref("base/vfx/cinematic-realism/audio/blast-small"), volume: 0.9, pitch: [1.1, 1.2] } },
    { at: 0, node: { kind: "shake", trauma: 0.5 } },
    { at: 0, life: 0, offset: [0, 1, 0], node: { kind: "emitter", seed: 0, asset: ref("base/fx/quen-shock") } },
    {
      at: 0,
      life: 0.3,
      offset: [0, 1, 0],
      node: {
        kind: "mesh",
        look: { kind: "emissive" },
        color: [3.2, 2.2, 0.6, 1],
        effect: { alpha: { kind: "curve", keys: [[0, 0.8], [1, 0]] }, fresnel: { power: 2, strength: 2.4, invert: false }, doubleSided: true },
        faceCamera: false,
        scale: { kind: "curve", keys: [[0, 2.4], [1, 4.6]] },
        shape: { kind: "sphere" },
      },
    },
    { at: 0, life: 0, offset: [0, 1, 0], node: { kind: "emitter", seed: 0, asset: ref("base/fx/quen-burst") } },
    { at: 0, life: 0.2, offset: [0, 1, 0], node: { kind: "glow", color: [2.6, 1.8, 0.6, 0.6], size: { kind: "curve", keys: [[0, 0.4], [0.3, 1.5], [1, 0]] } } },
    { at: 0, life: 0.35, offset: [0, 1.2, 0], node: { kind: "light", color: [1, 0.75, 0.3], distance: 12, intensity: { kind: "curve", keys: [[0, 40], [1, 0]] } } },
  ],
});
