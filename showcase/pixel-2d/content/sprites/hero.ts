import { file } from "@origingame/engine/author";

// The lantern-bearer: six clips cut from one generated sheet (art/prepare.ts),
// keyed off magenta, cropped to one common frame and stood on their feet.
// Its run lands a step on frames 1 and 4, its slash bites on frame 2:
// og.FlipbookEvent "step" and "hit" (src/runner.ts). The cook conforms the frames to 48 texels, the look's largest sprite size.
export default file.flipbook({
  sources: [
    { source: "assets/hero/idle.png", clip: "idle", fps: 8, mode: "loop" },
    { source: "assets/hero/run.png", clip: "run", fps: 12, mode: "loop", events: [[1, "step"], [4, "step"]] },
    { source: "assets/hero/rise.png", clip: "rise", fps: 10, mode: "loop" },
    { source: "assets/hero/fall.png", clip: "fall", fps: 10, mode: "loop" },
    { source: "assets/hero/land.png", clip: "land", fps: 14, mode: "once" },
    { source: "assets/hero/attack.png", clip: "attack", fps: 20, mode: "once", events: [[2, "hit"]] },
  ],
  key: { color: [255, 0, 255], tolerance: 0.12, holes: true },
  align: "feet",
  filter: "nearest",
  conform: { kind: "size", size: 48 },
});
