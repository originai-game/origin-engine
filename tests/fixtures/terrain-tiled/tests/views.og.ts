// The tiled terrain from its four views, one frame each for review: the
// overview, the oblique over the tile corner, eye level and the ridge.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a tiled terrain draws from overview to eye level", async () => {
  const run = await runPlaytest({
    size: "1280x720",
    commands: [
      "wait:0.9;screenshot:overview.png",
      "wait:1;screenshot:oblique.png",
      "wait:1;screenshot:eye.png",
      "wait:1;screenshot:ridge.png",
      "wait:0.05;quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
});
