import { file } from "@origingame/engine/author";

// The ember gem, turning.
export default file.flipbook({
  sources: [{ source: "assets/ember/spin.png", clip: "spin", fps: 10, mode: "loop" }],
  key: { color: [255, 0, 255], tolerance: 0.12, holes: true },
  align: "centroid",
  filter: "nearest",
  conform: { kind: "size", size: 16 },
});
