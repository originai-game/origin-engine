import { file, ref } from "@origingame/engine/author";

// A beam that ends on what it meets and burns it ten times a second.
export default file.vfx({ duration: 1.6, elements: [
  { life: 1.6, offset: [-2, -0.3, 0], node: { kind: "beam", to: [6, 0, 0], width: 0.06, color: [8, 1.2, 0.6, 1], contact: { vfx: ref("base/contact-spark"), every: 0.1 } } },
] });
