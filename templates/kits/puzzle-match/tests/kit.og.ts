import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("the warehouse has a playable solution", async () => {
  const keys = ["KeyS", "KeyD", "KeyW", "KeyA", "KeyW", "KeyD"];
  const taps = keys.flatMap((key, i) => { const at = 1.3 + i * 0.15; return [`${at.toFixed(2)}:key_down:${key}`, `${(at + 0.05).toFixed(2)}:key_up:${key}`]; });
  const run = await runPlaytest({ require: ["puzzle solved"], commands: ["0.1:kit_new", ...taps, "2.5:expect:state:won==1", "2.6:quit"].join(";") });
  expect(run.quit).toBe(true);
});
