// The knight's step markers as he runs, raises and drops his guard and runs
// rattled: every og.AnimationEvent names its layer and the state that played
// its clip, and is dominant exactly when its clip weighs most of its layer
// (the game's og.assert sites); each case is seen at least once, and two runs
// end on one world hash.
import { describe, expect, test } from "bun:test";
import { runPlaytest } from "@origingame/engine/playtest";
import { budget } from "./budget.ts";
import { OPEN, script } from "./support.ts";

describe("stride markers", () => {
  test("cross-fade and blend markers say where they came from and which clip dominates", async () => {
    const run = await runPlaytest({
      runs: 2,
      require: [
        "the clip faded from dominates the fade's first half",
        "the clip faded to dominates its second half",
        "a marker of the lighter clip fires too",
        "a blend's tie goes to its later clip",
      ],
      budget: budget("surfaces", "prepass", "main", "overlay", "gi-probes"),
      commands: script([
        ...OPEN,
        // The revenant stilled far off; the knight at the south end, facing north, the camera behind him.
        "0.40:teleport:revenant-0:-10,0.02,-10",
        "0.40:set:revenant-0.Revenant.dead=true",
        "0.40:teleport:knight:0,0.02,10",
        "0.40:set:knight.Hero.facing=3.1416",
        "0.40:set:knight.og.OrbitCamera.azimuth=0",
        "0.50:key_down:KeyW",
        // Three times the guard goes up (the guarded walk) and down (0.6 s back into a full run).
        "0.80:key_down:KeyF",
        "1.40:key_up:KeyF",
        "2.00:key_down:KeyF",
        "2.60:key_up:KeyF",
        "3.20:key_down:KeyF",
        "3.80:key_up:KeyF",
        // Rattled, he runs at the pace that holds walk and run even.
        "4.40:rattle",
        "4.90:expect:state:speed==2.5",
        "5.00:rattle",
        "5.60:rattle",
        "6.50:key_up:KeyW",
        "6.60:expect:state:markers>10",
        // Keep pushing north even after the wall stops him.
        "6.70:teleport:knight:5,0.02,-10",
        "6.70:set:knight.og.OrbitCamera.azimuth=0",
        "6.80:key_down:KeyW",
        "7.00:dump_entity:knight:running.json",
        "7.50:dump_entity:knight:blocked.json",
        "7.55:quit",
      ]),
    });
    type Knight = { components: { "og.AnimationGraph": { params: number[] }; "og.CharacterController": { move: number[] } } };
    const running = run.json<Knight>("running.json").components;
    const blocked = run.json<Knight>("blocked.json").components;
    expect(running["og.AnimationGraph"].params[0]).toBeGreaterThan(0);
    expect(blocked["og.CharacterController"].move[2]).toBeLessThan(0);
    expect(blocked["og.AnimationGraph"].params[0]).toBe(0);
    expect(run.quit, "the script reached quit").toBe(true);
    expect(run.hashes[1], "two runs end on one hash").toBe(run.hashes[0]);
  });
});
