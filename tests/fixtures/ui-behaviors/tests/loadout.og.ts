import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("a composed primitive by keys, pad and pointer, replayed", async () => {
  const run = await runPlaytest({
    runs: 2,
    commands: [
      "0.2:expect:state:value==sword",
      "0.3:key_down:Tab", "0.32:key_up:Tab",
      "0.4:key_down:End", "0.42:key_up:End",
      "0.44:key_down:Enter", "0.46:key_up:Enter",
      "0.5:expect:state:value==bow", "0.5:expect:state:source==input",
      "0.52:gamepad:up", "0.54:gamepad:-", "0.56:gamepad:a", "0.58:gamepad:-",
      "0.62:expect:state:value==sword",
      "0.63:gamepad:off",
      // After the pad, the first tap moves the focus to the pointer and the second presses (og-ui-next).
      "0.7:move_to_text:=Bow", "0.72:touch_start", "0.74:touch_end",
      "0.8:touch_start", "0.82:touch_end",
      "0.9:expect:state:value==bow",
      "1.0:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
  expect(run.hashes[0]).toBe(run.hashes[1]!);
});
