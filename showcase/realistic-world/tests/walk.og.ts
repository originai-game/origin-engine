// The walker crosses the meadow on its feet, wades into the sea and swims,
// and two runs of the same script end on the same world.
import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

interface Get<T> { value: T }
type Vec = [number, number, number];

/** A headless run cooks and streams the whole island first. */
const SLOW = 900_000;

test("the walker walks the meadow on the ground", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: "0:spot:forest;1:get:player.og.Transform.position:from.json;1:key_down:KeyW;7:key_up:KeyW;7.5:get:player.og.Transform.position:to.json;7.5:get:player.og.CharacterController.grounded:grounded.json;7.6:quit",
  });
  const from = run.json<Get<Vec>>("from.json").value;
  const to = run.json<Get<Vec>>("to.json").value;
  const walked = Math.hypot(to[0] - from[0], to[2] - from[2]);
  expect(walked, "six seconds at a walk cover some 20 m").toBeGreaterThan(14);
  expect(walked, "and no more than a run would").toBeLessThan(6 * 7.5);
  expect(run.json<Get<boolean>>("grounded.json").value, "the walker stands on the ground").toBe(true);
  expect(run.hashes[1], "a replay ends on the same world").toBe(run.hashes[0]);
}, SLOW);

test("the walker floats in the sea", async () => {
  const run = await runPlaytest({
    commands: "0:spot:swim;3:get:player.og.Buoyancy.submerged:wet.json;3:get:player.og.Transform.position:at.json;3.1:quit",
  });
  expect(run.json<Get<number>>("wet.json").value, "the sea holds the walker up, partly under").toBeGreaterThan(0.2);
  expect(run.json<Get<Vec>>("at.json").value[1], "near the surface, not on the seabed").toBeGreaterThan(-2);
}, SLOW);
