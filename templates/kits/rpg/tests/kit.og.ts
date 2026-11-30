import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("interaction accepts the checked quest and gathers an inventory item", async () => {
  const run = await runPlaytest({
    require: ["quest accepted", "herb gathered"],
    commands: "0.1:kit_new;1.3:key_down:KeyE;1.4:key_up:KeyE;1.5:key_down:KeyA;2.65:key_up:KeyA;2.65:key_down:KeyW;3.55:key_up:KeyW;3.6:key_down:KeyE;3.7:key_up:KeyE;3.8:expect:state:quest==1;3.8:expect:state:herbs==1;3.9:quit",
  });
  expect(run.quit).toBe(true);
});
