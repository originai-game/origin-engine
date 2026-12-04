import { file, ref } from "@origingame/engine/author";

// Fireflies over the grass, looping (the meadow and the arena).
export default file.vfx({
  duration: 3,
  looping: true,
  elements: [
    { at: 0, life: 3, node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/fireflies"), size: 6, blend: "additive", color: [1.2, 1.4, 0.7, 1] } },
  ],
});
