import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("aiming directs live combat and charge-limited abilities", async () => {
  const run = await runPlaytest({
    require: ["aim changed", "a target was shot", "dash used"],
    commands: "0.1:kit_new;1.2:key_down:ArrowLeft;1.4:expect:state:aimX<0;1.4:key_up:ArrowLeft;1.5:key_down:ArrowUp;1.65:expect:state:aimZ<0;1.65:key_up:ArrowUp;1.7:key_down:Space;1.8:key_down:KeyE;1.9:key_up:KeyE;4.5:expect:state:kills>=1;4.5:expect:state:dashes>=1;4.5:expect:state:shots>=1;4.5:expect:state:aims>=2;4.6:key_up:Space;4.7:quit",
  });
  expect(run.quit).toBe(true);
});
