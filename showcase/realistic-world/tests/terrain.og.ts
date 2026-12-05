// The island's terrain: one generated terrain larger than a field (a macro
// level and 4 x 4 detail tiles, content/terrain/island.ts), seen from the
// air and from the ground, and streamed in as the arrival's dive comes down.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Get<T> { value: T }
type Vec = [number, number, number];
const SLOW = 900_000;

test("terrain-tiled: the tiled island draws from the air to eye level", async () => {
  const run = await runPlaytest({
    size: "1280x720",
    commands: [
      "0:spot:overview",
      "3:expect:state:built==true",
      "3:get:og.Camera.position:overview.json",
      "3:screenshot:overview.png",
      // Over the corner where four detail tiles meet.
      "3.1:spot:oblique",
      "4.5:screenshot:oblique.png",
      "4.6:spot:forest",
      "6:expect:state:grounded==true",
      "6:get:og.Camera.position:eye.json",
      "6:screenshot:eye.png",
      "6.1:spot:ridge",
      "7.5:screenshot:ridge.png",
      "7.6:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
  const over = run.json<Get<Vec>>("overview.json").value;
  const eye = run.json<Get<Vec>>("eye.json").value;
  expect(over[1], "the overview sees the whole island from high up").toBeGreaterThan(1000);
  expect(eye[1], "eye level is the walker's, on the forest floor").toBeLessThan(over[1] / 20);
}, SLOW);

test("terrain-stream: the camera dives from the sky to the walker as the island arrives", async () => {
  const run = await runPlaytest({
    size: "1280x720",
    require: ["the dive starts high over the island", "the dive comes down near the ground", "the dive hands the camera to the walker"],
    commands: "14:expect:state:dive==1;14:get:og.Camera.position:end.json;14:get:player.og.Transform.position:player.json;14.1:quit",
  });
  expect(run.quit, "the script reached quit").toBe(true);
  const end = run.json<Get<Vec>>("end.json").value;
  const player = run.json<Get<Vec>>("player.json").value;
  expect(Math.hypot(end[0] - player[0], end[2] - player[2]), "the camera ends at the walker").toBeLessThan(0.5);
  expect(end[1] - player[1], "at its eyes").toBeCloseTo(1.65, 1);
}, SLOW);
