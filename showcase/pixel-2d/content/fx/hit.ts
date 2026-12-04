import { file, ref } from "@origingame/engine/author";

// A blow landing: an impact burst over a white-hot glow, and a little shake.
export default file.vfx({
  duration: 0.45,
  elements: [
    { at: 0, life: 0.45, node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/electric-impact-hit"), size: 3.2, blend: "additive", color: [1.4, 1.1, 0.7, 1] } },
    { at: 0, life: 0.18, node: { kind: "glow", color: [3, 2.4, 1.4, 1], size: { kind: "curve", keys: [[0, 1.8], [1, 0.4]] } } },
    { at: 0, life: 0.05, node: { kind: "shake", trauma: 0.25 } },
  ],
});
