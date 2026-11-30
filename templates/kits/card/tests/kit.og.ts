import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("drawing and standing settle a winning hand", async () => {
  const run = await runPlaytest({ require: ["hand settled"], commands: "0.1:kit_new;1.3:key_down:KeyE;1.4:key_up:KeyE;1.6:key_down:KeyE;1.7:key_up:KeyE;1.9:key_down:Space;2:key_up:Space;2.2:expect:state:total==21;2.2:expect:state:ended==1;2.3:quit" });
  expect(run.quit).toBe(true);
});
