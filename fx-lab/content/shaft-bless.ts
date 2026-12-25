import { file } from "@origingame/engine/author";

// A column of light on the floor, and the light it gives.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.6, offset: [0, -1.7, 0], node: { kind: "shaft", radius: [0.7, 0.9], height: 5, color: [2.2, 1.7, 0.8, 1], brightness: { kind: "curve", keys: [[0, 0], [0.15, 1], [0.7, 0.8], [1, 0]] } } },
  { life: 1.6, offset: [0, -1.2, 0], node: { kind: "light", color: [1, 0.8, 0.4], intensity: { kind: "curve", keys: [[0, 0], [0.15, 12], [0.7, 9], [1, 0]] }, distance: 5 } },
] });
