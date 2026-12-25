import { file } from "@origingame/engine/author";

// Cloaked: the body goes, and what is behind it bends where it stood.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, node: { kind: "body", whole: true, look: { kind: "distortion", strength: 0.04 },
    effect: {}, dissolve: { amount: { kind: "curve", keys: [[0, 0], [0.3, 1], [0.8, 1], [1, 0]] }, grain: 0.05, edge: [1.5, 4, 6, 1], edgeWidth: 0.06 } } },
] });
