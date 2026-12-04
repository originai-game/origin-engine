import { file, ref } from "@origingame/engine/author";

// A puff of dust at the hero's feet on landing.
export default file.vfx({
  duration: 0.6,
  elements: [
    { at: 0, life: 0.6, offset: [0, 0.4, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/smoke-poof"), size: 1.6, color: [0.9, 0.85, 0.75, 1] } },
  ],
});
