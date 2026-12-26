import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
test("a sea under a bridge", async () => {
  const run = await runPlaytest({
    size: "640x360",
    commands: "0.02:bridge;0.2:screenshot:bridge.png;0.22:crest;0.4:screenshot:crest.png;0.45:quit",
  });
  expect(run.quit).toBe(true);
});
