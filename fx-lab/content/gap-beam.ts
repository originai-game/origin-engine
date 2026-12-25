import { file, ref } from "@origingame/engine/author";

export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, offset: [-0.8, 0.8, 1.6], node: { kind: "beam", to: [1.6, -2.9, -1.2], width: 0.5, effect: { look: { kind: "emissive" }, shader: ref("base/meet") } } },
] });
