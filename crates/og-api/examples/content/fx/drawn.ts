import { file, ref } from "@origingame/engine/author";

// A drawn hit, for a cel or a pixel game. The drawing is a flipbook, so its colours stay
// as they were painted; everything here also plays with og.Vfx.layered in 2D, where
// lights, decals, solids and debris do not: `screen` darkens and flashes instead.
// Its size is the whole frame's: 80 pixels at 16 to the metre stand 5 m.
export default file.vfx({
  duration: 0.65,
  events: [{ time: 0, name: "impact" }],
  elements: [
    // One instant, held: the scene goes dark and grey behind the first drawing.
    { at: "impact", life: 0.07, node: { kind: "hit-stop" } },
    { at: "impact", life: 0.07, node: { kind: "screen", brightness: -0.1, saturation: -0.6 } },
    { at: "impact", node: { kind: "flipbook", asset: ref("base/fx/drawn-burst"), size: 80 / 16 } },
    { at: "impact", node: { kind: "shake", trauma: 0.25 } },
  ],
});
