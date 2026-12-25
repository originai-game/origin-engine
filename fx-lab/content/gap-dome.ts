import { file, ref } from "@origingame/engine/author";

export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, offset: [0, -1.7, 0], node: { kind: "mesh", shape: { kind: "sphere" }, scale: 2.4, effect: { look: { kind: "emissive" }, doubleSided: true, softDepth: 0, shader: ref("base/meet") } } },
] });
