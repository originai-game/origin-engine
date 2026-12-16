import { file } from "@origingame/engine/author";

// Village seed merchant on the same 16 px/tile pixel grid as the farmers.
export default file.flipbook({
  sources: [{ source: "assets/farmer/merchant_walk.gif", clip: "walk", events: [[1, "step"], [5, "step"]] }],
  key: { color: [255, 0, 255], tolerance: 0.05, holes: true },
  align: "none",
  scale: 1,
  filter: "nearest",
});
