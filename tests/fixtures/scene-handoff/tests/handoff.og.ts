// The handoff street as a game loads it: the scene placed, its anchors and
// route found, the GLB's art colliding as drawn (the rider leaves the ramp's
// top and lands past it), the far block streamed in by distance; and the
// frames of the ride for review: rolling under the trees, in the air, landed.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a Blender handoff loads with og.load.scene and world.instantiate and collides as drawn", async () => {
  const run = await runPlaytest({
    size: "1280x720",
    // A replay of the same script: og test --json reports each run's timings.
    runs: 2,
    commands: [
      // Under the trees, the leaves' shadows over the rider and the road; then off the ramp, the
      // top of the arc and the touchdown, the rider's shadow apart from it and back under it.
      "1.6:screenshot:roll.png",
      "1.62:dump_render",
      "2.75:screenshot:air.png",
      "3.32:screenshot:land.png",
      "3.34:dump_render",
      "4.2:expect:state:placed==true",
      "4.2:expect:state:anchors==2",
      "4.2:expect:state:routeLength>80",
      // The ramp's high end is at z 9 to 10: the art's ramp, placed by its node, launched the rider.
      "4.2:expect:state:takeoffZ<10",
      "4.2:expect:state:takeoffZ>8",
      "4.2:expect:state:maxClearance>1.2",
      "4.2:expect:state:landedTick>0",
      "4.2:expect:state:farBlock==true",
      "4.3:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  expect(new Set(run.hashes).size, "the replay ends in the same world").toBe(1);
  run.frame(["roll.png", "air.png", "land.png"], () => {
    const dumps = run.files.filter((f) => f.startsWith("dump_render"));
    expect(dumps.length).toBe(2);
    for (const f of dumps) expect(run.json<{ draws: number }>(f).draws, `${f}: the street's parts, trees and rider draw`).toBeGreaterThan(10);
  });
});
