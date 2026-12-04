import { file } from "@origingame/engine/author";

// The glow moth, beating its wings.
export default file.flipbook({
  sources: [{ source: "assets/wisp/fly.png", clip: "fly", fps: 12, mode: "loop" }],
  key: { color: [255, 0, 255], tolerance: 0.12, holes: true },
  align: "centroid",
  filter: "nearest",
  conform: { kind: "size", size: 16 },
});
