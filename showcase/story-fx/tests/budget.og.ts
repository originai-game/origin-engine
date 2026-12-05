import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// The frame budget at 1280x720 on the release baseline (an NVIDIA L4): the
// heaviest stretch of the slice, the Rite of Storm's lightning and rain over
// the lit dais, then the Archive's densest 3D volumes. Without a GPU the
// timing is reported unchecked, never passed.
test("the storm rite and the Archive hold the frame budget", async () => {
  const run = await runPlaytest({
    size: "1280x720",
    budget: { frameMs: { p95: 16.7 } },
    commands: [
      "0:shell_show:playing",
      "0:sfx_play:rite_storm",
      "9.0:sfx_play:archive",
      "9.0:sfx_hold",
      "9.0:sfx_volume:0",
      "11.0:sfx_volume:1",
      "13.0:sfx_volume:4",
      "15.0:expect:state:effect_live==1",
      "15.1:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 240_000);
