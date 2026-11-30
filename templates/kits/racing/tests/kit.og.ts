import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("acceleration crosses the first course barrier", async () => {
  const run = await runPlaytest({ require: ["barrier passed"], commands: "0.1:kit_new;1.3:key_down:KeyW;5:expect:state:distance>=50;5:key_up:KeyW;5.1:quit" });
  expect(run.quit).toBe(true);
});
