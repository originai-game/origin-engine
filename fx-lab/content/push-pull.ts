import { file } from "@origingame/engine/author";

// A singularity: it lifts and draws in what stands around it, then lets go.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.1, node: { kind: "force", strength: { kind: "curve", keys: [[0, 0], [0.3, -20], [1, -20]] }, radius: 4, fade: 1 } },
  { life: 1.1, node: { kind: "force", push: "around", strength: 6, radius: 4 } },
] });
