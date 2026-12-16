import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";

describe("deformable physics", () => {
  test("cloth flutters under WindMotor and softbody settles deterministically across two runs", async () => {
    const run = await runPlaytest({
      runs: 2,
      size: "320x180",
      require: [
        "cloth banner flutters in wind",
        "soft body orb settles",
      ],
      commands: [
        "0.20:expect:state:clothMotion==0",
        "0.20:expect:state:softCenterY>1",
        "3.50:expect:state:clothMotion>0.05",
        "3.50:expect:state:softCenterY<0.6",
        "3.55:quit",
      ].join(";"),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[1], "two runs end on one hash").toBe(run.hashes[0]);
  });
});
