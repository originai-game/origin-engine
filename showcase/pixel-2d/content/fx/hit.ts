import { file, ref } from "@origingame/engine/author";

// A sharp contact silhouette over a short amber pulse.
export default file.vfx({
  duration: 0.45,
  elements: [
    { at: 0, life: 0.45, node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/electric-impact-hit"), size: 2.4, blend: "alpha", color: [1, 0.8, 0.46, 0.88] } },
    { at: 0, life: 0.1, node: { kind: "glow", color: [1.5, 0.65, 0.16, 0.55], size: { kind: "curve", keys: [[0, 0.85], [1, 0.1]] } } },
    { at: 0, life: 0.05, node: { kind: "shake", trauma: 0.25 } },
  ],
});
