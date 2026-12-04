import { file, ref } from "@origingame/engine/author";

// An ember taken: sparkles and a warm flare.
export default file.vfx({
  duration: 0.7,
  elements: [
    { at: 0, life: 0.25, node: { kind: "glow", color: [3, 1.5, 0.4, 1], size: { kind: "curve", keys: [[0, 0.5], [0.3, 2.2], [1, 0]] } } },
    { at: 0, life: 0.7, node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/sparkle-twinkle"), size: 2.4, blend: "additive", color: [1.6, 1.1, 0.6, 1] } },
  ],
});
