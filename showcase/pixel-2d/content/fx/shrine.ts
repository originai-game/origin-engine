import { file, ref } from "@origingame/engine/author";

// The shrine waking (the checkpoint): a pillar of light and a bright flare.
export default file.vfx({
  duration: 1.4,
  elements: [
    { at: 0, life: 0.5, offset: [0, 1.4, 0], node: { kind: "glow", color: [1.7, 1.25, 0.5, 1], size: { kind: "curve", keys: [[0, 1], [0.3, 3.5], [1, 1.4]] } } },
    { at: 0, life: 1.4, offset: [0, 1.35, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/holy-pillar-of-light"), size: 4.5, blend: "additive", color: [1.15, 0.88, 0.52, 1] } },
  ],
});
