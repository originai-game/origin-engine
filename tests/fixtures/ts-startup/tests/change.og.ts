// og.scene.change between the project's named scenes: the scene in place goes
// with its entities, the boot scene's too, og.SceneChanged tells of the new
// one, and what the game spawned outside a scene stays.
import { expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";

test("a scene change replaces the scene in place, tells of it, and leaves what the game spawned", async () => {
  const run = await runPlaytest({
    invariants: ["state:harbor<=1", "state:inland<=1"],
    commands: timeline([
      [0.1, "boat"],
      [0.2, "expect:state:harbor==1"],
      [0.2, "expect:state:inland==0"],
      [0.3, "change:inland"],
      [0.5, "expect:state:changes==1"],
      [0.5, "expect:state:whole==true"],
      [0.5, "expect:state:harbor==0"],
      [0.5, "expect:state:inland==1"],
      [0.5, "expect:state:boat==1"],
      [0.6, "change:harbor"],
      [0.8, "expect:state:changes==2"],
      [0.8, "expect:state:whole==true"],
      [0.8, "expect:state:harbor==1"],
      [0.8, "expect:state:inland==0"],
      [0.9, "quit"],
    ]),
  });
  expect(run.quit, "the script reached quit").toBe(true);
});
