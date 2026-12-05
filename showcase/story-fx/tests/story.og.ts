import { expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

// The film from the top: the prologue's footage plays to its cut, the vigil
// holds for the conversation, the Rite of Flame plays to its end and the
// Archive opens; closing it ends the flow.
test("prologue to the Rite of Flame to the Archive, every timeline to its end", async () => {
  const run = await runPlaytest({
    commands: [
      "0:shell_show:playing",
      "0.2:expect:state:node==prologue",
      "9.8:expect:state:node==prologue",
      "10.4:expect:state:node==vigil",
      "15.8:expect:state:talking==0",
      "17.0:expect:state:held==1",
      "17.0:expect:state:talking==1",
      "17.0:expect:state:line==vigil.orin.came",
      "17.0:expect:state:quest==active",
      "17.1:sfx_rite:flame",
      "17.6:expect:state:node==rite_flame",
      "17.6:expect:state:rite==flame",
      "17.6:expect:state:quest==completed",
      "17.6:expect:state:talking==0",
      "27.2:expect:state:node==rite_flame",
      "27.9:expect:state:node==archive",
      "28.4:expect:state:held==1",
      "28.4:expect:state:gallery_open==1",
      "28.4:expect:state:effect_live==1",
      "28.5:sfx_leave",
      "28.8:expect:state:ended==1",
      "28.8:expect:state:rite==flame",
      "28.9:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 180_000);

// The Rite of Frost is gated on understanding the Codex: refused until Mira
// asks Orin what it is, open after.
test("the Rite of Frost opens only after asking what the Codex is", async () => {
  const run = await runPlaytest({
    commands: [
      "0:shell_show:playing",
      "0:sfx_play:vigil",
      "7.0:expect:state:talking==1",
      "7.0:sfx_rite:frost",
      "7.4:expect:state:node==vigil",
      "7.4:expect:state:choices==4",
      "7.4:expect:state:frost_enabled==0",
      "7.5:sfx_rite:ask",
      "7.9:expect:state:node==vigil",
      "7.9:expect:state:insight==1",
      "7.9:expect:state:ask_enabled==0",
      "7.9:expect:state:frost_enabled==1",
      "8.0:sfx_rite:frost",
      "8.5:expect:state:node==rite_frost",
      "8.5:expect:state:rite==frost",
      "18.6:expect:state:node==archive",
      "18.7:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 180_000);

// The Rite of Storm, played in Chinese: the conversation and the flow's
// captions read from the zh tables.
test("the Rite of Storm in Chinese", async () => {
  const run = await runPlaytest({
    commands: [
      "0:sfx_locale:zh",
      "0:shell_show:playing",
      "0:sfx_play:vigil",
      "0.1:expect:state:locale==zh",
      "7.0:expect:state:speaker==奥林",
      "7.1:sfx_rite:storm",
      "7.6:expect:state:node==rite_storm",
      "7.6:expect:state:rite==storm",
      "17.7:expect:state:node==archive",
      "17.8:quit",
    ].join(";"),
  });
  expect(run.quit).toBe(true);
}, 180_000);
