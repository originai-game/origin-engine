// The farmer walks down the path at dusk: her steps are the walk flipbook's
// `step` events, she stays on the path's tiles, the camera keeps her in
// view (drawn in the frame), and the lamps are lit.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";

interface Drawn { entities: { name: string | null; reason: string }[] }

test("the farmer walks the path at dusk on her flipbook's steps", async () => {
  const run = await runPlaytest({
    size: "960x540",
    runs: 2,
    commands: [
      "0:show:playing",
      "0.3:key_down:KeyS",
      "2.2:screenshot:farm.png",
      // The frame's cull record lands a few ticks after the frame.
      "2.25:dump_drawn:drawn.json",
      "2.25:expect:state:lit==1",
      "2.25:expect:state:steps0>=3",
      "2.25:expect:state:walked>=3.5",
      "2.25:expect:state:onPath==1",
      "2.3:quit",
    ].join(";"),
    invariants: ["state:onPath==1", "state:seated==1"],
    require: ["a farmer steps"],
    budget: budget("lights-2d"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(run.hashes[0], "the walk is the same on a replay").toBe(run.hashes[1]);
  run.frame("farm.png", () => {
    const { width, height } = run.png("farm.png");
    expect([width, height], "the frame is the window's size").toEqual([960, 540]);
  });
  const drawn = run.json<Drawn>("drawn.json").entities;
  for (const name of ["farmer-0", "well"]) expect(drawn.find((e) => e.name === name)?.reason, `${name} is drawn`).toBe("drawn");
});
