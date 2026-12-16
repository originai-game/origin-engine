import { file, ref } from "@origingame/engine/author";

// The guardian broken: a burst of light over its stones.
export default file.vfx({
  duration: 1.8,
  elements: [
    { at: 0, life: 0.1, node: { kind: "shake", trauma: 0.5 } },
    { at: 0, life: 0.6, offset: [0, 1.2, 0], node: { kind: "glow", color: [1.9, 1.4, 0.7, 1], size: { kind: "curve", keys: [[0, 1], [0.25, 5], [1, 0]] } } },
    { at: 0.05, life: 1.6, offset: [0, 0.1, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/holy-pillar-of-light"), size: 7, blend: "additive", color: [1.15, 0.9, 0.55, 1] } },
    { at: 0.2, life: 1.6, offset: [0, 1.0, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/embers-rising"), size: 5, blend: "additive" } },
    { at: 0.3, life: 1.4, offset: [0, 2.0, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/sparkle-twinkle"), size: 4, blend: "additive", color: [1.6, 1.2, 0.6, 1] } },
  ],
});
