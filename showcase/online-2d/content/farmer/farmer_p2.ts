import { file } from "@origingame/engine/author";

// Co-op partner farmer (seat 1) on the same 16 px/tile pixel grid and step cadence as seat 0.
export default file.flipbook({
  sources: [{ source: "assets/farmer/farmer_p2_walk.gif", clip: "walk", events: [[1, "step"], [5, "step"]] }],
  key: { color: [255, 0, 255], tolerance: 0.05, holes: true },
  align: "none",
  scale: 1,
  filter: "nearest",
});
