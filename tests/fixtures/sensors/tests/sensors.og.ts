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

  // The walker sees 7 m; the screen stands 1 m deep at z -6 between it and what is behind.
  test("a team sees what is in reach and not behind a blocker, and remembers what it saw", async () => {
    const run = await runPlaytest({
      invariants: ["state:foeSeenByOthers==0"],
      commands: [
        "0.10:teleport:walker:6,0.02,-9",
        "0.10:teleport:foe:6,0.02,-3",
        "0.30:expect:state:foeSeen==0",
        "0.30:expect:state:foeExplored==0",
        // Beside the screen, no farther off: in sight.
        "0.35:teleport:foe:10,0.02,-6",
        "0.50:expect:state:foeSeen==1",
        "0.55:teleport:foe:6,0.02,-3",
        "0.60:screen:0",
        "0.80:expect:state:foeSeen==1",
        "0.85:screen:1",
        "1.00:expect:state:foeSeen==0",
        "1.00:expect:state:foeExplored==1",
        // Out of reach with nothing between.
        "1.05:teleport:foe:-2,0.02,-9",
        "1.20:expect:state:foeSeen==0",
        "1.20:expect:state:foeExplored==0",
        "1.25:quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
  });

  // A tick is 16.67 ms. A key 0.2 of a tick after tick 30 went down 3.33 ms into it, one 0.3 of a tick before tick 60 5 ms ahead of it.
  test("a press says when in its tick it went down, and waits its buffer's 8 ticks and no longer", async () => {
    const run = await runPlaytest({
      commands: [
        `${30.2 / 60}:key_down:Space`,
        `${33 / 60}:key_up:Space`,
        `${36 / 60}:expect:state:jumpAt>0.00233`,
        `${36 / 60}:expect:state:jumpAt<0.00433`,
        `${38 / 60}:ready`,
        `${40 / 60}:expect:state:jumpsTaken==1`,
        `${59.7 / 60}:key_down:Space`,
        `${63 / 60}:key_up:Space`,
        `${65 / 60}:expect:state:jumpAt>-0.006`,
        `${65 / 60}:expect:state:jumpAt<-0.004`,
        `${69 / 60}:ready`,
        `${72 / 60}:expect:state:jumpPresses==2`,
        `${72 / 60}:expect:state:jumpsTaken==1`,
        `${75 / 60}:quit`,
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
  });

  test("the use key throws the nearest lever in range, once a press, and none out of range", async () => {
    const run = await runPlaytest({
      commands: [
        // At z 3 both levers are 6 m off.
        "0.20:key_down:KeyE",
        "0.30:key_up:KeyE",
        "0.40:expect:state:used==0",
        "0.50:teleport:walker:0,0.02,9",
        "0.70:key_down:KeyE",
        "1.00:key_up:KeyE",
        "1.10:expect:state:used==1",
        "1.10:expect:state:leverOn==1",
        "1.10:expect:state:farLeverOn==0",
        "1.20:key_down:KeyE",
        "1.30:key_up:KeyE",
        "1.40:expect:state:used==2",
        "1.40:expect:state:leverOn==0",
        "1.45:quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
  });
});
