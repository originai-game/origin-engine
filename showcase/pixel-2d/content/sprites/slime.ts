import { file } from "@origingame/engine/author";

// The moss slime: its hop, and its splat when struck down.
export default file.flipbook({
  sources: [
    { source: "assets/slime/hop.png", clip: "hop", fps: 10, mode: "loop" },
    { source: "assets/slime/splat.png", clip: "splat", fps: 14, mode: "once" },
  ],
  key: { color: [255, 0, 255], tolerance: 0.12, holes: true },
  align: "feet",
  filter: "nearest",
  conform: { kind: "size", size: 24 },
});
