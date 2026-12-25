import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 0.9, elements: [
  { life: 0.8, node: { kind: "mesh", faceCamera: true, shape: { kind: "ring", ring: { inner: 0.55 } }, scale: { kind: "curve", keys: [[0, 0.2], [0.4, 1.1], [1, 1.5]] },
    effect: { look: { kind: "distortion", strength: 0.05 }, doubleSided: true, alpha: { kind: "curve", keys: [[0, 1], [0.5, 0.8], [1, 0]] } } } },
] });
