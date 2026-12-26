import { file, ref } from "@origingame/engine/author";

// Playing a drawing: its colours stay as they were painted, in 3D and with og.Vfx.layered in 2D.
// `size` is the height of the whole frame: 80 pixels at 16 to the metre stand 5 m.
export default file.vfx({
  duration: 0.6,
  elements: [{ node: { kind: "flipbook", asset: ref("base/fx/drawn-burst"), size: 80 / 16 } }],
});
