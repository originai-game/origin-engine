import { file } from "@origingame/engine/author";

// A dark mark on the floor and over the step in its way.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, offset: [0, -1.3, 0], node: { kind: "trail", width: [0.25, 0.25], lifetime: 1.4, orbit: [1.5, 0.6], ground: 0.6, color: [0.12, 0.1, 0.09, 0.9], look: { kind: "multiply" } } },
] });
