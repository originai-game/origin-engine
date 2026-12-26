import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

describe("physics sensors", () => {
  test("a sensor reports sorted contents matching enter/exit events across body kinds and replays to one hash", async () => {
    const run = await runPlaytest({
      runs: 2,
      require: ["two on the alarm plate at once", "the alarm plate tolls"],
      invariants: ["state:plateCount<=3", "state:plateEntered>=$plateExited"],
      commands: [
        "wait:0.2;teleport:walker:-7,0.02,0.2",
        "wait:0.2;expect:state:plateCount==1",
        "expect:state:plateInside==1",
        "expect:state:plateTolls==1",
        "wait:0.1;teleport:barrel:-7.3,0.05,-0.4",
        "wait:0.2;expect:state:plateCount==2",
        "expect:state:plateInside==5",
        "wait:0.1;teleport:walker:-3,0.02,0",
        "wait:0.2;teleport:barrel:-9.6,0.05,-3",
        "teleport:foe:-7,0.02,0.3",
        "wait:0.2;expect:state:plateInside==2",
        "wait:0.1;teleport:foe:8,0.02,8",
        "wait:0.3;expect:state:plateCount==0",
        "expect:state:plateEntered==3",
        "expect:state:plateExited==3",
        "wait:0.05;quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[1], "two runs end on one hash").toBe(run.hashes[0]);
  });
});
