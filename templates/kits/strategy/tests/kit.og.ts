import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("recruitment spends gold and turns earn income", async () => {
  const run = await runPlaytest({ require: ["troop recruited"], commands: "0.1:kit_new;1.3:key_down:KeyE;1.4:key_up:KeyE;1.6:key_down:Space;1.7:key_up:Space;1.9:expect:state:turn==1;1.9:expect:state:gold==7;2:quit" });
  expect(run.quit).toBe(true);
});
