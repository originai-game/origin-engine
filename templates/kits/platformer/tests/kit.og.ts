import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("the controller jumps from ground and in project-configured coyote time", async () => {
  const run = await runPlaytest({
    require: ["platformer jumped"],
    commands: "0.1:kit_new;1.3:key_down:Space;1.4:key_up:Space;1.8:expect:state:jumps==1;2.3:key_down:KeyD;2.8:key_up:KeyD;2.84:key_down:Space;2.94:key_up:Space;3.1:expect:state:jumps==2;3.1:expect:state:ended==0;3.2:quit",
  });
  expect(run.quit).toBe(true);
});
