// The alarm plate as the knight, a barrel and the revenant step onto it and
// off: every tick the game's og.assert.always sites hold (sensorContents in
// entity order, the bodies well over the plate and none well off it, what the
// events add up to), the plate tolls, and two runs end on one hash.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, script } from "./support.ts";

describe("the alarm plate", () => {
  test("the plate holds what stands on it every tick and replays to one hash", async () => {
    const run = await runPlaytest({
      runs: 2,
      require: ["two on the alarm plate at once", "the alarm plate tolls"],
      invariants: ["state:plateCount<=3", "state:plateEntered>=$plateExited"],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        "0.40:teleport:revenant-0:8,0.02,8",
        // The knight steps on (bit 1), then a barrel beside him (bit 4).
        "0.50:teleport:knight:-7,0.02,0.2",
        "0.70:expect:state:plateCount==1",
        "0.70:expect:state:plateInside==1",
        "0.70:expect:state:plateTolls==1",
        "0.80:teleport:barrel-0:-7.3,0.05,-0.4",
        "1.00:expect:state:plateCount==2",
        "1.00:expect:state:plateInside==5",
        // He steps off; the barrel goes as the revenant (bit 2) comes.
        "1.10:teleport:knight:-3,0.02,0",
        "1.30:teleport:barrel-0:-9.6,0.05,-3",
        "1.30:teleport:revenant-0:-7,0.02,0.3",
        "1.50:expect:state:plateInside==2",
        "1.60:teleport:revenant-0:8,0.02,8",
        // Each has crossed: each entered once and left once.
        "2.00:expect:state:plateCount==0",
        "2.00:expect:state:plateEntered==3",
        "2.00:expect:state:plateExited==3",
        "2.05:quit",
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[1], "two runs end on one hash").toBe(run.hashes[0]);
  });
});
