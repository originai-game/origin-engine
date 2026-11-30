import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a timed strike defeats an approaching foe", async () => {
  const run = await runPlaytest({ require: ["arena foe defeated"], commands: "0.1:kit_new;4.5:key_down:Space;4.6:key_up:Space;4.8:expect:state:kills>=1;4.9:quit" });
  expect(run.quit).toBe(true);
});
