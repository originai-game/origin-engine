import { file } from "@origingame/engine/author";

// The water swells before something breaks out of it.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1, node: { kind: "water", strength: { kind: "curve", keys: [[0, 0], [0.7, -1.4], [1, 0]] }, radius: 1.6, splash: 0.2 } },
] });
