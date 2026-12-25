import { file } from "@origingame/engine/author";

// 40000 lit specks, about 4 pixels across from 10.5 m.
export default file.vfx({ duration: 5, elements: [
  { life: 0, node: { kind: "emitter", asset: {
    look: { kind: "medium" }, duration: 0.05, looping: false, bursts: [{ time: 0, count: 40000 }], rate: 0, maxParticles: 40000, shape: { kind: "box", halfExtents: [6.5, 2.2, 0.75] }, speed: [0, 0.05],
    lifetime: [5, 5], size: [0.03226, 0.03226], color: [0.6, 0.5, 0.4, 0.35],
  } } },
] });
