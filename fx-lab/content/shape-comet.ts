import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.2, elements: [
  { life: 1.1, node: { kind: "mesh", spin: [0, 0, 360], shape: { kind: "ring", ring: { inner: 0.8, length: 300, width: [0, 0.5, 1] } }, scale: 1.3,
    effect: { look: { kind: "emissive" }, doubleSided: true, color: [0.3, 1.2, 3, 1], alpha: { kind: "curve", keys: [[0, 0], [0.2, 1], [0.8, 1], [1, 0]] } } } },
] });
