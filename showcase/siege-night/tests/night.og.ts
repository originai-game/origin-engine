// A night from the title to its end: held, when the captain fights it out
// (src/plays.ts) and the Bellbreaker falls; lost, when he only watches, and
// then stood again with the wall and the host as they were. On a debug build of
// the engine a whole night takes some 13 minutes, so each may run for 30.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

const START = "wait:0.5;ui:activate:#newgame";
const ALWAYS = ["state:bell>=0", "state:captainHp>=0", "entity:captain:og.Transform.position.y>-1"];

describe("the night", () => {
  test("a captain who stands and fights holds it", async () => {
    const run = await runPlaytest({
      invariants: ALWAYS,
      require: ["the assault begins", "the trebuchets answer the signal", "the weight is given back", "pitch burns", "the wall looses a volley", "the reserve forms its line", "the captain calls the Three Tolls", "the wall is breached", "the Bellbreaker comes", "the Bellbreaker is enraged", "the Bellbreaker falls", "the night is held"],
      commands: `${START};wait:1;play:night;expect:state:stage==2;expect:state:warlordHp==0;quit`,
    });
    expect(run.quit, "the script reached quit").toBe(true);
  }, 1_800_000);

  test("one who does not lift his shield loses it, and stands again", async () => {
    const run = await runPlaytest({
      invariants: ALWAYS,
      require: ["the night is lost"],
      commands: `${START};wait:200:state:stage==3;expect:state:hordeSlain==0;wait:1;key_down:KeyY;wait:0.1;key_up:KeyY;wait:5:state:stage==1;`
        + "expect:state:captainHp==340;expect:state:bell==1000;expect:state:gateHealth==6000;expect:state:breaches==0;expect:state:hordeAlive==150;quit",
    });
    expect(run.quit, "the script reached quit").toBe(true);
  }, 1_800_000);
});
