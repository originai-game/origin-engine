import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("shooter fires projectiles, swaps weapons, aims and dashes deterministically", async () => {
  const run = await runPlaytest({
    runs: 2,
    require: ["a target was shot", "aim changed", "weapon switched", "dash used"],
    commands: [
      "0.1:kit_new",
      "1.2:key_down:Space",
      "2.1:key_up:Space",
      "2.2:key_down:ArrowLeft",
      "2.45:key_up:ArrowLeft",
      "2.5:key_down:KeyQ",
      "2.6:key_up:KeyQ",
      "2.65:key_down:KeyE",
      "2.75:key_up:KeyE",
      "2.8:key_down:KeyD",
      "3.05:key_up:KeyD",
      "3.15:expect:state:kills>=1",
      "3.15:expect:state:dashes>=1",
      "3.15:expect:state:weaponSwaps>=1",
      "3.15:expect:state:aims>=1",
      "3.15:expect:state:shots>=2",
      "3.25:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
}, 30_000);
