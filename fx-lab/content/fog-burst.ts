import { file } from "@origingame/engine/author";

// A cloud that swells, lit from inside, and thins out.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.6, offset: [0, -0.9, 0], node: { kind: "fog", color: [0.55, 0.9, 0.6], density: { kind: "curve", keys: [[0, 0], [0.15, 1.2], [1, 0]] }, radius: { kind: "curve", keys: [[0, 0.3], [0.4, 1.1], [1, 1.4]] }, fade: 0.6 } },
  { life: 1.6, offset: [0, -0.7, 0], node: { kind: "light", color: [0.4, 1, 0.5], intensity: { kind: "curve", keys: [[0, 0], [0.15, 30], [1, 0]] }, distance: 5 } },
] });
