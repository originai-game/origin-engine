import { file, ref } from "@origingame/engine/author";

// The woken shrine, for as long as it stands: embers rising from its bowl
// over a steady glow.
export default file.vfx({
  duration: 2,
  looping: true,
  elements: [
    { at: 0, life: 2, offset: [0, 1.9, 0], node: { kind: "glow", color: [1.3, 0.8, 0.3, 1], size: { kind: "curve", keys: [[0, 1.3], [0.5, 1.6], [1, 1.3]] } } },
    { at: 0, life: 2, offset: [0, 2.6, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/embers-rising"), size: 3, blend: "additive" } },
  ],
});
