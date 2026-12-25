import { file } from "@origingame/engine/author";

// Targeted: a line round the body and what it holds.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, node: { kind: "body", outline: { width: { kind: "curve", keys: [[0, 0], [0.12, 5], [0.25, 3], [1, 3]] }, color: [1, 0.55, 0.12, 1] } } },
] });
