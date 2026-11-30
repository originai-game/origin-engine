import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("timed lane input hits notes and clears the chart", async () => {
  const keys = ["KeyA", "KeyS", "KeyW", "KeyD", "KeyW", "KeyS", "KeyA", "KeyD"];
  const taps = Array.from({ length: 16 }, (_, i) => {
    const at = 3 + i * 0.6, key = keys[i % keys.length]!;
    return `${at.toFixed(2)}:key_down:${key};${(at + 0.05).toFixed(2)}:key_up:${key}`;
  });
  const run = await runPlaytest({ require: ["note hit", "song completed"], commands: ["0.1:kit_new", ...taps, "13:expect:state:hits>=12", "13:expect:state:ended==1", "13.1:quit"].join(";") });
  expect(run.quit).toBe(true);
});
