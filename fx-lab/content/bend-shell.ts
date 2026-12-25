import { file } from "@origingame/engine/author";

export default file.vfx({ duration: 1.4, elements: [
  { life: 1.3, node: { kind: "mesh", shape: { kind: "sphere" }, scale: 1.8,
    effect: { look: { kind: "distortion", strength: 0.05 }, alpha: { kind: "curve", keys: [[0, 0], [0.2, 1], [0.8, 1], [1, 0]] } } } },
] });
