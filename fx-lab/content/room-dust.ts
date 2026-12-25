import { file } from "@origingame/engine/author";

// Thick dust that hangs where it is put: against a floor and a wall.
export default file.vfx({ duration: 6, elements: [
  { life: 0, node: { kind: "emitter", asset: {
    look: { kind: "medium" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 10 }], rate: 0, maxParticles: 10, shape: { kind: "box", halfExtents: [1.5, 0.05, 0.05] }, speed: [0, 0.02],
    lifetime: [6, 6], size: [1.6, 2.2], color: [0.9, 0.85, 0.8, 0.8], sizeOverLife: [[0, 1], [1, 1]], colorOverLife: [[0, [1, 1, 1, 1]], [1, [1, 1, 1, 1]]],
  } } },
] });
