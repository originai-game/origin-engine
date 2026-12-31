import { describe, expect, test } from "bun:test";
import { runPlaytest, timeline } from "@origingame/engine/playtest";
import { OPEN, drawn, type DrawnDump } from "./support.ts";

describe("feet", () => {
  test("the knight plants both feet for the cheer and can stride through the gate with his sword raised", async () => {
    const run = await runPlaytest({
      require: ["the knight cheers", "a footfall sounds", "the knight passes the Ash Gate"],
      commands: timeline([
        ...OPEN,
        [1.00, "kill"],
        [4.50, "expect:state:victoryStage==2"],
        [4.50, "get:knight/leftFoot.og.FootLock:left.json"],
        [4.50, "get:knight/rightFoot.og.FootLock:right.json"],
        [4.50, "dump_drawn:cheer.json"],
        [4.50, "screenshot:cheer.png"],
        [4.60, "teleport:knight:0,0.02,-6"],
        [4.60, "set:knight.Hero.facing=3.1416"],
        [4.60, "set:knight.og.OrbitCamera.azimuth=0"],
        [4.70, "key_down:KeyW"],
        [5.10, "get:knight.og.AnimationGraph:stride.json"],
        [6.20, "key_up:KeyW"],
        [6.40, "expect:state:victoryStage==3"],
        [6.45, "quit"],
      ]),
    });
    expect(run.quit, "the script reached quit").toBe(true);
    for (const foot of ["left", "right"]) {
      expect(run.json<{ value: { locked: boolean } }>(`${foot}.json`).value.locked, `${foot} foot held during the cheer`).toBe(true);
    }
    const { params } = run.json<{ value: { params: number[] } }>("stride.json").value;
    expect(params[0], "the gait follows the moving knight").toBeGreaterThan(0);
    expect(params[5], "the cheer still has full weight").toBe(1);
    run.frame("cheer.png", () => {
      const shot = drawn(run.json<DrawnDump>("cheer.json"));
      expect(shot).toContain("knight");
      expect(shot).toContain("knight/sword");
    });
  });
});
