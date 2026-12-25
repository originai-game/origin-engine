import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 0.8, elements: [
  { life: 0.45, node: { kind: "mesh", shape: { kind: "ring", ring: { inner: 0.45, band: 1, start: -20, length: 220, width: [0, 1, 0], colors: [[4, 3, 2, 1], [4, 3, 2, 1], [0.6, 0.1, 0.02, 0]] } }, scale: 1.4,
    effect: { look: { kind: "emissive" }, doubleSided: true, alpha: { kind: "curve", keys: [[0, 0], [0.1, 1], [0.5, 0.8], [1, 0]] } } } },
] });
