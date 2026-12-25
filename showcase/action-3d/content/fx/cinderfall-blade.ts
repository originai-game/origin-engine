import { file, ref } from "@origingame/engine/author";

// Cinderfall's blade, on the sword (its tip along -Y): the steel heats as he
// gathers, trails fire through the cut and cools. The times are cinderfall.ts's.
const curve = (...keys: [number, number][]) => ({ kind: "curve", keys }) as const;

export default file.vfx({
  duration: 3.4,
  events: [{ name: "strike", time: 1.1 }],
  elements: [
    { at: 0.1, until: ["strike", 2.1], node: { kind: "mesh", shape: { kind: "model", asset: ref("base/models/sword") }, scale: 1.012, effect: {
      look: { kind: "emissive", opacity: 0.5 }, shader: ref("base/fx/molten"), custom: [2, curve([0, 0], [0.3, 0.75], [0.42, 1], [0.6, 0.6], [1, 0])], params: { root: [0], body: [0.5], grain: [9] }, softDepth: 0,
    } } },
    { at: 0.25, life: 0, offset: [0, -0.3, 0], node: { kind: "emitter", asset: {
      look: { kind: "emissive", opacity: 0.2 }, duration: 0.95, looping: false, rate: 90, maxParticles: 60, shape: { kind: "box", halfExtents: [0.05, 0.6, 0.02] },
      speed: [0, 0.2], gravity: [0, 2.4, 0], lifetime: [0.16, 0.36], rotation: [0, 360], size: [0.1, 0.2], sizeOverLife: [[0, 0.6], [0.4, 1.2], [1, 0.3]],
      colorOverLife: [[0, [5, 3, 1.1, 0.8]], [0.5, [2.6, 0.8, 0.12, 0.7]], [1, [0.5, 0.06, 0.01, 0]]], sheet: { columns: 8, rows: 4, frames: 32, blend: false, mode: { kind: "random" } }, texture: ref("base/vfx/cinematic-realism/textures/flames"),
    } } },
  ],
});
