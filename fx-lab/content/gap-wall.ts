import { file, ref } from "@origingame/engine/author";

export default file.vfx({ duration: 1.6, elements: [
  { life: 1.5, offset: [0, -0.5, 0.6], rotate: [0, 70, 0], node: { kind: "mesh", shape: { kind: "quad" }, scale: 2.6, effect: { look: { kind: "emissive" }, doubleSided: true, softDepth: 0, shader: ref("base/meet") } } },
] });
