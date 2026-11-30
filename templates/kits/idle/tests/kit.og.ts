import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

test("earned coins buy persistent automatic production", async () => {
  const taps = Array.from({ length: 5 }, (_, i) => { const at = 1.3 + i * 0.15; return `${at.toFixed(2)}:key_down:KeyE;${(at + 0.05).toFixed(2)}:key_up:KeyE`; });
  const run = await runPlaytest({ require: ["automation bought"], commands: ["0.1:kit_new", ...taps, "2.2:key_down:Space", "2.3:key_up:Space", "3.5:expect:state:generators==1", "3.5:expect:state:coins>=1", "3.6:quit"].join(";") });
  expect(run.quit).toBe(true);
});
