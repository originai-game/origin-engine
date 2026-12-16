import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

describe("physics sensors", () => {
  test("a sensor reports sorted contents matching enter/exit events across body kinds and replays to one hash", async () => {
    const run = await runPlaytest({
      runs: 2,
      require: ["two on the alarm plate at once", "the alarm plate tolls"],
      invariants: ["state:plateCount<=3", "state:plateEntered>=$plateExited"],
      commands: [
        "0.20:teleport:walker:-7,0.02,0.2",
        "0.40:expect:state:plateCount==1",
        "0.40:expect:state:plateInside==1",
        "0.40:expect:state:plateTolls==1",
        "0.50:teleport:barrel:-7.3,0.05,-0.4",
        "0.70:expect:state:plateCount==2",
        "0.70:expect:state:plateInside==5",
        "0.80:teleport:walker:-3,0.02,0",
        "1.00:teleport:barrel:-9.6,0.05,-3",
        "1.00:teleport:foe:-7,0.02,0.3",
        "1.20:expect:state:plateInside==2",
        "1.30:teleport:foe:8,0.02,8",
        "1.60:expect:state:plateCount==0",
        "1.60:expect:state:plateEntered==3",
        "1.60:expect:state:plateExited==3",
        "1.65:quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[1], "two runs end on one hash").toBe(run.hashes[0]);
  });
});
