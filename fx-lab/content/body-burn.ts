import { file } from "@origingame/engine/author";

// Burnt away from the inside: holes with glowing edges.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, node: { kind: "body", dissolve: { amount: { kind: "curve", keys: [[0, 0], [0.9, 1], [1, 1]] }, grain: 0.12, edge: [14, 3.6, 0.5, 1], edgeWidth: 0.12 } } },
] });
