import { file, ref } from "@origingame/engine/author";

// A slime bursting: a puff of smoke over a fading green glow.
export default file.vfx({
  duration: 0.95,
  elements: [
    { at: 0, life: 0.3, node: { kind: "glow", color: [0.6, 1.6, 0.5, 1], size: { kind: "curve", keys: [[0, 2.4], [1, 0.2]] } } },
    { at: 0, life: 0.95, offset: [0, 0.6, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/smoke-poof"), size: 3, color: [0.85, 1, 0.8, 1] } },
  ],
});
