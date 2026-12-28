import { file, ref } from "@origingame/engine/author";

// One frame of the simulation after another, over the particle's whole life: 64 frames × 2 steps / 60.
const card = {
  maxParticles: 1, looping: false, rate: 0, bursts: [{ time: 0, count: 1 }], shape: { kind: "point" }, speed: [0, 0], gravity: [0, 0, 0],
  lifetime: [128 / 60, 128 / 60], size: [5.4, 5.4], align: { kind: "upright", axis: [0, 1, 0] }, softDistance: 0.4,
  sheet: { columns: 8, rows: 8, mode: { kind: "life" }, blend: true },
} as const;

// Playing a simulation (textures/fire-burst): the smoke takes the scene's light, the fire inside it gives its own.
// The fire burns out first (its colorOverLife) and leaves the smoke. A light at its heart falls on what is round it.
export default file.vfx({
  duration: 2.2,
  elements: [
    { offset: [0, 1.5, 0], node: { kind: "emitter", seed: 1, asset: { ...card, texture: ref("base/textures/fire-burst"), look: { kind: "medium" },
      colorOverLife: [[0, [1, 1, 1, 1]], [0.65, [1, 1, 1, 0.9]], [1, [1, 1, 1, 0]]] } } },
    { offset: [0, 1.5, 0], node: { kind: "emitter", seed: 1, asset: { ...card, texture: ref("base/textures/fire-burst#emission"), look: { kind: "emissive", opacity: 0 }, color: [190, 140, 88, 1],
      colorOverLife: [[0, [1, 1, 1, 1]], [0.2, [0.8, 0.6, 0.5, 1]], [0.45, [0.2, 0.09, 0.05, 1]], [0.65, [0, 0, 0, 1]]] } } },
    { life: 1.2, offset: [0, 1.5, 0], node: { kind: "light", color: [1, 0.55, 0.22], distance: 14, intensity: { kind: "curve", keys: [[0, 0], [0.06, 6], [0.4, 3], [1, 0]] } } },
  ],
});
