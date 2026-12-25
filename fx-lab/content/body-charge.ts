import { file } from "@origingame/engine/author";

// Charged: the rim lights up and flares.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, node: { kind: "body", lift: 0.004, color: [6, 2.6, 0.7, 1],
    effect: { fresnel: { power: 3 }, intensity: { kind: "curve", keys: [[0, 0], [0.6, 0.7], [0.72, 2.4], [1, 0]] } } } },
] });
