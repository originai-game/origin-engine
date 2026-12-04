import { file, ref } from "@origingame/engine/author";

// The shrine waking (the checkpoint): a pillar of light and a bright flare.
export default file.vfx({
  duration: 1.4,
  elements: [
    { at: 0, life: 0.5, offset: [0, 1.5, 0], node: { kind: "glow", color: [2.5, 2, 1, 1], size: { kind: "curve", keys: [[0, 1], [0.3, 4], [1, 1.5]] } } },
    { at: 0, life: 1.4, offset: [0, 2.6, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/holy-pillar-of-light"), size: 6, blend: "additive" } },
  ],
});
