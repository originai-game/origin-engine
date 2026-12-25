import { file } from "@origingame/engine/author";

// Coins spill from a chest.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.6, offset: [0, -1.2, 0], node: { kind: "debris", shape: { kind: "cylinder" }, proportions: [1, 0.1, 1], count: 40, size: [0.09, 0.13], speed: [2.5, 5], spread: 35, radius: 0.1, spin: 1400, bounce: 0.45, surface: { color: [1, 0.72, 0.25], roughness: 0.25, metalness: 1 } } },
] });
