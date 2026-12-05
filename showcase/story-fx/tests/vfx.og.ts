import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// The rites' own composed effects (content/fx/): the Rite of Storm's second
// bolt is base/fx/strike, whose `impact` line lands 0.05 s after it strikes at
// 3.6 s; every rite's climax kindles the Codex with base/fx/kindle, whose
// `kindled` line resolves 1.2 s after it rises at 4.6 s. Each event is sent
// once, on its tick, and only by its own effect.
test("vfx-hit: a strike and a kindle each send their event once, on its tick", async () => {
  const run = await runPlaytest({
    require: ["the strike lands", "the Codex kindles"],
    commands: [
      "0:shell_show:playing",
      "0:sfx_play:rite_storm",
      "3.5:expect:state:impacts==0",
      "3.9:expect:state:impacts==1",
      "5.6:expect:state:kindled==0",
      "6.0:expect:state:kindled==1",
      "9.5:expect:state:impacts==1",
      "9.5:expect:state:kindled==1",
      "9.6:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, 180_000);

test("vfx-hit: a kindle alone resolves once and lands no strike", async () => {
  const run = await runPlaytest({
    require: ["the Codex kindles"],
    commands: [
      "0:shell_show:playing",
      "0:sfx_play:rite_flame",
      "6.0:expect:state:kindled==1",
      "9.5:expect:state:kindled==1",
      "9.5:expect:state:impacts==0",
      "9.6:quit",
    ].join(";"),
  });
  expect(run.quit, "the script reached quit").toBe(true);
}, 180_000);
