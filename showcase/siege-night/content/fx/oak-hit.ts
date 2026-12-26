import { file } from "@origingame/engine/author";
// An axe in the gate's oak, whose face looks to +Z: splinters, pale where it is cut.
export default file.vfx({
  duration: 1.2,
  elements: [
    { life: 1.2, rotate: [90, 0, 0], node: { kind: "debris", count: 14, shape: { kind: "box" }, proportions: [0.14, 1, 0.24], size: [0.05, 0.24], speed: [2, 6], spread: 52, radius: 0.12, surface: { color: [0.36, 0.23, 0.12], roughness: 0.9 } } },
  ],
});
