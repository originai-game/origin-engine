import { file, ref } from "@origingame/engine/author";

// The guardian's fist meeting the ground: a quake of rubble, dust and a
// hard shake.
export default file.vfx({
  duration: 1.1,
  elements: [
    { at: 0, life: 0.08, node: { kind: "shake", trauma: 0.7 } },
    { at: 0, life: 0.25, offset: [0, 0.3, 0], node: { kind: "glow", color: [2, 1.5, 0.7, 1], size: { kind: "curve", keys: [[0, 3.5], [1, 0.5]] } } },
    { at: 0, life: 1.1, offset: [0, 1.2, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/ground-slam-quake"), size: 6 } },
    { at: 0.05, life: 0.9, offset: [0, 0.6, 0], node: { kind: "flipbook", asset: ref("base/vfx/pixel-scenario/smoke-poof"), size: 4, color: [0.8, 0.75, 0.7, 1] } },
  ],
});
