import { file } from "@origingame/engine/author";

// A blade of force runs over the water and drives it ahead.
export default file.vfx({ duration: 1.6, elements: [
  { at: 0.2, life: 0.6, offset: [4, 0, 0], velocity: [-13, 0, 0], rotate: [0, 0, 0], node: { kind: "water", radius: 0.6, strength: 1, direction: [-1, -0.6, 0], splash: 0.8 } },
] });
