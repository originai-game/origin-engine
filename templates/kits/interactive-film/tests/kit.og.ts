import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a choice cuts from footage to the live scene", async () => {
  const run = await runPlaytest({ commands: "0.1:kit_new;2.5:kit_leave;4.8:expect:state:flow==1;4.8:expect:state:left==1;4.9:quit" });
  expect(run.quit).toBe(true);
});
