import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Place { value: [number, number, number] }

test("the walker stands on the valley's ground and walks up it", async () => {
  const run = await runPlaytest({
    commands: "wait:0.5;get:hero.og.Transform.position:from.json;wait:0.1;key_down:KeyW;wait:2;key_up:KeyW;wait:0.1;get:hero.og.Transform.position:to.json;wait:0.1;quit",
  });
  const from = run.json<Place>("from.json").value, to = run.json<Place>("to.json").value;
  expect(Math.hypot(to[0] - from[0], to[2] - from[2]), "metres walked in two seconds").toBeGreaterThan(2.5);
  expect(Math.abs(to[1] - from[1]), "neither fallen through nor thrown up").toBeLessThan(3);
});
