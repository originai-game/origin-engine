import { file, ref } from "@origingame/engine/author";

// The hero's sword arc: the pack's crescent slash with a flash of glow at
// its heart. Played layered, in front of the hero.
export default file.vfx({
  duration: 0.4,
  elements: [
    { at: 0, life: 0.4, offset: [0.4, 0.2, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/crescent-sword-slash"), size: 3, blend: "additive", color: [1.2, 1.1, 0.9, 1] } },
    { at: 0.02, life: 0.12, offset: [0.6, 0.1, 0], node: { kind: "glow", color: [2.2, 1.6, 0.8, 1], size: { kind: "curve", keys: [[0, 0.6], [1, 1.6]] } } },
  ],
});
